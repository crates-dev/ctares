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
        let count_bits: u32 = (PACKED_STATE_BITS - limit.leading_zeros()).max(1);
        let count_mask: u64 = (1u64 << count_bits) - 1;
        let window_bits: u32 = PACKED_STATE_BITS - count_bits;
        let window_mask: u64 = (1u64 << window_bits) - 1;
        let window_half: u64 = 1u64 << (window_bits - 1);
        Ok(Self {
            limit,
            window_ns,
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
        let state: u64 = atomic.load(Ordering::Relaxed);
        let stored_count: u64 = state & config.get_count_mask();
        if stored_count == 0 {
            return true;
        }
        let stored_win: u64 = state >> config.get_count_bits();
        let cur_win: u64 = (now_ns / config.get_window_ns()) & config.get_window_mask();
        let forward_diff: u64 = cur_win.wrapping_sub(stored_win) & config.get_window_mask();
        forward_diff > 0 && forward_diff < config.get_window_half()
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
        let state: u64 = atomic.load(Ordering::Acquire);
        let (effective_win_full, used): (u64, u64) = Self::resolve_window(config, state, now_ns);
        let limit: u64 = config.get_limit();
        let remaining: u64 = limit.saturating_sub(used);
        let reset_after_ns: u64 = Self::window_remaining_ns(config, effective_win_full, now_ns);
        let allowed: bool = remaining >= 1;
        let retry_after_ns: u64 = if allowed { 0 } else { reset_after_ns };
        RateLimitDecision::new(allowed, remaining, reset_after_ns, retry_after_ns, limit)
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
        let count_bits: u32 = config.get_count_bits();
        let window_mask: u64 = config.get_window_mask();
        if cost == 0 {
            let state: u64 = atomic.load(Ordering::Acquire);
            let (effective_win_full, used): (u64, u64) =
                Self::resolve_window(config, state, now_ns);
            let remaining: u64 = limit.saturating_sub(used);
            let reset_after_ns: u64 = Self::window_remaining_ns(config, effective_win_full, now_ns);
            return RateLimitDecision::new(true, remaining, reset_after_ns, 0, limit);
        }
        if cost > limit {
            let state: u64 = atomic.load(Ordering::Acquire);
            let (effective_win_full, used): (u64, u64) =
                Self::resolve_window(config, state, now_ns);
            let remaining: u64 = limit.saturating_sub(used);
            let reset_after_ns: u64 = Self::window_remaining_ns(config, effective_win_full, now_ns);
            return RateLimitDecision::new(false, remaining, reset_after_ns, u64::MAX, limit);
        }
        let mut current: u64 = atomic.load(Ordering::Acquire);
        loop {
            let (effective_win_full, used): (u64, u64) =
                Self::resolve_window(config, current, now_ns);
            let reset_after_ns: u64 = Self::window_remaining_ns(config, effective_win_full, now_ns);
            let next_used: u64 = used.saturating_add(cost);
            if next_used > limit {
                let remaining: u64 = limit.saturating_sub(used);
                return RateLimitDecision::new(
                    false,
                    remaining,
                    reset_after_ns,
                    reset_after_ns,
                    limit,
                );
            }
            let next_win_low: u64 = effective_win_full & window_mask;
            let next_packed: u64 = (next_win_low << count_bits) | next_used;
            match atomic.compare_exchange_weak(
                current,
                next_packed,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => {
                    let remaining: u64 = limit - next_used;
                    return RateLimitDecision::new(true, remaining, reset_after_ns, 0, limit);
                }
                Err(observed) => {
                    current = observed;
                }
            }
        }
    }

    /// Resolves the monotonic effective window index and active usage count from packed state.
    ///
    /// # Arguments
    ///
    /// - `&FixedWindowConfig` - Fixed-window configuration.
    /// - `u64` - Loaded packed state word.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `(u64, u64)` - Tuple of `(effective_full_window_index, effective_used_count)`.
    #[inline(always)]
    pub(crate) fn resolve_window(
        config: &FixedWindowConfig,
        packed: u64,
        now_ns: u64,
    ) -> (u64, u64) {
        let cur_win_full: u64 = now_ns / config.get_window_ns();
        let cur_win_low: u64 = cur_win_full & config.get_window_mask();
        let stored_win_low: u64 = packed >> config.get_count_bits();
        let stored_count: u64 = packed & config.get_count_mask();
        if stored_win_low == cur_win_low {
            return (cur_win_full, stored_count);
        }
        let forward_diff: u64 = cur_win_low.wrapping_sub(stored_win_low) & config.get_window_mask();
        if forward_diff < config.get_window_half() {
            (cur_win_full, 0)
        } else {
            let ahead_diff: u64 =
                stored_win_low.wrapping_sub(cur_win_low) & config.get_window_mask();
            (cur_win_full.saturating_add(ahead_diff), stored_count)
        }
    }

    /// Computes remaining nanoseconds until the end of `window_index`.
    ///
    /// # Arguments
    ///
    /// - `&FixedWindowConfig` - Fixed-window configuration.
    /// - `u64` - Full monotonic window index.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `u64` - Nanoseconds until the next fixed window starts.
    #[inline(always)]
    pub(crate) fn window_remaining_ns(
        config: &FixedWindowConfig,
        window_index: u64,
        now_ns: u64,
    ) -> u64 {
        let end_ns: u128 =
            (window_index as u128 + 1).saturating_mul(config.get_window_ns() as u128);
        let rem: u128 = end_ns.saturating_sub(now_ns as u128);
        if rem > u64::MAX as u128 {
            u64::MAX
        } else {
            rem as u64
        }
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
