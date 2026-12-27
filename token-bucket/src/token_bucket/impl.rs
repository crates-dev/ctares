use super::*;

/// Configuration constructors and accessors for `TokenBucketConfig`.
impl TokenBucketConfig {
    /// Builds a `TokenBucketConfig` refilling `refill_tokens` every `refill_period_ns` nanoseconds.
    ///
    /// # Arguments
    ///
    /// - `u64` - Maximum bucket capacity (`1..=u32::MAX`).
    /// - `u64` - Tokens added per refill period (`>= 1`).
    /// - `u64` - Refill period duration in nanoseconds (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `Result<Self, RateLimitError>` - Validated configuration or an error.
    #[inline(always)]
    pub fn from_nanos(
        capacity: u64,
        refill_tokens: u64,
        refill_period_ns: u64,
    ) -> Result<Self, RateLimitError> {
        if capacity == 0 || capacity > MAX_TOKEN_BUCKET_CAPACITY {
            return Err(RateLimitError::InvalidCapacity);
        }
        if refill_tokens == 0 {
            return Err(RateLimitError::ZeroRate);
        }
        if refill_period_ns == 0 {
            return Err(RateLimitError::ZeroPeriod);
        }
        let divisor: u64 = Self::gcd_u64(refill_tokens, refill_period_ns);
        let step_tokens: u64 = refill_tokens / divisor;
        let step_ns: u64 = refill_period_ns / divisor;
        let step_ns_div: FastDivU64 = FastDivU64::new(step_ns);
        let step_tokens_div: FastDivU64 = FastDivU64::new(step_tokens);
        let max_refill_steps: u64 = capacity.div_ceil(step_tokens);
        let token_bits: u32 = (TOKEN_STATE_BITS - capacity.leading_zeros()).max(1);
        let token_mask: u64 = (1u64 << token_bits) - 1;
        let step_bits: u32 = TOKEN_STATE_BITS - token_bits;
        let step_mask: u64 = (1u64 << step_bits) - 1;
        let step_half: u64 = 1u64 << (step_bits - 1);
        let max_direct_step: u64 = ((u64::MAX - step_ns) / step_ns).min(step_mask);
        Ok(Self {
            capacity,
            step_tokens,
            step_ns,
            step_ns_div,
            step_tokens_div,
            max_refill_steps,
            token_bits,
            token_mask,
            step_mask,
            step_half,
            max_direct_step,
        })
    }

    /// Builds a `TokenBucketConfig` refilling `refill_tokens` every `refill_period`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Maximum bucket capacity (`1..=u32::MAX`).
    /// - `u64` - Tokens added per refill period (`>= 1`).
    /// - `Duration` - Refill period duration (`>= 1ns`).
    ///
    /// # Returns
    ///
    /// - `Result<Self, RateLimitError>` - Validated configuration or an error.
    #[inline(always)]
    pub fn new(
        capacity: u64,
        refill_tokens: u64,
        refill_period: Duration,
    ) -> Result<Self, RateLimitError> {
        let nanos: u128 = refill_period.as_nanos();
        if nanos == 0 {
            return Err(RateLimitError::ZeroPeriod);
        }
        if nanos > u64::MAX as u128 {
            return Err(RateLimitError::Overflow);
        }
        Self::from_nanos(capacity, refill_tokens, nanos as u64)
    }

    /// Builds a `TokenBucketConfig` refilling `tokens_per_sec` tokens every second.
    ///
    /// # Arguments
    ///
    /// - `u64` - Maximum bucket capacity (`1..=u32::MAX`).
    /// - `u64` - Sustained tokens added per second (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `Result<Self, RateLimitError>` - Validated configuration or an error.
    #[inline(always)]
    pub fn per_second(capacity: u64, tokens_per_sec: u64) -> Result<Self, RateLimitError> {
        Self::from_nanos(capacity, tokens_per_sec, TOKEN_NANOS_PER_SEC)
    }

    /// Returns the maximum token capacity of the bucket.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The token-bucket configuration.
    ///
    /// # Returns
    ///
    /// - `u64` - Maximum token capacity.
    #[inline(always)]
    pub fn get_capacity(&self) -> u64 {
        self.capacity
    }

    /// Returns the reduced token increment per refill step.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The token-bucket configuration.
    ///
    /// # Returns
    ///
    /// - `u64` - Tokens replenished per step.
    #[inline(always)]
    pub fn get_step_tokens(&self) -> u64 {
        self.step_tokens
    }

    /// Returns the reduced refill step interval in nanoseconds.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The token-bucket configuration.
    ///
    /// # Returns
    ///
    /// - `u64` - Step duration in nanoseconds.
    #[inline(always)]
    pub fn get_step_ns(&self) -> u64 {
        self.step_ns
    }

    /// Returns the precomputed reciprocal divider for `step_ns`.
    ///
    /// # Returns
    ///
    /// - `&FastDivU64` - Reciprocal divider reference.
    #[inline(always)]
    pub(crate) fn get_step_ns_div(&self) -> &FastDivU64 {
        &self.step_ns_div
    }

    /// Returns the precomputed reciprocal divider for `step_tokens`.
    ///
    /// # Returns
    ///
    /// - `&FastDivU64` - Reciprocal divider reference.
    #[inline(always)]
    pub(crate) fn get_step_tokens_div(&self) -> &FastDivU64 {
        &self.step_tokens_div
    }

    /// Returns the maximum stored step eligible for division-free same-step matching.
    ///
    /// # Returns
    ///
    /// - `u64` - Inclusive direct-step ceiling.
    #[inline(always)]
    pub(crate) fn get_max_direct_step(&self) -> u64 {
        self.max_direct_step
    }

    /// Computes exact `now_ns / step_ns` without hardware division.
    ///
    /// # Arguments
    ///
    /// - `u64` - Monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `u64` - Refill step index.
    #[inline(always)]
    pub(crate) fn div_step_ns(&self, now_ns: u64) -> u64 {
        self.get_step_ns_div().div(now_ns)
    }

    /// Computes exact `tokens / step_tokens` without hardware division.
    ///
    /// # Arguments
    ///
    /// - `u64` - Token numerator.
    ///
    /// # Returns
    ///
    /// - `u64` - Exact quotient.
    #[inline(always)]
    pub(crate) fn div_step_tokens(&self, tokens: u64) -> u64 {
        self.get_step_tokens_div().div(tokens)
    }

    /// Returns the precomputed step count needed to refill from empty to full capacity.
    ///
    /// # Returns
    ///
    /// - `u64` - Ceiling of `capacity / step_tokens`.
    #[inline(always)]
    pub(crate) fn get_max_refill_steps(&self) -> u64 {
        self.max_refill_steps
    }

    /// Returns the bit width reserved for the packed token count.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The token-bucket configuration.
    ///
    /// # Returns
    ///
    /// - `u32` - Token counter bit width.
    #[inline(always)]
    pub(crate) fn get_token_bits(&self) -> u32 {
        self.token_bits
    }

    /// Returns the bitmask extracting the packed token count.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The token-bucket configuration.
    ///
    /// # Returns
    ///
    /// - `u64` - Token counter bitmask.
    #[inline(always)]
    pub(crate) fn get_token_mask(&self) -> u64 {
        self.token_mask
    }

    /// Returns the bitmask wrapping the refill step index.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The token-bucket configuration.
    ///
    /// # Returns
    ///
    /// - `u64` - Step index bitmask.
    #[inline(always)]
    pub(crate) fn get_step_mask(&self) -> u64 {
        self.step_mask
    }

    /// Returns the half-ring threshold for modular step ordering.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The token-bucket configuration.
    ///
    /// # Returns
    ///
    /// - `u64` - Half-ring step threshold.
    #[inline(always)]
    pub(crate) fn get_step_half(&self) -> u64 {
        self.step_half
    }

    /// Computes the greatest common divisor of two non-zero `u64` values via Euclid's algorithm.
    ///
    /// # Arguments
    ///
    /// - `u64` - First positive integer.
    /// - `u64` - Second positive integer.
    ///
    /// # Returns
    ///
    /// - `u64` - Greatest common divisor.
    #[inline(always)]
    pub(crate) fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
        while b != 0 {
            let rem: u64 = a % b;
            a = b;
            b = rem;
        }
        a
    }
}

/// Lock-free atomic token-bucket operations on `TokenBucketCell`.
impl TokenBucketCell {
    /// Creates a `TokenBucketCell` starting full according to `config`.
    ///
    /// # Arguments
    ///
    /// - `&TokenBucketConfig` - Token-bucket configuration.
    #[inline(always)]
    pub fn full(config: &TokenBucketConfig) -> Self {
        Self {
            packed: AtomicU64::new(config.get_capacity()),
        }
    }

    /// Creates a `TokenBucketCell` starting with `initial_tokens` clamped to `config.get_capacity()`.
    ///
    /// # Arguments
    ///
    /// - `&TokenBucketConfig` - Token-bucket configuration.
    /// - `u64` - Starting number of available tokens.
    #[inline(always)]
    pub fn with_initial_tokens(config: &TokenBucketConfig, initial_tokens: u64) -> Self {
        let clamped: u64 = initial_tokens.min(config.get_capacity());
        Self {
            packed: AtomicU64::new(clamped),
        }
    }

    /// Returns a reference to the packed atomic word.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The token-bucket cell.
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

    /// Resets the bucket to full capacity anchored at `now_ns`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The token-bucket cell.
    /// - `&TokenBucketConfig` - Token-bucket configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    #[inline(always)]
    pub fn reset_at_ns(&self, config: &TokenBucketConfig, now_ns: u64) {
        let step_low: u64 = config.div_step_ns(now_ns) & config.get_step_mask();
        let next: u64 = (step_low << config.get_token_bits()) | config.get_capacity();
        self.get_packed().store(next, Ordering::Release);
    }

    /// Returns whether the bucket is completely full at `now_ns`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The token-bucket cell.
    /// - `&TokenBucketConfig` - Token-bucket configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when available tokens equal configured capacity.
    #[inline(always)]
    pub fn is_idle_at_ns(&self, config: &TokenBucketConfig, now_ns: u64) -> bool {
        Self::is_idle_atomic(self.get_packed(), config, now_ns)
    }

    /// Inspects current token availability at `now_ns` without consuming tokens.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The token-bucket cell.
    /// - `&TokenBucketConfig` - Token-bucket configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Non-mutating availability snapshot.
    #[inline(always)]
    pub fn peek_at_ns(&self, config: &TokenBucketConfig, now_ns: u64) -> RateLimitDecision {
        Self::peek_atomic(self.get_packed(), config, now_ns)
    }

    /// Atomically checks and consumes `cost` tokens at monotonic timestamp `now_ns`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The token-bucket cell.
    /// - `&TokenBucketConfig` - Token-bucket configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    /// - `u64` - Number of tokens to consume.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_n_at_ns(
        &self,
        config: &TokenBucketConfig,
        now_ns: u64,
        cost: u64,
    ) -> RateLimitDecision {
        Self::check_n_atomic(self.get_packed(), config, now_ns, cost)
    }

    /// Checks and consumes `cost` tokens with exclusive `&mut self` access and zero atomic RMW instructions.
    ///
    /// # Arguments
    ///
    /// - `&TokenBucketConfig` - Token-bucket configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    /// - `u64` - Number of tokens to consume.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_n_at_ns_mut(
        &mut self,
        config: &TokenBucketConfig,
        now_ns: u64,
        cost: u64,
    ) -> RateLimitDecision {
        let capacity: u64 = config.get_capacity();
        if config.get_step_tokens() == 1 && cost != 0 && cost <= capacity {
            let token_bits: u32 = config.get_token_bits();
            let token_mask: u64 = config.get_token_mask();
            let step_ns: u64 = config.get_step_ns();
            let packed: &mut u64 = self.get_packed_mut().get_mut();
            let current: u64 = *packed;
            let (cur_step_full, base_rem_ns): (u64, u64) = if step_ns == 1 {
                (now_ns, 1)
            } else {
                let stored_step: u64 = current >> token_bits;
                if stored_step <= config.get_max_direct_step() {
                    let offset: u64 = now_ns.wrapping_sub(stored_step.wrapping_mul(step_ns));
                    if offset < step_ns {
                        let stored_tokens: u64 = current & token_mask;
                        let base_rem: u64 = step_ns - offset;
                        if stored_tokens >= cost {
                            let remaining: u64 = stored_tokens - cost;
                            *packed = (current & !token_mask) | remaining;
                            let reset_after_ns: u64 = base_rem
                                .saturating_add((capacity - remaining - 1).saturating_mul(step_ns));
                            return RateLimitDecision::new(
                                true,
                                remaining,
                                reset_after_ns,
                                0,
                                capacity,
                            );
                        }
                        let needed: u64 = cost - stored_tokens;
                        let retry_after_ns: u64 =
                            base_rem.saturating_add((needed - 1).saturating_mul(step_ns));
                        let reset_after_ns: u64 = base_rem
                            .saturating_add((capacity - stored_tokens - 1).saturating_mul(step_ns));
                        return RateLimitDecision::new(
                            false,
                            stored_tokens,
                            reset_after_ns,
                            retry_after_ns,
                            capacity,
                        );
                    }
                }
                let q: u64 = config.div_step_ns(now_ns);
                (q, step_ns - (now_ns - q.wrapping_mul(step_ns)))
            };
            let cur_step_shifted: u64 = cur_step_full << token_bits;
            let step_delta: i64 = cur_step_shifted.wrapping_sub(current & !token_mask) as i64;
            if step_delta >= 0 {
                let forward_diff: u64 = (step_delta as u64) >> token_bits;
                let stored_tokens: u64 = current & token_mask;
                let is_full: bool = forward_diff >= capacity - stored_tokens;
                let partial_avail: u64 = stored_tokens + forward_diff;
                if is_full || partial_avail >= cost {
                    let remaining: u64 = if is_full {
                        capacity - cost
                    } else {
                        partial_avail - cost
                    };
                    *packed = cur_step_shifted | remaining;
                    let reset_after_ns: u64 = base_rem_ns
                        .saturating_add((capacity - remaining - 1).saturating_mul(step_ns));
                    return RateLimitDecision::new(true, remaining, reset_after_ns, 0, capacity);
                }
                let needed: u64 = cost - partial_avail;
                let retry_after_ns: u64 =
                    base_rem_ns.saturating_add((needed - 1).saturating_mul(step_ns));
                let reset_after_ns: u64 = base_rem_ns
                    .saturating_add((capacity - partial_avail - 1).saturating_mul(step_ns));
                return RateLimitDecision::new(
                    false,
                    partial_avail,
                    reset_after_ns,
                    retry_after_ns,
                    capacity,
                );
            }
        }
        self.check_n_at_ns(config, now_ns, cost)
    }

    /// Checks and consumes 1 token with exclusive `&mut self` access and zero atomic RMW instructions.
    ///
    /// # Arguments
    ///
    /// - `&TokenBucketConfig` - Token-bucket configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_at_ns_mut(
        &mut self,
        config: &TokenBucketConfig,
        now_ns: u64,
    ) -> RateLimitDecision {
        self.check_n_at_ns_mut(config, now_ns, 1)
    }

    /// Atomically acquires up to `max_tokens` available tokens at `now_ns` in a single lock-free CAS.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The token-bucket cell.
    /// - `&TokenBucketConfig` - Token-bucket configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    /// - `u64` - Maximum number of tokens to acquire.
    ///
    /// # Returns
    ///
    /// - `(u64, u64)` - Tuple of `(acquired_tokens, remaining_tokens)`.
    #[inline]
    pub fn try_acquire_batch_at_ns(
        &self,
        config: &TokenBucketConfig,
        now_ns: u64,
        max_tokens: u64,
    ) -> (u64, u64) {
        let token_bits: u32 = config.get_token_bits();
        let step_mask: u64 = config.get_step_mask();
        let cur_step_full: u64 = if config.get_step_ns() == 1 {
            now_ns
        } else {
            config.div_step_ns(now_ns)
        };
        let cur_step_low: u64 = cur_step_full & step_mask;
        let atomic: &AtomicU64 = self.get_packed();
        if max_tokens == 0 {
            let state: u64 = atomic.load(Ordering::Relaxed);
            let (_, available): (u64, u64) = Self::resolve_tokens_at(config, state, cur_step_low);
            return (0, available);
        }
        if config.get_step_tokens() == 1 {
            let capacity: u64 = config.get_capacity();
            let token_mask: u64 = config.get_token_mask();
            let cur_step_shifted: u64 = cur_step_low << token_bits;
            let current: u64 = atomic.load(Ordering::Relaxed);
            let step_delta: i64 = cur_step_shifted.wrapping_sub(current & !token_mask) as i64;
            if step_delta >= 0 {
                let forward_diff: u64 = (step_delta as u64) >> token_bits;
                let stored_tokens: u64 = current & token_mask;
                let available: u64 = stored_tokens.saturating_add(forward_diff).min(capacity);
                if available == 0 {
                    return (0, 0);
                }
                let acquired: u64 = available.min(max_tokens);
                let remaining: u64 = available - acquired;
                let next_packed: u64 = cur_step_shifted | remaining;
                if atomic
                    .compare_exchange_weak(
                        current,
                        next_packed,
                        Ordering::Relaxed,
                        Ordering::Relaxed,
                    )
                    .is_ok()
                {
                    return (acquired, remaining);
                }
            }
        }
        Self::try_acquire_batch_slow(atomic, config, cur_step_low, max_tokens)
    }

    /// Cold CAS loop for `try_acquire_batch_at_ns` handling contention, rewinds, and multi-token refill steps.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Atomic packed state word.
    /// - `&TokenBucketConfig` - Token-bucket configuration.
    /// - `u64` - Masked current step index.
    /// - `u64` - Positive maximum number of tokens to acquire.
    ///
    /// # Returns
    ///
    /// - `(u64, u64)` - Tuple of `(acquired_tokens, remaining_tokens)`.
    #[cold]
    #[inline(never)]
    fn try_acquire_batch_slow(
        atomic: &AtomicU64,
        config: &TokenBucketConfig,
        cur_step_low: u64,
        max_tokens: u64,
    ) -> (u64, u64) {
        let token_bits: u32 = config.get_token_bits();
        let step_mask: u64 = config.get_step_mask();
        let mut result: (u64, u64) = (0, 0);
        let _: Result<u64, u64> =
            atomic.try_update(Ordering::Relaxed, Ordering::Relaxed, |current: u64| {
                let (ahead_steps, available): (u64, u64) =
                    Self::resolve_tokens_at(config, current, cur_step_low);
                let acquired: u64 = available.min(max_tokens);
                let remaining: u64 = available - acquired;
                result = (acquired, remaining);
                if acquired == 0 {
                    return None;
                }
                let next_step_low: u64 = cur_step_low.wrapping_add(ahead_steps) & step_mask;
                Some((next_step_low << token_bits) | remaining)
            });
        result
    }

    /// Evaluates `count` simultaneous unit-cost requests at `now_ns` with zero heap allocation and a single atomic CAS.
    ///
    /// # Arguments
    ///
    /// - `&TokenBucketConfig` - Token-bucket configuration.
    /// - `u64` - Monotonic timestamp in nanoseconds shared by all `count` requests.
    /// - `usize` - Number of unit-cost requests to evaluate.
    /// - `&mut Vec<RateLimitDecision>` - Reusable output buffer cleared and populated in order.
    #[inline]
    pub(crate) fn check_same_ts_batch_at_ns_into(
        &self,
        config: &TokenBucketConfig,
        now_ns: u64,
        count: usize,
        out: &mut Vec<RateLimitDecision>,
    ) {
        out.clear();
        if count == 0 {
            return;
        }
        out.reserve(count);
        let capacity: u64 = config.get_capacity();
        let token_bits: u32 = config.get_token_bits();
        let step_mask: u64 = config.get_step_mask();
        let step_ns: u64 = config.get_step_ns();
        let (cur_step_full, base_rem_ns): (u64, u64) = if step_ns == 1 {
            (now_ns, 1)
        } else {
            let q: u64 = config.div_step_ns(now_ns);
            (q, step_ns - (now_ns - q.wrapping_mul(step_ns)))
        };
        let cur_step_low: u64 = cur_step_full & step_mask;
        let atomic: &AtomicU64 = self.get_packed();
        let count_u64: u64 = count as u64;
        let mut ahead_steps: u64 = 0;
        let mut available: u64 = 0;
        let mut acquired: u64 = 0;
        let mut committed: bool = false;
        if config.get_step_tokens() == 1 {
            let token_mask: u64 = config.get_token_mask();
            let cur_step_shifted: u64 = cur_step_low << token_bits;
            let current: u64 = atomic.load(Ordering::Relaxed);
            let step_delta: i64 = cur_step_shifted.wrapping_sub(current & !token_mask) as i64;
            if step_delta >= 0 {
                let forward_diff: u64 = (step_delta as u64) >> token_bits;
                let stored_tokens: u64 = current & token_mask;
                let avail: u64 = stored_tokens.saturating_add(forward_diff).min(capacity);
                let take: u64 = avail.min(count_u64);
                let next_packed: u64 = cur_step_shifted | (avail - take);
                if take == 0
                    || atomic
                        .compare_exchange_weak(
                            current,
                            next_packed,
                            Ordering::Relaxed,
                            Ordering::Relaxed,
                        )
                        .is_ok()
                {
                    available = avail;
                    acquired = take;
                    committed = true;
                }
            }
        }
        if !committed {
            let _: Result<u64, u64> =
                atomic.try_update(Ordering::Relaxed, Ordering::Relaxed, |current: u64| {
                    let (ahead, avail): (u64, u64) =
                        Self::resolve_tokens_at(config, current, cur_step_low);
                    let take: u64 = avail.min(count_u64);
                    ahead_steps = ahead;
                    available = avail;
                    acquired = take;
                    if take == 0 {
                        return None;
                    }
                    let next_step_low: u64 = cur_step_low.wrapping_add(ahead) & step_mask;
                    Some((next_step_low << token_bits) | (avail - take))
                });
        }
        let admitted: usize = acquired as usize;
        let dst: *mut RateLimitDecision = out.as_mut_ptr();
        if admitted > 0 {
            if config.get_step_tokens() == 1 && ahead_steps == 0 {
                let mut rem: u64 = available;
                let mut reset_ns: u64 =
                    base_rem_ns.saturating_add((capacity - available).saturating_mul(step_ns));
                let mut i: usize = 0;
                while i < admitted {
                    rem -= 1;
                    unsafe {
                        dst.add(i)
                            .write(RateLimitDecision::new(true, rem, reset_ns, 0, capacity));
                    }
                    reset_ns = reset_ns.saturating_add(step_ns);
                    i += 1;
                }
            } else {
                let mut rem: u64 = available;
                let mut i: usize = 0;
                while i < admitted {
                    rem -= 1;
                    let reset_ns: u64 =
                        Self::time_until_tokens_at(config, ahead_steps, base_rem_ns, rem, capacity);
                    unsafe {
                        dst.add(i)
                            .write(RateLimitDecision::new(true, rem, reset_ns, 0, capacity));
                    }
                    i += 1;
                }
            }
        }
        let denied: usize = count - admitted;
        if denied > 0 {
            let reset_ns: u64 =
                Self::time_until_tokens_at(config, ahead_steps, base_rem_ns, 0, capacity);
            let retry_ns: u64 = Self::time_until_tokens_at(config, ahead_steps, base_rem_ns, 0, 1);
            let denied_dec: RateLimitDecision =
                RateLimitDecision::new(false, 0, reset_ns, retry_ns, capacity);
            unsafe {
                slice::from_raw_parts_mut(dst.add(admitted), denied).fill(denied_dec);
            }
        }
        unsafe {
            out.set_len(count);
        }
    }

    /// Evaluates a batch of unit-cost requests at `timestamps_ns` into reusable `out`, coalescing monotonic unit-step batches into a single atomic CAS.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The token-bucket cell.
    /// - `&TokenBucketConfig` - Token-bucket configuration.
    /// - `&[u64]` - Ordered slice of monotonic nanosecond timestamps.
    /// - `&mut Vec<RateLimitDecision>` - Reusable output buffer cleared and populated in timestamp order.
    #[inline]
    pub fn check_batch_at_ns_into(
        &self,
        config: &TokenBucketConfig,
        timestamps_ns: &[u64],
        out: &mut Vec<RateLimitDecision>,
    ) {
        out.clear();
        let len: usize = timestamps_ns.len();
        if len == 0 {
            return;
        }
        out.reserve(len);
        if config.get_step_tokens() == 1 && len >= 2 {
            let capacity: u64 = config.get_capacity();
            let token_bits: u32 = config.get_token_bits();
            let token_mask: u64 = config.get_token_mask();
            let step_mask: u64 = config.get_step_mask();
            let step_ns: u64 = config.get_step_ns();
            let first_ts: u64 = timestamps_ns[0];
            let first_step: u64 = if step_ns == 1 {
                first_ts
            } else {
                config.div_step_ns(first_ts)
            };
            let atomic: &AtomicU64 = self.get_packed();
            let current: u64 = atomic.load(Ordering::Relaxed);
            let first_shifted: u64 = first_step << token_bits;
            let init_delta: i64 = first_shifted.wrapping_sub(current & !token_mask) as i64;
            if init_delta >= 0 {
                let mut sim_tokens: u64 = (current & token_mask)
                    .saturating_add((init_delta as u64) >> token_bits)
                    .min(capacity);
                let mut prev_step: u64 = first_step;
                let mut last_committed_step: u64 = current >> token_bits;
                let mut last_committed_tokens: u64 = current & token_mask;
                let mut mutated: bool = false;
                let mut prev_ts: u64 = first_ts;
                let mut monotonic: bool = true;
                let dst: *mut RateLimitDecision = out.as_mut_ptr();
                let mut i: usize = 0;
                if step_ns == 1 {
                    while i < len {
                        let ts: u64 = unsafe { *timestamps_ns.get_unchecked(i) };
                        if ts < prev_ts {
                            monotonic = false;
                            break;
                        }
                        let diff: u64 = ts - prev_ts;
                        prev_ts = ts;
                        let avail: u64 = sim_tokens.saturating_add(diff).min(capacity);
                        if avail >= 1 {
                            let rem: u64 = avail - 1;
                            sim_tokens = rem;
                            last_committed_step = ts;
                            last_committed_tokens = rem;
                            mutated = true;
                            unsafe {
                                dst.add(i).write(RateLimitDecision::new(
                                    true,
                                    rem,
                                    capacity - rem,
                                    0,
                                    capacity,
                                ));
                            }
                        } else {
                            unsafe {
                                dst.add(i)
                                    .write(RateLimitDecision::new(false, 0, capacity, 1, capacity));
                            }
                        }
                        i += 1;
                    }
                } else {
                    let mut step_end_ns: u64 = first_step
                        .checked_add(1)
                        .and_then(|s: u64| s.checked_mul(step_ns))
                        .unwrap_or(0);
                    let last_ts: u64 = unsafe { *timestamps_ns.get_unchecked(len - 1) };
                    let empty_reset_extra: u64 = (capacity - 1).saturating_mul(step_ns);
                    let no_mul_overflow: bool = capacity.checked_mul(step_ns).is_some();
                    if step_end_ns != 0
                        && no_mul_overflow
                        && last_ts >= first_ts
                        && last_ts < step_end_ns
                    {
                        let allow_n: usize = (sim_tokens as usize).min(len);
                        let mut rem_tokens: u64 = sim_tokens;
                        let mut extra_reset_ns: u64 = (capacity - sim_tokens) * step_ns;
                        let step_ns2: u64 = step_ns.wrapping_mul(2);
                        let step_ns3: u64 = step_ns.wrapping_mul(3);
                        let step_ns4: u64 = step_ns.wrapping_mul(4);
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
                            let r0: u64 = rem_tokens - 1;
                            let r1: u64 = rem_tokens - 2;
                            let r2: u64 = rem_tokens - 3;
                            let r3: u64 = rem_tokens - 4;
                            rem_tokens = r3;
                            let e0: u64 = extra_reset_ns;
                            extra_reset_ns = e0 + step_ns4;
                            unsafe {
                                dst.add(i).write(RateLimitDecision::new(
                                    true,
                                    r0,
                                    (step_end_ns - t0) + e0,
                                    0,
                                    capacity,
                                ));
                                dst.add(i + 1).write(RateLimitDecision::new(
                                    true,
                                    r1,
                                    (step_end_ns - t1) + e0 + step_ns,
                                    0,
                                    capacity,
                                ));
                                dst.add(i + 2).write(RateLimitDecision::new(
                                    true,
                                    r2,
                                    (step_end_ns - t2) + e0 + step_ns2,
                                    0,
                                    capacity,
                                ));
                                dst.add(i + 3).write(RateLimitDecision::new(
                                    true,
                                    r3,
                                    (step_end_ns - t3) + e0 + step_ns3,
                                    0,
                                    capacity,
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
                                rem_tokens -= 1;
                                let reset_after_ns: u64 = (step_end_ns - ts) + extra_reset_ns;
                                extra_reset_ns += step_ns;
                                unsafe {
                                    dst.add(i).write(RateLimitDecision::new(
                                        true,
                                        rem_tokens,
                                        reset_after_ns,
                                        0,
                                        capacity,
                                    ));
                                }
                                i += 1;
                            }
                        }
                        if monotonic {
                            if allow_n > 0 {
                                last_committed_step = first_step;
                                last_committed_tokens = rem_tokens;
                                mutated = true;
                            }
                            while i + 3 < len {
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
                                let b0: u64 = step_end_ns - t0;
                                let b1: u64 = step_end_ns - t1;
                                let b2: u64 = step_end_ns - t2;
                                let b3: u64 = step_end_ns - t3;
                                unsafe {
                                    dst.add(i).write(RateLimitDecision::new(
                                        false,
                                        0,
                                        b0 + empty_reset_extra,
                                        b0,
                                        capacity,
                                    ));
                                    dst.add(i + 1).write(RateLimitDecision::new(
                                        false,
                                        0,
                                        b1 + empty_reset_extra,
                                        b1,
                                        capacity,
                                    ));
                                    dst.add(i + 2).write(RateLimitDecision::new(
                                        false,
                                        0,
                                        b2 + empty_reset_extra,
                                        b2,
                                        capacity,
                                    ));
                                    dst.add(i + 3).write(RateLimitDecision::new(
                                        false,
                                        0,
                                        b3 + empty_reset_extra,
                                        b3,
                                        capacity,
                                    ));
                                }
                                i += 4;
                            }
                            if monotonic {
                                while i < len {
                                    let ts: u64 = unsafe { *timestamps_ns.get_unchecked(i) };
                                    if ts < prev_ts || ts > last_ts {
                                        monotonic = false;
                                        break;
                                    }
                                    prev_ts = ts;
                                    let base_rem_ns: u64 = step_end_ns - ts;
                                    unsafe {
                                        dst.add(i).write(RateLimitDecision::new(
                                            false,
                                            0,
                                            base_rem_ns + empty_reset_extra,
                                            base_rem_ns,
                                            capacity,
                                        ));
                                    }
                                    i += 1;
                                }
                            }
                        }
                    } else {
                        while i < len {
                            let ts: u64 = unsafe { *timestamps_ns.get_unchecked(i) };
                            if ts < prev_ts {
                                monotonic = false;
                                break;
                            }
                            prev_ts = ts;
                            let (cur_step, base_rem_ns, avail): (u64, u64, u64) = if ts
                                < step_end_ns
                            {
                                (prev_step, step_end_ns - ts, sim_tokens)
                            } else {
                                let next_end: u64 = step_end_ns.checked_add(step_ns).unwrap_or(0);
                                if step_end_ns != 0 && ts < next_end {
                                    let step1: u64 = prev_step + 1;
                                    prev_step = step1;
                                    step_end_ns = next_end;
                                    (
                                        step1,
                                        next_end - ts,
                                        sim_tokens.saturating_add(1).min(capacity),
                                    )
                                } else {
                                    let cur_step_val: u64 = config.div_step_ns(ts);
                                    let rem_val: u64 =
                                        step_ns - (ts - cur_step_val.wrapping_mul(step_ns));
                                    let diff_val: u64 = cur_step_val - prev_step;
                                    prev_step = cur_step_val;
                                    step_end_ns = ts.checked_add(rem_val).unwrap_or(0);
                                    (
                                        cur_step_val,
                                        rem_val,
                                        sim_tokens.saturating_add(diff_val).min(capacity),
                                    )
                                }
                            };
                            if avail >= 1 {
                                let rem: u64 = avail - 1;
                                sim_tokens = rem;
                                last_committed_step = cur_step;
                                last_committed_tokens = rem;
                                mutated = true;
                                let reset_after_ns: u64 = if no_mul_overflow {
                                    base_rem_ns + (capacity - rem - 1).wrapping_mul(step_ns)
                                } else {
                                    base_rem_ns.saturating_add(
                                        (capacity - rem - 1).saturating_mul(step_ns),
                                    )
                                };
                                unsafe {
                                    dst.add(i).write(RateLimitDecision::new(
                                        true,
                                        rem,
                                        reset_after_ns,
                                        0,
                                        capacity,
                                    ));
                                }
                            } else {
                                let reset_after_ns: u64 = if no_mul_overflow {
                                    base_rem_ns + empty_reset_extra
                                } else {
                                    base_rem_ns.saturating_add(empty_reset_extra)
                                };
                                unsafe {
                                    dst.add(i).write(RateLimitDecision::new(
                                        false,
                                        0,
                                        reset_after_ns,
                                        base_rem_ns,
                                        capacity,
                                    ));
                                }
                            }
                            i += 1;
                        }
                    }
                }
                let next_packed: u64 =
                    ((last_committed_step & step_mask) << token_bits) | last_committed_tokens;
                if monotonic
                    && (!mutated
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
        }
        let mut i: usize = 0;
        while i < len {
            let ts: u64 = unsafe { *timestamps_ns.get_unchecked(i) };
            out.push(self.check_n_at_ns(config, ts, 1));
            i += 1;
        }
    }

    /// Atomically adds up to `tokens` back into the bucket, saturating at capacity.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The token-bucket cell.
    /// - `&TokenBucketConfig` - Token-bucket configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    /// - `u64` - Number of tokens to refund.
    ///
    /// # Returns
    ///
    /// - `u64` - Available token count after refunding.
    #[inline(always)]
    pub fn refund_at_ns(&self, config: &TokenBucketConfig, now_ns: u64, tokens: u64) -> u64 {
        let capacity: u64 = config.get_capacity();
        let token_bits: u32 = config.get_token_bits();
        let step_mask: u64 = config.get_step_mask();
        let cur_step_low: u64 = config.div_step_ns(now_ns) & step_mask;
        let atomic: &AtomicU64 = self.get_packed();
        let mut next_tokens: u64 = 0;
        let _: Result<u64, u64> =
            atomic.try_update(Ordering::Relaxed, Ordering::Relaxed, |current: u64| {
                let (ahead_steps, available): (u64, u64) =
                    Self::resolve_tokens_at(config, current, cur_step_low);
                next_tokens = available.saturating_add(tokens).min(capacity);
                let next_step_low: u64 = cur_step_low.wrapping_add(ahead_steps) & step_mask;
                Some((next_step_low << token_bits) | next_tokens)
            });
        next_tokens
    }

    /// Checks whether a raw packed atomic token-bucket word is full against precomputed `cur_step_low`.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Atomic packed state word.
    /// - `&TokenBucketConfig` - Token-bucket configuration.
    /// - `u64` - Precomputed masked current step index (`div_step_ns(now_ns) & step_mask`).
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when available tokens equal capacity.
    #[inline(always)]
    pub(crate) fn is_idle_atomic_at(
        atomic: &AtomicU64,
        config: &TokenBucketConfig,
        cur_step_low: u64,
    ) -> bool {
        let state: u64 = atomic.load(Ordering::Relaxed);
        let (_, available): (u64, u64) = Self::resolve_tokens_at(config, state, cur_step_low);
        available >= config.get_capacity()
    }

    /// Checks whether a raw packed atomic token-bucket word is full at `now_ns`.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Atomic packed state word.
    /// - `&TokenBucketConfig` - Token-bucket configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when available tokens equal capacity.
    #[inline(always)]
    pub(crate) fn is_idle_atomic(
        atomic: &AtomicU64,
        config: &TokenBucketConfig,
        now_ns: u64,
    ) -> bool {
        let cur_step_low: u64 = config.div_step_ns(now_ns) & config.get_step_mask();
        Self::is_idle_atomic_at(atomic, config, cur_step_low)
    }

    /// Non-mutating token-bucket availability check against a raw atomic word.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Atomic packed state word.
    /// - `&TokenBucketConfig` - Token-bucket configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Availability snapshot.
    #[inline(always)]
    pub(crate) fn peek_atomic(
        atomic: &AtomicU64,
        config: &TokenBucketConfig,
        now_ns: u64,
    ) -> RateLimitDecision {
        let state: u64 = atomic.load(Ordering::Relaxed);
        let step_ns: u64 = config.get_step_ns();
        let cur_step_full: u64 = config.div_step_ns(now_ns);
        let base_rem_ns: u64 = step_ns - (now_ns - cur_step_full.wrapping_mul(step_ns));
        let (ahead_steps, available): (u64, u64) =
            Self::resolve_tokens_at(config, state, cur_step_full & config.get_step_mask());
        let capacity: u64 = config.get_capacity();
        let reset_after_ns: u64 =
            Self::time_until_tokens_at(config, ahead_steps, base_rem_ns, available, capacity);
        let allowed: bool = available >= 1;
        let retry_after_ns: u64 = if allowed {
            0
        } else {
            Self::time_until_tokens_at(config, ahead_steps, base_rem_ns, available, 1)
        };
        RateLimitDecision::new(allowed, available, reset_after_ns, retry_after_ns, capacity)
    }

    /// Attempts a single uncontended unit-cost token-bucket check, returning `None` on CAS contention or slow config.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Atomic packed state word.
    /// - `&TokenBucketConfig` - Token-bucket configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `Option<RateLimitDecision>` - Resolved decision on uncontended hit/denial, or `None` on contention.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub(crate) fn try_check_one_uncontended(
        atomic: &AtomicU64,
        config: &TokenBucketConfig,
        now_ns: u64,
    ) -> Option<RateLimitDecision> {
        if config.get_step_tokens() != 1 {
            return None;
        }
        let capacity: u64 = config.get_capacity();
        let token_bits: u32 = config.get_token_bits();
        let token_mask: u64 = config.get_token_mask();
        let step_ns: u64 = config.get_step_ns();
        let current: u64 = atomic.load(Ordering::Relaxed);
        let (cur_step_full, base_rem_ns): (u64, u64) = if step_ns == 1 {
            (now_ns, 1)
        } else {
            let stored_step: u64 = current >> token_bits;
            let offset: u64 = now_ns.wrapping_sub(stored_step.wrapping_mul(step_ns));
            if stored_step <= config.get_max_direct_step() && offset < step_ns {
                (stored_step, step_ns - offset)
            } else {
                let q: u64 = config.div_step_ns(now_ns);
                (q, step_ns - (now_ns - q.wrapping_mul(step_ns)))
            }
        };
        let cur_step_shifted: u64 = cur_step_full << token_bits;
        let step_delta: i64 = cur_step_shifted.wrapping_sub(current & !token_mask) as i64;
        if step_delta < 0 {
            return None;
        }
        let forward_diff: u64 = (step_delta as u64) >> token_bits;
        let stored_tokens: u64 = current & token_mask;
        let is_full: bool = forward_diff >= capacity - stored_tokens;
        let partial_avail: u64 = stored_tokens + forward_diff;
        if is_full || partial_avail >= 1 {
            let remaining: u64 = if is_full {
                capacity - 1
            } else {
                partial_avail - 1
            };
            let next_packed: u64 = cur_step_shifted | remaining;
            if atomic
                .compare_exchange_weak(current, next_packed, Ordering::Relaxed, Ordering::Relaxed)
                .is_ok()
            {
                let reset_after_ns: u64 =
                    base_rem_ns.saturating_add((capacity - remaining - 1).saturating_mul(step_ns));
                return Some(RateLimitDecision::new(
                    true,
                    remaining,
                    reset_after_ns,
                    0,
                    capacity,
                ));
            }
            return None;
        }
        let reset_after_ns: u64 =
            base_rem_ns.saturating_add((capacity - partial_avail - 1).saturating_mul(step_ns));
        Some(RateLimitDecision::new(
            false,
            partial_avail,
            reset_after_ns,
            base_rem_ns,
            capacity,
        ))
    }

    /// Executes a hoisted-timestamp unit-cost token-bucket check for batched evaluation (`step_tokens == 1`).
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Atomic packed state word.
    /// - `&TokenBucketConfig` - Token-bucket configuration.
    /// - `u64` - Monotonic request timestamp in nanoseconds.
    /// - `u64` - Precomputed `(cur_step_full << token_bits)`.
    /// - `u64` - Precomputed nanoseconds remaining in the current refill step.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub(crate) fn check_one_batch_atomic(
        atomic: &AtomicU64,
        config: &TokenBucketConfig,
        now_ns: u64,
        cur_step_shifted: u64,
        base_rem_ns: u64,
    ) -> RateLimitDecision {
        let capacity: u64 = config.get_capacity();
        let token_bits: u32 = config.get_token_bits();
        let token_mask: u64 = config.get_token_mask();
        let step_ns: u64 = config.get_step_ns();
        let current: u64 = atomic.load(Ordering::Relaxed);
        let step_delta: i64 = cur_step_shifted.wrapping_sub(current & !token_mask) as i64;
        if step_delta >= 0 {
            let forward_diff: u64 = (step_delta as u64) >> token_bits;
            let stored_tokens: u64 = current & token_mask;
            let is_full: bool = forward_diff >= capacity - stored_tokens;
            let partial_avail: u64 = stored_tokens + forward_diff;
            if is_full || partial_avail >= 1 {
                let remaining: u64 = if is_full {
                    capacity - 1
                } else {
                    partial_avail - 1
                };
                let next_packed: u64 = cur_step_shifted | remaining;
                if atomic
                    .compare_exchange_weak(
                        current,
                        next_packed,
                        Ordering::Relaxed,
                        Ordering::Relaxed,
                    )
                    .is_ok()
                {
                    let reset_after_ns: u64 = base_rem_ns
                        .saturating_add((capacity - remaining - 1).saturating_mul(step_ns));
                    return RateLimitDecision::new(true, remaining, reset_after_ns, 0, capacity);
                }
            }
        }
        Self::check_n_atomic_slow(atomic, *config, now_ns, 1)
    }

    /// Lock-free token-bucket check and consumption against a raw atomic word.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Atomic packed state word.
    /// - `&TokenBucketConfig` - Token-bucket configuration.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    /// - `u64` - Number of tokens to consume.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub(crate) fn check_n_atomic(
        atomic: &AtomicU64,
        config: &TokenBucketConfig,
        now_ns: u64,
        cost: u64,
    ) -> RateLimitDecision {
        let capacity: u64 = config.get_capacity();
        if config.get_step_tokens() == 1 && cost != 0 && cost <= capacity {
            let current: u64 = atomic.load(Ordering::Relaxed);
            return Self::check_unit_step_from_snapshot(atomic, config, now_ns, cost, current);
        }
        Self::check_n_atomic_slow(atomic, *config, now_ns, cost)
    }

    /// Attempts a unit-step debit and recalculates from live state if the observed balance changed.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Live packed bucket state.
    /// - `&TokenBucketConfig` - Configuration replenishing one token per nanosecond.
    /// - `u64` - Monotonic request timestamp in nanoseconds.
    /// - `u64` - Positive cost not exceeding the capacity.
    /// - `u64` - Packed state observed before attempting the debit.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission based on a committed debit or a fresh balance check.
    #[inline(always)]
    fn check_unit_step_from_snapshot(
        atomic: &AtomicU64,
        config: &TokenBucketConfig,
        now_ns: u64,
        cost: u64,
        current: u64,
    ) -> RateLimitDecision {
        let capacity: u64 = config.get_capacity();
        let token_bits: u32 = config.get_token_bits();
        let token_mask: u64 = config.get_token_mask();
        let step_ns: u64 = config.get_step_ns();
        let (cur_step_full, base_rem_ns): (u64, u64) = if step_ns == 1 {
            (now_ns, 1)
        } else {
            let stored_step: u64 = current >> token_bits;
            if stored_step <= config.get_max_direct_step() {
                let offset: u64 = now_ns.wrapping_sub(stored_step.wrapping_mul(step_ns));
                if offset < step_ns {
                    let stored_tokens: u64 = current & token_mask;
                    let base_rem: u64 = step_ns - offset;
                    if stored_tokens >= cost {
                        let remaining: u64 = stored_tokens - cost;
                        let next_packed: u64 = (current & !token_mask) | remaining;
                        if atomic
                            .compare_exchange_weak(
                                current,
                                next_packed,
                                Ordering::Relaxed,
                                Ordering::Relaxed,
                            )
                            .is_ok()
                        {
                            let reset_after_ns: u64 = base_rem
                                .saturating_add((capacity - remaining - 1).saturating_mul(step_ns));
                            return RateLimitDecision::new(
                                true,
                                remaining,
                                reset_after_ns,
                                0,
                                capacity,
                            );
                        }
                        return Self::check_n_atomic_slow(atomic, *config, now_ns, cost);
                    }
                    let reset_after_ns: u64 = base_rem
                        .saturating_add((capacity - stored_tokens - 1).saturating_mul(step_ns));
                    let retry_after_ns: u64 =
                        base_rem.saturating_add((cost - stored_tokens - 1).saturating_mul(step_ns));
                    return RateLimitDecision::new(
                        false,
                        stored_tokens,
                        reset_after_ns,
                        retry_after_ns,
                        capacity,
                    );
                }
            }
            let q: u64 = config.div_step_ns(now_ns);
            (q, step_ns - (now_ns - q.wrapping_mul(step_ns)))
        };
        let cur_step_shifted: u64 = cur_step_full << token_bits;
        let full_remaining: u64 = capacity - cost;
        let full_next: u64 = cur_step_shifted | full_remaining;
        let step_delta: i64 = cur_step_shifted.wrapping_sub(current & !token_mask) as i64;
        if step_delta >= 0 {
            let forward_diff: u64 = (step_delta as u64) >> token_bits;
            let stored_tokens: u64 = current & token_mask;
            let is_full: bool = forward_diff >= capacity - stored_tokens;
            let partial_avail: u64 = stored_tokens + forward_diff;
            if is_full || partial_avail >= cost {
                let (remaining, next_packed): (u64, u64) = if is_full {
                    (full_remaining, full_next)
                } else {
                    let rem: u64 = partial_avail - cost;
                    (rem, cur_step_shifted | rem)
                };
                if atomic
                    .compare_exchange_weak(
                        current,
                        next_packed,
                        Ordering::Relaxed,
                        Ordering::Relaxed,
                    )
                    .is_ok()
                {
                    let reset_after_ns: u64 = base_rem_ns
                        .saturating_add((capacity - remaining - 1).saturating_mul(step_ns));
                    return RateLimitDecision::new(true, remaining, reset_after_ns, 0, capacity);
                }
            } else {
                let reset_after_ns: u64 = base_rem_ns
                    .saturating_add((capacity - partial_avail - 1).saturating_mul(step_ns));
                let retry_after_ns: u64 =
                    base_rem_ns.saturating_add((cost - partial_avail - 1).saturating_mul(step_ns));
                return RateLimitDecision::new(
                    false,
                    partial_avail,
                    reset_after_ns,
                    retry_after_ns,
                    capacity,
                );
            }
        }
        Self::check_n_atomic_slow(atomic, *config, now_ns, cost)
    }

    /// Cold general token-bucket transition handling custom step rates, contention, rewinds, and rejections.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Atomic packed state word.
    /// - `TokenBucketConfig` - Token-bucket configuration passed by value to avoid aliasing on the fast path.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    /// - `u64` - Number of tokens to consume.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[cold]
    #[inline(never)]
    fn check_n_atomic_slow(
        atomic: &AtomicU64,
        config: TokenBucketConfig,
        now_ns: u64,
        cost: u64,
    ) -> RateLimitDecision {
        let config_ref: &TokenBucketConfig = &config;
        let capacity: u64 = config_ref.get_capacity();
        let token_bits: u32 = config_ref.get_token_bits();
        let token_mask: u64 = config_ref.get_token_mask();
        let step_mask: u64 = config_ref.get_step_mask();
        let step_half: u64 = config_ref.get_step_half();
        let step_ns: u64 = config_ref.get_step_ns();
        let step_tokens: u64 = config_ref.get_step_tokens();
        let (cur_step_low, base_rem_ns): (u64, u64) = if step_ns == 1 {
            (now_ns & step_mask, 1)
        } else {
            let cur_step_full: u64 = config_ref.div_step_ns(now_ns);
            (
                cur_step_full & step_mask,
                step_ns - (now_ns - cur_step_full.wrapping_mul(step_ns)),
            )
        };
        if cost == 0 || cost > capacity {
            return Self::check_n_atomic_edge(atomic, config_ref, cur_step_low, base_rem_ns, cost);
        }
        let cur_step_shifted: u64 = cur_step_low << token_bits;
        let mut decision: RateLimitDecision =
            RateLimitDecision::new(false, 0, base_rem_ns, 0, capacity);
        let _: Result<u64, u64> =
            atomic.try_update(Ordering::Relaxed, Ordering::Relaxed, |current: u64| {
                let stored_step_low: u64 = current >> token_bits;
                let stored_tokens: u64 = current & token_mask;
                let forward_diff: u64 = cur_step_low.wrapping_sub(stored_step_low) & step_mask;
                if forward_diff >= step_half {
                    decision = Self::check_n_atomic_rewind(
                        atomic,
                        config_ref,
                        cur_step_low,
                        base_rem_ns,
                        cost,
                    );
                    return None;
                }
                let available: u64 = if step_tokens == 1 {
                    (stored_tokens + forward_diff).min(capacity)
                } else if forward_diff >= config_ref.get_max_refill_steps() {
                    capacity
                } else {
                    (stored_tokens + forward_diff.wrapping_mul(step_tokens)).min(capacity)
                };
                if available < cost {
                    decision = Self::denied_decision(
                        config_ref,
                        0,
                        base_rem_ns,
                        available,
                        cost,
                        capacity,
                    );
                    return None;
                }
                let remaining: u64 = available - cost;
                let reset_after_ns: u64 =
                    Self::time_until_tokens_at(config_ref, 0, base_rem_ns, remaining, capacity);
                decision = RateLimitDecision::new(true, remaining, reset_after_ns, 0, capacity);
                Some(cur_step_shifted | remaining)
            });
        decision
    }

    /// Cold handler for zero-cost or over-capacity token-bucket requests.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Atomic packed state word.
    /// - `&TokenBucketConfig` - Token-bucket configuration.
    /// - `u64` - Masked current step index.
    /// - `u64` - Remaining nanoseconds in the current step.
    /// - `u64` - Request cost (`0` or `> capacity`).
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[cold]
    #[inline(never)]
    fn check_n_atomic_edge(
        atomic: &AtomicU64,
        config: &TokenBucketConfig,
        cur_step_low: u64,
        base_rem_ns: u64,
        cost: u64,
    ) -> RateLimitDecision {
        let capacity: u64 = config.get_capacity();
        let state: u64 = atomic.load(Ordering::Relaxed);
        let (ahead_steps, available): (u64, u64) =
            Self::resolve_tokens_at(config, state, cur_step_low);
        let reset_after_ns: u64 =
            Self::time_until_tokens_at(config, ahead_steps, base_rem_ns, available, capacity);
        if cost == 0 {
            RateLimitDecision::new(true, available, reset_after_ns, 0, capacity)
        } else {
            RateLimitDecision::new(false, available, reset_after_ns, u64::MAX, capacity)
        }
    }

    /// Cold handler for rejected token-bucket requests computing reset and retry delays.
    ///
    /// # Arguments
    ///
    /// - `&TokenBucketConfig` - Token-bucket configuration.
    /// - `u64` - Ahead steps count.
    /// - `u64` - Remaining nanoseconds in current step.
    /// - `u64` - Currently available tokens.
    /// - `u64` - Requested cost.
    /// - `u64` - Bucket capacity.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Rejected decision with exact retry timings.
    #[cold]
    #[inline(never)]
    fn denied_decision(
        config: &TokenBucketConfig,
        ahead_steps: u64,
        base_rem_ns: u64,
        available: u64,
        cost: u64,
        capacity: u64,
    ) -> RateLimitDecision {
        let reset_after_ns: u64 =
            Self::time_until_tokens_at(config, ahead_steps, base_rem_ns, available, capacity);
        let retry_after_ns: u64 =
            Self::time_until_tokens_at(config, ahead_steps, base_rem_ns, available, cost);
        RateLimitDecision::new(false, available, reset_after_ns, retry_after_ns, capacity)
    }

    /// Cold handler for out-of-order timestamps where stored step is ahead of `cur_step_low`.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Atomic packed state word.
    /// - `&TokenBucketConfig` - Token-bucket configuration.
    /// - `u64` - Masked current step index.
    /// - `u64` - Remaining nanoseconds in the current step.
    /// - `u64` - Requested token cost.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[cold]
    #[inline(never)]
    fn check_n_atomic_rewind(
        atomic: &AtomicU64,
        config: &TokenBucketConfig,
        cur_step_low: u64,
        base_rem_ns: u64,
        cost: u64,
    ) -> RateLimitDecision {
        let capacity: u64 = config.get_capacity();
        let token_bits: u32 = config.get_token_bits();
        let step_mask: u64 = config.get_step_mask();
        let mut decision: RateLimitDecision = RateLimitDecision::new(false, 0, 0, 0, capacity);
        let _: Result<u64, u64> =
            atomic.try_update(Ordering::Relaxed, Ordering::Relaxed, |current: u64| {
                let (ahead_steps, available): (u64, u64) =
                    Self::resolve_tokens_at(config, current, cur_step_low);
                if available < cost {
                    decision = Self::denied_decision(
                        config,
                        ahead_steps,
                        base_rem_ns,
                        available,
                        cost,
                        capacity,
                    );
                    return None;
                }
                let remaining: u64 = available - cost;
                let next_step_low: u64 = cur_step_low.wrapping_add(ahead_steps) & step_mask;
                let next_packed: u64 = (next_step_low << token_bits) | remaining;
                let reset_after_ns: u64 = Self::time_until_tokens_at(
                    config,
                    ahead_steps,
                    base_rem_ns,
                    remaining,
                    capacity,
                );
                decision = RateLimitDecision::new(true, remaining, reset_after_ns, 0, capacity);
                Some(next_packed)
            });
        decision
    }

    /// Resolves `(ahead_steps, available_tokens)` against precomputed `cur_step_low`.
    ///
    /// # Arguments
    ///
    /// - `&TokenBucketConfig` - Token-bucket configuration.
    /// - `u64` - Loaded packed state word.
    /// - `u64` - Masked current step index (`cur_step_full & step_mask`).
    ///
    /// # Returns
    ///
    /// - `(u64, u64)` - Tuple of `(ahead_steps, available_tokens)`.
    #[inline(always)]
    pub(crate) fn resolve_tokens_at(
        config: &TokenBucketConfig,
        packed: u64,
        cur_step_low: u64,
    ) -> (u64, u64) {
        let stored_step_low: u64 = packed >> config.get_token_bits();
        let stored_tokens: u64 = packed & config.get_token_mask();
        if stored_step_low == cur_step_low {
            return (0, stored_tokens);
        }
        let forward_diff: u64 = cur_step_low.wrapping_sub(stored_step_low) & config.get_step_mask();
        if forward_diff < config.get_step_half() {
            let capacity: u64 = config.get_capacity();
            let step_tokens: u64 = config.get_step_tokens();
            let available: u64 = if step_tokens == 1 {
                (stored_tokens + forward_diff.min(capacity)).min(capacity)
            } else if forward_diff >= config.get_max_refill_steps() {
                capacity
            } else {
                (stored_tokens + forward_diff.wrapping_mul(step_tokens)).min(capacity)
            };
            (0, available)
        } else {
            let ahead_diff: u64 =
                stored_step_low.wrapping_sub(cur_step_low) & config.get_step_mask();
            (ahead_diff, stored_tokens)
        }
    }

    /// Computes nanoseconds until the bucket reaches at least `target_tokens` in pure 64-bit math.
    ///
    /// # Arguments
    ///
    /// - `&TokenBucketConfig` - Token-bucket configuration.
    /// - `u64` - Steps ahead of `cur_step_full` (`0` in monotonic forward flow).
    /// - `u64` - Nanoseconds remaining in the current step (`1..=step_ns`).
    /// - `u64` - Currently available tokens.
    /// - `u64` - Desired token level.
    ///
    /// # Returns
    ///
    /// - `u64` - Nanoseconds until `target_tokens` will be available.
    #[inline(always)]
    pub(crate) fn time_until_tokens_at(
        config: &TokenBucketConfig,
        ahead_steps: u64,
        base_rem_ns: u64,
        available: u64,
        target_tokens: u64,
    ) -> u64 {
        if available >= target_tokens {
            return 0;
        }
        let needed: u64 = target_tokens - available;
        let steps_needed: u64 = if config.get_step_tokens() == 1 {
            needed
        } else {
            1 + config.div_step_tokens(needed - 1)
        };
        let total_steps: u64 = ahead_steps.saturating_add(steps_needed);
        base_rem_ns.saturating_add((total_steps - 1).saturating_mul(config.get_step_ns()))
    }
}

/// Core lock-free operations for `TokenBucketLimiter`.
impl TokenBucketLimiter {
    /// Creates a new full `TokenBucketLimiter` from a validated `TokenBucketConfig`.
    ///
    /// # Arguments
    ///
    /// - `TokenBucketConfig` - Validated token-bucket configuration.
    #[inline(always)]
    pub fn new(config: TokenBucketConfig) -> Self {
        let cell: TokenBucketCell = TokenBucketCell::full(&config);
        Self {
            config,
            clock: MonotonicClock::new(),
            cell,
        }
    }

    /// Creates a `TokenBucketLimiter` starting with `initial_tokens` clamped to capacity.
    ///
    /// # Arguments
    ///
    /// - `TokenBucketConfig` - Validated token-bucket configuration.
    /// - `u64` - Initial token count.
    #[inline(always)]
    pub fn with_initial_tokens(config: TokenBucketConfig, initial_tokens: u64) -> Self {
        let cell: TokenBucketCell = TokenBucketCell::with_initial_tokens(&config, initial_tokens);
        Self {
            config,
            clock: MonotonicClock::new(),
            cell,
        }
    }

    /// Creates a `TokenBucketLimiter` anchored at a caller-supplied `MonotonicClock`.
    ///
    /// # Arguments
    ///
    /// - `TokenBucketConfig` - Validated token-bucket configuration.
    /// - `MonotonicClock` - Monotonic clock origin.
    #[inline(always)]
    pub fn with_clock(config: TokenBucketConfig, clock: MonotonicClock) -> Self {
        let cell: TokenBucketCell = TokenBucketCell::full(&config);
        Self {
            config,
            clock,
            cell,
        }
    }

    /// Creates a full `TokenBucketLimiter` refilling `tokens_per_sec` tokens every second.
    ///
    /// # Arguments
    ///
    /// - `u64` - Maximum bucket capacity (`1..=u32::MAX`).
    /// - `u64` - Tokens added per second (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `Result<Self, RateLimitError>` - Constructed limiter or configuration error.
    #[inline(always)]
    pub fn per_second(capacity: u64, tokens_per_sec: u64) -> Result<Self, RateLimitError> {
        let config: TokenBucketConfig = TokenBucketConfig::per_second(capacity, tokens_per_sec)?;
        Ok(Self::new(config))
    }

    /// Returns the token-bucket configuration.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The limiter instance.
    ///
    /// # Returns
    ///
    /// - `&TokenBucketConfig` - Reference to the configuration.
    #[inline(always)]
    pub fn get_config(&self) -> &TokenBucketConfig {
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

    /// Returns a reference to the underlying atomic token-bucket cell.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The limiter instance.
    ///
    /// # Returns
    ///
    /// - `&TokenBucketCell` - Reference to the atomic cell.
    #[inline(always)]
    pub(crate) fn get_cell(&self) -> &TokenBucketCell {
        &self.cell
    }

    /// Checks and consumes 1 token using the embedded monotonic clock.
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

    /// Checks and consumes `cost` tokens using the embedded monotonic clock.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The limiter instance.
    /// - `u64` - Number of tokens to consume.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_n(&self, cost: u64) -> RateLimitDecision {
        self.check_n_at_ns(self.get_clock().now_ns(), cost)
    }

    /// Checks and consumes 1 token at an explicit monotonic timestamp in nanoseconds.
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

    /// Checks and consumes `cost` tokens at an explicit monotonic timestamp in nanoseconds.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The limiter instance.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    /// - `u64` - Number of tokens to consume.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_n_at_ns(&self, now_ns: u64, cost: u64) -> RateLimitDecision {
        self.get_cell()
            .check_n_at_ns(self.get_config(), now_ns, cost)
    }

    /// Atomically acquires up to `max_tokens` available tokens using the embedded monotonic clock.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The limiter instance.
    /// - `u64` - Maximum number of tokens to acquire.
    ///
    /// # Returns
    ///
    /// - `(u64, u64)` - Tuple of `(acquired_tokens, remaining_tokens)`.
    #[inline(always)]
    pub fn try_acquire_batch(&self, max_tokens: u64) -> (u64, u64) {
        self.try_acquire_batch_at_ns(self.get_clock().now_ns(), max_tokens)
    }

    /// Atomically acquires up to `max_tokens` available tokens at an explicit monotonic timestamp.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The limiter instance.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    /// - `u64` - Maximum number of tokens to acquire.
    ///
    /// # Returns
    ///
    /// - `(u64, u64)` - Tuple of `(acquired_tokens, remaining_tokens)`.
    #[inline(always)]
    pub fn try_acquire_batch_at_ns(&self, now_ns: u64, max_tokens: u64) -> (u64, u64) {
        self.get_cell()
            .try_acquire_batch_at_ns(self.get_config(), now_ns, max_tokens)
    }

    /// Checks and consumes 1 token at `now_ns` with exclusive `&mut self` access and zero atomic RMW instructions.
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

    /// Checks and consumes `cost` tokens at `now_ns` with exclusive `&mut self` access and zero atomic RMW instructions.
    ///
    /// # Arguments
    ///
    /// - `u64` - Monotonic timestamp in nanoseconds.
    /// - `u64` - Number of tokens to consume.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_n_at_ns_mut(&mut self, now_ns: u64, cost: u64) -> RateLimitDecision {
        let Self { config, cell, .. } = self;
        cell.check_n_at_ns_mut(config, now_ns, cost)
    }

    /// Evaluates a batch of unit-cost requests at `timestamps_ns` into reusable `out` using lock-free single-CAS coalescing.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The limiter instance.
    /// - `&[u64]` - Ordered slice of monotonic nanosecond timestamps.
    /// - `&mut Vec<RateLimitDecision>` - Reusable output buffer cleared and populated in timestamp order.
    #[inline(always)]
    pub fn check_batch_at_ns_into(&self, timestamps_ns: &[u64], out: &mut Vec<RateLimitDecision>) {
        self.get_cell()
            .check_batch_at_ns_into(self.get_config(), timestamps_ns, out);
    }

    /// Evaluates `count` simultaneous unit-cost requests at the current monotonic timestamp into reusable `out`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The limiter instance.
    /// - `usize` - Number of unit-cost requests to evaluate.
    /// - `&mut Vec<RateLimitDecision>` - Reusable output buffer cleared and populated in order.
    #[inline]
    pub fn check_batch_into(&self, count: usize, out: &mut Vec<RateLimitDecision>) {
        let now_ns: u64 = self.get_clock().now_ns();
        self.get_cell()
            .check_same_ts_batch_at_ns_into(self.get_config(), now_ns, count, out);
    }

    /// Inspects current availability without consuming tokens.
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

    /// Inspects availability at an explicit monotonic timestamp without consuming tokens.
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

    /// Refunds `tokens` back into the bucket using the embedded monotonic clock.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The limiter instance.
    /// - `u64` - Number of tokens to add back.
    ///
    /// # Returns
    ///
    /// - `u64` - Available token count after refunding.
    #[inline(always)]
    pub fn refund(&self, tokens: u64) -> u64 {
        self.refund_at_ns(self.get_clock().now_ns(), tokens)
    }

    /// Refunds `tokens` back into the bucket at an explicit monotonic timestamp.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The limiter instance.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    /// - `u64` - Number of tokens to add back.
    ///
    /// # Returns
    ///
    /// - `u64` - Available token count after refunding.
    #[inline(always)]
    pub fn refund_at_ns(&self, now_ns: u64, tokens: u64) -> u64 {
        self.get_cell()
            .refund_at_ns(self.get_config(), now_ns, tokens)
    }

    /// Resets the bucket back to full capacity at the current monotonic time.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The limiter instance.
    #[inline(always)]
    pub fn reset(&self) {
        self.reset_at_ns(self.get_clock().now_ns());
    }

    /// Resets the bucket back to full capacity at an explicit monotonic timestamp.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The limiter instance.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    #[inline(always)]
    pub fn reset_at_ns(&self, now_ns: u64) {
        self.get_cell().reset_at_ns(self.get_config(), now_ns);
    }
}

#[cfg(test)]
#[path = "../../tests/observed_step/mod.rs"]
mod tests;
