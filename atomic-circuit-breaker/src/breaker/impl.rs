use super::*;

/// Records a failure if a closed-state `CircuitBreaker::call` closure unwinds before completion.
impl Drop for ClosedCallGuard<'_> {
    /// Delegates unwind recording to the closed-state generation-checked failure path.
    #[cold]
    #[inline(never)]
    fn drop(&mut self) {
        let Self {
            breaker,
            closed_word,
        } = self;
        breaker.record_failure_for_closed(*closed_word);
    }
}

/// Records a failure if a `CircuitBreaker::call_async` future is dropped or unwinds before completion.
impl Drop for AsyncCallGuard<'_> {
    /// Delegates cancellation or unwind recording to the matching closed or half-open failure path.
    #[cold]
    #[inline(never)]
    fn drop(&mut self) {
        let Self {
            breaker,
            permit_word,
        } = self;
        if (*permit_word >> STATE_SHIFT) == STATE_CLOSED {
            breaker.record_failure_for_closed(*permit_word);
        } else {
            breaker.record_failure_internal(
                Some(((*permit_word >> GEN_SHIFT) & GEN_MASK) as u32),
                breaker.get_clock().now_ns(),
            );
        }
    }
}

/// Lock-free state machine, sliding-window recording, and RAII call execution for `CircuitBreaker`.
impl CircuitBreaker {
    /// Creates a new `CircuitBreaker` after validating `config`.
    ///
    /// # Arguments
    ///
    /// - `CircuitBreakerConfig` - Configuration to validate and apply.
    ///
    /// # Returns
    ///
    /// - `Result<Self, CircuitBreakerError>` - Constructed breaker or validation error.
    pub fn new(config: CircuitBreakerConfig) -> Result<Self, CircuitBreakerError> {
        Self::with_clock(config, CircuitClock::new())
    }

    /// Creates a new `CircuitBreaker` anchored at `clock` after validating `config`.
    ///
    /// # Arguments
    ///
    /// - `CircuitBreakerConfig` - Configuration to validate and apply.
    /// - `CircuitClock` - Monotonic clock origin.
    ///
    /// # Returns
    ///
    /// - `Result<Self, CircuitBreakerError>` - Constructed breaker or validation error.
    pub fn with_clock(
        config: CircuitBreakerConfig,
        clock: CircuitClock,
    ) -> Result<Self, CircuitBreakerError> {
        config.validate()?;
        let window: SlidingWindow = SlidingWindow::new(config.get_window_ns());
        let opened_at_slots: [AtomicU64; OPENED_AT_SLOTS] = [
            AtomicU64::new(0),
            AtomicU64::new(0),
            AtomicU64::new(0),
            AtomicU64::new(0),
            AtomicU64::new(0),
            AtomicU64::new(0),
            AtomicU64::new(0),
            AtomicU64::new(0),
        ];
        let min_calls: u64 = config.get_minimum_calls();
        let consec_lim: u64 = config
            .get_consecutive_failure_threshold()
            .map_or(u64::MAX, u64::from);
        let fail_lim: u64 = config.get_failure_threshold().unwrap_or(u64::MAX);
        let rate_lim: u64 = config.get_failure_rate_bps().map_or(u64::MAX, |bps: u32| {
            (u128::from(min_calls) * u128::from(bps))
                .div_ceil(u128::from(FAILURE_RATE_BPS_SCALE))
                .min(u128::from(u64::MAX)) as u64
        });
        let fast_no_trip_limit: u64 = consec_lim.min(fail_lim).min(rate_lim);
        let fast_no_trip_lane_limit: u64 = fast_no_trip_limit / (OWNER_ILP_LANES as u64);
        let fast_no_trip_lane_threshold: u64 = fast_no_trip_lane_limit
            .saturating_sub(1)
            .min(BUCKET_COUNT_SAFE_MAX);
        #[cfg(target_arch = "aarch64")]
        let first_bucket_deadline_ticks: u64 = {
            let scale: u64 = clock.get_scale_q32();
            if scale != 0 {
                let first_ticks: u64 = ((u128::from(window.get_bucket_ns()) << CLOCK_Q32_SHIFT)
                    / u128::from(scale))
                .min(u128::from(u64::MAX)) as u64;
                clock
                    .get_origin_ticks()
                    .checked_add(first_ticks)
                    .unwrap_or(0)
            } else {
                0
            }
        };
        Ok(Self {
            config,
            fast_no_trip_limit,
            fast_no_trip_lane_threshold,
            clock,
            #[cfg(target_arch = "aarch64")]
            first_bucket_deadline_ticks,
            #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
            open_tick_guard: AtomicU64::new(0),
            state_word: CachePadded::new(AtomicU64::new(Self::pack_state(STATE_CLOSED, 0, 0, 0))),
            opened_at_slots: CachePadded::new(opened_at_slots),
            window,
        })
    }

    /// Returns a reference to the immutable configuration.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    ///
    /// # Returns
    ///
    /// - `&CircuitBreakerConfig` - Reference to the configuration.
    #[inline(always)]
    pub fn get_config(&self) -> &CircuitBreakerConfig {
        &self.config
    }

    /// Returns the precomputed lower bound below which a zero-success single-slot failure cannot trip.
    ///
    /// # Returns
    ///
    /// - `u64` - Minimum failure or consecutive count required to trigger any trip predicate.
    #[inline(always)]
    pub(crate) fn get_fast_no_trip_limit(&self) -> u64 {
        self.fast_no_trip_limit
    }

    /// Returns the precomputed single-comparison per-lane failure threshold.
    ///
    /// # Returns
    ///
    /// - `u64` - Clamped `(fast_no_trip_limit / OWNER_ILP_LANES).saturating_sub(1).min(BUCKET_COUNT_SAFE_MAX)`.
    #[inline(always)]
    pub(crate) fn get_fast_no_trip_lane_threshold(&self) -> u64 {
        self.fast_no_trip_lane_threshold
    }

    /// Returns the absolute ARM64 hardware tick deadline guaranteed to fall in bucket epoch `0`.
    ///
    /// # Returns
    ///
    /// - `u64` - Absolute tick threshold for epoch `0` (`0` when `Instant` fallback is active).
    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    pub(crate) fn get_first_bucket_deadline_ticks(&self) -> u64 {
        self.first_bucket_deadline_ticks
    }

    /// Returns the generation-tagged hardware coarse open tick deadline atomic.
    ///
    /// # Returns
    ///
    /// - `&AtomicU64` - Reference to `open_tick_guard`.
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    #[inline(always)]
    pub(crate) fn get_open_tick_guard(&self) -> &AtomicU64 {
        &self.open_tick_guard
    }

    /// Returns a reference to the embedded monotonic clock.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    ///
    /// # Returns
    ///
    /// - `&CircuitClock` - Reference to the clock.
    #[inline(always)]
    pub fn get_clock(&self) -> &CircuitClock {
        &self.clock
    }

    /// Returns a reference to the packed atomic state word.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    ///
    /// # Returns
    ///
    /// - `&AtomicU64` - Reference to the atomic state word.
    #[inline(always)]
    pub(crate) fn get_state_word(&self) -> &AtomicU64 {
        self.state_word.get_value()
    }

    /// Returns the slice of generation-indexed open-timestamp slots.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    ///
    /// # Returns
    ///
    /// - `&[AtomicU64]` - Slice of 8 timestamp slots.
    #[inline(always)]
    pub(crate) fn get_opened_at_slots(&self) -> &[AtomicU64] {
        self.opened_at_slots.get_value()
    }

    /// Returns a reference to the inline sliding window.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    ///
    /// # Returns
    ///
    /// - `&SlidingWindow` - Reference to the sliding window.
    #[inline(always)]
    pub(crate) fn get_window(&self) -> &SlidingWindow {
        &self.window
    }

    /// Returns the current circuit state without mutating transitions.
    ///
    /// # Returns
    ///
    /// - `CircuitState` - Current state (`Closed`, `Open`, or `HalfOpen`).
    #[inline(always)]
    pub fn state(&self) -> CircuitState {
        Self::decode_state(self.get_state_word().load(Ordering::Acquire))
    }

    /// Returns the current monotonic state-transition generation counter.
    ///
    /// # Returns
    ///
    /// - `u32` - Active 30-bit generation number incremented on every state transition.
    #[inline(always)]
    pub fn generation(&self) -> u32 {
        let word: u64 = self.get_state_word().load(Ordering::Acquire);
        ((word >> GEN_SHIFT) & GEN_MASK) as u32
    }

    /// Checks whether a call is currently permitted using the embedded monotonic clock.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if admitted (including half-open probe permits), `false` if rejected.
    #[inline(always)]
    pub fn allow(&self) -> bool {
        let current: u64 = self.get_state_word().load(Ordering::Relaxed);
        let tag: u64 = current >> STATE_SHIFT;
        if tag == STATE_CLOSED {
            return true;
        }
        #[cfg(target_arch = "aarch64")]
        if tag == STATE_OPEN {
            let guard: u64 = self.get_open_tick_guard().load(Ordering::Relaxed);
            let delta_ticks: u64 =
                CircuitClock::read_cntvct().wrapping_sub(self.get_clock().get_origin_ticks());
            if ((current ^ guard) < (1u64 << GEN_SHIFT))
                & ((delta_ticks >> OPEN_TICK_SHIFT) < (guard & OPEN_TICK_MASK))
            {
                return false;
            }
        }
        #[cfg(target_arch = "x86_64")]
        if tag == STATE_OPEN {
            let guard: u64 = self.get_open_tick_guard().load(Ordering::Relaxed);
            let delta_ticks: u64 =
                CircuitClock::read_tsc().wrapping_sub(self.get_clock().get_origin_ticks());
            if ((current ^ guard) < (1u64 << GEN_SHIFT))
                & ((delta_ticks >> OPEN_TICK_SHIFT) < (guard & OPEN_TICK_MASK))
            {
                return false;
            }
        }
        let now_ns: u64 = self.get_clock().now_ns();
        if tag == STATE_OPEN {
            #[cfg(not(target_arch = "aarch64"))]
            {
                let coarse_deadline_ns: u64 =
                    (current & COARSE_DEADLINE_MASK) << COARSE_DEADLINE_SHIFT;
                if now_ns < coarse_deadline_ns {
                    return false;
                }
            }
            fence(Ordering::Acquire);
            let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
            let opened_at: u64 = self.load_opened_at_relaxed(generation);
            if now_ns.saturating_sub(opened_at) < self.get_config().get_cooldown_ns() {
                return false;
            }
        }
        self.try_acquire_slow_at_ns(now_ns).is_allowed()
    }

    /// Checks whether a call is permitted at monotonic timestamp `now_ns`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if admitted, `false` if rejected.
    #[inline(always)]
    pub fn allow_at_ns(&self, now_ns: u64) -> bool {
        let current: u64 = self.get_state_word().load(Ordering::Relaxed);
        let tag: u64 = current >> STATE_SHIFT;
        if tag == STATE_CLOSED {
            return true;
        }
        if tag == STATE_OPEN {
            let coarse_deadline_ns: u64 = (current & COARSE_DEADLINE_MASK) << COARSE_DEADLINE_SHIFT;
            if now_ns < coarse_deadline_ns {
                return false;
            }
            fence(Ordering::Acquire);
            let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
            let opened_at: u64 = self.load_opened_at_relaxed(generation);
            if now_ns.saturating_sub(opened_at) < self.get_config().get_cooldown_ns() {
                return false;
            }
        }
        self.try_acquire_slow_at_ns(now_ns).is_allowed()
    }

    /// Evaluates admission for a batch of `count` calls using the embedded clock, returning how many are permitted.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `usize` - Number of calls requested in the batch.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of admitted calls (`0..=count`).
    #[inline(always)]
    pub fn allow_batch(&self, count: usize) -> usize {
        if count == 0 {
            return 0;
        }
        let current: u64 = self.get_state_word().load(Ordering::Relaxed);
        let tag: u64 = current >> STATE_SHIFT;
        if tag == STATE_CLOSED {
            return count;
        }
        #[cfg(target_arch = "aarch64")]
        if tag == STATE_OPEN {
            let guard: u64 = self.get_open_tick_guard().load(Ordering::Relaxed);
            let delta_ticks: u64 =
                CircuitClock::read_cntvct().wrapping_sub(self.get_clock().get_origin_ticks());
            if ((current ^ guard) < (1u64 << GEN_SHIFT))
                & ((delta_ticks >> OPEN_TICK_SHIFT) < (guard & OPEN_TICK_MASK))
            {
                return 0;
            }
        }
        #[cfg(target_arch = "x86_64")]
        if tag == STATE_OPEN {
            let guard: u64 = self.get_open_tick_guard().load(Ordering::Relaxed);
            let delta_ticks: u64 =
                CircuitClock::read_tsc().wrapping_sub(self.get_clock().get_origin_ticks());
            if ((current ^ guard) < (1u64 << GEN_SHIFT))
                & ((delta_ticks >> OPEN_TICK_SHIFT) < (guard & OPEN_TICK_MASK))
            {
                return 0;
            }
        }
        let now_ns: u64 = self.get_clock().now_ns();
        if tag == STATE_OPEN {
            let coarse_deadline_ns: u64 = (current & COARSE_DEADLINE_MASK) << COARSE_DEADLINE_SHIFT;
            if now_ns < coarse_deadline_ns {
                return 0;
            }
        }
        self.allow_batch_slow_at_ns(count, now_ns)
    }

    /// Evaluates admission for a batch of `count` calls at monotonic timestamp `now_ns`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `usize` - Number of calls requested in the batch.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of admitted calls (`0..=count`).
    #[inline(always)]
    pub fn allow_batch_at_ns(&self, count: usize, now_ns: u64) -> usize {
        if count == 0 {
            return 0;
        }
        let current: u64 = self.get_state_word().load(Ordering::Relaxed);
        let tag: u64 = current >> STATE_SHIFT;
        if tag == STATE_CLOSED {
            return count;
        }
        if tag == STATE_OPEN {
            let coarse_deadline_ns: u64 = (current & COARSE_DEADLINE_MASK) << COARSE_DEADLINE_SHIFT;
            if now_ns < coarse_deadline_ns {
                return 0;
            }
        }
        self.allow_batch_slow_at_ns(count, now_ns)
    }

    /// Fuses batch admission and success recording into one `state_word` load on the closed fast path.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `usize` - Number of calls to admit and record as succeeded.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of calls admitted and recorded (`0..=count`).
    #[inline(always)]
    pub fn allow_and_record_success_batch(&self, count: usize) -> usize {
        if count == 0 {
            return 0;
        }
        let current: u64 = self.get_state_word().load(Ordering::Relaxed);
        let tag: u64 = current >> STATE_SHIFT;
        #[cfg(target_arch = "aarch64")]
        if tag == STATE_CLOSED
            && CircuitClock::read_cntvct() < self.get_first_bucket_deadline_ticks()
        {
            let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
            self.get_window()
                .record_success_batch_epoch0_and_clear_consec(generation, count as u64);
            return count;
        }
        #[cfg(target_arch = "aarch64")]
        if tag == STATE_OPEN {
            let guard: u64 = self.get_open_tick_guard().load(Ordering::Relaxed);
            let delta_ticks: u64 =
                CircuitClock::read_cntvct().wrapping_sub(self.get_clock().get_origin_ticks());
            if ((current ^ guard) < (1u64 << GEN_SHIFT))
                & ((delta_ticks >> OPEN_TICK_SHIFT) < (guard & OPEN_TICK_MASK))
            {
                return 0;
            }
        }
        #[cfg(target_arch = "x86_64")]
        if tag == STATE_OPEN {
            let guard: u64 = self.get_open_tick_guard().load(Ordering::Relaxed);
            let delta_ticks: u64 =
                CircuitClock::read_tsc().wrapping_sub(self.get_clock().get_origin_ticks());
            if ((current ^ guard) < (1u64 << GEN_SHIFT))
                & ((delta_ticks >> OPEN_TICK_SHIFT) < (guard & OPEN_TICK_MASK))
            {
                return 0;
            }
        }
        let now_ns: u64 = self.get_clock().now_ns();
        if tag == STATE_CLOSED {
            let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
            self.get_window().record_success_batch_and_clear_consec(
                generation,
                now_ns,
                count as u64,
            );
            return count;
        }
        self.allow_and_record_success_batch_slow_at_ns(count, current, tag, now_ns)
    }

    /// Fuses batch admission and success recording at `now_ns` into one `state_word` load on the closed fast path.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `usize` - Number of calls to admit and record as succeeded.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of calls admitted and recorded (`0..=count`).
    #[inline(always)]
    pub fn allow_and_record_success_batch_at_ns(&self, count: usize, now_ns: u64) -> usize {
        if count == 0 {
            return 0;
        }
        let current: u64 = self.get_state_word().load(Ordering::Relaxed);
        let tag: u64 = current >> STATE_SHIFT;
        if tag == STATE_CLOSED {
            let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
            self.get_window().record_success_batch_and_clear_consec(
                generation,
                now_ns,
                count as u64,
            );
            return count;
        }
        self.allow_and_record_success_batch_slow_at_ns(count, current, tag, now_ns)
    }

    /// Cold non-closed handler for fused batch admission and success recording.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `usize` - Positive batch size requested.
    /// - `u64` - Snapshot of `state_word`.
    /// - `u64` - Decoded state tag (`STATE_OPEN` or `STATE_HALF_OPEN`).
    /// - `u64` - Monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of calls admitted and recorded (`0..=count`).
    #[cold]
    #[inline(never)]
    fn allow_and_record_success_batch_slow_at_ns(
        &self,
        count: usize,
        current: u64,
        tag: u64,
        now_ns: u64,
    ) -> usize {
        if tag == STATE_OPEN {
            let coarse_deadline_ns: u64 = (current & COARSE_DEADLINE_MASK) << COARSE_DEADLINE_SHIFT;
            if now_ns < coarse_deadline_ns {
                return 0;
            }
        }
        let admitted: usize = self.allow_batch_slow_at_ns(count, now_ns);
        if admitted > 0 {
            self.record_success_batch_at_ns(admitted as u64, now_ns);
        }
        admitted
    }

    /// Cold batch admission path handling `Open` cooldown expiry and `HalfOpen` probe batching.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `usize` - Positive batch size requested.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of admitted calls (`0..=count`).
    #[cold]
    #[inline(never)]
    fn allow_batch_slow_at_ns(&self, count: usize, now_ns: u64) -> usize {
        let state_atomic: &AtomicU64 = self.get_state_word();
        let cooldown_ns: u64 = self.get_config().get_cooldown_ns();
        let max_probes: u16 = self.get_config().get_half_open_max_probes();
        let mut admitted: usize = 0;
        let _: Result<u64, u64> =
            state_atomic.try_update(Ordering::AcqRel, Ordering::Acquire, |current: u64| {
                let tag: u64 = current >> STATE_SHIFT;
                let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
                if tag == STATE_OPEN {
                    let opened_at: u64 = self.load_opened_at_relaxed(generation);
                    if now_ns.saturating_sub(opened_at) < cooldown_ns {
                        admitted = 0;
                        return None;
                    }
                    let take: u16 = count.min(usize::from(max_probes)) as u16;
                    let next_gen: u32 = Self::next_generation(generation);
                    admitted = usize::from(take);
                    return Some(Self::pack_state(STATE_HALF_OPEN, next_gen, take, 0));
                }
                let dispatched: u16 = ((current >> HI_AUX_SHIFT) & AUX_MASK) as u16;
                let succeeded: u16 = (current & AUX_MASK) as u16;
                let avail: u16 = max_probes.saturating_sub(dispatched);
                let take_probe: u16 = count.min(usize::from(avail)) as u16;
                let is_closed: usize = usize::from(tag == STATE_CLOSED);
                admitted = is_closed * count + (1 - is_closed) * usize::from(take_probe);
                let can_probe: bool = (tag == STATE_HALF_OPEN) & (take_probe > 0);
                can_probe.then_some(Self::pack_state(
                    STATE_HALF_OPEN,
                    generation,
                    dispatched.wrapping_add(take_probe),
                    succeeded,
                ))
            });
        admitted
    }

    /// Evaluates batch admission using the embedded clock, returning the admitted count and decision metadata.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `usize` - Number of calls requested in the batch.
    ///
    /// # Returns
    ///
    /// - `(usize, CircuitDecision)` - Tuple of `(admitted_count, decision)`.
    #[inline(always)]
    pub fn try_acquire_batch(&self, count: usize) -> (usize, CircuitDecision) {
        let current: u64 = self.get_state_word().load(Ordering::Relaxed);
        if (current >> STATE_SHIFT) == STATE_CLOSED {
            let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
            return (
                count,
                CircuitDecision::new(count > 0, CircuitState::Closed, generation, 0, false),
            );
        }
        self.try_acquire_batch_at_ns(count, self.get_clock().now_ns())
    }

    /// Evaluates batch admission at monotonic timestamp `now_ns`, returning the admitted count and decision metadata.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `usize` - Number of calls requested in the batch.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `(usize, CircuitDecision)` - Tuple of `(admitted_count, decision)`.
    #[inline(always)]
    pub fn try_acquire_batch_at_ns(&self, count: usize, now_ns: u64) -> (usize, CircuitDecision) {
        let current: u64 = self.get_state_word().load(Ordering::Relaxed);
        let tag: u64 = current >> STATE_SHIFT;
        if tag == STATE_CLOSED {
            let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
            return (
                count,
                CircuitDecision::new(count > 0, CircuitState::Closed, generation, 0, false),
            );
        }
        #[cfg(not(debug_assertions))]
        if tag == STATE_OPEN {
            fence(Ordering::Acquire);
            let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
            let opened_at: u64 = self.load_opened_at_relaxed(generation);
            let elapsed: u64 = now_ns.saturating_sub(opened_at);
            let cooldown_ns: u64 = self.get_config().get_cooldown_ns();
            if elapsed < cooldown_ns {
                return (
                    0,
                    CircuitDecision::new(
                        false,
                        CircuitState::Open,
                        generation,
                        cooldown_ns - elapsed,
                        false,
                    ),
                );
            }
        }
        self.try_acquire_batch_slow_at_ns(count, now_ns)
    }

    /// Cold batch admission path handling `Open` cooldown expiry and `HalfOpen` probe batching with decision metadata.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `usize` - Number of calls requested in the batch.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `(usize, CircuitDecision)` - Tuple of `(admitted_count, decision)`.
    #[cold]
    #[inline(never)]
    fn try_acquire_batch_slow_at_ns(&self, count: usize, now_ns: u64) -> (usize, CircuitDecision) {
        let state_atomic: &AtomicU64 = self.get_state_word();
        let cooldown_ns: u64 = self.get_config().get_cooldown_ns();
        let max_probes: u16 = self.get_config().get_half_open_max_probes();
        let mut admitted: usize = 0;
        let mut decision: CircuitDecision =
            CircuitDecision::new(false, CircuitState::Closed, 0, 0, false);
        let _: Result<u64, u64> =
            state_atomic.try_update(Ordering::AcqRel, Ordering::Acquire, |current: u64| {
                let tag: u64 = current >> STATE_SHIFT;
                let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
                if tag == STATE_OPEN {
                    let opened_at: u64 = self.load_opened_at_relaxed(generation);
                    let elapsed: u64 = now_ns.saturating_sub(opened_at);
                    if elapsed < cooldown_ns {
                        admitted = 0;
                        decision = CircuitDecision::new(
                            false,
                            CircuitState::Open,
                            generation,
                            cooldown_ns - elapsed,
                            false,
                        );
                        return None;
                    }
                    if count == 0 {
                        admitted = 0;
                        decision =
                            CircuitDecision::new(false, CircuitState::Open, generation, 0, false);
                        return None;
                    }
                    let take: u16 = count.min(usize::from(max_probes)) as u16;
                    let next_gen: u32 = Self::next_generation(generation);
                    admitted = usize::from(take);
                    decision =
                        CircuitDecision::new(true, CircuitState::HalfOpen, next_gen, 0, true);
                    return Some(Self::pack_state(STATE_HALF_OPEN, next_gen, take, 0));
                }
                let dispatched: u16 = ((current >> HI_AUX_SHIFT) & AUX_MASK) as u16;
                let succeeded: u16 = (current & AUX_MASK) as u16;
                let avail: u16 = max_probes.saturating_sub(dispatched);
                let take_probe: u16 = count.min(usize::from(avail)) as u16;
                let is_closed: usize = usize::from(tag == STATE_CLOSED);
                let can_probe: bool = (tag == STATE_HALF_OPEN) & (take_probe > 0);
                admitted = is_closed * count + (1 - is_closed) * usize::from(take_probe);
                let allowed: bool = admitted > 0;
                decision = CircuitDecision::new(
                    allowed,
                    Self::decode_state(current),
                    generation,
                    0,
                    can_probe,
                );
                can_probe.then_some(Self::pack_state(
                    STATE_HALF_OPEN,
                    generation,
                    dispatched.wrapping_add(take_probe),
                    succeeded,
                ))
            });
        (admitted, decision)
    }

    /// Evaluates admission using the embedded clock, returning a detailed `CircuitDecision`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    ///
    /// # Returns
    ///
    /// - `CircuitDecision` - Decision including state, generation, probe status, and retry wait.
    #[inline(always)]
    pub fn try_acquire(&self) -> CircuitDecision {
        let current: u64 = self.get_state_word().load(Ordering::Relaxed);
        if (current >> STATE_SHIFT) == STATE_CLOSED {
            let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
            return CircuitDecision::new(true, CircuitState::Closed, generation, 0, false);
        }
        self.try_acquire_at_ns(self.get_clock().now_ns())
    }

    /// Evaluates admission at monotonic timestamp `now_ns` with atomic CAS probe gating.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `CircuitDecision` - Admission decision and metadata.
    #[inline(always)]
    pub fn try_acquire_at_ns(&self, now_ns: u64) -> CircuitDecision {
        let initial: u64 = self.get_state_word().load(Ordering::Relaxed);
        let tag: u64 = initial >> STATE_SHIFT;
        if tag == STATE_CLOSED {
            let generation: u32 = ((initial >> GEN_SHIFT) & GEN_MASK) as u32;
            return CircuitDecision::new(true, CircuitState::Closed, generation, 0, false);
        }
        #[cfg(not(debug_assertions))]
        if tag == STATE_OPEN {
            fence(Ordering::Acquire);
            let generation: u32 = ((initial >> GEN_SHIFT) & GEN_MASK) as u32;
            let opened_at: u64 = self.load_opened_at_relaxed(generation);
            let elapsed: u64 = now_ns.saturating_sub(opened_at);
            let cooldown_ns: u64 = self.get_config().get_cooldown_ns();
            if elapsed < cooldown_ns {
                return CircuitDecision::new(
                    false,
                    CircuitState::Open,
                    generation,
                    cooldown_ns - elapsed,
                    false,
                );
            }
        }
        self.try_acquire_slow_at_ns(now_ns)
    }

    /// Cold admission path handling `Open` cooldown expiry and `HalfOpen` probe gating.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `CircuitDecision` - Admission decision and metadata.
    #[cold]
    #[inline(never)]
    fn try_acquire_slow_at_ns(&self, now_ns: u64) -> CircuitDecision {
        let state_atomic: &AtomicU64 = self.get_state_word();
        let cooldown_ns: u64 = self.get_config().get_cooldown_ns();
        let max_probes: u16 = self.get_config().get_half_open_max_probes();
        let mut decision: CircuitDecision =
            CircuitDecision::new(true, CircuitState::Closed, 0, 0, false);
        let _: Result<u64, u64> =
            state_atomic.try_update(Ordering::AcqRel, Ordering::Acquire, |current: u64| {
                let tag: u64 = current >> STATE_SHIFT;
                let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
                if tag == STATE_OPEN {
                    let opened_at: u64 = self.load_opened_at_relaxed(generation);
                    let elapsed: u64 = now_ns.saturating_sub(opened_at);
                    if elapsed < cooldown_ns {
                        decision = CircuitDecision::new(
                            false,
                            CircuitState::Open,
                            generation,
                            cooldown_ns - elapsed,
                            false,
                        );
                        return None;
                    }
                    let next_gen: u32 = Self::next_generation(generation);
                    decision =
                        CircuitDecision::new(true, CircuitState::HalfOpen, next_gen, 0, true);
                    return Some(Self::pack_state(STATE_HALF_OPEN, next_gen, 1, 0));
                }
                let dispatched: u16 = ((current >> HI_AUX_SHIFT) & AUX_MASK) as u16;
                let succeeded: u16 = (current & AUX_MASK) as u16;
                let can_probe: bool = (tag == STATE_HALF_OPEN) & (dispatched < max_probes);
                let allowed: bool = (tag == STATE_CLOSED) | can_probe;
                decision = CircuitDecision::new(
                    allowed,
                    Self::decode_state(current),
                    generation,
                    0,
                    can_probe,
                );
                can_probe.then_some(Self::pack_state(
                    STATE_HALF_OPEN,
                    generation,
                    dispatched.wrapping_add(1),
                    succeeded,
                ))
            });
        decision
    }

    /// Acquires an RAII `CircuitGuard` using the embedded clock, returning `Err` when rejected.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    ///
    /// # Returns
    ///
    /// - `Result<CircuitGuard<'_>, CircuitDecision>` - Active guard on admission or rejection decision.
    #[inline(always)]
    pub fn acquire_guard(&self) -> Result<CircuitGuard<'_>, CircuitDecision> {
        let decision: CircuitDecision = self.try_acquire();
        if decision.is_allowed() {
            Ok(CircuitGuard::new(self, decision))
        } else {
            Err(decision)
        }
    }

    /// Executes `operation` protected by the circuit breaker, automatically recording its outcome.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `F` - Fallible operation closure returning `Result<T, E>`.
    ///
    /// # Returns
    ///
    /// - `Result<T, CallError<E>>` - Operation result or `CallError::Rejected` / `CallError::Inner`.
    #[inline(always)]
    pub fn call<T, E, F>(&self, operation: F) -> Result<T, CallError<E>>
    where
        F: FnOnce() -> Result<T, E>,
    {
        let current: u64 = self.get_state_word().load(Ordering::Relaxed);
        if (current >> STATE_SHIFT) == STATE_CLOSED {
            let guard: ClosedCallGuard<'_> = ClosedCallGuard {
                breaker: self,
                closed_word: current,
            };
            return match operation() {
                Ok(value) => {
                    mem::forget(guard);
                    self.record_success_for_closed(current);
                    Ok(value)
                }
                Err(err) => {
                    mem::forget(guard);
                    self.record_failure_for_closed(current);
                    Err(CallError::Inner(err))
                }
            };
        }
        self.call_non_closed(operation)
    }

    /// Cold non-closed execution path for `CircuitBreaker::call` handling `Open` rejection and `HalfOpen` probes.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `F` - Fallible operation closure returning `Result<T, E>`.
    ///
    /// # Returns
    ///
    /// - `Result<T, CallError<E>>` - Operation result or `CallError::Rejected` / `CallError::Inner`.
    #[cold]
    #[inline(never)]
    fn call_non_closed<T, E, F>(&self, operation: F) -> Result<T, CallError<E>>
    where
        F: FnOnce() -> Result<T, E>,
    {
        let guard: CircuitGuard<'_> = match self.acquire_guard() {
            Ok(g) => g,
            Err(rejected) => {
                return Err(CallError::Rejected {
                    state: rejected.get_state(),
                    retry_after_ns: rejected.get_retry_after_ns(),
                });
            }
        };
        match operation() {
            Ok(value) => {
                guard.mark_success();
                Ok(value)
            }
            Err(err) => {
                guard.mark_failure();
                Err(CallError::Inner(err))
            }
        }
    }

    /// Cold fallback for closed-state `call` success recording when outside the epoch-0 window or after state change.
    ///
    /// # Arguments
    ///
    /// - `u32` - Generation observed when the call was admitted.
    #[cfg(target_arch = "aarch64")]
    #[cold]
    #[inline(never)]
    fn record_success_for_closed_slow(&self, generation: u32) {
        self.record_success_internal(Some(generation), self.get_clock().now_ns());
    }

    /// Records a successful outcome for a call admitted in `STATE_CLOSED` with packed word `closed_word`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Packed `STATE_CLOSED` state word observed on call entry.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn record_success_for_closed(&self, closed_word: u64) {
        let generation: u32 = ((closed_word >> GEN_SHIFT) & GEN_MASK) as u32;
        #[cfg(target_arch = "aarch64")]
        {
            if self.get_state_word().load(Ordering::Relaxed) == closed_word
                && CircuitClock::read_cntvct() < self.get_first_bucket_deadline_ticks()
            {
                self.get_window()
                    .record_success_epoch0_and_clear_consec(generation);
                return;
            }
            self.record_success_for_closed_slow(generation);
        }
        #[cfg(not(target_arch = "aarch64"))]
        self.record_success_internal(Some(generation), self.get_clock().now_ns());
    }

    /// Cold fallback for closed-state `call` failure recording when outside the zero-trip epoch-0 window.
    ///
    /// # Arguments
    ///
    /// - `u32` - Generation observed when the call was admitted.
    #[cfg(target_arch = "aarch64")]
    #[cold]
    #[inline(never)]
    fn record_failure_for_closed_slow(&self, generation: u32) {
        self.record_failure_internal(Some(generation), self.get_clock().now_ns());
    }

    /// Records a failed outcome for a call admitted in `STATE_CLOSED` with packed word `closed_word`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Packed `STATE_CLOSED` state word observed on call entry.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn record_failure_for_closed(&self, closed_word: u64) {
        let generation: u32 = ((closed_word >> GEN_SHIFT) & GEN_MASK) as u32;
        #[cfg(target_arch = "aarch64")]
        {
            if self.get_state_word().load(Ordering::Relaxed) == closed_word
                && CircuitClock::read_cntvct() < self.get_first_bucket_deadline_ticks()
                && self.get_window().record_failure_single_epoch0_no_trip(
                    generation,
                    self.get_fast_no_trip_limit(),
                    self.get_fast_no_trip_lane_threshold(),
                )
            {
                return;
            }
            self.record_failure_for_closed_slow(generation);
        }
        #[cfg(not(target_arch = "aarch64"))]
        self.record_failure_internal(Some(generation), self.get_clock().now_ns());
    }

    /// Non-closed permit acquisition using an already-loaded `state_word` snapshot.
    ///
    /// # Arguments
    ///
    /// - `u64` - Previously loaded non-closed `state_word`.
    ///
    /// # Returns
    ///
    /// - `Result<u64, CircuitDecision>` - Packed permit word on admission or rejection decision.
    #[inline(always)]
    fn acquire_async_permit_non_closed(&self, initial: u64) -> Result<u64, CircuitDecision> {
        let now_ns: u64 = self.get_clock().now_ns();
        let decision: CircuitDecision = if (initial >> STATE_SHIFT) == STATE_OPEN {
            fence(Ordering::Acquire);
            let generation: u32 = ((initial >> GEN_SHIFT) & GEN_MASK) as u32;
            let opened_at: u64 = self.load_opened_at_relaxed(generation);
            let elapsed: u64 = now_ns.saturating_sub(opened_at);
            let cooldown_ns: u64 = self.get_config().get_cooldown_ns();
            if elapsed < cooldown_ns {
                return Err(CircuitDecision::new(
                    false,
                    CircuitState::Open,
                    generation,
                    cooldown_ns - elapsed,
                    false,
                ));
            }
            self.try_acquire_slow_at_ns(now_ns)
        } else {
            self.try_acquire_slow_at_ns(now_ns)
        };
        if decision.is_allowed() {
            Ok((STATE_HALF_OPEN << STATE_SHIFT)
                | (u64::from(decision.get_generation()) << GEN_SHIFT))
        } else {
            Err(decision)
        }
    }

    /// Executes an async `operation` protected by the circuit breaker, automatically recording its outcome.
    ///
    /// # Arguments
    ///
    /// - `F` - Async operation factory returning a future of `Result<T, E>`.
    ///
    /// # Returns
    ///
    /// - `Result<T, CallError<E>>` - Operation result or `CallError::Rejected` / `CallError::Inner`.
    #[inline(always)]
    pub async fn call_async<T, E, F, Fut>(&self, operation: F) -> Result<T, CallError<E>>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<T, E>>,
    {
        let current: u64 = self.get_state_word().load(Ordering::Relaxed);
        let permit_word: u64 = if (current >> STATE_SHIFT) == STATE_CLOSED {
            current
        } else {
            match self.acquire_async_permit_non_closed(current) {
                Ok(word) => word,
                Err(rejected) => {
                    return Err(CallError::Rejected {
                        state: rejected.get_state(),
                        retry_after_ns: rejected.get_retry_after_ns(),
                    });
                }
            }
        };
        let guard: AsyncCallGuard<'_> = AsyncCallGuard {
            breaker: self,
            permit_word,
        };
        let result: Result<T, E> = operation().await;
        mem::forget(guard);
        match result {
            Ok(value) => {
                if (permit_word >> STATE_SHIFT) == STATE_CLOSED {
                    self.record_success_for_closed(permit_word);
                } else {
                    self.record_success_internal(
                        Some(((permit_word >> GEN_SHIFT) & GEN_MASK) as u32),
                        self.get_clock().now_ns(),
                    );
                }
                Ok(value)
            }
            Err(err) => {
                if (permit_word >> STATE_SHIFT) == STATE_CLOSED {
                    self.record_failure_for_closed(permit_word);
                } else {
                    self.record_failure_internal(
                        Some(((permit_word >> GEN_SHIFT) & GEN_MASK) as u32),
                        self.get_clock().now_ns(),
                    );
                }
                Err(CallError::Inner(err))
            }
        }
    }

    /// Cold fallback for [`CircuitBreaker::record_success`] when outside the epoch-0 closed window.
    #[cfg(target_arch = "aarch64")]
    #[cold]
    #[inline(never)]
    fn record_success_live_slow(&self) {
        self.record_success_at_ns(self.get_clock().now_ns());
    }

    /// Records a successful call outcome using the embedded monotonic clock.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    #[inline(always)]
    pub fn record_success(&self) {
        #[cfg(target_arch = "aarch64")]
        {
            let current: u64 = self.get_state_word().load(Ordering::Relaxed);
            if (current >> STATE_SHIFT) == STATE_CLOSED
                && CircuitClock::read_cntvct() < self.get_first_bucket_deadline_ticks()
            {
                let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
                self.get_window()
                    .record_success_epoch0_and_clear_consec(generation);
                return;
            }
            self.record_success_live_slow();
        }
        #[cfg(not(target_arch = "aarch64"))]
        self.record_success_at_ns(self.get_clock().now_ns());
    }

    /// Records a successful call outcome at monotonic timestamp `now_ns`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    #[inline(always)]
    pub fn record_success_at_ns(&self, now_ns: u64) {
        self.record_success_internal(None, now_ns);
    }

    /// Cold fallback for [`CircuitBreaker::record_success_for`] when outside the epoch-0 closed window.
    ///
    /// # Arguments
    ///
    /// - `CircuitDecision` - The decision obtained before executing the call.
    #[cfg(target_arch = "aarch64")]
    #[cold]
    #[inline(never)]
    fn record_success_for_live_slow(&self, decision: CircuitDecision) {
        self.record_success_internal(Some(decision.get_generation()), self.get_clock().now_ns());
    }

    /// Records a successful outcome tied to a prior `CircuitDecision`, ignoring stale generations.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `CircuitDecision` - The decision obtained before executing the call.
    #[inline(always)]
    pub fn record_success_for(&self, decision: CircuitDecision) {
        if !decision.is_allowed() {
            return;
        }
        #[cfg(target_arch = "aarch64")]
        {
            let current: u64 = self.get_state_word().load(Ordering::Relaxed);
            let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
            if decision.get_generation() != generation {
                return;
            }
            if (current >> STATE_SHIFT) == STATE_CLOSED
                && CircuitClock::read_cntvct() < self.get_first_bucket_deadline_ticks()
            {
                self.get_window()
                    .record_success_epoch0_and_clear_consec(generation);
                return;
            }
            self.record_success_for_live_slow(decision);
        }
        #[cfg(not(target_arch = "aarch64"))]
        self.record_success_internal(Some(decision.get_generation()), self.get_clock().now_ns());
    }

    /// Records a successful outcome for `decision` at `now_ns`, ignoring stale generations.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `CircuitDecision` - The decision obtained before executing the call.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    #[inline(always)]
    pub fn record_success_for_at_ns(&self, decision: CircuitDecision, now_ns: u64) {
        if !decision.is_allowed() {
            return;
        }
        self.record_success_internal(Some(decision.get_generation()), now_ns);
    }

    /// Cold fallback for [`CircuitBreaker::record_failure`] when outside the zero-trip epoch-0 window.
    #[cfg(target_arch = "aarch64")]
    #[cold]
    #[inline(never)]
    fn record_failure_live_slow(&self) {
        self.record_failure_at_ns(self.get_clock().now_ns());
    }

    /// Records a failed call outcome using the embedded monotonic clock.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    #[inline(always)]
    pub fn record_failure(&self) {
        #[cfg(target_arch = "aarch64")]
        {
            let current: u64 = self.get_state_word().load(Ordering::Relaxed);
            if (current >> STATE_SHIFT) == STATE_CLOSED
                && CircuitClock::read_cntvct() < self.get_first_bucket_deadline_ticks()
            {
                let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
                if self.get_window().record_failure_single_epoch0_no_trip(
                    generation,
                    self.get_fast_no_trip_limit(),
                    self.get_fast_no_trip_lane_threshold(),
                ) {
                    return;
                }
            }
            self.record_failure_live_slow();
        }
        #[cfg(not(target_arch = "aarch64"))]
        self.record_failure_at_ns(self.get_clock().now_ns());
    }

    /// Records a failed call outcome at monotonic timestamp `now_ns`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    #[inline(always)]
    pub fn record_failure_at_ns(&self, now_ns: u64) {
        self.record_failure_internal(None, now_ns);
    }

    /// Cold fallback for [`CircuitBreaker::record_failure_for`] when outside the zero-trip epoch-0 window.
    ///
    /// # Arguments
    ///
    /// - `CircuitDecision` - The decision obtained before executing the call.
    #[cfg(target_arch = "aarch64")]
    #[cold]
    #[inline(never)]
    fn record_failure_for_live_slow(&self, decision: CircuitDecision) {
        self.record_failure_internal(Some(decision.get_generation()), self.get_clock().now_ns());
    }

    /// Records a failed outcome tied to a prior `CircuitDecision`, ignoring stale generations.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `CircuitDecision` - The decision obtained before executing the call.
    #[inline(always)]
    pub fn record_failure_for(&self, decision: CircuitDecision) {
        if !decision.is_allowed() {
            return;
        }
        #[cfg(target_arch = "aarch64")]
        {
            let current: u64 = self.get_state_word().load(Ordering::Relaxed);
            let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
            if decision.get_generation() != generation {
                return;
            }
            if (current >> STATE_SHIFT) == STATE_CLOSED
                && CircuitClock::read_cntvct() < self.get_first_bucket_deadline_ticks()
                && self.get_window().record_failure_single_epoch0_no_trip(
                    generation,
                    self.get_fast_no_trip_limit(),
                    self.get_fast_no_trip_lane_threshold(),
                )
            {
                return;
            }
            self.record_failure_for_live_slow(decision);
        }
        #[cfg(not(target_arch = "aarch64"))]
        self.record_failure_internal(Some(decision.get_generation()), self.get_clock().now_ns());
    }

    /// Records a failed outcome for `decision` at `now_ns`, ignoring stale generations.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `CircuitDecision` - The decision obtained before executing the call.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    #[inline(always)]
    pub fn record_failure_for_at_ns(&self, decision: CircuitDecision, now_ns: u64) {
        if !decision.is_allowed() {
            return;
        }
        self.record_failure_internal(Some(decision.get_generation()), now_ns);
    }

    /// Cold fallback for [`CircuitBreaker::record_success_batch`] when outside the epoch-0 closed window.
    ///
    /// # Arguments
    ///
    /// - `u64` - Number of successful calls to record.
    #[cfg(target_arch = "aarch64")]
    #[cold]
    #[inline(never)]
    fn record_success_batch_live_slow(&self, count: u64) {
        self.record_success_batch_at_ns(count, self.get_clock().now_ns());
    }

    /// Records `count` successful call outcomes using the embedded monotonic clock in one window update.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `u64` - Number of successful calls to record.
    #[inline(always)]
    pub fn record_success_batch(&self, count: u64) {
        #[cfg(target_arch = "aarch64")]
        {
            if count != 0 {
                let current: u64 = self.get_state_word().load(Ordering::Relaxed);
                if (current >> STATE_SHIFT) == STATE_CLOSED
                    && CircuitClock::read_cntvct() < self.get_first_bucket_deadline_ticks()
                {
                    let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
                    self.get_window()
                        .record_success_batch_epoch0_and_clear_consec(generation, count);
                    return;
                }
            }
            self.record_success_batch_live_slow(count);
        }
        #[cfg(not(target_arch = "aarch64"))]
        self.record_success_batch_at_ns(count, self.get_clock().now_ns());
    }

    /// Records `count` successful call outcomes at monotonic timestamp `now_ns` in one window update.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `u64` - Number of successful calls to record.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    #[inline(always)]
    pub fn record_success_batch_at_ns(&self, count: u64, now_ns: u64) {
        if count == 0 {
            return;
        }
        let current: u64 = self.get_state_word().load(Ordering::Relaxed);
        let tag: u64 = current >> STATE_SHIFT;
        if tag == STATE_CLOSED {
            let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
            self.get_window()
                .record_success_batch_and_clear_consec(generation, now_ns, count);
            return;
        }
        if tag == STATE_HALF_OPEN {
            self.record_success_half_open_batch(None, count.min(u64::from(u16::MAX)) as u16);
        }
    }

    /// Cold fallback for [`CircuitBreaker::record_failure_batch`] when outside the zero-trip epoch-0 window.
    ///
    /// # Arguments
    ///
    /// - `u64` - Number of failed calls to record.
    #[cfg(target_arch = "aarch64")]
    #[cold]
    #[inline(never)]
    fn record_failure_batch_live_slow(&self, count: u64) {
        self.record_failure_batch_at_ns(count, self.get_clock().now_ns());
    }

    /// Records `count` failed call outcomes using the embedded monotonic clock in one window update.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `u64` - Number of failed calls to record.
    #[inline(always)]
    pub fn record_failure_batch(&self, count: u64) {
        #[cfg(target_arch = "aarch64")]
        {
            if count != 0 {
                let current: u64 = self.get_state_word().load(Ordering::Relaxed);
                if (current >> STATE_SHIFT) == STATE_CLOSED
                    && CircuitClock::read_cntvct() < self.get_first_bucket_deadline_ticks()
                {
                    let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
                    if self.get_window().record_failure_batch_epoch0_no_trip(
                        generation,
                        count,
                        self.get_fast_no_trip_limit(),
                    ) {
                        return;
                    }
                }
            }
            self.record_failure_batch_live_slow(count);
        }
        #[cfg(not(target_arch = "aarch64"))]
        self.record_failure_batch_at_ns(count, self.get_clock().now_ns());
    }

    /// Records `count` failed call outcomes at monotonic timestamp `now_ns` in one window update.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `u64` - Number of failed calls to record.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    #[inline(always)]
    pub fn record_failure_batch_at_ns(&self, count: u64, now_ns: u64) {
        if count == 0 {
            return;
        }
        let current: u64 = self.get_state_word().load(Ordering::Relaxed);
        let tag: u64 = current >> STATE_SHIFT;
        let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
        if tag == STATE_CLOSED {
            let window: &SlidingWindow = self.get_window();
            let epoch: u64 = window.epoch_of(now_ns);
            let (new_consec, fast_failures): (u16, Option<u64>) =
                window.record_failure_batch_at_epoch(generation, epoch, count);
            if let Some(f) = fast_failures
                && f.max(u64::from(new_consec)) < self.get_fast_no_trip_limit()
            {
                return;
            }
            if self.should_trip_closed_at_epoch(generation, new_consec, epoch, fast_failures) {
                self.try_trip_to_open(generation, now_ns);
            }
            return;
        }
        if tag == STATE_HALF_OPEN {
            self.try_trip_to_open(generation, now_ns);
        }
    }

    /// Reads the current saturating consecutive failure streak for closed generation `generation`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Active closed generation.
    ///
    /// # Returns
    ///
    /// - `u16` - Current consecutive failure count in `0..=u16::MAX`.
    #[inline(always)]
    fn load_closed_consecutive(&self, generation: u32) -> u16 {
        self.get_window().load_closed_consecutive(generation)
    }

    /// Cold fallback for [`CircuitBreaker::snapshot`] when outside the closed epoch-0 window.
    ///
    /// # Returns
    ///
    /// - `CircuitSnapshot` - Snapshot of state, window counters, and cooldown timing.
    #[cfg(target_arch = "aarch64")]
    #[cold]
    #[inline(never)]
    fn snapshot_live_slow(&self) -> CircuitSnapshot {
        self.snapshot_at_ns(self.get_clock().now_ns())
    }

    /// Captures a point-in-time diagnostic snapshot using the embedded monotonic clock.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    ///
    /// # Returns
    ///
    /// - `CircuitSnapshot` - Snapshot of state, window counters, and cooldown timing.
    #[inline(always)]
    pub fn snapshot(&self) -> CircuitSnapshot {
        #[cfg(target_arch = "aarch64")]
        {
            let word: u64 = self.get_state_word().load(Ordering::Relaxed);
            if (word >> STATE_SHIFT) == STATE_CLOSED
                && CircuitClock::read_cntvct() < self.get_first_bucket_deadline_ticks()
            {
                let generation: u32 = ((word >> GEN_SHIFT) & GEN_MASK) as u32;
                let (window_successes, window_failures, consecutive_failures): (u64, u64, u16) =
                    self.get_window().sum_epoch0_with_consec(generation);
                return CircuitSnapshot {
                    state: CircuitState::Closed,
                    generation,
                    window_successes,
                    window_failures,
                    consecutive_failures,
                    half_open_dispatched: 0,
                    half_open_succeeded: 0,
                    retry_after_ns: 0,
                };
            }
            self.snapshot_live_slow()
        }
        #[cfg(not(target_arch = "aarch64"))]
        self.snapshot_at_ns(self.get_clock().now_ns())
    }

    /// Captures a point-in-time diagnostic snapshot at monotonic timestamp `now_ns`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `CircuitSnapshot` - Snapshot of state, window counters, and cooldown timing.
    #[inline(always)]
    pub fn snapshot_at_ns(&self, now_ns: u64) -> CircuitSnapshot {
        let mut word: u64 = self.get_state_word().load(Ordering::Relaxed);
        let mut tag: u64 = word >> STATE_SHIFT;
        if tag == STATE_OPEN {
            word = self.get_state_word().load(Ordering::Acquire);
            tag = word >> STATE_SHIFT;
        }
        let generation: u32 = ((word >> GEN_SHIFT) & GEN_MASK) as u32;
        let hi_aux: u16 = ((word >> HI_AUX_SHIFT) & AUX_MASK) as u16;
        if tag == STATE_CLOSED {
            let window: &SlidingWindow = self.get_window();
            let cur_epoch: u64 = window.epoch_of(now_ns);
            if cur_epoch == 0 {
                let (window_successes, window_failures, consecutive_failures): (u64, u64, u16) =
                    window.sum_epoch0_with_consec(generation);
                return CircuitSnapshot {
                    state: CircuitState::Closed,
                    generation,
                    window_successes,
                    window_failures,
                    consecutive_failures,
                    half_open_dispatched: 0,
                    half_open_succeeded: 0,
                    retry_after_ns: 0,
                };
            }
            let (window_successes, window_failures): (u64, u64) =
                window.sum_at_epoch(generation, cur_epoch);
            return CircuitSnapshot {
                state: CircuitState::Closed,
                generation,
                window_successes,
                window_failures,
                consecutive_failures: self.load_closed_consecutive(generation),
                half_open_dispatched: 0,
                half_open_succeeded: 0,
                retry_after_ns: 0,
            };
        }
        if tag == STATE_OPEN {
            let opened_at: u64 = self.load_opened_at_relaxed(generation);
            let elapsed: u64 = now_ns.saturating_sub(opened_at);
            let retry_after_ns: u64 = self.get_config().get_cooldown_ns().saturating_sub(elapsed);
            return CircuitSnapshot {
                state: CircuitState::Open,
                generation,
                window_successes: 0,
                window_failures: 0,
                consecutive_failures: 0,
                half_open_dispatched: 0,
                half_open_succeeded: 0,
                retry_after_ns,
            };
        }
        let lo_aux: u16 = (word & AUX_MASK) as u16;
        CircuitSnapshot {
            state: CircuitState::HalfOpen,
            generation,
            window_successes: 0,
            window_failures: 0,
            consecutive_failures: 0,
            half_open_dispatched: hi_aux,
            half_open_succeeded: lo_aux,
            retry_after_ns: 0,
        }
    }

    /// Resets the breaker to `Closed`, clears all window buckets, and advances generation.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    pub fn reset(&self) {
        let state_atomic: &AtomicU64 = self.get_state_word();
        let _: Result<u64, u64> =
            state_atomic.try_update(Ordering::AcqRel, Ordering::Acquire, |current: u64| {
                let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
                let next_gen: u32 = Self::next_generation(generation);
                Some(Self::pack_state(STATE_CLOSED, next_gen, 0, 0))
            });
        self.get_window().clear();
    }

    /// Forces the breaker into `Open` starting cooldown at the current monotonic time.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    #[inline(always)]
    pub fn force_open(&self) {
        self.force_open_at_ns(self.get_clock().now_ns());
    }

    /// Forces the breaker into `Open` starting cooldown at monotonic timestamp `now_ns`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    pub fn force_open_at_ns(&self, now_ns: u64) {
        let state_atomic: &AtomicU64 = self.get_state_word();
        let cooldown_ns: u64 = self.get_config().get_cooldown_ns();
        let _: Result<u64, u64> =
            state_atomic.try_update(Ordering::AcqRel, Ordering::Acquire, |current: u64| {
                let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
                let next_gen: u32 = Self::next_generation(generation);
                self.store_opened_at(next_gen, now_ns);
                Some(Self::pack_open_state(next_gen, now_ns, cooldown_ns))
            });
    }

    /// Releases a cancelled `HalfOpen` probe slot if the breaker is still in the same generation.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `CircuitDecision` - The decision whose probe slot should be returned.
    pub(crate) fn release_probe_for(&self, decision: CircuitDecision) {
        if !decision.is_probe() {
            return;
        }
        let target_gen: u32 = decision.get_generation();
        let state_atomic: &AtomicU64 = self.get_state_word();
        let _: Result<u64, u64> =
            state_atomic.try_update(Ordering::AcqRel, Ordering::Acquire, |current: u64| {
                let tag: u64 = current >> STATE_SHIFT;
                let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
                if tag != STATE_HALF_OPEN || generation != target_gen {
                    return None;
                }
                let dispatched: u16 = ((current >> HI_AUX_SHIFT) & AUX_MASK) as u16;
                let succeeded: u16 = (current & AUX_MASK) as u16;
                Some(Self::pack_state(
                    STATE_HALF_OPEN,
                    generation,
                    dispatched.saturating_sub(1),
                    succeeded,
                ))
            });
    }

    /// Internal lock-free success recording with optional generation matching.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `Option<u32>` - Optional generation guard from a `CircuitDecision`.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    #[inline(always)]
    pub(crate) fn record_success_internal(&self, expected_gen: Option<u32>, now_ns: u64) {
        let current: u64 = self.get_state_word().load(Ordering::Relaxed);
        if let Some(req_gen) = expected_gen {
            let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
            if req_gen != generation {
                return;
            }
        }
        if (current >> STATE_SHIFT) == STATE_CLOSED {
            let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
            self.get_window()
                .record_success_and_clear_consec(generation, now_ns);
            return;
        }
        self.record_success_slow(expected_gen, current);
    }

    /// Cold path handling `HalfOpen` probe completion on success.
    ///
    /// # Arguments
    ///
    /// - `Option<u32>` - Optional generation guard from a `CircuitDecision`.
    /// - `u64` - Observed packed state word.
    #[cold]
    #[inline(never)]
    fn record_success_slow(&self, expected_gen: Option<u32>, current: u64) {
        if (current >> STATE_SHIFT) == STATE_HALF_OPEN {
            self.record_success_half_open(expected_gen);
        }
    }

    /// Cold path advancing `HalfOpen` probe successes by `delta` in a single atomic CAS.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `Option<u32>` - Optional generation guard from a `CircuitDecision`.
    /// - `u16` - Positive number of successful probes to record.
    #[cold]
    #[inline(never)]
    fn record_success_half_open_batch(&self, expected_gen: Option<u32>, delta: u16) {
        let state_atomic: &AtomicU64 = self.get_state_word();
        let success_threshold: u16 = self.get_config().get_half_open_success_threshold();
        let _: Result<u64, u64> =
            state_atomic.try_update(Ordering::AcqRel, Ordering::Acquire, |current: u64| {
                let tag: u64 = current >> STATE_SHIFT;
                let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
                if let Some(req_gen) = expected_gen
                    && req_gen != generation
                {
                    return None;
                }
                if tag != STATE_HALF_OPEN {
                    return None;
                }
                let dispatched: u16 = ((current >> HI_AUX_SHIFT) & AUX_MASK) as u16;
                let succeeded: u16 = (current & AUX_MASK) as u16;
                let next_succeeded: u16 = succeeded.saturating_add(delta);
                let next_word: u64 = if next_succeeded >= success_threshold {
                    Self::pack_state(STATE_CLOSED, Self::next_generation(generation), 0, 0)
                } else {
                    Self::pack_state(STATE_HALF_OPEN, generation, dispatched, next_succeeded)
                };
                Some(next_word)
            });
    }

    /// Cold path advancing `HalfOpen` probe successes toward `Closed`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `Option<u32>` - Optional generation guard from a `CircuitDecision`.
    #[cold]
    #[inline(never)]
    fn record_success_half_open(&self, expected_gen: Option<u32>) {
        self.record_success_half_open_batch(expected_gen, 1);
    }

    /// Internal lock-free failure recording and threshold evaluation with optional generation matching.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `Option<u32>` - Optional generation guard from a `CircuitDecision`.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    #[inline(always)]
    pub(crate) fn record_failure_internal(&self, expected_gen: Option<u32>, now_ns: u64) {
        let current: u64 = self.get_state_word().load(Ordering::Relaxed);
        let tag: u64 = current >> STATE_SHIFT;
        let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
        if let Some(req_gen) = expected_gen
            && req_gen != generation
        {
            return;
        }
        if tag == STATE_CLOSED {
            let window: &SlidingWindow = self.get_window();
            let (epoch, outcome): (u64, Option<(u16, Option<u64>)>) =
                if now_ns < window.get_bucket_ns() {
                    (
                        0,
                        window.record_failure_epoch0(
                            generation,
                            now_ns,
                            self.get_fast_no_trip_lane_threshold(),
                        ),
                    )
                } else {
                    let ep: u64 = window.get_fast_div().div(now_ns);
                    (
                        ep,
                        window.record_failure_at_epoch(
                            generation,
                            ep,
                            now_ns,
                            self.get_fast_no_trip_lane_threshold(),
                        ),
                    )
                };
            let Some((new_consec, fast_failures)) = outcome else {
                return;
            };
            if let Some(f) = fast_failures
                && f.max(u64::from(new_consec)) < self.get_fast_no_trip_limit()
            {
                return;
            }
            if self.should_trip_closed_at_epoch(generation, new_consec, epoch, fast_failures) {
                self.try_trip_to_open(generation, now_ns);
            }
            return;
        }
        if tag == STATE_HALF_OPEN {
            self.try_trip_to_open(generation, now_ns);
        }
    }

    /// Evaluates configured consecutive-failure, window-count, and window-rate trip predicates.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `u32` - Active closed generation.
    /// - `u16` - Updated consecutive failure count.
    /// - `u64` - Precomputed current bucket epoch.
    /// - `Option<u64>` - Exact single-slot window failure count when already known, or `None`.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when any configured tripping condition is satisfied.
    #[inline(always)]
    pub(crate) fn should_trip_closed_at_epoch(
        &self,
        generation: u32,
        consecutive: u16,
        cur_epoch: u64,
        fast_failures: Option<u64>,
    ) -> bool {
        let cfg: &CircuitBreakerConfig = self.get_config();
        if let Some(consec_limit) = cfg.get_consecutive_failure_threshold()
            && consecutive >= consec_limit
        {
            return true;
        }
        let fail_limit_opt: Option<u64> = cfg.get_failure_threshold();
        let bps_opt: Option<u32> = cfg.get_failure_rate_bps();
        let min_calls: u64 = cfg.get_minimum_calls();
        let window: &SlidingWindow = self.get_window();
        let bps: u32 = match bps_opt {
            Some(val) => val,
            None => {
                let Some(fail_limit) = fail_limit_opt else {
                    return false;
                };
                let failures: u64 = match fast_failures {
                    Some(v) => v,
                    None => window.sum_failures_at_epoch(generation, cur_epoch),
                };
                if failures < fail_limit {
                    return false;
                }
                if failures >= min_calls {
                    return true;
                }
                let successes: u64 = window.sum_successes_at_epoch(generation, cur_epoch);
                return successes.saturating_add(failures) >= min_calls;
            }
        };
        let (successes, failures): (u64, u64) = match fast_failures {
            Some(f) if !window.has_any_successes() => (0, f),
            Some(f) => (window.sum_successes_at_epoch(generation, cur_epoch), f),
            None => window.sum_at_epoch(generation, cur_epoch),
        };
        let total: u64 = successes.saturating_add(failures);
        if total < min_calls {
            return false;
        }
        if let Some(fail_limit) = fail_limit_opt
            && failures >= fail_limit
        {
            return true;
        }
        let lhs: u64 = failures.wrapping_mul(FAILURE_RATE_BPS_SCALE as u64);
        let rhs: u64 = total.wrapping_mul(bps as u64);
        lhs >= rhs
    }

    /// Atomically transitions the breaker from `target_gen` into `Open(target_gen + 1)`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `u32` - Expected current generation.
    /// - `u64` - Monotonic open timestamp in nanoseconds.
    #[cold]
    #[inline(never)]
    pub(crate) fn try_trip_to_open(&self, target_gen: u32, now_ns: u64) {
        let next_gen: u32 = Self::next_generation(target_gen);
        let open_word: u64 =
            Self::pack_open_state(next_gen, now_ns, self.get_config().get_cooldown_ns());
        let state_atomic: &AtomicU64 = self.get_state_word();
        let _: Result<u64, u64> =
            state_atomic.try_update(Ordering::AcqRel, Ordering::Acquire, |current: u64| {
                let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
                (generation == target_gen).then(|| {
                    self.store_opened_at(next_gen, now_ns);
                    open_word
                })
            });
    }

    /// Stores the open timestamp into the slot assigned to `generation`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `u32` - Target `Open` generation.
    /// - `u64` - Monotonic open timestamp in nanoseconds.
    #[inline(always)]
    pub(crate) fn store_opened_at(&self, generation: u32, now_ns: u64) {
        let slot: usize = (generation as usize) & OPENED_AT_SLOT_MASK;
        self.get_opened_at_slots()[slot].store(now_ns, Ordering::Release);
        #[cfg(target_arch = "aarch64")]
        {
            let scale: u64 = self.get_clock().get_scale_q32();
            let guard: u64 = if scale != 0 {
                let deadline_ns: u64 = now_ns.saturating_add(self.get_config().get_cooldown_ns());
                let deadline_ticks: u128 =
                    (u128::from(deadline_ns) << CLOCK_Q32_SHIFT) / u128::from(scale);
                let coarse_ticks: u64 =
                    (deadline_ticks >> OPEN_TICK_SHIFT).min(u128::from(OPEN_TICK_MASK)) as u64;
                let prefix: u64 =
                    (STATE_OPEN << STATE_SHIFT) | ((u64::from(generation) & GEN_MASK) << GEN_SHIFT);
                prefix | coarse_ticks
            } else {
                0
            };
            self.get_open_tick_guard().store(guard, Ordering::Release);
        }
        #[cfg(target_arch = "x86_64")]
        {
            let freq: u64 = self.get_clock().tsc_freq_if_hw();
            let guard: u64 = if freq != 0 {
                let deadline_ns: u64 = now_ns.saturating_add(self.get_config().get_cooldown_ns());
                let deadline_ticks: u128 =
                    (u128::from(deadline_ns) * u128::from(freq)) / u128::from(NANOS_PER_SEC);
                let coarse_ticks: u64 =
                    (deadline_ticks >> OPEN_TICK_SHIFT).min(u128::from(OPEN_TICK_MASK)) as u64;
                let prefix: u64 =
                    (STATE_OPEN << STATE_SHIFT) | ((u64::from(generation) & GEN_MASK) << GEN_SHIFT);
                prefix | coarse_ticks
            } else {
                0
            };
            self.get_open_tick_guard().store(guard, Ordering::Release);
        }
    }

    /// Loads the open timestamp for `generation` after an established `Acquire` synchronization.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `u32` - Active `Open` generation.
    ///
    /// # Returns
    ///
    /// - `u64` - Monotonic timestamp when the circuit entered `Open`.
    #[inline(always)]
    pub(crate) fn load_opened_at_relaxed(&self, generation: u32) -> u64 {
        let slot: usize = (generation as usize) & OPENED_AT_SLOT_MASK;
        self.get_opened_at_slots()[slot].load(Ordering::Relaxed)
    }

    /// Packs an `Open` state word embedding a 32-bit coarse cooldown deadline (`1024ns` granularity).
    ///
    /// # Arguments
    ///
    /// - `u32` - Active 30-bit generation counter.
    /// - `u64` - Monotonic timestamp when the circuit opened.
    /// - `u64` - Configured cooldown duration in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `u64` - Packed `Open` state word enabling single-load fence-free fast rejection.
    #[inline(always)]
    pub(crate) fn pack_open_state(generation: u32, opened_at: u64, cooldown_ns: u64) -> u64 {
        let deadline: u64 = opened_at.saturating_add(cooldown_ns);
        let coarse: u64 = if deadline <= COARSE_DEADLINE_MAX_NS {
            deadline >> COARSE_DEADLINE_SHIFT
        } else {
            0
        };
        (STATE_OPEN << STATE_SHIFT) | (((generation as u64) & GEN_MASK) << GEN_SHIFT) | coarse
    }

    /// Packs state tag, 30-bit generation, and two 16-bit counters into one `u64`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Encoded 2-bit state tag.
    /// - `u32` - 30-bit generation counter.
    /// - `u16` - Upper 16-bit counter.
    /// - `u16` - Lower 16-bit counter.
    ///
    /// # Returns
    ///
    /// - `u64` - Packed state word.
    #[inline(always)]
    pub(crate) fn pack_state(tag: u64, generation: u32, hi_aux: u16, lo_aux: u16) -> u64 {
        (tag << STATE_SHIFT)
            | (((generation as u64) & GEN_MASK) << GEN_SHIFT)
            | ((hi_aux as u64) << HI_AUX_SHIFT)
            | (lo_aux as u64)
    }

    /// Advances the 30-bit generation counter with wraparound.
    ///
    /// # Arguments
    ///
    /// - `u32` - Current generation.
    ///
    /// # Returns
    ///
    /// - `u32` - Next generation in `0..2^30`.
    #[inline(always)]
    pub(crate) fn next_generation(generation: u32) -> u32 {
        (((generation as u64).wrapping_add(1)) & GEN_MASK) as u32
    }

    /// Decodes the 2-bit state tag from a packed state word.
    ///
    /// # Arguments
    ///
    /// - `u64` - Packed state word.
    ///
    /// # Returns
    ///
    /// - `CircuitState` - Decoded lifecycle state.
    #[inline(always)]
    pub(crate) fn decode_state(word: u64) -> CircuitState {
        match word >> STATE_SHIFT {
            STATE_OPEN => CircuitState::Open,
            STATE_HALF_OPEN => CircuitState::HalfOpen,
            _ => CircuitState::Closed,
        }
    }
}

#[cfg(test)]
#[path = "../../tests/probe_generation/mod.rs"]
mod tests;
