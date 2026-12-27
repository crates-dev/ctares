use super::*;

/// Accessors for `CachePadded`.
impl<T> CachePadded<T> {
    /// Wraps `value` on an isolated 128-byte cache-line boundary.
    ///
    /// # Arguments
    ///
    /// - `T` - Value to pad and align.
    ///
    /// # Returns
    ///
    /// - `Self` - Aligned wrapper.
    #[inline(always)]
    pub(crate) const fn new(value: T) -> Self {
        Self { value }
    }

    /// Returns a shared reference to the aligned inner value.
    ///
    /// # Returns
    ///
    /// - `&T` - Reference to the wrapped value.
    #[inline(always)]
    pub(crate) fn get_value(&self) -> &T {
        &self.value
    }
}

/// Construction and quotient evaluation for `FastDivU64`.
impl FastDivU64 {
    /// Precomputes Granlund-Montgomery reciprocal parameters for any `divisor >= 1`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Positive divisor (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `Self` - Precomputed exact divider.
    #[inline(always)]
    pub(crate) const fn new(divisor: u64) -> Self {
        let d: u64 = divisor;
        if d.is_power_of_two() {
            return Self {
                mul: 0,
                sh1: 0,
                sh2: d.trailing_zeros(),
                simple: false,
            };
        }
        let sh: u32 = 63 - d.leading_zeros();
        let p: u128 = 1u128 << (64 + sh);
        let d_u128: u128 = d as u128;
        let rem: u128 = p % d_u128;
        let r: u128 = d_u128 - rem;
        if (u64::MAX as u128) * r < p {
            let simple_mul: u64 = ((p / d_u128) as u64) + 1;
            return Self {
                mul: simple_mul,
                sh1: 0,
                sh2: sh,
                simple: true,
            };
        }
        let l: u32 = 64 - (d - 1).leading_zeros();
        let num: u128 = (1u128 << 64) * ((1u128 << l) - d_u128);
        let mul: u64 = ((num / d_u128) as u64) + 1;
        Self {
            mul,
            sh1: 1,
            sh2: l - 1,
            simple: false,
        }
    }

    /// Returns the reciprocal multiplier.
    ///
    /// # Returns
    ///
    /// - `u64` - Magic multiplier.
    #[inline(always)]
    pub(crate) fn get_mul(&self) -> u64 {
        self.mul
    }

    /// Returns the first right shift amount.
    ///
    /// # Returns
    ///
    /// - `u32` - First shift count.
    #[inline(always)]
    pub(crate) fn get_sh1(&self) -> u32 {
        self.sh1
    }

    /// Returns the final right shift amount.
    ///
    /// # Returns
    ///
    /// - `u32` - Final shift count.
    #[inline(always)]
    pub(crate) fn get_sh2(&self) -> u32 {
        self.sh2
    }

    /// Returns whether single `umulh` exact division is active.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `(mul * n >> 64) >> sh2` is exact for all `u64`.
    #[inline(always)]
    pub(crate) fn get_simple(&self) -> bool {
        self.simple
    }

    /// Computes exact `n / divisor` without hardware integer division.
    ///
    /// # Arguments
    ///
    /// - `u64` - Dividend.
    ///
    /// # Returns
    ///
    /// - `u64` - Exact unsigned quotient.
    #[inline(always)]
    pub(crate) fn div(&self, n: u64) -> u64 {
        if self.get_simple() {
            return ((((self.get_mul() as u128).wrapping_mul(n as u128)) >> 64) as u64)
                >> self.get_sh2();
        }
        if self.get_mul() == 0 {
            return n >> self.get_sh2();
        }
        self.div_non_simple(n)
    }

    /// Fallback exact quotient computation for 65-bit Granlund-Montgomery divisors.
    ///
    /// # Arguments
    ///
    /// - `u64` - Dividend.
    ///
    /// # Returns
    ///
    /// - `u64` - Exact unsigned quotient.
    #[cold]
    #[inline(never)]
    fn div_non_simple(&self, n: u64) -> u64 {
        let mul: u64 = self.get_mul();
        let t1: u64 = (((mul as u128).wrapping_mul(n as u128)) >> 64) as u64;
        (((n.wrapping_sub(t1)) >> self.get_sh1()).wrapping_add(t1)) >> self.get_sh2()
    }
}

/// Lock-free recording, aggregation, and clearing operations for `SlidingWindow`.
impl SlidingWindow {
    /// Returns a loop-hoistable unique non-zero 64-bit token identifying the calling OS thread.
    ///
    /// # Returns
    ///
    /// - `u64` - Unique non-zero thread token.
    #[inline(always)]
    fn current_thread_token() -> u64 {
        #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
        {
            let raw: u64;
            unsafe {
                asm!(
                    "mrs {}, tpidrro_el0",
                    out(reg) raw,
                    options(pure, nomem, nostack, preserves_flags),
                );
            }
            (raw & !7) | 1
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        {
            THREAD_TOKEN.with(|cell: &Cell<u64>| {
                let cached: u64 = cell.get();
                if cached != 0 {
                    return cached;
                }
                let next: u64 = NEXT_THREAD_TOKEN.fetch_add(2, Ordering::Relaxed);
                cell.set(next);
                next
            })
        }
    }

    /// Returns a loop-hoistable thread-affinity group index in `0..SUCCESS_THREAD_GROUPS`.
    ///
    /// # Returns
    ///
    /// - `usize` - Thread stripe group index (`0..8`).
    #[inline(always)]
    fn current_thread_group() -> usize {
        #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
        {
            ((Self::current_thread_token() >> 14) as usize) & SUCCESS_THREAD_GROUP_MASK
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        {
            THREAD_STRIPE_GROUP.with(|cell: &Cell<usize>| {
                let cached: usize = cell.get();
                if cached != usize::MAX {
                    return cached;
                }
                let next: usize =
                    NEXT_THREAD_GROUP.fetch_add(1, Ordering::Relaxed) & SUCCESS_THREAD_GROUP_MASK;
                cell.set(next);
                next
            })
        }
    }

    /// Lazily allocates a zeroed 32-way striped success counter table on first concurrent writer access.
    ///
    /// # Returns
    ///
    /// - `Box<[CachePadded<[AtomicU64; SLIDING_WINDOW_BUCKETS]>; SUCCESS_TOTAL_STRIPES]>` - Zero-initialized striped success table.
    #[cold]
    #[inline(never)]
    fn alloc_shared_successes()
    -> Box<[CachePadded<[AtomicU64; SLIDING_WINDOW_BUCKETS]>; SUCCESS_TOTAL_STRIPES]> {
        unsafe { Box::new_zeroed().assume_init() }
    }

    /// Creates a new `SlidingWindow` covering at least `window_ns` across 16 ring buckets.
    ///
    /// # Arguments
    ///
    /// - `u64` - Sliding-window duration in nanoseconds (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `Self` - Zeroed sliding window with precomputed epoch divider.
    #[inline(always)]
    pub(crate) fn new(window_ns: u64) -> Self {
        let bucket_ns: u64 = window_ns.div_ceil(SLIDING_WINDOW_BUCKETS as u64).max(1);
        let fast_div: FastDivU64 = FastDivU64::new(bucket_ns);
        let owner_successes: CachePadded<[[AtomicU64; OWNER_ILP_LANES]; SLIDING_WINDOW_BUCKETS]> =
            unsafe { mem::zeroed() };
        let owner_failures: CachePadded<[[AtomicU64; OWNER_ILP_LANES]; SLIDING_WINDOW_BUCKETS]> =
            unsafe { mem::zeroed() };
        let failures: CachePadded<[AtomicU64; SLIDING_WINDOW_BUCKETS]> = unsafe { mem::zeroed() };
        Self {
            fast_div,
            bucket_ns,
            owner_tid: AtomicU64::new(0),
            active_stripes: AtomicU32::new(0),
            window_flags: AtomicU32::new(0),
            consec_reset_seq: AtomicU32::new(0),
            shared_consec: AtomicU64::new(0),
            owner_successes,
            successes: OnceLock::new(),
            owner_consec: CachePadded::new(AtomicU64::new(0)),
            owner_failures,
            failures,
        }
    }

    /// Returns a reference to the bitmask of active concurrent success stripes.
    ///
    /// # Returns
    ///
    /// - `&AtomicU32` - Active stripe bitmask reference.
    #[inline(always)]
    pub(crate) fn get_active_stripes(&self) -> &AtomicU32 {
        &self.active_stripes
    }

    /// Returns a reference to the packed window activity bitfield.
    ///
    /// # Returns
    ///
    /// - `&AtomicU32` - Packed activity bitfield reference.
    #[inline(always)]
    pub(crate) fn get_window_flags(&self) -> &AtomicU32 {
        &self.window_flags
    }

    /// Sets every flag bit present in `bits` with `Release` ordering if not already set.
    ///
    /// # Arguments
    ///
    /// - `u32` - Bitmask of activity flags to enable.
    #[inline(always)]
    fn set_window_flags(&self, bits: u32) {
        if (self.get_window_flags().load(Ordering::Relaxed) & bits) != bits {
            let _: u32 = self.get_window_flags().fetch_or(bits, Ordering::Release);
        }
    }

    /// Extracts the clamped epoch-0 owner failure count for `generation` from `owner_failures[0]`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Active closed circuit generation.
    /// - `u32` - Observed `window_flags` bitmask.
    ///
    /// # Returns
    ///
    /// - `u32` - Owner failure count in bucket 0 for `(generation, cycle = 0)` clamped to `u16::MAX`.
    #[inline(always)]
    fn extract_epoch0_owner_consec(&self, generation: u32, flags: u32) -> u32 {
        let lanes: &[AtomicU64; OWNER_ILP_LANES] =
            unsafe { self.get_owner_failures().get_unchecked(0) };
        let expected_tag: u64 = ((generation as u64) & BUCKET_GEN_MASK) << BUCKET_CYCLE_BITS;
        if (flags & FLAG_OWNER_FAILURES_MULTI_LANE) == 0 {
            let word: u64 = lanes[0].load(Ordering::Relaxed);
            let matches: u64 =
                u64::from((word >> BUCKET_COUNT_BITS) == expected_tag).wrapping_neg();
            return ((word & BUCKET_COUNT_MASK) & matches).min(u64::from(u16::MAX)) as u32;
        }
        let total: u64 = Self::sum_owner_lanes(lanes, expected_tag);
        total.min(u64::from(u16::MAX)) as u32
    }

    /// Reads the owner consecutive failure count from either implicit bucket 0 or `owner_consec`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Active closed circuit generation.
    /// - `u32` - Observed `window_flags` bitmask loaded with at least `Acquire` ordering.
    /// - `u64` - Active 32-bit consecutive-streak tag.
    ///
    /// # Returns
    ///
    /// - `u32` - Owner consecutive failure count clamped to `u16::MAX`.
    #[inline(always)]
    fn load_owner_consecutive(&self, generation: u32, flags: u32, tag: u64) -> u32 {
        if (flags & FLAG_OWNER_FAILURES) == 0 {
            return 0;
        }
        if (flags & (FLAG_ANY_SUCCESS | FLAG_OWNER_CONSEC_ACTIVE)) == 0 {
            return self.extract_epoch0_owner_consec(generation, flags);
        }
        Self::extract_tagged_u32(self.get_owner_consec().load(Ordering::Relaxed), tag)
    }

    /// Returns the consecutive-streak invalidation sequence counter.
    ///
    /// # Returns
    ///
    /// - `&AtomicU32` - Consecutive-streak reset sequence atomic.
    #[inline(always)]
    pub(crate) fn get_consec_reset_seq(&self) -> &AtomicU32 {
        &self.consec_reset_seq
    }

    /// Returns the cache-line-isolated owner consecutive failure counter.
    ///
    /// # Returns
    ///
    /// - `&AtomicU64` - Owner consecutive failure counter atomic.
    #[inline(always)]
    pub(crate) fn get_owner_consec(&self) -> &AtomicU64 {
        self.owner_consec.get_value()
    }

    /// Returns the shared packed consecutive failure counter.
    ///
    /// # Returns
    ///
    /// - `&AtomicU64` - Shared consecutive failure counter atomic.
    #[inline(always)]
    pub(crate) fn get_shared_consec(&self) -> &AtomicU64 {
        &self.shared_consec
    }

    /// Extracts the low 32-bit count from a `(tag_32 << 32) | count_32` word branchlessly when its tag matches.
    ///
    /// # Arguments
    ///
    /// - `u64` - Packed `(tag_32 << 32) | count_32` word.
    /// - `u64` - Expected 32-bit epoch tag.
    ///
    /// # Returns
    ///
    /// - `u32` - Matching count or `0` on tag mismatch.
    #[inline(always)]
    fn extract_tagged_u32(word: u64, tag: u64) -> u32 {
        u32::from((word >> 32) == tag).wrapping_neg() & (word as u32)
    }

    /// Computes the active 32-bit consecutive-streak tag for `generation`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Active closed circuit generation.
    ///
    /// # Returns
    ///
    /// - `u64` - 32-bit epoch tag distinguishing the current consecutive streak.
    #[inline(always)]
    pub(crate) fn consec_tag(&self, generation: u32) -> u64 {
        u64::from(generation.wrapping_add(self.get_consec_reset_seq().load(Ordering::Relaxed)))
    }

    /// Reads the saturating consecutive failure count for closed `generation` across owner and shared lanes.
    ///
    /// # Arguments
    ///
    /// - `u32` - Active closed circuit generation.
    ///
    /// # Returns
    ///
    /// - `u16` - Current consecutive failure count clamped to `u16::MAX`.
    #[inline(always)]
    pub(crate) fn load_closed_consecutive(&self, generation: u32) -> u16 {
        let flags: u32 = self.get_window_flags().load(Ordering::Acquire);
        let tag: u64 = self.consec_tag(generation);
        let owner_cnt: u32 = self.load_owner_consecutive(generation, flags, tag);
        let shared_cnt: u32 = if (flags & FLAG_SHARED_FAILURES) != 0 {
            Self::extract_tagged_u32(self.get_shared_consec().load(Ordering::Relaxed), tag)
        } else {
            0
        };
        owner_cnt
            .saturating_add(shared_cnt)
            .min(u32::from(u16::MAX)) as u16
    }

    /// Clears any active closed consecutive failure streak for `generation` with zero RMWs on owner-only paths.
    ///
    /// # Arguments
    ///
    /// - `u32` - Active closed circuit generation.
    #[inline(always)]
    pub(crate) fn clear_closed_consecutive(&self, generation: u32) {
        let flags: u32 = self.get_window_flags().load(Ordering::Relaxed);
        if (flags & (FLAG_OWNER_CONSEC_ACTIVE | FLAG_SHARED_FAILURES)) == 0 {
            return;
        }
        let tag: u64 = self.consec_tag(generation);
        let owner_active: bool = if (flags & FLAG_OWNER_CONSEC_ACTIVE) != 0 {
            Self::extract_tagged_u32(self.get_owner_consec().load(Ordering::Relaxed), tag) != 0
        } else {
            false
        };
        let shared_active: bool = if (flags & FLAG_SHARED_FAILURES) != 0 {
            Self::extract_tagged_u32(self.get_shared_consec().load(Ordering::Relaxed), tag) != 0
        } else {
            false
        };
        if !owner_active && !shared_active {
            return;
        }
        self.clear_closed_consecutive_cold(owner_active, shared_active);
    }

    /// Cold path clearing an active consecutive failure streak via owner store or `consec_reset_seq` bump.
    ///
    /// # Arguments
    ///
    /// - `bool` - Whether the owner streak lane is active.
    /// - `bool` - Whether the shared streak lane is active.
    #[cold]
    #[inline(never)]
    fn clear_closed_consecutive_cold(&self, owner_active: bool, shared_active: bool) {
        let tid: u64 = Self::current_thread_token();
        if owner_active && !shared_active && self.get_owner_tid().load(Ordering::Relaxed) == tid {
            self.get_owner_consec().store(0, Ordering::Relaxed);
            let _: u32 = self
                .get_window_flags()
                .fetch_and(!FLAG_CONSEC_DIRTY, Ordering::Release);
            return;
        }
        let _: u32 = self.get_consec_reset_seq().fetch_add(1, Ordering::AcqRel);
    }

    /// Adds `delta` to the shared consecutive failure streak for `generation`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Active closed circuit generation.
    /// - `u16` - Consecutive failure increment.
    ///
    /// # Returns
    ///
    /// - `u16` - Updated saturating total consecutive failure count.
    #[inline(always)]
    pub(crate) fn add_shared_consecutive(&self, generation: u32, delta: u16) -> u16 {
        self.set_window_flags(FLAG_SHARED_FAILURES);
        let tag: u64 = self.consec_tag(generation);
        let tag_prefix: u64 = tag << 32;
        let delta_u32: u32 = u32::from(delta);
        let mut new_shared: u32 = 0;
        let _: Result<u64, u64> = self.get_shared_consec().try_update(
            Ordering::Relaxed,
            Ordering::Relaxed,
            |current: u64| {
                let base: u32 = Self::extract_tagged_u32(current, tag).min(u32::from(u16::MAX));
                let next: u32 = base.saturating_add(delta_u32).min(u32::from(u16::MAX));
                new_shared = next;
                Some(tag_prefix | u64::from(next))
            },
        );
        let flags: u32 = self.get_window_flags().load(Ordering::Acquire);
        let owner_cnt: u32 = self.load_owner_consecutive(generation, flags, tag);
        owner_cnt
            .saturating_add(new_shared)
            .min(u32::from(u16::MAX)) as u16
    }

    /// Returns `true` when any success counter (owner or shared) has been written since last clear.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether any success bucket may be non-zero.
    #[inline(always)]
    pub(crate) fn has_any_successes(&self) -> bool {
        (self.get_window_flags().load(Ordering::Relaxed) & FLAG_ANY_SUCCESS) != 0
    }

    /// Returns the owner-exclusive 16-slot x 8-lane atomic failure counter matrix.
    ///
    /// # Returns
    ///
    /// - `&[[AtomicU64; OWNER_ILP_LANES]; SLIDING_WINDOW_BUCKETS]` - Reference to owner failure counters.
    #[inline(always)]
    pub(crate) fn get_owner_failures(
        &self,
    ) -> &[[AtomicU64; OWNER_ILP_LANES]; SLIDING_WINDOW_BUCKETS] {
        self.owner_failures.get_value()
    }

    /// Returns a reference to the sticky owner thread token atomic.
    ///
    /// # Returns
    ///
    /// - `&AtomicU64` - Reference to the owner thread token.
    #[inline(always)]
    pub(crate) fn get_owner_tid(&self) -> &AtomicU64 {
        &self.owner_tid
    }

    /// Returns the owner-exclusive 16-slot x 8-lane atomic success counter matrix.
    ///
    /// # Returns
    ///
    /// - `&[[AtomicU64; OWNER_ILP_LANES]; SLIDING_WINDOW_BUCKETS]` - Reference to owner success buckets.
    #[inline(always)]
    pub(crate) fn get_owner_successes(
        &self,
    ) -> &[[AtomicU64; OWNER_ILP_LANES]; SLIDING_WINDOW_BUCKETS] {
        self.owner_successes.get_value()
    }

    /// Returns the precomputed reciprocal epoch divider.
    ///
    /// # Returns
    ///
    /// - `&FastDivU64` - Reference to the fast divider.
    #[inline(always)]
    pub(crate) fn get_fast_div(&self) -> &FastDivU64 {
        &self.fast_div
    }

    /// Returns the single-bucket width in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `u64` - Bucket duration in nanoseconds.
    #[inline(always)]
    pub(crate) fn get_bucket_ns(&self) -> u64 {
        self.bucket_ns
    }

    /// Returns the thread-grouped striped 16-slot atomic success counter arrays.
    ///
    /// # Returns
    ///
    /// - `&[CachePadded<[AtomicU64; SLIDING_WINDOW_BUCKETS]>; SUCCESS_TOTAL_STRIPES]` - Reference to all success stripes.
    #[inline(always)]
    pub(crate) fn get_successes(
        &self,
    ) -> &[CachePadded<[AtomicU64; SLIDING_WINDOW_BUCKETS]>; SUCCESS_TOTAL_STRIPES] {
        self.successes.get_or_init(Self::alloc_shared_successes)
    }

    /// Returns the 16-slot atomic failure counter array.
    ///
    /// # Returns
    ///
    /// - `&[AtomicU64; SLIDING_WINDOW_BUCKETS]` - Reference to all 16 failure counters.
    #[inline(always)]
    pub(crate) fn get_failures(&self) -> &[AtomicU64; SLIDING_WINDOW_BUCKETS] {
        self.failures.get_value()
    }

    /// Converts a nanosecond timestamp into its ring-bucket epoch.
    ///
    /// # Arguments
    ///
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `u64` - Bucket epoch (`now_ns / bucket_ns`).
    #[inline(always)]
    pub(crate) fn epoch_of(&self, now_ns: u64) -> u64 {
        if now_ns < self.get_bucket_ns() {
            return 0;
        }
        self.get_fast_div().div(now_ns)
    }

    /// Explicitly clears all 16 ring buckets for both successes and failures.
    #[inline(always)]
    pub(crate) fn clear(&self) {
        let prev_flags: u32 = self.get_window_flags().swap(0, Ordering::AcqRel);
        if (prev_flags & FLAG_OWNER_SUCCESSES) != 0 {
            if (prev_flags & FLAG_OWNER_SUCCESSES_MULTI_LANE) == 0 {
                for stripe in self.get_owner_successes() {
                    stripe[0].store(0, Ordering::Relaxed);
                }
            } else {
                for stripe in self.get_owner_successes() {
                    for counter in stripe {
                        counter.store(0, Ordering::Relaxed);
                    }
                }
            }
        }
        let mut active_mask: u32 = self.get_active_stripes().swap(0, Ordering::AcqRel);
        if active_mask != 0 {
            let shared: &[CachePadded<[AtomicU64; SLIDING_WINDOW_BUCKETS]>; SUCCESS_TOTAL_STRIPES] =
                self.get_successes();
            while active_mask != 0 {
                let stripe_idx: usize = active_mask.trailing_zeros() as usize;
                active_mask &= active_mask - 1;
                for counter in unsafe { shared.get_unchecked(stripe_idx).get_value() } {
                    counter.store(0, Ordering::Relaxed);
                }
            }
        }
        if (prev_flags & FLAG_OWNER_FAILURES) != 0 {
            self.get_owner_consec().store(0, Ordering::Relaxed);
            if (prev_flags & FLAG_OWNER_FAILURES_MULTI_LANE) == 0 {
                for stripe in self.get_owner_failures() {
                    stripe[0].store(0, Ordering::Relaxed);
                }
            } else {
                for stripe in self.get_owner_failures() {
                    for counter in stripe {
                        counter.store(0, Ordering::Relaxed);
                    }
                }
            }
        }
        if (prev_flags & FLAG_SHARED_FAILURES) != 0 {
            for counter in self.get_failures() {
                counter.store(0, Ordering::Relaxed);
            }
        }
        fence(Ordering::Release);
    }

    /// Records a single epoch-0 success on the owner lane 0 and clears any active consecutive failure streak.
    ///
    /// # Arguments
    ///
    /// - `u32` - Current circuit breaker generation.
    #[cfg(target_arch = "aarch64")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn record_success_epoch0_and_clear_consec(&self, generation: u32) {
        let tid: u64 = Self::current_thread_token();
        let owner: u64 = self.get_owner_tid().load(Ordering::Relaxed);
        let atomic: &AtomicU64 =
            unsafe { self.get_owner_successes().get_unchecked(0).get_unchecked(0) };
        let prev: u64 = atomic.load(Ordering::Relaxed);
        let cur_shifted_tag: u64 = (generation as u64) << 54;
        let flags: u32 = self.get_window_flags().load(Ordering::Relaxed);
        if (owner == tid)
            & ((flags & FLAG_OWNER_SUCCESS_CLEAN_MASK) == FLAG_OWNER_SUCCESSES)
            & ((prev ^ cur_shifted_tag) < BUCKET_COUNT_SAFE_MAX)
        {
            atomic.store(prev.wrapping_add(1), Ordering::Relaxed);
            return;
        }
        self.record_success_general(generation, 0, tid, owner, 0, 0);
        self.clear_closed_consecutive(generation);
    }

    /// Records a single success and clears any active consecutive failure streak using one activity-flag load.
    ///
    /// # Arguments
    ///
    /// - `u32` - Current circuit breaker generation.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    #[inline(always)]
    pub(crate) fn record_success_and_clear_consec(&self, generation: u32, now_ns: u64) {
        if now_ns < self.get_bucket_ns() {
            let tid: u64 = Self::current_thread_token();
            let owner: u64 = self.get_owner_tid().load(Ordering::Relaxed);
            let lane: usize = ((now_ns >> 2) as usize) & OWNER_ILP_MASK;
            let atomic: &AtomicU64 = unsafe {
                self.get_owner_successes()
                    .get_unchecked(0)
                    .get_unchecked(lane)
            };
            let prev: u64 = atomic.load(Ordering::Relaxed);
            let cur_shifted_tag: u64 = (generation as u64) << 54;
            let flags: u32 = self.get_window_flags().load(Ordering::Relaxed);
            if (owner == tid)
                & ((flags & FLAG_OWNER_SUCCESS_MULTI_CLEAN_MASK) == FLAG_OWNER_SUCCESSES_MULTI_LANE)
                & ((prev ^ cur_shifted_tag) < BUCKET_COUNT_SAFE_MAX)
            {
                atomic.store(prev.wrapping_add(1), Ordering::Relaxed);
                return;
            }
            self.record_success_general(generation, now_ns, tid, owner, 0, 0);
            self.clear_closed_consecutive(generation);
            return;
        }
        self.record_success_and_clear_consec_multi_epoch(generation, now_ns);
    }

    /// Records a single multi-epoch success and clears any active consecutive failure streak.
    ///
    /// # Arguments
    ///
    /// - `u32` - Current circuit breaker generation.
    /// - `u64` - Current monotonic timestamp in nanoseconds (`>= bucket_ns`).
    #[inline(never)]
    fn record_success_and_clear_consec_multi_epoch(&self, generation: u32, now_ns: u64) {
        let tid: u64 = Self::current_thread_token();
        let owner: u64 = self.get_owner_tid().load(Ordering::Relaxed);
        let epoch: u64 = self.get_fast_div().div(now_ns);
        let slot: usize = (epoch as usize) & SLIDING_WINDOW_MASK;
        let cycle: u64 = (epoch >> SLIDING_WINDOW_SHIFT) & BUCKET_CYCLE_MASK;
        let lane: usize = ((now_ns >> 2) as usize) & OWNER_ILP_MASK;
        let atomic: &AtomicU64 = unsafe {
            self.get_owner_successes()
                .get_unchecked(slot)
                .get_unchecked(lane)
        };
        let prev: u64 = atomic.load(Ordering::Relaxed);
        let cur_shifted_tag: u64 = ((generation as u64) << 54) | (cycle << BUCKET_COUNT_BITS);
        let flags: u32 = self.get_window_flags().load(Ordering::Relaxed);
        if (owner == tid)
            & ((flags & FLAG_OWNER_SUCCESS_MULTI_CLEAN_MASK) == FLAG_OWNER_SUCCESSES_MULTI_LANE)
            & ((prev ^ cur_shifted_tag) < BUCKET_COUNT_SAFE_MAX)
        {
            atomic.store(prev.wrapping_add(1), Ordering::Relaxed);
            return;
        }
        self.record_success_general(generation, now_ns, tid, owner, slot, cycle);
        self.clear_closed_consecutive(generation);
    }

    /// Cold path handling multi-epoch owner rollovers, initial ownership claim, and concurrent writers.
    ///
    /// # Arguments
    ///
    /// - `u32` - Current circuit breaker generation.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    /// - `u64` - Calling thread token.
    /// - `u64` - Previously observed owner thread token.
    /// - `usize` - Precomputed ring slot index (`0..16`).
    /// - `u64` - Precomputed 28-bit ring wrap cycle.
    #[cold]
    #[inline(never)]
    fn record_success_general(
        &self,
        generation: u32,
        now_ns: u64,
        tid: u64,
        owner: u64,
        slot: usize,
        cycle: u64,
    ) {
        let actual_owner: u64 = if owner == 0 {
            let _: Result<u64, u64> =
                self.get_owner_tid()
                    .compare_exchange(0, tid, Ordering::Relaxed, Ordering::Relaxed);
            self.get_owner_tid().load(Ordering::Relaxed)
        } else {
            owner
        };
        if actual_owner == tid {
            let lane: usize = ((now_ns >> 2) as usize) & OWNER_ILP_MASK;
            Self::increment_owner_counter(
                unsafe {
                    self.get_owner_successes()
                        .get_unchecked(slot)
                        .get_unchecked(lane)
                },
                generation,
                cycle,
            );
            self.set_window_flags(FLAG_OWNER_SUCCESSES_ALL_LANES);
            return;
        }
        let group: usize = Self::current_thread_group();
        let lane: usize =
            (group << SUCCESS_STRIPE_SHIFT) | (((now_ns >> 2) as usize) & SUCCESS_STRIPE_MASK);
        let stripe_bit: u32 = 1u32 << lane;
        if (self.get_active_stripes().load(Ordering::Relaxed) & stripe_bit) == 0 {
            let _: u32 = self
                .get_active_stripes()
                .fetch_or(stripe_bit, Ordering::Release);
        }
        self.set_window_flags(FLAG_SHARED_SUCCESSES);
        Self::increment_counter(
            unsafe {
                self.get_successes()
                    .get_unchecked(lane)
                    .get_value()
                    .get_unchecked(slot)
            },
            generation,
            cycle,
        );
    }

    /// Records a single epoch-0 failure with a zero-division 8-lane owner fast path.
    ///
    /// # Arguments
    ///
    /// - `u32` - Current circuit breaker generation.
    /// - `u64` - Monotonic timestamp in nanoseconds (`< bucket_ns`).
    /// - `(u64, u64)` - Tuple of `(fast_lane_threshold, fast_no_trip_limit)`.
    ///
    /// # Returns
    ///
    /// - `Option<(u16, Option<u64>)>` - `None` when guaranteed below trip thresholds, or `Some((consec, fast_total))`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn record_failure_epoch0(
        &self,
        generation: u32,
        now_ns: u64,
        thresholds: (u64, u64),
    ) -> Option<(u16, Option<u64>)> {
        let (fast_lane_threshold, fast_no_trip_limit): (u64, u64) = thresholds;
        let tid: u64 = Self::current_thread_token();
        let owner: u64 = self.get_owner_tid().load(Ordering::Relaxed);
        let lane: usize = ((now_ns >> 2) as usize) & OWNER_ILP_MASK;
        let atomic: &AtomicU64 = unsafe {
            self.get_owner_failures()
                .get_unchecked(0)
                .get_unchecked(lane)
        };
        let prev: u64 = atomic.load(Ordering::Relaxed);
        let cur_shifted_tag: u64 = (generation as u64) << 54;
        let delta: u64 = prev ^ cur_shifted_tag;
        let flags: u32 = self.get_window_flags().load(Ordering::Relaxed);
        if (owner == tid) & (flags == FLAG_OWNER_FAILURES_ALL_LANES) & (delta < fast_lane_threshold)
        {
            atomic.store(prev.wrapping_add(1), Ordering::Relaxed);
            return None;
        }
        self.record_failure_at_epoch(
            generation,
            0,
            now_ns,
            (fast_lane_threshold, fast_no_trip_limit),
        )
    }

    /// Records a single failure for `(generation, epoch)` with an 8-lane zero-RMW implicit epoch-0 fast path.
    ///
    /// # Arguments
    ///
    /// - `u32` - Current circuit breaker generation.
    /// - `u64` - Precomputed bucket epoch.
    /// - `u64` - Monotonic timestamp in nanoseconds used for ILP lane striping.
    /// - `(u64, u64)` - Tuple of `(fast_lane_threshold, fast_no_trip_limit)`.
    ///
    /// # Returns
    ///
    /// - `Option<(u16, Option<u64>)>` - `None` when guaranteed below trip thresholds, or `Some((consec, fast_total))`.
    #[inline(always)]
    pub(crate) fn record_failure_at_epoch(
        &self,
        generation: u32,
        epoch: u64,
        now_ns: u64,
        thresholds: (u64, u64),
    ) -> Option<(u16, Option<u64>)> {
        let (fast_lane_threshold, fast_no_trip_limit): (u64, u64) = thresholds;
        let tid: u64 = Self::current_thread_token();
        let owner: u64 = self.get_owner_tid().load(Ordering::Relaxed);
        let slot: usize = (epoch as usize) & SLIDING_WINDOW_MASK;
        let cycle: u64 = (epoch >> SLIDING_WINDOW_SHIFT) & BUCKET_CYCLE_MASK;
        let cur_shifted_tag: u64 = ((generation as u64) << 54) | (cycle << BUCKET_COUNT_BITS);
        let flags: u32 = self.get_window_flags().load(Ordering::Relaxed);
        let lane0: &AtomicU64 = unsafe {
            self.get_owner_failures()
                .get_unchecked(slot)
                .get_unchecked(0)
        };
        let prev0: u64 = lane0.load(Ordering::Relaxed);
        let delta0: u64 = prev0 ^ cur_shifted_tag;
        let fast_owner0: bool = (owner == tid) & (delta0 < BUCKET_COUNT_SAFE_MAX);
        if fast_owner0 & ((flags & FLAG_EXPLICIT_OWNER_CONSEC) == FLAG_EXPLICIT_OWNER_CONSEC) {
            lane0.store(prev0.wrapping_add(1), Ordering::Relaxed);
            let tag: u64 = self.consec_tag(generation);
            let tag_prefix: u64 = tag << 32;
            let owner_consec: &AtomicU64 = self.get_owner_consec();
            let cw: u64 = owner_consec.load(Ordering::Relaxed);
            let cw_delta: u64 = cw ^ tag_prefix;
            let next_owner: u32 = if cw_delta < u64::from(u16::MAX) {
                owner_consec.store(cw.wrapping_add(1), Ordering::Relaxed);
                (cw_delta as u32) + 1
            } else if cw_delta == u64::from(u16::MAX) {
                u32::from(u16::MAX)
            } else {
                owner_consec.store(tag_prefix | 1, Ordering::Relaxed);
                1
            };
            if (flags & FLAG_CONSEC_DIRTY) == 0 {
                self.set_window_flags(FLAG_CONSEC_DIRTY);
            }
            if (flags & FLAG_SHARED_FAILURES) == 0 {
                if (flags & FLAG_ANY_SUCCESS) == 0
                    && next_owner < u32::from(u16::MAX)
                    && u64::from(next_owner) < fast_no_trip_limit
                {
                    return None;
                }
                let fast_total: Option<u64> = ((epoch == 0)
                    && ((flags & FLAG_OWNER_FAILURES_MULTI_LANE) == 0))
                    .then_some(delta0 + 1);
                return Some((next_owner as u16, fast_total));
            }
            let shared_cnt: u32 =
                Self::extract_tagged_u32(self.get_shared_consec().load(Ordering::Relaxed), tag);
            let consec: u16 = next_owner
                .saturating_add(shared_cnt)
                .min(u32::from(u16::MAX)) as u16;
            return Some((consec, None));
        }
        let lane: usize = ((now_ns >> 2) as usize) & OWNER_ILP_MASK;
        let consec: u16 = self.record_failure_general(
            generation,
            epoch,
            (tid, owner),
            (slot, cycle),
            (lane, fast_lane_threshold),
        );
        Some((consec, None))
    }

    /// Cold path handling failure ownership claim, epoch rollovers, implicit-to-explicit streak transition, and concurrent writers.
    ///
    /// # Arguments
    ///
    /// - `u32` - Current circuit breaker generation.
    /// - `u64` - Precomputed bucket epoch.
    /// - `(u64, u64)` - Tuple of `(calling_tid, observed_owner_tid)`.
    /// - `(usize, u64)` - Tuple of precomputed `(slot, cycle)`.
    /// - `(usize, u64)` - Tuple of `(ilp_lane, fast_lane_threshold)`.
    ///
    /// # Returns
    ///
    /// - `u16` - Updated saturating consecutive failure count.
    #[cold]
    #[inline(never)]
    fn record_failure_general(
        &self,
        generation: u32,
        epoch: u64,
        threads: (u64, u64),
        bucket: (usize, u64),
        lane_cfg: (usize, u64),
    ) -> u16 {
        let (tid, owner): (u64, u64) = threads;
        let (slot, cycle): (usize, u64) = bucket;
        let (lane, fast_lane_threshold): (usize, u64) = lane_cfg;
        let actual_owner: u64 = if owner == 0 {
            let _: Result<u64, u64> =
                self.get_owner_tid()
                    .compare_exchange(0, tid, Ordering::Relaxed, Ordering::Relaxed);
            self.get_owner_tid().load(Ordering::Relaxed)
        } else {
            owner
        };
        if actual_owner == tid {
            let flags: u32 = self.get_window_flags().load(Ordering::Relaxed);
            if (epoch == 0)
                && ((flags & (FLAG_ANY_SUCCESS | FLAG_OWNER_CONSEC_ACTIVE)) == 0)
                && (fast_lane_threshold > 0)
            {
                let target: &AtomicU64 = unsafe {
                    self.get_owner_failures()
                        .get_unchecked(0)
                        .get_unchecked(lane)
                };
                let cur_shifted_tag: u64 = (generation as u64) << 54;
                let prev: u64 = target.load(Ordering::Relaxed);
                let cur_cnt: u64 = if (prev ^ cur_shifted_tag) <= BUCKET_COUNT_MASK {
                    prev ^ cur_shifted_tag
                } else {
                    0
                };
                if cur_cnt < fast_lane_threshold {
                    Self::increment_owner_counter(target, generation, 0);
                    self.set_window_flags(FLAG_OWNER_FAILURES_ALL_LANES);
                    let owner_cnt: u32 = self.extract_epoch0_owner_consec(
                        generation,
                        flags | FLAG_OWNER_FAILURES_ALL_LANES,
                    );
                    let shared_cnt: u32 = if (flags & FLAG_SHARED_FAILURES) != 0 {
                        let tag: u64 = self.consec_tag(generation);
                        Self::extract_tagged_u32(
                            self.get_shared_consec().load(Ordering::Relaxed),
                            tag,
                        )
                    } else {
                        0
                    };
                    return owner_cnt
                        .saturating_add(shared_cnt)
                        .min(u32::from(u16::MAX)) as u16;
                }
            }
            let tag: u64 = self.consec_tag(generation);
            let prev_owner: u32 = if (flags & FLAG_OWNER_CONSEC_ACTIVE) == 0 {
                if (flags & FLAG_ANY_SUCCESS) == 0 {
                    self.extract_epoch0_owner_consec(generation, flags)
                } else {
                    0
                }
            } else {
                Self::extract_tagged_u32(self.get_owner_consec().load(Ordering::Relaxed), tag)
            };
            let next_owner: u32 = prev_owner.saturating_add(1).min(u32::from(u16::MAX));
            Self::increment_owner_counter(
                unsafe {
                    self.get_owner_failures()
                        .get_unchecked(slot)
                        .get_unchecked(0)
                },
                generation,
                cycle,
            );
            self.get_owner_consec()
                .store((tag << 32) | u64::from(next_owner), Ordering::Relaxed);
            self.set_window_flags(FLAG_EXPLICIT_OWNER_CONSEC | FLAG_CONSEC_DIRTY);
            let shared_cnt: u32 = if (flags & FLAG_SHARED_FAILURES) != 0 {
                Self::extract_tagged_u32(self.get_shared_consec().load(Ordering::Relaxed), tag)
            } else {
                0
            };
            return next_owner
                .saturating_add(shared_cnt)
                .min(u32::from(u16::MAX)) as u16;
        }
        Self::increment_counter(
            unsafe { self.get_failures().get_unchecked(slot) },
            generation,
            cycle,
        );
        self.add_shared_consecutive(generation, 1)
    }

    /// Adds `delta` to an owner-exclusive tagged bucket counter with one relaxed load and store.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Target owner-exclusive packed atomic counter.
    /// - `u32` - Active generation.
    /// - `u64` - Wrapped 28-bit ring cycle.
    /// - `u64` - Positive count delta (`>= 1`).
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn add_owner_counter(atomic: &AtomicU64, generation: u32, cur_cycle: u64, delta: u64) {
        let cur_gen: u64 = (generation as u64) & BUCKET_GEN_MASK;
        let cur_shifted_tag: u64 = (cur_gen << 54) | (cur_cycle << BUCKET_COUNT_BITS);
        let clamped_delta: u64 = delta.min(BUCKET_COUNT_MASK);
        let prev: u64 = atomic.load(Ordering::Relaxed);
        let cur_count: u64 = prev ^ cur_shifted_tag;
        if cur_count <= BUCKET_COUNT_MASK {
            let next_count: u64 = cur_count
                .saturating_add(clamped_delta)
                .min(BUCKET_COUNT_MASK);
            atomic.store(cur_shifted_tag | next_count, Ordering::Relaxed);
            return;
        }
        if Self::next_word_slow(prev, cur_gen, cur_cycle, cur_shifted_tag).is_some() {
            atomic.store(cur_shifted_tag | clamped_delta, Ordering::Relaxed);
        }
    }

    /// Records `count` epoch-0 successes on owner lane 0 and clears any consecutive streak with zero division.
    ///
    /// # Arguments
    ///
    /// - `u32` - Current circuit breaker generation.
    /// - `u64` - Number of successes to add (`>= 1`).
    #[cfg(target_arch = "aarch64")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn record_success_batch_epoch0_and_clear_consec(&self, generation: u32, count: u64) {
        let tid: u64 = Self::current_thread_token();
        let owner: u64 = self.get_owner_tid().load(Ordering::Relaxed);
        let atomic: &AtomicU64 =
            unsafe { self.get_owner_successes().get_unchecked(0).get_unchecked(0) };
        let prev: u64 = atomic.load(Ordering::Relaxed);
        let cur_shifted_tag: u64 = (generation as u64) << 54;
        let cur_count: u64 = prev ^ cur_shifted_tag;
        let flags: u32 = self.get_window_flags().load(Ordering::Relaxed);
        if (owner == tid)
            & ((flags & FLAG_OWNER_SUCCESS_CLEAN_MASK) == FLAG_OWNER_SUCCESSES)
            & (cur_count <= BUCKET_COUNT_MASK)
        {
            let next_count: u64 = cur_count.saturating_add(count).min(BUCKET_COUNT_MASK);
            atomic.store(cur_shifted_tag | next_count, Ordering::Relaxed);
            return;
        }
        self.record_success_batch_general(generation, tid, owner, (0, 0), count);
        self.clear_closed_consecutive(generation);
    }

    /// Records one epoch-0 failure on the zero-trip owner fast path (both single-lane and multi-lane modes).
    ///
    /// # Arguments
    ///
    /// - `u32` - Current circuit breaker generation.
    /// - `u64` - Universal lower bound below which closed-state trip cannot fire.
    /// - `u64` - Per-lane failure threshold guaranteeing 8-lane sum stays below `fast_no_trip_limit`.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when recorded on the zero-trip owner fast path, `false` to run full evaluation.
    #[cfg(target_arch = "aarch64")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn record_failure_single_epoch0_no_trip(
        &self,
        generation: u32,
        fast_no_trip_limit: u64,
        fast_lane_threshold: u64,
    ) -> bool {
        let tid: u64 = Self::current_thread_token();
        let owner: u64 = self.get_owner_tid().load(Ordering::Relaxed);
        let atomic: &AtomicU64 =
            unsafe { self.get_owner_failures().get_unchecked(0).get_unchecked(0) };
        let prev: u64 = atomic.load(Ordering::Relaxed);
        let cur_shifted_tag: u64 = (generation as u64) << 54;
        let delta: u64 = prev ^ cur_shifted_tag;
        let flags: u32 = self.get_window_flags().load(Ordering::Relaxed);
        if (owner == tid) & (delta <= BUCKET_COUNT_MASK) {
            if (flags == FLAG_OWNER_FAILURES_ALL_LANES) & (delta < fast_lane_threshold) {
                atomic.store(prev.wrapping_add(1), Ordering::Relaxed);
                return true;
            }
            if (flags == FLAG_OWNER_FAILURES) & (delta.saturating_add(1) < fast_no_trip_limit) {
                let next_count: u64 = delta.saturating_add(1).min(BUCKET_COUNT_MASK);
                atomic.store(cur_shifted_tag | next_count, Ordering::Relaxed);
                return true;
            }
            if (flags & FLAG_EXPLICIT_DIRTY_MASK) == FLAG_EXPLICIT_DIRTY_EXPECTED {
                let next_count: u64 = delta.saturating_add(1).min(BUCKET_COUNT_MASK);
                let tag: u64 = self.consec_tag(generation);
                let tag_prefix: u64 = tag << 32;
                let owner_consec: &AtomicU64 = self.get_owner_consec();
                let cw: u64 = owner_consec.load(Ordering::Relaxed);
                let prev_owner: u32 = Self::extract_tagged_u32(cw, tag);
                let next_owner: u32 = prev_owner.saturating_add(1).min(u32::from(u16::MAX));
                if next_count.max(u64::from(next_owner)) < fast_no_trip_limit {
                    atomic.store(cur_shifted_tag | next_count, Ordering::Relaxed);
                    owner_consec.store(tag_prefix | u64::from(next_owner), Ordering::Relaxed);
                    return true;
                }
            }
        }
        false
    }

    /// Records `count` epoch-0 failures when guaranteed below `fast_no_trip_limit`, returning `true` if handled.
    ///
    /// # Arguments
    ///
    /// - `u32` - Current circuit breaker generation.
    /// - `u64` - Number of failures to add (`>= 1`).
    /// - `u64` - Universal lower bound below which closed-state trip cannot fire.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when recorded on the zero-trip owner fast path, `false` to run full evaluation.
    #[cfg(target_arch = "aarch64")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn record_failure_batch_epoch0_no_trip(
        &self,
        generation: u32,
        count: u64,
        fast_no_trip_limit: u64,
    ) -> bool {
        let tid: u64 = Self::current_thread_token();
        let owner: u64 = self.get_owner_tid().load(Ordering::Relaxed);
        let atomic: &AtomicU64 =
            unsafe { self.get_owner_failures().get_unchecked(0).get_unchecked(0) };
        let prev: u64 = atomic.load(Ordering::Relaxed);
        let cur_shifted_tag: u64 = (generation as u64) << 54;
        let delta: u64 = prev ^ cur_shifted_tag;
        let flags: u32 = self.get_window_flags().load(Ordering::Relaxed);
        if (owner == tid) & (delta <= BUCKET_COUNT_MASK) {
            if (flags == FLAG_OWNER_FAILURES) & (delta.saturating_add(count) < fast_no_trip_limit) {
                let next_count: u64 = delta.saturating_add(count).min(BUCKET_COUNT_MASK);
                atomic.store(cur_shifted_tag | next_count, Ordering::Relaxed);
                return true;
            }
            if (flags & FLAG_EXPLICIT_DIRTY_MASK) == FLAG_EXPLICIT_DIRTY_EXPECTED {
                let next_count: u64 = delta.saturating_add(count).min(BUCKET_COUNT_MASK);
                let tag: u64 = self.consec_tag(generation);
                let tag_prefix: u64 = tag << 32;
                let add_consec: u32 = count.min(u64::from(u16::MAX)) as u32;
                let owner_consec: &AtomicU64 = self.get_owner_consec();
                let cw: u64 = owner_consec.load(Ordering::Relaxed);
                let prev_owner: u32 = Self::extract_tagged_u32(cw, tag);
                let next_owner: u32 = prev_owner
                    .saturating_add(add_consec)
                    .min(u32::from(u16::MAX));
                if next_count.max(u64::from(next_owner)) < fast_no_trip_limit {
                    atomic.store(cur_shifted_tag | next_count, Ordering::Relaxed);
                    owner_consec.store(tag_prefix | u64::from(next_owner), Ordering::Relaxed);
                    return true;
                }
            }
        }
        false
    }

    /// Records `count` successes and clears any active consecutive failure streak with zero RMWs on owner paths.
    ///
    /// # Arguments
    ///
    /// - `u32` - Current circuit breaker generation.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    /// - `u64` - Number of successes to add (`>= 1`).
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn record_success_batch_and_clear_consec(
        &self,
        generation: u32,
        now_ns: u64,
        count: u64,
    ) {
        let tid: u64 = Self::current_thread_token();
        let owner: u64 = self.get_owner_tid().load(Ordering::Relaxed);
        let epoch: u64 = self.epoch_of(now_ns);
        let slot: usize = (epoch as usize) & SLIDING_WINDOW_MASK;
        let cycle: u64 = (epoch >> SLIDING_WINDOW_SHIFT) & BUCKET_CYCLE_MASK;
        let atomic: &AtomicU64 = unsafe {
            self.get_owner_successes()
                .get_unchecked(slot)
                .get_unchecked(0)
        };
        let prev: u64 = atomic.load(Ordering::Relaxed);
        let cur_shifted_tag: u64 = ((generation as u64) << 54) | (cycle << BUCKET_COUNT_BITS);
        let cur_count: u64 = prev ^ cur_shifted_tag;
        let flags: u32 = self.get_window_flags().load(Ordering::Relaxed);
        if (owner == tid)
            & ((flags & (FLAG_OWNER_SUCCESSES | FLAG_NEEDS_CONSEC_CLEAR)) == FLAG_OWNER_SUCCESSES)
            & (cur_count <= BUCKET_COUNT_MASK)
        {
            let next_count: u64 = cur_count.saturating_add(count).min(BUCKET_COUNT_MASK);
            atomic.store(cur_shifted_tag | next_count, Ordering::Relaxed);
            return;
        }
        if (owner == tid) & ((flags & FLAG_OWNER_SUCCESSES) != 0) & (cur_count <= BUCKET_COUNT_MASK)
        {
            let next_count: u64 = cur_count.saturating_add(count).min(BUCKET_COUNT_MASK);
            atomic.store(cur_shifted_tag | next_count, Ordering::Relaxed);
            self.clear_closed_consecutive(generation);
            return;
        }
        self.record_success_batch_general(generation, tid, owner, (slot, cycle), count);
        self.clear_closed_consecutive(generation);
    }

    /// Cold path handling batch success ownership claim, epoch rollovers, and concurrent writers.
    ///
    /// # Arguments
    ///
    /// - `u32` - Current circuit breaker generation.
    /// - `u64` - Calling thread token.
    /// - `u64` - Previously observed owner thread token.
    /// - `(usize, u64)` - Tuple of precomputed `(slot, cycle)`.
    /// - `u64` - Number of successes to add (`>= 1`).
    #[cold]
    #[inline(never)]
    fn record_success_batch_general(
        &self,
        generation: u32,
        tid: u64,
        owner: u64,
        bucket: (usize, u64),
        count: u64,
    ) {
        let (slot, cycle): (usize, u64) = bucket;
        let actual_owner: u64 = if owner == 0 {
            let _: Result<u64, u64> =
                self.get_owner_tid()
                    .compare_exchange(0, tid, Ordering::Relaxed, Ordering::Relaxed);
            self.get_owner_tid().load(Ordering::Relaxed)
        } else {
            owner
        };
        if actual_owner == tid {
            Self::add_owner_counter(
                unsafe {
                    self.get_owner_successes()
                        .get_unchecked(slot)
                        .get_unchecked(0)
                },
                generation,
                cycle,
                count,
            );
            self.set_window_flags(FLAG_OWNER_SUCCESSES);
            return;
        }
        let group: usize = Self::current_thread_group();
        let lane: usize = group << SUCCESS_STRIPE_SHIFT;
        let stripe_bit: u32 = 1u32 << lane;
        if (self.get_active_stripes().load(Ordering::Relaxed) & stripe_bit) == 0 {
            let _: u32 = self
                .get_active_stripes()
                .fetch_or(stripe_bit, Ordering::Release);
        }
        self.set_window_flags(FLAG_SHARED_SUCCESSES);
        Self::add_counter(
            unsafe {
                self.get_successes()
                    .get_unchecked(lane)
                    .get_value()
                    .get_unchecked(slot)
            },
            generation,
            cycle,
            count,
        );
    }

    /// Records `count` failures for `(generation, epoch)` with a zero-RMW owner fast path.
    ///
    /// # Arguments
    ///
    /// - `u32` - Current circuit breaker generation.
    /// - `u64` - Precomputed bucket epoch.
    /// - `u64` - Number of failures to add (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `(u16, Option<u64>)` - Saturating consecutive failures and exact single-slot window total when known.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn record_failure_batch_at_epoch(
        &self,
        generation: u32,
        epoch: u64,
        count: u64,
    ) -> (u16, Option<u64>) {
        let tid: u64 = Self::current_thread_token();
        let owner: u64 = self.get_owner_tid().load(Ordering::Relaxed);
        let slot: usize = (epoch as usize) & SLIDING_WINDOW_MASK;
        let cycle: u64 = (epoch >> SLIDING_WINDOW_SHIFT) & BUCKET_CYCLE_MASK;
        let atomic: &AtomicU64 = unsafe {
            self.get_owner_failures()
                .get_unchecked(slot)
                .get_unchecked(0)
        };
        let prev: u64 = atomic.load(Ordering::Relaxed);
        let cur_shifted_tag: u64 = ((generation as u64) << 54) | (cycle << BUCKET_COUNT_BITS);
        let delta: u64 = prev ^ cur_shifted_tag;
        let flags: u32 = self.get_window_flags().load(Ordering::Relaxed);
        let fast_owner: bool = (owner == tid) & (delta <= BUCKET_COUNT_MASK);
        if fast_owner & (flags == FLAG_OWNER_FAILURES) & (epoch == 0) {
            let next_count: u64 = delta.saturating_add(count).min(BUCKET_COUNT_MASK);
            atomic.store(cur_shifted_tag | next_count, Ordering::Relaxed);
            let consec: u16 = next_count.min(u64::from(u16::MAX)) as u16;
            return (consec, Some(next_count));
        }
        if fast_owner & ((flags & FLAG_EXPLICIT_OWNER_CONSEC) == FLAG_EXPLICIT_OWNER_CONSEC) {
            let next_count: u64 = delta.saturating_add(count).min(BUCKET_COUNT_MASK);
            atomic.store(cur_shifted_tag | next_count, Ordering::Relaxed);
            let tag: u64 = self.consec_tag(generation);
            let tag_prefix: u64 = tag << 32;
            let add_consec: u32 = count.min(u64::from(u16::MAX)) as u32;
            let owner_consec: &AtomicU64 = self.get_owner_consec();
            let cw: u64 = owner_consec.load(Ordering::Relaxed);
            let prev_owner: u32 = Self::extract_tagged_u32(cw, tag);
            let next_owner: u32 = prev_owner
                .saturating_add(add_consec)
                .min(u32::from(u16::MAX));
            owner_consec.store(tag_prefix | u64::from(next_owner), Ordering::Relaxed);
            if (flags & FLAG_CONSEC_DIRTY) == 0 {
                self.set_window_flags(FLAG_CONSEC_DIRTY);
            }
            if (flags & FLAG_SHARED_FAILURES) == 0 {
                let fast_total: Option<u64> = ((epoch == 0)
                    && ((flags & FLAG_OWNER_FAILURES_MULTI_LANE) == 0))
                    .then_some(next_count);
                return (next_owner as u16, fast_total);
            }
            let shared_cnt: u32 =
                Self::extract_tagged_u32(self.get_shared_consec().load(Ordering::Relaxed), tag);
            let consec: u16 = next_owner
                .saturating_add(shared_cnt)
                .min(u32::from(u16::MAX)) as u16;
            return (consec, None);
        }
        let consec: u16 = self.record_failure_batch_general(
            generation,
            epoch,
            (tid, owner),
            (slot, cycle),
            count,
        );
        (consec, None)
    }

    /// Cold path handling batch failure ownership claim, rollovers, streak transition, and concurrent writers.
    ///
    /// # Arguments
    ///
    /// - `u32` - Current circuit breaker generation.
    /// - `u64` - Precomputed bucket epoch.
    /// - `(u64, u64)` - Tuple of `(calling_tid, observed_owner_tid)`.
    /// - `(usize, u64)` - Tuple of precomputed `(slot, cycle)`.
    /// - `u64` - Number of failures to add (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `u16` - Updated saturating consecutive failure count.
    #[cold]
    #[inline(never)]
    fn record_failure_batch_general(
        &self,
        generation: u32,
        epoch: u64,
        threads: (u64, u64),
        bucket: (usize, u64),
        count: u64,
    ) -> u16 {
        let (tid, owner): (u64, u64) = threads;
        let (slot, cycle): (usize, u64) = bucket;
        let add_consec: u16 = count.min(u64::from(u16::MAX)) as u16;
        let actual_owner: u64 = if owner == 0 {
            let _: Result<u64, u64> =
                self.get_owner_tid()
                    .compare_exchange(0, tid, Ordering::Relaxed, Ordering::Relaxed);
            self.get_owner_tid().load(Ordering::Relaxed)
        } else {
            owner
        };
        if actual_owner == tid {
            let flags: u32 = self.get_window_flags().load(Ordering::Relaxed);
            if (epoch == 0)
                && ((flags
                    & (FLAG_ANY_SUCCESS
                        | FLAG_OWNER_CONSEC_ACTIVE
                        | FLAG_OWNER_FAILURES_MULTI_LANE))
                    == 0)
            {
                Self::add_owner_counter(
                    unsafe { self.get_owner_failures().get_unchecked(0).get_unchecked(0) },
                    generation,
                    0,
                    count,
                );
                self.set_window_flags(FLAG_OWNER_FAILURES);
                let owner_cnt: u32 = self.extract_epoch0_owner_consec(generation, flags);
                let shared_cnt: u32 = if (flags & FLAG_SHARED_FAILURES) != 0 {
                    let tag: u64 = self.consec_tag(generation);
                    Self::extract_tagged_u32(self.get_shared_consec().load(Ordering::Relaxed), tag)
                } else {
                    0
                };
                return owner_cnt
                    .saturating_add(shared_cnt)
                    .min(u32::from(u16::MAX)) as u16;
            }
            let tag: u64 = self.consec_tag(generation);
            let prev_owner: u32 = if (flags & FLAG_OWNER_CONSEC_ACTIVE) == 0 {
                if (flags & FLAG_ANY_SUCCESS) == 0 {
                    self.extract_epoch0_owner_consec(generation, flags)
                } else {
                    0
                }
            } else {
                Self::extract_tagged_u32(self.get_owner_consec().load(Ordering::Relaxed), tag)
            };
            let next_owner: u32 = prev_owner
                .saturating_add(u32::from(add_consec))
                .min(u32::from(u16::MAX));
            Self::add_owner_counter(
                unsafe {
                    self.get_owner_failures()
                        .get_unchecked(slot)
                        .get_unchecked(0)
                },
                generation,
                cycle,
                count,
            );
            self.get_owner_consec()
                .store((tag << 32) | u64::from(next_owner), Ordering::Relaxed);
            self.set_window_flags(FLAG_EXPLICIT_OWNER_CONSEC | FLAG_CONSEC_DIRTY);
            let shared_cnt: u32 = if (flags & FLAG_SHARED_FAILURES) != 0 {
                Self::extract_tagged_u32(self.get_shared_consec().load(Ordering::Relaxed), tag)
            } else {
                0
            };
            return next_owner
                .saturating_add(shared_cnt)
                .min(u32::from(u16::MAX)) as u16;
        }
        Self::add_counter(
            unsafe { self.get_failures().get_unchecked(slot) },
            generation,
            cycle,
            count,
        );
        self.add_shared_consecutive(generation, add_consec)
    }

    /// Atomically adds `delta` to a single tagged bucket counter with saturating clamp.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Target packed atomic counter.
    /// - `u32` - Active generation.
    /// - `u64` - Wrapped 28-bit ring cycle.
    /// - `u64` - Positive count delta (`>= 1`).
    #[inline(always)]
    fn add_counter(atomic: &AtomicU64, generation: u32, cur_cycle: u64, delta: u64) {
        let cur_gen: u64 = (generation as u64) & BUCKET_GEN_MASK;
        let cur_shifted_tag: u64 = (cur_gen << 54) | (cur_cycle << BUCKET_COUNT_BITS);
        let clamped_delta: u64 = delta.min(BUCKET_COUNT_MASK);
        let _: Result<u64, u64> =
            atomic.try_update(Ordering::Relaxed, Ordering::Relaxed, |current: u64| {
                if (current >> BUCKET_COUNT_BITS) == (cur_shifted_tag >> BUCKET_COUNT_BITS) {
                    let count: u64 = current & BUCKET_COUNT_MASK;
                    let next_count: u64 =
                        count.saturating_add(clamped_delta).min(BUCKET_COUNT_MASK);
                    return Some(cur_shifted_tag | next_count);
                }
                Self::next_word_slow(current, cur_gen, cur_cycle, cur_shifted_tag)
                    .map(|_: u64| cur_shifted_tag | clamped_delta)
            });
    }

    /// Performs baseline SSE2 2-wide `u64` equality returning all-1s per matching 64-bit lane.
    ///
    /// # Arguments
    ///
    /// - `__m128i` - First 2-lane `u64` vector.
    /// - `__m128i` - Second 2-lane `u64` vector.
    ///
    /// # Returns
    ///
    /// - `__m128i` - Per-lane `u64` equality bitmask.
    #[cfg(all(target_arch = "x86_64", target_endian = "little"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn eq_u64x2_sse2(a: __m128i, b: __m128i) -> __m128i {
        unsafe {
            let eq32: __m128i = _mm_cmpeq_epi32(a, b);
            let swapped: __m128i = _mm_shuffle_epi32::<0xB1>(eq32);
            _mm_and_si128(eq32, swapped)
        }
    }

    /// Sums active counts across all 8 owner ILP lanes matching `expected_tag` using NEON/SSE2/scalar.
    ///
    /// # Arguments
    ///
    /// - `&[AtomicU64; OWNER_ILP_LANES]` - Contiguous 8-lane owner bucket array.
    /// - `u64` - Expected `(gen | cycle)` tag in the upper 38 bits.
    ///
    /// # Returns
    ///
    /// - `u64` - Sum of active counts matching `expected_tag`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn sum_owner_lanes(lanes: &[AtomicU64; OWNER_ILP_LANES], expected_tag: u64) -> u64 {
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            let ptr: *const u64 = lanes.as_ptr().cast::<u64>();
            unsafe {
                let vtag: uint64x2_t = vdupq_n_u64(expected_tag << BUCKET_COUNT_BITS);
                let vlim: uint64x2_t = vdupq_n_u64(BUCKET_COUNT_MASK + 1);
                let d0: uint64x2_t = veorq_u64(vld1q_u64(ptr), vtag);
                let d1: uint64x2_t = veorq_u64(vld1q_u64(ptr.add(2)), vtag);
                let d2: uint64x2_t = veorq_u64(vld1q_u64(ptr.add(4)), vtag);
                let d3: uint64x2_t = veorq_u64(vld1q_u64(ptr.add(6)), vtag);
                let c0: uint64x2_t = vandq_u64(d0, vcgtq_u64(vlim, d0));
                let c1: uint64x2_t = vandq_u64(d1, vcgtq_u64(vlim, d1));
                let c2: uint64x2_t = vandq_u64(d2, vcgtq_u64(vlim, d2));
                let c3: uint64x2_t = vandq_u64(d3, vcgtq_u64(vlim, d3));
                vaddvq_u64(vaddq_u64(vaddq_u64(c0, c1), vaddq_u64(c2, c3)))
            }
        }
        #[cfg(all(target_arch = "x86_64", target_endian = "little"))]
        {
            let ptr: *const __m128i = lanes.as_ptr().cast::<__m128i>();
            unsafe {
                let vtag: __m128i = _mm_set1_epi64x(expected_tag as i64);
                let vmask: __m128i = _mm_set1_epi64x(BUCKET_COUNT_MASK as i64);
                let w0: __m128i = _mm_loadu_si128(ptr);
                let w1: __m128i = _mm_loadu_si128(ptr.add(1));
                let w2: __m128i = _mm_loadu_si128(ptr.add(2));
                let w3: __m128i = _mm_loadu_si128(ptr.add(3));
                let m0: __m128i =
                    Self::eq_u64x2_sse2(_mm_srli_epi64::<{ BUCKET_COUNT_BITS as i32 }>(w0), vtag);
                let m1: __m128i =
                    Self::eq_u64x2_sse2(_mm_srli_epi64::<{ BUCKET_COUNT_BITS as i32 }>(w1), vtag);
                let m2: __m128i =
                    Self::eq_u64x2_sse2(_mm_srli_epi64::<{ BUCKET_COUNT_BITS as i32 }>(w2), vtag);
                let m3: __m128i =
                    Self::eq_u64x2_sse2(_mm_srli_epi64::<{ BUCKET_COUNT_BITS as i32 }>(w3), vtag);
                let c0: __m128i = _mm_and_si128(_mm_and_si128(w0, vmask), m0);
                let c1: __m128i = _mm_and_si128(_mm_and_si128(w1, vmask), m1);
                let c2: __m128i = _mm_and_si128(_mm_and_si128(w2, vmask), m2);
                let c3: __m128i = _mm_and_si128(_mm_and_si128(w3, vmask), m3);
                let sum: __m128i = _mm_add_epi64(_mm_add_epi64(c0, c1), _mm_add_epi64(c2, c3));
                let lo: u64 = _mm_cvtsi128_si64(sum) as u64;
                let hi: u64 = _mm_cvtsi128_si64(_mm_srli_si128::<8>(sum)) as u64;
                lo + hi
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        #[cfg(not(all(target_arch = "x86_64", target_endian = "little")))]
        {
            let w0: u64 = lanes[0].load(Ordering::Relaxed);
            let w1: u64 = lanes[1].load(Ordering::Relaxed);
            let w2: u64 = lanes[2].load(Ordering::Relaxed);
            let w3: u64 = lanes[3].load(Ordering::Relaxed);
            let w4: u64 = lanes[4].load(Ordering::Relaxed);
            let w5: u64 = lanes[5].load(Ordering::Relaxed);
            let w6: u64 = lanes[6].load(Ordering::Relaxed);
            let w7: u64 = lanes[7].load(Ordering::Relaxed);
            let s0: u64 = ((w0 & BUCKET_COUNT_MASK)
                & u64::from((w0 >> BUCKET_COUNT_BITS) == expected_tag).wrapping_neg())
                + ((w1 & BUCKET_COUNT_MASK)
                    & u64::from((w1 >> BUCKET_COUNT_BITS) == expected_tag).wrapping_neg());
            let s1: u64 = ((w2 & BUCKET_COUNT_MASK)
                & u64::from((w2 >> BUCKET_COUNT_BITS) == expected_tag).wrapping_neg())
                + ((w3 & BUCKET_COUNT_MASK)
                    & u64::from((w3 >> BUCKET_COUNT_BITS) == expected_tag).wrapping_neg());
            let s2: u64 = ((w4 & BUCKET_COUNT_MASK)
                & u64::from((w4 >> BUCKET_COUNT_BITS) == expected_tag).wrapping_neg())
                + ((w5 & BUCKET_COUNT_MASK)
                    & u64::from((w5 >> BUCKET_COUNT_BITS) == expected_tag).wrapping_neg());
            let s3: u64 = ((w6 & BUCKET_COUNT_MASK)
                & u64::from((w6 >> BUCKET_COUNT_BITS) == expected_tag).wrapping_neg())
                + ((w7 & BUCKET_COUNT_MASK)
                    & u64::from((w7 >> BUCKET_COUNT_BITS) == expected_tag).wrapping_neg());
            (s0 + s1) + (s2 + s3)
        }
    }

    /// Sums active counts from one contiguous 16-slot atomic array at `(generation, cur_epoch)`.
    ///
    /// # Arguments
    ///
    /// - `&[AtomicU64; SLIDING_WINDOW_BUCKETS]` - Contiguous 16-slot atomic counter array.
    /// - `u32` - Active circuit breaker generation.
    /// - `u64` - Current bucket epoch.
    ///
    /// # Returns
    ///
    /// - `u64` - Sum of active counts matching `(generation, cur_epoch)`.
    #[inline(always)]
    fn sum_array_at_epoch(
        counters: &[AtomicU64; SLIDING_WINDOW_BUCKETS],
        generation: u32,
        cur_epoch: u64,
    ) -> u64 {
        let cur_slot: usize = (cur_epoch as usize) & SLIDING_WINDOW_MASK;
        let cur_cycle: u64 = (cur_epoch >> SLIDING_WINDOW_SHIFT) & BUCKET_CYCLE_MASK;
        let gen_shifted: u64 = ((generation as u64) & BUCKET_GEN_MASK) << BUCKET_CYCLE_BITS;
        let tag_cur: u64 = gen_shifted | cur_cycle;
        let prev_cycle: u64 = cur_cycle.wrapping_sub(1) & BUCKET_CYCLE_MASK;
        let tag_prev: u64 = gen_shifted | prev_cycle;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            let ptr: *const u64 = counters.as_ptr().cast::<u64>();
            unsafe {
                let vtag_cur: uint64x2_t = vdupq_n_u64(tag_cur << BUCKET_COUNT_BITS);
                let vlim_cur: uint64x2_t = vdupq_n_u64(BUCKET_COUNT_MASK + 1);
                let mut acc0: uint64x2_t = vdupq_n_u64(0);
                let mut acc1: uint64x2_t = vdupq_n_u64(0);
                let cur_full_pairs: usize = (cur_slot + 1) >> 1;
                let mut pair: usize = 0;
                while pair + 1 < cur_full_pairs {
                    let d0: uint64x2_t = veorq_u64(vld1q_u64(ptr.add(pair * 2)), vtag_cur);
                    let d1: uint64x2_t = veorq_u64(vld1q_u64(ptr.add(pair * 2 + 2)), vtag_cur);
                    acc0 = vaddq_u64(acc0, vandq_u64(d0, vcgtq_u64(vlim_cur, d0)));
                    acc1 = vaddq_u64(acc1, vandq_u64(d1, vcgtq_u64(vlim_cur, d1)));
                    pair += 2;
                }
                if pair < cur_full_pairs {
                    let d: uint64x2_t = veorq_u64(vld1q_u64(ptr.add(pair * 2)), vtag_cur);
                    acc0 = vaddq_u64(acc0, vandq_u64(d, vcgtq_u64(vlim_cur, d)));
                }
                let has_prev: bool = cur_epoch >= SLIDING_WINDOW_LAST_SLOT;
                let vtag_prev: uint64x2_t = vdupq_n_u64(tag_prev << BUCKET_COUNT_BITS);
                let mut prev_start: usize = cur_full_pairs;
                if (cur_slot & 1) == 0 {
                    let vlim_hi: uint64x2_t =
                        vdupq_n_u64(if has_prev { BUCKET_COUNT_MASK + 1 } else { 0 });
                    let vtag_split: uint64x2_t =
                        vcombine_u64(vget_low_u64(vtag_cur), vget_low_u64(vtag_prev));
                    let vlim_split: uint64x2_t =
                        vcombine_u64(vget_low_u64(vlim_cur), vget_low_u64(vlim_hi));
                    let d: uint64x2_t = veorq_u64(vld1q_u64(ptr.add(cur_slot)), vtag_split);
                    acc1 = vaddq_u64(acc1, vandq_u64(d, vcgtq_u64(vlim_split, d)));
                    prev_start += 1;
                }
                if has_prev {
                    let mut p: usize = prev_start;
                    while p + 1 < 8 {
                        let d0: uint64x2_t = veorq_u64(vld1q_u64(ptr.add(p * 2)), vtag_prev);
                        let d1: uint64x2_t = veorq_u64(vld1q_u64(ptr.add(p * 2 + 2)), vtag_prev);
                        acc0 = vaddq_u64(acc0, vandq_u64(d0, vcgtq_u64(vlim_cur, d0)));
                        acc1 = vaddq_u64(acc1, vandq_u64(d1, vcgtq_u64(vlim_cur, d1)));
                        p += 2;
                    }
                    if p < 8 {
                        let d: uint64x2_t = veorq_u64(vld1q_u64(ptr.add(p * 2)), vtag_prev);
                        acc0 = vaddq_u64(acc0, vandq_u64(d, vcgtq_u64(vlim_cur, d)));
                    }
                }
                vaddvq_u64(vaddq_u64(acc0, acc1))
            }
        }
        #[cfg(all(target_arch = "x86_64", target_endian = "little"))]
        {
            let has_prev: bool = cur_epoch >= SLIDING_WINDOW_LAST_SLOT;
            let eff_prev: u64 = if has_prev { tag_prev } else { u64::MAX };
            let ptr: *const __m128i = counters.as_ptr().cast::<__m128i>();
            unsafe {
                let vtag_cur: __m128i = _mm_set1_epi64x(tag_cur as i64);
                let vtag_prev: __m128i = _mm_set1_epi64x(eff_prev as i64);
                let vmask: __m128i = _mm_set1_epi64x(BUCKET_COUNT_MASK as i64);
                let mut acc0: __m128i = _mm_set1_epi64x(0);
                let mut acc1: __m128i = _mm_set1_epi64x(0);
                let cur_full_pairs: usize = (cur_slot + 1) >> 1;
                let mut pair: usize = 0;
                while pair + 1 < cur_full_pairs {
                    let w0: __m128i = _mm_loadu_si128(ptr.add(pair));
                    let w1: __m128i = _mm_loadu_si128(ptr.add(pair + 1));
                    let m0: __m128i = Self::eq_u64x2_sse2(
                        _mm_srli_epi64::<{ BUCKET_COUNT_BITS as i32 }>(w0),
                        vtag_cur,
                    );
                    let m1: __m128i = Self::eq_u64x2_sse2(
                        _mm_srli_epi64::<{ BUCKET_COUNT_BITS as i32 }>(w1),
                        vtag_cur,
                    );
                    acc0 = _mm_add_epi64(acc0, _mm_and_si128(_mm_and_si128(w0, vmask), m0));
                    acc1 = _mm_add_epi64(acc1, _mm_and_si128(_mm_and_si128(w1, vmask), m1));
                    pair += 2;
                }
                if pair < cur_full_pairs {
                    let w: __m128i = _mm_loadu_si128(ptr.add(pair));
                    let m: __m128i = Self::eq_u64x2_sse2(
                        _mm_srli_epi64::<{ BUCKET_COUNT_BITS as i32 }>(w),
                        vtag_cur,
                    );
                    acc0 = _mm_add_epi64(acc0, _mm_and_si128(_mm_and_si128(w, vmask), m));
                }
                let mut prev_start: usize = cur_full_pairs;
                if (cur_slot & 1) == 0 {
                    let vtag_split: __m128i = _mm_set_epi64x(eff_prev as i64, tag_cur as i64);
                    let w: __m128i = _mm_loadu_si128(ptr.add(cur_full_pairs));
                    let m: __m128i = Self::eq_u64x2_sse2(
                        _mm_srli_epi64::<{ BUCKET_COUNT_BITS as i32 }>(w),
                        vtag_split,
                    );
                    acc1 = _mm_add_epi64(acc1, _mm_and_si128(_mm_and_si128(w, vmask), m));
                    prev_start += 1;
                }
                if has_prev {
                    let mut p: usize = prev_start;
                    while p + 1 < 8 {
                        let w0: __m128i = _mm_loadu_si128(ptr.add(p));
                        let w1: __m128i = _mm_loadu_si128(ptr.add(p + 1));
                        let m0: __m128i = Self::eq_u64x2_sse2(
                            _mm_srli_epi64::<{ BUCKET_COUNT_BITS as i32 }>(w0),
                            vtag_prev,
                        );
                        let m1: __m128i = Self::eq_u64x2_sse2(
                            _mm_srli_epi64::<{ BUCKET_COUNT_BITS as i32 }>(w1),
                            vtag_prev,
                        );
                        acc0 = _mm_add_epi64(acc0, _mm_and_si128(_mm_and_si128(w0, vmask), m0));
                        acc1 = _mm_add_epi64(acc1, _mm_and_si128(_mm_and_si128(w1, vmask), m1));
                        p += 2;
                    }
                    if p < 8 {
                        let w: __m128i = _mm_loadu_si128(ptr.add(p));
                        let m: __m128i = Self::eq_u64x2_sse2(
                            _mm_srli_epi64::<{ BUCKET_COUNT_BITS as i32 }>(w),
                            vtag_prev,
                        );
                        acc0 = _mm_add_epi64(acc0, _mm_and_si128(_mm_and_si128(w, vmask), m));
                    }
                }
                let sum: __m128i = _mm_add_epi64(acc0, acc1);
                let lo: u64 = _mm_cvtsi128_si64(sum) as u64;
                let hi: u64 = _mm_cvtsi128_si64(_mm_srli_si128::<8>(sum)) as u64;
                lo + hi
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        #[cfg(not(all(target_arch = "x86_64", target_endian = "little")))]
        {
            if cur_epoch < SLIDING_WINDOW_LAST_SLOT {
                let mut total: u64 = 0;
                let mut idx: usize = 0;
                while idx <= cur_slot {
                    let word: u64 = counters[idx].load(Ordering::Relaxed);
                    let mask: u64 =
                        u64::from((word >> BUCKET_COUNT_BITS) == tag_cur).wrapping_neg();
                    total += (word & BUCKET_COUNT_MASK) & mask;
                    idx += 1;
                }
                return total;
            }
            let mut total: u64 = 0;
            let mut idx: usize = 0;
            while idx <= cur_slot {
                let word: u64 = unsafe { counters.get_unchecked(idx) }.load(Ordering::Relaxed);
                let mask: u64 = u64::from((word >> BUCKET_COUNT_BITS) == tag_cur).wrapping_neg();
                total += (word & BUCKET_COUNT_MASK) & mask;
                idx += 1;
            }
            while idx < SLIDING_WINDOW_BUCKETS {
                let word: u64 = unsafe { counters.get_unchecked(idx) }.load(Ordering::Relaxed);
                let mask: u64 = u64::from((word >> BUCKET_COUNT_BITS) == tag_prev).wrapping_neg();
                total += (word & BUCKET_COUNT_MASK) & mask;
                idx += 1;
            }
            total
        }
    }

    /// Sums active counts across owner buckets for `(cur_slot, tag_cur, tag_prev, limit)`.
    ///
    /// # Arguments
    ///
    /// - `&[[AtomicU64; OWNER_ILP_LANES]; SLIDING_WINDOW_BUCKETS]` - Owner bucket matrix.
    /// - `bool` - Whether multiple ILP lanes have been written.
    /// - `(usize, usize)` - Tuple of `(cur_slot, limit)`.
    /// - `(u64, u64)` - Tuple of `(tag_cur, tag_prev)`.
    ///
    /// # Returns
    ///
    /// - `u64` - Sum of active counts across `0..limit`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn sum_owner_buckets(
        owner_buckets: &[[AtomicU64; OWNER_ILP_LANES]; SLIDING_WINDOW_BUCKETS],
        multi_lane: bool,
        bounds: (usize, usize),
        tags: (u64, u64),
    ) -> u64 {
        let (cur_slot, limit): (usize, usize) = bounds;
        let (tag_cur, tag_prev): (u64, u64) = tags;
        let cur_end: usize = cur_slot + 1;
        let mut idx: usize = 0;
        if !multi_lane {
            let shifted_cur: u64 = tag_cur << BUCKET_COUNT_BITS;
            let mut total0: u64 = 0;
            let mut total1: u64 = 0;
            while idx + 1 < cur_end {
                let d0: u64 = unsafe {
                    owner_buckets
                        .get_unchecked(idx)
                        .get_unchecked(0)
                        .load(Ordering::Relaxed)
                } ^ shifted_cur;
                let d1: u64 = unsafe {
                    owner_buckets
                        .get_unchecked(idx + 1)
                        .get_unchecked(0)
                        .load(Ordering::Relaxed)
                } ^ shifted_cur;
                total0 += d0 & u64::from(d0 <= BUCKET_COUNT_MASK).wrapping_neg();
                total1 += d1 & u64::from(d1 <= BUCKET_COUNT_MASK).wrapping_neg();
                idx += 2;
            }
            if idx < cur_end {
                let d: u64 = unsafe {
                    owner_buckets
                        .get_unchecked(idx)
                        .get_unchecked(0)
                        .load(Ordering::Relaxed)
                } ^ shifted_cur;
                total0 += d & u64::from(d <= BUCKET_COUNT_MASK).wrapping_neg();
                idx += 1;
            }
            if idx < limit {
                let shifted_prev: u64 = tag_prev << BUCKET_COUNT_BITS;
                while idx + 1 < limit {
                    let d0: u64 = unsafe {
                        owner_buckets
                            .get_unchecked(idx)
                            .get_unchecked(0)
                            .load(Ordering::Relaxed)
                    } ^ shifted_prev;
                    let d1: u64 = unsafe {
                        owner_buckets
                            .get_unchecked(idx + 1)
                            .get_unchecked(0)
                            .load(Ordering::Relaxed)
                    } ^ shifted_prev;
                    total0 += d0 & u64::from(d0 <= BUCKET_COUNT_MASK).wrapping_neg();
                    total1 += d1 & u64::from(d1 <= BUCKET_COUNT_MASK).wrapping_neg();
                    idx += 2;
                }
                if idx < limit {
                    let d: u64 = unsafe {
                        owner_buckets
                            .get_unchecked(idx)
                            .get_unchecked(0)
                            .load(Ordering::Relaxed)
                    } ^ shifted_prev;
                    total0 += d & u64::from(d <= BUCKET_COUNT_MASK).wrapping_neg();
                }
            }
            return total0 + total1;
        }
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            unsafe {
                let vtag_cur: uint64x2_t = vdupq_n_u64(tag_cur << BUCKET_COUNT_BITS);
                let vlim: uint64x2_t = vdupq_n_u64(BUCKET_COUNT_MASK + 1);
                let mut acc0: uint64x2_t = vdupq_n_u64(0);
                let mut acc1: uint64x2_t = vdupq_n_u64(0);
                let mut acc2: uint64x2_t = vdupq_n_u64(0);
                let mut acc3: uint64x2_t = vdupq_n_u64(0);
                while idx < cur_end {
                    let ptr: *const u64 = owner_buckets.get_unchecked(idx).as_ptr().cast::<u64>();
                    let d0: uint64x2_t = veorq_u64(vld1q_u64(ptr), vtag_cur);
                    let d1: uint64x2_t = veorq_u64(vld1q_u64(ptr.add(2)), vtag_cur);
                    let d2: uint64x2_t = veorq_u64(vld1q_u64(ptr.add(4)), vtag_cur);
                    let d3: uint64x2_t = veorq_u64(vld1q_u64(ptr.add(6)), vtag_cur);
                    acc0 = vaddq_u64(acc0, vandq_u64(d0, vcgtq_u64(vlim, d0)));
                    acc1 = vaddq_u64(acc1, vandq_u64(d1, vcgtq_u64(vlim, d1)));
                    acc2 = vaddq_u64(acc2, vandq_u64(d2, vcgtq_u64(vlim, d2)));
                    acc3 = vaddq_u64(acc3, vandq_u64(d3, vcgtq_u64(vlim, d3)));
                    idx += 1;
                }
                if idx < limit {
                    let vtag_prev: uint64x2_t = vdupq_n_u64(tag_prev << BUCKET_COUNT_BITS);
                    while idx < limit {
                        let ptr: *const u64 =
                            owner_buckets.get_unchecked(idx).as_ptr().cast::<u64>();
                        let d0: uint64x2_t = veorq_u64(vld1q_u64(ptr), vtag_prev);
                        let d1: uint64x2_t = veorq_u64(vld1q_u64(ptr.add(2)), vtag_prev);
                        let d2: uint64x2_t = veorq_u64(vld1q_u64(ptr.add(4)), vtag_prev);
                        let d3: uint64x2_t = veorq_u64(vld1q_u64(ptr.add(6)), vtag_prev);
                        acc0 = vaddq_u64(acc0, vandq_u64(d0, vcgtq_u64(vlim, d0)));
                        acc1 = vaddq_u64(acc1, vandq_u64(d1, vcgtq_u64(vlim, d1)));
                        acc2 = vaddq_u64(acc2, vandq_u64(d2, vcgtq_u64(vlim, d2)));
                        acc3 = vaddq_u64(acc3, vandq_u64(d3, vcgtq_u64(vlim, d3)));
                        idx += 1;
                    }
                }
                vaddvq_u64(vaddq_u64(vaddq_u64(acc0, acc1), vaddq_u64(acc2, acc3)))
            }
        }
        #[cfg(all(target_arch = "x86_64", target_endian = "little"))]
        {
            unsafe {
                let vtag_cur: __m128i = _mm_set1_epi64x(tag_cur as i64);
                let vmask: __m128i = _mm_set1_epi64x(BUCKET_COUNT_MASK as i64);
                let mut acc0: __m128i = _mm_setzero_si128();
                let mut acc1: __m128i = _mm_setzero_si128();
                let mut acc2: __m128i = _mm_setzero_si128();
                let mut acc3: __m128i = _mm_setzero_si128();
                while idx < cur_end {
                    let ptr: *const __m128i =
                        owner_buckets.get_unchecked(idx).as_ptr().cast::<__m128i>();
                    let w0: __m128i = _mm_loadu_si128(ptr);
                    let w1: __m128i = _mm_loadu_si128(ptr.add(1));
                    let w2: __m128i = _mm_loadu_si128(ptr.add(2));
                    let w3: __m128i = _mm_loadu_si128(ptr.add(3));
                    let m0: __m128i = Self::eq_u64x2_sse2(
                        _mm_srli_epi64::<{ BUCKET_COUNT_BITS as i32 }>(w0),
                        vtag_cur,
                    );
                    let m1: __m128i = Self::eq_u64x2_sse2(
                        _mm_srli_epi64::<{ BUCKET_COUNT_BITS as i32 }>(w1),
                        vtag_cur,
                    );
                    let m2: __m128i = Self::eq_u64x2_sse2(
                        _mm_srli_epi64::<{ BUCKET_COUNT_BITS as i32 }>(w2),
                        vtag_cur,
                    );
                    let m3: __m128i = Self::eq_u64x2_sse2(
                        _mm_srli_epi64::<{ BUCKET_COUNT_BITS as i32 }>(w3),
                        vtag_cur,
                    );
                    acc0 = _mm_add_epi64(acc0, _mm_and_si128(_mm_and_si128(w0, vmask), m0));
                    acc1 = _mm_add_epi64(acc1, _mm_and_si128(_mm_and_si128(w1, vmask), m1));
                    acc2 = _mm_add_epi64(acc2, _mm_and_si128(_mm_and_si128(w2, vmask), m2));
                    acc3 = _mm_add_epi64(acc3, _mm_and_si128(_mm_and_si128(w3, vmask), m3));
                    idx += 1;
                }
                if idx < limit {
                    let vtag_prev: __m128i = _mm_set1_epi64x(tag_prev as i64);
                    while idx < limit {
                        let ptr: *const __m128i =
                            owner_buckets.get_unchecked(idx).as_ptr().cast::<__m128i>();
                        let w0: __m128i = _mm_loadu_si128(ptr);
                        let w1: __m128i = _mm_loadu_si128(ptr.add(1));
                        let w2: __m128i = _mm_loadu_si128(ptr.add(2));
                        let w3: __m128i = _mm_loadu_si128(ptr.add(3));
                        let m0: __m128i = Self::eq_u64x2_sse2(
                            _mm_srli_epi64::<{ BUCKET_COUNT_BITS as i32 }>(w0),
                            vtag_prev,
                        );
                        let m1: __m128i = Self::eq_u64x2_sse2(
                            _mm_srli_epi64::<{ BUCKET_COUNT_BITS as i32 }>(w1),
                            vtag_prev,
                        );
                        let m2: __m128i = Self::eq_u64x2_sse2(
                            _mm_srli_epi64::<{ BUCKET_COUNT_BITS as i32 }>(w2),
                            vtag_prev,
                        );
                        let m3: __m128i = Self::eq_u64x2_sse2(
                            _mm_srli_epi64::<{ BUCKET_COUNT_BITS as i32 }>(w3),
                            vtag_prev,
                        );
                        acc0 = _mm_add_epi64(acc0, _mm_and_si128(_mm_and_si128(w0, vmask), m0));
                        acc1 = _mm_add_epi64(acc1, _mm_and_si128(_mm_and_si128(w1, vmask), m1));
                        acc2 = _mm_add_epi64(acc2, _mm_and_si128(_mm_and_si128(w2, vmask), m2));
                        acc3 = _mm_add_epi64(acc3, _mm_and_si128(_mm_and_si128(w3, vmask), m3));
                        idx += 1;
                    }
                }
                let sum: __m128i =
                    _mm_add_epi64(_mm_add_epi64(acc0, acc1), _mm_add_epi64(acc2, acc3));
                let lo: u64 = _mm_cvtsi128_si64(sum) as u64;
                let hi: u64 = _mm_cvtsi128_si64(_mm_srli_si128::<8>(sum)) as u64;
                lo + hi
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        #[cfg(not(all(target_arch = "x86_64", target_endian = "little")))]
        {
            let mut total: u64 = 0;
            while idx < cur_end {
                let lanes: &[AtomicU64; OWNER_ILP_LANES] =
                    unsafe { owner_buckets.get_unchecked(idx) };
                total += Self::sum_owner_lanes(lanes, tag_cur);
                idx += 1;
            }
            while idx < limit {
                let lanes: &[AtomicU64; OWNER_ILP_LANES] =
                    unsafe { owner_buckets.get_unchecked(idx) };
                total += Self::sum_owner_lanes(lanes, tag_prev);
                idx += 1;
            }
            total
        }
    }

    /// Sums active successes across all owner and shared stripes at `(generation, cur_epoch)`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Active circuit breaker generation.
    /// - `u64` - Current bucket epoch.
    ///
    /// # Returns
    ///
    /// - `u64` - Total window successes.
    #[inline(always)]
    pub(crate) fn sum_successes_at_epoch(&self, generation: u32, cur_epoch: u64) -> u64 {
        let mut total: u64 = 0;
        let flags: u32 = self.get_window_flags().load(Ordering::Relaxed);
        if (flags & FLAG_OWNER_SUCCESSES) != 0 {
            if self.get_owner_tid().load(Ordering::Relaxed) != Self::current_thread_token() {
                fence(Ordering::Acquire);
            }
            let cur_slot: usize = (cur_epoch as usize) & SLIDING_WINDOW_MASK;
            let cur_cycle: u64 = (cur_epoch >> SLIDING_WINDOW_SHIFT) & BUCKET_CYCLE_MASK;
            let gen_shifted: u64 = ((generation as u64) & BUCKET_GEN_MASK) << BUCKET_CYCLE_BITS;
            let tag_cur: u64 = gen_shifted | cur_cycle;
            let prev_cycle: u64 = cur_cycle.wrapping_sub(1) & BUCKET_CYCLE_MASK;
            let tag_prev: u64 = gen_shifted | prev_cycle;
            let limit: usize = if cur_epoch < SLIDING_WINDOW_LAST_SLOT {
                cur_slot + 1
            } else {
                SLIDING_WINDOW_BUCKETS
            };
            total += Self::sum_owner_buckets(
                self.get_owner_successes(),
                (flags & FLAG_OWNER_SUCCESSES_MULTI_LANE) != 0,
                (cur_slot, limit),
                (tag_cur, tag_prev),
            );
        }
        let mut active_mask: u32 = self.get_active_stripes().load(Ordering::Relaxed);
        if active_mask != 0 {
            fence(Ordering::Acquire);
            while active_mask != 0 {
                let stripe_idx: usize = active_mask.trailing_zeros() as usize;
                active_mask &= active_mask - 1;
                total += Self::sum_array_at_epoch(
                    unsafe { self.get_successes().get_unchecked(stripe_idx).get_value() },
                    generation,
                    cur_epoch,
                );
            }
        }
        total
    }

    /// Sums active failures across owner and shared 16-bucket ring arrays at `(generation, cur_epoch)`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Active circuit breaker generation.
    /// - `u64` - Current bucket epoch.
    ///
    /// # Returns
    ///
    /// - `u64` - Total window failures.
    #[inline(always)]
    pub(crate) fn sum_failures_at_epoch(&self, generation: u32, cur_epoch: u64) -> u64 {
        let mut total: u64 = 0;
        let flags: u32 = self.get_window_flags().load(Ordering::Relaxed);
        if (flags & FLAG_OWNER_FAILURES) != 0 {
            let cur_slot: usize = (cur_epoch as usize) & SLIDING_WINDOW_MASK;
            let cur_cycle: u64 = (cur_epoch >> SLIDING_WINDOW_SHIFT) & BUCKET_CYCLE_MASK;
            let gen_shifted: u64 = ((generation as u64) & BUCKET_GEN_MASK) << BUCKET_CYCLE_BITS;
            let tag_cur: u64 = gen_shifted | cur_cycle;
            let prev_cycle: u64 = cur_cycle.wrapping_sub(1) & BUCKET_CYCLE_MASK;
            let tag_prev: u64 = gen_shifted | prev_cycle;
            let limit: usize = if cur_epoch < SLIDING_WINDOW_LAST_SLOT {
                cur_slot + 1
            } else {
                SLIDING_WINDOW_BUCKETS
            };
            total += Self::sum_owner_buckets(
                self.get_owner_failures(),
                (flags & FLAG_OWNER_FAILURES_MULTI_LANE) != 0,
                (cur_slot, limit),
                (tag_cur, tag_prev),
            );
        }
        if (flags & FLAG_SHARED_FAILURES) != 0 {
            fence(Ordering::Acquire);
            total += Self::sum_array_at_epoch(self.get_failures(), generation, cur_epoch);
        }
        total
    }

    /// Sums active epoch-0 `(successes, failures, consecutive_failures)` from slot 0 with a single `window_flags` load.
    ///
    /// # Arguments
    ///
    /// - `u32` - Active circuit breaker generation.
    ///
    /// # Returns
    ///
    /// - `(u64, u64, u16)` - Tuple of `(window_successes, window_failures, consecutive_failures)`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn sum_epoch0_with_consec(&self, generation: u32) -> (u64, u64, u16) {
        let flags: u32 = self.get_window_flags().load(Ordering::Relaxed);
        let tag_cur: u64 = ((generation as u64) & BUCKET_GEN_MASK) << BUCKET_CYCLE_BITS;
        let mut successes: u64 = 0;
        if (flags & FLAG_OWNER_SUCCESSES) != 0 {
            if self.get_owner_tid().load(Ordering::Relaxed) != Self::current_thread_token() {
                fence(Ordering::Acquire);
            }
            let lanes: &[AtomicU64; OWNER_ILP_LANES] =
                unsafe { self.get_owner_successes().get_unchecked(0) };
            if (flags & FLAG_OWNER_SUCCESSES_MULTI_LANE) == 0 {
                let w0: u64 = lanes[0].load(Ordering::Relaxed);
                successes = (w0 & BUCKET_COUNT_MASK)
                    & u64::from((w0 >> BUCKET_COUNT_BITS) == tag_cur).wrapping_neg();
            } else {
                successes = Self::sum_owner_lanes(lanes, tag_cur);
            }
        }
        let mut active_mask: u32 = self.get_active_stripes().load(Ordering::Relaxed);
        if active_mask != 0 {
            fence(Ordering::Acquire);
            while active_mask != 0 {
                let stripe_idx: usize = active_mask.trailing_zeros() as usize;
                active_mask &= active_mask - 1;
                let w: u64 = unsafe {
                    self.get_successes()
                        .get_unchecked(stripe_idx)
                        .get_value()
                        .get_unchecked(0)
                        .load(Ordering::Relaxed)
                };
                successes += (w & BUCKET_COUNT_MASK)
                    & u64::from((w >> BUCKET_COUNT_BITS) == tag_cur).wrapping_neg();
            }
        }
        let (failures, consec): (u64, u16) =
            if (flags & (FLAG_OWNER_FAILURES | FLAG_SHARED_FAILURES)) == 0 {
                (0, 0)
            } else {
                let owner_failures: u64 = if (flags & FLAG_OWNER_FAILURES) != 0 {
                    let lanes: &[AtomicU64; OWNER_ILP_LANES] =
                        unsafe { self.get_owner_failures().get_unchecked(0) };
                    if (flags & FLAG_OWNER_FAILURES_MULTI_LANE) == 0 {
                        let w0: u64 = lanes[0].load(Ordering::Relaxed);
                        (w0 & BUCKET_COUNT_MASK)
                            & u64::from((w0 >> BUCKET_COUNT_BITS) == tag_cur).wrapping_neg()
                    } else {
                        Self::sum_owner_lanes(lanes, tag_cur)
                    }
                } else {
                    0
                };
                let shared_failures: u64 = if (flags & FLAG_SHARED_FAILURES) != 0 {
                    fence(Ordering::Acquire);
                    let w: u64 =
                        unsafe { self.get_failures().get_unchecked(0).load(Ordering::Relaxed) };
                    (w & BUCKET_COUNT_MASK)
                        & u64::from((w >> BUCKET_COUNT_BITS) == tag_cur).wrapping_neg()
                } else {
                    0
                };
                let consec_mask: u32 =
                    FLAG_ANY_SUCCESS + FLAG_OWNER_CONSEC_ACTIVE + FLAG_SHARED_FAILURES;
                let c: u16 = if (flags & consec_mask) == 0 {
                    owner_failures.min(u64::from(u16::MAX)) as u16
                } else {
                    self.load_closed_consecutive(generation)
                };
                (owner_failures + shared_failures, c)
            };
        (successes, failures, consec)
    }

    /// Sums active `(successes, failures, consecutive_failures)` across the 16 ring buckets with one `window_flags` load.
    ///
    /// # Arguments
    ///
    /// - `u32` - Active circuit breaker generation.
    /// - `u64` - Current bucket epoch.
    ///
    /// # Returns
    ///
    /// - `(u64, u64, u16)` - Tuple of `(window_successes, window_failures, consecutive_failures)`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn sum_at_epoch_with_consec(
        &self,
        generation: u32,
        cur_epoch: u64,
    ) -> (u64, u64, u16) {
        let flags: u32 = self.get_window_flags().load(Ordering::Relaxed);
        let cur_slot: usize = (cur_epoch as usize) & SLIDING_WINDOW_MASK;
        let cur_cycle: u64 = (cur_epoch >> SLIDING_WINDOW_SHIFT) & BUCKET_CYCLE_MASK;
        let gen_shifted: u64 = ((generation as u64) & BUCKET_GEN_MASK) << BUCKET_CYCLE_BITS;
        let tag_cur: u64 = gen_shifted | cur_cycle;
        let prev_cycle: u64 = cur_cycle.wrapping_sub(1) & BUCKET_CYCLE_MASK;
        let tag_prev: u64 = gen_shifted | prev_cycle;
        let limit: usize = if cur_epoch < SLIDING_WINDOW_LAST_SLOT {
            cur_slot + 1
        } else {
            SLIDING_WINDOW_BUCKETS
        };
        if (flags & (FLAG_OWNER_SUCCESSES | FLAG_OWNER_FAILURES)) != 0
            && self.get_owner_tid().load(Ordering::Relaxed) != Self::current_thread_token()
        {
            fence(Ordering::Acquire);
        }
        let mut successes: u64 = if (flags & FLAG_OWNER_SUCCESSES) != 0 {
            Self::sum_owner_buckets(
                self.get_owner_successes(),
                (flags & FLAG_OWNER_SUCCESSES_MULTI_LANE) != 0,
                (cur_slot, limit),
                (tag_cur, tag_prev),
            )
        } else {
            0
        };
        let mut active_mask: u32 = self.get_active_stripes().load(Ordering::Relaxed);
        if active_mask != 0 {
            fence(Ordering::Acquire);
            while active_mask != 0 {
                let stripe_idx: usize = active_mask.trailing_zeros() as usize;
                active_mask &= active_mask - 1;
                successes += Self::sum_array_at_epoch(
                    unsafe { self.get_successes().get_unchecked(stripe_idx).get_value() },
                    generation,
                    cur_epoch,
                );
            }
        }
        let (failures, consec): (u64, u16) =
            if (flags & (FLAG_OWNER_FAILURES | FLAG_SHARED_FAILURES)) == 0 {
                (0, 0)
            } else {
                let owner_failures: u64 = if (flags & FLAG_OWNER_FAILURES) != 0 {
                    Self::sum_owner_buckets(
                        self.get_owner_failures(),
                        (flags & FLAG_OWNER_FAILURES_MULTI_LANE) != 0,
                        (cur_slot, limit),
                        (tag_cur, tag_prev),
                    )
                } else {
                    0
                };
                let shared_failures: u64 = if (flags & FLAG_SHARED_FAILURES) != 0 {
                    fence(Ordering::Acquire);
                    Self::sum_array_at_epoch(self.get_failures(), generation, cur_epoch)
                } else {
                    0
                };
                let consec_mask: u32 =
                    FLAG_ANY_SUCCESS + FLAG_OWNER_CONSEC_ACTIVE + FLAG_SHARED_FAILURES;
                let c: u16 =
                    if (flags & consec_mask) == 0 && cur_epoch < (SLIDING_WINDOW_BUCKETS as u64) {
                        owner_failures.min(u64::from(u16::MAX)) as u16
                    } else {
                        self.load_closed_consecutive(generation)
                    };
                (owner_failures + shared_failures, c)
            };
        (successes, failures, consec)
    }

    /// Sums active `(successes, failures)` across the 16 ring buckets at `(generation, cur_epoch)`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Active circuit breaker generation.
    /// - `u64` - Current bucket epoch.
    ///
    /// # Returns
    ///
    /// - `(u64, u64)` - Tuple of `(window_successes, window_failures)`.
    #[inline(always)]
    pub(crate) fn sum_at_epoch(&self, generation: u32, cur_epoch: u64) -> (u64, u64) {
        let flags: u32 = self.get_window_flags().load(Ordering::Relaxed);
        let cur_slot: usize = (cur_epoch as usize) & SLIDING_WINDOW_MASK;
        let cur_cycle: u64 = (cur_epoch >> SLIDING_WINDOW_SHIFT) & BUCKET_CYCLE_MASK;
        let gen_shifted: u64 = ((generation as u64) & BUCKET_GEN_MASK) << BUCKET_CYCLE_BITS;
        let tag_cur: u64 = gen_shifted | cur_cycle;
        let prev_cycle: u64 = cur_cycle.wrapping_sub(1) & BUCKET_CYCLE_MASK;
        let tag_prev: u64 = gen_shifted | prev_cycle;
        let limit: usize = if cur_epoch < SLIDING_WINDOW_LAST_SLOT {
            cur_slot + 1
        } else {
            SLIDING_WINDOW_BUCKETS
        };
        if (flags & (FLAG_OWNER_SUCCESSES | FLAG_OWNER_FAILURES)) != 0
            && self.get_owner_tid().load(Ordering::Relaxed) != Self::current_thread_token()
        {
            fence(Ordering::Acquire);
        }
        let mut successes: u64 = if (flags & FLAG_OWNER_SUCCESSES) != 0 {
            Self::sum_owner_buckets(
                self.get_owner_successes(),
                (flags & FLAG_OWNER_SUCCESSES_MULTI_LANE) != 0,
                (cur_slot, limit),
                (tag_cur, tag_prev),
            )
        } else {
            0
        };
        let mut active_mask: u32 = self.get_active_stripes().load(Ordering::Relaxed);
        if active_mask != 0 {
            fence(Ordering::Acquire);
            while active_mask != 0 {
                let stripe_idx: usize = active_mask.trailing_zeros() as usize;
                active_mask &= active_mask - 1;
                successes += Self::sum_array_at_epoch(
                    unsafe { self.get_successes().get_unchecked(stripe_idx).get_value() },
                    generation,
                    cur_epoch,
                );
            }
        }
        let mut failures: u64 = if (flags & FLAG_OWNER_FAILURES) != 0 {
            Self::sum_owner_buckets(
                self.get_owner_failures(),
                (flags & FLAG_OWNER_FAILURES_MULTI_LANE) != 0,
                (cur_slot, limit),
                (tag_cur, tag_prev),
            )
        } else {
            0
        };
        if (flags & FLAG_SHARED_FAILURES) != 0 {
            fence(Ordering::Acquire);
            failures += Self::sum_array_at_epoch(self.get_failures(), generation, cur_epoch);
        }
        (successes, failures)
    }

    /// Handles cold tag transitions or saturation when incrementing a packed bucket word.
    ///
    /// # Arguments
    ///
    /// - `u64` - Current observed atomic word.
    /// - `u64` - Active 10-bit generation tag.
    /// - `u64` - Active 28-bit ring cycle.
    /// - `u64` - Shifted `(gen | cycle) << BUCKET_COUNT_BITS` target tag.
    ///
    /// # Returns
    ///
    /// - `Option<u64>` - Next packed word to store or CAS, or `None` when saturated or stale.
    #[cold]
    #[inline(never)]
    fn next_word_slow(
        current: u64,
        cur_gen: u64,
        cur_cycle: u64,
        cur_shifted_tag: u64,
    ) -> Option<u64> {
        let stored_tag: u64 = current >> BUCKET_COUNT_BITS;
        let stored_gen: u64 = stored_tag >> BUCKET_CYCLE_BITS;
        if stored_gen == cur_gen {
            let stored_cycle: u64 = stored_tag & BUCKET_CYCLE_MASK;
            let cycle_diff: u64 = cur_cycle.wrapping_sub(stored_cycle) & BUCKET_CYCLE_MASK;
            if cycle_diff.wrapping_sub(1) >= BUCKET_CYCLE_HALF - 1 {
                return None;
            }
        } else if current != 0 {
            let gen_diff: u64 = cur_gen.wrapping_sub(stored_gen) & BUCKET_GEN_MASK;
            if gen_diff >= BUCKET_GEN_HALF {
                return None;
            }
        }
        Some(cur_shifted_tag | 1)
    }

    /// Increments an owner-exclusive tagged bucket counter with one relaxed load and store.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Target owner-exclusive packed atomic counter.
    /// - `u32` - Active generation.
    /// - `u64` - Wrapped 28-bit ring cycle.
    #[inline(always)]
    fn increment_owner_counter(atomic: &AtomicU64, generation: u32, cur_cycle: u64) {
        let cur_shifted_tag: u64 = ((generation as u64) << 54) | (cur_cycle << BUCKET_COUNT_BITS);
        let prev: u64 = atomic.load(Ordering::Relaxed);
        if (prev ^ cur_shifted_tag) < BUCKET_COUNT_SAFE_MAX {
            atomic.store(prev.wrapping_add(1), Ordering::Relaxed);
            return;
        }
        Self::increment_owner_fixup(
            atomic,
            prev,
            (generation as u64) & BUCKET_GEN_MASK,
            cur_cycle,
            cur_shifted_tag,
        );
    }

    /// Cold fixup handling owner-lane tag rollovers, stale rewinds, and saturation.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Target owner-exclusive packed atomic counter.
    /// - `u64` - Observed packed word prior to update.
    /// - `u64` - Active 10-bit generation tag.
    /// - `u64` - Active 28-bit ring cycle.
    /// - `u64` - Shifted `(gen | cycle) << BUCKET_COUNT_BITS` target tag.
    #[cold]
    #[inline(never)]
    fn increment_owner_fixup(
        atomic: &AtomicU64,
        prev: u64,
        cur_gen: u64,
        cur_cycle: u64,
        cur_shifted_tag: u64,
    ) {
        if let Some(next_word) = Self::next_word_slow(prev, cur_gen, cur_cycle, cur_shifted_tag) {
            atomic.store(next_word, Ordering::Relaxed);
        }
    }

    /// Atomically increments a single tagged bucket counter in one `fetch_add` on the hot path.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Target packed atomic counter.
    /// - `u32` - Active generation.
    /// - `u64` - Wrapped 28-bit ring cycle.
    #[inline(always)]
    pub(crate) fn increment_counter(atomic: &AtomicU64, generation: u32, cur_cycle: u64) {
        let cur_shifted_tag: u64 = ((generation as u64) << 54) | (cur_cycle << BUCKET_COUNT_BITS);
        let prev: u64 = atomic.fetch_add(1, Ordering::Relaxed);
        if (prev ^ cur_shifted_tag) < BUCKET_COUNT_SAFE_MAX {
            return;
        }
        Self::increment_counter_fixup(
            atomic,
            prev,
            (generation as u64) & BUCKET_GEN_MASK,
            cur_cycle,
            cur_shifted_tag,
        );
    }

    /// Cold fixup handling tag rollovers, stale rewind rollback, and count saturation.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Target packed atomic counter.
    /// - `u64` - Pre-increment word observed from speculative `fetch_add`.
    /// - `u64` - Active 10-bit generation tag.
    /// - `u64` - Active 28-bit ring cycle.
    /// - `u64` - Shifted `(gen | cycle) << BUCKET_COUNT_BITS` target tag.
    #[cold]
    #[inline(never)]
    fn increment_counter_fixup(
        atomic: &AtomicU64,
        prev: u64,
        cur_gen: u64,
        cur_cycle: u64,
        cur_shifted_tag: u64,
    ) {
        if Self::next_word_slow(prev, cur_gen, cur_cycle, cur_shifted_tag).is_none() {
            let _: u64 = atomic.fetch_sub(1, Ordering::Relaxed);
            return;
        }
        let _: Result<u64, u64> =
            atomic.try_update(Ordering::Relaxed, Ordering::Relaxed, |current: u64| {
                let is_same: bool = (current ^ cur_shifted_tag) < BUCKET_COUNT_SAFE_MAX;
                is_same
                    .then_some(current.wrapping_add(1))
                    .or_else(|| Self::next_word_slow(current, cur_gen, cur_cycle, cur_shifted_tag))
            });
    }
}
