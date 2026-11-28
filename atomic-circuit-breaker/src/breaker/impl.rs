use super::*;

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
        Ok(Self {
            config,
            clock,
            state_word: AtomicU64::new(Self::pack_state(STATE_CLOSED, 0, 0, 0)),
            opened_at_slots,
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
        &self.state_word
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
        &self.opened_at_slots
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
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    ///
    /// # Returns
    ///
    /// - `CircuitState` - Current state (`Closed`, `Open`, or `HalfOpen`).
    #[inline(always)]
    pub fn state(&self) -> CircuitState {
        Self::decode_state(self.get_state_word().load(Ordering::Acquire))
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
        self.try_acquire_at_ns(self.get_clock().now_ns())
            .is_allowed()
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
        self.try_acquire_at_ns(now_ns).is_allowed()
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
        let state_atomic: &AtomicU64 = self.get_state_word();
        let cooldown_ns: u64 = self.get_config().get_cooldown_ns();
        let max_probes: u16 = self.get_config().get_half_open_max_probes();
        let mut current: u64 = state_atomic.load(Ordering::Acquire);
        loop {
            let tag: u64 = current >> STATE_SHIFT;
            let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
            if tag == STATE_CLOSED {
                return CircuitDecision::new(true, CircuitState::Closed, generation, 0, false);
            }
            if tag == STATE_OPEN {
                let opened_at: u64 = self.load_opened_at(generation);
                let elapsed: u64 = now_ns.saturating_sub(opened_at);
                if elapsed < cooldown_ns {
                    return CircuitDecision::new(
                        false,
                        CircuitState::Open,
                        generation,
                        cooldown_ns - elapsed,
                        false,
                    );
                }
                let next_gen: u32 = Self::next_generation(generation);
                let half_open_word: u64 = Self::pack_state(STATE_HALF_OPEN, next_gen, 1, 0);
                match state_atomic.compare_exchange_weak(
                    current,
                    half_open_word,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                ) {
                    Ok(_) => {
                        return CircuitDecision::new(
                            true,
                            CircuitState::HalfOpen,
                            next_gen,
                            0,
                            true,
                        );
                    }
                    Err(observed) => {
                        current = observed;
                        continue;
                    }
                }
            }
            let dispatched: u16 = ((current >> HI_AUX_SHIFT) & AUX_MASK) as u16;
            let succeeded: u16 = (current & AUX_MASK) as u16;
            if dispatched >= max_probes {
                return CircuitDecision::new(false, CircuitState::HalfOpen, generation, 0, false);
            }
            let next_word: u64 =
                Self::pack_state(STATE_HALF_OPEN, generation, dispatched + 1, succeeded);
            match state_atomic.compare_exchange_weak(
                current,
                next_word,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => {
                    return CircuitDecision::new(true, CircuitState::HalfOpen, generation, 0, true);
                }
                Err(observed) => {
                    current = observed;
                }
            }
        }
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
    pub fn call<T, E, F>(&self, operation: F) -> Result<T, CallError<E>>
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

    /// Records a successful call outcome using the embedded monotonic clock.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    #[inline(always)]
    pub fn record_success(&self) {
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

    /// Records a successful outcome tied to a prior `CircuitDecision`, ignoring stale generations.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `CircuitDecision` - The decision obtained before executing the call.
    #[inline(always)]
    pub fn record_success_for(&self, decision: CircuitDecision) {
        self.record_success_for_at_ns(decision, self.get_clock().now_ns());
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

    /// Records a failed call outcome using the embedded monotonic clock.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    #[inline(always)]
    pub fn record_failure(&self) {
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

    /// Records a failed outcome tied to a prior `CircuitDecision`, ignoring stale generations.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `CircuitDecision` - The decision obtained before executing the call.
    #[inline(always)]
    pub fn record_failure_for(&self, decision: CircuitDecision) {
        self.record_failure_for_at_ns(decision, self.get_clock().now_ns());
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
    pub fn snapshot_at_ns(&self, now_ns: u64) -> CircuitSnapshot {
        let word: u64 = self.get_state_word().load(Ordering::Acquire);
        let state: CircuitState = Self::decode_state(word);
        let generation: u32 = ((word >> GEN_SHIFT) & GEN_MASK) as u32;
        let hi_aux: u16 = ((word >> HI_AUX_SHIFT) & AUX_MASK) as u16;
        let lo_aux: u16 = (word & AUX_MASK) as u16;
        let (window_successes, window_failures): (u64, u64) = match state {
            CircuitState::Closed => self.get_window().sum(generation, now_ns),
            _ => (0, 0),
        };
        let consecutive_failures: u16 = match state {
            CircuitState::Closed => hi_aux,
            _ => 0,
        };
        let (half_open_dispatched, half_open_succeeded): (u16, u16) = match state {
            CircuitState::HalfOpen => (hi_aux, lo_aux),
            _ => (0, 0),
        };
        let retry_after_ns: u64 = match state {
            CircuitState::Open => {
                let opened_at: u64 = self.load_opened_at(generation);
                let elapsed: u64 = now_ns.saturating_sub(opened_at);
                self.get_config().get_cooldown_ns().saturating_sub(elapsed)
            }
            _ => 0,
        };
        CircuitSnapshot {
            state,
            generation,
            window_successes,
            window_failures,
            consecutive_failures,
            half_open_dispatched,
            half_open_succeeded,
            retry_after_ns,
        }
    }

    /// Resets the breaker to `Closed`, clears all window buckets, and advances generation.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    pub fn reset(&self) {
        let state_atomic: &AtomicU64 = self.get_state_word();
        let mut current: u64 = state_atomic.load(Ordering::Acquire);
        loop {
            let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
            let next_gen: u32 = Self::next_generation(generation);
            let closed_word: u64 = Self::pack_state(STATE_CLOSED, next_gen, 0, 0);
            match state_atomic.compare_exchange_weak(
                current,
                closed_word,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => {
                    self.get_window().clear();
                    return;
                }
                Err(observed) => {
                    current = observed;
                }
            }
        }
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
        let mut current: u64 = state_atomic.load(Ordering::Acquire);
        loop {
            let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
            let next_gen: u32 = Self::next_generation(generation);
            self.store_opened_at(next_gen, now_ns);
            let open_word: u64 = Self::pack_state(STATE_OPEN, next_gen, 0, 0);
            match state_atomic.compare_exchange_weak(
                current,
                open_word,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => return,
                Err(observed) => {
                    current = observed;
                }
            }
        }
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
        let mut current: u64 = state_atomic.load(Ordering::Acquire);
        loop {
            let tag: u64 = current >> STATE_SHIFT;
            let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
            if tag != STATE_HALF_OPEN || generation != target_gen {
                return;
            }
            let dispatched: u16 = ((current >> HI_AUX_SHIFT) & AUX_MASK) as u16;
            let succeeded: u16 = (current & AUX_MASK) as u16;
            if dispatched == 0 {
                return;
            }
            let next_word: u64 =
                Self::pack_state(STATE_HALF_OPEN, generation, dispatched - 1, succeeded);
            match state_atomic.compare_exchange_weak(
                current,
                next_word,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => return,
                Err(observed) => {
                    current = observed;
                }
            }
        }
    }

    /// Internal lock-free success recording with optional generation matching.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `Option<u32>` - Optional generation guard from a `CircuitDecision`.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    pub(crate) fn record_success_internal(&self, expected_gen: Option<u32>, now_ns: u64) {
        let state_atomic: &AtomicU64 = self.get_state_word();
        let success_threshold: u16 = self.get_config().get_half_open_success_threshold();
        let mut current: u64 = state_atomic.load(Ordering::Acquire);
        loop {
            let tag: u64 = current >> STATE_SHIFT;
            let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
            if let Some(req_gen) = expected_gen
                && req_gen != generation
            {
                return;
            }
            if tag == STATE_CLOSED {
                self.get_window().record_success(generation, now_ns);
                let consec: u16 = ((current >> HI_AUX_SHIFT) & AUX_MASK) as u16;
                if consec == 0 {
                    return;
                }
                let cleared: u64 = Self::pack_state(STATE_CLOSED, generation, 0, 0);
                let _: Result<u64, u64> = state_atomic.compare_exchange(
                    current,
                    cleared,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                );
                return;
            }
            if tag == STATE_HALF_OPEN {
                let dispatched: u16 = ((current >> HI_AUX_SHIFT) & AUX_MASK) as u16;
                let succeeded: u16 = (current & AUX_MASK) as u16;
                let next_succeeded: u16 = succeeded.saturating_add(1);
                let next_word: u64 = if next_succeeded >= success_threshold {
                    Self::pack_state(STATE_CLOSED, Self::next_generation(generation), 0, 0)
                } else {
                    Self::pack_state(STATE_HALF_OPEN, generation, dispatched, next_succeeded)
                };
                match state_atomic.compare_exchange_weak(
                    current,
                    next_word,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                ) {
                    Ok(_) => return,
                    Err(observed) => {
                        current = observed;
                        continue;
                    }
                }
            }
            return;
        }
    }

    /// Internal lock-free failure recording and threshold evaluation with optional generation matching.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `Option<u32>` - Optional generation guard from a `CircuitDecision`.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    pub(crate) fn record_failure_internal(&self, expected_gen: Option<u32>, now_ns: u64) {
        let current: u64 = self.get_state_word().load(Ordering::Acquire);
        let tag: u64 = current >> STATE_SHIFT;
        let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
        if let Some(req_gen) = expected_gen
            && req_gen != generation
        {
            return;
        }
        if tag == STATE_HALF_OPEN {
            self.try_trip_to_open(generation, now_ns);
            return;
        }
        if tag == STATE_CLOSED {
            self.get_window().record_failure(generation, now_ns);
            let new_consec: u16 = self.increment_closed_consecutive(generation);
            if self.should_trip_closed(generation, new_consec, now_ns) {
                self.try_trip_to_open(generation, now_ns);
            }
        }
    }

    /// Atomically increments the consecutive failure streak while staying in `Closed(generation)`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `u32` - Active closed generation.
    ///
    /// # Returns
    ///
    /// - `u16` - Updated consecutive failure count (`0` if state transitioned away).
    #[inline(always)]
    pub(crate) fn increment_closed_consecutive(&self, target_gen: u32) -> u16 {
        let state_atomic: &AtomicU64 = self.get_state_word();
        let mut current: u64 = state_atomic.load(Ordering::Acquire);
        loop {
            let tag: u64 = current >> STATE_SHIFT;
            let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
            if tag != STATE_CLOSED || generation != target_gen {
                return 0;
            }
            let consec: u16 = ((current >> HI_AUX_SHIFT) & AUX_MASK) as u16;
            let next_consec: u16 = consec.saturating_add(1);
            let next_word: u64 = Self::pack_state(STATE_CLOSED, generation, next_consec, 0);
            match state_atomic.compare_exchange_weak(
                current,
                next_word,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => return next_consec,
                Err(observed) => {
                    current = observed;
                }
            }
        }
    }

    /// Evaluates configured consecutive-failure, window-count, and window-rate trip predicates.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `u32` - Active closed generation.
    /// - `u16` - Updated consecutive failure count.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when any configured tripping condition is satisfied.
    #[inline(always)]
    pub(crate) fn should_trip_closed(
        &self,
        generation: u32,
        consecutive: u16,
        now_ns: u64,
    ) -> bool {
        let cfg: &CircuitBreakerConfig = self.get_config();
        if let Some(consec_limit) = cfg.get_consecutive_failure_threshold()
            && consecutive >= consec_limit
        {
            return true;
        }
        let has_count_rule: bool = cfg.get_failure_threshold().is_some();
        let has_rate_rule: bool = cfg.get_failure_rate_bps().is_some();
        if !has_count_rule && !has_rate_rule {
            return false;
        }
        let (successes, failures): (u64, u64) = self.get_window().sum(generation, now_ns);
        let total: u64 = successes.saturating_add(failures);
        if total < cfg.get_minimum_calls() {
            return false;
        }
        if let Some(fail_limit) = cfg.get_failure_threshold()
            && failures >= fail_limit
        {
            return true;
        }
        if let Some(bps) = cfg.get_failure_rate_bps() {
            let lhs: u128 = (failures as u128).saturating_mul(FAILURE_RATE_BPS_SCALE as u128);
            let rhs: u128 = (total as u128).saturating_mul(bps as u128);
            if lhs >= rhs {
                return true;
            }
        }
        false
    }

    /// Atomically transitions the breaker from `target_gen` into `Open(target_gen + 1)`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The circuit breaker.
    /// - `u32` - Expected current generation.
    /// - `u64` - Monotonic open timestamp in nanoseconds.
    #[inline(always)]
    pub(crate) fn try_trip_to_open(&self, target_gen: u32, now_ns: u64) {
        let next_gen: u32 = Self::next_generation(target_gen);
        let open_word: u64 = Self::pack_state(STATE_OPEN, next_gen, 0, 0);
        let state_atomic: &AtomicU64 = self.get_state_word();
        let mut current: u64 = state_atomic.load(Ordering::Acquire);
        loop {
            let tag: u64 = current >> STATE_SHIFT;
            let generation: u32 = ((current >> GEN_SHIFT) & GEN_MASK) as u32;
            if generation != target_gen || tag == STATE_OPEN {
                return;
            }
            self.store_opened_at(next_gen, now_ns);
            match state_atomic.compare_exchange_weak(
                current,
                open_word,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => return,
                Err(observed) => {
                    current = observed;
                }
            }
        }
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
    }

    /// Loads the open timestamp for `generation`.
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
    pub(crate) fn load_opened_at(&self, generation: u32) -> u64 {
        let slot: usize = (generation as usize) & OPENED_AT_SLOT_MASK;
        self.get_opened_at_slots()[slot].load(Ordering::Acquire)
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
