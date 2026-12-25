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
        if *multiplier_tenths == 15 {
            for _ in 0..shift {
                delay = delay.saturating_add(delay >> 1);
                if delay >= cap {
                    return cap;
                }
            }
            return delay;
        }
        let mult: u64 = u64::from(*multiplier_tenths);
        for _ in 0..shift {
            delay = advance_delay_general_ms(delay, mult, cap);
            if delay >= cap {
                return cap;
            }
        }
        delay
    }

    /// Starts a stateful [`RetrySchedule`] seeded from system time.
    ///
    /// # Returns
    ///
    /// - `RetrySchedule` - Active retry schedule.
    #[inline(always)]
    pub fn start(&self) -> RetrySchedule {
        let now_nanos: u64 = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        let stack_addr: u64 = (&now_nanos as *const u64) as usize as u64;
        let seed: u64 = splitmix_rand(now_nanos ^ stack_addr.rotate_left(17));
        self.start_with_seed(seed)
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
            attempts_used: 0,
            prev_delay_ms: *initial_delay_ms,
            rng_state: seed,
            started_at,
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
    pub fn execute_sync<T, E, F, P>(&self, mut operation: F, mut is_retryable: P) -> Result<T, E>
    where
        F: FnMut() -> Result<T, E>,
        P: FnMut(&E) -> bool,
    {
        let mut schedule: RetrySchedule = self.start();
        loop {
            match operation() {
                Ok(value) => return Ok(value),
                Err(error) => {
                    if !is_retryable(&error) {
                        return Err(error);
                    }
                    let Some(delay) = schedule.next_delay() else {
                        return Err(error);
                    };
                    if !delay.is_zero() {
                        thread::sleep(delay);
                    }
                }
            }
        }
    }
}

/// Step-by-step delay computation for [`RetrySchedule`].
impl RetrySchedule {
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
            prev_delay_ms,
            rng_state,
            ..
        } = self;
        let attempt: u32 = *attempts_used;
        if attempt >= policy.max_retries {
            return None;
        }
        *attempts_used = attempt + 1;
        let ms: u64 = match policy.jitter {
            JitterMode::Full => {
                let base_ms: u64 = *prev_delay_ms;
                if attempt < 31 {
                    let cap: u64 = policy.max_delay_ms.max(policy.initial_delay_ms);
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
                    let cap: u64 = policy.max_delay_ms.max(policy.initial_delay_ms);
                    *prev_delay_ms = advance_delay_ms(base_ms, policy.multiplier_tenths, cap);
                }
                base_ms
            }
            JitterMode::Equal => {
                let base_ms: u64 = *prev_delay_ms;
                if attempt < 31 {
                    let cap: u64 = policy.max_delay_ms.max(policy.initial_delay_ms);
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
                let cap: u64 = policy.max_delay_ms.max(lo);
                let val: u64 = sampled.min(cap);
                *prev_delay_ms = val;
                val
            }
        };
        Some(ms)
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
