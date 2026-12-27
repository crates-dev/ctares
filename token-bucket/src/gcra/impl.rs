use super::*;

/// Configuration constructors and accessors for `GcraConfig`.
impl GcraConfig {
    /// Builds a `GcraConfig` from an exact emission interval in nanoseconds and burst size.
    ///
    /// # Arguments
    ///
    /// - `u64` - Emission interval `T` in nanoseconds (`>= 1`).
    /// - `u64` - Maximum burst capacity `B` (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `Result<Self, RateLimitError>` - Validated configuration or an error.
    #[inline(always)]
    pub fn from_emission_interval_ns(
        emission_interval_ns: u64,
        burst: u64,
    ) -> Result<Self, RateLimitError> {
        if emission_interval_ns == 0 {
            return Err(RateLimitError::ZeroPeriod);
        }
        if burst == 0 {
            return Err(RateLimitError::ZeroBurst);
        }
        let burst_offset_ns: u128 = (emission_interval_ns as u128)
            .checked_mul(burst as u128)
            .ok_or(RateLimitError::Overflow)?;
        let interval_div: FastDivU64 = FastDivU64::new(emission_interval_ns);
        Ok(Self {
            emission_interval_ns,
            burst,
            burst_offset_ns,
            interval_div,
        })
    }

    /// Builds a `GcraConfig` from a `Duration` emission interval and burst size.
    ///
    /// # Arguments
    ///
    /// - `Duration` - Emission interval between tokens (`>= 1ns`).
    /// - `u64` - Maximum burst capacity (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `Result<Self, RateLimitError>` - Validated configuration or an error.
    #[inline(always)]
    pub fn from_interval(emission_interval: Duration, burst: u64) -> Result<Self, RateLimitError> {
        let nanos: u128 = emission_interval.as_nanos();
        if nanos == 0 {
            return Err(RateLimitError::ZeroPeriod);
        }
        if nanos > u64::MAX as u128 {
            return Err(RateLimitError::Overflow);
        }
        Self::from_emission_interval_ns(nanos as u64, burst)
    }

    /// Builds a `GcraConfig` from a sustained per-second rate and burst capacity.
    ///
    /// # Arguments
    ///
    /// - `u64` - Sustained requests per second (`>= 1`, up to `1_000_000_000`).
    /// - `u64` - Maximum burst capacity (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `Result<Self, RateLimitError>` - Validated configuration or an error.
    #[inline(always)]
    pub fn per_second(rate_per_sec: u64, burst: u64) -> Result<Self, RateLimitError> {
        if rate_per_sec == 0 {
            return Err(RateLimitError::ZeroRate);
        }
        let interval_ns: u128 = NANOS_PER_SEC / (rate_per_sec as u128);
        if interval_ns == 0 {
            return Err(RateLimitError::Overflow);
        }
        Self::from_emission_interval_ns(interval_ns as u64, burst)
    }

    /// Builds a `GcraConfig` allowing `limit` units per `period` with the given `burst`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Quota units replenished over `period` (`>= 1`).
    /// - `Duration` - Replenishment period (`>= 1ns`).
    /// - `u64` - Maximum burst capacity (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `Result<Self, RateLimitError>` - Validated configuration or an error.
    #[inline(always)]
    pub fn per_period(limit: u64, period: Duration, burst: u64) -> Result<Self, RateLimitError> {
        if limit == 0 {
            return Err(RateLimitError::ZeroRate);
        }
        let period_ns: u128 = period.as_nanos();
        if period_ns == 0 {
            return Err(RateLimitError::ZeroPeriod);
        }
        let interval_ns: u128 = period_ns / (limit as u128);
        if interval_ns == 0 || interval_ns > u64::MAX as u128 {
            return Err(RateLimitError::Overflow);
        }
        Self::from_emission_interval_ns(interval_ns as u64, burst)
    }

    /// Returns the emission interval in nanoseconds.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The GCRA configuration.
    ///
    /// # Returns
    ///
    /// - `u64` - Emission interval `T` in nanoseconds.
    #[inline(always)]
    pub fn get_emission_interval_ns(&self) -> u64 {
        self.emission_interval_ns
    }

    /// Returns the configured burst capacity.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The GCRA configuration.
    ///
    /// # Returns
    ///
    /// - `u64` - Burst capacity `B`.
    #[inline(always)]
    pub fn get_burst(&self) -> u64 {
        self.burst
    }

    /// Returns the precomputed burst offset `B * T` in nanoseconds.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The GCRA configuration.
    ///
    /// # Returns
    ///
    /// - `u128` - Burst offset in nanoseconds.
    #[inline(always)]
    pub(crate) fn get_burst_offset_ns(&self) -> u128 {
        self.burst_offset_ns
    }

    /// Returns the precomputed reciprocal divider for `emission_interval_ns`.
    ///
    /// # Returns
    ///
    /// - `&FastDivU64` - Reciprocal divider reference.
    #[inline(always)]
    pub(crate) fn get_interval_div(&self) -> &FastDivU64 {
        &self.interval_div
    }

    /// Computes exact `nanos / emission_interval_ns` without hardware division.
    ///
    /// # Arguments
    ///
    /// - `u64` - Nanosecond numerator.
    ///
    /// # Returns
    ///
    /// - `u64` - Exact quotient.
    #[inline(always)]
    pub(crate) fn div_interval(&self, nanos: u64) -> u64 {
        self.get_interval_div().div(nanos)
    }
}

/// Default empty `GcraCell` initialized at timestamp `0`.
impl Default for GcraCell {
    /// Creates an idle `GcraCell` with TAT equal to `0`.
    #[inline(always)]
    fn default() -> Self {
        Self::new()
    }
}

/// Lock-free atomic GCRA operations on `GcraCell`.
impl GcraCell {
    /// Creates an idle `GcraCell` with zero accumulated arrival debt.
    #[inline(always)]
    pub fn new() -> Self {
        Self {
            tat_ns: AtomicU64::new(0),
        }
    }

    /// Returns a reference to the underlying atomic TAT storage.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The GCRA cell.
    ///
    /// # Returns
    ///
    /// - `&AtomicU64` - Reference to the atomic TAT value.
    #[inline(always)]
    pub(crate) fn get_tat_ns(&self) -> &AtomicU64 {
        &self.tat_ns
    }

    /// Returns a mutable reference to the underlying atomic TAT storage for exclusive zero-atomic fast paths.
    ///
    /// # Returns
    ///
    /// - `&mut AtomicU64` - Mutable reference to the atomic TAT value.
    #[inline(always)]
    pub(crate) fn get_tat_ns_mut(&mut self) -> &mut AtomicU64 {
        &mut self.tat_ns
    }

    /// Resets the cell back to the idle state (`TAT = 0`).
    ///
    /// # Arguments
    ///
    /// - `&Self` - The GCRA cell.
    #[inline(always)]
    pub fn reset(&self) {
        self.get_tat_ns().store(0, Ordering::Release);
    }

    /// Returns whether the cell currently has zero accumulated debt at `now_ns`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The GCRA cell.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `TAT <= now_ns`.
    #[inline(always)]
    pub fn is_idle_at_ns(&self, now_ns: u64) -> bool {
        Self::is_idle_atomic(self.get_tat_ns(), now_ns)
    }

    /// Evaluates current quota availability at `now_ns` without mutating state.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The GCRA cell.
    /// - `&GcraConfig` - GCRA configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Snapshot decision for a single-unit probe.
    #[inline(always)]
    pub fn peek_at_ns(&self, config: &GcraConfig, now_ns: u64) -> RateLimitDecision {
        Self::peek_atomic(self.get_tat_ns(), config, now_ns)
    }

    /// Atomically checks and consumes `cost` units at monotonic timestamp `now_ns`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The GCRA cell.
    /// - `&GcraConfig` - GCRA configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    /// - `u64` - Request cost in quota units.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_n_at_ns(&self, config: &GcraConfig, now_ns: u64, cost: u64) -> RateLimitDecision {
        Self::check_n_atomic(self.get_tat_ns(), config, now_ns, cost)
    }

    /// Checks and consumes `cost` units with exclusive `&mut self` access and zero atomic RMW instructions.
    ///
    /// # Arguments
    ///
    /// - `&GcraConfig` - GCRA configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    /// - `u64` - Request cost in quota units.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_n_at_ns_mut(
        &mut self,
        config: &GcraConfig,
        now_ns: u64,
        cost: u64,
    ) -> RateLimitDecision {
        let burst_offset_u128: u128 = config.get_burst_offset_ns();
        let burst: u64 = config.get_burst();
        if burst_offset_u128 <= u64::MAX as u128 && cost != 0 && cost <= burst {
            let burst_offset: u64 = burst_offset_u128 as u64;
            let increment: u64 = cost.wrapping_mul(config.get_emission_interval_ns());
            let max_used_before: u64 = burst_offset - increment;
            let tat: &mut u64 = self.get_tat_ns_mut().get_mut();
            let current: u64 = *tat;
            let is_idle: bool = current <= now_ns;
            let used_before: u64 = current.wrapping_sub(now_ns);
            if is_idle || used_before <= max_used_before {
                let (new_used, next_tat): (u64, u64) = if is_idle {
                    (increment, now_ns.saturating_add(increment))
                } else {
                    let used: u64 = used_before + increment;
                    (used, now_ns.saturating_add(used))
                };
                *tat = next_tat;
                let remaining: u64 = if is_idle {
                    burst - cost
                } else {
                    config.div_interval(burst_offset - new_used)
                };
                return RateLimitDecision::new(true, remaining, new_used, 0, burst);
            }
            let remaining: u64 = config.div_interval(burst_offset.saturating_sub(used_before));
            let retry_ns: u64 = used_before - max_used_before;
            return RateLimitDecision::new(false, remaining, used_before, retry_ns, burst);
        }
        self.check_n_at_ns(config, now_ns, cost)
    }

    /// Checks and consumes 1 unit with exclusive `&mut self` access and zero atomic RMW instructions.
    ///
    /// # Arguments
    ///
    /// - `&GcraConfig` - GCRA configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_at_ns_mut(&mut self, config: &GcraConfig, now_ns: u64) -> RateLimitDecision {
        self.check_n_at_ns_mut(config, now_ns, 1)
    }

    /// Checks whether a raw atomic GCRA TAT value is idle at `now_ns`.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Atomic TAT storage.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `TAT <= now_ns`.
    #[inline(always)]
    pub(crate) fn is_idle_atomic(tat_atomic: &AtomicU64, now_ns: u64) -> bool {
        tat_atomic.load(Ordering::Relaxed) <= now_ns
    }

    /// Non-mutating GCRA availability check against a raw atomic TAT storage.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Atomic TAT storage.
    /// - `&GcraConfig` - GCRA configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Availability snapshot.
    #[inline(always)]
    pub(crate) fn peek_atomic(
        tat_atomic: &AtomicU64,
        config: &GcraConfig,
        now_ns: u64,
    ) -> RateLimitDecision {
        let burst_offset_u128: u128 = config.get_burst_offset_ns();
        let burst: u64 = config.get_burst();
        if burst_offset_u128 <= u64::MAX as u128 {
            let tat: u64 = tat_atomic.load(Ordering::Relaxed);
            if tat <= now_ns {
                return RateLimitDecision::new(true, burst, 0, 0, burst);
            }
            let burst_offset: u64 = burst_offset_u128 as u64;
            let used_ns: u64 = tat - now_ns;
            let remaining: u64 = config.div_interval(burst_offset.saturating_sub(used_ns));
            let allowed: bool = remaining >= 1;
            let retry_after_ns: u64 = if allowed {
                0
            } else {
                let interval: u64 = config.get_emission_interval_ns();
                used_ns - (burst_offset - interval)
            };
            return RateLimitDecision::new(allowed, remaining, used_ns, retry_after_ns, burst);
        }
        Self::peek_atomic_u128(tat_atomic, config, now_ns)
    }

    /// Cold 128-bit fallback for `peek_atomic` when `burst * interval > u64::MAX`.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Atomic TAT storage.
    /// - `&GcraConfig` - GCRA configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Availability snapshot.
    #[cold]
    #[inline(never)]
    fn peek_atomic_u128(
        tat_atomic: &AtomicU64,
        config: &GcraConfig,
        now_ns: u64,
    ) -> RateLimitDecision {
        let tat: u128 = tat_atomic.load(Ordering::Relaxed) as u128;
        let now: u128 = now_ns as u128;
        let effective_tat: u128 = if tat > now { tat } else { now };
        let used_ns: u128 = effective_tat - now;
        let burst_offset: u128 = config.get_burst_offset_ns();
        let interval: u128 = config.get_emission_interval_ns() as u128;
        let remaining: u64 = (burst_offset.saturating_sub(used_ns) / interval) as u64;
        let allowed: bool = remaining >= 1;
        let reset_after_ns: u64 = Self::clamp_u128_to_u64(used_ns);
        let retry_after_ns: u64 = if allowed {
            0
        } else {
            let need_tat: u128 = effective_tat.saturating_add(interval);
            let horizon: u128 = now.saturating_add(burst_offset);
            Self::clamp_u128_to_u64(need_tat.saturating_sub(horizon))
        };
        RateLimitDecision::new(
            allowed,
            remaining,
            reset_after_ns,
            retry_after_ns,
            config.get_burst(),
        )
    }

    /// Attempts a single uncontended unit-cost GCRA check, returning `None` on CAS contention or cold edge cases.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Atomic TAT storage.
    /// - `&GcraConfig` - GCRA configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `Option<RateLimitDecision>` - Resolved decision on uncontended hit/denial, or `None` on contention.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub(crate) fn try_check_one_uncontended(
        tat_atomic: &AtomicU64,
        config: &GcraConfig,
        now_ns: u64,
    ) -> Option<RateLimitDecision> {
        let burst_offset_u128: u128 = config.get_burst_offset_ns();
        if burst_offset_u128 > u64::MAX as u128 {
            return Some(Self::check_n_atomic_u128(tat_atomic, config, now_ns, 1));
        }
        let burst: u64 = config.get_burst();
        let burst_offset: u64 = burst_offset_u128 as u64;
        let increment: u64 = config.get_emission_interval_ns();
        let max_used_before: u64 = burst_offset - increment;
        let current: u64 = tat_atomic.load(Ordering::Relaxed);
        let is_idle: bool = current <= now_ns;
        let used_before: u64 = current.wrapping_sub(now_ns);
        if is_idle || used_before <= max_used_before {
            let (new_used, next_tat): (u64, u64) = if is_idle {
                (increment, now_ns.saturating_add(increment))
            } else {
                let used: u64 = used_before + increment;
                (used, now_ns.saturating_add(used))
            };
            if tat_atomic
                .compare_exchange_weak(current, next_tat, Ordering::Relaxed, Ordering::Relaxed)
                .is_ok()
            {
                let remaining: u64 = if is_idle {
                    burst - 1
                } else if increment == 1 {
                    burst_offset - new_used
                } else {
                    config.div_interval(burst_offset - new_used)
                };
                return Some(RateLimitDecision::new(true, remaining, new_used, 0, burst));
            }
            return None;
        }
        let retry_ns: u64 = used_before - max_used_before;
        Some(RateLimitDecision::new(
            false,
            0,
            used_before,
            retry_ns,
            burst,
        ))
    }

    /// Executes a hoisted-constant unit-cost GCRA check for batched evaluation (`burst_offset <= u64::MAX`).
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Atomic TAT storage.
    /// - `&GcraConfig` - GCRA configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    /// - `u64` - Precomputed burst offset `B * T` in nanoseconds.
    /// - `u64` - Precomputed emission interval `T` in nanoseconds.
    /// - `u64` - Precomputed `burst_offset - increment`.
    /// - `u64` - Precomputed `now_ns.saturating_add(increment)`.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub(crate) fn check_one_batch_atomic(
        tat_atomic: &AtomicU64,
        config: &GcraConfig,
        now_ns: u64,
        burst_offset: u64,
        increment: u64,
        max_used_before: u64,
        idle_tat: u64,
    ) -> RateLimitDecision {
        let burst: u64 = config.get_burst();
        let current: u64 = tat_atomic.load(Ordering::Relaxed);
        let is_idle: bool = current <= now_ns;
        let used_before: u64 = current.wrapping_sub(now_ns);
        if is_idle || used_before <= max_used_before {
            let (new_used, next_tat): (u64, u64) = if is_idle {
                (increment, idle_tat)
            } else {
                let used: u64 = used_before + increment;
                (used, now_ns.saturating_add(used))
            };
            if tat_atomic
                .compare_exchange_weak(current, next_tat, Ordering::Relaxed, Ordering::Relaxed)
                .is_ok()
            {
                let remaining: u64 = if is_idle {
                    burst - 1
                } else if increment == 1 {
                    burst_offset - new_used
                } else {
                    config.div_interval(burst_offset - new_used)
                };
                return RateLimitDecision::new(true, remaining, new_used, 0, burst);
            }
            return Self::check_n_atomic_slow(tat_atomic, *config, now_ns, 1);
        }
        let retry_ns: u64 = used_before - max_used_before;
        RateLimitDecision::new(false, 0, used_before, retry_ns, burst)
    }

    /// Lock-free GCRA check and consumption against a raw atomic TAT storage.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Atomic TAT storage.
    /// - `&GcraConfig` - GCRA configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    /// - `u64` - Request cost in quota units.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub(crate) fn check_n_atomic(
        tat_atomic: &AtomicU64,
        config: &GcraConfig,
        now_ns: u64,
        cost: u64,
    ) -> RateLimitDecision {
        let burst_offset_u128: u128 = config.get_burst_offset_ns();
        let burst: u64 = config.get_burst();
        if burst_offset_u128 <= u64::MAX as u128 && cost != 0 && cost <= burst {
            let current: u64 = tat_atomic.load(Ordering::Relaxed);
            return Self::check_arrival_from_snapshot(tat_atomic, config, now_ns, cost, current);
        }
        Self::check_n_atomic_slow(tat_atomic, *config, now_ns, cost)
    }

    /// Checks a valid burst with a 64-bit offset, recomputing debt on conflicting arrival updates.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Live rate limiter state.
    /// - `&GcraConfig` - Validated limiter configuration.
    /// - `u64` - Monotonic request timestamp in nanoseconds.
    /// - `u64` - Request cost in units.
    /// - `u64` - Observed state to validate before committing a debit.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission and timing using the live state after a conflict.
    #[inline(always)]
    fn check_arrival_from_snapshot(
        tat_atomic: &AtomicU64,
        config: &GcraConfig,
        now_ns: u64,
        cost: u64,
        current: u64,
    ) -> RateLimitDecision {
        let burst: u64 = config.get_burst();
        let burst_offset: u64 = config.get_burst_offset_ns() as u64;
        let increment: u64 = cost.wrapping_mul(config.get_emission_interval_ns());
        let max_used_before: u64 = burst_offset - increment;
        let idle_tat: u64 = now_ns.saturating_add(increment);
        let is_idle: bool = current <= now_ns;
        let used_before: u64 = current.wrapping_sub(now_ns);
        if is_idle || used_before <= max_used_before {
            let (new_used, next_tat): (u64, u64) = if is_idle {
                (increment, idle_tat)
            } else {
                let used: u64 = used_before + increment;
                (used, now_ns.saturating_add(used))
            };
            if tat_atomic
                .compare_exchange_weak(current, next_tat, Ordering::Relaxed, Ordering::Relaxed)
                .is_ok()
            {
                let remaining: u64 = if is_idle {
                    burst - cost
                } else {
                    config.div_interval(burst_offset - new_used)
                };
                return RateLimitDecision::new(true, remaining, new_used, 0, burst);
            }
            return Self::check_n_atomic_slow(tat_atomic, *config, now_ns, cost);
        }
        let avail_ns: u64 = burst_offset.saturating_sub(used_before);
        let remaining: u64 = if avail_ns < config.get_emission_interval_ns() {
            0
        } else {
            config.div_interval(avail_ns)
        };
        let retry_ns: u64 = used_before - max_used_before;
        RateLimitDecision::new(false, remaining, used_before, retry_ns, burst)
    }

    /// Cold general GCRA check handling contention retry, rejection, edge costs, and `u128` horizons.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Atomic TAT storage.
    /// - `GcraConfig` - GCRA configuration passed by value to avoid aliasing on the fast path.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    /// - `u64` - Request cost in quota units.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[cold]
    #[inline(never)]
    fn check_n_atomic_slow(
        tat_atomic: &AtomicU64,
        config: GcraConfig,
        now_ns: u64,
        cost: u64,
    ) -> RateLimitDecision {
        let config_ref: &GcraConfig = &config;
        let burst_offset_u128: u128 = config_ref.get_burst_offset_ns();
        if burst_offset_u128 > u64::MAX as u128 {
            return Self::check_n_atomic_u128(tat_atomic, config_ref, now_ns, cost);
        }
        let burst: u64 = config_ref.get_burst();
        let burst_offset: u64 = burst_offset_u128 as u64;
        if cost == 0 {
            let tat: u64 = tat_atomic.load(Ordering::Relaxed);
            let used_ns: u64 = tat.saturating_sub(now_ns);
            let remaining: u64 = config_ref.div_interval(burst_offset.saturating_sub(used_ns));
            return RateLimitDecision::new(true, remaining, used_ns, 0, burst);
        }
        if cost > burst {
            let tat: u64 = tat_atomic.load(Ordering::Relaxed);
            let used_ns: u64 = tat.saturating_sub(now_ns);
            let remaining: u64 = config_ref.div_interval(burst_offset.saturating_sub(used_ns));
            return RateLimitDecision::new(false, remaining, used_ns, u64::MAX, burst);
        }
        let increment: u64 = cost.wrapping_mul(config_ref.get_emission_interval_ns());
        let max_used_before: u64 = burst_offset - increment;
        let idle_tat: u64 = now_ns.saturating_add(increment);
        match tat_atomic.try_update(Ordering::Relaxed, Ordering::Relaxed, |current: u64| {
            if current <= now_ns {
                return Some(idle_tat);
            }
            let used_before: u64 = current - now_ns;
            if used_before > max_used_before {
                return None;
            }
            Some(now_ns.saturating_add(used_before + increment))
        }) {
            Ok(prev) => {
                let new_used: u64 = if prev <= now_ns {
                    increment
                } else {
                    (prev - now_ns) + increment
                };
                let remaining: u64 = config_ref.div_interval(burst_offset - new_used);
                RateLimitDecision::new(true, remaining, new_used, 0, burst)
            }
            Err(current) => {
                let used_before: u64 = current - now_ns;
                let remaining: u64 =
                    config_ref.div_interval(burst_offset.saturating_sub(used_before));
                let retry_ns: u64 = used_before - max_used_before;
                RateLimitDecision::new(false, remaining, used_before, retry_ns, burst)
            }
        }
    }

    /// Cold 128-bit fallback for `check_n_atomic` when `burst * interval > u64::MAX`.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Atomic TAT storage.
    /// - `&GcraConfig` - GCRA configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    /// - `u64` - Request cost in quota units.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[cold]
    #[inline(never)]
    fn check_n_atomic_u128(
        tat_atomic: &AtomicU64,
        config: &GcraConfig,
        now_ns: u64,
        cost: u64,
    ) -> RateLimitDecision {
        let burst: u64 = config.get_burst();
        let interval: u128 = config.get_emission_interval_ns() as u128;
        let burst_offset: u128 = config.get_burst_offset_ns();
        let now: u128 = now_ns as u128;
        if cost == 0 {
            let tat: u128 = tat_atomic.load(Ordering::Relaxed) as u128;
            let effective_tat: u128 = if tat > now { tat } else { now };
            let used_ns: u128 = effective_tat - now;
            let remaining: u64 = (burst_offset.saturating_sub(used_ns) / interval) as u64;
            return RateLimitDecision::new(
                true,
                remaining,
                Self::clamp_u128_to_u64(used_ns),
                0,
                burst,
            );
        }
        if cost > burst {
            let tat: u128 = tat_atomic.load(Ordering::Relaxed) as u128;
            let effective_tat: u128 = if tat > now { tat } else { now };
            let used_ns: u128 = effective_tat - now;
            let remaining: u64 = (burst_offset.saturating_sub(used_ns) / interval) as u64;
            return RateLimitDecision::new(
                false,
                remaining,
                Self::clamp_u128_to_u64(used_ns),
                u64::MAX,
                burst,
            );
        }
        let increment: u128 = (cost as u128).saturating_mul(interval);
        let horizon: u128 = now.saturating_add(burst_offset);
        match tat_atomic.try_update(Ordering::Relaxed, Ordering::Relaxed, |current: u64| {
            let effective_tat: u128 = (current as u128).max(now);
            let new_tat: u128 = effective_tat.saturating_add(increment);
            if new_tat > horizon {
                return None;
            }
            Some(Self::clamp_u128_to_u64(new_tat))
        }) {
            Ok(prev) => {
                let effective_tat: u128 = (prev as u128).max(now);
                let new_tat: u128 = effective_tat.saturating_add(increment);
                let used_ns: u128 = new_tat - now;
                let remaining: u64 = (burst_offset.saturating_sub(used_ns) / interval) as u64;
                RateLimitDecision::new(true, remaining, Self::clamp_u128_to_u64(used_ns), 0, burst)
            }
            Err(current) => {
                let effective_tat: u128 = (current as u128).max(now);
                let new_tat: u128 = effective_tat.saturating_add(increment);
                let used_ns: u128 = effective_tat - now;
                let remaining: u64 = (burst_offset.saturating_sub(used_ns) / interval) as u64;
                let retry_ns: u128 = new_tat - horizon;
                RateLimitDecision::new(
                    false,
                    remaining,
                    Self::clamp_u128_to_u64(used_ns),
                    Self::clamp_u128_to_u64(retry_ns),
                    burst,
                )
            }
        }
    }

    /// Clamps a `u128` nanosecond duration into `u64` without panicking.
    ///
    /// # Arguments
    ///
    /// - `u128` - Value to clamp.
    ///
    /// # Returns
    ///
    /// - `u64` - Saturated value in `0..=u64::MAX`.
    #[inline(always)]
    pub(crate) fn clamp_u128_to_u64(value: u128) -> u64 {
        if value > u64::MAX as u128 {
            u64::MAX
        } else {
            value as u64
        }
    }
}

/// Core lock-free operations for `GcraLimiter`.
impl GcraLimiter {
    /// Creates a new `GcraLimiter` from a validated `GcraConfig`.
    ///
    /// # Arguments
    ///
    /// - `GcraConfig` - Validated GCRA configuration.
    #[inline(always)]
    pub fn new(config: GcraConfig) -> Self {
        Self {
            config,
            clock: MonotonicClock::new(),
            cell: GcraCell::new(),
        }
    }

    /// Creates a new `GcraLimiter` anchored at a caller-supplied `MonotonicClock`.
    ///
    /// # Arguments
    ///
    /// - `GcraConfig` - Validated GCRA configuration.
    /// - `MonotonicClock` - Monotonic clock origin.
    #[inline(always)]
    pub fn with_clock(config: GcraConfig, clock: MonotonicClock) -> Self {
        Self {
            config,
            clock,
            cell: GcraCell::new(),
        }
    }

    /// Creates a `GcraLimiter` directly from sustained requests per second and burst capacity.
    ///
    /// # Arguments
    ///
    /// - `u64` - Sustained requests per second (`>= 1`).
    /// - `u64` - Maximum burst capacity (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `Result<Self, RateLimitError>` - Constructed limiter or configuration error.
    #[inline(always)]
    pub fn per_second(rate_per_sec: u64, burst: u64) -> Result<Self, RateLimitError> {
        let config: GcraConfig = GcraConfig::per_second(rate_per_sec, burst)?;
        Ok(Self::new(config))
    }

    /// Returns the GCRA configuration of this limiter.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The limiter instance.
    ///
    /// # Returns
    ///
    /// - `&GcraConfig` - Reference to the configuration.
    #[inline(always)]
    pub fn get_config(&self) -> &GcraConfig {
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

    /// Returns a reference to the underlying atomic GCRA cell.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The limiter instance.
    ///
    /// # Returns
    ///
    /// - `&GcraCell` - Reference to the atomic state cell.
    #[inline(always)]
    pub(crate) fn get_cell(&self) -> &GcraCell {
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

    /// Resets the limiter state back to full burst availability.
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
#[path = "../../tests/gcra_slow/mod.rs"]
mod tests;
