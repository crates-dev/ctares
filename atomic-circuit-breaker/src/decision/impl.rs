use super::*;

/// Accessors and duration helpers for `CircuitDecision`.
impl CircuitDecision {
    /// Constructs a new `CircuitDecision`.
    ///
    /// # Arguments
    ///
    /// - `bool` - Whether the call was allowed.
    /// - `CircuitState` - Circuit state observed.
    /// - `u32` - State generation tag.
    /// - `u64` - Remaining cooldown nanoseconds when rejected.
    /// - `bool` - Whether this call holds a half-open probe permit.
    #[inline(always)]
    pub fn new(
        allowed: bool,
        state: CircuitState,
        generation: u32,
        retry_after_ns: u64,
        is_probe: bool,
    ) -> Self {
        Self {
            allowed,
            state,
            generation,
            retry_after_ns,
            is_probe,
        }
    }

    /// Returns whether the call was admitted.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The decision.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if allowed, `false` if rejected.
    #[inline(always)]
    pub fn get_allowed(&self) -> bool {
        self.allowed
    }

    /// Alias for `get_allowed` returning whether the call was admitted.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The decision.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if allowed, `false` if rejected.
    #[inline(always)]
    pub fn is_allowed(&self) -> bool {
        self.get_allowed()
    }

    /// Returns the observed circuit state.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The decision.
    ///
    /// # Returns
    ///
    /// - `CircuitState` - State when evaluated.
    #[inline(always)]
    pub fn get_state(&self) -> CircuitState {
        self.state
    }

    /// Returns the state-transition generation tag of this decision.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The decision.
    ///
    /// # Returns
    ///
    /// - `u32` - Generation number.
    #[inline(always)]
    pub fn get_generation(&self) -> u32 {
        self.generation
    }

    /// Returns the retry-after wait in nanoseconds.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The decision.
    ///
    /// # Returns
    ///
    /// - `u64` - Wait time in nanoseconds.
    #[inline(always)]
    pub fn get_retry_after_ns(&self) -> u64 {
        self.retry_after_ns
    }

    /// Returns the retry-after wait as a `Duration`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The decision.
    ///
    /// # Returns
    ///
    /// - `Duration` - Wait duration before retrying.
    #[inline(always)]
    pub fn retry_after(&self) -> Duration {
        Duration::from_nanos(self.get_retry_after_ns())
    }

    /// Returns whether this decision granted a `HalfOpen` recovery probe permit.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The decision.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when admitted as a half-open probe.
    #[inline(always)]
    pub fn get_is_probe(&self) -> bool {
        self.is_probe
    }

    /// Alias for `get_is_probe`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The decision.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when admitted as a half-open probe.
    #[inline(always)]
    pub fn is_probe(&self) -> bool {
        self.get_is_probe()
    }
}

/// Accessors and derived ratios for `CircuitSnapshot`.
impl CircuitSnapshot {
    /// Returns the observed circuit state.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The snapshot.
    ///
    /// # Returns
    ///
    /// - `CircuitState` - Current circuit state.
    #[inline(always)]
    pub fn get_state(&self) -> CircuitState {
        self.state
    }

    /// Returns the observed state-transition generation.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The snapshot.
    ///
    /// # Returns
    ///
    /// - `u32` - Current generation.
    #[inline(always)]
    pub fn get_generation(&self) -> u32 {
        self.generation
    }

    /// Returns the number of successes inside the active sliding window.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The snapshot.
    ///
    /// # Returns
    ///
    /// - `u64` - Active window success count.
    #[inline(always)]
    pub fn get_window_successes(&self) -> u64 {
        self.window_successes
    }

    /// Returns the number of failures inside the active sliding window.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The snapshot.
    ///
    /// # Returns
    ///
    /// - `u64` - Active window failure count.
    #[inline(always)]
    pub fn get_window_failures(&self) -> u64 {
        self.window_failures
    }

    /// Returns the consecutive failure streak in `Closed` state.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The snapshot.
    ///
    /// # Returns
    ///
    /// - `u16` - Current consecutive failure count.
    #[inline(always)]
    pub fn get_consecutive_failures(&self) -> u16 {
        self.consecutive_failures
    }

    /// Returns the number of probes dispatched in the current `HalfOpen` cycle.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The snapshot.
    ///
    /// # Returns
    ///
    /// - `u16` - Dispatched probe count.
    #[inline(always)]
    pub fn get_half_open_dispatched(&self) -> u16 {
        self.half_open_dispatched
    }

    /// Returns the number of probes succeeded in the current `HalfOpen` cycle.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The snapshot.
    ///
    /// # Returns
    ///
    /// - `u16` - Succeeded probe count.
    #[inline(always)]
    pub fn get_half_open_succeeded(&self) -> u16 {
        self.half_open_succeeded
    }

    /// Returns the remaining open cooldown duration in nanoseconds.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The snapshot.
    ///
    /// # Returns
    ///
    /// - `u64` - Remaining cooldown nanoseconds.
    #[inline(always)]
    pub fn get_retry_after_ns(&self) -> u64 {
        self.retry_after_ns
    }

    /// Returns total calls (`window_successes + window_failures`) in the active sliding window.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The snapshot.
    ///
    /// # Returns
    ///
    /// - `u64` - Total active window calls.
    #[inline(always)]
    pub fn total_calls(&self) -> u64 {
        self.get_window_successes()
            .saturating_add(self.get_window_failures())
    }

    /// Returns the active sliding-window failure ratio in `[0.0, 1.0]`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The snapshot.
    ///
    /// # Returns
    ///
    /// - `f64` - Failure ratio (`0.0` when `total_calls() == 0`).
    #[inline(always)]
    pub fn failure_rate(&self) -> f64 {
        let total: u64 = self.total_calls();
        if total == 0 {
            0.0
        } else {
            (self.get_window_failures() as f64) / (total as f64)
        }
    }
}

/// Permit finalization and cancellation operations for `CircuitGuard`.
impl<'a> CircuitGuard<'a> {
    /// Constructs a new active RAII guard for an admitted `CircuitDecision`.
    ///
    /// # Arguments
    ///
    /// - `&'a CircuitBreaker` - Owning circuit breaker.
    /// - `CircuitDecision` - Admitted decision permit.
    #[inline(always)]
    pub(crate) fn new(breaker: &'a CircuitBreaker, decision: CircuitDecision) -> Self {
        Self {
            breaker,
            decision,
            completed: false,
        }
    }

    /// Returns a reference to the owning `CircuitBreaker`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The guard.
    ///
    /// # Returns
    ///
    /// - `&'a CircuitBreaker` - Owning circuit breaker reference.
    #[inline(always)]
    pub(crate) fn get_breaker(&self) -> &'a CircuitBreaker {
        self.breaker
    }

    /// Returns the underlying admitted `CircuitDecision`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The guard.
    ///
    /// # Returns
    ///
    /// - `CircuitDecision` - The permit decision.
    #[inline(always)]
    pub fn get_decision(&self) -> CircuitDecision {
        self.decision
    }

    /// Returns whether this guard has already been marked completed or cancelled.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The guard.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if finalized.
    #[inline(always)]
    pub(crate) fn get_completed(&self) -> bool {
        self.completed
    }

    /// Sets the guard completion flag.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The guard.
    /// - `bool` - New completion state.
    #[inline(always)]
    pub(crate) fn set_completed(&mut self, value: bool) {
        self.completed = value;
    }

    /// Marks the guarded call as successful and consumes the guard.
    ///
    /// # Arguments
    ///
    /// - `Self` - The active guard.
    #[inline(always)]
    pub fn mark_success(self) {
        let breaker: &'a CircuitBreaker = self.get_breaker();
        let decision: CircuitDecision = self.get_decision();
        mem::forget(self);
        breaker.record_success_for(decision);
    }

    /// Marks the guarded call as failed and consumes the guard.
    ///
    /// # Arguments
    ///
    /// - `Self` - The active guard.
    #[inline(always)]
    pub fn mark_failure(self) {
        let breaker: &'a CircuitBreaker = self.get_breaker();
        let decision: CircuitDecision = self.get_decision();
        mem::forget(self);
        breaker.record_failure_for(decision);
    }

    /// Cancels the permit without recording a success or failure, releasing any half-open probe slot.
    ///
    /// # Arguments
    ///
    /// - `Self` - The active guard.
    #[inline(always)]
    pub fn cancel(self) {
        let breaker: &'a CircuitBreaker = self.get_breaker();
        let decision: CircuitDecision = self.get_decision();
        mem::forget(self);
        breaker.release_probe_for(decision);
    }
}

/// Automatically records a failure if a `CircuitGuard` is dropped without being completed or cancelled.
impl Drop for CircuitGuard<'_> {
    /// Records failure on abnormal exit or panic so half-open probe permits never leak.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The guard being dropped.
    #[inline(always)]
    fn drop(&mut self) {
        if !self.get_completed() {
            self.set_completed(true);
            self.get_breaker().record_failure_for(self.get_decision());
        }
    }
}
