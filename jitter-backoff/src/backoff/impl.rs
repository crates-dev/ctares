use super::*;

/// Default construction for [`RetryPolicy`].
impl Default for RetryPolicy {
    /// Creates a standard retry policy (`3` retries, `100 ms` base, `30 s` max, `2.0x`, full jitter).
    ///
    /// # Returns
    ///
    /// - `Self` - Default retry policy.
    #[inline(always)]
    fn default() -> Self {
        Self {
            max_retries: DEFAULT_MAX_RETRIES,
            initial_delay_ms: DEFAULT_INITIAL_DELAY_MS,
            max_delay_ms: DEFAULT_MAX_DELAY_MS,
            multiplier_tenths: 20,
            jitter: JitterMode::Full,
            total_timeout_ms: 0,
        }
    }
}

/// Builder and delay calculation methods for [`RetryPolicy`].
impl RetryPolicy {
    /// Creates a policy with explicit `max_retries`, `initial_delay_ms`, and `max_delay_ms`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Maximum number of retries after the initial attempt.
    /// - `u64` - Initial base delay in milliseconds.
    /// - `u64` - Maximum delay cap in milliseconds.
    ///
    /// # Returns
    ///
    /// - `Self` - Configured retry policy.
    #[inline(always)]
    pub const fn new(max_retries: u32, initial_delay_ms: u64, max_delay_ms: u64) -> Self {
        Self {
            max_retries,
            initial_delay_ms,
            max_delay_ms,
            multiplier_tenths: 20,
            jitter: JitterMode::Full,
            total_timeout_ms: 0,
        }
    }

    /// Sets the jitter mode for this policy.
    ///
    /// # Arguments
    ///
    /// - `JitterMode` - Desired jitter strategy.
    ///
    /// # Returns
    ///
    /// - `Self` - Updated policy.
    #[inline(always)]
    pub const fn with_jitter(self, jitter: JitterMode) -> Self {
        Self { jitter, ..self }
    }

    /// Sets the exponential backoff factor in tenths (e.g. `15` = `1.5x`, `20` = `2.0x`, clamped `>= 10`).
    ///
    /// # Arguments
    ///
    /// - `u32` - Backoff factor multiplied by 10.
    ///
    /// # Returns
    ///
    /// - `Self` - Updated policy.
    #[inline(always)]
    pub const fn with_multiplier_tenths(self, tenths: u32) -> Self {
        let multiplier_tenths: u32 = if tenths < 10 { 10 } else { tenths };
        Self {
            multiplier_tenths,
            ..self
        }
    }

    /// Sets an overall deadline budget across all attempts and sleeps (`0` = no total deadline).
    ///
    /// # Arguments
    ///
    /// - `u64` - Total deadline budget in milliseconds.
    ///
    /// # Returns
    ///
    /// - `Self` - Updated policy.
    #[inline(always)]
    pub const fn with_total_timeout_ms(self, total_timeout_ms: u64) -> Self {
        Self {
            total_timeout_ms,
            ..self
        }
    }

    /// Returns the configured maximum retries.
    ///
    /// # Returns
    ///
    /// - `u32` - Maximum retry count.
    #[inline(always)]
    pub const fn get_max_retries(&self) -> u32 {
        let Self { max_retries, .. } = self;
        *max_retries
    }

    /// Returns the initial delay in milliseconds.
    ///
    /// # Returns
    ///
    /// - `u64` - Base delay in milliseconds.
    #[inline(always)]
    pub const fn get_initial_delay_ms(&self) -> u64 {
        let Self {
            initial_delay_ms, ..
        } = self;
        *initial_delay_ms
    }

    /// Returns the maximum delay cap in milliseconds.
    ///
    /// # Returns
    ///
    /// - `u64` - Delay cap in milliseconds.
    #[inline(always)]
    pub const fn get_max_delay_ms(&self) -> u64 {
        let Self { max_delay_ms, .. } = self;
        *max_delay_ms
    }

    /// Returns the deterministic uncapped-jitter exponential delay in milliseconds for `attempt`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Zero-based retry index (`0` = first retry).
    ///
    /// # Returns
    ///
    /// - `u64` - Delay in milliseconds clamped to `max_delay_ms`.
    #[inline(always)]
    pub fn raw_delay_ms(&self, attempt: u32) -> u64 {
        let Self {
            initial_delay_ms,
            max_delay_ms,
            multiplier_tenths,
            ..
        } = self;
        let cap: u64 = (*max_delay_ms).max(*initial_delay_ms);
        let shift: u32 = attempt.min(31);
        if *multiplier_tenths == 20 {
            return initial_delay_ms.saturating_mul(1u64 << shift).min(cap);
        }
        if *multiplier_tenths == 10 {
            return *initial_delay_ms;
        }
        let mut delay: u64 = *initial_delay_ms;
        if delay == 0 {
            return 0;
        }
        if *multiplier_tenths == 15 {
            let mut rem: u32 = shift;
            while rem >= 4 {
                delay = delay.saturating_add(delay >> 1);
                delay = delay.saturating_add(delay >> 1);
                delay = delay.saturating_add(delay >> 1);
                delay = delay.saturating_add(delay >> 1);
                if delay >= cap {
                    return cap;
                }
                rem -= 4;
            }
            while rem > 0 {
                delay = delay.saturating_add(delay >> 1);
                if delay >= cap {
                    return cap;
                }
                rem -= 1;
            }
            return delay;
        }
        let mult: u64 = u64::from(*multiplier_tenths);
        if mult <= 100 && cap <= (u64::MAX / 1_000_000) {
            let mut rem: u32 = shift;
            while rem >= 4 {
                delay = (delay * mult) / 10;
                delay = (delay * mult) / 10;
                delay = (delay * mult) / 10;
                delay = (delay * mult) / 10;
                if delay >= cap {
                    return cap;
                }
                rem -= 4;
            }
            while rem > 0 {
                delay = (delay * mult) / 10;
                if delay >= cap {
                    return cap;
                }
                rem -= 1;
            }
            return delay;
        }
        for _ in 0..shift {
            delay = advance_delay_general_ms(delay, mult, cap);
            if delay >= cap {
                return cap;
            }
        }
        delay
    }

    /// Generates `count` jittered retry delays in milliseconds for `attempt` into `out` using a 4-way branchless Weyl+splitmix64 batch loop.
    ///
    /// # Arguments
    ///
    /// - `u32` - Zero-based retry attempt index (`0` = first retry).
    /// - `u64` - Initial 64-bit PRNG seed for reproducible jitter.
    /// - `usize` - Number of delay samples to generate.
    /// - `&mut Vec<u64>` - Reusable output buffer cleared and filled with `count` delays in milliseconds.
    #[inline]
    pub fn delay_batch_into(&self, attempt: u32, seed: u64, count: usize, out: &mut Vec<u64>) {
        out.clear();
        if count == 0 {
            return;
        }
        let Self {
            initial_delay_ms,
            max_delay_ms,
            jitter,
            ..
        } = self;
        let base_ms: u64 = self.raw_delay_ms(attempt);
        out.reserve(count);
        let dst: *mut u64 = out.as_mut_ptr();
        match *jitter {
            JitterMode::None => {
                out.resize(count, base_ms);
                return;
            }
            JitterMode::Full => {
                #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
                if base_ms < u64::from(u32::MAX) {
                    unsafe {
                        fill_jitter_neon_u32::<false>(dst, count, seed, 0, (base_ms + 1) as u32);
                        out.set_len(count);
                    }
                    return;
                }
                #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
                if base_ms < u64::from(u32::MAX) && has_avx2() {
                    unsafe {
                        fill_jitter_avx2_u32::<false>(dst, count, seed, 0, (base_ms + 1) as u32);
                        out.set_len(count);
                    }
                    return;
                }
                let inc4: u64 = JITTER_MIX_INC.wrapping_mul(4);
                let mut s0: u64 = seed.wrapping_add(JITTER_MIX_INC);
                let mut s1: u64 = s0.wrapping_add(JITTER_MIX_INC);
                let mut s2: u64 = s1.wrapping_add(JITTER_MIX_INC);
                let mut s3: u64 = s2.wrapping_add(JITTER_MIX_INC);
                let mut idx: usize = 0;
                if base_ms == u64::MAX {
                    while idx + 3 < count {
                        unsafe {
                            dst.add(idx).write(splitmix_rand(s0));
                            dst.add(idx + 1).write(splitmix_rand(s1));
                            dst.add(idx + 2).write(splitmix_rand(s2));
                            dst.add(idx + 3).write(splitmix_rand(s3));
                        }
                        s0 = s0.wrapping_add(inc4);
                        s1 = s1.wrapping_add(inc4);
                        s2 = s2.wrapping_add(inc4);
                        s3 = s3.wrapping_add(inc4);
                        idx += 4;
                    }
                    let mut st: u64 = s0;
                    while idx < count {
                        unsafe {
                            dst.add(idx).write(splitmix_rand(st));
                        }
                        st = st.wrapping_add(JITTER_MIX_INC);
                        idx += 1;
                    }
                } else {
                    let span: u128 = u128::from(base_ms + 1);
                    while idx + 3 < count {
                        let r0: u64 =
                            (u128::from(splitmix_rand(s0)).wrapping_mul(span) >> 64) as u64;
                        let r1: u64 =
                            (u128::from(splitmix_rand(s1)).wrapping_mul(span) >> 64) as u64;
                        let r2: u64 =
                            (u128::from(splitmix_rand(s2)).wrapping_mul(span) >> 64) as u64;
                        let r3: u64 =
                            (u128::from(splitmix_rand(s3)).wrapping_mul(span) >> 64) as u64;
                        unsafe {
                            dst.add(idx).write(r0);
                            dst.add(idx + 1).write(r1);
                            dst.add(idx + 2).write(r2);
                            dst.add(idx + 3).write(r3);
                        }
                        s0 = s0.wrapping_add(inc4);
                        s1 = s1.wrapping_add(inc4);
                        s2 = s2.wrapping_add(inc4);
                        s3 = s3.wrapping_add(inc4);
                        idx += 4;
                    }
                    let mut st: u64 = s0;
                    while idx < count {
                        let r: u64 =
                            (u128::from(splitmix_rand(st)).wrapping_mul(span) >> 64) as u64;
                        unsafe {
                            dst.add(idx).write(r);
                        }
                        st = st.wrapping_add(JITTER_MIX_INC);
                        idx += 1;
                    }
                }
            }
            JitterMode::Equal => {
                let half: u64 = base_ms >> 1;
                let span_u64: u64 = (base_ms - half) + 1;
                #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
                if span_u64 <= u64::from(u32::MAX) {
                    unsafe {
                        fill_jitter_neon_u32::<true>(dst, count, seed, half, span_u64 as u32);
                        out.set_len(count);
                    }
                    return;
                }
                #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
                if span_u64 <= u64::from(u32::MAX) && has_avx2() {
                    unsafe {
                        fill_jitter_avx2_u32::<true>(dst, count, seed, half, span_u64 as u32);
                        out.set_len(count);
                    }
                    return;
                }
                let span: u128 = u128::from(span_u64);
                let inc4: u64 = JITTER_MIX_INC.wrapping_mul(4);
                let mut s0: u64 = seed.wrapping_add(JITTER_MIX_INC);
                let mut s1: u64 = s0.wrapping_add(JITTER_MIX_INC);
                let mut s2: u64 = s1.wrapping_add(JITTER_MIX_INC);
                let mut s3: u64 = s2.wrapping_add(JITTER_MIX_INC);
                let mut idx: usize = 0;
                while idx + 3 < count {
                    let r0: u64 =
                        half + ((u128::from(splitmix_rand(s0)).wrapping_mul(span) >> 64) as u64);
                    let r1: u64 =
                        half + ((u128::from(splitmix_rand(s1)).wrapping_mul(span) >> 64) as u64);
                    let r2: u64 =
                        half + ((u128::from(splitmix_rand(s2)).wrapping_mul(span) >> 64) as u64);
                    let r3: u64 =
                        half + ((u128::from(splitmix_rand(s3)).wrapping_mul(span) >> 64) as u64);
                    unsafe {
                        dst.add(idx).write(r0);
                        dst.add(idx + 1).write(r1);
                        dst.add(idx + 2).write(r2);
                        dst.add(idx + 3).write(r3);
                    }
                    s0 = s0.wrapping_add(inc4);
                    s1 = s1.wrapping_add(inc4);
                    s2 = s2.wrapping_add(inc4);
                    s3 = s3.wrapping_add(inc4);
                    idx += 4;
                }
                let mut st: u64 = s0;
                while idx < count {
                    let r: u64 =
                        half + ((u128::from(splitmix_rand(st)).wrapping_mul(span) >> 64) as u64);
                    unsafe {
                        dst.add(idx).write(r);
                    }
                    st = st.wrapping_add(JITTER_MIX_INC);
                    idx += 1;
                }
            }
            JitterMode::Decorrelated => {
                let lo: u64 = *initial_delay_ms;
                let cap: u64 = (*max_delay_ms).max(lo);
                #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
                if cap <= DECORR_FAST_MAX_CAP {
                    unsafe {
                        fill_decorrelated_neon_u32(dst, count, seed, lo, cap, base_ms.min(cap));
                        out.set_len(count);
                    }
                    return;
                }
                #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
                if cap <= DECORR_FAST_MAX_CAP && has_avx2() {
                    unsafe {
                        fill_decorrelated_avx2_u32(dst, count, seed, lo, cap, base_ms.min(cap));
                        out.set_len(count);
                    }
                    return;
                }
                let mut prev: u64 = base_ms;
                let mut st: u64 = seed;
                let mut idx: usize = 0;
                while idx < count {
                    st = st.wrapping_add(JITTER_MIX_INC);
                    let entropy: u64 = splitmix_rand(st);
                    let hi: u64 = prev.saturating_mul(3);
                    let span: u64 = hi - lo;
                    let val: u64 = lo.saturating_add(rand_inclusive(entropy, span)).min(cap);
                    prev = val;
                    unsafe {
                        dst.add(idx).write(val);
                    }
                    idx += 1;
                }
            }
        }
        unsafe {
            out.set_len(count);
        }
    }

    /// Starts a stateful [`RetrySchedule`] seeded from per-thread wall-clock entropy.
    ///
    /// # Returns
    ///
    /// - `RetrySchedule` - Active retry schedule.
    #[inline(always)]
    pub fn start(&self) -> RetrySchedule {
        self.start_with_seed(next_thread_seed())
    }

    /// Starts a deterministic [`RetrySchedule`] with an explicit PRNG `seed`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Explicit PRNG seed for reproducible jitter.
    ///
    /// # Returns
    ///
    /// - `RetrySchedule` - Active retry schedule.
    #[inline(always)]
    pub fn start_with_seed(&self, seed: u64) -> RetrySchedule {
        let Self {
            initial_delay_ms,
            max_delay_ms,
            total_timeout_ms,
            ..
        } = self;
        let started_at: Option<Instant> = if *total_timeout_ms > 0 {
            Some(Instant::now())
        } else {
            None
        };
        RetrySchedule {
            policy: *self,
            cap_ms: (*max_delay_ms).max(*initial_delay_ms),
            attempts_used: 0,
            prev_delay_ms: *initial_delay_ms,
            rng_state: seed,
            started_at,
        }
    }

    /// Cold retry loop entered only after the initial attempt in [`RetryPolicy::execute_sync`] fails with a retryable error.
    ///
    /// # Arguments
    ///
    /// - `F` - Fallible operation invoked for subsequent attempts.
    /// - `P` - Predicate returning `true` when an error is retryable.
    /// - `E` - Initial retryable error returned by attempt 0.
    /// - `Option<Instant>` - Pre-captured start instant when `total_timeout_ms > 0`.
    ///
    /// # Returns
    ///
    /// - `Result<T, E>` - First `Ok(value)` or the final error when exhausted or non-retryable.
    #[cold]
    #[inline(never)]
    fn execute_sync_retry<T, E, F, P>(
        &self,
        mut operation: F,
        mut is_retryable: P,
        mut last_error: E,
        started_at: Option<Instant>,
    ) -> Result<T, E>
    where
        F: FnMut() -> Result<T, E>,
        P: FnMut(&E) -> bool,
    {
        let Self {
            initial_delay_ms,
            max_delay_ms,
            ..
        } = self;
        let mut schedule: RetrySchedule = RetrySchedule {
            policy: *self,
            cap_ms: (*max_delay_ms).max(*initial_delay_ms),
            attempts_used: 0,
            prev_delay_ms: *initial_delay_ms,
            rng_state: next_thread_seed(),
            started_at,
        };
        loop {
            let Some(delay) = schedule.next_delay() else {
                return Err(last_error);
            };
            if !delay.is_zero() {
                thread::sleep(delay);
            }
            match operation() {
                Ok(value) => return Ok(value),
                Err(error) => {
                    if !is_retryable(&error) {
                        return Err(error);
                    }
                    last_error = error;
                }
            }
        }
    }

    /// Executes a synchronous fallible operation with backoff sleeps until success or retry exhaustion.
    ///
    /// # Arguments
    ///
    /// - `F` - Fallible operation invoked for each attempt.
    /// - `P` - Predicate returning `true` when an error is retryable.
    ///
    /// # Returns
    ///
    /// - `Result<T, E>` - First `Ok(value)` or the final error when exhausted or non-retryable.
    #[inline(always)]
    pub fn execute_sync<T, E, F, P>(&self, mut operation: F, mut is_retryable: P) -> Result<T, E>
    where
        F: FnMut() -> Result<T, E>,
        P: FnMut(&E) -> bool,
    {
        let Self {
            total_timeout_ms, ..
        } = self;
        let started_at: Option<Instant> = if *total_timeout_ms > 0 {
            Some(Instant::now())
        } else {
            None
        };
        match operation() {
            Ok(value) => Ok(value),
            Err(error) => {
                if !is_retryable(&error) {
                    return Err(error);
                }
                self.execute_sync_retry(operation, is_retryable, error, started_at)
            }
        }
    }
}

/// Step-by-step delay computation for [`RetrySchedule`].
impl RetrySchedule {
    /// Computes the next jittered delay in milliseconds assuming `attempts_used < policy.max_retries`.
    ///
    /// # Returns
    ///
    /// - `u64` - Next delay in milliseconds.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn step_jittered_ms_unchecked(&mut self) -> u64 {
        let Self {
            policy,
            cap_ms,
            attempts_used,
            prev_delay_ms,
            rng_state,
            ..
        } = self;
        let attempt: u32 = *attempts_used;
        *attempts_used = attempt + 1;
        let cap: u64 = *cap_ms;
        match policy.jitter {
            JitterMode::Full => {
                let base_ms: u64 = *prev_delay_ms;
                if attempt < 31 {
                    *prev_delay_ms = advance_delay_ms(base_ms, policy.multiplier_tenths, cap);
                }
                let next_state: u64 = (*rng_state).wrapping_add(JITTER_MIX_INC);
                *rng_state = next_state;
                let entropy: u64 = splitmix_rand(next_state);
                rand_inclusive(entropy, base_ms)
            }
            JitterMode::None => {
                let base_ms: u64 = *prev_delay_ms;
                if attempt < 31 {
                    *prev_delay_ms = advance_delay_ms(base_ms, policy.multiplier_tenths, cap);
                }
                base_ms
            }
            JitterMode::Equal => {
                let base_ms: u64 = *prev_delay_ms;
                if attempt < 31 {
                    *prev_delay_ms = advance_delay_ms(base_ms, policy.multiplier_tenths, cap);
                }
                let next_state: u64 = (*rng_state).wrapping_add(JITTER_MIX_INC);
                *rng_state = next_state;
                let entropy: u64 = splitmix_rand(next_state);
                let half: u64 = base_ms >> 1;
                half + rand_inclusive(entropy, base_ms - half)
            }
            JitterMode::Decorrelated => {
                let next_state: u64 = (*rng_state).wrapping_add(JITTER_MIX_INC);
                *rng_state = next_state;
                let entropy: u64 = splitmix_rand(next_state);
                let lo: u64 = policy.initial_delay_ms;
                let hi: u64 = (*prev_delay_ms).saturating_mul(3);
                let span: u64 = hi - lo;
                let sampled: u64 = lo.saturating_add(rand_inclusive(entropy, span));
                let val: u64 = sampled.min(cap);
                *prev_delay_ms = val;
                val
            }
        }
    }

    /// Computes the next jittered delay in milliseconds while advancing `attempts_used` and `rng_state`.
    ///
    /// # Returns
    ///
    /// - `Option<u64>` - Next delay in milliseconds, or `None` when retries are exhausted.
    #[inline(always)]
    fn step_jittered_ms(&mut self) -> Option<u64> {
        let Self {
            policy,
            attempts_used,
            ..
        } = self;
        if *attempts_used >= policy.max_retries {
            return None;
        }
        Some(self.step_jittered_ms_unchecked())
    }

    /// Returns the delay before the next retry, or `None` if retries or total timeout are exhausted.
    ///
    /// # Returns
    ///
    /// - `Option<Duration>` - Backoff duration to sleep before retrying, or `None` to stop.
    #[inline(always)]
    pub fn next_delay(&mut self) -> Option<Duration> {
        let chosen_ms: u64 = self.step_jittered_ms()?;
        let Self {
            policy, started_at, ..
        } = self;
        if let Some(start) = *started_at
            && exceeds_timeout(start, chosen_ms, policy.total_timeout_ms)
        {
            return None;
        }
        Some(Duration::from_millis(chosen_ms))
    }

    /// Returns the delay before the next retry, honoring an optional server `Retry-After` hint.
    ///
    /// # Arguments
    ///
    /// - `Option<Duration>` - Optional minimum delay requested by the remote server.
    ///
    /// # Returns
    ///
    /// - `Option<Duration>` - Effective delay within budget, or `None` if exhausted or past deadline.
    #[inline(always)]
    pub fn next_delay_with_hint(&mut self, retry_after: Option<Duration>) -> Option<Duration> {
        let jittered_ms: u64 = self.step_jittered_ms()?;
        let Self {
            policy, started_at, ..
        } = self;
        let chosen_ms: u64 = match retry_after {
            Some(dur) => {
                let cap: u64 = policy.max_delay_ms.max(policy.initial_delay_ms);
                let hint_ms: u64 = u64::try_from(dur.as_millis())
                    .unwrap_or(policy.max_delay_ms)
                    .min(cap);
                jittered_ms.max(hint_ms)
            }
            None => jittered_ms,
        };
        if let Some(start) = *started_at
            && exceeds_timeout(start, chosen_ms, policy.total_timeout_ms)
        {
            return None;
        }
        Some(Duration::from_millis(chosen_ms))
    }

    /// Appends up to `count` remaining jittered retry delays into cleared `out`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Maximum number of delays to generate.
    /// - `&mut Vec<Duration>` - Reusable output buffer cleared and populated in attempt order.
    #[inline]
    pub fn delay_batch_into(&mut self, count: usize, out: &mut Vec<Duration>) {
        out.clear();
        let rem: usize = self.remaining_attempts() as usize;
        let limit: usize = count.min(rem);
        if limit == 0 {
            return;
        }
        out.reserve(limit);
        let has_timeout: bool = {
            let Self { started_at, .. } = self;
            started_at.is_some()
        };
        if has_timeout {
            let mut idx: usize = 0;
            while idx < limit {
                let Some(delay) = self.next_delay() else {
                    break;
                };
                out.push(delay);
                idx += 1;
            }
            return;
        }
        let Self {
            policy,
            attempts_used,
            prev_delay_ms,
            rng_state,
            ..
        } = self;
        let dst: *mut Duration = out.as_mut_ptr();
        let cap: u64 = policy.max_delay_ms.max(policy.initial_delay_ms);
        let mult: u32 = policy.multiplier_tenths;
        let mut attempt: u32 = *attempts_used;
        let mut base_ms: u64 = *prev_delay_ms;
        let mut st: u64 = *rng_state;
        let mut idx: usize = 0;
        match policy.jitter {
            JitterMode::Full => {
                if mult == 20 && cap < u64::MAX {
                    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
                    if cap <= (i32::MAX as u64) {
                        let neon_consts: (int32x4_t, uint32x4_t, uint32x4_t) = unsafe {
                            (
                                vdupq_n_s32(NEON_DIV_1000_MAGIC),
                                vdupq_n_u32(MILLIS_PER_SEC_U32),
                                vdupq_n_u32(NANOS_PER_MILLI_U32),
                            )
                        };
                        while idx + 3 < limit && attempt + 4 <= 31 && (base_ms << 2) < cap {
                            let b0: u64 = base_ms;
                            let b1: u64 = b0 << 1;
                            let b2: u64 = b0 << 2;
                            let b3: u64 = (b0 << 3).min(cap);
                            base_ms = b3.saturating_add(b3).min(cap);
                            attempt += 4;
                            let s0: u64 = st.wrapping_add(JITTER_MIX_INC);
                            let s1: u64 = s0.wrapping_add(JITTER_MIX_INC);
                            let s2: u64 = s1.wrapping_add(JITTER_MIX_INC);
                            let s3: u64 = s2.wrapping_add(JITTER_MIX_INC);
                            st = s3;
                            let m0: u64 = (u128::from(splitmix_rand(s0))
                                .wrapping_mul(u128::from(b0 + 1))
                                >> 64) as u64;
                            let m1: u64 = (u128::from(splitmix_rand(s1))
                                .wrapping_mul(u128::from(b1 + 1))
                                >> 64) as u64;
                            let m2: u64 = (u128::from(splitmix_rand(s2))
                                .wrapping_mul(u128::from(b2 + 1))
                                >> 64) as u64;
                            let m3: u64 = (u128::from(splitmix_rand(s3))
                                .wrapping_mul(u128::from(b3 + 1))
                                >> 64) as u64;
                            unsafe {
                                let (sa, na): (uint32x4_t, uint32x4_t) =
                                    compute_durations_ms_quad_neon((m0, m1, m2, m3), neon_consts);
                                write_durations_quad_neon(dst.add(idx), sa, na);
                            }
                            idx += 4;
                        }
                    }
                    #[cfg(all(target_arch = "x86_64", target_endian = "little"))]
                    if cap <= (i32::MAX as u64) {
                        let sse2_consts: (__m128i, __m128i, __m128i) = unsafe {
                            (
                                _mm_set1_epi32(SSE2_DIV_1000_MAGIC as i32),
                                _mm_set1_epi32(MILLIS_PER_SEC_U32 as i32),
                                _mm_set1_epi32(NANOS_PER_MILLI_U32 as i32),
                            )
                        };
                        while idx + 3 < limit && attempt + 4 <= 31 && (base_ms << 2) < cap {
                            let b0: u64 = base_ms;
                            let b1: u64 = b0 << 1;
                            let b2: u64 = b0 << 2;
                            let b3: u64 = (b0 << 3).min(cap);
                            base_ms = b3.saturating_add(b3).min(cap);
                            attempt += 4;
                            let s0: u64 = st.wrapping_add(JITTER_MIX_INC);
                            let s1: u64 = s0.wrapping_add(JITTER_MIX_INC);
                            let s2: u64 = s1.wrapping_add(JITTER_MIX_INC);
                            let s3: u64 = s2.wrapping_add(JITTER_MIX_INC);
                            st = s3;
                            let m0: u64 = (u128::from(splitmix_rand(s0))
                                .wrapping_mul(u128::from(b0 + 1))
                                >> 64) as u64;
                            let m1: u64 = (u128::from(splitmix_rand(s1))
                                .wrapping_mul(u128::from(b1 + 1))
                                >> 64) as u64;
                            let m2: u64 = (u128::from(splitmix_rand(s2))
                                .wrapping_mul(u128::from(b2 + 1))
                                >> 64) as u64;
                            let m3: u64 = (u128::from(splitmix_rand(s3))
                                .wrapping_mul(u128::from(b3 + 1))
                                >> 64) as u64;
                            unsafe {
                                write_durations_ms_quad_sse2(
                                    dst.add(idx),
                                    (m0, m1, m2, m3),
                                    sse2_consts,
                                );
                            }
                            idx += 4;
                        }
                    }
                    while idx < limit && attempt < 31 && base_ms < cap {
                        let cur_base: u64 = base_ms;
                        base_ms = cur_base.saturating_add(cur_base).min(cap);
                        attempt += 1;
                        st = st.wrapping_add(JITTER_MIX_INC);
                        let ms: u64 = (u128::from(splitmix_rand(st))
                            .wrapping_mul(u128::from(cur_base + 1))
                            >> 64) as u64;
                        unsafe {
                            dst.add(idx).write(Duration::from_millis(ms));
                        }
                        idx += 1;
                    }
                } else if mult == 15 && cap <= (i32::MAX as u64) {
                    idx = unsafe {
                        fill_full_ramp_15x_simd(
                            dst,
                            limit,
                            cap,
                            &mut attempt,
                            &mut base_ms,
                            &mut st,
                        )
                    };
                } else if mult != 10 {
                    while idx < limit && attempt < 31 && base_ms < cap {
                        let cur_base: u64 = base_ms;
                        base_ms = advance_delay_ms(cur_base, mult, cap);
                        attempt += 1;
                        st = st.wrapping_add(JITTER_MIX_INC);
                        let ms: u64 = rand_inclusive(splitmix_rand(st), cur_base);
                        unsafe {
                            dst.add(idx).write(Duration::from_millis(ms));
                        }
                        idx += 1;
                    }
                }
                if idx < limit {
                    let plateau: u64 = base_ms;
                    let rem_n: usize = limit - idx;
                    if plateau < u64::MAX {
                        let span: u128 = u128::from(plateau + 1);
                        let inc4: u64 = JITTER_MIX_INC.wrapping_mul(4);
                        let mut s0: u64 = st.wrapping_add(JITTER_MIX_INC);
                        let mut s1: u64 = s0.wrapping_add(JITTER_MIX_INC);
                        let mut s2: u64 = s1.wrapping_add(JITTER_MIX_INC);
                        let mut s3: u64 = s2.wrapping_add(JITTER_MIX_INC);
                        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
                        if plateau <= (i32::MAX as u64) {
                            let neon_consts: (int32x4_t, uint32x4_t, uint32x4_t) = unsafe {
                                (
                                    vdupq_n_s32(NEON_DIV_1000_MAGIC),
                                    vdupq_n_u32(MILLIS_PER_SEC_U32),
                                    vdupq_n_u32(NANOS_PER_MILLI_U32),
                                )
                            };
                            while idx + 7 < limit {
                                let m0: u64 =
                                    (u128::from(splitmix_rand(s0)).wrapping_mul(span) >> 64) as u64;
                                let m1: u64 =
                                    (u128::from(splitmix_rand(s1)).wrapping_mul(span) >> 64) as u64;
                                let m2: u64 =
                                    (u128::from(splitmix_rand(s2)).wrapping_mul(span) >> 64) as u64;
                                let m3: u64 =
                                    (u128::from(splitmix_rand(s3)).wrapping_mul(span) >> 64) as u64;
                                let (sa, na): (uint32x4_t, uint32x4_t) = unsafe {
                                    compute_durations_ms_quad_neon((m0, m1, m2, m3), neon_consts)
                                };
                                s0 = s0.wrapping_add(inc4);
                                s1 = s1.wrapping_add(inc4);
                                s2 = s2.wrapping_add(inc4);
                                s3 = s3.wrapping_add(inc4);
                                let m4: u64 =
                                    (u128::from(splitmix_rand(s0)).wrapping_mul(span) >> 64) as u64;
                                let m5: u64 =
                                    (u128::from(splitmix_rand(s1)).wrapping_mul(span) >> 64) as u64;
                                let m6: u64 =
                                    (u128::from(splitmix_rand(s2)).wrapping_mul(span) >> 64) as u64;
                                let m7: u64 =
                                    (u128::from(splitmix_rand(s3)).wrapping_mul(span) >> 64) as u64;
                                let (sb, nb): (uint32x4_t, uint32x4_t) = unsafe {
                                    compute_durations_ms_quad_neon((m4, m5, m6, m7), neon_consts)
                                };
                                s0 = s0.wrapping_add(inc4);
                                s1 = s1.wrapping_add(inc4);
                                s2 = s2.wrapping_add(inc4);
                                s3 = s3.wrapping_add(inc4);
                                unsafe {
                                    write_durations_quad_neon(dst.add(idx), sa, na);
                                    write_durations_quad_neon(dst.add(idx + 4), sb, nb);
                                }
                                idx += 8;
                            }
                            while idx + 3 < limit {
                                let m0: u64 =
                                    (u128::from(splitmix_rand(s0)).wrapping_mul(span) >> 64) as u64;
                                let m1: u64 =
                                    (u128::from(splitmix_rand(s1)).wrapping_mul(span) >> 64) as u64;
                                let m2: u64 =
                                    (u128::from(splitmix_rand(s2)).wrapping_mul(span) >> 64) as u64;
                                let m3: u64 =
                                    (u128::from(splitmix_rand(s3)).wrapping_mul(span) >> 64) as u64;
                                unsafe {
                                    let (sa, na): (uint32x4_t, uint32x4_t) =
                                        compute_durations_ms_quad_neon(
                                            (m0, m1, m2, m3),
                                            neon_consts,
                                        );
                                    write_durations_quad_neon(dst.add(idx), sa, na);
                                }
                                s0 = s0.wrapping_add(inc4);
                                s1 = s1.wrapping_add(inc4);
                                s2 = s2.wrapping_add(inc4);
                                s3 = s3.wrapping_add(inc4);
                                idx += 4;
                            }
                        }
                        #[cfg(all(target_arch = "x86_64", target_endian = "little"))]
                        if plateau <= (i32::MAX as u64) {
                            let sse2_consts: (__m128i, __m128i, __m128i) = unsafe {
                                (
                                    _mm_set1_epi32(SSE2_DIV_1000_MAGIC as i32),
                                    _mm_set1_epi32(MILLIS_PER_SEC_U32 as i32),
                                    _mm_set1_epi32(NANOS_PER_MILLI_U32 as i32),
                                )
                            };
                            while idx + 3 < limit {
                                let m0: u64 =
                                    (u128::from(splitmix_rand(s0)).wrapping_mul(span) >> 64) as u64;
                                let m1: u64 =
                                    (u128::from(splitmix_rand(s1)).wrapping_mul(span) >> 64) as u64;
                                let m2: u64 =
                                    (u128::from(splitmix_rand(s2)).wrapping_mul(span) >> 64) as u64;
                                let m3: u64 =
                                    (u128::from(splitmix_rand(s3)).wrapping_mul(span) >> 64) as u64;
                                unsafe {
                                    write_durations_ms_quad_sse2(
                                        dst.add(idx),
                                        (m0, m1, m2, m3),
                                        sse2_consts,
                                    );
                                }
                                s0 = s0.wrapping_add(inc4);
                                s1 = s1.wrapping_add(inc4);
                                s2 = s2.wrapping_add(inc4);
                                s3 = s3.wrapping_add(inc4);
                                idx += 4;
                            }
                        }
                        while idx + 3 < limit {
                            let m0: u64 =
                                (u128::from(splitmix_rand(s0)).wrapping_mul(span) >> 64) as u64;
                            let m1: u64 =
                                (u128::from(splitmix_rand(s1)).wrapping_mul(span) >> 64) as u64;
                            let m2: u64 =
                                (u128::from(splitmix_rand(s2)).wrapping_mul(span) >> 64) as u64;
                            let m3: u64 =
                                (u128::from(splitmix_rand(s3)).wrapping_mul(span) >> 64) as u64;
                            unsafe {
                                dst.add(idx).write(Duration::from_millis(m0));
                                dst.add(idx + 1).write(Duration::from_millis(m1));
                                dst.add(idx + 2).write(Duration::from_millis(m2));
                                dst.add(idx + 3).write(Duration::from_millis(m3));
                            }
                            s0 = s0.wrapping_add(inc4);
                            s1 = s1.wrapping_add(inc4);
                            s2 = s2.wrapping_add(inc4);
                            s3 = s3.wrapping_add(inc4);
                            idx += 4;
                        }
                        st = s0.wrapping_sub(JITTER_MIX_INC);
                    }
                    while idx < limit {
                        st = st.wrapping_add(JITTER_MIX_INC);
                        let ms: u64 = rand_inclusive(splitmix_rand(st), plateau);
                        unsafe {
                            dst.add(idx).write(Duration::from_millis(ms));
                        }
                        idx += 1;
                    }
                    attempt += rem_n as u32;
                }
            }
            JitterMode::None => {
                if mult == 20 && cap <= (i32::MAX as u64) {
                    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
                    {
                        let neon_consts: (int32x4_t, uint32x4_t, uint32x4_t) = unsafe {
                            (
                                vdupq_n_s32(NEON_DIV_1000_MAGIC),
                                vdupq_n_u32(MILLIS_PER_SEC_U32),
                                vdupq_n_u32(NANOS_PER_MILLI_U32),
                            )
                        };
                        while idx + 3 < limit && attempt + 4 <= 31 && (base_ms << 2) < cap {
                            let b0: u64 = base_ms;
                            let b1: u64 = b0 << 1;
                            let b2: u64 = b0 << 2;
                            let b3: u64 = (b0 << 3).min(cap);
                            base_ms = b3.saturating_add(b3).min(cap);
                            attempt += 4;
                            unsafe {
                                let (sa, na): (uint32x4_t, uint32x4_t) =
                                    compute_durations_ms_quad_neon((b0, b1, b2, b3), neon_consts);
                                write_durations_quad_neon(dst.add(idx), sa, na);
                            }
                            idx += 4;
                        }
                    }
                    #[cfg(all(target_arch = "x86_64", target_endian = "little"))]
                    {
                        let sse2_consts: (__m128i, __m128i, __m128i) = unsafe {
                            (
                                _mm_set1_epi32(SSE2_DIV_1000_MAGIC as i32),
                                _mm_set1_epi32(MILLIS_PER_SEC_U32 as i32),
                                _mm_set1_epi32(NANOS_PER_MILLI_U32 as i32),
                            )
                        };
                        while idx + 3 < limit && attempt + 4 <= 31 && (base_ms << 2) < cap {
                            let b0: u64 = base_ms;
                            let b1: u64 = b0 << 1;
                            let b2: u64 = b0 << 2;
                            let b3: u64 = (b0 << 3).min(cap);
                            base_ms = b3.saturating_add(b3).min(cap);
                            attempt += 4;
                            unsafe {
                                write_durations_ms_quad_sse2(
                                    dst.add(idx),
                                    (b0, b1, b2, b3),
                                    sse2_consts,
                                );
                            }
                            idx += 4;
                        }
                    }
                } else if mult == 15 && cap <= (i32::MAX as u64) {
                    idx = unsafe {
                        fill_none_ramp_15x_simd(dst, limit, cap, &mut attempt, &mut base_ms)
                    };
                }
                if mult != 10 {
                    while idx < limit && attempt < 31 && base_ms < cap {
                        let cur_base: u64 = base_ms;
                        base_ms = advance_delay_ms(cur_base, mult, cap);
                        attempt += 1;
                        unsafe {
                            dst.add(idx).write(Duration::from_millis(cur_base));
                        }
                        idx += 1;
                    }
                }
                if idx < limit {
                    let rem_n: usize = limit - idx;
                    let fill_val: Duration = Duration::from_millis(base_ms);
                    unsafe {
                        slice::from_raw_parts_mut(dst.add(idx), rem_n).fill(fill_val);
                    }
                    attempt += rem_n as u32;
                }
            }
            JitterMode::Equal => {
                if mult == 20 && cap < u64::MAX {
                    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
                    if cap <= (i32::MAX as u64) {
                        let neon_consts: (int32x4_t, uint32x4_t, uint32x4_t) = unsafe {
                            (
                                vdupq_n_s32(NEON_DIV_1000_MAGIC),
                                vdupq_n_u32(MILLIS_PER_SEC_U32),
                                vdupq_n_u32(NANOS_PER_MILLI_U32),
                            )
                        };
                        while idx + 3 < limit && attempt + 4 <= 31 && (base_ms << 2) < cap {
                            let b0: u64 = base_ms;
                            let b1: u64 = b0 << 1;
                            let b2: u64 = b0 << 2;
                            let b3: u64 = (b0 << 3).min(cap);
                            base_ms = b3.saturating_add(b3).min(cap);
                            attempt += 4;
                            let s0: u64 = st.wrapping_add(JITTER_MIX_INC);
                            let s1: u64 = s0.wrapping_add(JITTER_MIX_INC);
                            let s2: u64 = s1.wrapping_add(JITTER_MIX_INC);
                            let s3: u64 = s2.wrapping_add(JITTER_MIX_INC);
                            st = s3;
                            let h0: u64 = b0 >> 1;
                            let h1: u64 = b1 >> 1;
                            let h2: u64 = b2 >> 1;
                            let h3: u64 = b3 >> 1;
                            let m0: u64 = h0
                                + (u128::from(splitmix_rand(s0))
                                    .wrapping_mul(u128::from((b0 - h0) + 1))
                                    >> 64) as u64;
                            let m1: u64 = h1
                                + (u128::from(splitmix_rand(s1))
                                    .wrapping_mul(u128::from((b1 - h1) + 1))
                                    >> 64) as u64;
                            let m2: u64 = h2
                                + (u128::from(splitmix_rand(s2))
                                    .wrapping_mul(u128::from((b2 - h2) + 1))
                                    >> 64) as u64;
                            let m3: u64 = h3
                                + (u128::from(splitmix_rand(s3))
                                    .wrapping_mul(u128::from((b3 - h3) + 1))
                                    >> 64) as u64;
                            unsafe {
                                let (sa, na): (uint32x4_t, uint32x4_t) =
                                    compute_durations_ms_quad_neon((m0, m1, m2, m3), neon_consts);
                                write_durations_quad_neon(dst.add(idx), sa, na);
                            }
                            idx += 4;
                        }
                    }
                    #[cfg(all(target_arch = "x86_64", target_endian = "little"))]
                    if cap <= (i32::MAX as u64) {
                        let sse2_consts: (__m128i, __m128i, __m128i) = unsafe {
                            (
                                _mm_set1_epi32(SSE2_DIV_1000_MAGIC as i32),
                                _mm_set1_epi32(MILLIS_PER_SEC_U32 as i32),
                                _mm_set1_epi32(NANOS_PER_MILLI_U32 as i32),
                            )
                        };
                        while idx + 3 < limit && attempt + 4 <= 31 && (base_ms << 2) < cap {
                            let b0: u64 = base_ms;
                            let b1: u64 = b0 << 1;
                            let b2: u64 = b0 << 2;
                            let b3: u64 = (b0 << 3).min(cap);
                            base_ms = b3.saturating_add(b3).min(cap);
                            attempt += 4;
                            let s0: u64 = st.wrapping_add(JITTER_MIX_INC);
                            let s1: u64 = s0.wrapping_add(JITTER_MIX_INC);
                            let s2: u64 = s1.wrapping_add(JITTER_MIX_INC);
                            let s3: u64 = s2.wrapping_add(JITTER_MIX_INC);
                            st = s3;
                            let h0: u64 = b0 >> 1;
                            let h1: u64 = b1 >> 1;
                            let h2: u64 = b2 >> 1;
                            let h3: u64 = b3 >> 1;
                            let m0: u64 = h0
                                + (u128::from(splitmix_rand(s0))
                                    .wrapping_mul(u128::from((b0 - h0) + 1))
                                    >> 64) as u64;
                            let m1: u64 = h1
                                + (u128::from(splitmix_rand(s1))
                                    .wrapping_mul(u128::from((b1 - h1) + 1))
                                    >> 64) as u64;
                            let m2: u64 = h2
                                + (u128::from(splitmix_rand(s2))
                                    .wrapping_mul(u128::from((b2 - h2) + 1))
                                    >> 64) as u64;
                            let m3: u64 = h3
                                + (u128::from(splitmix_rand(s3))
                                    .wrapping_mul(u128::from((b3 - h3) + 1))
                                    >> 64) as u64;
                            unsafe {
                                write_durations_ms_quad_sse2(
                                    dst.add(idx),
                                    (m0, m1, m2, m3),
                                    sse2_consts,
                                );
                            }
                            idx += 4;
                        }
                    }
                } else if mult == 15 && cap <= (i32::MAX as u64) {
                    idx = unsafe {
                        fill_equal_ramp_15x_simd(
                            dst,
                            limit,
                            cap,
                            &mut attempt,
                            &mut base_ms,
                            &mut st,
                        )
                    };
                }
                if mult != 10 {
                    while idx < limit && attempt < 31 && base_ms < cap {
                        let cur_base: u64 = base_ms;
                        base_ms = advance_delay_ms(cur_base, mult, cap);
                        attempt += 1;
                        st = st.wrapping_add(JITTER_MIX_INC);
                        let half: u64 = cur_base >> 1;
                        let ms: u64 = half + rand_inclusive(splitmix_rand(st), cur_base - half);
                        unsafe {
                            dst.add(idx).write(Duration::from_millis(ms));
                        }
                        idx += 1;
                    }
                }
                if idx < limit {
                    let plateau: u64 = base_ms;
                    let half: u64 = plateau >> 1;
                    let span: u128 = u128::from((plateau - half) + 1);
                    let rem_n: usize = limit - idx;
                    let inc4: u64 = JITTER_MIX_INC.wrapping_mul(4);
                    let mut s0: u64 = st.wrapping_add(JITTER_MIX_INC);
                    let mut s1: u64 = s0.wrapping_add(JITTER_MIX_INC);
                    let mut s2: u64 = s1.wrapping_add(JITTER_MIX_INC);
                    let mut s3: u64 = s2.wrapping_add(JITTER_MIX_INC);
                    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
                    if plateau <= (i32::MAX as u64) {
                        let neon_consts: (int32x4_t, uint32x4_t, uint32x4_t) = unsafe {
                            (
                                vdupq_n_s32(NEON_DIV_1000_MAGIC),
                                vdupq_n_u32(MILLIS_PER_SEC_U32),
                                vdupq_n_u32(NANOS_PER_MILLI_U32),
                            )
                        };
                        while idx + 7 < limit {
                            let m0: u64 = half
                                + (u128::from(splitmix_rand(s0)).wrapping_mul(span) >> 64) as u64;
                            let m1: u64 = half
                                + (u128::from(splitmix_rand(s1)).wrapping_mul(span) >> 64) as u64;
                            let m2: u64 = half
                                + (u128::from(splitmix_rand(s2)).wrapping_mul(span) >> 64) as u64;
                            let m3: u64 = half
                                + (u128::from(splitmix_rand(s3)).wrapping_mul(span) >> 64) as u64;
                            let (sa, na): (uint32x4_t, uint32x4_t) = unsafe {
                                compute_durations_ms_quad_neon((m0, m1, m2, m3), neon_consts)
                            };
                            s0 = s0.wrapping_add(inc4);
                            s1 = s1.wrapping_add(inc4);
                            s2 = s2.wrapping_add(inc4);
                            s3 = s3.wrapping_add(inc4);
                            let m4: u64 = half
                                + (u128::from(splitmix_rand(s0)).wrapping_mul(span) >> 64) as u64;
                            let m5: u64 = half
                                + (u128::from(splitmix_rand(s1)).wrapping_mul(span) >> 64) as u64;
                            let m6: u64 = half
                                + (u128::from(splitmix_rand(s2)).wrapping_mul(span) >> 64) as u64;
                            let m7: u64 = half
                                + (u128::from(splitmix_rand(s3)).wrapping_mul(span) >> 64) as u64;
                            let (sb, nb): (uint32x4_t, uint32x4_t) = unsafe {
                                compute_durations_ms_quad_neon((m4, m5, m6, m7), neon_consts)
                            };
                            s0 = s0.wrapping_add(inc4);
                            s1 = s1.wrapping_add(inc4);
                            s2 = s2.wrapping_add(inc4);
                            s3 = s3.wrapping_add(inc4);
                            unsafe {
                                write_durations_quad_neon(dst.add(idx), sa, na);
                                write_durations_quad_neon(dst.add(idx + 4), sb, nb);
                            }
                            idx += 8;
                        }
                        while idx + 3 < limit {
                            let m0: u64 = half
                                + (u128::from(splitmix_rand(s0)).wrapping_mul(span) >> 64) as u64;
                            let m1: u64 = half
                                + (u128::from(splitmix_rand(s1)).wrapping_mul(span) >> 64) as u64;
                            let m2: u64 = half
                                + (u128::from(splitmix_rand(s2)).wrapping_mul(span) >> 64) as u64;
                            let m3: u64 = half
                                + (u128::from(splitmix_rand(s3)).wrapping_mul(span) >> 64) as u64;
                            unsafe {
                                let (sa, na): (uint32x4_t, uint32x4_t) =
                                    compute_durations_ms_quad_neon((m0, m1, m2, m3), neon_consts);
                                write_durations_quad_neon(dst.add(idx), sa, na);
                            }
                            s0 = s0.wrapping_add(inc4);
                            s1 = s1.wrapping_add(inc4);
                            s2 = s2.wrapping_add(inc4);
                            s3 = s3.wrapping_add(inc4);
                            idx += 4;
                        }
                    }
                    #[cfg(all(target_arch = "x86_64", target_endian = "little"))]
                    if plateau <= (i32::MAX as u64) {
                        let sse2_consts: (__m128i, __m128i, __m128i) = unsafe {
                            (
                                _mm_set1_epi32(SSE2_DIV_1000_MAGIC as i32),
                                _mm_set1_epi32(MILLIS_PER_SEC_U32 as i32),
                                _mm_set1_epi32(NANOS_PER_MILLI_U32 as i32),
                            )
                        };
                        while idx + 3 < limit {
                            let m0: u64 = half
                                + (u128::from(splitmix_rand(s0)).wrapping_mul(span) >> 64) as u64;
                            let m1: u64 = half
                                + (u128::from(splitmix_rand(s1)).wrapping_mul(span) >> 64) as u64;
                            let m2: u64 = half
                                + (u128::from(splitmix_rand(s2)).wrapping_mul(span) >> 64) as u64;
                            let m3: u64 = half
                                + (u128::from(splitmix_rand(s3)).wrapping_mul(span) >> 64) as u64;
                            unsafe {
                                write_durations_ms_quad_sse2(
                                    dst.add(idx),
                                    (m0, m1, m2, m3),
                                    sse2_consts,
                                );
                            }
                            s0 = s0.wrapping_add(inc4);
                            s1 = s1.wrapping_add(inc4);
                            s2 = s2.wrapping_add(inc4);
                            s3 = s3.wrapping_add(inc4);
                            idx += 4;
                        }
                    }
                    while idx + 3 < limit {
                        let m0: u64 =
                            half + (u128::from(splitmix_rand(s0)).wrapping_mul(span) >> 64) as u64;
                        let m1: u64 =
                            half + (u128::from(splitmix_rand(s1)).wrapping_mul(span) >> 64) as u64;
                        let m2: u64 =
                            half + (u128::from(splitmix_rand(s2)).wrapping_mul(span) >> 64) as u64;
                        let m3: u64 =
                            half + (u128::from(splitmix_rand(s3)).wrapping_mul(span) >> 64) as u64;
                        unsafe {
                            dst.add(idx).write(Duration::from_millis(m0));
                            dst.add(idx + 1).write(Duration::from_millis(m1));
                            dst.add(idx + 2).write(Duration::from_millis(m2));
                            dst.add(idx + 3).write(Duration::from_millis(m3));
                        }
                        s0 = s0.wrapping_add(inc4);
                        s1 = s1.wrapping_add(inc4);
                        s2 = s2.wrapping_add(inc4);
                        s3 = s3.wrapping_add(inc4);
                        idx += 4;
                    }
                    st = s0.wrapping_sub(JITTER_MIX_INC);
                    while idx < limit {
                        st = st.wrapping_add(JITTER_MIX_INC);
                        let ms: u64 =
                            half + (u128::from(splitmix_rand(st)).wrapping_mul(span) >> 64) as u64;
                        unsafe {
                            dst.add(idx).write(Duration::from_millis(ms));
                        }
                        idx += 1;
                    }
                    attempt += rem_n as u32;
                }
            }
            JitterMode::Decorrelated => {
                let lo: u64 = policy.initial_delay_ms;
                #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
                #[cfg(target_endian = "little")]
                if cap <= (i32::MAX as u64) {
                    #[cfg(target_arch = "aarch64")]
                    let neon_consts: (int32x4_t, uint32x4_t, uint32x4_t) = unsafe {
                        (
                            vdupq_n_s32(NEON_DIV_1000_MAGIC),
                            vdupq_n_u32(MILLIS_PER_SEC_U32),
                            vdupq_n_u32(NANOS_PER_MILLI_U32),
                        )
                    };
                    #[cfg(target_arch = "x86_64")]
                    let sse2_consts: (__m128i, __m128i, __m128i) = unsafe {
                        (
                            _mm_set1_epi32(SSE2_DIV_1000_MAGIC as i32),
                            _mm_set1_epi32(MILLIS_PER_SEC_U32 as i32),
                            _mm_set1_epi32(NANOS_PER_MILLI_U32 as i32),
                        )
                    };
                    let inc4: u64 = JITTER_MIX_INC.wrapping_mul(4);
                    let mut s0: u64 = st.wrapping_add(JITTER_MIX_INC);
                    let mut s1: u64 = s0.wrapping_add(JITTER_MIX_INC);
                    let mut s2: u64 = s1.wrapping_add(JITTER_MIX_INC);
                    let mut s3: u64 = s2.wrapping_add(JITTER_MIX_INC);
                    let c_bias: u64 = lo.wrapping_mul(2).wrapping_add(1);
                    let max_d: u64 = cap - lo;
                    let max_span: u64 = max_d * 3 + c_bias;
                    let mut span: u64 = (base_ms - lo) * 3 + c_bias;
                    let mut last_d: u64 = base_ms - lo;
                    #[cfg(target_arch = "aarch64")]
                    while idx + 7 < limit {
                        let e0: u128 = u128::from(splitmix_rand(s0));
                        let e1: u128 = u128::from(splitmix_rand(s1));
                        let e2: u128 = u128::from(splitmix_rand(s2));
                        let e3: u128 = u128::from(splitmix_rand(s3));
                        s0 = s0.wrapping_add(inc4);
                        s1 = s1.wrapping_add(inc4);
                        s2 = s2.wrapping_add(inc4);
                        s3 = s3.wrapping_add(inc4);
                        let r0: u64 = (e0.wrapping_mul(u128::from(span)) >> 64) as u64;
                        let d0: u64 = r0.min(max_d);
                        span = r0.wrapping_mul(3).wrapping_add(c_bias).min(max_span);
                        let r1: u64 = (e1.wrapping_mul(u128::from(span)) >> 64) as u64;
                        let d1: u64 = r1.min(max_d);
                        span = r1.wrapping_mul(3).wrapping_add(c_bias).min(max_span);
                        let r2: u64 = (e2.wrapping_mul(u128::from(span)) >> 64) as u64;
                        let d2: u64 = r2.min(max_d);
                        span = r2.wrapping_mul(3).wrapping_add(c_bias).min(max_span);
                        let r3: u64 = (e3.wrapping_mul(u128::from(span)) >> 64) as u64;
                        let d3: u64 = r3.min(max_d);
                        span = r3.wrapping_mul(3).wrapping_add(c_bias).min(max_span);
                        let (sa, na): (uint32x4_t, uint32x4_t) = unsafe {
                            compute_durations_ms_quad_neon(
                                (lo + d0, lo + d1, lo + d2, lo + d3),
                                neon_consts,
                            )
                        };
                        let e4: u128 = u128::from(splitmix_rand(s0));
                        let e5: u128 = u128::from(splitmix_rand(s1));
                        let e6: u128 = u128::from(splitmix_rand(s2));
                        let e7: u128 = u128::from(splitmix_rand(s3));
                        s0 = s0.wrapping_add(inc4);
                        s1 = s1.wrapping_add(inc4);
                        s2 = s2.wrapping_add(inc4);
                        s3 = s3.wrapping_add(inc4);
                        let r4: u64 = (e4.wrapping_mul(u128::from(span)) >> 64) as u64;
                        let d4: u64 = r4.min(max_d);
                        span = r4.wrapping_mul(3).wrapping_add(c_bias).min(max_span);
                        let r5: u64 = (e5.wrapping_mul(u128::from(span)) >> 64) as u64;
                        let d5: u64 = r5.min(max_d);
                        span = r5.wrapping_mul(3).wrapping_add(c_bias).min(max_span);
                        let r6: u64 = (e6.wrapping_mul(u128::from(span)) >> 64) as u64;
                        let d6: u64 = r6.min(max_d);
                        span = r6.wrapping_mul(3).wrapping_add(c_bias).min(max_span);
                        let r7: u64 = (e7.wrapping_mul(u128::from(span)) >> 64) as u64;
                        let d7: u64 = r7.min(max_d);
                        span = r7.wrapping_mul(3).wrapping_add(c_bias).min(max_span);
                        let (sb, nb): (uint32x4_t, uint32x4_t) = unsafe {
                            compute_durations_ms_quad_neon(
                                (lo + d4, lo + d5, lo + d6, lo + d7),
                                neon_consts,
                            )
                        };
                        last_d = d7;
                        unsafe {
                            write_durations_quad_neon(dst.add(idx), sa, na);
                            write_durations_quad_neon(dst.add(idx + 4), sb, nb);
                        }
                        idx += 8;
                    }
                    while idx + 3 < limit {
                        let e0: u128 = u128::from(splitmix_rand(s0));
                        let e1: u128 = u128::from(splitmix_rand(s1));
                        let e2: u128 = u128::from(splitmix_rand(s2));
                        let e3: u128 = u128::from(splitmix_rand(s3));
                        s0 = s0.wrapping_add(inc4);
                        s1 = s1.wrapping_add(inc4);
                        s2 = s2.wrapping_add(inc4);
                        s3 = s3.wrapping_add(inc4);
                        let r0: u64 = (e0.wrapping_mul(u128::from(span)) >> 64) as u64;
                        let d0: u64 = r0.min(max_d);
                        span = r0.wrapping_mul(3).wrapping_add(c_bias).min(max_span);
                        let r1: u64 = (e1.wrapping_mul(u128::from(span)) >> 64) as u64;
                        let d1: u64 = r1.min(max_d);
                        span = r1.wrapping_mul(3).wrapping_add(c_bias).min(max_span);
                        let r2: u64 = (e2.wrapping_mul(u128::from(span)) >> 64) as u64;
                        let d2: u64 = r2.min(max_d);
                        span = r2.wrapping_mul(3).wrapping_add(c_bias).min(max_span);
                        let r3: u64 = (e3.wrapping_mul(u128::from(span)) >> 64) as u64;
                        let d3: u64 = r3.min(max_d);
                        span = r3.wrapping_mul(3).wrapping_add(c_bias).min(max_span);
                        last_d = d3;
                        #[cfg(target_arch = "aarch64")]
                        unsafe {
                            let (sa, na): (uint32x4_t, uint32x4_t) = compute_durations_ms_quad_neon(
                                (lo + d0, lo + d1, lo + d2, lo + d3),
                                neon_consts,
                            );
                            write_durations_quad_neon(dst.add(idx), sa, na);
                        }
                        #[cfg(target_arch = "x86_64")]
                        unsafe {
                            write_durations_ms_quad_sse2(
                                dst.add(idx),
                                (lo + d0, lo + d1, lo + d2, lo + d3),
                                sse2_consts,
                            );
                        }
                        idx += 4;
                    }
                    base_ms = lo + last_d;
                    st = s0.wrapping_sub(JITTER_MIX_INC);
                    attempt += idx as u32;
                }
                while idx < limit {
                    st = st.wrapping_add(JITTER_MIX_INC);
                    let entropy: u64 = splitmix_rand(st);
                    let hi: u64 = base_ms.saturating_mul(3);
                    let span: u64 = hi - lo;
                    let val: u64 = lo.saturating_add(rand_inclusive(entropy, span)).min(cap);
                    base_ms = val;
                    attempt += 1;
                    unsafe {
                        dst.add(idx).write(Duration::from_millis(val));
                    }
                    idx += 1;
                }
            }
        }
        *attempts_used = attempt;
        *prev_delay_ms = base_ms;
        *rng_state = st;
        unsafe {
            out.set_len(limit);
        }
    }

    /// Returns the number of retries consumed so far.
    ///
    /// # Returns
    ///
    /// - `u32` - Consumed retry count.
    #[inline(always)]
    pub fn attempts_used(&self) -> u32 {
        let Self { attempts_used, .. } = self;
        *attempts_used
    }

    /// Returns the number of retry attempts remaining under this schedule's policy.
    ///
    /// # Returns
    ///
    /// - `u32` - Remaining retry count.
    #[inline(always)]
    pub const fn remaining_attempts(&self) -> u32 {
        let Self {
            policy,
            attempts_used,
            ..
        } = self;
        policy.max_retries.saturating_sub(*attempts_used)
    }

    /// Resets attempt counter, previous delay, and timeout start instant to reuse this schedule.
    #[inline(always)]
    pub fn reset(&mut self) {
        let Self {
            policy,
            attempts_used,
            prev_delay_ms,
            started_at,
            ..
        } = self;
        *attempts_used = 0;
        *prev_delay_ms = policy.initial_delay_ms;
        *started_at = if policy.total_timeout_ms > 0 {
            Some(Instant::now())
        } else {
            None
        };
    }
}

/// Iterates over scheduled backoff delays until exhausted or past total timeout.
impl Iterator for RetrySchedule {
    type Item = Duration;

    /// Returns the next backoff delay from [`RetrySchedule::next_delay`].
    ///
    /// # Returns
    ///
    /// - `Option<Self::Item>` - Next backoff duration, or `None` when retries are exhausted.
    #[inline(always)]
    fn next(&mut self) -> Option<Self::Item> {
        self.next_delay()
    }
}
