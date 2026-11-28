use super::*;

/// Accessors for `WindowBucket`.
impl WindowBucket {
    /// Creates an empty `WindowBucket` with zeroed atomic counters.
    #[inline(always)]
    pub(crate) fn new() -> Self {
        Self {
            successes: AtomicU64::new(0),
            failures: AtomicU64::new(0),
        }
    }

    /// Returns a reference to the packed atomic success counter.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The bucket.
    ///
    /// # Returns
    ///
    /// - `&AtomicU64` - Reference to packed success counter.
    #[inline(always)]
    pub(crate) fn get_successes(&self) -> &AtomicU64 {
        &self.successes
    }

    /// Returns a reference to the packed atomic failure counter.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The bucket.
    ///
    /// # Returns
    ///
    /// - `&AtomicU64` - Reference to packed failure counter.
    #[inline(always)]
    pub(crate) fn get_failures(&self) -> &AtomicU64 {
        &self.failures
    }

    /// Clears both atomic words to zero.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The bucket.
    #[inline(always)]
    pub(crate) fn clear(&self) {
        self.get_successes().store(0, Ordering::Release);
        self.get_failures().store(0, Ordering::Release);
    }
}

/// Lock-free recording, aggregation, and clearing operations for `SlidingWindow`.
impl SlidingWindow {
    /// Creates a new `SlidingWindow` covering at least `window_ns` across 16 ring buckets.
    ///
    /// # Arguments
    ///
    /// - `u64` - Sliding-window duration in nanoseconds (`>= 1`).
    #[inline(always)]
    pub(crate) fn new(window_ns: u64) -> Self {
        let bucket_ns: u64 = window_ns.div_ceil(SLIDING_WINDOW_BUCKETS as u64).max(1);
        let buckets: [WindowBucket; SLIDING_WINDOW_BUCKETS] = [
            WindowBucket::new(),
            WindowBucket::new(),
            WindowBucket::new(),
            WindowBucket::new(),
            WindowBucket::new(),
            WindowBucket::new(),
            WindowBucket::new(),
            WindowBucket::new(),
            WindowBucket::new(),
            WindowBucket::new(),
            WindowBucket::new(),
            WindowBucket::new(),
            WindowBucket::new(),
            WindowBucket::new(),
            WindowBucket::new(),
            WindowBucket::new(),
        ];
        Self { bucket_ns, buckets }
    }

    /// Returns the single-bucket width in nanoseconds.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The sliding window.
    ///
    /// # Returns
    ///
    /// - `u64` - Bucket duration in nanoseconds.
    #[inline(always)]
    pub(crate) fn get_bucket_ns(&self) -> u64 {
        self.bucket_ns
    }

    /// Returns a slice of all 16 ring buckets.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The sliding window.
    ///
    /// # Returns
    ///
    /// - `&[WindowBucket]` - Slice of 16 buckets.
    #[inline(always)]
    pub(crate) fn get_buckets(&self) -> &[WindowBucket] {
        &self.buckets
    }

    /// Explicitly clears all 16 ring buckets.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The sliding window.
    #[inline(always)]
    pub(crate) fn clear(&self) {
        for bucket in self.get_buckets() {
            bucket.clear();
        }
    }

    /// Records a single success for `(generation, now_ns)` using one lock-free CAS.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The sliding window.
    /// - `u32` - Current circuit breaker generation.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    #[inline(always)]
    pub(crate) fn record_success(&self, generation: u32, now_ns: u64) {
        let epoch: u64 = now_ns / self.get_bucket_ns();
        let slot: usize = (epoch as usize) & SLIDING_WINDOW_MASK;
        let cycle: u64 = (epoch >> SLIDING_WINDOW_SHIFT) & BUCKET_CYCLE_MASK;
        let bucket: &WindowBucket = &self.get_buckets()[slot];
        Self::increment_counter(bucket.get_successes(), generation, cycle);
    }

    /// Records a single failure for `(generation, now_ns)` using one lock-free CAS.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The sliding window.
    /// - `u32` - Current circuit breaker generation.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    #[inline(always)]
    pub(crate) fn record_failure(&self, generation: u32, now_ns: u64) {
        let epoch: u64 = now_ns / self.get_bucket_ns();
        let slot: usize = (epoch as usize) & SLIDING_WINDOW_MASK;
        let cycle: u64 = (epoch >> SLIDING_WINDOW_SHIFT) & BUCKET_CYCLE_MASK;
        let bucket: &WindowBucket = &self.get_buckets()[slot];
        Self::increment_counter(bucket.get_failures(), generation, cycle);
    }

    /// Sums active `(successes, failures)` across the 16 ring buckets at `(generation, now_ns)`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The sliding window.
    /// - `u32` - Active circuit breaker generation.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `(u64, u64)` - Tuple of `(window_successes, window_failures)`.
    #[inline(always)]
    pub(crate) fn sum(&self, generation: u32, now_ns: u64) -> (u64, u64) {
        let cur_epoch: u64 = now_ns / self.get_bucket_ns();
        let gen_low: u64 = (generation as u64) & BUCKET_GEN_MASK;
        let buckets: &[WindowBucket] = self.get_buckets();
        let mut total_successes: u64 = 0;
        let mut total_failures: u64 = 0;
        let mut offset: u64 = 0;
        while offset < SLIDING_WINDOW_BUCKETS as u64 {
            if offset > cur_epoch {
                break;
            }
            let epoch: u64 = cur_epoch - offset;
            let slot: usize = (epoch as usize) & SLIDING_WINDOW_MASK;
            let cycle: u64 = (epoch >> SLIDING_WINDOW_SHIFT) & BUCKET_CYCLE_MASK;
            let expected_tag: u64 = (gen_low << BUCKET_CYCLE_BITS) | cycle;
            let bucket: &WindowBucket = &buckets[slot];
            let s_word: u64 = bucket.get_successes().load(Ordering::Acquire);
            if (s_word >> BUCKET_COUNT_BITS) == expected_tag {
                total_successes = total_successes.saturating_add(s_word & BUCKET_COUNT_MASK);
            }
            let f_word: u64 = bucket.get_failures().load(Ordering::Acquire);
            if (f_word >> BUCKET_COUNT_BITS) == expected_tag {
                total_failures = total_failures.saturating_add(f_word & BUCKET_COUNT_MASK);
            }
            offset += 1;
        }
        (total_successes, total_failures)
    }

    /// Atomically increments a single tagged bucket counter while guarding against stale rewinds.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Target packed atomic counter.
    /// - `u32` - Active generation.
    /// - `u64` - Wrapped 28-bit ring cycle.
    #[inline(always)]
    pub(crate) fn increment_counter(atomic: &AtomicU64, generation: u32, cur_cycle: u64) {
        let cur_gen: u64 = (generation as u64) & BUCKET_GEN_MASK;
        let cur_tag: u64 = (cur_gen << BUCKET_CYCLE_BITS) | cur_cycle;
        let mut current: u64 = atomic.load(Ordering::Acquire);
        loop {
            let stored_tag: u64 = current >> BUCKET_COUNT_BITS;
            let next: u64 = if stored_tag == cur_tag {
                let stored_count: u64 = current & BUCKET_COUNT_MASK;
                if stored_count == BUCKET_COUNT_MASK {
                    return;
                }
                (cur_tag << BUCKET_COUNT_BITS) | (stored_count + 1)
            } else {
                let stored_gen: u64 = stored_tag >> BUCKET_CYCLE_BITS;
                if stored_gen == cur_gen {
                    let stored_cycle: u64 = stored_tag & BUCKET_CYCLE_MASK;
                    let cycle_diff: u64 = cur_cycle.wrapping_sub(stored_cycle) & BUCKET_CYCLE_MASK;
                    if cycle_diff >= BUCKET_CYCLE_HALF {
                        return;
                    }
                } else if current != 0 {
                    let gen_diff: u64 = cur_gen.wrapping_sub(stored_gen) & BUCKET_GEN_MASK;
                    if gen_diff >= BUCKET_GEN_HALF {
                        return;
                    }
                }
                (cur_tag << BUCKET_COUNT_BITS) | 1
            };
            match atomic.compare_exchange_weak(current, next, Ordering::AcqRel, Ordering::Acquire) {
                Ok(_) => return,
                Err(observed) => {
                    current = observed;
                }
            }
        }
    }
}
