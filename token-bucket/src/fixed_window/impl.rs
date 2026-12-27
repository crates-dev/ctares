use super::*;

/// Configuration constructors and accessors for `FixedWindowConfig`.
impl FixedWindowConfig {
    /// Creates a `FixedWindowConfig` allowing `limit` units per `window_ns` nanoseconds.
    ///
    /// # Arguments
    ///
    /// - `u64` - Maximum units permitted per window (`1..=u32::MAX`).
    /// - `u64` - Window duration in nanoseconds (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `Result<Self, RateLimitError>` - Validated configuration or an error.
    #[inline(always)]
    pub fn from_nanos(limit: u64, window_ns: u64) -> Result<Self, RateLimitError> {
        if limit == 0 || limit > MAX_FIXED_WINDOW_LIMIT {
            return Err(RateLimitError::InvalidLimit);
        }
        if window_ns == 0 {
            return Err(RateLimitError::ZeroPeriod);
        }
        let window_div: FastDivU64 = FastDivU64::new(window_ns);
        let count_bits: u32 = (PACKED_STATE_BITS - limit.leading_zeros()).max(1);
        let count_mask: u64 = (1u64 << count_bits) - 1;
        let window_bits: u32 = PACKED_STATE_BITS - count_bits;
        let window_mask: u64 = (1u64 << window_bits) - 1;
        let window_half: u64 = 1u64 << (window_bits - 1);
        let max_direct_win: u64 = if window_ns < u64::MAX {
            ((u64::MAX - window_ns) / window_ns).min(window_mask)
        } else {
            0
        };
        Ok(Self {
            limit,
            window_ns,
            window_div,
            max_direct_win,
            count_bits,
            count_mask,
            window_mask,
            window_half,
        })
    }

    /// Creates a `FixedWindowConfig` allowing `limit` units per `window` duration.
    ///
    /// # Arguments
    ///
    /// - `u64` - Maximum units permitted per window (`1..=u32::MAX`).
    /// - `Duration` - Fixed window duration (`>= 1ns`).
    ///
    /// # Returns
    ///
    /// - `Result<Self, RateLimitError>` - Validated configuration or an error.
    #[inline(always)]
    pub fn new(limit: u64, window: Duration) -> Result<Self, RateLimitError> {
        let nanos: u128 = window.as_nanos();
        if nanos == 0 {
            return Err(RateLimitError::ZeroPeriod);
        }
        if nanos > u64::MAX as u128 {
            return Err(RateLimitError::Overflow);
        }
        Self::from_nanos(limit, nanos as u64)
    }

    /// Returns the configured per-window request limit.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The fixed-window configuration.
    ///
    /// # Returns
    ///
    /// - `u64` - Maximum requests per window.
    #[inline(always)]
    pub fn get_limit(&self) -> u64 {
        self.limit
    }

    /// Returns the configured window duration in nanoseconds.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The fixed-window configuration.
    ///
    /// # Returns
    ///
    /// - `u64` - Window length in nanoseconds.
    #[inline(always)]
    pub fn get_window_ns(&self) -> u64 {
        self.window_ns
    }

    /// Returns the precomputed reciprocal divider for `window_ns`.
    ///
    /// # Returns
    ///
    /// - `&FastDivU64` - Reciprocal divider reference.
    #[inline(always)]
    pub(crate) fn get_window_div(&self) -> &FastDivU64 {
        &self.window_div
    }

    /// Computes exact `now_ns / window_ns` without hardware division.
    ///
    /// # Arguments
    ///
    /// - `u64` - Monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `u64` - Window index.
    #[inline(always)]
    pub(crate) fn div_window(&self, now_ns: u64) -> u64 {
        if now_ns < self.get_window_ns() {
            return 0;
        }
        self.get_window_div().div(now_ns)
    }

    /// Returns the largest window index supporting overflow-free direct range checks.
    ///
    /// # Returns
    ///
    /// - `u64` - Maximum directly verifiable window index.
    #[inline(always)]
    pub(crate) fn get_max_direct_win(&self) -> u64 {
        self.max_direct_win
    }

    /// Returns the bit width reserved for the packed counter.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The fixed-window configuration.
    ///
    /// # Returns
    ///
    /// - `u32` - Counter bit width.
    #[inline(always)]
    pub(crate) fn get_count_bits(&self) -> u32 {
        self.count_bits
    }

    /// Returns the bitmask for extracting the packed counter.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The fixed-window configuration.
    ///
    /// # Returns
    ///
    /// - `u64` - Counter mask.
    #[inline(always)]
    pub(crate) fn get_count_mask(&self) -> u64 {
        self.count_mask
    }

    /// Returns the bitmask for wrapping window indices.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The fixed-window configuration.
    ///
    /// # Returns
    ///
    /// - `u64` - Window index mask.
    #[inline(always)]
    pub(crate) fn get_window_mask(&self) -> u64 {
        self.window_mask
    }

    /// Returns the half-ring threshold for modular window ordering.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The fixed-window configuration.
    ///
    /// # Returns
    ///
    /// - `u64` - Half-ring threshold.
    #[inline(always)]
    pub(crate) fn get_window_half(&self) -> u64 {
        self.window_half
    }
}

/// Default empty `FixedWindowCell` initialized at window `0`, count `0`.
impl Default for FixedWindowCell {
    /// Creates a `FixedWindowCell` at window `0` with zero usage.
    #[inline(always)]
    fn default() -> Self {
        Self::new()
    }
}

/// Lock-free atomic fixed-window operations on `FixedWindowCell`.
impl FixedWindowCell {
    /// Creates an empty `FixedWindowCell` initialized at window `0`, count `0`.
    #[inline(always)]
    pub fn new() -> Self {
        Self {
            packed: AtomicU64::new(0),
        }
    }

    /// Returns a reference to the packed atomic word.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The fixed-window cell.
    ///
    /// # Returns
    ///
    /// - `&AtomicU64` - Reference to the packed state word.
    #[inline(always)]
    pub(crate) fn get_packed(&self) -> &AtomicU64 {
        &self.packed
    }

    /// Returns a mutable reference to the packed atomic word for exclusive zero-atomic fast paths.
    ///
    /// # Returns
    ///
    /// - `&mut AtomicU64` - Mutable reference to the packed state word.
    #[inline(always)]
    pub(crate) fn get_packed_mut(&mut self) -> &mut AtomicU64 {
        &mut self.packed
    }

    /// Resets the cell back to window `0` with count `0`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The fixed-window cell.
    #[inline(always)]
    pub fn reset(&self) {
        self.get_packed().store(0, Ordering::Release);
    }

    /// Returns whether the cell has no active usage in the current window at `now_ns`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The fixed-window cell.
    /// - `&FixedWindowConfig` - Fixed-window configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the cell belongs to a prior window or has count `0`.
    #[inline(always)]
    pub fn is_idle_at_ns(&self, config: &FixedWindowConfig, now_ns: u64) -> bool {
        Self::is_idle_atomic(self.get_packed(), config, now_ns)
    }

    /// Inspects current fixed-window availability at `now_ns` without mutating state.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The fixed-window cell.
    /// - `&FixedWindowConfig` - Fixed-window configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Non-mutating availability snapshot.
    #[inline(always)]
    pub fn peek_at_ns(&self, config: &FixedWindowConfig, now_ns: u64) -> RateLimitDecision {
        Self::peek_atomic(self.get_packed(), config, now_ns)
    }

    /// Atomically checks and consumes `cost` units at monotonic timestamp `now_ns`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The fixed-window cell.
    /// - `&FixedWindowConfig` - Fixed-window configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    /// - `u64` - Request cost in units.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_n_at_ns(
        &self,
        config: &FixedWindowConfig,
        now_ns: u64,
        cost: u64,
    ) -> RateLimitDecision {
        Self::check_n_atomic(self.get_packed(), config, now_ns, cost)
    }

    /// Checks and consumes `cost` units with exclusive `&mut self` access and zero atomic RMW instructions.
    ///
    /// # Arguments
    ///
    /// - `&FixedWindowConfig` - Fixed-window configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    /// - `u64` - Request cost in units.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_n_at_ns_mut(
        &mut self,
        config: &FixedWindowConfig,
        now_ns: u64,
        cost: u64,
    ) -> RateLimitDecision {
        let limit: u64 = config.get_limit();
        let window_ns: u64 = config.get_window_ns();
        if cost != 0 && cost <= limit {
            let packed: &mut u64 = self.get_packed_mut().get_mut();
            let current: u64 = *packed;
            if now_ns < window_ns {
                let max_used_before: u64 = limit - cost;
                if current <= max_used_before {
                    *packed = current + cost;
                    return RateLimitDecision::new(
                        true,
                        max_used_before - current,
                        window_ns - now_ns,
                        0,
                        limit,
                    );
                }
            } else {
                let count_bits: u32 = config.get_count_bits();
                let count_mask: u64 = config.get_count_mask();
                let stored_win: u64 = current >> count_bits;
                if stored_win <= config.get_max_direct_win() {
                    let offset: u64 = now_ns.wrapping_sub(stored_win.wrapping_mul(window_ns));
                    if offset < window_ns {
                        let used: u64 = current & count_mask;
                        let max_used_before: u64 = limit - cost;
                        let rem_ns: u64 = window_ns - offset;
                        if used <= max_used_before {
                            *packed = current + cost;
                            return RateLimitDecision::new(
                                true,
                                max_used_before - used,
                                rem_ns,
                                0,
                                limit,
                            );
                        }
                        return RateLimitDecision::new(
                            false,
                            limit.saturating_sub(used),
                            rem_ns,
                            rem_ns,
                            limit,
                        );
                    }
                }
            }
        }
        self.check_n_at_ns(config, now_ns, cost)
    }

    /// Checks and consumes 1 unit with exclusive `&mut self` access and zero atomic RMW instructions.
    ///
    /// # Arguments
    ///
    /// - `&FixedWindowConfig` - Fixed-window configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_at_ns_mut(
        &mut self,
        config: &FixedWindowConfig,
        now_ns: u64,
    ) -> RateLimitDecision {
        self.check_n_at_ns_mut(config, now_ns, 1)
    }

    /// Evaluates a batch of unit-cost requests at `timestamps_ns` into reusable `out`, coalescing same-window monotonic batches into one atomic CAS.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The fixed-window cell.
    /// - `&FixedWindowConfig` - Fixed-window configuration.
    /// - `&[u64]` - Ordered slice of monotonic nanosecond timestamps.
    /// - `&mut Vec<RateLimitDecision>` - Reusable output buffer cleared and populated in timestamp order.
    #[inline]
    pub fn check_batch_at_ns_into(
        &self,
        config: &FixedWindowConfig,
        timestamps_ns: &[u64],
        out: &mut Vec<RateLimitDecision>,
    ) {
        out.clear();
        let len: usize = timestamps_ns.len();
        if len == 0 {
            return;
        }
        out.reserve(len);
        if len >= 2 {
            let limit: u64 = config.get_limit();
            let window_ns: u64 = config.get_window_ns();
            let count_bits: u32 = config.get_count_bits();
            let window_mask: u64 = config.get_window_mask();
            let first_ts: u64 = timestamps_ns[0];
            let first_win_full: u64 = config.div_window(first_ts);
            let win_start_ns: u64 = first_win_full.wrapping_mul(window_ns);
            let last_ts: u64 = timestamps_ns[len - 1];
            if last_ts >= first_ts && last_ts.wrapping_sub(win_start_ns) < window_ns {
                let cur_win_low: u64 = first_win_full & window_mask;
                let atomic: &AtomicU64 = self.get_packed();
                let current: u64 = atomic.load(Ordering::Relaxed);
                let (ahead_diff, used0): (u64, u64) =
                    Self::resolve_window_at(config, current, cur_win_low);
                if ahead_diff == 0 {
                    let allow_n: usize = (limit.saturating_sub(used0) as usize).min(len);
                    let sim_used: u64 = used0 + (allow_n as u64);
                    let win_end_ns: u64 = win_start_ns.wrapping_add(window_ns);
                    let mut prev_ts: u64 = first_ts;
                    let mut monotonic: bool = true;
                    let dst: *mut RateLimitDecision = out.as_mut_ptr();
                    let mut rem_quota: u64 = limit - used0;
                    let mut i: usize = 0;
                    while i + 3 < allow_n {
                        let t0: u64 = unsafe { *timestamps_ns.get_unchecked(i) };
                        let t1: u64 = unsafe { *timestamps_ns.get_unchecked(i + 1) };
                        let t2: u64 = unsafe { *timestamps_ns.get_unchecked(i + 2) };
                        let t3: u64 = unsafe { *timestamps_ns.get_unchecked(i + 3) };
                        let mut bad: u8 = u8::from(t0 < prev_ts);
                        bad |= u8::from(t1 < t0);
                        bad |= u8::from(t2 < t1);
                        bad |= u8::from(t3 < t2);
                        bad |= u8::from(t3 > last_ts);
                        if bad != 0 {
                            monotonic = false;
                            break;
                        }
                        prev_ts = t3;
                        let r0: u64 = rem_quota - 1;
                        let r1: u64 = rem_quota - 2;
                        let r2: u64 = rem_quota - 3;
                        let r3: u64 = rem_quota - 4;
                        rem_quota = r3;
                        unsafe {
                            dst.add(i).write(RateLimitDecision::new(
                                true,
                                r0,
                                win_end_ns.wrapping_sub(t0),
                                0,
                                limit,
                            ));
                            dst.add(i + 1).write(RateLimitDecision::new(
                                true,
                                r1,
                                win_end_ns.wrapping_sub(t1),
                                0,
                                limit,
                            ));
                            dst.add(i + 2).write(RateLimitDecision::new(
                                true,
                                r2,
                                win_end_ns.wrapping_sub(t2),
                                0,
                                limit,
                            ));
                            dst.add(i + 3).write(RateLimitDecision::new(
                                true,
                                r3,
                                win_end_ns.wrapping_sub(t3),
                                0,
                                limit,
                            ));
                        }
                        i += 4;
                    }
                    if monotonic {
                        while i < allow_n {
                            let ts: u64 = unsafe { *timestamps_ns.get_unchecked(i) };
                            if ts < prev_ts || ts > last_ts {
                                monotonic = false;
                                break;
                            }
                            prev_ts = ts;
                            rem_quota -= 1;
                            let rem_ns: u64 = win_end_ns.wrapping_sub(ts);
                            unsafe {
                                dst.add(i).write(RateLimitDecision::new(
                                    true, rem_quota, rem_ns, 0, limit,
                                ));
                            }
                            i += 1;
                        }
                    }
                    if monotonic {
                        while i + 3 < len {
                            let t0: u64 = unsafe { *timestamps_ns.get_unchecked(i) };
                            let t1: u64 = unsafe { *timestamps_ns.get_unchecked(i + 1) };
                            let t2: u64 = unsafe { *timestamps_ns.get_unchecked(i + 2) };
                            let t3: u64 = unsafe { *timestamps_ns.get_unchecked(i + 3) };
                            if (t0 < prev_ts) | (t1 < t0) | (t2 < t1) | (t3 < t2) | (t3 > last_ts) {
                                monotonic = false;
                                break;
                            }
                            prev_ts = t3;
                            let rn0: u64 = win_end_ns.wrapping_sub(t0);
                            let rn1: u64 = win_end_ns.wrapping_sub(t1);
                            let rn2: u64 = win_end_ns.wrapping_sub(t2);
                            let rn3: u64 = win_end_ns.wrapping_sub(t3);
                            unsafe {
                                dst.add(i)
                                    .write(RateLimitDecision::new(false, 0, rn0, rn0, limit));
                                dst.add(i + 1)
                                    .write(RateLimitDecision::new(false, 0, rn1, rn1, limit));
                                dst.add(i + 2)
                                    .write(RateLimitDecision::new(false, 0, rn2, rn2, limit));
                                dst.add(i + 3)
                                    .write(RateLimitDecision::new(false, 0, rn3, rn3, limit));
                            }
                            i += 4;
                        }
                    }
                    if monotonic {
                        while i < len {
                            let ts: u64 = unsafe { *timestamps_ns.get_unchecked(i) };
                            if ts < prev_ts || ts > last_ts {
                                monotonic = false;
                                break;
                            }
                            prev_ts = ts;
                            let rem_ns: u64 = win_end_ns.wrapping_sub(ts);
                            unsafe {
                                dst.add(i)
                                    .write(RateLimitDecision::new(false, 0, rem_ns, rem_ns, limit));
                            }
                            i += 1;
                        }
                    }
                    let next_packed: u64 = (cur_win_low << count_bits) | sim_used;
                    if monotonic
                        && (sim_used == used0
                            || atomic
                                .compare_exchange(
                                    current,
                                    next_packed,
                                    Ordering::Relaxed,
                                    Ordering::Relaxed,
                                )
                                .is_ok())
                    {
                        unsafe {
                            out.set_len(len);
                        }
                        return;
                    }
                }
            } else if last_ts >= first_ts {
                let first_win_low: u64 = first_win_full & window_mask;
                let atomic: &AtomicU64 = self.get_packed();
                let current: u64 = atomic.load(Ordering::Relaxed);
                let (ahead_diff, used0): (u64, u64) =
                    Self::resolve_window_at(config, current, first_win_low);
                if ahead_diff == 0 {
                    let mut cur_win_full: u64 = first_win_full;
                    let mut cur_win_start: u64 = win_start_ns;
                    let mut cur_win_end: u64 = win_start_ns.checked_add(window_ns).unwrap_or(0);
                    let mut sim_used: u64 = used0;
                    let mut last_committed_win: u64 = current >> count_bits;
                    let mut last_committed_used: u64 = current & config.get_count_mask();
                    let mut prev_ts: u64 = first_ts;
                    let mut monotonic: bool = true;
                    let dst: *mut RateLimitDecision = out.as_mut_ptr();
                    let mut i: usize = 0;
                    while i < len {
                        let ts: u64 = unsafe { *timestamps_ns.get_unchecked(i) };
                        if ts < prev_ts {
                            monotonic = false;
                            break;
                        }
                        prev_ts = ts;
                        let rem_ns: u64 = if ts < cur_win_end {
                            cur_win_end - ts
                        } else {
                            let next_end: u64 = cur_win_end.checked_add(window_ns).unwrap_or(0);
                            if cur_win_end != 0 && ts < next_end {
                                cur_win_full += 1;
                                cur_win_start = cur_win_end;
                                cur_win_end = next_end;
                                sim_used = 0;
                                next_end - ts
                            } else {
                                let next_win: u64 = config.div_window(ts);
                                if next_win > cur_win_full {
                                    cur_win_full = next_win;
                                    cur_win_start = next_win.wrapping_mul(window_ns);
                                    cur_win_end = cur_win_start.checked_add(window_ns).unwrap_or(0);
                                    sim_used = 0;
                                }
                                window_ns - (ts - cur_win_start)
                            }
                        };
                        if sim_used < limit {
                            sim_used += 1;
                            last_committed_win = cur_win_full & window_mask;
                            last_committed_used = sim_used;
                            unsafe {
                                dst.add(i).write(RateLimitDecision::new(
                                    true,
                                    limit - sim_used,
                                    rem_ns,
                                    0,
                                    limit,
                                ));
                            }
                        } else {
                            unsafe {
                                dst.add(i)
                                    .write(RateLimitDecision::new(false, 0, rem_ns, rem_ns, limit));
                            }
                        }
                        i += 1;
                    }
                    let next_packed: u64 = (last_committed_win << count_bits) | last_committed_used;
                    if monotonic
                        && atomic
                            .compare_exchange(
                                current,
                                next_packed,
                                Ordering::Relaxed,
                                Ordering::Relaxed,
                            )
                            .is_ok()
                    {
                        unsafe {
                            out.set_len(len);
                        }
                        return;
                    }
                }
            }
        }
        let mut i: usize = 0;
        while i < len {
            let ts: u64 = unsafe { *timestamps_ns.get_unchecked(i) };
            out.push(self.check_n_at_ns(config, ts, 1));
            i += 1;
        }
    }

    /// Checks whether a raw packed atomic fixed-window word is idle against precomputed `cur_win`.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Atomic packed state word.
    /// - `&FixedWindowConfig` - Fixed-window configuration.
    /// - `u64` - Precomputed masked window index (`div_window(now_ns) & window_mask`).
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when count is zero or belongs to a prior window.
    #[inline(always)]
    pub(crate) fn is_idle_atomic_at(
        atomic: &AtomicU64,
        config: &FixedWindowConfig,
        cur_win: u64,
    ) -> bool {
        let state: u64 = atomic.load(Ordering::Relaxed);
        let stored_count: u64 = state & config.get_count_mask();
        if stored_count == 0 {
            return true;
        }
        let stored_win: u64 = state >> config.get_count_bits();
        let forward_diff: u64 = cur_win.wrapping_sub(stored_win) & config.get_window_mask();
        forward_diff > 0 && forward_diff < config.get_window_half()
    }

    /// Checks whether a raw packed atomic fixed-window word is idle at `now_ns`.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Atomic packed state word.
    /// - `&FixedWindowConfig` - Fixed-window configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when count is zero or belongs to a prior window.
    #[inline(always)]
    pub(crate) fn is_idle_atomic(
        atomic: &AtomicU64,
        config: &FixedWindowConfig,
        now_ns: u64,
    ) -> bool {
        let cur_win: u64 = config.div_window(now_ns) & config.get_window_mask();
        Self::is_idle_atomic_at(atomic, config, cur_win)
    }

    /// Non-mutating fixed-window availability check against a raw atomic word.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Atomic packed state word.
    /// - `&FixedWindowConfig` - Fixed-window configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Availability snapshot.
    #[inline(always)]
    pub(crate) fn peek_atomic(
        atomic: &AtomicU64,
        config: &FixedWindowConfig,
        now_ns: u64,
    ) -> RateLimitDecision {
        let state: u64 = atomic.load(Ordering::Relaxed);
        let cur_win_full: u64 = config.div_window(now_ns);
        let base_rem_ns: u64 =
            config.get_window_ns() - (now_ns - cur_win_full.wrapping_mul(config.get_window_ns()));
        let (ahead_diff, used): (u64, u64) =
            Self::resolve_window_at(config, state, cur_win_full & config.get_window_mask());
        let reset_after_ns: u64 = if ahead_diff == 0 {
            base_rem_ns
        } else {
            base_rem_ns.saturating_add(ahead_diff.saturating_mul(config.get_window_ns()))
        };
        let limit: u64 = config.get_limit();
        let remaining: u64 = limit.saturating_sub(used);
        let allowed: bool = remaining >= 1;
        let retry_after_ns: u64 = if allowed { 0 } else { reset_after_ns };
        RateLimitDecision::new(allowed, remaining, reset_after_ns, retry_after_ns, limit)
    }

    /// Attempts a single uncontended unit-cost fixed-window check, returning `None` on CAS contention or rollover.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Atomic packed state word.
    /// - `&FixedWindowConfig` - Fixed-window configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `Option<RateLimitDecision>` - Resolved decision on uncontended hit/denial, or `None` on contention.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub(crate) fn try_check_one_uncontended(
        atomic: &AtomicU64,
        config: &FixedWindowConfig,
        now_ns: u64,
    ) -> Option<RateLimitDecision> {
        let current: u64 = atomic.load(Ordering::Relaxed);
        Self::try_direct_window(atomic, config, now_ns, 1, current)
    }

    /// Executes a hoisted-window unit-cost fixed-window check for batched evaluation.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Atomic packed state word.
    /// - `&FixedWindowConfig` - Fixed-window configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    /// - `u64` - Precomputed shifted window tag (`cur_win_low << count_bits`).
    /// - `u64` - Precomputed nanoseconds remaining in the current window.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub(crate) fn check_one_batch_atomic(
        atomic: &AtomicU64,
        config: &FixedWindowConfig,
        now_ns: u64,
        win_prefix: u64,
        base_rem_ns: u64,
    ) -> RateLimitDecision {
        let limit: u64 = config.get_limit();
        let max_used_before: u64 = limit - 1;
        let current: u64 = atomic.load(Ordering::Relaxed);
        let delta: u64 = current ^ win_prefix;
        if delta <= max_used_before
            && atomic
                .compare_exchange_weak(current, current + 1, Ordering::Relaxed, Ordering::Relaxed)
                .is_ok()
        {
            return RateLimitDecision::new(true, max_used_before - delta, base_rem_ns, 0, limit);
        }
        Self::check_n_atomic_slow(atomic, *config, now_ns, 1)
    }

    /// Lock-free fixed-window check and consumption against a raw atomic word.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Atomic packed state word.
    /// - `&FixedWindowConfig` - Fixed-window configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    /// - `u64` - Request cost in units.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub(crate) fn check_n_atomic(
        atomic: &AtomicU64,
        config: &FixedWindowConfig,
        now_ns: u64,
        cost: u64,
    ) -> RateLimitDecision {
        let limit: u64 = config.get_limit();
        let window_ns: u64 = config.get_window_ns();
        if cost != 0 && cost <= limit {
            if now_ns < window_ns {
                let current: u64 = atomic.load(Ordering::Relaxed);
                return Self::check_first_window_from_snapshot(
                    atomic, config, now_ns, cost, current,
                );
            }
            let current: u64 = atomic.load(Ordering::Relaxed);
            if let Some(decision) = Self::try_direct_window(atomic, config, now_ns, cost, current) {
                return decision;
            }
        }
        Self::check_n_atomic_slow(atomic, *config, now_ns, cost)
    }

    /// Attempts a zero-division debit when `now_ns` falls within the currently stored direct window.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Live rate limiter state.
    /// - `&FixedWindowConfig` - Validated limiter configuration.
    /// - `u64` - Monotonic request timestamp in nanoseconds.
    /// - `u64` - Positive request cost not exceeding `limit`.
    /// - `u64` - Observed packed state word.
    ///
    /// # Returns
    ///
    /// - `Option<RateLimitDecision>` - Resolved decision on same-window hit, or `None` on rollover/conflict.
    #[inline(always)]
    fn try_direct_window(
        atomic: &AtomicU64,
        config: &FixedWindowConfig,
        now_ns: u64,
        cost: u64,
        current: u64,
    ) -> Option<RateLimitDecision> {
        let limit: u64 = config.get_limit();
        let count_bits: u32 = config.get_count_bits();
        let count_mask: u64 = config.get_count_mask();
        let window_ns: u64 = config.get_window_ns();
        let stored_win: u64 = current >> count_bits;
        if stored_win <= config.get_max_direct_win() {
            let offset: u64 = now_ns.wrapping_sub(stored_win.wrapping_mul(window_ns));
            if offset < window_ns {
                let used: u64 = current & count_mask;
                let max_used_before: u64 = limit - cost;
                let rem_ns: u64 = window_ns - offset;
                if used > max_used_before {
                    return Some(RateLimitDecision::new(
                        false,
                        limit.saturating_sub(used),
                        rem_ns,
                        rem_ns,
                        limit,
                    ));
                }
                if atomic
                    .compare_exchange_weak(
                        current,
                        current + cost,
                        Ordering::Relaxed,
                        Ordering::Relaxed,
                    )
                    .is_ok()
                {
                    return Some(RateLimitDecision::new(
                        true,
                        max_used_before - used,
                        rem_ns,
                        0,
                        limit,
                    ));
                }
            }
        }
        None
    }

    /// Attempts a valid first-window debit, falling back if another writer changed the count.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Live rate limiter state.
    /// - `&FixedWindowConfig` - Validated limiter configuration.
    /// - `u64` - Monotonic request timestamp in nanoseconds.
    /// - `u64` - Request cost in units.
    /// - `u64` - Observed state to validate before committing a debit.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission and timing using the live state after a conflict.
    #[inline(always)]
    fn check_first_window_from_snapshot(
        atomic: &AtomicU64,
        config: &FixedWindowConfig,
        now_ns: u64,
        cost: u64,
        current: u64,
    ) -> RateLimitDecision {
        let limit: u64 = config.get_limit();
        let window_ns: u64 = config.get_window_ns();
        let max_used_before: u64 = limit - cost;
        if current <= max_used_before
            && atomic
                .compare_exchange_weak(
                    current,
                    current + cost,
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                )
                .is_ok()
        {
            let rem_ns: u64 = window_ns - now_ns;
            return RateLimitDecision::new(true, max_used_before - current, rem_ns, 0, limit);
        }
        Self::check_n_atomic_slow(atomic, *config, now_ns, cost)
    }

    /// Cold general fixed-window transition handling non-zero windows, rollover, contention, and edge costs.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Atomic packed state word.
    /// - `FixedWindowConfig` - Fixed-window configuration passed by value to avoid stack aliasing on the fast path.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    /// - `u64` - Request cost in units.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[cold]
    #[inline(never)]
    fn check_n_atomic_slow(
        atomic: &AtomicU64,
        config: FixedWindowConfig,
        now_ns: u64,
        cost: u64,
    ) -> RateLimitDecision {
        let current: u64 = atomic.load(Ordering::Relaxed);
        Self::check_window_from_snapshot(atomic, config, now_ns, cost, current)
    }

    /// Checks a packed window, recalculating from live state after a conflicting direct debit.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Live rate limiter state.
    /// - `FixedWindowConfig` - Validated limiter configuration.
    /// - `u64` - Monotonic request timestamp in nanoseconds.
    /// - `u64` - Request cost in units.
    /// - `u64` - Observed state to validate before committing a debit.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission and timing using the live state after a conflict.
    #[inline(always)]
    fn check_window_from_snapshot(
        atomic: &AtomicU64,
        config: FixedWindowConfig,
        now_ns: u64,
        cost: u64,
        current: u64,
    ) -> RateLimitDecision {
        let config_ref: &FixedWindowConfig = &config;
        let limit: u64 = config_ref.get_limit();
        let window_ns: u64 = config_ref.get_window_ns();
        if cost != 0
            && cost <= limit
            && let Some(decision) =
                Self::try_direct_window(atomic, config_ref, now_ns, cost, current)
        {
            return decision;
        }
        let count_bits: u32 = config_ref.get_count_bits();
        let count_mask: u64 = config_ref.get_count_mask();
        let window_mask: u64 = config_ref.get_window_mask();
        let cur_win_full: u64 = config_ref.div_window(now_ns);
        let cur_win_low: u64 = cur_win_full & window_mask;
        let base_rem_ns: u64 = window_ns - (now_ns - cur_win_full.wrapping_mul(window_ns));
        if cost == 0 {
            let (ahead_diff, used): (u64, u64) =
                Self::resolve_window_at(config_ref, current, cur_win_low);
            let reset_after_ns: u64 = if ahead_diff == 0 {
                base_rem_ns
            } else {
                base_rem_ns.saturating_add(ahead_diff.saturating_mul(window_ns))
            };
            return RateLimitDecision::new(
                true,
                limit.saturating_sub(used),
                reset_after_ns,
                0,
                limit,
            );
        }
        if cost > limit {
            let (ahead_diff, used): (u64, u64) =
                Self::resolve_window_at(config_ref, current, cur_win_low);
            let reset_after_ns: u64 = if ahead_diff == 0 {
                base_rem_ns
            } else {
                base_rem_ns.saturating_add(ahead_diff.saturating_mul(window_ns))
            };
            return RateLimitDecision::new(
                false,
                limit.saturating_sub(used),
                reset_after_ns,
                u64::MAX,
                limit,
            );
        }
        let win_prefix: u64 = cur_win_low << count_bits;
        let max_used_before: u64 = limit - cost;
        let mut decision: RateLimitDecision =
            RateLimitDecision::new(false, 0, base_rem_ns, 0, limit);
        let _: Result<u64, u64> =
            atomic.try_update(Ordering::Relaxed, Ordering::Relaxed, |current: u64| {
                let delta: u64 = current ^ win_prefix;
                if delta <= max_used_before {
                    decision = RateLimitDecision::new(
                        true,
                        max_used_before - delta,
                        base_rem_ns,
                        0,
                        limit,
                    );
                    return Some(current + cost);
                }
                if delta <= count_mask {
                    decision = RateLimitDecision::new(
                        false,
                        limit.saturating_sub(delta),
                        base_rem_ns,
                        base_rem_ns,
                        limit,
                    );
                    return None;
                }
                let (ahead_diff, used): (u64, u64) =
                    Self::resolve_window_at(config_ref, current, cur_win_low);
                let next_used: u64 = used.saturating_add(cost);
                if next_used > limit {
                    let reset_after_ns: u64 =
                        base_rem_ns.saturating_add(ahead_diff.saturating_mul(window_ns));
                    let remaining: u64 = limit.saturating_sub(used);
                    decision = RateLimitDecision::new(
                        false,
                        remaining,
                        reset_after_ns,
                        reset_after_ns,
                        limit,
                    );
                    return None;
                }
                let next_win_low: u64 = cur_win_low.wrapping_add(ahead_diff) & window_mask;
                let next_packed: u64 = (next_win_low << count_bits) | next_used;
                let reset_after_ns: u64 = if ahead_diff == 0 {
                    base_rem_ns
                } else {
                    base_rem_ns.saturating_add(ahead_diff.saturating_mul(window_ns))
                };
                decision =
                    RateLimitDecision::new(true, limit - next_used, reset_after_ns, 0, limit);
                Some(next_packed)
            });
        decision
    }

    /// Resolves `(ahead_diff, effective_used)` against precomputed `cur_win_low`.
    ///
    /// # Arguments
    ///
    /// - `&FixedWindowConfig` - Fixed-window configuration.
    /// - `u64` - Loaded packed state word.
    /// - `u64` - Masked current window index (`cur_win_full & window_mask`).
    ///
    /// # Returns
    ///
    /// - `(u64, u64)` - Tuple of `(ahead_windows, effective_used_count)`.
    #[inline(always)]
    pub(crate) fn resolve_window_at(
        config: &FixedWindowConfig,
        packed: u64,
        cur_win_low: u64,
    ) -> (u64, u64) {
        let stored_win_low: u64 = packed >> config.get_count_bits();
        let stored_count: u64 = packed & config.get_count_mask();
        if stored_win_low == cur_win_low {
            return (0, stored_count);
        }
        let forward_diff: u64 = cur_win_low.wrapping_sub(stored_win_low) & config.get_window_mask();
        if forward_diff < config.get_window_half() {
            (0, 0)
        } else {
            let ahead_diff: u64 =
                stored_win_low.wrapping_sub(cur_win_low) & config.get_window_mask();
            (ahead_diff, stored_count)
        }
    }

    /// Computes remaining nanoseconds until the end of the window containing `now_ns`.
    ///
    /// # Arguments
    ///
    /// - `&FixedWindowConfig` - Fixed-window configuration.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `u64` - Nanoseconds until the next fixed window starts.
    #[inline(always)]
    pub(crate) fn current_window_remaining_ns(config: &FixedWindowConfig, now_ns: u64) -> u64 {
        let window_ns: u64 = config.get_window_ns();
        let cur_win: u64 = config.div_window(now_ns);
        window_ns - (now_ns - cur_win.wrapping_mul(window_ns))
    }
}

/// Core lock-free operations for `FixedWindowLimiter`.
impl FixedWindowLimiter {
    /// Creates a new `FixedWindowLimiter` from a validated `FixedWindowConfig`.
    ///
    /// # Arguments
    ///
    /// - `FixedWindowConfig` - Validated fixed-window configuration.
    #[inline(always)]
    pub fn new(config: FixedWindowConfig) -> Self {
        Self {
            config,
            clock: MonotonicClock::new(),
            cell: FixedWindowCell::new(),
        }
    }

    /// Creates a new `FixedWindowLimiter` anchored at a caller-supplied `MonotonicClock`.
    ///
    /// # Arguments
    ///
    /// - `FixedWindowConfig` - Validated fixed-window configuration.
    /// - `MonotonicClock` - Monotonic clock origin.
    #[inline(always)]
    pub fn with_clock(config: FixedWindowConfig, clock: MonotonicClock) -> Self {
        Self {
            config,
            clock,
            cell: FixedWindowCell::new(),
        }
    }

    /// Returns the fixed-window configuration.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The limiter instance.
    ///
    /// # Returns
    ///
    /// - `&FixedWindowConfig` - Reference to the configuration.
    #[inline(always)]
    pub fn get_config(&self) -> &FixedWindowConfig {
        &self.config
    }

    /// Returns the embedded monotonic clock.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The limiter instance.
    ///
    /// # Returns
    ///
    /// - `&MonotonicClock` - Reference to the clock.
    #[inline(always)]
    pub fn get_clock(&self) -> &MonotonicClock {
        &self.clock
    }

    /// Returns a reference to the underlying atomic fixed-window cell.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The limiter instance.
    ///
    /// # Returns
    ///
    /// - `&FixedWindowCell` - Reference to the atomic cell.
    #[inline(always)]
    pub(crate) fn get_cell(&self) -> &FixedWindowCell {
        &self.cell
    }

    /// Checks and consumes 1 unit using the embedded monotonic clock.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The limiter instance.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check(&self) -> RateLimitDecision {
        self.check_n_at_ns(self.get_clock().now_ns(), 1)
    }

    /// Checks and consumes `cost` units using the embedded monotonic clock.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The limiter instance.
    /// - `u64` - Number of quota units to consume.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_n(&self, cost: u64) -> RateLimitDecision {
        self.check_n_at_ns(self.get_clock().now_ns(), cost)
    }

    /// Checks and consumes 1 unit at an explicit monotonic timestamp in nanoseconds.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The limiter instance.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_at_ns(&self, now_ns: u64) -> RateLimitDecision {
        self.get_cell().check_n_at_ns(self.get_config(), now_ns, 1)
    }

    /// Checks and consumes `cost` units at an explicit monotonic timestamp in nanoseconds.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The limiter instance.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    /// - `u64` - Number of quota units to consume.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_n_at_ns(&self, now_ns: u64, cost: u64) -> RateLimitDecision {
        self.get_cell()
            .check_n_at_ns(self.get_config(), now_ns, cost)
    }

    /// Checks and consumes 1 unit at `now_ns` with exclusive `&mut self` access and zero atomic RMW instructions.
    ///
    /// # Arguments
    ///
    /// - `u64` - Monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_at_ns_mut(&mut self, now_ns: u64) -> RateLimitDecision {
        let Self { config, cell, .. } = self;
        cell.check_n_at_ns_mut(config, now_ns, 1)
    }

    /// Checks and consumes `cost` units at `now_ns` with exclusive `&mut self` access and zero atomic RMW instructions.
    ///
    /// # Arguments
    ///
    /// - `u64` - Monotonic timestamp in nanoseconds.
    /// - `u64` - Number of quota units to consume.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_n_at_ns_mut(&mut self, now_ns: u64, cost: u64) -> RateLimitDecision {
        let Self { config, cell, .. } = self;
        cell.check_n_at_ns_mut(config, now_ns, cost)
    }

    /// Evaluates a batch of unit-cost requests at `timestamps_ns` into reusable `out`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The limiter instance.
    /// - `&[u64]` - Ordered slice of monotonic nanosecond timestamps.
    /// - `&mut Vec<RateLimitDecision>` - Reusable output buffer cleared and populated in timestamp order.
    #[inline]
    pub fn check_batch_at_ns_into(&self, timestamps_ns: &[u64], out: &mut Vec<RateLimitDecision>) {
        self.get_cell()
            .check_batch_at_ns_into(self.get_config(), timestamps_ns, out);
    }

    /// Inspects current availability without consuming quota.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The limiter instance.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Non-mutating availability snapshot.
    #[inline(always)]
    pub fn peek(&self) -> RateLimitDecision {
        self.peek_at_ns(self.get_clock().now_ns())
    }

    /// Inspects availability at an explicit monotonic timestamp without consuming quota.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The limiter instance.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Non-mutating availability snapshot.
    #[inline(always)]
    pub fn peek_at_ns(&self, now_ns: u64) -> RateLimitDecision {
        self.get_cell().peek_at_ns(self.get_config(), now_ns)
    }

    /// Resets the limiter counter back to zero.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The limiter instance.
    #[inline(always)]
    pub fn reset(&self) {
        self.get_cell().reset();
    }
}

#[cfg(test)]
#[path = "../../tests/observed_window/mod.rs"]
mod tests;
