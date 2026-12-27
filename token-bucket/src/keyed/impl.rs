use super::*;

/// Policy dispatch helpers for `RateLimitPolicy`.
impl RateLimitPolicy {
    /// Returns the configured burst or per-window limit of this policy.
    ///
    /// # Returns
    ///
    /// - `u64` - Configured burst or window limit.
    #[inline(always)]
    pub fn limit(&self) -> u64 {
        match self {
            Self::Gcra(cfg) => cfg.get_burst(),
            Self::FixedWindow(cfg) => cfg.get_limit(),
            Self::TokenBucket(cfg) => cfg.get_capacity(),
        }
    }

    /// Returns the initial raw `u64` atomic word for a brand-new key at `now_ns`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `u64` - Initial packed atomic state word.
    #[inline(always)]
    pub(crate) fn initial_state_at_ns(&self, now_ns: u64) -> u64 {
        match self {
            Self::Gcra(_) => 0,
            Self::FixedWindow(_) => 0,
            Self::TokenBucket(cfg) => {
                let step_low: u64 = cfg.div_step_ns(now_ns) & cfg.get_step_mask();
                (step_low << cfg.get_token_bits()) | cfg.get_capacity()
            }
        }
    }

    /// Precomputes the policy-specific time unit (`now_ns`, masked window, or masked step) for batch idle scans.
    ///
    /// # Arguments
    ///
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `u64` - Hoisted time unit passed to per-policy idle predicates.
    #[inline(always)]
    pub(crate) fn precompute_idle_unit(&self, now_ns: u64) -> u64 {
        match self {
            Self::Gcra(_) => now_ns,
            Self::FixedWindow(cfg) => cfg.div_window(now_ns) & cfg.get_window_mask(),
            Self::TokenBucket(cfg) => cfg.div_step_ns(now_ns) & cfg.get_step_mask(),
        }
    }

    /// Performs a non-mutating availability probe on an existing key's atomic state.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Per-key atomic state storage.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Availability snapshot.
    #[inline(always)]
    pub(crate) fn peek_atomic(&self, atomic: &AtomicU64, now_ns: u64) -> RateLimitDecision {
        match self {
            Self::Gcra(cfg) => GcraCell::peek_atomic(atomic, cfg, now_ns),
            Self::FixedWindow(cfg) => FixedWindowCell::peek_atomic(atomic, cfg, now_ns),
            Self::TokenBucket(cfg) => TokenBucketCell::peek_atomic(atomic, cfg, now_ns),
        }
    }

    /// Returns a fresh availability snapshot for an unseen key at `now_ns`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Full-quota decision snapshot.
    #[inline(always)]
    pub(crate) fn peek_absent_at_ns(&self, now_ns: u64) -> RateLimitDecision {
        match self {
            Self::Gcra(cfg) => RateLimitDecision::new(true, cfg.get_burst(), 0, 0, cfg.get_burst()),
            Self::FixedWindow(cfg) => {
                let reset_ns: u64 = FixedWindowCell::current_window_remaining_ns(cfg, now_ns);
                RateLimitDecision::new(true, cfg.get_limit(), reset_ns, 0, cfg.get_limit())
            }
            Self::TokenBucket(cfg) => {
                RateLimitDecision::new(true, cfg.get_capacity(), 0, 0, cfg.get_capacity())
            }
        }
    }

    /// Attempts a single uncontended unit-cost check-and-consume, returning `None` on CAS contention.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Per-key atomic state storage.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `Option<RateLimitDecision>` - Resolved decision on uncontended hit/denial, or `None` on contention.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub(crate) fn try_check_one_uncontended(
        &self,
        atomic: &AtomicU64,
        now_ns: u64,
    ) -> Option<RateLimitDecision> {
        match self {
            Self::Gcra(cfg) => GcraCell::try_check_one_uncontended(atomic, cfg, now_ns),
            Self::FixedWindow(cfg) => {
                FixedWindowCell::try_check_one_uncontended(atomic, cfg, now_ns)
            }
            Self::TokenBucket(cfg) => {
                TokenBucketCell::try_check_one_uncontended(atomic, cfg, now_ns)
            }
        }
    }

    /// Executes the lock-free atomic check-and-consume transition for `cost` units.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Per-key atomic state storage.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    /// - `u64` - Number of quota units to consume.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub(crate) fn check_n_atomic(
        &self,
        atomic: &AtomicU64,
        now_ns: u64,
        cost: u64,
    ) -> RateLimitDecision {
        match self {
            Self::Gcra(cfg) => GcraCell::check_n_atomic(atomic, cfg, now_ns, cost),
            Self::FixedWindow(cfg) => FixedWindowCell::check_n_atomic(atomic, cfg, now_ns, cost),
            Self::TokenBucket(cfg) => TokenBucketCell::check_n_atomic(atomic, cfg, now_ns, cost),
        }
    }
}

/// Converts a `GcraConfig` into `RateLimitPolicy::Gcra`.
impl From<GcraConfig> for RateLimitPolicy {
    /// Wraps a `GcraConfig` into `RateLimitPolicy`.
    ///
    /// # Arguments
    ///
    /// - `GcraConfig` - GCRA configuration.
    #[inline(always)]
    fn from(config: GcraConfig) -> Self {
        Self::Gcra(config)
    }
}

/// Converts a `FixedWindowConfig` into `RateLimitPolicy::FixedWindow`.
impl From<FixedWindowConfig> for RateLimitPolicy {
    /// Wraps a `FixedWindowConfig` into `RateLimitPolicy`.
    ///
    /// # Arguments
    ///
    /// - `FixedWindowConfig` - Fixed-window configuration.
    #[inline(always)]
    fn from(config: FixedWindowConfig) -> Self {
        Self::FixedWindow(config)
    }
}

/// Converts a `TokenBucketConfig` into `RateLimitPolicy::TokenBucket`.
impl From<TokenBucketConfig> for RateLimitPolicy {
    /// Wraps a `TokenBucketConfig` into `RateLimitPolicy`.
    ///
    /// # Arguments
    ///
    /// - `TokenBucketConfig` - Token-bucket configuration.
    #[inline(always)]
    fn from(config: TokenBucketConfig) -> Self {
        Self::TokenBucket(config)
    }
}

/// Accessors and timestamp helpers for `KeyEntry`.
impl KeyEntry {
    /// Creates a new `KeyEntry` initialized with raw atomic `state` and `now_ns`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Initial algorithm-specific atomic state word.
    /// - `u64` - Initial access timestamp in nanoseconds.
    #[inline(always)]
    pub(crate) fn new(state: u64, now_ns: u64) -> Self {
        Self {
            state: AtomicU64::new(state),
            last_seen_ns: AtomicU64::new(now_ns),
        }
    }

    /// Returns a reference to the algorithm-specific atomic state word.
    ///
    /// # Returns
    ///
    /// - `&AtomicU64` - Reference to the atomic state word.
    #[inline(always)]
    pub(crate) fn get_state(&self) -> &AtomicU64 {
        &self.state
    }

    /// Returns a reference to the atomic last-seen timestamp.
    ///
    /// # Returns
    ///
    /// - `&AtomicU64` - Reference to the last-seen atomic timestamp.
    #[inline(always)]
    pub(crate) fn get_last_seen_ns(&self) -> &AtomicU64 {
        &self.last_seen_ns
    }

    /// Records the latest access timestamp without memory-ordering fence overhead.
    ///
    /// # Arguments
    ///
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    #[inline(always)]
    pub(crate) fn touch(&self, now_ns: u64) {
        if now_ns.saturating_sub(self.load_last_seen_ns()) >= TOUCH_COARSEN_NS {
            self.get_last_seen_ns().store(now_ns, Ordering::Relaxed);
        }
    }

    /// Loads the recorded last-seen timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `u64` - Last-seen monotonic timestamp in nanoseconds.
    #[inline(always)]
    pub(crate) fn load_last_seen_ns(&self) -> u64 {
        self.get_last_seen_ns().load(Ordering::Relaxed)
    }
}

/// Accessors for cache-line-isolated `PaddedKeyEntry`.
impl PaddedKeyEntry {
    /// Wraps a `KeyEntry` inside a 128-byte cache-line-aligned container.
    ///
    /// # Arguments
    ///
    /// - `KeyEntry` - Per-key atomic entry to isolate.
    ///
    /// # Returns
    ///
    /// - `Self` - Cache-line-aligned entry wrapper.
    #[inline(always)]
    pub(crate) fn new(entry: KeyEntry) -> Self {
        Self { entry }
    }

    /// Returns a shared reference to the wrapped `KeyEntry`.
    ///
    /// # Returns
    ///
    /// - `&KeyEntry` - Inner per-key atomic entry reference.
    #[inline(always)]
    pub(crate) fn get_entry(&self) -> &KeyEntry {
        &self.entry
    }
}

/// Zero-allocation small-string key operations for [`InlineKey`].
impl InlineKey {
    /// Creates an [`InlineKey`] from `key`, storing up to `INLINE_KEY_CAP` bytes inline without heap allocation.
    ///
    /// # Arguments
    ///
    /// - `&str` - Source UTF-8 string slice.
    ///
    /// # Returns
    ///
    /// - `Self` - Constructed inline or heap-backed key.
    #[inline(always)]
    pub fn from_str_slice(key: &str) -> Self {
        let src: &[u8] = key.as_bytes();
        let len: usize = src.len();
        if len <= INLINE_KEY_CAP {
            let mut bytes: [u8; INLINE_KEY_CAP] = [0u8; INLINE_KEY_CAP];
            unsafe {
                ptr::copy_nonoverlapping(src.as_ptr(), bytes.as_mut_ptr(), len);
            }
            return Self {
                repr: InlineKeyRepr::Inline {
                    len: len as u8,
                    bytes,
                },
            };
        }
        Self {
            repr: InlineKeyRepr::Heap(key.into()),
        }
    }

    /// Returns the stored key as a UTF-8 string slice with zero indirection for inline keys.
    ///
    /// # Returns
    ///
    /// - `&str` - Borrowed UTF-8 string slice.
    #[inline(always)]
    pub fn as_str(&self) -> &str {
        let Self { repr } = self;
        match repr {
            InlineKeyRepr::Inline { len, bytes } => unsafe {
                str::from_utf8_unchecked(bytes.get_unchecked(..usize::from(*len)))
            },
            InlineKeyRepr::Heap(boxed) => boxed,
        }
    }

    /// Compares this key against raw UTF-8 `other` bytes using 16B NEON/SSE2 and overlapping word loads without `memcmp`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Candidate UTF-8 key bytes.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when both byte sequences are identical.
    #[inline(always)]
    pub(crate) fn eq_bytes(&self, other: &[u8]) -> bool {
        let Self { repr } = self;
        match repr {
            InlineKeyRepr::Inline { len, bytes } => {
                let n: usize = usize::from(*len);
                if n != other.len() {
                    return false;
                }
                let a: *const u8 = bytes.as_ptr();
                let b: *const u8 = other.as_ptr();
                if n < 16 {
                    if n >= 8 {
                        unsafe {
                            let a0: u64 = a.cast::<u64>().read_unaligned();
                            let b0: u64 = b.cast::<u64>().read_unaligned();
                            let a1: u64 = a.add(n - 8).cast::<u64>().read_unaligned();
                            let b1: u64 = b.add(n - 8).cast::<u64>().read_unaligned();
                            return ((a0 ^ b0) | (a1 ^ b1)) == 0;
                        }
                    }
                    if n >= 4 {
                        unsafe {
                            let a0: u32 = a.cast::<u32>().read_unaligned();
                            let b0: u32 = b.cast::<u32>().read_unaligned();
                            let a1: u32 = a.add(n - 4).cast::<u32>().read_unaligned();
                            let b1: u32 = b.add(n - 4).cast::<u32>().read_unaligned();
                            return ((a0 ^ b0) | (a1 ^ b1)) == 0;
                        }
                    }
                    return unsafe { bytes.get_unchecked(..n) == other };
                }
                #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
                unsafe {
                    let head_eq: bool = vminvq_u8(vceqq_u8(vld1q_u8(a), vld1q_u8(b))) != 0;
                    let tail_a: u64 = a.add(n - 8).cast::<u64>().read_unaligned();
                    let tail_b: u64 = b.add(n - 8).cast::<u64>().read_unaligned();
                    head_eq & (tail_a == tail_b)
                }
                #[cfg(target_arch = "x86_64")]
                unsafe {
                    let head_eq: bool = _mm_movemask_epi8(_mm_cmpeq_epi8(
                        _mm_loadu_si128(a.cast::<__m128i>()),
                        _mm_loadu_si128(b.cast::<__m128i>()),
                    )) == 0xffff;
                    let tail_a: u64 = a.add(n - 8).cast::<u64>().read_unaligned();
                    let tail_b: u64 = b.add(n - 8).cast::<u64>().read_unaligned();
                    head_eq & (tail_a == tail_b)
                }
                #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
                #[cfg(not(target_arch = "x86_64"))]
                unsafe {
                    let a0: u64 = a.cast::<u64>().read_unaligned();
                    let b0: u64 = b.cast::<u64>().read_unaligned();
                    let a1: u64 = a.add(8).cast::<u64>().read_unaligned();
                    let b1: u64 = b.add(8).cast::<u64>().read_unaligned();
                    let a2: u64 = a.add(n - 8).cast::<u64>().read_unaligned();
                    let b2: u64 = b.add(n - 8).cast::<u64>().read_unaligned();
                    ((a0 ^ b0) | (a1 ^ b1) | (a2 ^ b2)) == 0
                }
            }
            InlineKeyRepr::Heap(boxed) => boxed.as_bytes() == other,
        }
    }

    /// Returns the stored key as raw UTF-8 bytes.
    ///
    /// # Returns
    ///
    /// - `&[u8]` - Borrowed UTF-8 byte slice.
    #[inline(always)]
    pub fn as_bytes(&self) -> &[u8] {
        self.as_str().as_bytes()
    }

    /// Compares two [`InlineKey`] values using a branchless 22-byte inline word XOR fast path.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Second [`InlineKey`] to compare against.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when both keys hold identical UTF-8 bytes.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn eq_inline(&self, other: &Self) -> bool {
        let Self { repr: a_repr } = self;
        let Self { repr: b_repr } = other;
        match (a_repr, b_repr) {
            (
                InlineKeyRepr::Inline {
                    len: a_len,
                    bytes: a_bytes,
                },
                InlineKeyRepr::Inline {
                    len: b_len,
                    bytes: b_bytes,
                },
            ) => {
                let a: *const u8 = a_bytes.as_ptr();
                let b: *const u8 = b_bytes.as_ptr();
                unsafe {
                    let a01: u128 = a.cast::<u128>().read_unaligned();
                    let b01: u128 = b.cast::<u128>().read_unaligned();
                    let a2: u64 = a.add(14).cast::<u64>().read_unaligned();
                    let b2: u64 = b.add(14).cast::<u64>().read_unaligned();
                    (*a_len == *b_len) & (a01 == b01) & (a2 == b2)
                }
            }
            (InlineKeyRepr::Heap(a), InlineKeyRepr::Heap(b)) => a == b,
            _ => false,
        }
    }
}

/// Accessors for pre-hashed rate-limit key tokens ([`PrehashedKey`] / [`KeyToken`]).
impl<K> PrehashedKey<K> {
    /// Returns a reference to the owned key stored inside this pre-hashed token.
    ///
    /// # Returns
    ///
    /// - `&K` - Borrowed reference to the owned key.
    #[inline(always)]
    pub fn key(&self) -> &K {
        let Self { key, .. } = self;
        key
    }

    /// Returns the precomputed 64-bit hash digest stored in this token.
    ///
    /// # Returns
    ///
    /// - `u64` - Precomputed 64-bit key digest.
    #[inline(always)]
    pub fn hash(&self) -> u64 {
        let Self { hash, .. } = self;
        *hash
    }
}

/// Borrows [`InlineKey`] as `&str` for zero-allocation lookups in [`KeyedRateLimiter`].
impl Borrow<str> for InlineKey {
    /// Returns the underlying string slice.
    ///
    /// # Returns
    ///
    /// - `&str` - Borrowed UTF-8 string slice.
    #[inline(always)]
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

/// Exposes [`InlineKey`] as `&str` via `AsRef`.
impl AsRef<str> for InlineKey {
    /// Returns the underlying string slice.
    ///
    /// # Returns
    ///
    /// - `&str` - Borrowed UTF-8 string slice.
    #[inline(always)]
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

/// Dereferences [`InlineKey`] to `str`.
impl Deref for InlineKey {
    type Target = str;

    /// Returns the underlying string slice.
    ///
    /// # Returns
    ///
    /// - `&str` - Borrowed UTF-8 string slice.
    #[inline(always)]
    fn deref(&self) -> &str {
        self.as_str()
    }
}

/// Value equality for [`InlineKey`], matching `str` equality semantics.
impl PartialEq for InlineKey {
    /// Compares two [`InlineKey`] instances by UTF-8 byte content.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Other key to compare.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when both keys hold identical UTF-8 bytes.
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        self.eq_inline(other)
    }
}

/// Reflexive equality marker for [`InlineKey`].
impl Eq for InlineKey {}

/// Hashing for [`InlineKey`] matching `Hash for str` so `Borrow<str>` invariants hold.
impl Hash for InlineKey {
    /// Hashes the key identically to `str::hash`.
    ///
    /// # Arguments
    ///
    /// - `&mut H` - Target hasher state.
    #[inline(always)]
    fn hash<H>(&self, state: &mut H)
    where
        H: Hasher,
    {
        self.as_str().hash(state);
    }
}

/// Debug formatting for [`InlineKey`].
impl fmt::Debug for InlineKey {
    /// Formats the key as a quoted debug string.
    ///
    /// # Arguments
    ///
    /// - `&mut fmt::Formatter<'_>` - Output formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting outcome.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

/// Display formatting for [`InlineKey`].
impl fmt::Display for InlineKey {
    /// Formats the key as plain UTF-8 text.
    ///
    /// # Arguments
    ///
    /// - `&mut fmt::Formatter<'_>` - Output formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting outcome.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Converts a `&str` into an [`InlineKey`].
impl From<&str> for InlineKey {
    /// Constructs an [`InlineKey`] from `value`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Source UTF-8 string slice.
    ///
    /// # Returns
    ///
    /// - `Self` - Constructed key.
    #[inline(always)]
    fn from(value: &str) -> Self {
        Self::from_str_slice(value)
    }
}

/// Converts a `String` into an [`InlineKey`], storing short strings inline and moving long ones.
impl From<String> for InlineKey {
    /// Constructs an [`InlineKey`] from an owned `String`.
    ///
    /// # Arguments
    ///
    /// - `String` - Owned UTF-8 string.
    ///
    /// # Returns
    ///
    /// - `Self` - Constructed key.
    #[inline(always)]
    fn from(value: String) -> Self {
        if value.len() <= INLINE_KEY_CAP {
            return Self::from_str_slice(value.as_str());
        }
        Self {
            repr: InlineKeyRepr::Heap(value.into_boxed_str()),
        }
    }
}

/// Accessors for `ShardKey`.
impl<K> ShardKey<K> {
    /// Creates a new read-only key metadata slot.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit hash of `key`.
    /// - `K` - Owned key value.
    ///
    /// # Returns
    ///
    /// - `Self` - Constructed key metadata record.
    #[inline(always)]
    pub(crate) fn new(hash: u64, key: K) -> Self {
        Self { hash, key }
    }

    /// Returns the precomputed 64-bit hash of the stored key.
    ///
    /// # Returns
    ///
    /// - `u64` - Stored key hash.
    #[inline(always)]
    pub(crate) fn get_hash(&self) -> u64 {
        self.hash
    }

    /// Returns a reference to the stored key.
    ///
    /// # Returns
    ///
    /// - `&K` - Key reference.
    #[inline(always)]
    pub(crate) fn get_key(&self) -> &K {
        &self.key
    }
}

/// Single-hash SoA open-addressing map operations for `ShardMap`.
impl<K> ShardMap<K> {
    /// Creates an empty `ShardMap` with zero heap allocation.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty map instance.
    #[inline(always)]
    pub(crate) fn new() -> Self {
        Self {
            cap: 0,
            len: 0,
            tombstones: 0,
            evict_cursor: 0,
            inline_len: 0,
            inline_ctrl: [SLOT_EMPTY; SHARD_INLINE_CTRL_CAP],
            inline_slots: [const { MaybeUninit::uninit() }; SHARD_INLINE_SLOTS],
            slots: Box::new([]),
            padded: Box::new([]),
            ctrl: Box::new([]),
        }
    }

    /// Computes the 1-byte occupied H2 fingerprint tag from a 64-bit hash.
    ///
    /// # Arguments
    ///
    /// - `u64` - 64-bit key hash.
    ///
    /// # Returns
    ///
    /// - `u8` - Control byte with `SLOT_OCCUPIED_BIT` set.
    #[inline(always)]
    fn h2_tag(hash: u64) -> u8 {
        SLOT_OCCUPIED_BIT | ((hash >> SLOT_H2_SHIFT) as u8)
    }

    /// Loads a 16-byte control group on ARM64 NEON at `offset`.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Control metadata base pointer.
    /// - `usize` - 16-byte-aligned group start index.
    ///
    /// # Returns
    ///
    /// - `uint8x16_t` - Sixteen packed control tag bytes.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn load_ctrl_group(ptr: *const u8, offset: usize) -> uint8x16_t {
        unsafe { vld1q_u8(ptr.add(offset)) }
    }

    /// Compresses a 16-lane NEON byte equality mask into a 64-bit bitmask with one bit every 4 bits (`bit 4*i`).
    ///
    /// # Arguments
    ///
    /// - `uint8x16_t` - Per-lane `0xFF`/`0x00` NEON equality comparison result.
    ///
    /// # Returns
    ///
    /// - `u64` - Compact 16-lane match bitmask (`trailing_zeros() >> 2` yields lane index).
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    fn neon_movemask_16(eq: uint8x16_t) -> u64 {
        unsafe {
            let masked: uint16x8_t =
                vandq_u16(vreinterpretq_u16_u8(eq), vdupq_n_u16(NEON_BITMASK_16));
            vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(masked)))
        }
    }

    /// Returns a 16-lane bitmask marking every empty (`SLOT_EMPTY`) byte in `group` on ARM64 NEON.
    ///
    /// # Arguments
    ///
    /// - `uint8x16_t` - Sixteen packed control tag bytes.
    ///
    /// # Returns
    ///
    /// - `u64` - Match bitmask with bit `4*i` set for each empty lane `i`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    fn match_empty_group(group: uint8x16_t) -> u64 {
        Self::neon_movemask_16(unsafe { vceqzq_u8(group) })
    }

    /// Returns a 16-lane bitmask marking every occupied (`>= SLOT_OCCUPIED_BIT`) lane in `group` on ARM64 NEON.
    ///
    /// # Arguments
    ///
    /// - `uint8x16_t` - Sixteen packed control tag bytes.
    ///
    /// # Returns
    ///
    /// - `u64` - Match bitmask with bit `4*i` set for each occupied lane `i`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    fn match_occupied_group(group: uint8x16_t) -> u64 {
        Self::neon_movemask_16(unsafe { vcltzq_s8(vreinterpretq_s8_u8(group)) })
    }

    /// Returns a 16-lane bitmask marking every lane equal to `needle` in `group` on ARM64 NEON.
    ///
    /// # Arguments
    ///
    /// - `uint8x16_t` - Sixteen packed control tag bytes.
    /// - `u8` - Target control byte to match across all sixteen lanes.
    ///
    /// # Returns
    ///
    /// - `u64` - Match bitmask with bit `4*i` set for each matching lane `i`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    fn match_byte_group(group: uint8x16_t, needle: u8) -> u64 {
        Self::neon_movemask_16(unsafe { vceqq_u8(group, vdupq_n_u8(needle)) })
    }

    /// Loads a 16-byte control group on x86_64 SSE2 at `offset`.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Control metadata base pointer.
    /// - `usize` - 16-byte-aligned group start index.
    ///
    /// # Returns
    ///
    /// - `__m128i` - Sixteen packed control tag bytes.
    #[cfg(target_arch = "x86_64")]
    #[inline(always)]
    unsafe fn load_ctrl_group(ptr: *const u8, offset: usize) -> __m128i {
        unsafe { _mm_loadu_si128(ptr.add(offset).cast::<__m128i>()) }
    }

    /// Returns a 16-lane bitmask marking every empty (`SLOT_EMPTY`) byte in `group` on x86_64 SSE2.
    ///
    /// # Arguments
    ///
    /// - `__m128i` - Sixteen packed control tag bytes.
    ///
    /// # Returns
    ///
    /// - `u32` - Match bitmask with bit `i` set for each empty lane `i`.
    #[cfg(target_arch = "x86_64")]
    #[inline(always)]
    fn match_empty_group(group: __m128i) -> u32 {
        unsafe { _mm_movemask_epi8(_mm_cmpeq_epi8(group, _mm_setzero_si128())) as u32 }
    }

    /// Returns a 16-lane bitmask marking every occupied (`>= SLOT_OCCUPIED_BIT`) lane in `group` on x86_64 SSE2.
    ///
    /// # Arguments
    ///
    /// - `__m128i` - Sixteen packed control tag bytes.
    ///
    /// # Returns
    ///
    /// - `u32` - Match bitmask with bit `i` set for each occupied lane `i`.
    #[cfg(target_arch = "x86_64")]
    #[inline(always)]
    fn match_occupied_group(group: __m128i) -> u32 {
        unsafe { _mm_movemask_epi8(group) as u32 }
    }

    /// Returns a 16-lane bitmask marking every lane equal to `needle` in `group` on x86_64 SSE2.
    ///
    /// # Arguments
    ///
    /// - `__m128i` - Sixteen packed control tag bytes.
    /// - `u8` - Target control byte to match across all sixteen lanes.
    ///
    /// # Returns
    ///
    /// - `u32` - Match bitmask with bit `i` set for each matching lane `i`.
    #[cfg(target_arch = "x86_64")]
    #[inline(always)]
    fn match_byte_group(group: __m128i, needle: u8) -> u32 {
        unsafe { _mm_movemask_epi8(_mm_cmpeq_epi8(group, _mm_set1_epi8(needle as i8))) as u32 }
    }

    /// Loads a 16-byte control group as two little-endian `u64` words on portable targets.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Control metadata base pointer.
    /// - `usize` - 16-byte-aligned group start index.
    ///
    /// # Returns
    ///
    /// - `(u64, u64)` - Lower and upper 8-byte control words.
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    #[cfg(not(target_arch = "x86_64"))]
    /// Implements the `load_ctrl_group` operation on [`Self`].
    ///
    /// # Arguments
    ///
    /// - `*const u8` - A `*const u8` parameter.
    /// - `usize` - A non-negative integer (`usize`).
    ///
    /// # Returns
    ///
    /// - `(u64, u64)` - A `(u64, u64)` value.
    #[inline(always)]
    unsafe fn load_ctrl_group(ptr: *const u8, offset: usize) -> (u64, u64) {
        let lo: u64 = u64::from_le(unsafe { ptr.add(offset).cast::<u64>().read_unaligned() });
        let hi: u64 = u64::from_le(unsafe { ptr.add(offset + 8).cast::<u64>().read_unaligned() });
        (lo, hi)
    }

    /// Computes an 8-lane SWAR zero-byte bitmask.
    ///
    /// # Arguments
    ///
    /// - `u64` - Eight packed control tags.
    ///
    /// # Returns
    ///
    /// - `u64` - Lane mask with `0x80` set for every empty lane.
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    #[cfg(not(target_arch = "x86_64"))]
    /// Implements the `swar_match_zero` operation on [`Self`].
    ///
    /// # Arguments
    ///
    /// - `u64` - A `u64` parameter.
    ///
    /// # Returns
    ///
    /// - `u64` - A `u64` value.
    #[inline(always)]
    fn swar_match_zero(word: u64) -> u64 {
        word.wrapping_sub(SWAR_LO_BYTES) & !word & SWAR_HI_BYTES
    }

    /// Returns a 16-lane bitmask marking every empty (`SLOT_EMPTY`) byte in `group` on portable targets.
    ///
    /// # Arguments
    ///
    /// - `(u64, u64)` - Lower and upper 8-byte control words.
    ///
    /// # Returns
    ///
    /// - `u128` - Match bitmask with bit `8*i + 7` set for each empty lane `i`.
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    #[cfg(not(target_arch = "x86_64"))]
    /// Implements the `match_empty_group` operation on [`Self`].
    ///
    /// # Arguments
    ///
    /// - `(u64, u64)` - A `(u64, u64)` parameter.
    ///
    /// # Returns
    ///
    /// - `u128` - A `u128` value.
    #[inline(always)]
    fn match_empty_group(group: (u64, u64)) -> u128 {
        ((Self::swar_match_zero(group.1) as u128) << 64) | (Self::swar_match_zero(group.0) as u128)
    }

    /// Returns a 16-lane bitmask marking every occupied (`>= SLOT_OCCUPIED_BIT`) lane in `group` on portable targets.
    ///
    /// # Arguments
    ///
    /// - `(u64, u64)` - Lower and upper 8-byte control words.
    ///
    /// # Returns
    ///
    /// - `u128` - Match bitmask with bit `8*i + 7` set for each occupied lane `i`.
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    #[cfg(not(target_arch = "x86_64"))]
    #[inline(always)]
    fn match_occupied_group(group: (u64, u64)) -> u128 {
        (((group.1 & SWAR_HI_BYTES) as u128) << 64) | ((group.0 & SWAR_HI_BYTES) as u128)
    }

    /// Returns a 16-lane bitmask marking every lane equal to `needle` in `group` on portable targets.
    ///
    /// # Arguments
    ///
    /// - `(u64, u64)` - Lower and upper 8-byte control words.
    /// - `u8` - Target control byte to match across all sixteen lanes.
    ///
    /// # Returns
    ///
    /// - `u128` - Match bitmask with bit `8*i + 7` set for each matching lane `i`.
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    #[cfg(not(target_arch = "x86_64"))]
    /// Implements the `match_byte_group` operation on [`Self`].
    ///
    /// # Arguments
    ///
    /// - `(u64, u64)` - A `(u64, u64)` parameter.
    /// - `u8` - A `u8` parameter.
    ///
    /// # Returns
    ///
    /// - `u128` - A `u128` value.
    #[inline(always)]
    fn match_byte_group(group: (u64, u64), needle: u8) -> u128 {
        let broadcast: u64 = SWAR_LO_BYTES.wrapping_mul(needle as u64);
        ((Self::swar_match_zero(group.1 ^ broadcast) as u128) << 64)
            | (Self::swar_match_zero(group.0 ^ broadcast) as u128)
    }

    /// Returns the active power-of-two slot capacity (`0` when empty).
    ///
    /// # Returns
    ///
    /// - `usize` - Active table slot capacity.
    #[inline(always)]
    fn get_cap(&self) -> usize {
        self.cap as usize
    }

    /// Sets the active power-of-two slot capacity.
    ///
    /// # Arguments
    ///
    /// - `usize` - New slot capacity.
    #[inline(always)]
    fn set_cap(&mut self, cap: usize) {
        self.cap = cap as u32;
    }

    /// Returns the active control metadata slice (inline for `cap <= 32`, heap otherwise).
    ///
    /// # Returns
    ///
    /// - `&[u8]` - Control tag slice of length `self.get_cap()`.
    #[inline(always)]
    fn get_ctrl(&self) -> &[u8] {
        let cap: usize = self.get_cap();
        if cap <= SHARD_INLINE_CTRL_CAP {
            unsafe { self.inline_ctrl.get_unchecked(..cap) }
        } else {
            &self.ctrl
        }
    }

    /// Returns mutable access to the active control metadata slice (inline for `cap <= 32`, heap otherwise).
    ///
    /// # Returns
    ///
    /// - `&mut [u8]` - Mutable control tag slice of length `self.get_cap()`.
    #[inline(always)]
    fn get_mut_ctrl_slice(&mut self) -> &mut [u8] {
        let cap: usize = self.get_cap();
        if cap <= SHARD_INLINE_CTRL_CAP {
            unsafe { self.inline_ctrl.get_unchecked_mut(..cap) }
        } else {
            &mut self.ctrl
        }
    }

    /// Returns mutable access to the heap-backed control metadata boxed slice.
    ///
    /// # Returns
    ///
    /// - `&mut Box<[u8]>` - Mutable heap control boxed slice.
    #[inline(always)]
    fn get_mut_ctrl(&mut self) -> &mut Box<[u8]> {
        &mut self.ctrl
    }

    /// Returns mutable access to the inline control metadata array.
    ///
    /// # Returns
    ///
    /// - `&mut [u8; SHARD_INLINE_CTRL_CAP]` - Mutable inline control array.
    #[inline(always)]
    fn get_mut_inline_ctrl(&mut self) -> &mut [u8; SHARD_INLINE_CTRL_CAP] {
        &mut self.inline_ctrl
    }

    /// Returns the co-located overflow slot slice.
    ///
    /// # Returns
    ///
    /// - `&[MaybeUninit<ShardSlot<K>>]` - Overflow slot slice.
    #[inline(always)]
    fn get_slots(&self) -> &[MaybeUninit<ShardSlot<K>>] {
        &self.slots
    }

    /// Returns mutable access to the co-located overflow slot boxed slice.
    ///
    /// # Returns
    ///
    /// - `&mut Box<[MaybeUninit<ShardSlot<K>>]>` - Mutable overflow slot boxed slice.
    #[inline(always)]
    fn get_mut_slots(&mut self) -> &mut Box<[MaybeUninit<ShardSlot<K>>]> {
        &mut self.slots
    }

    /// Returns the number of live inline slots (`0..=SHARD_INLINE_SLOTS`).
    ///
    /// # Returns
    ///
    /// - `usize` - Number of initialized entries in `inline_slots`.
    #[inline(always)]
    fn get_inline_len(&self) -> usize {
        self.inline_len as usize
    }

    /// Returns the cache-line-isolated padded entry slice.
    ///
    /// # Returns
    ///
    /// - `&[PaddedKeyEntry]` - Padded entry slice (empty until promoted).
    #[inline(always)]
    fn get_padded(&self) -> &[PaddedKeyEntry] {
        &self.padded
    }

    /// Returns mutable access to the cache-line-isolated padded entry boxed slice.
    ///
    /// # Returns
    ///
    /// - `&mut Box<[PaddedKeyEntry]>` - Mutable padded entry slice.
    #[inline(always)]
    fn get_mut_padded(&mut self) -> &mut Box<[PaddedKeyEntry]> {
        &mut self.padded
    }

    /// Returns whether this shard currently stores entries in 128-byte cache-line-isolated slots.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when promoted to padded entries.
    #[inline(always)]
    pub(crate) fn is_padded(&self) -> bool {
        !self.get_padded().is_empty()
    }

    /// Returns a reference to the `KeyEntry` at overflow slot `idx` from either co-located or padded storage.
    ///
    /// # Arguments
    ///
    /// - `usize` - Valid initialized overflow slot index (`< ctrl.len()`).
    ///
    /// # Returns
    ///
    /// - `&KeyEntry` - Reference to slot `idx`'s atomic entry.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn entry_at(&self, idx: usize) -> &KeyEntry {
        let padded: &[PaddedKeyEntry] = self.get_padded();
        if padded.is_empty() {
            unsafe { &self.get_slots().get_unchecked(idx).assume_init_ref().entry }
        } else {
            unsafe { padded.get_unchecked(idx).get_entry() }
        }
    }

    /// Writes `(slot_key, entry)` into overflow slot `idx`, syncing padded storage when promoted.
    ///
    /// # Arguments
    ///
    /// - `usize` - Valid overflow slot index (`< ctrl.len()`).
    /// - `ShardKey<K>` - Owned key metadata to install.
    /// - `KeyEntry` - Entry value to install.
    #[inline(always)]
    fn write_slot_at(&mut self, idx: usize, key: ShardKey<K>, entry: KeyEntry) {
        if self.is_padded() {
            self.get_mut_padded()[idx] = PaddedKeyEntry::new(entry);
            let _: &mut ShardSlot<K> = self.get_mut_slots()[idx].write(ShardSlot {
                key,
                entry: KeyEntry::new(0, 0),
            });
        } else {
            let _: &mut ShardSlot<K> = self.get_mut_slots()[idx].write(ShardSlot { key, entry });
        }
    }

    /// Removes and drops inline slot `idx`, compacting the trailing inline slot in O(1).
    ///
    /// # Arguments
    ///
    /// - `usize` - Live inline slot index (`< self.get_inline_len()`).
    #[inline(always)]
    fn remove_inline_at(&mut self, idx: usize) {
        let Self {
            inline_len,
            inline_slots,
            len,
            ..
        } = self;
        let last: usize = (*inline_len as usize) - 1;
        unsafe {
            inline_slots.get_unchecked_mut(idx).assume_init_drop();
            if idx != last {
                let moved: ShardSlot<K> = inline_slots.get_unchecked(last).assume_init_read();
                inline_slots.get_unchecked_mut(idx).write(moved);
            }
        }
        *inline_len = last as u8;
        *len -= 1;
    }

    /// Promotes all inline and overflow entries into 128-byte cache-line-isolated `PaddedKeyEntry` slots.
    pub(crate) fn promote_padded(&mut self) {
        let inline_n: usize = self.get_inline_len();
        let mut spilled: Vec<ShardSlot<K>> = Vec::with_capacity(inline_n);
        let Self {
            inline_len,
            inline_slots,
            len,
            ..
        } = self;
        let mut s_idx: usize = 0;
        while s_idx < inline_n {
            spilled.push(unsafe { inline_slots.get_unchecked(s_idx).assume_init_read() });
            s_idx += 1;
        }
        *inline_len = 0;
        *len -= inline_n as u32;
        let mut cap: usize = self.get_cap();
        if cap == 0 {
            self.rehash(SHARD_MAP_MIN_CAP);
            cap = SHARD_MAP_MIN_CAP;
        }
        let mut padded: Box<[PaddedKeyEntry]> =
            unsafe { Box::<[PaddedKeyEntry]>::new_zeroed_slice(cap).assume_init() };
        let ctrl_ptr: *const u8 = self.get_ctrl().as_ptr();
        let mut group: usize = 0;
        while group < cap {
            let group_vec: CtrlGroup = unsafe { Self::load_ctrl_group(ctrl_ptr, group) };
            let mut occ: CtrlMask = Self::match_occupied_group(group_vec);
            while occ != 0 {
                let idx: usize = group + ((occ.trailing_zeros() >> CTRL_LANE_SHIFT) as usize);
                let entry: &KeyEntry =
                    unsafe { &self.get_slots().get_unchecked(idx).assume_init_ref().entry };
                padded[idx] = PaddedKeyEntry::new(KeyEntry::new(
                    entry.get_state().load(Ordering::Relaxed),
                    entry.load_last_seen_ns(),
                ));
                occ &= occ - 1;
            }
            group += CTRL_GROUP_WIDTH;
        }
        *self.get_mut_padded() = padded;
        for slot in spilled {
            let ShardSlot { key, entry } = slot;
            let ShardKey { hash, key: owned } = key;
            self.insert_with_hash(hash, owned, entry);
        }
    }

    /// Returns the live entry count field.
    ///
    /// # Returns
    ///
    /// - `usize` - Live entry count.
    #[inline(always)]
    fn get_len(&self) -> usize {
        self.len as usize
    }

    /// Returns the number of live entries stored in this shard map.
    ///
    /// # Returns
    ///
    /// - `usize` - Live entry count.
    #[inline(always)]
    pub(crate) fn len(&self) -> usize {
        self.get_len()
    }

    /// Sets the live entry count.
    ///
    /// # Arguments
    ///
    /// - `usize` - New live entry count.
    #[inline(always)]
    fn set_len(&mut self, len: usize) {
        self.len = len as u32;
    }

    /// Returns the number of tombstones stored in `ctrl`.
    ///
    /// # Returns
    ///
    /// - `usize` - Tombstone count.
    #[inline(always)]
    fn get_tombstones(&self) -> usize {
        self.tombstones as usize
    }

    /// Sets the tombstone count.
    ///
    /// # Arguments
    ///
    /// - `usize` - New tombstone count.
    #[inline(always)]
    fn set_tombstones(&mut self, tombstones: usize) {
        self.tombstones = tombstones as u32;
    }

    /// Returns the bounded-eviction clock cursor.
    ///
    /// # Returns
    ///
    /// - `usize` - Current clock cursor index.
    #[inline(always)]
    fn get_evict_cursor(&self) -> usize {
        self.evict_cursor as usize
    }

    /// Sets the bounded-eviction clock cursor.
    ///
    /// # Arguments
    ///
    /// - `usize` - Next clock cursor index.
    #[inline(always)]
    fn set_evict_cursor(&mut self, cursor: usize) {
        self.evict_cursor = cursor as u32;
    }

    /// Clears a single occupied slot at `idx`, avoiding tombstone creation when its 16-byte group has an empty lane.
    ///
    /// # Arguments
    ///
    /// - `usize` - Occupied slot index to clear.
    #[inline(always)]
    fn clear_slot_at(&mut self, idx: usize) {
        let group: usize = idx & !CTRL_GROUP_MASK;
        let has_empty: bool = Self::match_empty_group(unsafe {
            Self::load_ctrl_group(self.get_ctrl().as_ptr(), group)
        }) != 0;
        if has_empty {
            self.get_mut_ctrl_slice()[idx] = SLOT_EMPTY;
        } else {
            self.get_mut_ctrl_slice()[idx] = SLOT_TOMBSTONE;
            let next_tombs: usize = self.get_tombstones() + 1;
            self.set_tombstones(next_tombs);
        }
        unsafe {
            self.get_mut_slots()
                .get_unchecked_mut(idx)
                .assume_init_drop();
        }
        let next_len: usize = self.len() - 1;
        self.set_len(next_len);
    }

    /// Issues a non-faulting L1 cache read prefetch hint for `ptr`.
    ///
    /// # Arguments
    ///
    /// - `*const T` - Address of the cache line to prefetch.
    #[inline(always)]
    pub(crate) unsafe fn prefetch_l1<T>(ptr: *const T) {
        #[cfg(target_arch = "aarch64")]
        // SAFETY: `prfm pldl1keep` is an architectural non-faulting prefetch hint on ARMv8.
        unsafe {
            asm!(
                "prfm pldl1keep, [{ptr}]",
                ptr = in(reg) ptr,
                options(nostack, preserves_flags, readonly),
            );
        }
        #[cfg(target_arch = "x86_64")]
        // SAFETY: `prefetcht0` is an architectural non-faulting prefetch hint on x86_64.
        unsafe {
            _mm_prefetch(ptr.cast::<i8>(), _MM_HINT_T0);
        }
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        {
            let _: *const T = ptr;
        }
    }

    /// Locates the current slot index for `(hash, key)` to seed a speculative [`PrehashedKey`] hint.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit key hash.
    /// - `&Q` - Borrowed lookup key.
    /// - `E` - Fast key-equality predicate.
    ///
    /// # Returns
    ///
    /// - `u32` - `0..SHARD_INLINE_SLOTS` for an inline slot, `SHARD_INLINE_SLOTS + idx` for an overflow slot, or `SLOT_HINT_NONE`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn find_slot_hint_with<Q, E>(&self, hash: u64, key: &Q, eq_key: E) -> u32
    where
        Q: ?Sized,
        E: Fn(&K, &Q) -> bool,
    {
        let Self {
            inline_len,
            inline_slots,
            inline_ctrl,
            ctrl,
            slots,
            ..
        } = self;
        let inline_n: usize = *inline_len as usize;
        let mut i: usize = 0;
        while i < inline_n {
            let slot: &ShardSlot<K> = unsafe { inline_slots.get_unchecked(i).assume_init_ref() };
            if slot.key.get_hash() == hash && eq_key(slot.key.get_key(), key) {
                return i as u32;
            }
            i += 1;
        }
        let cap: usize = self.get_cap();
        if cap == 0 {
            return SLOT_HINT_NONE;
        }
        let ctrl_ptr: *const u8 = if cap <= SHARD_INLINE_CTRL_CAP {
            inline_ctrl.as_ptr()
        } else {
            ctrl.as_ptr()
        };
        let mask: usize = cap - 1;
        let group_mask: usize = mask & !CTRL_GROUP_MASK;
        let h2: u8 = Self::h2_tag(hash);
        let mut group: usize = (hash as usize) & group_mask;
        loop {
            let group_vec: CtrlGroup = unsafe { Self::load_ctrl_group(ctrl_ptr, group) };
            let mut matches: CtrlMask = Self::match_byte_group(group_vec, h2);
            while matches != 0 {
                let idx: usize = group + ((matches.trailing_zeros() >> CTRL_LANE_SHIFT) as usize);
                let slot: &ShardSlot<K> = unsafe { slots.get_unchecked(idx).assume_init_ref() };
                if slot.key.get_hash() == hash && eq_key(slot.key.get_key(), key) {
                    return (SHARD_INLINE_SLOTS + idx) as u32;
                }
                matches &= matches - 1;
            }
            if Self::match_empty_group(group_vec) != 0 {
                return SLOT_HINT_NONE;
            }
            group = (group + CTRL_GROUP_WIDTH) & mask;
        }
    }

    /// Resolves `(hash, key)` in O(1) using a speculative `hint` before falling back to SIMD probing.
    ///
    /// # Arguments
    ///
    /// - `u32` - Speculative slot index from [`PrehashedKey`].
    /// - `u64` - Precomputed 64-bit key hash.
    /// - `&Q` - Borrowed lookup key.
    /// - `E` - Fast key-equality predicate.
    ///
    /// # Returns
    ///
    /// - `Option<&KeyEntry>` - Matching entry reference if present.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn get_by_hint_or_hash_with<Q, E>(
        &self,
        hint: u32,
        hash: u64,
        key: &Q,
        eq_key: E,
    ) -> Option<&KeyEntry>
    where
        Q: ?Sized,
        E: Fn(&K, &Q) -> bool,
    {
        if hint != SLOT_HINT_NONE {
            let hint_usize: usize = hint as usize;
            if hint_usize < SHARD_INLINE_SLOTS {
                if hint_usize < self.get_inline_len() {
                    let slot: &ShardSlot<K> = unsafe {
                        self.inline_slots
                            .get_unchecked(hint_usize)
                            .assume_init_ref()
                    };
                    if slot.key.get_hash() == hash && eq_key(slot.key.get_key(), key) {
                        return Some(&slot.entry);
                    }
                }
            } else {
                let idx: usize = hint_usize - SHARD_INLINE_SLOTS;
                let tag: u8 = unsafe { *self.get_ctrl().get_unchecked(idx) };
                if tag == Self::h2_tag(hash) {
                    let slot: &ShardSlot<K> =
                        unsafe { self.get_slots().get_unchecked(idx).assume_init_ref() };
                    if eq_key(slot.key.get_key(), key) {
                        return Some(self.entry_at(idx));
                    }
                }
            }
        }
        self.get_by_hash_with(hash, key, eq_key)
    }

    /// Checks inline slots then scans the 16-byte SIMD/SWAR control group for `hash`, prefetching
    /// the co-located `ShardSlot<K>` and returning direct speculative pointers for Stage-3 handoff.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit hash of the upcoming lookup key.
    ///
    /// # Returns
    ///
    /// - `(*const ShardKey<K>, *const KeyEntry)` - Speculative slot pointers on hit, or `(null, null)`.
    #[inline(always)]
    pub(crate) fn prefetch_key_and_entry(
        &self,
        hash: u64,
    ) -> (*const ShardKey<K>, *const KeyEntry) {
        let Self {
            inline_len,
            inline_slots,
            inline_ctrl,
            ctrl,
            slots,
            padded,
            ..
        } = self;
        let inline_n: usize = *inline_len as usize;
        if inline_n >= 1 {
            let s0: &ShardSlot<K> = unsafe { inline_slots.get_unchecked(0).assume_init_ref() };
            if s0.key.get_hash() == hash {
                return (&s0.key as *const ShardKey<K>, &s0.entry as *const KeyEntry);
            }
            if inline_n >= 2 {
                let s1: &ShardSlot<K> = unsafe { inline_slots.get_unchecked(1).assume_init_ref() };
                if s1.key.get_hash() == hash {
                    return (&s1.key as *const ShardKey<K>, &s1.entry as *const KeyEntry);
                }
            }
        }
        let cap: usize = self.get_cap();
        if cap == 0 {
            return (ptr::null(), ptr::null());
        }
        let ctrl_ptr: *const u8 = if cap <= SHARD_INLINE_CTRL_CAP {
            inline_ctrl.as_ptr()
        } else {
            ctrl.as_ptr()
        };
        let group: usize = (hash as usize) & ((cap - 1) & !CTRL_GROUP_MASK);
        let group_vec: CtrlGroup = unsafe { Self::load_ctrl_group(ctrl_ptr, group) };
        let matches: CtrlMask = Self::match_byte_group(group_vec, Self::h2_tag(hash));
        if matches != 0 {
            let idx: usize = group + ((matches.trailing_zeros() >> CTRL_LANE_SHIFT) as usize);
            unsafe {
                let slot_ptr: *const ShardSlot<K> = slots.as_ptr().add(idx).cast::<ShardSlot<K>>();
                Self::prefetch_l1(slot_ptr);
                let key_ptr: *const ShardKey<K> = ptr::addr_of!((*slot_ptr).key);
                let entry_ptr: *const KeyEntry = if padded.is_empty() {
                    ptr::addr_of!((*slot_ptr).entry)
                } else {
                    let padded_entry: *const KeyEntry = (*padded.as_ptr().add(idx)).get_entry();
                    Self::prefetch_l1(padded_entry);
                    padded_entry
                };
                return (key_ptr, entry_ptr);
            }
        }
        (ptr::null(), ptr::null())
    }

    /// Out-of-line SIMD/SWAR fallback invoked only when a Stage-2 speculative pointer hint misses.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit hash of `key`.
    /// - `&Q` - Borrowed key reference.
    /// - `E` - Equality predicate comparing a stored `&K` against `&Q`.
    ///
    /// # Returns
    ///
    /// - `Option<&KeyEntry>` - Matching entry reference if present.
    #[cold]
    #[inline(never)]
    pub(crate) fn get_by_hash_with_cold<Q, E>(
        &self,
        hash: u64,
        key: &Q,
        eq_key: E,
    ) -> Option<&KeyEntry>
    where
        Q: ?Sized,
        E: Fn(&K, &Q) -> bool,
    {
        self.get_by_hash_with(hash, key, eq_key)
    }

    /// Looks up `key` checking inline slots first, then probing the 16-byte SIMD/SWAR overflow table.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit hash of `key`.
    /// - `&Q` - Borrowed key reference.
    /// - `E` - Equality predicate comparing a stored `&K` against `&Q`.
    ///
    /// # Returns
    ///
    /// - `Option<&KeyEntry>` - Matching entry reference if present.
    #[inline(always)]
    pub(crate) fn get_by_hash_with<Q, E>(&self, hash: u64, key: &Q, eq_key: E) -> Option<&KeyEntry>
    where
        Q: ?Sized,
        E: Fn(&K, &Q) -> bool,
    {
        let Self {
            inline_len,
            inline_slots,
            inline_ctrl,
            ctrl,
            slots,
            padded,
            ..
        } = self;
        let inline_n: usize = *inline_len as usize;
        if inline_n >= 1 {
            let s0: &ShardSlot<K> = unsafe { inline_slots.get_unchecked(0).assume_init_ref() };
            if s0.key.get_hash() == hash && eq_key(s0.key.get_key(), key) {
                return Some(&s0.entry);
            }
            if inline_n >= 2 {
                let s1: &ShardSlot<K> = unsafe { inline_slots.get_unchecked(1).assume_init_ref() };
                if s1.key.get_hash() == hash && eq_key(s1.key.get_key(), key) {
                    return Some(&s1.entry);
                }
            }
        }
        let cap: usize = self.get_cap();
        if cap == 0 {
            return None;
        }
        let ctrl_ptr: *const u8 = if cap <= SHARD_INLINE_CTRL_CAP {
            inline_ctrl.as_ptr()
        } else {
            ctrl.as_ptr()
        };
        let mask: usize = cap - 1;
        let group_mask: usize = mask & !CTRL_GROUP_MASK;
        let h2: u8 = Self::h2_tag(hash);
        let mut group: usize = (hash as usize) & group_mask;
        loop {
            let group_vec: CtrlGroup = unsafe { Self::load_ctrl_group(ctrl_ptr, group) };
            let mut matches: CtrlMask = Self::match_byte_group(group_vec, h2);
            while matches != 0 {
                let idx: usize = group + ((matches.trailing_zeros() >> CTRL_LANE_SHIFT) as usize);
                matches &= matches - 1;
                let slot: &ShardSlot<K> = unsafe { slots.get_unchecked(idx).assume_init_ref() };
                if slot.key.get_hash() == hash && eq_key(slot.key.get_key(), key) {
                    return Some(if padded.is_empty() {
                        &slot.entry
                    } else {
                        unsafe { padded.get_unchecked(idx).get_entry() }
                    });
                }
            }
            if Self::match_empty_group(group_vec) != 0 {
                return None;
            }
            group = (group + CTRL_GROUP_WIDTH) & mask;
        }
    }

    /// Looks up `key` using its precomputed 64-bit `hash` with 16-byte SIMD/SWAR control group probing.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit hash of `key`.
    /// - `&Q` - Borrowed key reference.
    ///
    /// # Returns
    ///
    /// - `Option<&KeyEntry>` - Matching entry reference if present.
    #[inline(always)]
    pub(crate) fn get_by_hash<Q>(&self, hash: u64, key: &Q) -> Option<&KeyEntry>
    where
        K: Borrow<Q>,
        Q: Eq + ?Sized,
    {
        self.get_by_hash_with(hash, key, |stored: &K, query: &Q| stored.borrow() == query)
    }

    /// Rebuilds the co-located overflow open-addressing table at power-of-two capacity `new_cap`.
    ///
    /// # Arguments
    ///
    /// - `usize` - New power-of-two slot capacity (`>= SHARD_MAP_MIN_CAP`).
    fn rehash(&mut self, new_cap: usize) {
        let padded: bool = self.is_padded();
        let old_cap: usize = self.get_cap();
        let old_inline: [u8; SHARD_INLINE_CTRL_CAP] = *self.get_mut_inline_ctrl();
        let old_ctrl_box: Box<[u8]> = mem::replace(self.get_mut_ctrl(), Box::new([]));
        let old_ctrl: &[u8] = if old_cap <= SHARD_INLINE_CTRL_CAP {
            &old_inline[..old_cap]
        } else {
            &old_ctrl_box
        };
        let mut new_inline: [u8; SHARD_INLINE_CTRL_CAP] = [SLOT_EMPTY; SHARD_INLINE_CTRL_CAP];
        let mut new_ctrl_vec: Vec<u8> = if new_cap <= SHARD_INLINE_CTRL_CAP {
            Vec::new()
        } else {
            vec![SLOT_EMPTY; new_cap]
        };
        let mut new_slots: Vec<MaybeUninit<ShardSlot<K>>> = Vec::with_capacity(new_cap);
        unsafe {
            new_slots.set_len(new_cap);
        }
        let new_padded_box: Box<[PaddedKeyEntry]> = if padded {
            unsafe { Box::<[PaddedKeyEntry]>::new_zeroed_slice(new_cap).assume_init() }
        } else {
            Box::new([])
        };
        let mask: usize = new_cap - 1;
        let group_mask: usize = mask & !CTRL_GROUP_MASK;
        let old_slots: Box<[MaybeUninit<ShardSlot<K>>]> =
            mem::replace(self.get_mut_slots(), new_slots.into_boxed_slice());
        let old_padded: Box<[PaddedKeyEntry]> = mem::replace(self.get_mut_padded(), new_padded_box);
        let new_ctrl_slice: &mut [u8] = if new_cap <= SHARD_INLINE_CTRL_CAP {
            &mut new_inline[..new_cap]
        } else {
            &mut new_ctrl_vec
        };
        let mut old_group: usize = 0;
        while old_group < old_cap {
            let old_group_vec: CtrlGroup =
                unsafe { Self::load_ctrl_group(old_ctrl.as_ptr(), old_group) };
            let mut occ: CtrlMask = Self::match_occupied_group(old_group_vec);
            while occ != 0 {
                let old_idx: usize =
                    old_group + ((occ.trailing_zeros() >> CTRL_LANE_SHIFT) as usize);
                let old_slot: ShardSlot<K> =
                    unsafe { old_slots.get_unchecked(old_idx).assume_init_read() };
                let entry: KeyEntry = if padded {
                    let prev: &KeyEntry = old_padded[old_idx].get_entry();
                    KeyEntry::new(
                        prev.get_state().load(Ordering::Relaxed),
                        prev.load_last_seen_ns(),
                    )
                } else {
                    old_slot.entry
                };
                let hash: u64 = old_slot.key.get_hash();
                let h2: u8 = Self::h2_tag(hash);
                let mut group: usize = (hash as usize) & group_mask;
                loop {
                    let group_vec: CtrlGroup =
                        unsafe { Self::load_ctrl_group(new_ctrl_slice.as_ptr(), group) };
                    let empty_mask: CtrlMask = Self::match_empty_group(group_vec);
                    if empty_mask != 0 {
                        let idx: usize =
                            group + ((empty_mask.trailing_zeros() >> CTRL_LANE_SHIFT) as usize);
                        new_ctrl_slice[idx] = h2;
                        self.write_slot_at(idx, old_slot.key, entry);
                        break;
                    }
                    group = (group + CTRL_GROUP_WIDTH) & mask;
                }
                occ &= occ - 1;
            }
            old_group += CTRL_GROUP_WIDTH;
        }
        *self.get_mut_inline_ctrl() = new_inline;
        *self.get_mut_ctrl() = new_ctrl_vec.into_boxed_slice();
        self.set_cap(new_cap);
        self.set_tombstones(0);
    }

    /// Inserts `(hash, key, entry)`, placing the first two uncontended keys inline before allocating overflow storage.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit hash of `key`.
    /// - `K` - Owned key value.
    /// - `KeyEntry` - Per-key atomic rate-limit state.
    pub(crate) fn insert_with_hash(&mut self, hash: u64, key: K, entry: KeyEntry) {
        if !self.is_padded() && self.get_inline_len() < SHARD_INLINE_SLOTS {
            let Self {
                inline_len,
                inline_slots,
                len,
                ..
            } = self;
            let idx: usize = *inline_len as usize;
            let _: &mut ShardSlot<K> =
                unsafe { inline_slots.get_unchecked_mut(idx) }.write(ShardSlot {
                    key: ShardKey::new(hash, key),
                    entry,
                });
            *inline_len = (idx + 1) as u8;
            *len += 1;
            return;
        }
        let table_len: usize = self.len() - self.get_inline_len();
        let mut cap: usize = self.get_ctrl().len();
        if cap == 0 {
            self.rehash(SHARD_MAP_MIN_CAP);
            cap = SHARD_MAP_MIN_CAP;
        } else if (table_len + self.get_tombstones() + 1) * 8 >= cap * 7 {
            let next_cap: usize = if (table_len + 1) * 2 <= cap {
                cap
            } else {
                cap * 2
            };
            self.rehash(next_cap);
            cap = next_cap;
        }
        let mask: usize = cap - 1;
        let group_mask: usize = mask & !CTRL_GROUP_MASK;
        let h2: u8 = Self::h2_tag(hash);
        let mut group: usize = (hash as usize) & group_mask;
        loop {
            let group_vec: CtrlGroup =
                unsafe { Self::load_ctrl_group(self.get_ctrl().as_ptr(), group) };
            let free_mask: CtrlMask = Self::match_byte_group(group_vec, SLOT_TOMBSTONE)
                | Self::match_empty_group(group_vec);
            if free_mask != 0 {
                let idx: usize = group + ((free_mask.trailing_zeros() >> CTRL_LANE_SHIFT) as usize);
                if self.get_ctrl()[idx] == SLOT_TOMBSTONE {
                    let next_tombs: usize = self.get_tombstones() - 1;
                    self.set_tombstones(next_tombs);
                }
                self.get_mut_ctrl_slice()[idx] = h2;
                self.write_slot_at(idx, ShardKey::new(hash, key), entry);
                let next_len: usize = self.len() + 1;
                self.set_len(next_len);
                return;
            }
            group = (group + CTRL_GROUP_WIDTH) & mask;
        }
    }

    /// Removes `key` by precomputed 64-bit `hash`, returning `true` when found.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit hash of `key`.
    /// - `&Q` - Borrowed key reference.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the entry existed and was removed.
    pub(crate) fn remove_by_hash<Q>(&mut self, hash: u64, key: &Q) -> bool
    where
        K: Borrow<Q>,
        Q: Eq + ?Sized,
    {
        let inline_n: usize = self.get_inline_len();
        let mut i: usize = 0;
        while i < inline_n {
            let matched: bool = {
                let Self { inline_slots, .. } = self;
                let slot: &ShardSlot<K> =
                    unsafe { inline_slots.get_unchecked(i).assume_init_ref() };
                slot.key.get_hash() == hash && slot.key.get_key().borrow() == key
            };
            if matched {
                self.remove_inline_at(i);
                return true;
            }
            i += 1;
        }
        let cap: usize = self.get_ctrl().len();
        if cap == 0 {
            return false;
        }
        let mask: usize = cap - 1;
        let group_mask: usize = mask & !CTRL_GROUP_MASK;
        let h2: u8 = Self::h2_tag(hash);
        let mut group: usize = (hash as usize) & group_mask;
        loop {
            let group_vec: CtrlGroup =
                unsafe { Self::load_ctrl_group(self.get_ctrl().as_ptr(), group) };
            let mut matches: CtrlMask = Self::match_byte_group(group_vec, h2);
            while matches != 0 {
                let idx: usize = group + ((matches.trailing_zeros() >> CTRL_LANE_SHIFT) as usize);
                matches &= matches - 1;
                let slot: &ShardSlot<K> =
                    unsafe { self.get_slots().get_unchecked(idx).assume_init_ref() };
                if slot.key.get_hash() == hash && slot.key.get_key().borrow() == key {
                    self.clear_slot_at(idx);
                    return true;
                }
            }
            if Self::match_empty_group(group_vec) != 0 {
                return false;
            }
            group = (group + CTRL_GROUP_WIDTH) & mask;
        }
    }

    /// Returns `true` when at least one entry in this shard is idle using a hoisted time unit.
    ///
    /// # Arguments
    ///
    /// - `&RateLimitPolicy` - Active rate-limiting policy.
    /// - `u64` - Precomputed time unit from [`RateLimitPolicy::precompute_idle_unit`].
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when one or more inline or table entries are idle.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn has_idle_precomputed(&self, policy: &RateLimitPolicy, unit: u64) -> bool {
        let inline_len: usize = self.get_inline_len();
        let Self { inline_slots, .. } = self;
        let ctrl: &[u8] = self.get_ctrl();
        let cap: usize = ctrl.len();
        match policy {
            RateLimitPolicy::Gcra(_) => {
                let mut i: usize = 0;
                while i < inline_len {
                    let slot: &ShardSlot<K> =
                        unsafe { inline_slots.get_unchecked(i).assume_init_ref() };
                    if slot.entry.get_state().load(Ordering::Relaxed) <= unit {
                        return true;
                    }
                    i += 1;
                }
                let ctrl_ptr: *const u8 = ctrl.as_ptr();
                let mut group: usize = 0;
                while group < cap {
                    let group_vec: CtrlGroup = unsafe { Self::load_ctrl_group(ctrl_ptr, group) };
                    let mut occ: CtrlMask = Self::match_occupied_group(group_vec);
                    while occ != 0 {
                        let idx: usize =
                            group + ((occ.trailing_zeros() >> CTRL_LANE_SHIFT) as usize);
                        if self.entry_at(idx).get_state().load(Ordering::Relaxed) <= unit {
                            return true;
                        }
                        occ &= occ - 1;
                    }
                    group += CTRL_GROUP_WIDTH;
                }
                false
            }
            RateLimitPolicy::FixedWindow(cfg) => {
                let mut i: usize = 0;
                while i < inline_len {
                    let slot: &ShardSlot<K> =
                        unsafe { inline_slots.get_unchecked(i).assume_init_ref() };
                    if FixedWindowCell::is_idle_atomic_at(slot.entry.get_state(), cfg, unit) {
                        return true;
                    }
                    i += 1;
                }
                let ctrl_ptr: *const u8 = ctrl.as_ptr();
                let mut group: usize = 0;
                while group < cap {
                    let group_vec: CtrlGroup = unsafe { Self::load_ctrl_group(ctrl_ptr, group) };
                    let mut occ: CtrlMask = Self::match_occupied_group(group_vec);
                    while occ != 0 {
                        let idx: usize =
                            group + ((occ.trailing_zeros() >> CTRL_LANE_SHIFT) as usize);
                        if FixedWindowCell::is_idle_atomic_at(
                            self.entry_at(idx).get_state(),
                            cfg,
                            unit,
                        ) {
                            return true;
                        }
                        occ &= occ - 1;
                    }
                    group += CTRL_GROUP_WIDTH;
                }
                false
            }
            RateLimitPolicy::TokenBucket(cfg) => {
                let mut i: usize = 0;
                while i < inline_len {
                    let slot: &ShardSlot<K> =
                        unsafe { inline_slots.get_unchecked(i).assume_init_ref() };
                    if TokenBucketCell::is_idle_atomic_at(slot.entry.get_state(), cfg, unit) {
                        return true;
                    }
                    i += 1;
                }
                let ctrl_ptr: *const u8 = ctrl.as_ptr();
                let mut group: usize = 0;
                while group < cap {
                    let group_vec: CtrlGroup = unsafe { Self::load_ctrl_group(ctrl_ptr, group) };
                    let mut occ: CtrlMask = Self::match_occupied_group(group_vec);
                    while occ != 0 {
                        let idx: usize =
                            group + ((occ.trailing_zeros() >> CTRL_LANE_SHIFT) as usize);
                        if TokenBucketCell::is_idle_atomic_at(
                            self.entry_at(idx).get_state(),
                            cfg,
                            unit,
                        ) {
                            return true;
                        }
                        occ &= occ - 1;
                    }
                    group += CTRL_GROUP_WIDTH;
                }
                false
            }
        }
    }

    /// Returns `true` when at least one entry in this shard has `last_seen_ns < cutoff_ns`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Exclusive nanosecond cutoff timestamp.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when one or more inline or table entries are older than `cutoff_ns`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn has_older_than(&self, cutoff_ns: u64) -> bool {
        let inline_len: usize = self.get_inline_len();
        let Self { inline_slots, .. } = self;
        let mut i: usize = 0;
        while i < inline_len {
            let slot: &ShardSlot<K> = unsafe { inline_slots.get_unchecked(i).assume_init_ref() };
            if slot.entry.load_last_seen_ns() < cutoff_ns {
                return true;
            }
            i += 1;
        }
        let ctrl: &[u8] = self.get_ctrl();
        let cap: usize = ctrl.len();
        let ctrl_ptr: *const u8 = ctrl.as_ptr();
        let mut group: usize = 0;
        while group < cap {
            let group_vec: CtrlGroup = unsafe { Self::load_ctrl_group(ctrl_ptr, group) };
            let mut occ: CtrlMask = Self::match_occupied_group(group_vec);
            while occ != 0 {
                let idx: usize = group + ((occ.trailing_zeros() >> CTRL_LANE_SHIFT) as usize);
                if self.entry_at(idx).load_last_seen_ns() < cutoff_ns {
                    return true;
                }
                occ &= occ - 1;
            }
            group += CTRL_GROUP_WIDTH;
        }
        false
    }

    /// Evicts all idle entries according to `policy` using a hoisted time unit, returning the evicted count.
    ///
    /// # Arguments
    ///
    /// - `&RateLimitPolicy` - Active rate-limiting policy.
    /// - `u64` - Precomputed time unit from [`RateLimitPolicy::precompute_idle_unit`].
    ///
    /// # Returns
    ///
    /// - `usize` - Number of idle entries removed.
    pub(crate) fn retain_active_precomputed(
        &mut self,
        policy: &RateLimitPolicy,
        unit: u64,
    ) -> usize {
        let mut removed: usize = 0;
        let cap: usize = self.get_ctrl().len();
        let mut table_removed: usize = 0;
        match policy {
            RateLimitPolicy::Gcra(_) => {
                let mut i: usize = 0;
                while i < self.get_inline_len() {
                    let is_idle: bool = {
                        let Self { inline_slots, .. } = self;
                        let slot: &ShardSlot<K> =
                            unsafe { inline_slots.get_unchecked(i).assume_init_ref() };
                        slot.entry.get_state().load(Ordering::Relaxed) <= unit
                    };
                    if is_idle {
                        self.remove_inline_at(i);
                        removed += 1;
                    } else {
                        i += 1;
                    }
                }
                let ctrl_ptr: *mut u8 = self.get_mut_ctrl_slice().as_mut_ptr();
                let mut group: usize = 0;
                while group < cap {
                    let group_vec: CtrlGroup = unsafe { Self::load_ctrl_group(ctrl_ptr, group) };
                    let mut occ: CtrlMask = Self::match_occupied_group(group_vec);
                    while occ != 0 {
                        let idx: usize =
                            group + ((occ.trailing_zeros() >> CTRL_LANE_SHIFT) as usize);
                        if self.entry_at(idx).get_state().load(Ordering::Relaxed) <= unit {
                            unsafe {
                                *ctrl_ptr.add(idx) = SLOT_TOMBSTONE;
                                self.get_mut_slots()
                                    .get_unchecked_mut(idx)
                                    .assume_init_drop();
                            }
                            table_removed += 1;
                        }
                        occ &= occ - 1;
                    }
                    group += CTRL_GROUP_WIDTH;
                }
            }
            RateLimitPolicy::FixedWindow(cfg) => {
                let mut i: usize = 0;
                while i < self.get_inline_len() {
                    let is_idle: bool = {
                        let Self { inline_slots, .. } = self;
                        let slot: &ShardSlot<K> =
                            unsafe { inline_slots.get_unchecked(i).assume_init_ref() };
                        FixedWindowCell::is_idle_atomic_at(slot.entry.get_state(), cfg, unit)
                    };
                    if is_idle {
                        self.remove_inline_at(i);
                        removed += 1;
                    } else {
                        i += 1;
                    }
                }
                let ctrl_ptr: *mut u8 = self.get_mut_ctrl_slice().as_mut_ptr();
                let mut group: usize = 0;
                while group < cap {
                    let group_vec: CtrlGroup = unsafe { Self::load_ctrl_group(ctrl_ptr, group) };
                    let mut occ: CtrlMask = Self::match_occupied_group(group_vec);
                    while occ != 0 {
                        let idx: usize =
                            group + ((occ.trailing_zeros() >> CTRL_LANE_SHIFT) as usize);
                        if FixedWindowCell::is_idle_atomic_at(
                            self.entry_at(idx).get_state(),
                            cfg,
                            unit,
                        ) {
                            unsafe {
                                *ctrl_ptr.add(idx) = SLOT_TOMBSTONE;
                                self.get_mut_slots()
                                    .get_unchecked_mut(idx)
                                    .assume_init_drop();
                            }
                            table_removed += 1;
                        }
                        occ &= occ - 1;
                    }
                    group += CTRL_GROUP_WIDTH;
                }
            }
            RateLimitPolicy::TokenBucket(cfg) => {
                let mut i: usize = 0;
                while i < self.get_inline_len() {
                    let is_idle: bool = {
                        let Self { inline_slots, .. } = self;
                        let slot: &ShardSlot<K> =
                            unsafe { inline_slots.get_unchecked(i).assume_init_ref() };
                        TokenBucketCell::is_idle_atomic_at(slot.entry.get_state(), cfg, unit)
                    };
                    if is_idle {
                        self.remove_inline_at(i);
                        removed += 1;
                    } else {
                        i += 1;
                    }
                }
                let ctrl_ptr: *mut u8 = self.get_mut_ctrl_slice().as_mut_ptr();
                let mut group: usize = 0;
                while group < cap {
                    let group_vec: CtrlGroup = unsafe { Self::load_ctrl_group(ctrl_ptr, group) };
                    let mut occ: CtrlMask = Self::match_occupied_group(group_vec);
                    while occ != 0 {
                        let idx: usize =
                            group + ((occ.trailing_zeros() >> CTRL_LANE_SHIFT) as usize);
                        if TokenBucketCell::is_idle_atomic_at(
                            self.entry_at(idx).get_state(),
                            cfg,
                            unit,
                        ) {
                            unsafe {
                                *ctrl_ptr.add(idx) = SLOT_TOMBSTONE;
                                self.get_mut_slots()
                                    .get_unchecked_mut(idx)
                                    .assume_init_drop();
                            }
                            table_removed += 1;
                        }
                        occ &= occ - 1;
                    }
                    group += CTRL_GROUP_WIDTH;
                }
            }
        }
        if table_removed > 0 {
            let next_len: usize = self.len() - table_removed;
            self.set_len(next_len);
            if next_len == self.get_inline_len() {
                self.get_mut_ctrl_slice().fill(SLOT_EMPTY);
                self.set_tombstones(0);
            } else {
                let next_tombs: usize = self.get_tombstones() + table_removed;
                self.set_tombstones(next_tombs);
            }
        }
        removed + table_removed
    }

    /// Evicts all idle entries according to `policy` at `now_ns`, returning the evicted count.
    ///
    /// # Arguments
    ///
    /// - `&RateLimitPolicy` - Active rate-limiting policy.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of idle entries removed.
    pub(crate) fn retain_active(&mut self, policy: &RateLimitPolicy, now_ns: u64) -> usize {
        let unit: u64 = policy.precompute_idle_unit(now_ns);
        self.retain_active_precomputed(policy, unit)
    }

    /// Evicts entries whose `last_seen_ns` is strictly earlier than `cutoff_ns`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Exclusive nanosecond cutoff timestamp.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of stale entries removed.
    pub(crate) fn retain_newer_than(&mut self, cutoff_ns: u64) -> usize {
        let mut removed: usize = 0;
        let mut i: usize = 0;
        while i < self.get_inline_len() {
            let is_stale: bool = {
                let Self { inline_slots, .. } = self;
                let slot: &ShardSlot<K> =
                    unsafe { inline_slots.get_unchecked(i).assume_init_ref() };
                slot.entry.load_last_seen_ns() < cutoff_ns
            };
            if is_stale {
                self.remove_inline_at(i);
                removed += 1;
            } else {
                i += 1;
            }
        }
        let cap: usize = self.get_ctrl().len();
        let mut table_removed: usize = 0;
        let ctrl_ptr: *mut u8 = self.get_mut_ctrl_slice().as_mut_ptr();
        let mut group: usize = 0;
        while group < cap {
            let group_vec: CtrlGroup = unsafe { Self::load_ctrl_group(ctrl_ptr, group) };
            let mut occ: CtrlMask = Self::match_occupied_group(group_vec);
            while occ != 0 {
                let idx: usize = group + ((occ.trailing_zeros() >> CTRL_LANE_SHIFT) as usize);
                if self.entry_at(idx).load_last_seen_ns() < cutoff_ns {
                    unsafe {
                        *ctrl_ptr.add(idx) = SLOT_TOMBSTONE;
                        self.get_mut_slots()
                            .get_unchecked_mut(idx)
                            .assume_init_drop();
                    }
                    table_removed += 1;
                }
                occ &= occ - 1;
            }
            group += CTRL_GROUP_WIDTH;
        }
        if table_removed > 0 {
            let next_len: usize = self.len() - table_removed;
            self.set_len(next_len);
            if next_len == self.get_inline_len() {
                self.get_mut_ctrl_slice().fill(SLOT_EMPTY);
                self.set_tombstones(0);
            } else {
                let next_tombs: usize = self.get_tombstones() + table_removed;
                self.set_tombstones(next_tombs);
            }
        }
        removed + table_removed
    }

    /// Evicts the least-recently-used entry in place, scanning inline slots and using O(1) bounded SIMD clock sampling on large shards.
    pub(crate) fn evict_oldest(&mut self) {
        let mut oldest_inline: bool = false;
        let mut oldest_idx: usize = 0;
        let mut oldest_ts: u64 = u64::MAX;
        let inline_n: usize = self.get_inline_len();
        let mut i: usize = 0;
        while i < inline_n {
            let ts: u64 = {
                let Self { inline_slots, .. } = self;
                unsafe { inline_slots.get_unchecked(i).assume_init_ref() }
                    .entry
                    .load_last_seen_ns()
            };
            if ts <= oldest_ts {
                oldest_ts = ts;
                oldest_idx = i;
                oldest_inline = true;
            }
            i += 1;
        }
        let table_len: usize = self.len() - inline_n;
        if table_len > 0 {
            let cap: usize = self.get_ctrl().len();
            let mask: usize = cap - 1;
            if cap <= EVICT_FULL_SCAN_THRESHOLD {
                let mut group: usize = 0;
                while group < cap {
                    let group_vec: CtrlGroup =
                        unsafe { Self::load_ctrl_group(self.get_ctrl().as_ptr(), group) };
                    let mut occ: CtrlMask = Self::match_occupied_group(group_vec);
                    while occ != 0 {
                        let idx: usize =
                            group + ((occ.trailing_zeros() >> CTRL_LANE_SHIFT) as usize);
                        let ts: u64 = self.entry_at(idx).load_last_seen_ns();
                        if ts <= oldest_ts {
                            oldest_ts = ts;
                            oldest_idx = idx;
                            oldest_inline = false;
                        }
                        occ &= occ - 1;
                    }
                    group += CTRL_GROUP_WIDTH;
                }
            } else {
                let mut group: usize = self.get_evict_cursor() & mask & !CTRL_GROUP_MASK;
                let target: usize = EVICT_SAMPLE_LIMIT.min(table_len);
                let mut sampled: usize = 0;
                while sampled < target {
                    let group_vec: CtrlGroup =
                        unsafe { Self::load_ctrl_group(self.get_ctrl().as_ptr(), group) };
                    let mut occ: CtrlMask = Self::match_occupied_group(group_vec);
                    while occ != 0 {
                        let idx: usize =
                            group + ((occ.trailing_zeros() >> CTRL_LANE_SHIFT) as usize);
                        let ts: u64 = self.entry_at(idx).load_last_seen_ns();
                        if ts <= oldest_ts {
                            oldest_ts = ts;
                            oldest_idx = idx;
                            oldest_inline = false;
                        }
                        sampled += 1;
                        occ &= occ - 1;
                    }
                    group = (group + CTRL_GROUP_WIDTH) & mask;
                }
                self.set_evict_cursor(group);
            }
        }
        if oldest_inline {
            self.remove_inline_at(oldest_idx);
        } else {
            self.clear_slot_at(oldest_idx);
        }
    }

    /// Removes all inline and overflow entries while retaining allocated slot capacity.
    pub(crate) fn clear(&mut self) {
        let inline_n: usize = self.get_inline_len();
        if inline_n > 0 {
            let Self {
                inline_len,
                inline_slots,
                ..
            } = self;
            if mem::needs_drop::<K>() {
                let mut i: usize = 0;
                while i < inline_n {
                    unsafe {
                        inline_slots.get_unchecked_mut(i).assume_init_drop();
                    }
                    i += 1;
                }
            }
            *inline_len = 0;
        }
        let table_len: usize = self.len() - inline_n;
        let cap: usize = self.get_ctrl().len();
        if cap > 0 {
            if mem::needs_drop::<K>() && table_len > 0 {
                let mut group: usize = 0;
                while group < cap {
                    let group_vec: CtrlGroup =
                        unsafe { Self::load_ctrl_group(self.get_ctrl().as_ptr(), group) };
                    let mut occ: CtrlMask = Self::match_occupied_group(group_vec);
                    while occ != 0 {
                        let idx: usize =
                            group + ((occ.trailing_zeros() >> CTRL_LANE_SHIFT) as usize);
                        unsafe {
                            self.get_mut_slots()
                                .get_unchecked_mut(idx)
                                .assume_init_drop();
                        }
                        occ &= occ - 1;
                    }
                    group += CTRL_GROUP_WIDTH;
                }
            }
            self.get_mut_ctrl_slice().fill(SLOT_EMPTY);
        }
        self.set_len(0);
        self.set_tombstones(0);
    }
}

/// Drops all live initialized `ShardKey<K>` entries inside `ShardMap` before freeing storage.
impl<K> Drop for ShardMap<K> {
    /// Drops initialized key slots tracked by `ctrl`.
    fn drop(&mut self) {
        if self.len() > 0 {
            self.clear();
        }
    }
}

/// Construction and consumption helpers for `LeaseState`.
impl<K> LeaseState<K> {
    /// Creates an inactive zeroed `LeaseState`.
    ///
    /// # Returns
    ///
    /// - `Self` - Inactive thread-private lease state.
    #[inline(always)]
    pub(crate) const fn empty() -> Self {
        Self {
            anchor_ns: 0,
            valid_span_ns: 0,
            base_remaining: 0,
            reset_after_ns: 0,
            lease_word: 0,
            global_epoch: 0,
            key: MaybeUninit::uninit(),
        }
    }

    /// Computes the adaptive per-thread lease batch size scaled to `limit` within `32..=512`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Policy burst or window capacity (`>= LEASE_MIN_CAPACITY`).
    ///
    /// # Returns
    ///
    /// - `u64` - Unit-cost permit count debited per lease refill.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) const fn lease_batch_size(limit: u64) -> u64 {
        let scaled: u64 = limit >> 6;
        if scaled < LEASE_BATCH_SIZE {
            LEASE_BATCH_SIZE
        } else if scaled > LEASE_MAX_BATCH_SIZE {
            LEASE_MAX_BATCH_SIZE
        } else {
            scaled
        }
    }

    /// Attempts to consume 1 unit from this thread-private lease without touching any shard lock or atomic
    /// using an explicit key-equality predicate.
    ///
    /// # Arguments
    ///
    /// - `u32` - Observed low 32 bits of limiter `global_epoch`.
    /// - `&Q` - Borrowed lookup key.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    /// - `u64` - Policy burst or window limit.
    /// - `E` - Fast key-equality predicate comparing a stored `&K` against `&Q`.
    ///
    /// # Returns
    ///
    /// - `Option<RateLimitDecision>` - Admitted decision if a cached permit was consumed.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn try_consume_prelock_with<Q, E>(
        &mut self,
        target_epoch: u32,
        lookup_key: &Q,
        now_ns: u64,
        limit: u64,
        eq_key: E,
    ) -> Option<RateLimitDecision>
    where
        K: Borrow<Q>,
        Q: Eq + ?Sized,
        E: Copy + Fn(&K, &Q) -> bool,
    {
        let Self {
            anchor_ns,
            valid_span_ns,
            base_remaining,
            reset_after_ns,
            lease_word,
            global_epoch,
            key,
        } = self;
        let word: u32 = *lease_word;
        let rem: u32 = word & LEASE_WORD_REM_MASK;
        let elapsed: u64 = now_ns.wrapping_sub(*anchor_ns);
        let meta_hit: bool =
            (rem > 0) & (*global_epoch == target_epoch) & (elapsed < *valid_span_ns);
        if meta_hit && eq_key(unsafe { key.assume_init_ref() }, lookup_key) {
            let next_rem: u32 = rem - 1;
            *lease_word = word - 1;
            let rem_units: u64 = *base_remaining + u64::from(next_rem);
            let reset_ns: u64 = if (word & LEASE_WORD_EXACT_RESET) != 0 {
                *valid_span_ns - elapsed
            } else {
                *reset_after_ns
            };
            return Some(RateLimitDecision::new(true, rem_units, reset_ns, 0, limit));
        }
        None
    }

    /// Returns whether this thread slot currently holds any active hot-key lease binding.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `LEASE_WORD_BOUND` is set.
    #[inline(always)]
    pub(crate) fn has_binding(&self) -> bool {
        let Self { lease_word, .. } = self;
        (*lease_word & LEASE_WORD_BOUND) != 0
    }

    /// Returns whether this lease still holds unconsumed permits valid at `now_ns`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when unconsumed permits remain within the lease's validity window.
    #[inline(always)]
    pub(crate) fn is_live_at(&self, now_ns: u64) -> bool {
        let Self {
            anchor_ns,
            valid_span_ns,
            lease_word,
            ..
        } = self;
        ((*lease_word & LEASE_WORD_REM_MASK) > 0)
            & (now_ns.wrapping_sub(*anchor_ns) < *valid_span_ns)
    }

    /// Returns whether this bound lease matches `lookup_key` for in-place refill across epochs.
    ///
    /// # Safety
    ///
    /// - Caller must guarantee `self.has_binding()` (established by a non-zero matching hash tag).
    ///
    /// # Arguments
    ///
    /// - `&Q` - Borrowed lookup key.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when this slot's bound key equals `lookup_key`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) unsafe fn is_bound_to<Q>(&self, lookup_key: &Q) -> bool
    where
        K: Borrow<Q>,
        Q: Eq + ?Sized,
    {
        let Self { key, .. } = self;
        unsafe { key.assume_init_ref() }.borrow() == lookup_key
    }

    /// Refills a batched permit lease under contention or falls back to an exact single-unit debit.
    ///
    /// # Arguments
    ///
    /// - `&RateLimitPolicy` - Active rate-limiting policy.
    /// - `&KeyEntry` - Contended per-key atomic entry.
    /// - `u32` - Current low 32 bits of limiter `global_epoch`.
    /// - `&Q` - Borrowed lookup key cloned only when binding a new key into this slot.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    /// - `M` - Constructor materializing an owned key when binding a new slot.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision for the triggering unit-cost request.
    #[cold]
    #[inline(never)]
    pub(crate) fn refill_or_exact<Q, M>(
        &mut self,
        policy: &RateLimitPolicy,
        entry: &KeyEntry,
        target_epoch: u32,
        lookup_key: &Q,
        now_ns: u64,
        make_owned: M,
    ) -> RateLimitDecision
    where
        K: Borrow<Q>,
        Q: Eq + ?Sized,
        M: FnOnce(&Q) -> K,
    {
        let Self {
            anchor_ns,
            valid_span_ns,
            base_remaining,
            reset_after_ns,
            lease_word,
            global_epoch,
            key,
        } = self;
        let batch_size: u64 = Self::lease_batch_size(policy.limit());
        let batch_decision: RateLimitDecision =
            policy.check_n_atomic(entry.get_state(), now_ns, batch_size);
        entry.touch(now_ns);
        let was_bound: bool = (*lease_word & LEASE_WORD_BOUND) != 0;
        if batch_decision.is_allowed() {
            let is_fixed_window: bool = matches!(policy, RateLimitPolicy::FixedWindow(_));
            let batch_rem: u64 = batch_decision.get_remaining();
            let batch_reset: u64 = batch_decision.get_reset_after_ns();
            let extra: u32 = (batch_size - 1) as u32;
            let same_binding: bool =
                was_bound && (unsafe { key.assume_init_ref() }.borrow() == lookup_key);
            if !same_binding {
                if was_bound {
                    unsafe {
                        key.assume_init_drop();
                    }
                }
                let _: &mut K = key.write(make_owned(lookup_key));
            }
            let exact_bit: u32 = if is_fixed_window {
                LEASE_WORD_EXACT_RESET
            } else {
                0
            };
            *global_epoch = target_epoch;
            *lease_word = exact_bit | LEASE_WORD_BOUND | extra;
            *anchor_ns = now_ns;
            let valid_until: u64 = if is_fixed_window {
                now_ns.saturating_add(batch_reset)
            } else {
                now_ns.saturating_add(LEASE_MAX_DRIFT_NS)
            };
            *valid_span_ns = valid_until - now_ns;
            *base_remaining = batch_rem;
            *reset_after_ns = batch_reset;
            return RateLimitDecision::new(
                true,
                batch_rem + u64::from(extra),
                batch_reset,
                0,
                batch_decision.get_limit(),
            );
        }
        if was_bound {
            unsafe {
                key.assume_init_drop();
            }
        }
        *lease_word = 0;
        *global_epoch = 0;
        policy.check_n_atomic(entry.get_state(), now_ns, 1)
    }
}

/// Drops any owned key cached inside an active `LeaseState`.
impl<K> Drop for LeaseState<K> {
    /// Releases the cached key when `LEASE_WORD_BOUND` is set.
    #[inline(always)]
    fn drop(&mut self) {
        let Self {
            lease_word, key, ..
        } = self;
        if (*lease_word & LEASE_WORD_BOUND) != 0 {
            unsafe {
                key.assume_init_drop();
            }
        }
    }
}

/// Accessors and way-indexed helpers for `LeaseCache`.
impl<K> LeaseCache<K> {
    /// Returns the raw single-byte lease activity state (`0` = none, `1..=15` = inline mask, `LEASE_MODE_EXT` = extended).
    ///
    /// # Returns
    ///
    /// - `u8` - Current lease activity mode byte.
    #[inline(always)]
    pub(crate) fn mode(&self) -> u8 {
        let Self { active_mask, .. } = self;
        *active_mask
    }

    /// Extracts a non-zero 32-bit hash tag orthogonal to the low extended-table set index bits.
    ///
    /// # Arguments
    ///
    /// - `u64` - Full 64-bit key hash.
    ///
    /// # Returns
    ///
    /// - `u32` - Non-zero 32-bit tag (`(hash >> 32) | 1`).
    #[inline(always)]
    pub(crate) const fn ext_tag(hash: u64) -> u32 {
        ((hash >> 32) as u32) | 1
    }

    /// Returns mutable access to the extended lease table and its 32-bit hash-tag matrix when `mode == LEASE_MODE_EXT`.
    ///
    /// # Safety
    ///
    /// - Caller must guarantee `self.mode() == LEASE_MODE_EXT` (so `self.ext` and `self.ext_hashes` are `Some`).
    ///
    /// # Returns
    ///
    /// - `(&mut [LeaseState<K>], &mut [[u32; LEASE_CACHE_WAYS]])` - Extended slots and 16-byte hash-tag rows.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) unsafe fn get_mut_ext_parts_unchecked(
        &mut self,
    ) -> (&mut [LeaseState<K>], &mut [[u32; LEASE_CACHE_WAYS]]) {
        let Self {
            ext, ext_hashes, ..
        } = self;
        unsafe {
            (
                ext.as_deref_mut().unwrap_unchecked(),
                ext_hashes.as_deref_mut().unwrap_unchecked(),
            )
        }
    }

    /// Attempts a lock-free pre-shard lease hit inside a 4-way extended set using compact 16-byte `u32` tags.
    ///
    /// # Arguments
    ///
    /// - `&[u32; LEASE_CACHE_WAYS]` - 16-byte 32-bit hash-tag row for the 4 ways.
    /// - `&mut [LeaseState<K>]` - 4-way set slice.
    /// - `(u32, u32, u64, u64)` - Tuple of `(target_tag, target_epoch, now_ns, limit)`.
    /// - `&Q` - Borrowed lookup key.
    /// - `E` - Fast key-equality predicate comparing a stored `&K` against `&Q`.
    ///
    /// # Returns
    ///
    /// - `Option<RateLimitDecision>` - Admitted decision on hot-key lease hit.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn try_consume_in_ext_set_with<Q, E>(
        tags: &[u32; LEASE_CACHE_WAYS],
        set: &mut [LeaseState<K>],
        meta: (u32, u32, u64, u64),
        lookup_key: &Q,
        eq_key: E,
    ) -> Option<RateLimitDecision>
    where
        K: Borrow<Q>,
        Q: Eq + ?Sized,
        E: Copy + Fn(&K, &Q) -> bool,
    {
        let (target_tag, target_epoch, now_ns, limit): (u32, u32, u64, u64) = meta;
        if unsafe { *tags.get_unchecked(0) } == target_tag
            && let Some(decision) = unsafe { set.get_unchecked_mut(0) }.try_consume_prelock_with(
                target_epoch,
                lookup_key,
                now_ns,
                limit,
                eq_key,
            )
        {
            return Some(decision);
        }
        let mut way: usize = 1;
        while way < LEASE_CACHE_WAYS {
            if unsafe { *tags.get_unchecked(way) } == target_tag
                && let Some(decision) = unsafe { set.get_unchecked_mut(way) }
                    .try_consume_prelock_with(target_epoch, lookup_key, now_ns, limit, eq_key)
            {
                return Some(decision);
            }
            way += 1;
        }
        None
    }

    /// Attempts a lock-free pre-shard lease hit inside a 4-way inline set slice using an explicit equality predicate.
    ///
    /// # Arguments
    ///
    /// - `&[u64; LEASE_CACHE_WAYS]` - 32-byte key-hash tag row for the 4 ways.
    /// - `&mut [LeaseState<K>]` - 4-way set slice.
    /// - `(u64, u32, u64, u64)` - Tuple of `(target_hash, target_epoch, now_ns, limit)`.
    /// - `&Q` - Borrowed lookup key.
    /// - `E` - Fast key-equality predicate comparing a stored `&K` against `&Q`.
    ///
    /// # Returns
    ///
    /// - `Option<RateLimitDecision>` - Admitted decision on hot-key lease hit.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn try_consume_in_set_with<Q, E>(
        tags: &[u64; LEASE_CACHE_WAYS],
        set: &mut [LeaseState<K>],
        meta: (u64, u32, u64, u64),
        lookup_key: &Q,
        eq_key: E,
    ) -> Option<RateLimitDecision>
    where
        K: Borrow<Q>,
        Q: Eq + ?Sized,
        E: Copy + Fn(&K, &Q) -> bool,
    {
        let (target_hash, target_epoch, now_ns, limit): (u64, u32, u64, u64) = meta;
        let mut way: usize = 0;
        while way < LEASE_CACHE_WAYS {
            if unsafe { *tags.get_unchecked(way) } == target_hash
                && let Some(decision) = unsafe { set.get_unchecked_mut(way) }
                    .try_consume_prelock_with(target_epoch, lookup_key, now_ns, limit, eq_key)
            {
                return Some(decision);
            }
            way += 1;
        }
        None
    }

    /// Attempts a lock-free pre-shard lease hit across the 4 inline ways using an explicit equality predicate.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit key hash.
    /// - `u32` - Observed low 32 bits of limiter `global_epoch`.
    /// - `&Q` - Borrowed lookup key.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    /// - `u64` - Policy burst or window limit.
    /// - `E` - Fast key-equality predicate comparing a stored `&K` against `&Q`.
    ///
    /// # Returns
    ///
    /// - `Option<RateLimitDecision>` - Admitted decision on hot-key lease hit.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn try_consume_inline_with<Q, E>(
        &mut self,
        target_hash: u64,
        target_epoch: u32,
        lookup_key: &Q,
        now_ns: u64,
        limit: u64,
        eq_key: E,
    ) -> Option<RateLimitDecision>
    where
        K: Borrow<Q>,
        Q: Eq + ?Sized,
        E: Copy + Fn(&K, &Q) -> bool,
    {
        let Self { hashes, slots, .. } = self;
        Self::try_consume_in_set_with(
            hashes,
            slots,
            (
                target_hash | INLINE_TAG_BOUND_BIT,
                target_epoch,
                now_ns,
                limit,
            ),
            lookup_key,
            eq_key,
        )
    }

    /// Finds the active way bound to `(target_tag, lookup_key)` inside a 4-way extended set slice.
    ///
    /// # Arguments
    ///
    /// - `&[u32; LEASE_CACHE_WAYS]` - 16-byte hash-tag row for the 4 ways.
    /// - `&[LeaseState<K>]` - 4-way set slice.
    /// - `u32` - Precomputed 32-bit key hash tag.
    /// - `&Q` - Borrowed lookup key.
    ///
    /// # Returns
    ///
    /// - `Option<usize>` - Matching way index in `0..LEASE_CACHE_WAYS`, or `None`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn find_bound_in_ext_set<Q>(
        tags: &[u32; LEASE_CACHE_WAYS],
        set: &[LeaseState<K>],
        target_tag: u32,
        lookup_key: &Q,
    ) -> Option<usize>
    where
        K: Borrow<Q>,
        Q: Eq + ?Sized,
    {
        let mut way: usize = 0;
        while way < LEASE_CACHE_WAYS {
            if unsafe { *tags.get_unchecked(way) } == target_tag
                && unsafe { set.get_unchecked(way).is_bound_to(lookup_key) }
            {
                return Some(way);
            }
            way += 1;
        }
        None
    }

    /// Finds the active way bound to `(target_hash, lookup_key)` inside a 4-way inline set slice.
    ///
    /// # Arguments
    ///
    /// - `&[u64; LEASE_CACHE_WAYS]` - 32-byte key-hash tag row for the 4 ways.
    /// - `&[LeaseState<K>]` - 4-way set slice.
    /// - `u64` - Precomputed non-zero 64-bit inline key tag.
    /// - `&Q` - Borrowed lookup key.
    ///
    /// # Returns
    ///
    /// - `Option<usize>` - Matching way index in `0..LEASE_CACHE_WAYS`, or `None`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn find_bound_in_set<Q>(
        tags: &[u64; LEASE_CACHE_WAYS],
        set: &[LeaseState<K>],
        target_hash: u64,
        lookup_key: &Q,
    ) -> Option<usize>
    where
        K: Borrow<Q>,
        Q: Eq + ?Sized,
    {
        let mut way: usize = 0;
        while way < LEASE_CACHE_WAYS {
            if unsafe { *tags.get_unchecked(way) } == target_hash
                && unsafe { set.get_unchecked(way).is_bound_to(lookup_key) }
            {
                return Some(way);
            }
            way += 1;
        }
        None
    }

    /// Finds the first way without a live unconsumed lease at `now_ns` inside a 4-way set slice.
    ///
    /// # Arguments
    ///
    /// - `&[LeaseState<K>]` - 4-way set slice.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `Option<usize>` - Available way index in `0..LEASE_CACHE_WAYS`, or `None` if all 4 ways are live.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub(crate) fn find_free_in_set(set: &[LeaseState<K>], now_ns: u64) -> Option<usize> {
        let mut way: usize = 0;
        while way < LEASE_CACHE_WAYS {
            if !unsafe { set.get_unchecked(way) }.is_live_at(now_ns) {
                return Some(way);
            }
            way += 1;
        }
        None
    }

    /// Finds the active inline way bound to `(target_hash, lookup_key)`, if any.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit key hash.
    /// - `&Q` - Borrowed lookup key.
    ///
    /// # Returns
    ///
    /// - `Option<usize>` - Matching way index in `0..LEASE_CACHE_WAYS`, or `None`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn find_bound_way<Q>(&self, target_hash: u64, lookup_key: &Q) -> Option<usize>
    where
        K: Borrow<Q>,
        Q: Eq + ?Sized,
    {
        let Self { hashes, slots, .. } = self;
        Self::find_bound_in_set(
            hashes,
            slots,
            target_hash | INLINE_TAG_BOUND_BIT,
            lookup_key,
        )
    }

    /// Finds the first inline way without a live unconsumed lease at `now_ns`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `Option<usize>` - Available way index in `0..LEASE_CACHE_WAYS`, or `None` if all 4 ways are live.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub(crate) fn find_free_way(&self, now_ns: u64) -> Option<usize> {
        let Self { slots, .. } = self;
        Self::find_free_in_set(slots, now_ns)
    }

    /// Returns a mutable reference to inline lease slot `way`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Way index in `0..LEASE_CACHE_WAYS`.
    ///
    /// # Returns
    ///
    /// - `&mut LeaseState<K>` - Mutable reference to the selected inline lease way.
    #[inline(always)]
    pub(crate) fn slot_mut(&mut self, way: usize) -> &mut LeaseState<K> {
        let Self { slots, .. } = self;
        unsafe { slots.get_unchecked_mut(way) }
    }

    /// Synchronizes `active_mask` bit `way` and inline hash tag branchlessly with `slots[way]`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Way index in `0..LEASE_CACHE_WAYS`.
    /// - `u64` - Key hash to record when the slot is bound.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn sync_way_bit(&mut self, way: usize, key_hash: u64) {
        let Self {
            active_mask,
            hashes,
            slots,
            ..
        } = self;
        let bit: u8 = 1u8 << way;
        let has_binding: bool = unsafe { slots.get_unchecked(way) }.has_binding();
        let active: u8 = u8::from(has_binding);
        *active_mask = (*active_mask & !bit) | (active << way);
        unsafe {
            *hashes.get_unchecked_mut(way) = if has_binding {
                key_hash | INLINE_TAG_BOUND_BIT
            } else {
                0
            };
        }
    }

    /// Lazily allocates the 4096-slot 4-way extended lease table and 16 KiB tag matrix, migrating inline leases.
    ///
    /// # Returns
    ///
    /// - `(&mut [LeaseState<K>], &mut [[u32; LEASE_CACHE_WAYS]])` - Newly allocated extended table and 32-bit hash tags.
    #[cold]
    #[inline(never)]
    pub(crate) fn promote_ext(&mut self) -> (&mut [LeaseState<K>], &mut [[u32; LEASE_CACHE_WAYS]]) {
        let Self {
            active_mask,
            hashes,
            slots,
            ext,
            ext_hashes,
        } = self;
        let mut table: Box<[LeaseState<K>]> =
            unsafe { Box::<[LeaseState<K>]>::new_zeroed_slice(EXT_LEASE_SLOTS).assume_init() };
        let mut tags: Box<[[u32; LEASE_CACHE_WAYS]]> =
            vec![[0u32; LEASE_CACHE_WAYS]; EXT_LEASE_SETS].into_boxed_slice();
        let mut i: usize = 0;
        while i < LEASE_CACHE_WAYS {
            let state: LeaseState<K> = mem::replace(&mut slots[i], LeaseState::empty());
            let key_hash: u64 = hashes[i];
            let set_idx: usize = (key_hash as usize) & EXT_LEASE_SET_MASK;
            let set_base: usize = set_idx * LEASE_CACHE_WAYS;
            let mut w: usize = 0;
            while table[set_base + w].has_binding() {
                w += 1;
            }
            tags[set_idx][w] = Self::ext_tag(key_hash);
            table[set_base + w] = state;
            hashes[i] = 0;
            i += 1;
        }
        *active_mask = LEASE_MODE_EXT;
        (ext.insert(table), ext_hashes.insert(tags))
    }
}

/// Accessors for `ReaderSlot`.
impl<K> ReaderSlot<K> {
    /// Returns a reference to the owner thread token cell.
    ///
    /// # Returns
    ///
    /// - `&AtomicU64` - Owner token reference.
    #[inline(always)]
    pub(crate) fn get_owner_tid(&self) -> &AtomicU64 {
        &self.owner_tid
    }

    /// Returns a reference to the atomic reader nesting depth counter.
    ///
    /// # Returns
    ///
    /// - `&AtomicU32` - Reader count reference.
    #[inline(always)]
    pub(crate) fn get_active(&self) -> &AtomicU32 {
        &self.active
    }

    /// Returns a raw pointer to the thread-private 4-way `LeaseCache`.
    ///
    /// # Returns
    ///
    /// - `*mut LeaseCache<K>` - Mutable pointer owned exclusively by `owner_tid`.
    #[inline(always)]
    pub(crate) fn get_lease_cache_ptr(&self) -> *mut LeaseCache<K> {
        self.leases.get()
    }
}

unsafe impl<K: Send> Send for ReaderSlot<K> {}

unsafe impl<K: Send> Sync for ReaderSlot<K> {}

/// Debug formatting for `ReaderSlot`.
impl<K> fmt::Debug for ReaderSlot<K> {
    /// Formats ownership and reader nesting count without touching the thread-private lease cell.
    ///
    /// # Arguments
    ///
    /// - `&mut fmt::Formatter<'_>` - Target formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting outcome.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReaderSlot")
            .field("owner_tid", &self.get_owner_tid().load(Ordering::Relaxed))
            .field("active", &self.get_active().load(Ordering::Relaxed))
            .finish()
    }
}

/// Accessors for `OverflowReaders`.
impl OverflowReaders {
    /// Creates a zeroed shared overflow reader counter.
    ///
    /// # Returns
    ///
    /// - `Self` - Zeroed overflow counter.
    #[inline(always)]
    pub(crate) const fn new() -> Self {
        Self {
            readers: AtomicU32::new(0),
        }
    }

    /// Returns a reference to the atomic overflow reader counter.
    ///
    /// # Returns
    ///
    /// - `&AtomicU32` - Overflow reader counter reference.
    #[inline(always)]
    pub(crate) fn get_readers(&self) -> &AtomicU32 {
        &self.readers
    }
}

/// Asymmetric zero-RMW reader-side Dekker RW lock operations for `ShardRwLock`.
impl<T> ShardRwLock<T> {
    /// Creates a new unlocked `ShardRwLock` wrapping `value`.
    ///
    /// # Arguments
    ///
    /// - `T` - Protected shard state.
    ///
    /// # Returns
    ///
    /// - `Self` - Unlocked RW lock.
    #[inline(always)]
    pub(crate) const fn new(value: T) -> Self {
        Self {
            writer_flag: AtomicU32::new(0),
            data: UnsafeCell::new(value),
        }
    }

    /// Returns a reference to the exclusive writer flag.
    ///
    /// # Returns
    ///
    /// - `&AtomicU32` - Writer flag reference.
    #[inline(always)]
    pub(crate) fn get_writer_flag(&self) -> &AtomicU32 {
        &self.writer_flag
    }

    /// Returns a reference to the protected `UnsafeCell`.
    ///
    /// # Returns
    ///
    /// - `&UnsafeCell<T>` - Cell reference.
    #[inline(always)]
    pub(crate) fn get_data(&self) -> &UnsafeCell<T> {
        &self.data
    }

    /// Ensures one-time OS registration for expedited asymmetric process-wide memory barriers.
    #[inline(always)]
    pub(crate) fn ensure_asymmetric_barrier_ready() {
        #[cfg(target_os = "linux")]
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        if !LINUX_MEMBARRIER_REGISTERED.swap(true, Ordering::Relaxed) {
            unsafe extern "C" {
                /// Implements the `syscall` operation on [`Self`].
                ///
                /// # Arguments
                ///
                /// - `isize` - A `isize` parameter.
                /// - `...` - A `...` parameter.
                ///
                /// # Returns
                ///
                /// - `isize` - A `isize` value.
                fn syscall(num: isize, ...) -> isize;
            }
            let _: isize = unsafe {
                syscall(
                    SYS_MEMBARRIER,
                    MEMBARRIER_CMD_REGISTER_PRIVATE_EXPEDITED,
                    0i32,
                )
            };
        }
    }

    /// Issues an OS asymmetric process-wide memory barrier on the cold writer path when active.
    #[inline(always)]
    fn issue_asymmetric_writer_barrier() {
        #[cfg(target_os = "linux")]
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        {
            unsafe extern "C" {
                /// Implements the `syscall` operation on [`Self`].
                ///
                /// # Arguments
                ///
                /// - `isize` - A `isize` parameter.
                /// - `...` - A `...` parameter.
                ///
                /// # Returns
                ///
                /// - `isize` - A `isize` value.
                fn syscall(num: isize, ...) -> isize;
            }
            let _: isize =
                unsafe { syscall(SYS_MEMBARRIER, MEMBARRIER_CMD_PRIVATE_EXPEDITED, 0i32) };
        }
        #[cfg(target_os = "windows")]
        {
            #[link(name = "kernel32")]
            unsafe extern "system" {
                /// Implements the `FlushProcessWriteBuffers` operation on [`Self`].
                fn FlushProcessWriteBuffers();
            }
            unsafe {
                FlushProcessWriteBuffers();
            }
        }
        #[cfg(not(target_os = "windows"))]
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        #[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
        atomic::fence(Ordering::SeqCst);
    }

    /// Issues the reader-entry ordering barrier paired with `issue_asymmetric_writer_barrier`.
    #[inline(always)]
    pub(crate) fn reader_entry_barrier() {
        #[cfg(target_os = "linux")]
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        atomic::compiler_fence(Ordering::SeqCst);
        #[cfg(target_os = "windows")]
        atomic::compiler_fence(Ordering::SeqCst);
        #[cfg(not(target_os = "windows"))]
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        #[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
        atomic::fence(Ordering::SeqCst);
    }

    /// Marks an owned reader slot active and checks whether any writer is active or waiting.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU32` - Caller's owned reader counter.
    /// - `u32` - Previously observed counter value.
    /// - `&AtomicU32` - Writer flag indicating active or waiting writer.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when no writer is active or waiting.
    #[inline(always)]
    fn enter_owned_reader(active: &AtomicU32, prev: u32, writer_flag: &AtomicU32) -> bool {
        #[cfg(target_os = "linux")]
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        {
            active.store(prev + 1, Ordering::Relaxed);
            atomic::compiler_fence(Ordering::SeqCst);
            writer_flag.load(Ordering::Relaxed) == 0
        }
        #[cfg(target_os = "windows")]
        {
            active.store(prev + 1, Ordering::Relaxed);
            atomic::compiler_fence(Ordering::SeqCst);
            writer_flag.load(Ordering::Relaxed) == 0
        }
        #[cfg(not(target_os = "windows"))]
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        #[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
        {
            active.store(prev + 1, Ordering::SeqCst);
            writer_flag.load(Ordering::SeqCst) == 0
        }
    }

    /// Releases an owned reader slot with platform-appropriate memory ordering.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU32` - Caller's owned reader counter.
    /// - `u32` - Previous nesting depth to restore.
    #[inline(always)]
    pub(crate) fn exit_owned_reader(active: &AtomicU32, prev: u32) {
        #[cfg(target_os = "linux")]
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        {
            atomic::compiler_fence(Ordering::Release);
            active.store(prev, Ordering::Relaxed);
        }
        #[cfg(target_os = "windows")]
        {
            atomic::compiler_fence(Ordering::Release);
            active.store(prev, Ordering::Relaxed);
        }
        #[cfg(not(target_os = "windows"))]
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        #[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
        {
            active.store(prev, Ordering::Release);
        }
    }

    /// Acquires a shared read guard when the caller has already verified ownership of `slot`.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Target shard RW lock.
    /// - `&'a ReaderSlot<K>` - Caller's verified owned reader slot.
    ///
    /// # Returns
    ///
    /// - `ShardReadGuard<'a, T>` - Panic-safe shared read guard.
    #[inline(always)]
    pub(crate) fn read_with_owned_slot<'a, K>(
        &'a self,
        slot: &'a ReaderSlot<K>,
    ) -> ShardReadGuard<'a, T> {
        let active: &AtomicU32 = slot.get_active();
        let prev: u32 = active.load(Ordering::Relaxed);
        let writer_clear: bool = Self::enter_owned_reader(active, prev, self.get_writer_flag());
        if writer_clear {
            return ShardReadGuard {
                counter: active,
                owned_prev: prev,
                data: self.get_data().get() as *const T,
            };
        }
        self.read_slow_owned(active, prev)
    }

    /// Acquires a shared read lock using the caller's owned `ReaderSlot` with zero RMW ops.
    ///
    /// On Linux and Windows, uses a zero-fence `compiler_fence(SeqCst)` paired with writer-side
    /// OS asymmetric barriers (`sys_membarrier` / `FlushProcessWriteBuffers`). On macOS and other
    /// platforms, pairs `store(SeqCst)` (`stlr`) with `load(SeqCst)` (`ldar`) to establish Dekker
    /// ordering without issuing a full store-buffer-draining `dmb ish` hardware fence.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Target shard RW lock.
    /// - `&'a ReaderSlot<K>` - Caller's cache-line-isolated reader slot.
    /// - `&'a OverflowReaders` - Shared fallback counter if another thread owns `slot`.
    /// - `u64` - Non-zero thread identifier of the caller.
    ///
    /// # Returns
    ///
    /// - `ShardReadGuard<'a, T>` - Panic-safe shared read guard.
    #[inline(always)]
    pub(crate) fn read_with_slot<'a, K>(
        &'a self,
        slot: &'a ReaderSlot<K>,
        overflow: &'a OverflowReaders,
        tid: u64,
    ) -> ShardReadGuard<'a, T> {
        if slot.get_owner_tid().load(Ordering::Relaxed) == tid {
            let active: &AtomicU32 = slot.get_active();
            let prev: u32 = active.load(Ordering::Relaxed);
            let writer_clear: bool = Self::enter_owned_reader(active, prev, self.get_writer_flag());
            if writer_clear {
                return ShardReadGuard {
                    counter: active,
                    owned_prev: prev,
                    data: self.get_data().get() as *const T,
                };
            }
            return self.read_slow_owned(active, prev);
        }
        self.read_unowned(slot, overflow, tid)
    }

    /// Cold path claiming an unclaimed `ReaderSlot` or falling back to `OverflowReaders`.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Target shard RW lock.
    /// - `&'a ReaderSlot<K>` - Candidate reader slot.
    /// - `&'a OverflowReaders` - Shared overflow fallback counter.
    /// - `u64` - Non-zero thread identifier of the caller.
    ///
    /// # Returns
    ///
    /// - `ShardReadGuard<'a, T>` - Panic-safe shared read guard.
    #[cold]
    #[inline(never)]
    fn read_unowned<'a, K>(
        &'a self,
        slot: &'a ReaderSlot<K>,
        overflow: &'a OverflowReaders,
        tid: u64,
    ) -> ShardReadGuard<'a, T> {
        let owner: u64 = match slot.get_owner_tid().compare_exchange(
            0,
            tid,
            Ordering::Relaxed,
            Ordering::Relaxed,
        ) {
            Ok(_) => tid,
            Err(existing) => existing,
        };
        if owner == tid {
            return self.read_slow_owned(slot.get_active(), 0);
        }
        let shared: &AtomicU32 = overflow.get_readers();
        let writer_flag: &AtomicU32 = self.get_writer_flag();
        let mut spins: u32 = 0;
        loop {
            shared.fetch_add(1, Ordering::SeqCst);
            if writer_flag.load(Ordering::SeqCst) == 0 {
                return ShardReadGuard {
                    counter: shared,
                    owned_prev: GUARD_SHARED_OVERFLOW,
                    data: self.get_data().get() as *const T,
                };
            }
            shared.fetch_sub(1, Ordering::Release);
            while writer_flag.load(Ordering::Acquire) != 0 {
                spins += 1;
                if spins < RW_SPIN_LIMIT {
                    spin_loop();
                } else {
                    yield_now();
                }
            }
        }
    }

    /// Cold contention path for an owned `ReaderSlot` when a writer holds or drains the shard.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Target shard RW lock.
    /// - `&'a AtomicU32` - Owned thread-private reader nesting counter.
    /// - `u32` - Previous nesting depth prior to failed entry.
    ///
    /// # Returns
    ///
    /// - `ShardReadGuard<'a, T>` - Panic-safe shared read guard.
    #[cold]
    #[inline(never)]
    fn read_slow_owned<'a>(&'a self, active: &'a AtomicU32, prev: u32) -> ShardReadGuard<'a, T> {
        let writer_flag: &AtomicU32 = self.get_writer_flag();
        active.store(prev, Ordering::Release);
        let mut spins: u32 = 0;
        loop {
            while writer_flag.load(Ordering::Acquire) != 0 {
                spins += 1;
                if spins < RW_SPIN_LIMIT {
                    spin_loop();
                } else {
                    yield_now();
                }
            }
            active.store(prev + 1, Ordering::SeqCst);
            if writer_flag.load(Ordering::SeqCst) == 0 {
                return ShardReadGuard {
                    counter: active,
                    owned_prev: prev,
                    data: self.get_data().get() as *const T,
                };
            }
            active.store(prev, Ordering::Release);
        }
    }

    /// Spins briefly before yielding the current thread during write-lock contention.
    ///
    /// # Arguments
    ///
    /// - `&mut u32` - Per-loop spin counter incremented on each retry.
    #[inline(always)]
    fn backoff_spin(spins: &mut u32) {
        *spins += 1;
        if *spins < RW_SPIN_LIMIT {
            spin_loop();
        } else {
            yield_now();
        }
    }

    /// Acquires `writer_flag` for this shard without draining active reader slots yet.
    #[inline(always)]
    pub(crate) fn acquire_write_flag(&self) {
        let writer_flag: &AtomicU32 = self.get_writer_flag();
        let mut spins: u32 = 0;
        while writer_flag
            .compare_exchange_weak(0, 1, Ordering::SeqCst, Ordering::Relaxed)
            .is_err()
        {
            Self::backoff_spin(&mut spins);
        }
    }

    /// Drains all per-thread reader slots and overflow readers via asymmetric Dekker ordering.
    ///
    /// # Arguments
    ///
    /// - `&[ReaderSlot<K>]` - All per-thread reader slots belonging to the parent limiter.
    /// - `&OverflowReaders` - Shared overflow reader counter belonging to the parent limiter.
    #[inline]
    pub(crate) fn drain_all_readers<K>(reader_slots: &[ReaderSlot<K>], overflow: &OverflowReaders) {
        Self::issue_asymmetric_writer_barrier();
        let len: usize = reader_slots.len();
        let mut idx: usize = 0;
        while idx + 3 < len {
            let s0: &AtomicU32 = unsafe { reader_slots.get_unchecked(idx) }.get_active();
            let s1: &AtomicU32 = unsafe { reader_slots.get_unchecked(idx + 1) }.get_active();
            let s2: &AtomicU32 = unsafe { reader_slots.get_unchecked(idx + 2) }.get_active();
            let s3: &AtomicU32 = unsafe { reader_slots.get_unchecked(idx + 3) }.get_active();
            let mut drain_spins: u32 = 0;
            loop {
                let lo: u32 = s0.load(Ordering::Relaxed) | s1.load(Ordering::Relaxed);
                let hi: u32 = s2.load(Ordering::Relaxed) | s3.load(Ordering::Relaxed);
                if (lo | hi) == 0 {
                    break;
                }
                Self::backoff_spin(&mut drain_spins);
            }
            idx += 4;
        }
        let mut overflow_spins: u32 = 0;
        while overflow.get_readers().load(Ordering::Relaxed) != 0 {
            Self::backoff_spin(&mut overflow_spins);
        }
        Self::issue_asymmetric_writer_barrier();
    }

    /// Acquires an exclusive write lock and drains all reader slots and overflow readers via Dekker ordering.
    ///
    /// # Arguments
    ///
    /// - `&[ReaderSlot<K>]` - All per-thread reader slots belonging to the parent limiter.
    /// - `&OverflowReaders` - Shared overflow reader counter belonging to the parent limiter.
    ///
    /// # Returns
    ///
    /// - `ShardWriteGuard<'_, T>` - Panic-safe exclusive write guard.
    #[inline]
    pub(crate) fn write_draining<K>(
        &self,
        reader_slots: &[ReaderSlot<K>],
        overflow: &OverflowReaders,
    ) -> ShardWriteGuard<'_, T> {
        self.acquire_write_flag();
        Self::drain_all_readers(reader_slots, overflow);
        ShardWriteGuard { lock: self }
    }
}

unsafe impl<T: Send> Send for ShardRwLock<T> {}

unsafe impl<T: Send + Sync> Sync for ShardRwLock<T> {}

/// Debug formatting for `ShardRwLock`.
impl<T> fmt::Debug for ShardRwLock<T> {
    /// Formats lock status without acquiring a guard.
    ///
    /// # Arguments
    ///
    /// - `&mut fmt::Formatter<'_>` - Target formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting outcome.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ShardRwLock")
            .field(
                "writer_active",
                &(self.get_writer_flag().load(Ordering::Relaxed) != 0),
            )
            .finish()
    }
}

/// Branchless owned-slot reader release on drop for `OwnedShardReadGuard`.
impl Drop for OwnedShardReadGuard<'_> {
    /// Restores the verified owned reader nesting depth.
    #[inline(always)]
    fn drop(&mut self) {
        let Self { counter, prev } = self;
        ShardRwLock::<()>::exit_owned_reader(counter, *prev);
    }
}

/// Accessors for `ShardReadGuard`.
impl<'a, T> ShardReadGuard<'a, T> {
    /// Returns a reference to the active reader counter held by this guard.
    ///
    /// # Returns
    ///
    /// - `&'a AtomicU32` - Reader counter reference.
    #[inline(always)]
    fn get_counter(&self) -> &'a AtomicU32 {
        self.counter
    }

    /// Returns the previous owned nesting depth or `GUARD_SHARED_OVERFLOW`.
    ///
    /// # Returns
    ///
    /// - `u32` - Owned previous count or shared sentinel.
    #[inline(always)]
    fn get_owned_prev(&self) -> u32 {
        self.owned_prev
    }

    /// Returns a raw pointer to the protected data.
    ///
    /// # Returns
    ///
    /// - `*const T` - Protected data pointer.
    #[inline(always)]
    fn get_data(&self) -> *const T {
        self.data
    }

    /// Cold release path decrementing the shared overflow reader counter.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU32` - Shared overflow reader counter.
    #[cold]
    #[inline(never)]
    fn release_overflow(counter: &AtomicU32) {
        counter.fetch_sub(1, Ordering::Release);
    }
}

/// Deref support for `ShardReadGuard`.
impl<T> Deref for ShardReadGuard<'_, T> {
    type Target = T;

    /// Returns a shared reference to the protected shard map.
    ///
    /// # Returns
    ///
    /// - `&Self::Target` - Protected reference.
    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        unsafe { &*self.get_data() }
    }
}

/// Release on drop for `ShardReadGuard`.
impl<T> Drop for ShardReadGuard<'_, T> {
    /// Releases the reader slot with asymmetric compiler-fence ordering on Linux/Windows or `Release` store elsewhere.
    #[inline(always)]
    fn drop(&mut self) {
        let prev: u32 = self.get_owned_prev();
        if prev != GUARD_SHARED_OVERFLOW {
            ShardRwLock::<T>::exit_owned_reader(self.get_counter(), prev);
        } else {
            Self::release_overflow(self.get_counter());
        }
    }
}

/// Accessors for `ShardWriteGuard`.
impl<'a, T> ShardWriteGuard<'a, T> {
    /// Returns a reference to the parent `ShardRwLock`.
    ///
    /// # Returns
    ///
    /// - `&'a ShardRwLock<T>` - Parent lock reference.
    #[inline(always)]
    fn get_lock(&self) -> &'a ShardRwLock<T> {
        self.lock
    }
}

/// Deref support for `ShardWriteGuard`.
impl<T> Deref for ShardWriteGuard<'_, T> {
    type Target = T;

    /// Returns a shared reference to the protected shard map.
    ///
    /// # Returns
    ///
    /// - `&Self::Target` - Protected reference.
    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        unsafe { &*self.get_lock().get_data().get() }
    }
}

/// DerefMut support for `ShardWriteGuard`.
impl<T> DerefMut for ShardWriteGuard<'_, T> {
    /// Returns an exclusive mutable reference to the protected shard map.
    ///
    /// # Returns
    ///
    /// - `&mut Self::Target` - Protected mutable reference.
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut Self::Target {
        unsafe { &mut *self.get_lock().get_data().get() }
    }
}

/// Release on drop for `ShardWriteGuard`.
impl<T> Drop for ShardWriteGuard<'_, T> {
    /// Releases the exclusive writer flag with `Release` ordering.
    #[inline(always)]
    fn drop(&mut self) {
        self.get_lock()
            .get_writer_flag()
            .store(0, Ordering::Release);
    }
}

/// Release on drop for `BatchShardWriteGuard`.
impl<K> Drop for BatchShardWriteGuard<'_, K> {
    /// Releases every locked shard's exclusive writer flag with `Release` ordering.
    #[inline(always)]
    fn drop(&mut self) {
        let Self { shards, mask } = self;
        let mut bits: u64 = *mask;
        while bits != 0 {
            let idx: usize = bits.trailing_zeros() as usize;
            bits &= bits - 1;
            unsafe { shards.get_unchecked(idx) }
                .get_map()
                .get_writer_flag()
                .store(0, Ordering::Release);
        }
    }
}

/// Amortized single-fence reader slot operations for `BatchReaderGuard`.
impl<'a> BatchReaderGuard<'a> {
    /// Enters the caller's owned `ReaderSlot` once with `SeqCst` visibility.
    ///
    /// # Arguments
    ///
    /// - `&'a AtomicU32` - Caller's owned thread-private reader nesting counter.
    ///
    /// # Returns
    ///
    /// - `Self` - Active panic-safe batch reader guard.
    #[inline(always)]
    pub(crate) fn acquire(active: &'a AtomicU32) -> Self {
        let prev: u32 = active.load(Ordering::Relaxed);
        active.store(prev + 1, Ordering::Relaxed);
        ShardRwLock::<()>::reader_entry_barrier();
        Self {
            active,
            prev,
            held: true,
        }
    }

    /// Temporarily releases the reader slot prior to a cold miss or write contention fallback.
    #[inline(always)]
    pub(crate) fn pause(&mut self) {
        let Self { active, prev, held } = self;
        ShardRwLock::<()>::exit_owned_reader(active, *prev);
        *held = false;
    }

    /// Re-acquires the reader slot after a cold fallback when further keys remain.
    #[inline(always)]
    pub(crate) fn resume(&mut self) {
        let Self { active, prev, held } = self;
        active.store(*prev + 1, Ordering::Relaxed);
        ShardRwLock::<()>::reader_entry_barrier();
        *held = true;
    }
}

/// Panic-safe release for `BatchReaderGuard`.
impl Drop for BatchReaderGuard<'_> {
    /// Restores the reader nesting count if still active when the batch exits or unwinds.
    #[inline(always)]
    fn drop(&mut self) {
        let Self { active, prev, held } = self;
        if *held {
            ShardRwLock::<()>::exit_owned_reader(active, *prev);
            *held = false;
        }
    }
}

/// Partition accessors for `KeyedShard`.
impl<K> KeyedShard<K> {
    /// Creates an empty cache-line-aligned shard.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty shard instance.
    #[inline(always)]
    pub(crate) fn new() -> Self {
        Self {
            count: AtomicUsize::new(0),
            map: ShardRwLock::new(ShardMap::new()),
            epoch: AtomicU64::new(1),
            contention_count: AtomicU32::new(0),
        }
    }

    /// Returns a reference to the shard contention counter used for padded entry promotion.
    ///
    /// # Returns
    ///
    /// - `&AtomicU32` - Reference to the shard contention counter.
    #[inline(always)]
    pub(crate) fn get_contention_count(&self) -> &AtomicU32 {
        &self.contention_count
    }

    /// Returns a reference to the atomic per-shard entry counter.
    ///
    /// # Returns
    ///
    /// - `&AtomicUsize` - Reference to per-shard entry count.
    #[inline(always)]
    pub(crate) fn get_count(&self) -> &AtomicUsize {
        &self.count
    }

    /// Returns a reference to the shard structural mutation epoch.
    ///
    /// # Returns
    ///
    /// - `&AtomicU64` - Reference to the monotonic structural epoch counter.
    #[inline(always)]
    pub(crate) fn get_epoch(&self) -> &AtomicU64 {
        &self.epoch
    }

    /// Advances the shard structural mutation epoch to invalidate cached thread-private leases.
    #[inline(always)]
    pub(crate) fn bump_epoch(&self) {
        let next: u64 = self.get_epoch().load(Ordering::Relaxed).wrapping_add(1);
        self.get_epoch().store(next, Ordering::Release);
    }

    /// Returns a reference to the shard `ShardRwLock`.
    ///
    /// # Returns
    ///
    /// - `&ShardRwLock<ShardMap<K>>` - Reference to the shard lock.
    #[inline(always)]
    pub(crate) fn get_map(&self) -> &ShardRwLock<ShardMap<K>> {
        &self.map
    }

    /// Acquires a shared read guard on the shard map using the caller's thread slot.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Target keyed shard.
    /// - `&'a ReaderSlot<K>` - Caller's thread-local reader slot.
    /// - `&'a OverflowReaders` - Limiter-wide overflow counter.
    /// - `u64` - Non-zero OS thread token.
    ///
    /// # Returns
    ///
    /// - `ShardReadGuard<'a, ShardMap<K>>` - Shared read guard.
    #[inline(always)]
    pub(crate) fn read_map<'a>(
        &'a self,
        slot: &'a ReaderSlot<K>,
        overflow: &'a OverflowReaders,
        tid: u64,
    ) -> ShardReadGuard<'a, ShardMap<K>> {
        self.get_map().read_with_slot(slot, overflow, tid)
    }

    /// Acquires an exclusive write guard on the shard map, draining all active readers.
    ///
    /// # Arguments
    ///
    /// - `&[ReaderSlot<K>]` - All per-thread reader slots of the parent limiter.
    /// - `&OverflowReaders` - Overflow reader counter of the parent limiter.
    ///
    /// # Returns
    ///
    /// - `ShardWriteGuard<'_, ShardMap<K>>` - Exclusive write guard.
    #[inline(always)]
    pub(crate) fn write_map(
        &self,
        reader_slots: &[ReaderSlot<K>],
        overflow: &OverflowReaders,
    ) -> ShardWriteGuard<'_, ShardMap<K>> {
        self.get_map().write_draining(reader_slots, overflow)
    }
}

unsafe impl<K: Send + Sync> Send for KeyedRateLimiter<K> {}

unsafe impl<K: Send + Sync> Sync for KeyedRateLimiter<K> {}

/// Shared reference-counted clone for [`KeyedRateLimiter`].
impl<K> Clone for KeyedRateLimiter<K> {
    /// Clones this limiter handle sharing the underlying shards and cached direct slice pointers.
    ///
    /// # Returns
    ///
    /// - `Self` - Shared limiter handle.
    #[inline(always)]
    fn clone(&self) -> Self {
        let Self {
            inner,
            shards_ptr,
            reader_slots_ptr,
        } = self;
        Self {
            inner: Arc::clone(inner),
            shards_ptr: *shards_ptr,
            reader_slots_ptr: *reader_slots_ptr,
        }
    }
}

/// Debug formatting for [`KeyedRateLimiter`].
impl<K> fmt::Debug for KeyedRateLimiter<K>
where
    K: fmt::Debug,
{
    /// Delegates debug formatting to the shared inner limiter state.
    ///
    /// # Arguments
    ///
    /// - `&mut fmt::Formatter<'_>` - Output formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting outcome.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.inner.fmt(f)
    }
}

/// Core 64-way sharded bounded rate-limiting operations for `KeyedRateLimiter`.
impl<K> KeyedRateLimiter<K>
where
    K: Eq + Hash,
{
    /// Creates a 64-way sharded bounded `KeyedRateLimiter` for the given `policy` and `max_entries`.
    ///
    /// # Arguments
    ///
    /// - `RateLimitPolicy` - Rate-limiting policy applied per key.
    /// - `usize` - Target maximum key capacity (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `Result<Self, RateLimitError>` - Constructed limiter or `ZeroCapacity`.
    pub fn new(policy: RateLimitPolicy, max_entries: usize) -> Result<Self, RateLimitError> {
        Self::with_clock(policy, max_entries, MonotonicClock::new())
    }

    /// Creates a 64-way sharded bounded `KeyedRateLimiter` anchored at `clock`.
    ///
    /// # Arguments
    ///
    /// - `RateLimitPolicy` - Rate-limiting policy applied per key.
    /// - `usize` - Target maximum key capacity (`>= 1`).
    /// - `MonotonicClock` - Monotonic clock origin.
    ///
    /// # Returns
    ///
    /// - `Result<Self, RateLimitError>` - Constructed limiter or `ZeroCapacity`.
    pub fn with_clock(
        policy: RateLimitPolicy,
        max_entries: usize,
        clock: MonotonicClock,
    ) -> Result<Self, RateLimitError> {
        if max_entries == 0 {
            return Err(RateLimitError::ZeroCapacity);
        }
        ShardRwLock::<()>::ensure_asymmetric_barrier_ready();
        let per_shard_capacity: usize = max_entries.div_ceil(KEYED_SHARD_COUNT).max(1);
        let seq_entropy: u64 = NEXT_LIMITER_SEED.fetch_add(1, Ordering::Relaxed);
        let hasher: FastBuildHasher = FastBuildHasher::new(seq_entropy.wrapping_mul(SEED_MIX_SALT));
        let reader_slots: Box<[ReaderSlot<K>]> =
            unsafe { Box::<[ReaderSlot<K>]>::new_zeroed_slice(READER_SLOT_COUNT).assume_init() };
        let mut shard_vec: Vec<KeyedShard<K>> = Vec::with_capacity(KEYED_SHARD_COUNT);
        let mut idx: usize = 0;
        while idx < KEYED_SHARD_COUNT {
            shard_vec.push(KeyedShard::new());
            idx += 1;
        }
        let inner: Arc<KeyedLimiterInner<K>> = Arc::new(KeyedLimiterInner {
            policy,
            clock,
            hasher,
            max_entries,
            per_shard_capacity,
            total_len: AtomicUsize::new(0),
            global_epoch: AtomicU64::new(1),
            claimed_readers: AtomicU32::new(0),
            reader_slots,
            overflow_readers: OverflowReaders::new(),
            shards: shard_vec.into_boxed_slice(),
        });
        let shards_ptr: *const KeyedShard<K> = inner.shards.as_ptr();
        let reader_slots_ptr: *const ReaderSlot<K> = inner.reader_slots.as_ptr();
        Ok(Self {
            inner,
            shards_ptr,
            reader_slots_ptr,
        })
    }

    /// Returns the configured rate-limiting policy.
    ///
    /// # Returns
    ///
    /// - `RateLimitPolicy` - Copy of the active policy.
    #[inline(always)]
    pub fn get_policy(&self) -> RateLimitPolicy {
        self.inner.policy
    }

    /// Returns a borrowed reference to the configured rate-limiting policy.
    ///
    /// # Returns
    ///
    /// - `&RateLimitPolicy` - Borrowed policy reference.
    #[inline(always)]
    pub(crate) fn get_policy_ref(&self) -> &RateLimitPolicy {
        &self.inner.policy
    }

    /// Returns the embedded monotonic clock.
    ///
    /// # Returns
    ///
    /// - `&MonotonicClock` - Reference to the clock.
    #[inline(always)]
    pub fn get_clock(&self) -> &MonotonicClock {
        &self.inner.clock
    }

    /// Returns the seeded internal hasher.
    ///
    /// # Returns
    ///
    /// - `&FastBuildHasher` - Reference to the build hasher.
    #[inline(always)]
    pub(crate) fn get_hasher(&self) -> &FastBuildHasher {
        &self.inner.hasher
    }

    /// Returns the caller-requested target entry capacity.
    ///
    /// # Returns
    ///
    /// - `usize` - Requested maximum entries.
    #[inline(always)]
    pub fn get_max_entries(&self) -> usize {
        self.inner.max_entries
    }

    /// Returns the hard entry capacity enforced per shard.
    ///
    /// # Returns
    ///
    /// - `usize` - Maximum entries per shard.
    #[inline(always)]
    pub fn get_per_shard_capacity(&self) -> usize {
        self.inner.per_shard_capacity
    }

    /// Returns the effective upper bound across all 64 shards (`64 * per_shard_capacity`).
    ///
    /// # Returns
    ///
    /// - `usize` - Total hard bound across all shards.
    #[inline(always)]
    pub fn effective_capacity(&self) -> usize {
        KEYED_SHARD_COUNT.saturating_mul(self.get_per_shard_capacity())
    }

    /// Returns a reference to the atomic total entry count across all shards.
    ///
    /// # Returns
    ///
    /// - `&AtomicUsize` - Reference to the total live entry counter.
    #[inline(always)]
    pub(crate) fn get_total_len(&self) -> &AtomicUsize {
        &self.inner.total_len
    }

    /// Returns a reference to the limiter-wide monotonic structural epoch counter.
    ///
    /// # Returns
    ///
    /// - `&AtomicU64` - Reference to the global structural epoch counter.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn get_global_epoch(&self) -> &AtomicU64 {
        &self.inner.global_epoch
    }

    /// Bumps both `shard`'s structural epoch and the limiter-wide `global_epoch` counter.
    ///
    /// # Arguments
    ///
    /// - `&KeyedShard<K>` - Mutated shard partition.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn bump_shard_epoch(&self, shard: &KeyedShard<K>) {
        shard.bump_epoch();
        let _: u64 = self.get_global_epoch().fetch_add(1, Ordering::Release);
    }

    /// Returns a reference to the number of threads that have claimed an isolated `ReaderSlot`.
    ///
    /// # Returns
    ///
    /// - `&AtomicU32` - Reference to the claimed reader count.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn get_claimed_readers(&self) -> &AtomicU32 {
        &self.inner.claimed_readers
    }

    /// Returns the slice of 64 cache-line-isolated per-thread reader slots.
    ///
    /// # Returns
    ///
    /// - `&[ReaderSlot<K>]` - Reader slot slice.
    #[inline(always)]
    pub(crate) fn get_reader_slots(&self) -> &[ReaderSlot<K>] {
        unsafe { slice::from_raw_parts(self.reader_slots_ptr, READER_SLOT_COUNT) }
    }

    /// Returns the limiter-wide shared overflow reader counter.
    ///
    /// # Returns
    ///
    /// - `&OverflowReaders` - Overflow reader counter reference.
    #[inline(always)]
    pub(crate) fn get_overflow_readers(&self) -> &OverflowReaders {
        &self.inner.overflow_readers
    }

    /// Returns `(thread_token, reader_slot)` for the calling OS thread with zero TLS calls on macOS ARM64.
    ///
    /// # Returns
    ///
    /// - `(u64, &ReaderSlot<K>)` - Non-zero thread token and its cache-line-isolated reader slot.
    #[inline(always)]
    pub(crate) fn current_thread_reader(&self) -> (u64, &ReaderSlot<K>) {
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
            let tid: u64 = (raw & !7) | 1;
            let slot_idx: usize =
                (raw.wrapping_mul(READER_SLOT_HASH_MUL) >> READER_SLOT_HASH_SHIFT) as usize;
            (tid, unsafe {
                self.get_reader_slots().get_unchecked(slot_idx)
            })
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        {
            let raw_id: usize = THREAD_READER_SLOT.with(|cell: &Cell<usize>| {
                let cached: usize = cell.get();
                if cached != READER_SLOT_UNINIT {
                    return cached;
                }
                let assigned: usize = NEXT_READER_SLOT.fetch_add(1, Ordering::Relaxed);
                cell.set(assigned);
                assigned
            });
            let tid: u64 = ((raw_id as u64) << 1) | 1;
            let slot_idx: usize = raw_id & READER_SLOT_MASK;
            (tid, unsafe {
                self.get_reader_slots().get_unchecked(slot_idx)
            })
        }
    }

    /// Returns the slice of 64 shards.
    ///
    /// # Returns
    ///
    /// - `&[KeyedShard<K>]` - Shard slice.
    #[inline(always)]
    pub(crate) fn get_shards(&self) -> &[KeyedShard<K>] {
        unsafe { slice::from_raw_parts(self.shards_ptr, KEYED_SHARD_COUNT) }
    }

    /// Computes `(hash, shard_index)` once for `key`, avoiding double hashing across shard and map.
    ///
    /// # Arguments
    ///
    /// - `&Q` - Borrowed key reference.
    ///
    /// # Returns
    ///
    /// - `(u64, usize)` - Precomputed 64-bit hash and shard index in `0..64`.
    #[inline(always)]
    pub(crate) fn hash_and_shard<Q>(&self, key: &Q) -> (u64, usize)
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        let hash: u64 = self.get_hasher().hash_value(key);
        let shard_idx: usize = ((hash >> KEYED_SHARD_SHIFT) as usize) & KEYED_SHARD_MASK;
        (hash, shard_idx)
    }

    /// Checks and consumes 1 unit for `key` using the embedded monotonic clock.
    ///
    /// # Arguments
    ///
    /// - `&Q` - Borrowed key reference (zero allocation on existing keys).
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check<Q>(&self, key: &Q) -> RateLimitDecision
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ToOwned<Owned = K> + ?Sized,
    {
        self.check_n_at_ns(key, self.get_clock().now_ns(), 1)
    }

    /// Checks and consumes `cost` units for `key` using the embedded monotonic clock.
    ///
    /// # Arguments
    ///
    /// - `&Q` - Borrowed key reference (zero allocation on existing keys).
    /// - `u64` - Number of quota units to consume.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_n<Q>(&self, key: &Q, cost: u64) -> RateLimitDecision
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ToOwned<Owned = K> + ?Sized,
    {
        self.check_n_at_ns(key, self.get_clock().now_ns(), cost)
    }

    /// Checks and consumes 1 unit for `key` at an explicit monotonic timestamp.
    ///
    /// # Arguments
    ///
    /// - `&Q` - Borrowed key reference.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_at_ns<Q>(&self, key: &Q, now_ns: u64) -> RateLimitDecision
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ToOwned<Owned = K> + ?Sized,
    {
        self.check_n_at_ns(key, now_ns, 1)
    }

    /// Promotes a contended shard's compact entries into 128-byte cache-line-isolated storage.
    ///
    /// # Arguments
    ///
    /// - `&KeyedShard<K>` - Target contended shard to promote.
    #[cold]
    #[inline(never)]
    fn promote_shard_padded(&self, shard: &KeyedShard<K>) {
        let mut guard: ShardWriteGuard<'_, ShardMap<K>> =
            shard.write_map(self.get_reader_slots(), self.get_overflow_readers());
        guard.promote_padded();
        self.bump_shard_epoch(shard);
    }

    /// Checks whether a CAS contention event on `shard` should trigger one-time 128-byte padded promotion.
    ///
    /// # Arguments
    ///
    /// - `&KeyedShard<K>` - Contended shard.
    /// - `bool` - Whether the shard is already promoted.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` for the single thread winning the promotion threshold.
    #[cold]
    #[inline(never)]
    fn should_promote_shard(shard: &KeyedShard<K>, already_padded: bool) -> bool {
        if already_padded {
            return false;
        }
        shard.get_contention_count().fetch_add(1, Ordering::Relaxed) + 1
            == SHARD_PAD_PROMOTE_THRESHOLD
            && shard.get_count().load(Ordering::Relaxed) <= SHARD_PAD_MAX_ENTRIES
    }

    /// Checks and consumes `cost` units for `key` at an explicit monotonic timestamp.
    ///
    /// # Arguments
    ///
    /// - `&Q` - Borrowed key reference (zero allocation on existing keys).
    /// - `u64` - Monotonic timestamp in nanoseconds.
    /// - `u64` - Number of quota units to consume.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_n_at_ns<Q>(&self, key: &Q, now_ns: u64, cost: u64) -> RateLimitDecision
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ToOwned<Owned = K> + ?Sized,
    {
        self.check_n_at_ns_with(
            key,
            now_ns,
            cost,
            |q: &Q| self.get_hasher().hash_value(q),
            Q::to_owned,
            |stored: &K, query: &Q| stored.borrow() == query,
        )
    }

    /// Pre-lock thread-private lease lookup activated only when `lease_cache.mode() != 0`.
    ///
    /// # Arguments
    ///
    /// - `&mut LeaseCache<K>` - Calling thread's private lease cache.
    /// - `(u8, u64, u32, u64, u64)` - Tuple of `(mode, hash, global_epoch, now_ns, limit)`.
    /// - `&Q` - Borrowed key reference.
    /// - `E` - Fast key-equality predicate comparing a stored `&K` against `&Q`.
    ///
    /// # Returns
    ///
    /// - `Option<RateLimitDecision>` - Fast lease-served decision if valid and non-empty.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn try_consume_cached_lease<Q, E>(
        lease_cache: &mut LeaseCache<K>,
        meta: (u8, u64, u32, u64, u64),
        key: &Q,
        eq_key: E,
    ) -> Option<RateLimitDecision>
    where
        K: Borrow<Q>,
        Q: Eq + ?Sized,
        E: Copy + Fn(&K, &Q) -> bool,
    {
        let (mode, hash, global_epoch, now_ns, limit): (u8, u64, u32, u64, u64) = meta;
        if mode != LEASE_MODE_EXT {
            return lease_cache.try_consume_inline_with(
                hash,
                global_epoch,
                key,
                now_ns,
                limit,
                eq_key,
            );
        }
        let (ext_table, ext_tags): (&mut [LeaseState<K>], &mut [[u32; LEASE_CACHE_WAYS]]) =
            unsafe { lease_cache.get_mut_ext_parts_unchecked() };
        let set_idx: usize = (hash as usize) & EXT_LEASE_SET_MASK;
        let set_base: usize = set_idx * LEASE_CACHE_WAYS;
        let set_tags: &[u32; LEASE_CACHE_WAYS] = unsafe { ext_tags.get_unchecked(set_idx) };
        let set_slice: &mut [LeaseState<K>] =
            unsafe { ext_table.get_unchecked_mut(set_base..set_base + LEASE_CACHE_WAYS) };
        LeaseCache::<K>::try_consume_in_ext_set_with(
            set_tags,
            set_slice,
            (LeaseCache::<K>::ext_tag(hash), global_epoch, now_ns, limit),
            key,
            eq_key,
        )
    }

    /// Cold contended or lease-active unit-cost evaluation path under an active shard read guard.
    ///
    /// # Arguments
    ///
    /// - `&RateLimitPolicy` - Active rate-limiting policy.
    /// - `&KeyedShard<K>` - Target shard partition.
    /// - `&KeyEntry` - Matched key entry.
    /// - `&mut LeaseCache<K>` - Calling thread's private lease cache.
    /// - `(u8, bool, u32, u64, u64)` - Tuple of `(lease_mode, shard_already_padded, global_epoch, key_hash, now_ns)`.
    /// - `&Q` - Borrowed key reference.
    /// - `M` - Owned-key constructor for lease binding.
    ///
    /// # Returns
    ///
    /// - `(RateLimitDecision, bool)` - Resolved decision and whether to promote the shard to padded storage.
    #[cold]
    #[inline(never)]
    fn check_one_contended_with_lease<Q, M>(
        policy: &RateLimitPolicy,
        shard: &KeyedShard<K>,
        entry: &KeyEntry,
        lease_cache: &mut LeaseCache<K>,
        ctx: (u8, bool, u32, u64, u64),
        key: &Q,
        make_owned: M,
    ) -> (RateLimitDecision, bool)
    where
        K: Borrow<Q>,
        Q: Eq + ?Sized,
        M: Copy + Fn(&Q) -> K,
    {
        let (lease_mode, already_padded, global_epoch, hash, now_ns): (u8, bool, u32, u64, u64) =
            ctx;
        if lease_mode != 0 {
            if lease_mode != LEASE_MODE_EXT {
                if let Some(way) = lease_cache.find_bound_way(hash, key) {
                    let lease: &mut LeaseState<K> = lease_cache.slot_mut(way);
                    let decision: RateLimitDecision =
                        lease.refill_or_exact(policy, entry, global_epoch, key, now_ns, make_owned);
                    lease_cache.sync_way_bit(way, hash);
                    return (decision, false);
                }
            } else {
                let (ext_table, ext_tags): (&mut [LeaseState<K>], &mut [[u32; LEASE_CACHE_WAYS]]) =
                    unsafe { lease_cache.get_mut_ext_parts_unchecked() };
                let tag: u32 = LeaseCache::<K>::ext_tag(hash);
                let set_idx: usize = (hash as usize) & EXT_LEASE_SET_MASK;
                let set_base: usize = set_idx * LEASE_CACHE_WAYS;
                let set_tags: &[u32; LEASE_CACHE_WAYS] = unsafe { ext_tags.get_unchecked(set_idx) };
                let set_slice: &mut [LeaseState<K>] =
                    unsafe { ext_table.get_unchecked_mut(set_base..set_base + LEASE_CACHE_WAYS) };
                if let Some(way) =
                    LeaseCache::<K>::find_bound_in_ext_set(set_tags, set_slice, tag, key)
                {
                    let lease: &mut LeaseState<K> = unsafe { set_slice.get_unchecked_mut(way) };
                    let decision: RateLimitDecision =
                        lease.refill_or_exact(policy, entry, global_epoch, key, now_ns, make_owned);
                    unsafe {
                        *ext_tags.get_unchecked_mut(set_idx).get_unchecked_mut(way) =
                            if lease.has_binding() { tag } else { 0 };
                    }
                    return (decision, false);
                }
                if let Some(way) = LeaseCache::<K>::find_free_in_set(set_slice, now_ns) {
                    let lease: &mut LeaseState<K> = unsafe { set_slice.get_unchecked_mut(way) };
                    let decision: RateLimitDecision =
                        lease.refill_or_exact(policy, entry, global_epoch, key, now_ns, make_owned);
                    unsafe {
                        *ext_tags.get_unchecked_mut(set_idx).get_unchecked_mut(way) =
                            if lease.has_binding() { tag } else { 0 };
                    }
                    return (decision, false);
                }
                let decision: RateLimitDecision =
                    policy.check_n_atomic(entry.get_state(), now_ns, 1);
                entry.touch(now_ns);
                return (decision, false);
            }
        }
        let promote_after: bool = Self::should_promote_shard(shard, already_padded);
        if policy.limit() >= LEASE_MIN_CAPACITY {
            if let Some(way) = lease_cache.find_free_way(now_ns) {
                let lease: &mut LeaseState<K> = lease_cache.slot_mut(way);
                let decision: RateLimitDecision =
                    lease.refill_or_exact(policy, entry, global_epoch, key, now_ns, make_owned);
                lease_cache.sync_way_bit(way, hash);
                return (decision, promote_after);
            }
            let (ext_table, ext_tags): (&mut [LeaseState<K>], &mut [[u32; LEASE_CACHE_WAYS]]) =
                lease_cache.promote_ext();
            let tag: u32 = LeaseCache::<K>::ext_tag(hash);
            let set_idx: usize = (hash as usize) & EXT_LEASE_SET_MASK;
            let set_base: usize = set_idx * LEASE_CACHE_WAYS;
            let set_slice: &mut [LeaseState<K>] =
                unsafe { ext_table.get_unchecked_mut(set_base..set_base + LEASE_CACHE_WAYS) };
            let way: usize = LeaseCache::<K>::find_free_in_set(set_slice, now_ns).unwrap_or(0);
            let lease: &mut LeaseState<K> = unsafe { set_slice.get_unchecked_mut(way) };
            let decision: RateLimitDecision =
                lease.refill_or_exact(policy, entry, global_epoch, key, now_ns, make_owned);
            unsafe {
                *ext_tags.get_unchecked_mut(set_idx).get_unchecked_mut(way) =
                    if lease.has_binding() { tag } else { 0 };
            }
            return (decision, promote_after);
        }
        let decision: RateLimitDecision = policy.check_n_atomic(entry.get_state(), now_ns, 1);
        entry.touch(now_ns);
        (decision, promote_after)
    }

    /// Internal generic check-and-consume path accepting an explicit hasher, owned-key constructor, and equality predicate.
    ///
    /// # Arguments
    ///
    /// - `&Q` - Borrowed key reference.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    /// - `u64` - Number of quota units to consume.
    /// - `H` - Fast hash closure producing the 64-bit key digest.
    /// - `M` - Constructor invoked only on cold insert or lease binding.
    /// - `E` - Fast key-equality predicate comparing a stored `&K` against `&Q`.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    fn check_n_at_ns_with<Q, H, M, E>(
        &self,
        key: &Q,
        now_ns: u64,
        cost: u64,
        hash_key: H,
        make_owned: M,
        eq_key: E,
    ) -> RateLimitDecision
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
        H: Copy + Fn(&Q) -> u64,
        M: Copy + Fn(&Q) -> K,
        E: Copy + Fn(&K, &Q) -> bool,
    {
        let policy: &RateLimitPolicy = self.get_policy_ref();
        let hash: u64 = hash_key(key);
        let (tid, reader_slot): (u64, &ReaderSlot<K>) = self.current_thread_reader();
        let owns_slot: bool = reader_slot.get_owner_tid().load(Ordering::Relaxed) == tid;
        let lease_mode: u8 = if owns_slot {
            let lease_cache: &mut LeaseCache<K> =
                unsafe { &mut *reader_slot.get_lease_cache_ptr() };
            let mode: u8 = lease_cache.mode();
            if cost == 1
                && mode != 0
                && let Some(decision) = Self::try_consume_cached_lease(
                    lease_cache,
                    (
                        mode,
                        hash,
                        self.get_global_epoch().load(Ordering::Relaxed) as u32,
                        now_ns,
                        policy.limit(),
                    ),
                    key,
                    eq_key,
                )
            {
                return decision;
            }
            mode
        } else {
            0
        };
        let shard_idx: usize = ((hash >> KEYED_SHARD_SHIFT) as usize) & KEYED_SHARD_MASK;
        let shard: &KeyedShard<K> = unsafe { self.get_shards().get_unchecked(shard_idx) };
        let use_lease: bool = policy.limit() >= LEASE_MIN_CAPACITY;
        if owns_slot && lease_mode == 0 && cost == 1 {
            let active: &AtomicU32 = reader_slot.get_active();
            let prev: u32 = active.load(Ordering::Relaxed);
            let lock: &ShardRwLock<ShardMap<K>> = shard.get_map();
            if ShardRwLock::<ShardMap<K>>::enter_owned_reader(active, prev, lock.get_writer_flag())
            {
                let _owned_guard: OwnedShardReadGuard<'_> = OwnedShardReadGuard {
                    counter: active,
                    prev,
                };
                let map_ref: &ShardMap<K> = unsafe { &*lock.get_data().get() };
                if let Some(entry) = map_ref.get_by_hash_with(hash, key, eq_key) {
                    if !use_lease
                        && let Some(decision) =
                            policy.try_check_one_uncontended(entry.get_state(), now_ns)
                    {
                        entry.touch(now_ns);
                        return decision;
                    }
                    let lease_cache: &mut LeaseCache<K> =
                        unsafe { &mut *reader_slot.get_lease_cache_ptr() };
                    let ge: u32 = self.get_global_epoch().load(Ordering::Relaxed) as u32;
                    let (decision, should_promote): (RateLimitDecision, bool) =
                        Self::check_one_contended_with_lease(
                            policy,
                            shard,
                            entry,
                            lease_cache,
                            (0, map_ref.is_padded(), ge, hash, now_ns),
                            key,
                            make_owned,
                        );
                    drop(_owned_guard);
                    if should_promote {
                        self.promote_shard_padded(shard);
                    }
                    return decision;
                }
                drop(_owned_guard);
                return self.check_n_at_ns_insert(shard, hash, key, now_ns, 1, make_owned);
            }
            ShardRwLock::<ShardMap<K>>::exit_owned_reader(active, prev);
        }
        let mut promote_after: bool = false;
        let mut fast_decision: Option<RateLimitDecision> = None;
        {
            let guard: ShardReadGuard<'_, ShardMap<K>> = if owns_slot {
                shard.get_map().read_with_owned_slot(reader_slot)
            } else {
                let g: ShardReadGuard<'_, ShardMap<K>> =
                    shard.read_map(reader_slot, self.get_overflow_readers(), tid);
                if g.get_owned_prev() != GUARD_SHARED_OVERFLOW {
                    let _: u32 = self.get_claimed_readers().fetch_add(1, Ordering::Relaxed);
                }
                g
            };
            if let Some(entry) = guard.get_by_hash_with(hash, key, eq_key) {
                if cost == 1 {
                    if guard.get_owned_prev() != GUARD_SHARED_OVERFLOW {
                        if lease_mode == 0
                            && !use_lease
                            && let Some(decision) =
                                policy.try_check_one_uncontended(entry.get_state(), now_ns)
                        {
                            entry.touch(now_ns);
                            return decision;
                        }
                        let lease_cache: &mut LeaseCache<K> =
                            unsafe { &mut *reader_slot.get_lease_cache_ptr() };
                        let ge: u32 = self.get_global_epoch().load(Ordering::Relaxed) as u32;
                        let (decision, should_promote): (RateLimitDecision, bool) =
                            Self::check_one_contended_with_lease(
                                policy,
                                shard,
                                entry,
                                lease_cache,
                                (lease_mode, guard.is_padded(), ge, hash, now_ns),
                                key,
                                make_owned,
                            );
                        promote_after = should_promote;
                        fast_decision = Some(decision);
                    } else if let Some(decision) =
                        policy.try_check_one_uncontended(entry.get_state(), now_ns)
                    {
                        entry.touch(now_ns);
                        return decision;
                    }
                }
                if fast_decision.is_none() {
                    let decision: RateLimitDecision =
                        policy.check_n_atomic(entry.get_state(), now_ns, cost);
                    entry.touch(now_ns);
                    fast_decision = Some(decision);
                }
            }
        }
        if let Some(decision) = fast_decision {
            if promote_after {
                self.promote_shard_padded(shard);
            }
            return decision;
        }
        self.check_n_at_ns_insert(shard, hash, key, now_ns, cost, make_owned)
    }

    /// Cold insertion and bounded-eviction path when `key` is absent from its shard.
    ///
    /// # Arguments
    ///
    /// - `&KeyedShard<K>` - Target shard partition.
    /// - `u64` - Precomputed 64-bit hash of `key`.
    /// - `&Q` - Borrowed key reference.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    /// - `u64` - Number of quota units to consume.
    /// - `M` - Owned-key constructor invoked on insertion.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[cold]
    #[inline(never)]
    fn check_n_at_ns_insert<Q, M>(
        &self,
        shard: &KeyedShard<K>,
        hash: u64,
        key: &Q,
        now_ns: u64,
        cost: u64,
        make_owned: M,
    ) -> RateLimitDecision
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
        M: FnOnce(&Q) -> K,
    {
        let policy: &RateLimitPolicy = self.get_policy_ref();
        let mut guard: ShardWriteGuard<'_, ShardMap<K>> =
            shard.write_map(self.get_reader_slots(), self.get_overflow_readers());
        if let Some(entry) = guard.get_by_hash(hash, key) {
            let decision: RateLimitDecision =
                policy.check_n_atomic(entry.get_state(), now_ns, cost);
            entry.touch(now_ns);
            return decision;
        }
        let prev_len: usize = guard.len();
        let cap: usize = self.get_per_shard_capacity();
        if prev_len >= cap {
            let _: usize = guard.retain_active(policy, now_ns);
            if guard.len() >= cap {
                guard.evict_oldest();
            }
        }
        let entry: KeyEntry = KeyEntry::new(policy.initial_state_at_ns(now_ns), now_ns);
        let decision: RateLimitDecision = policy.check_n_atomic(entry.get_state(), now_ns, cost);
        guard.insert_with_hash(hash, make_owned(key), entry);
        self.bump_shard_epoch(shard);
        let new_len: usize = guard.len();
        shard.get_count().store(new_len, Ordering::Relaxed);
        if new_len > prev_len {
            self.get_total_len()
                .fetch_add(new_len - prev_len, Ordering::Relaxed);
        } else if prev_len > new_len {
            self.get_total_len()
                .fetch_sub(prev_len - new_len, Ordering::Relaxed);
        }
        decision
    }

    /// Inspects availability for `key` using the embedded clock without mutating or inserting state.
    ///
    /// # Arguments
    ///
    /// - `&Q` - Borrowed key reference.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Non-mutating availability snapshot.
    #[inline(always)]
    pub fn peek<Q>(&self, key: &Q) -> RateLimitDecision
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        self.peek_at_ns(key, self.get_clock().now_ns())
    }

    /// Inspects availability for `key` at `now_ns` without mutating or inserting state.
    ///
    /// # Arguments
    ///
    /// - `&Q` - Borrowed key reference.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Non-mutating availability snapshot.
    #[inline(always)]
    pub fn peek_at_ns<Q>(&self, key: &Q, now_ns: u64) -> RateLimitDecision
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        let policy: &RateLimitPolicy = self.get_policy_ref();
        let (hash, shard_idx): (u64, usize) = self.hash_and_shard(key);
        let shard: &KeyedShard<K> = unsafe { self.get_shards().get_unchecked(shard_idx) };
        if shard.get_count().load(Ordering::Relaxed) == 0 {
            return policy.peek_absent_at_ns(now_ns);
        }
        let (tid, reader_slot): (u64, &ReaderSlot<K>) = self.current_thread_reader();
        let guard: ShardReadGuard<'_, ShardMap<K>> =
            shard.read_map(reader_slot, self.get_overflow_readers(), tid);
        match guard.get_by_hash(hash, key) {
            Some(entry) => policy.peek_atomic(entry.get_state(), now_ns),
            None => policy.peek_absent_at_ns(now_ns),
        }
    }

    /// Removes `key` from its shard if present, using a lock-free empty/read pre-check before acquiring the shard write lock.
    ///
    /// # Arguments
    ///
    /// - `&Q` - Borrowed key reference.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if the key existed and was removed.
    pub fn remove<Q>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        let (hash, shard_idx): (u64, usize) = self.hash_and_shard(key);
        let shard: &KeyedShard<K> = unsafe { self.get_shards().get_unchecked(shard_idx) };
        if shard.get_count().load(Ordering::Relaxed) == 0 {
            return false;
        }
        let (tid, reader_slot): (u64, &ReaderSlot<K>) = self.current_thread_reader();
        let exists: bool = {
            let guard: ShardReadGuard<'_, ShardMap<K>> =
                shard.read_map(reader_slot, self.get_overflow_readers(), tid);
            guard.get_by_hash(hash, key).is_some()
        };
        if !exists {
            return false;
        }
        self.remove_cold(shard, hash, key)
    }

    /// Cold write-lock removal path invoked after a read-side existence hit.
    ///
    /// # Arguments
    ///
    /// - `&KeyedShard<K>` - Target shard partition.
    /// - `u64` - Precomputed 64-bit hash of `key`.
    /// - `&Q` - Borrowed key reference.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if the key was still present and removed.
    #[cold]
    #[inline(never)]
    fn remove_cold<Q>(&self, shard: &KeyedShard<K>, hash: u64, key: &Q) -> bool
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        let mut guard: ShardWriteGuard<'_, ShardMap<K>> =
            shard.write_map(self.get_reader_slots(), self.get_overflow_readers());
        let removed: bool = guard.remove_by_hash(hash, key);
        self.bump_shard_epoch(shard);
        shard.get_count().store(guard.len(), Ordering::Relaxed);
        self.get_total_len()
            .fetch_sub(usize::from(removed), Ordering::Relaxed);
        removed
    }

    /// Evicts all currently idle entries across all 64 shards using the embedded monotonic clock.
    ///
    /// # Returns
    ///
    /// - `usize` - Total number of evicted keys.
    pub fn evict_idle(&self) -> usize {
        self.evict_idle_at_ns(self.get_clock().now_ns())
    }

    /// Evicts all idle entries across all 64 shards at an explicit monotonic timestamp.
    ///
    /// # Arguments
    ///
    /// - `u64` - Monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `usize` - Total number of evicted keys.
    pub fn evict_idle_at_ns(&self, now_ns: u64) -> usize {
        if self.is_empty() {
            return 0;
        }
        let policy: &RateLimitPolicy = self.get_policy_ref();
        let unit: u64 = policy.precompute_idle_unit(now_ns);
        let shards: &[KeyedShard<K>] = self.get_shards();
        let reader_slots: &[ReaderSlot<K>] = self.get_reader_slots();
        let overflow: &OverflowReaders = self.get_overflow_readers();
        let (tid, reader_slot): (u64, &ReaderSlot<K>) = self.current_thread_reader();
        let owned: bool = reader_slot.get_owner_tid().load(Ordering::Relaxed) == tid
            || reader_slot
                .get_owner_tid()
                .compare_exchange(0, tid, Ordering::Relaxed, Ordering::Relaxed)
                .is_ok();
        let mut dirty_mask: u64 = 0;
        if owned {
            let mut batch_guard: BatchReaderGuard<'_> =
                BatchReaderGuard::acquire(reader_slot.get_active());
            let mut idx: usize = 0;
            while idx < KEYED_SHARD_COUNT {
                let shard: &KeyedShard<K> = unsafe { shards.get_unchecked(idx) };
                if shard.get_count().load(Ordering::Relaxed) != 0 {
                    let lock: &ShardRwLock<ShardMap<K>> = shard.get_map();
                    let has_idle: bool = if lock.get_writer_flag().load(Ordering::Relaxed) == 0 {
                        let map_ref: &ShardMap<K> = unsafe { &*lock.get_data().get() };
                        map_ref.has_idle_precomputed(policy, unit)
                    } else {
                        Self::shard_has_idle_contended(
                            shard,
                            policy,
                            unit,
                            reader_slot,
                            overflow,
                            tid,
                            &mut batch_guard,
                        )
                    };
                    if has_idle {
                        dirty_mask |= 1u64 << idx;
                    }
                }
                idx += 1;
            }
            drop(batch_guard);
        } else {
            dirty_mask =
                self.collect_idle_shards_overflow(policy, unit, reader_slot, overflow, tid);
        }
        if dirty_mask == 0 {
            return 0;
        }
        self.evict_dirty_shards(dirty_mask, policy, unit, reader_slots, overflow)
    }

    /// Cold contended read-check path for `evict_idle_at_ns` when a writer flag is active on a shard.
    ///
    /// # Arguments
    ///
    /// - `&KeyedShard<K>` - Shard with an active writer flag.
    /// - `&RateLimitPolicy` - Active rate-limiting policy.
    /// - `u64` - Precomputed time unit from [`RateLimitPolicy::precompute_idle_unit`].
    /// - `&ReaderSlot<K>` - Current thread's reader slot.
    /// - `&OverflowReaders` - Shared overflow reader counter.
    /// - `u64` - Current thread token.
    /// - `&mut BatchReaderGuard<'_>` - Active batch reader guard to pause across slow read.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the shard contains at least one idle entry.
    #[cold]
    #[inline(never)]
    fn shard_has_idle_contended(
        shard: &KeyedShard<K>,
        policy: &RateLimitPolicy,
        unit: u64,
        reader_slot: &ReaderSlot<K>,
        overflow: &OverflowReaders,
        tid: u64,
        batch_guard: &mut BatchReaderGuard<'_>,
    ) -> bool {
        batch_guard.pause();
        let found: bool = {
            let read_guard: ShardReadGuard<'_, ShardMap<K>> =
                shard.read_map(reader_slot, overflow, tid);
            read_guard.has_idle_precomputed(policy, unit)
        };
        batch_guard.resume();
        found
    }

    /// Cold batch write-eviction path locking all shards in `dirty_mask` with one amortized reader drain.
    ///
    /// # Arguments
    ///
    /// - `u64` - Non-zero bitmask of shards containing idle entries.
    /// - `&RateLimitPolicy` - Active rate-limiting policy.
    /// - `u64` - Precomputed time unit from [`RateLimitPolicy::precompute_idle_unit`].
    /// - `&[ReaderSlot<K>]` - All per-thread reader slots.
    /// - `&OverflowReaders` - Shared overflow reader counter.
    ///
    /// # Returns
    ///
    /// - `usize` - Total number of idle entries evicted across all dirty shards.
    #[cold]
    #[inline(never)]
    fn evict_dirty_shards(
        &self,
        dirty_mask: u64,
        policy: &RateLimitPolicy,
        unit: u64,
        reader_slots: &[ReaderSlot<K>],
        overflow: &OverflowReaders,
    ) -> usize {
        let shards: &[KeyedShard<K>] = self.get_shards();
        let mut write_guard: BatchShardWriteGuard<'_, K> = BatchShardWriteGuard { shards, mask: 0 };
        let mut lock_bits: u64 = dirty_mask;
        while lock_bits != 0 {
            let shard_idx: usize = lock_bits.trailing_zeros() as usize;
            lock_bits &= lock_bits - 1;
            unsafe { shards.get_unchecked(shard_idx) }
                .get_map()
                .acquire_write_flag();
            write_guard.mask |= 1u64 << shard_idx;
        }
        ShardRwLock::<ShardMap<K>>::drain_all_readers(reader_slots, overflow);
        let mut removed: usize = 0;
        let mut sweep_bits: u64 = dirty_mask;
        while sweep_bits != 0 {
            let shard_idx: usize = sweep_bits.trailing_zeros() as usize;
            sweep_bits &= sweep_bits - 1;
            let shard: &KeyedShard<K> = unsafe { shards.get_unchecked(shard_idx) };
            let map_mut: &mut ShardMap<K> = unsafe { &mut *shard.get_map().get_data().get() };
            let evicted: usize = map_mut.retain_active_precomputed(policy, unit);
            shard.bump_epoch();
            shard.get_count().store(map_mut.len(), Ordering::Relaxed);
            removed += evicted;
        }
        drop(write_guard);
        let _: u64 = self.get_global_epoch().fetch_add(1, Ordering::Release);
        self.get_total_len().fetch_sub(removed, Ordering::Relaxed);
        removed
    }

    /// Cold overflow-reader scan collecting a bitmask of shards containing idle entries.
    ///
    /// # Arguments
    ///
    /// - `&RateLimitPolicy` - Active rate-limiting policy.
    /// - `u64` - Precomputed time unit from [`RateLimitPolicy::precompute_idle_unit`].
    /// - `&ReaderSlot<K>` - Current thread's hashed reader slot.
    /// - `&OverflowReaders` - Shared overflow reader counter.
    /// - `u64` - Current thread token.
    ///
    /// # Returns
    ///
    /// - `u64` - Bitmask of shard indices containing idle entries.
    #[cold]
    #[inline(never)]
    fn collect_idle_shards_overflow(
        &self,
        policy: &RateLimitPolicy,
        unit: u64,
        reader_slot: &ReaderSlot<K>,
        overflow: &OverflowReaders,
        tid: u64,
    ) -> u64 {
        let shards: &[KeyedShard<K>] = self.get_shards();
        let mut dirty_mask: u64 = 0;
        let mut idx: usize = 0;
        while idx < KEYED_SHARD_COUNT {
            let shard: &KeyedShard<K> = unsafe { shards.get_unchecked(idx) };
            if shard.get_count().load(Ordering::Relaxed) != 0 {
                let read_guard: ShardReadGuard<'_, ShardMap<K>> =
                    shard.read_map(reader_slot, overflow, tid);
                if read_guard.has_idle_precomputed(policy, unit) {
                    dirty_mask |= 1u64 << idx;
                }
            }
            idx += 1;
        }
        dirty_mask
    }

    /// Clears all tracked keys across all 64 shards using one amortized Dekker reader drain.
    pub fn clear(&self) {
        if self.is_empty() {
            return;
        }
        let shards: &[KeyedShard<K>] = self.get_shards();
        let reader_slots: &[ReaderSlot<K>] = self.get_reader_slots();
        let overflow: &OverflowReaders = self.get_overflow_readers();
        let mut write_guard: BatchShardWriteGuard<'_, K> = BatchShardWriteGuard { shards, mask: 0 };
        let mut idx: usize = 0;
        while idx < KEYED_SHARD_COUNT {
            let shard: &KeyedShard<K> = unsafe { shards.get_unchecked(idx) };
            if shard.get_count().load(Ordering::Relaxed) != 0 {
                shard.get_map().acquire_write_flag();
                write_guard.mask |= 1u64 << idx;
            }
            idx += 1;
        }
        let mut bits: u64 = write_guard.mask;
        ShardRwLock::<ShardMap<K>>::drain_all_readers(reader_slots, overflow);
        let mut cleared: usize = 0;
        while bits != 0 {
            let shard_idx: usize = bits.trailing_zeros() as usize;
            bits &= bits - 1;
            let shard: &KeyedShard<K> = unsafe { shards.get_unchecked(shard_idx) };
            let map_mut: &mut ShardMap<K> = unsafe { &mut *shard.get_map().get_data().get() };
            let prev_len: usize = map_mut.len();
            map_mut.clear();
            shard.bump_epoch();
            shard.get_count().store(0, Ordering::Relaxed);
            cleared += prev_len;
        }
        drop(write_guard);
        let _: u64 = self.get_global_epoch().fetch_add(1, Ordering::Release);
        self.get_total_len().fetch_sub(cleared, Ordering::Relaxed);
    }

    /// Returns the total number of tracked keys currently stored across all 64 shards.
    ///
    /// # Returns
    ///
    /// - `usize` - Approximate total entry count across shards.
    #[inline(always)]
    pub fn len(&self) -> usize {
        self.get_total_len().load(Ordering::Relaxed)
    }

    /// Returns `true` if no keys are currently tracked across any shard.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when every shard is empty.
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns `true` when `key` currently has tracked state in its shard.
    ///
    /// # Arguments
    ///
    /// - `&Q` - Borrowed key reference.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether `key` is currently tracked.
    #[inline(always)]
    pub fn contains_key<Q>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        let (hash, shard_idx): (u64, usize) = self.hash_and_shard(key);
        let shard: &KeyedShard<K> = unsafe { self.get_shards().get_unchecked(shard_idx) };
        if shard.get_count().load(Ordering::Relaxed) == 0 {
            return false;
        }
        let (tid, reader_slot): (u64, &ReaderSlot<K>) = self.current_thread_reader();
        let guard: ShardReadGuard<'_, ShardMap<K>> =
            shard.read_map(reader_slot, self.get_overflow_readers(), tid);
        guard.get_by_hash(hash, key).is_some()
    }

    /// Checks and consumes 1 unit for each key in `keys` into a caller-reusable `out` buffer using the embedded clock.
    ///
    /// # Arguments
    ///
    /// - `&[&Q]` - Slice of borrowed keys to evaluate in order.
    /// - `&mut Vec<RateLimitDecision>` - Reusable output buffer cleared and populated in key order.
    pub fn check_batch_into<Q>(&self, keys: &[&Q], out: &mut Vec<RateLimitDecision>)
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ToOwned<Owned = K> + ?Sized,
    {
        self.check_batch_at_ns_into(keys, self.get_clock().now_ns(), out);
    }

    /// Out-of-line cold fallback for batch evaluation on writer contention or cold key miss.
    ///
    /// # Arguments
    ///
    /// - `&Q` - Borrowed lookup key.
    /// - `(u64, bool)` - Monotonic timestamp in nanoseconds and whether to resume the reader epoch after fallback.
    /// - `&mut BatchReaderGuard<'_>` - Active reader epoch guard paused across fallback.
    /// - `(H, M, E)` - Tuple of hash closure, owned-key constructor, and fast key-equality predicate.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Decision for `key`.
    #[cold]
    #[inline(never)]
    fn eval_batch_key_fallback<Q, H, M, E>(
        &self,
        key: &Q,
        timing: (u64, bool),
        batch_guard: &mut BatchReaderGuard<'_>,
        key_ops: (H, M, E),
    ) -> RateLimitDecision
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
        H: Copy + Fn(&Q) -> u64,
        M: Copy + Fn(&Q) -> K,
        E: Copy + Fn(&K, &Q) -> bool,
    {
        let (now_ns, resume_after): (u64, bool) = timing;
        let (hash_key, make_owned, eq_key): (H, M, E) = key_ops;
        batch_guard.pause();
        let fallback: RateLimitDecision =
            self.check_n_at_ns_with(key, now_ns, 1, hash_key, make_owned, eq_key);
        if resume_after {
            batch_guard.resume();
        }
        fallback
    }

    /// Evaluates one batch key inside an active reader epoch using direct Stage-2 speculative pointers.
    ///
    /// Returns `(decision, paused)` where `paused` is `true` iff `batch_guard` was paused for fallback
    /// (requiring callers to invalidate any remaining speculative pointers in the pipeline ring).
    ///
    /// # Arguments
    ///
    /// - `(u64, usize, *const ShardKey<K>, *const KeyEntry)` - Precomputed `(hash, shard_idx, key_ptr, entry_ptr)`.
    /// - `&Q` - Borrowed lookup key.
    /// - `(u64, bool)` - Monotonic timestamp in nanoseconds and whether to resume the reader epoch after fallback.
    /// - `&mut BatchReaderGuard<'_>` - Active reader epoch guard.
    /// - `&F` - Policy-specialized single-unit atomic check closure.
    /// - `(H, M, E)` - Tuple of hash closure, owned-key constructor, and fast key-equality predicate.
    ///
    /// # Returns
    ///
    /// - `(RateLimitDecision, bool)` - Decision for `key` and whether `batch_guard` paused for fallback.
    #[inline(always)]
    fn eval_batch_key<Q, F, H, M, E>(
        &self,
        pipe_entry: (u64, usize, *const ShardKey<K>, *const KeyEntry),
        key: &Q,
        timing: (u64, bool),
        batch_guard: &mut BatchReaderGuard<'_>,
        check_fast: &F,
        key_ops: (H, M, E),
    ) -> (RateLimitDecision, bool)
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
        F: Fn(&AtomicU64) -> RateLimitDecision,
        H: Copy + Fn(&Q) -> u64,
        M: Copy + Fn(&Q) -> K,
        E: Copy + Fn(&K, &Q) -> bool,
    {
        let (hash, shard_idx, key_ptr, entry_ptr): (
            u64,
            usize,
            *const ShardKey<K>,
            *const KeyEntry,
        ) = pipe_entry;
        let (now_ns, _): (u64, bool) = timing;
        let (_, _, eq_key): (H, M, E) = key_ops;
        if !entry_ptr.is_null() {
            let slot: &ShardKey<K> = unsafe { &*key_ptr };
            if slot.get_hash() == hash && eq_key(slot.get_key(), key) {
                let entry: &KeyEntry = unsafe { &*entry_ptr };
                let decision: RateLimitDecision = check_fast(entry.get_state());
                entry.touch(now_ns);
                return (decision, false);
            }
        }
        let shard: &KeyedShard<K> = unsafe { self.get_shards().get_unchecked(shard_idx) };
        let lock: &ShardRwLock<ShardMap<K>> = shard.get_map();
        if lock.get_writer_flag().load(Ordering::Relaxed) == 0 {
            let map_ref: &ShardMap<K> = unsafe { &*lock.get_data().get() };
            if let Some(entry) = map_ref.get_by_hash_with_cold(hash, key, eq_key) {
                let decision: RateLimitDecision = check_fast(entry.get_state());
                entry.touch(now_ns);
                return (decision, false);
            }
        }
        (
            self.eval_batch_key_fallback(key, timing, batch_guard, key_ops),
            true,
        )
    }

    /// Prefetches the upcoming `keys` and `entries` lines for `(hash, shard_idx)` and returns direct slot pointers.
    ///
    /// # Arguments
    ///
    /// - `&[KeyedShard<K>]` - Limiter shard array.
    /// - `(u64, usize)` - Precomputed `(hash, shard_idx)` pair for the upcoming key.
    ///
    /// # Returns
    ///
    /// - `(*const ShardKey<K>, *const KeyEntry)` - Speculative slot pointers on H2 hit, or `(null, null)`.
    #[inline(always)]
    fn prefetch_shard_entry(
        shards: &[KeyedShard<K>],
        pair: (u64, usize),
    ) -> (*const ShardKey<K>, *const KeyEntry) {
        let (eh, es): (u64, usize) = pair;
        let lock: &ShardRwLock<ShardMap<K>> = unsafe { shards.get_unchecked(es) }.get_map();
        if lock.get_writer_flag().load(Ordering::Relaxed) == 0 {
            return unsafe { &*lock.get_data().get() }.prefetch_key_and_entry(eh);
        }
        (ptr::null(), ptr::null())
    }

    /// Evaluates `keys` with hoisted policy dispatch, direct pointer writes, 2-key parallel hashing,
    /// and 2-stage software prefetching (`shards` -> speculative `(*const ShardKey<K>, *const KeyEntry)` handoff).
    ///
    /// # Arguments
    ///
    /// - `&[&Q]` - Borrowed key slice to evaluate.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    /// - `&mut BatchReaderGuard<'_>` - Active amortized Dekker reader guard.
    /// - `&mut Vec<RateLimitDecision>` - Destination buffer with capacity `>= keys.len()`.
    /// - `F` - Policy-specialized single-key atomic check closure.
    /// - `(H, P, M, E)` - Tuple of single hash closure, 2-key parallel hash closure, owned-key constructor, and equality predicate.
    #[inline(always)]
    fn check_batch_loop_with<Q, F, H, P, M, E>(
        &self,
        keys: &[&Q],
        now_ns: u64,
        batch_guard: &mut BatchReaderGuard<'_>,
        out: &mut Vec<RateLimitDecision>,
        check_fast: F,
        key_ops: (H, P, M, E),
    ) where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
        F: Fn(&AtomicU64) -> RateLimitDecision,
        H: Copy + Fn(&Q) -> u64,
        P: Copy + Fn(&Q, &Q) -> (u64, u64),
        M: Copy + Fn(&Q) -> K,
        E: Copy + Fn(&K, &Q) -> bool,
    {
        let (hash_key, hash_pair, make_owned, eq_key): (H, P, M, E) = key_ops;
        let eval_ops: (H, M, E) = (hash_key, make_owned, eq_key);
        let shards: &[KeyedShard<K>] = self.get_shards();
        let len: usize = keys.len();
        let dst: *mut RateLimitDecision = out.as_mut_ptr();
        if len >= BATCH_PREFETCH_MIN_LEN {
            let mut pipe: [(u64, usize, *const ShardKey<K>, *const KeyEntry);
                BATCH_SHARD_PREFETCH] =
                [(0u64, 0usize, ptr::null(), ptr::null()); BATCH_SHARD_PREFETCH];
            let mut w: usize = 0;
            while w < BATCH_SHARD_PREFETCH {
                let (h0, h1): (u64, u64) = hash_pair(unsafe { *keys.get_unchecked(w) }, unsafe {
                    *keys.get_unchecked(w + 1)
                });
                let s0: usize = ((h0 >> KEYED_SHARD_SHIFT) as usize) & KEYED_SHARD_MASK;
                let s1: usize = ((h1 >> KEYED_SHARD_SHIFT) as usize) & KEYED_SHARD_MASK;
                pipe[w] = (h0, s0, ptr::null(), ptr::null());
                pipe[w + 1] = (h1, s1, ptr::null(), ptr::null());
                unsafe {
                    ShardMap::<K>::prefetch_l1(shards.as_ptr().add(s0));
                    ShardMap::<K>::prefetch_l1(shards.as_ptr().add(s1));
                }
                w += 2;
            }
            let mut e_warm: usize = 0;
            while e_warm < BATCH_ENTRY_PREFETCH {
                let (eh, es, _, _): (u64, usize, *const ShardKey<K>, *const KeyEntry) =
                    pipe[e_warm];
                let (kp, ep): (*const ShardKey<K>, *const KeyEntry) =
                    Self::prefetch_shard_entry(shards, (eh, es));
                pipe[e_warm].2 = kp;
                pipe[e_warm].3 = ep;
                e_warm += 1;
            }
            let mut i: usize = 0;
            while i < len {
                let slot: usize = i & (BATCH_SHARD_PREFETCH - 1);
                let pipe_entry: (u64, usize, *const ShardKey<K>, *const KeyEntry) = pipe[slot];
                let next_shard_pf: usize = i + BATCH_SHARD_PREFETCH;
                if next_shard_pf < len {
                    let pf_h: u64 = hash_key(unsafe { *keys.get_unchecked(next_shard_pf) });
                    let pf_s: usize = ((pf_h >> KEYED_SHARD_SHIFT) as usize) & KEYED_SHARD_MASK;
                    pipe[slot] = (pf_h, pf_s, ptr::null(), ptr::null());
                    unsafe {
                        ShardMap::<K>::prefetch_l1(shards.as_ptr().add(pf_s));
                    }
                }
                let next_entry_pf: usize = i + BATCH_ENTRY_PREFETCH;
                if next_entry_pf < len {
                    let e_slot: usize = next_entry_pf & (BATCH_SHARD_PREFETCH - 1);
                    let (eh, es, _, _): (u64, usize, *const ShardKey<K>, *const KeyEntry) =
                        pipe[e_slot];
                    let (kp, ep): (*const ShardKey<K>, *const KeyEntry) =
                        Self::prefetch_shard_entry(shards, (eh, es));
                    pipe[e_slot].2 = kp;
                    pipe[e_slot].3 = ep;
                }
                let key: &Q = unsafe { keys.get_unchecked(i) };
                let (decision, paused): (RateLimitDecision, bool) = self.eval_batch_key(
                    pipe_entry,
                    key,
                    (now_ns, i + 1 < len),
                    batch_guard,
                    &check_fast,
                    eval_ops,
                );
                if paused {
                    let mut c: usize = 0;
                    while c < BATCH_SHARD_PREFETCH {
                        pipe[c].3 = ptr::null();
                        c += 1;
                    }
                }
                unsafe {
                    dst.add(i).write(decision);
                }
                i += 1;
            }
        } else {
            let mut i: usize = 0;
            while i < len {
                let key: &Q = unsafe { keys.get_unchecked(i) };
                let h: u64 = hash_key(key);
                let s: usize = ((h >> KEYED_SHARD_SHIFT) as usize) & KEYED_SHARD_MASK;
                let (decision, _): (RateLimitDecision, bool) = self.eval_batch_key(
                    (h, s, ptr::null(), ptr::null()),
                    key,
                    (now_ns, i + 1 < len),
                    batch_guard,
                    &check_fast,
                    eval_ops,
                );
                unsafe {
                    dst.add(i).write(decision);
                }
                i += 1;
            }
        }
        unsafe {
            out.set_len(len);
        }
    }

    /// Checks and consumes 1 unit for each key in `keys` at explicit timestamp `now_ns` into a caller-reusable `out` buffer.
    ///
    /// Amortizes the Dekker `SeqCst` reader fence once across contiguous warm hits, hoists policy dispatch
    /// outside the inner loop, and runs a 2-stage software prefetch pipeline (`shards` -> `keys` + `entries`).
    ///
    /// # Arguments
    ///
    /// - `&[&Q]` - Slice of borrowed keys to evaluate in order.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    /// - `&mut Vec<RateLimitDecision>` - Reusable output buffer cleared and populated in key order.
    pub fn check_batch_at_ns_into<Q>(
        &self,
        keys: &[&Q],
        now_ns: u64,
        out: &mut Vec<RateLimitDecision>,
    ) where
        K: Borrow<Q>,
        Q: Eq + Hash + ToOwned<Owned = K> + ?Sized,
    {
        self.check_batch_at_ns_into_with(
            keys,
            now_ns,
            out,
            (
                |q: &Q| self.get_hasher().hash_value(q),
                |a: &Q, b: &Q| {
                    (
                        self.get_hasher().hash_value(a),
                        self.get_hasher().hash_value(b),
                    )
                },
            ),
            Q::to_owned,
            |stored: &K, query: &Q| stored.borrow() == query,
        );
    }

    /// Cold miss/refill handler for a single key in [`Self::check_batch_lease_ext_with`].
    ///
    /// # Arguments
    ///
    /// - `&ReaderSlot<K>` - Caller's exclusively owned reader slot.
    /// - `&mut [LeaseState<K>]` - 4-way extended lease set slice for `key`.
    /// - `&mut [u32; LEASE_CACHE_WAYS]` - 4-way 32-bit hash tag row for `key`.
    /// - `&mut u32` - Cached low 32 bits of limiter `global_epoch`, refreshed on miss.
    /// - `(&Q, u64, u64)` - Tuple of `(key, key_hash, now_ns)`.
    /// - `(M, E)` - Tuple of owned-key constructor and fast key-equality predicate.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Resolved admission decision.
    #[cold]
    #[inline(never)]
    fn eval_batch_lease_miss_with<Q, M, E>(
        &self,
        reader_slot: &ReaderSlot<K>,
        set_slice: &mut [LeaseState<K>],
        set_tags: &mut [u32; LEASE_CACHE_WAYS],
        cur_ge: &mut u32,
        key_ctx: (&Q, u64, u64),
        ops: (M, E),
    ) -> RateLimitDecision
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
        M: Copy + Fn(&Q) -> K,
        E: Copy + Fn(&K, &Q) -> bool,
    {
        let (key, hash, now_ns): (&Q, u64, u64) = key_ctx;
        let (make_owned, eq_key): (M, E) = ops;
        let tag: u32 = LeaseCache::<K>::ext_tag(hash);
        let policy: &RateLimitPolicy = self.get_policy_ref();
        let shard_idx: usize = ((hash >> KEYED_SHARD_SHIFT) as usize) & KEYED_SHARD_MASK;
        let shard: &KeyedShard<K> = unsafe { self.get_shards().get_unchecked(shard_idx) };
        let ge: u32 = self.get_global_epoch().load(Ordering::Relaxed) as u32;
        *cur_ge = ge;
        {
            let guard: ShardReadGuard<'_, ShardMap<K>> =
                shard.get_map().read_with_owned_slot(reader_slot);
            if let Some(entry) = guard.get_by_hash_with(hash, key, eq_key) {
                let target_way: Option<usize> =
                    LeaseCache::<K>::find_bound_in_ext_set(set_tags, set_slice, tag, key)
                        .or_else(|| LeaseCache::<K>::find_free_in_set(set_slice, now_ns));
                if let Some(way) = target_way {
                    let lease: &mut LeaseState<K> = unsafe { set_slice.get_unchecked_mut(way) };
                    let decision: RateLimitDecision =
                        lease.refill_or_exact(policy, entry, ge, key, now_ns, make_owned);
                    unsafe {
                        *set_tags.get_unchecked_mut(way) =
                            if lease.has_binding() { tag } else { 0 };
                    }
                    return decision;
                }
                let decision: RateLimitDecision =
                    policy.check_n_atomic(entry.get_state(), now_ns, 1);
                entry.touch(now_ns);
                return decision;
            }
        }
        self.check_n_at_ns_insert(shard, hash, key, now_ns, 1, make_owned)
    }

    /// Evaluates a high-capacity batch through the caller's thread-private 2048-slot extended lease cache
    /// with 2-way parallel hashing and zero atomic RMWs or Dekker reader fences on lease hits.
    ///
    /// # Arguments
    ///
    /// - `&ReaderSlot<K>` - Caller's exclusively owned reader slot.
    /// - `&[&Q]` - Slice of borrowed keys to evaluate in order.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    /// - `&mut Vec<RateLimitDecision>` - Destination buffer with capacity `>= keys.len()`.
    /// - `(H, P, M, E)` - Single hasher, 2-way pair hasher, owned-key constructor, and key equality predicate.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn check_batch_lease_ext_with<Q, H, P, M, E>(
        &self,
        reader_slot: &ReaderSlot<K>,
        keys: &[&Q],
        now_ns: u64,
        out: &mut Vec<RateLimitDecision>,
        key_ops: (H, P, M, E),
    ) where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
        H: Copy + Fn(&Q) -> u64,
        P: Copy + Fn(&Q, &Q) -> (u64, u64),
        M: Copy + Fn(&Q) -> K,
        E: Copy + Fn(&K, &Q) -> bool,
    {
        let (hash_key, hash_pair, make_owned, eq_key): (H, P, M, E) = key_ops;
        let lease_cache: &mut LeaseCache<K> = unsafe { &mut *reader_slot.get_lease_cache_ptr() };
        let (ext_table, ext_tags): (&mut [LeaseState<K>], &mut [[u32; LEASE_CACHE_WAYS]]) =
            if lease_cache.mode() == LEASE_MODE_EXT {
                unsafe { lease_cache.get_mut_ext_parts_unchecked() }
            } else {
                lease_cache.promote_ext()
            };
        let mut cur_ge: u32 = self.get_global_epoch().load(Ordering::Relaxed) as u32;
        let limit: u64 = self.get_policy_ref().limit();
        let len: usize = keys.len();
        let dst: *mut RateLimitDecision = out.as_mut_ptr();
        let mut i: usize = 0;
        while i + 3 < len {
            let k0: &Q = unsafe { keys.get_unchecked(i) };
            let k1: &Q = unsafe { keys.get_unchecked(i + 1) };
            let k2: &Q = unsafe { keys.get_unchecked(i + 2) };
            let k3: &Q = unsafe { keys.get_unchecked(i + 3) };
            let (h0, h1): (u64, u64) = hash_pair(k0, k1);
            let (h2, h3): (u64, u64) = hash_pair(k2, k3);
            let s0: usize = (h0 as usize) & EXT_LEASE_SET_MASK;
            let s1: usize = (h1 as usize) & EXT_LEASE_SET_MASK;
            let s2: usize = (h2 as usize) & EXT_LEASE_SET_MASK;
            let s3: usize = (h3 as usize) & EXT_LEASE_SET_MASK;
            let b0: usize = s0 * LEASE_CACHE_WAYS;
            let b1: usize = s1 * LEASE_CACHE_WAYS;
            let b2: usize = s2 * LEASE_CACHE_WAYS;
            let b3: usize = s3 * LEASE_CACHE_WAYS;
            unsafe {
                ShardMap::<K>::prefetch_l1(ext_tags.as_ptr().add(s1));
                ShardMap::<K>::prefetch_l1(ext_table.as_ptr().add(b1));
                ShardMap::<K>::prefetch_l1(ext_tags.as_ptr().add(s2));
                ShardMap::<K>::prefetch_l1(ext_table.as_ptr().add(b2));
                ShardMap::<K>::prefetch_l1(ext_tags.as_ptr().add(s3));
                ShardMap::<K>::prefetch_l1(ext_table.as_ptr().add(b3));
            }
            let d0: RateLimitDecision = {
                let tags0: &mut [u32; LEASE_CACHE_WAYS] = unsafe { ext_tags.get_unchecked_mut(s0) };
                let set0: &mut [LeaseState<K>] =
                    unsafe { ext_table.get_unchecked_mut(b0..b0 + LEASE_CACHE_WAYS) };
                if let Some(dec) = LeaseCache::<K>::try_consume_in_ext_set_with(
                    tags0,
                    set0,
                    (LeaseCache::<K>::ext_tag(h0), cur_ge, now_ns, limit),
                    k0,
                    eq_key,
                ) {
                    dec
                } else {
                    self.eval_batch_lease_miss_with(
                        reader_slot,
                        set0,
                        tags0,
                        &mut cur_ge,
                        (k0, h0, now_ns),
                        (make_owned, eq_key),
                    )
                }
            };
            let d1: RateLimitDecision = {
                let tags1: &mut [u32; LEASE_CACHE_WAYS] = unsafe { ext_tags.get_unchecked_mut(s1) };
                let set1: &mut [LeaseState<K>] =
                    unsafe { ext_table.get_unchecked_mut(b1..b1 + LEASE_CACHE_WAYS) };
                if let Some(dec) = LeaseCache::<K>::try_consume_in_ext_set_with(
                    tags1,
                    set1,
                    (LeaseCache::<K>::ext_tag(h1), cur_ge, now_ns, limit),
                    k1,
                    eq_key,
                ) {
                    dec
                } else {
                    self.eval_batch_lease_miss_with(
                        reader_slot,
                        set1,
                        tags1,
                        &mut cur_ge,
                        (k1, h1, now_ns),
                        (make_owned, eq_key),
                    )
                }
            };
            let d2: RateLimitDecision = {
                let tags2: &mut [u32; LEASE_CACHE_WAYS] = unsafe { ext_tags.get_unchecked_mut(s2) };
                let set2: &mut [LeaseState<K>] =
                    unsafe { ext_table.get_unchecked_mut(b2..b2 + LEASE_CACHE_WAYS) };
                if let Some(dec) = LeaseCache::<K>::try_consume_in_ext_set_with(
                    tags2,
                    set2,
                    (LeaseCache::<K>::ext_tag(h2), cur_ge, now_ns, limit),
                    k2,
                    eq_key,
                ) {
                    dec
                } else {
                    self.eval_batch_lease_miss_with(
                        reader_slot,
                        set2,
                        tags2,
                        &mut cur_ge,
                        (k2, h2, now_ns),
                        (make_owned, eq_key),
                    )
                }
            };
            let d3: RateLimitDecision = {
                let tags3: &mut [u32; LEASE_CACHE_WAYS] = unsafe { ext_tags.get_unchecked_mut(s3) };
                let set3: &mut [LeaseState<K>] =
                    unsafe { ext_table.get_unchecked_mut(b3..b3 + LEASE_CACHE_WAYS) };
                if let Some(dec) = LeaseCache::<K>::try_consume_in_ext_set_with(
                    tags3,
                    set3,
                    (LeaseCache::<K>::ext_tag(h3), cur_ge, now_ns, limit),
                    k3,
                    eq_key,
                ) {
                    dec
                } else {
                    self.eval_batch_lease_miss_with(
                        reader_slot,
                        set3,
                        tags3,
                        &mut cur_ge,
                        (k3, h3, now_ns),
                        (make_owned, eq_key),
                    )
                }
            };
            unsafe {
                dst.add(i).write(d0);
                dst.add(i + 1).write(d1);
                dst.add(i + 2).write(d2);
                dst.add(i + 3).write(d3);
            }
            i += 4;
        }
        while i < len {
            let k: &Q = unsafe { keys.get_unchecked(i) };
            let h: u64 = hash_key(k);
            let s: usize = (h as usize) & EXT_LEASE_SET_MASK;
            let b: usize = s * LEASE_CACHE_WAYS;
            let tags: &mut [u32; LEASE_CACHE_WAYS] = unsafe { ext_tags.get_unchecked_mut(s) };
            let set: &mut [LeaseState<K>] =
                unsafe { ext_table.get_unchecked_mut(b..b + LEASE_CACHE_WAYS) };
            let dec: RateLimitDecision = if let Some(d) =
                LeaseCache::<K>::try_consume_in_ext_set_with(
                    tags,
                    set,
                    (LeaseCache::<K>::ext_tag(h), cur_ge, now_ns, limit),
                    k,
                    eq_key,
                ) {
                d
            } else {
                self.eval_batch_lease_miss_with(
                    reader_slot,
                    set,
                    tags,
                    &mut cur_ge,
                    (k, h, now_ns),
                    (make_owned, eq_key),
                )
            };
            unsafe {
                dst.add(i).write(dec);
            }
            i += 1;
        }
        unsafe {
            out.set_len(len);
        }
    }

    /// Implements the `check_batch_at_ns_into_with` operation on [`Self`].
    ///
    /// # Arguments
    ///
    /// - `&[&Q]` - Shared reference to a `[&Q]`.
    /// - `u64` - A `u64` parameter.
    /// - `&mut Vec<RateLimitDecision>` - Mutable reference to a `Vec<RateLimitDecision>` (mutated in place).
    /// - `(H, P)` - A `(H, P)` parameter.
    /// - `M` - A `M` parameter.
    /// - `E` - A generic type parameter.
    fn check_batch_at_ns_into_with<Q, H, P, M, E>(
        &self,
        keys: &[&Q],
        now_ns: u64,
        out: &mut Vec<RateLimitDecision>,
        hashers: (H, P),
        make_owned: M,
        eq_key: E,
    ) where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
        H: Copy + Fn(&Q) -> u64,
        P: Copy + Fn(&Q, &Q) -> (u64, u64),
        M: Copy + Fn(&Q) -> K,
        E: Copy + Fn(&K, &Q) -> bool,
    {
        let (hash_key, hash_pair): (H, P) = hashers;
        out.clear();
        let len: usize = keys.len();
        if len == 0 {
            return;
        }
        out.reserve(len);
        let policy: &RateLimitPolicy = self.get_policy_ref();
        let (tid, reader_slot): (u64, &ReaderSlot<K>) = self.current_thread_reader();
        let owned: bool = if reader_slot.get_owner_tid().load(Ordering::Relaxed) == tid {
            true
        } else {
            reader_slot
                .get_owner_tid()
                .compare_exchange(0, tid, Ordering::Relaxed, Ordering::Relaxed)
                .is_ok()
        };
        if !owned {
            for &key in keys {
                out.push(self.check_n_at_ns_with(key, now_ns, 1, hash_key, make_owned, eq_key));
            }
            return;
        }
        if len > LEASE_CACHE_WAYS && policy.limit() >= LEASE_MIN_CAPACITY {
            self.check_batch_lease_ext_with(
                reader_slot,
                keys,
                now_ns,
                out,
                (hash_key, hash_pair, make_owned, eq_key),
            );
            return;
        }
        let mut batch_guard: BatchReaderGuard<'_> =
            BatchReaderGuard::acquire(reader_slot.get_active());
        match policy {
            RateLimitPolicy::Gcra(cfg) => {
                let burst_offset_u128: u128 = cfg.get_burst_offset_ns();
                if burst_offset_u128 <= u64::MAX as u128 {
                    let burst_offset: u64 = burst_offset_u128 as u64;
                    let increment: u64 = cfg.get_emission_interval_ns();
                    let max_used_before: u64 = burst_offset - increment;
                    let idle_tat: u64 = now_ns.saturating_add(increment);
                    self.check_batch_loop_with(
                        keys,
                        now_ns,
                        &mut batch_guard,
                        out,
                        |atomic: &AtomicU64| {
                            GcraCell::check_one_batch_atomic(
                                atomic,
                                cfg,
                                now_ns,
                                burst_offset,
                                increment,
                                max_used_before,
                                idle_tat,
                            )
                        },
                        (hash_key, hash_pair, make_owned, eq_key),
                    );
                } else {
                    self.check_batch_loop_with(
                        keys,
                        now_ns,
                        &mut batch_guard,
                        out,
                        |atomic: &AtomicU64| GcraCell::check_n_atomic(atomic, cfg, now_ns, 1),
                        (hash_key, hash_pair, make_owned, eq_key),
                    );
                }
            }
            RateLimitPolicy::FixedWindow(cfg) => {
                let window_ns: u64 = cfg.get_window_ns();
                let cur_win_full: u64 = cfg.div_window(now_ns);
                let cur_win_low: u64 = cur_win_full & cfg.get_window_mask();
                let win_prefix: u64 = cur_win_low << cfg.get_count_bits();
                let base_rem_ns: u64 = window_ns - (now_ns - cur_win_full.wrapping_mul(window_ns));
                self.check_batch_loop_with(
                    keys,
                    now_ns,
                    &mut batch_guard,
                    out,
                    |atomic: &AtomicU64| {
                        FixedWindowCell::check_one_batch_atomic(
                            atomic,
                            cfg,
                            now_ns,
                            win_prefix,
                            base_rem_ns,
                        )
                    },
                    (hash_key, hash_pair, make_owned, eq_key),
                );
            }
            RateLimitPolicy::TokenBucket(cfg) => {
                if cfg.get_step_tokens() == 1 {
                    let step_ns: u64 = cfg.get_step_ns();
                    let (cur_step_full, base_rem_ns): (u64, u64) = if step_ns == 1 {
                        (now_ns, 1)
                    } else {
                        let q: u64 = cfg.div_step_ns(now_ns);
                        (q, step_ns - (now_ns - q.wrapping_mul(step_ns)))
                    };
                    let cur_step_shifted: u64 = cur_step_full << cfg.get_token_bits();
                    self.check_batch_loop_with(
                        keys,
                        now_ns,
                        &mut batch_guard,
                        out,
                        |atomic: &AtomicU64| {
                            TokenBucketCell::check_one_batch_atomic(
                                atomic,
                                cfg,
                                now_ns,
                                cur_step_shifted,
                                base_rem_ns,
                            )
                        },
                        (hash_key, hash_pair, make_owned, eq_key),
                    );
                } else {
                    self.check_batch_loop_with(
                        keys,
                        now_ns,
                        &mut batch_guard,
                        out,
                        |atomic: &AtomicU64| {
                            TokenBucketCell::check_n_atomic(atomic, cfg, now_ns, 1)
                        },
                        (hash_key, hash_pair, make_owned, eq_key),
                    );
                }
            }
        }
    }

    /// Pre-hashes `key` against this limiter's seeded hasher and snapshots its shard and slot hint.
    ///
    /// # Arguments
    ///
    /// - `&Q` - Borrowed key reference.
    ///
    /// # Returns
    ///
    /// - `PrehashedKey<K>` - Pre-hashed token ready for zero-hash hot checks.
    #[inline]
    pub fn prehash<Q>(&self, key: &Q) -> PrehashedKey<K>
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ToOwned<Owned = K> + ?Sized,
    {
        let hash: u64 = self.get_hasher().hash_value(key);
        let shard_idx: usize = ((hash >> KEYED_SHARD_SHIFT) as usize) & KEYED_SHARD_MASK;
        let shard: &KeyedShard<K> = unsafe { self.get_shards().get_unchecked(shard_idx) };
        let (tid, reader_slot): (u64, &ReaderSlot<K>) = self.current_thread_reader();
        let guard: ShardReadGuard<'_, ShardMap<K>> =
            shard.read_map(reader_slot, self.get_overflow_readers(), tid);
        let slot_hint: u32 =
            guard.find_slot_hint_with(hash, key, |stored: &K, query: &Q| stored.borrow() == query);
        drop(guard);
        PrehashedKey {
            hash,
            shard_idx,
            limiter_seed: self.get_hasher().get_seed(),
            slot_hint,
            key: key.to_owned(),
        }
    }

    /// Creates a direct owned shard-pinned [`KeyHandle`] for `key`.
    ///
    /// When `key` is currently tracked in this limiter, the returned handle pins its direct
    /// atomic entry pointer and shard structural epoch so subsequent checks skip hashing,
    /// `ShardMap` probing, and key equality until a structural write bumps the shard epoch.
    ///
    /// # Arguments
    ///
    /// - `&Q` - Borrowed key reference.
    ///
    /// # Returns
    ///
    /// - `KeyHandle<K>` - Owned direct handle bound to this limiter.
    #[inline]
    pub fn key_handle<Q>(&self, key: &Q) -> KeyHandle<K>
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ToOwned<Owned = K> + ?Sized,
    {
        let hash: u64 = self.get_hasher().hash_value(key);
        let shard_idx: usize = ((hash >> KEYED_SHARD_SHIFT) as usize) & KEYED_SHARD_MASK;
        let shard: &KeyedShard<K> = unsafe { self.get_shards().get_unchecked(shard_idx) };
        let (tid, reader_slot): (u64, &ReaderSlot<K>) = self.current_thread_reader();
        let guard: ShardReadGuard<'_, ShardMap<K>> =
            shard.read_map(reader_slot, self.get_overflow_readers(), tid);
        let entry_ptr: *const KeyEntry = guard
            .get_by_hash_with(hash, key, |stored: &K, query: &Q| stored.borrow() == query)
            .map_or(ptr::null(), |e: &KeyEntry| e as *const KeyEntry);
        let (shard_epoch, global_epoch): (u64, u32) = if entry_ptr.is_null() {
            (0, 0)
        } else {
            (
                shard.get_epoch().load(Ordering::Relaxed),
                self.get_global_epoch().load(Ordering::Relaxed) as u32,
            )
        };
        drop(guard);
        let Self { inner, .. } = self;
        let shard_ptr: *const KeyedShard<K> = shard as *const KeyedShard<K>;
        let inner_ptr: *const KeyedLimiterInner<K> = Arc::as_ptr(inner);
        KeyHandle {
            inner_ptr,
            anchor_ns: Cell::new(0),
            valid_span_ns: Cell::new(0),
            base_remaining: Cell::new(0),
            reset_after_ns: Cell::new(0),
            policy_limit: self.get_policy_ref().limit(),
            global_epoch: Cell::new(global_epoch),
            exact_window_reset: Cell::new(false),
            remaining_lease: Cell::new(0),
            shard_ptr,
            shard_epoch: Cell::new(shard_epoch),
            entry_ptr: Cell::new(entry_ptr),
            hash,
            limiter: self.clone(),
            key: key.to_owned(),
        }
    }

    /// Convenience alias for [`KeyedRateLimiter::prehash`] returning a [`KeyToken`].
    ///
    /// # Arguments
    ///
    /// - `&Q` - Borrowed key reference.
    ///
    /// # Returns
    ///
    /// - `KeyToken<K>` - Pre-hashed key token.
    #[inline]
    pub fn key_token<Q>(&self, key: &Q) -> KeyToken<K>
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ToOwned<Owned = K> + ?Sized,
    {
        self.prehash(key)
    }

    /// Evaluates one pre-hashed key using direct slot-hint lookup and zero hashing when seeds match.
    ///
    /// # Arguments
    ///
    /// - `&PrehashedKey<K>` - Pre-hashed key token.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    /// - `u64` - Number of quota units to consume.
    /// - `E` - Fast key-equality predicate comparing two `&K` references.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn check_prehashed_n_at_ns_with<E>(
        &self,
        token: &PrehashedKey<K>,
        now_ns: u64,
        cost: u64,
        eq_key: E,
    ) -> RateLimitDecision
    where
        K: Clone,
        E: Copy + Fn(&K, &K) -> bool,
    {
        if token.limiter_seed != self.get_hasher().get_seed() {
            return self.check_n_at_ns_with(
                token.key(),
                now_ns,
                cost,
                |k: &K| self.get_hasher().hash_value(k),
                K::clone,
                eq_key,
            );
        }
        let policy: &RateLimitPolicy = self.get_policy_ref();
        let hash: u64 = token.hash;
        let shard: &KeyedShard<K> = unsafe { self.get_shards().get_unchecked(token.shard_idx) };
        let (tid, reader_slot): (u64, &ReaderSlot<K>) = self.current_thread_reader();
        if cost == 1 && reader_slot.get_owner_tid().load(Ordering::Relaxed) == tid {
            let lease_cache: &mut LeaseCache<K> =
                unsafe { &mut *reader_slot.get_lease_cache_ptr() };
            let mode: u8 = lease_cache.mode();
            if mode != 0
                && let Some(decision) = Self::try_consume_cached_lease(
                    lease_cache,
                    (
                        mode,
                        hash,
                        self.get_global_epoch().load(Ordering::Relaxed) as u32,
                        now_ns,
                        policy.limit(),
                    ),
                    token.key(),
                    eq_key,
                )
            {
                return decision;
            }
            let active: &AtomicU32 = reader_slot.get_active();
            let prev: u32 = active.load(Ordering::Relaxed);
            let lock: &ShardRwLock<ShardMap<K>> = shard.get_map();
            if ShardRwLock::<ShardMap<K>>::enter_owned_reader(active, prev, lock.get_writer_flag())
            {
                let _owned_guard: OwnedShardReadGuard<'_> = OwnedShardReadGuard {
                    counter: active,
                    prev,
                };
                let map_ref: &ShardMap<K> = unsafe { &*lock.get_data().get() };
                if let Some(entry) =
                    map_ref.get_by_hint_or_hash_with(token.slot_hint, hash, token.key(), eq_key)
                {
                    if mode != 0 {
                        let ge: u32 = self.get_global_epoch().load(Ordering::Relaxed) as u32;
                        let (decision, _): (RateLimitDecision, bool) =
                            Self::check_one_contended_with_lease(
                                policy,
                                shard,
                                entry,
                                lease_cache,
                                (mode, map_ref.is_padded(), ge, hash, now_ns),
                                token.key(),
                                K::clone,
                            );
                        drop(_owned_guard);
                        return decision;
                    }
                    let decision: RateLimitDecision =
                        policy.check_n_atomic(entry.get_state(), now_ns, 1);
                    entry.touch(now_ns);
                    return decision;
                }
                drop(_owned_guard);
                return self.check_n_at_ns_insert(shard, hash, token.key(), now_ns, 1, K::clone);
            }
            ShardRwLock::<ShardMap<K>>::exit_owned_reader(active, prev);
        }
        self.check_n_at_ns_with(token.key(), now_ns, cost, |_: &K| hash, K::clone, eq_key)
    }

    /// Checks and consumes 1 unit for pre-hashed `key` using the embedded monotonic clock.
    ///
    /// # Arguments
    ///
    /// - `&PrehashedKey<K>` - Pre-hashed key token.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_prehashed(&self, key: &PrehashedKey<K>) -> RateLimitDecision
    where
        K: Clone,
    {
        self.check_prehashed_n_at_ns(key, self.get_clock().now_ns(), 1)
    }

    /// Checks and consumes 1 unit for pre-hashed `key` at monotonic timestamp `now_ns`.
    ///
    /// # Arguments
    ///
    /// - `&PrehashedKey<K>` - Pre-hashed key token.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_prehashed_at_ns(&self, key: &PrehashedKey<K>, now_ns: u64) -> RateLimitDecision
    where
        K: Clone,
    {
        self.check_prehashed_n_at_ns(key, now_ns, 1)
    }

    /// Checks and consumes `cost` units for pre-hashed `key` at monotonic timestamp `now_ns`.
    ///
    /// # Arguments
    ///
    /// - `&PrehashedKey<K>` - Pre-hashed key token.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    /// - `u64` - Number of quota units to consume.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_prehashed_n_at_ns(
        &self,
        key: &PrehashedKey<K>,
        now_ns: u64,
        cost: u64,
    ) -> RateLimitDecision
    where
        K: Clone,
    {
        self.check_prehashed_n_at_ns_with(key, now_ns, cost, |a: &K, b: &K| a == b)
    }

    /// Out-of-line fallback for a pre-hashed batch entry on seed mismatch, writer contention, or cold miss.
    ///
    /// # Arguments
    ///
    /// - `&PrehashedKey<K>` - Pre-hashed key token.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    /// - `bool` - Whether more keys follow and the batch reader guard should be resumed.
    /// - `&mut BatchReaderGuard<'_>` - Active amortized Dekker reader guard.
    /// - `E` - Fast key-equality predicate comparing two `&K` references.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Resolved admission decision.
    #[cold]
    #[inline(never)]
    fn eval_prehashed_batch_fallback<E>(
        &self,
        tok: &PrehashedKey<K>,
        now_ns: u64,
        resume_after: bool,
        batch_guard: &mut BatchReaderGuard<'_>,
        eq_key: E,
    ) -> RateLimitDecision
    where
        K: Clone,
        E: Copy + Fn(&K, &K) -> bool,
    {
        batch_guard.pause();
        let dec: RateLimitDecision = self.check_prehashed_n_at_ns_with(tok, now_ns, 1, eq_key);
        if resume_after {
            batch_guard.resume();
        }
        dec
    }

    /// Evaluates a slice of pre-hashed tokens inside an active batch reader epoch with hoisted policy dispatch
    /// and direct `slot_hint` lookup.
    ///
    /// # Arguments
    ///
    /// - `&[&PrehashedKey<K>]` - Slice of pre-hashed key tokens.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    /// - `&mut BatchReaderGuard<'_>` - Active amortized Dekker reader guard.
    /// - `&mut Vec<RateLimitDecision>` - Destination buffer with capacity `>= keys.len()`.
    /// - `F` - Policy-specialized single-key atomic check closure.
    /// - `E` - Fast key-equality predicate comparing two `&K` references.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn check_prehashed_batch_loop_with<F, E>(
        &self,
        keys: &[&PrehashedKey<K>],
        now_ns: u64,
        batch_guard: &mut BatchReaderGuard<'_>,
        out: &mut Vec<RateLimitDecision>,
        check_fast: F,
        eq_key: E,
    ) where
        K: Clone,
        F: Fn(&AtomicU64) -> RateLimitDecision,
        E: Copy + Fn(&K, &K) -> bool,
    {
        let expected_seed: u64 = self.get_hasher().get_seed();
        let shards: &[KeyedShard<K>] = self.get_shards();
        let len: usize = keys.len();
        let dst: *mut RateLimitDecision = out.as_mut_ptr();
        let mut i: usize = 0;
        while i < len {
            let next_pf: usize = i + BATCH_ENTRY_PREFETCH;
            if next_pf < len {
                let pf_tok: &PrehashedKey<K> = unsafe { keys.get_unchecked(next_pf) };
                if pf_tok.limiter_seed == expected_seed {
                    unsafe {
                        ShardMap::<K>::prefetch_l1(shards.as_ptr().add(pf_tok.shard_idx));
                    }
                }
            }
            let tok: &PrehashedKey<K> = unsafe { keys.get_unchecked(i) };
            let entry_opt: Option<&KeyEntry> = if tok.limiter_seed == expected_seed {
                let lock: &ShardRwLock<ShardMap<K>> =
                    unsafe { shards.get_unchecked(tok.shard_idx) }.get_map();
                if lock.get_writer_flag().load(Ordering::Relaxed) == 0 {
                    let map_ref: &ShardMap<K> = unsafe { &*lock.get_data().get() };
                    map_ref.get_by_hint_or_hash_with(tok.slot_hint, tok.hash, tok.key(), eq_key)
                } else {
                    None
                }
            } else {
                None
            };
            let decision: RateLimitDecision = if let Some(entry) = entry_opt {
                let dec: RateLimitDecision = check_fast(entry.get_state());
                entry.touch(now_ns);
                dec
            } else {
                self.eval_prehashed_batch_fallback(tok, now_ns, i + 1 < len, batch_guard, eq_key)
            };
            unsafe {
                dst.add(i).write(decision);
            }
            i += 1;
        }
        unsafe {
            out.set_len(len);
        }
    }

    /// Cold miss/refill handler for a single pre-hashed token in [`Self::check_prehashed_batch_lease_ext_with`].
    ///
    /// # Arguments
    ///
    /// - `&ReaderSlot<K>` - Caller's exclusively owned reader slot.
    /// - `&mut [LeaseState<K>]` - 4-way extended lease set slice for `tok`.
    /// - `&mut [u32; LEASE_CACHE_WAYS]` - 4-way 32-bit hash tag row for `tok`.
    /// - `&mut u32` - Cached low 32 bits of limiter `global_epoch`, refreshed on miss.
    /// - `(&PrehashedKey<K>, u64, u64)` - Tuple of `(token, expected_seed, now_ns)`.
    /// - `E` - Fast key-equality predicate comparing two `&K` references.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Resolved admission decision.
    #[cold]
    #[inline(never)]
    fn eval_prehashed_lease_miss_with<E>(
        &self,
        reader_slot: &ReaderSlot<K>,
        set_slice: &mut [LeaseState<K>],
        set_tags: &mut [u32; LEASE_CACHE_WAYS],
        cur_ge: &mut u32,
        tok_ctx: (&PrehashedKey<K>, u64, u64),
        eq_key: E,
    ) -> RateLimitDecision
    where
        K: Clone,
        E: Copy + Fn(&K, &K) -> bool,
    {
        let (tok, expected_seed, now_ns): (&PrehashedKey<K>, u64, u64) = tok_ctx;
        if tok.limiter_seed != expected_seed {
            return self.check_prehashed_n_at_ns_with(tok, now_ns, 1, eq_key);
        }
        let tag: u32 = LeaseCache::<K>::ext_tag(tok.hash);
        let policy: &RateLimitPolicy = self.get_policy_ref();
        let shard: &KeyedShard<K> = unsafe { self.get_shards().get_unchecked(tok.shard_idx) };
        let ge: u32 = self.get_global_epoch().load(Ordering::Relaxed) as u32;
        *cur_ge = ge;
        {
            let guard: ShardReadGuard<'_, ShardMap<K>> =
                shard.get_map().read_with_owned_slot(reader_slot);
            if let Some(entry) =
                guard.get_by_hint_or_hash_with(tok.slot_hint, tok.hash, tok.key(), eq_key)
            {
                let target_way: Option<usize> =
                    LeaseCache::<K>::find_bound_in_ext_set(set_tags, set_slice, tag, tok.key())
                        .or_else(|| LeaseCache::<K>::find_free_in_set(set_slice, now_ns));
                if let Some(way) = target_way {
                    let lease: &mut LeaseState<K> = unsafe { set_slice.get_unchecked_mut(way) };
                    let decision: RateLimitDecision =
                        lease.refill_or_exact(policy, entry, ge, tok.key(), now_ns, K::clone);
                    unsafe {
                        *set_tags.get_unchecked_mut(way) =
                            if lease.has_binding() { tag } else { 0 };
                    }
                    return decision;
                }
                let decision: RateLimitDecision =
                    policy.check_n_atomic(entry.get_state(), now_ns, 1);
                entry.touch(now_ns);
                return decision;
            }
        }
        self.check_prehashed_n_at_ns_with(tok, now_ns, 1, eq_key)
    }

    /// Evaluates a high-capacity pre-hashed key batch through the thread-private 2048-slot extended lease cache
    /// with lookahead L1 prefetching and zero atomic RMWs or Dekker reader fences on lease hits.
    ///
    /// # Arguments
    ///
    /// - `&ReaderSlot<K>` - Caller's exclusively owned reader slot.
    /// - `&[&PrehashedKey<K>]` - Slice of pre-hashed key tokens.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    /// - `&mut Vec<RateLimitDecision>` - Destination buffer with capacity `>= keys.len()`.
    /// - `E` - Fast key-equality predicate comparing two `&K` references.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn check_prehashed_batch_lease_ext_with<E>(
        &self,
        reader_slot: &ReaderSlot<K>,
        keys: &[&PrehashedKey<K>],
        now_ns: u64,
        out: &mut Vec<RateLimitDecision>,
        eq_key: E,
    ) where
        K: Clone,
        E: Copy + Fn(&K, &K) -> bool,
    {
        let lease_cache: &mut LeaseCache<K> = unsafe { &mut *reader_slot.get_lease_cache_ptr() };
        let (ext_table, ext_tags): (&mut [LeaseState<K>], &mut [[u32; LEASE_CACHE_WAYS]]) =
            if lease_cache.mode() == LEASE_MODE_EXT {
                unsafe { lease_cache.get_mut_ext_parts_unchecked() }
            } else {
                lease_cache.promote_ext()
            };
        let expected_seed: u64 = self.get_hasher().get_seed();
        let mut cur_ge: u32 = self.get_global_epoch().load(Ordering::Relaxed) as u32;
        let limit: u64 = self.get_policy_ref().limit();
        let len: usize = keys.len();
        let dst: *mut RateLimitDecision = out.as_mut_ptr();
        let mut i: usize = 0;
        while i + 3 < len {
            let tok0: &PrehashedKey<K> = unsafe { keys.get_unchecked(i) };
            let tok1: &PrehashedKey<K> = unsafe { keys.get_unchecked(i + 1) };
            let tok2: &PrehashedKey<K> = unsafe { keys.get_unchecked(i + 2) };
            let tok3: &PrehashedKey<K> = unsafe { keys.get_unchecked(i + 3) };
            let s0: usize = (tok0.hash as usize) & EXT_LEASE_SET_MASK;
            let s1: usize = (tok1.hash as usize) & EXT_LEASE_SET_MASK;
            let s2: usize = (tok2.hash as usize) & EXT_LEASE_SET_MASK;
            let s3: usize = (tok3.hash as usize) & EXT_LEASE_SET_MASK;
            let b0: usize = s0 * LEASE_CACHE_WAYS;
            let b1: usize = s1 * LEASE_CACHE_WAYS;
            let b2: usize = s2 * LEASE_CACHE_WAYS;
            let b3: usize = s3 * LEASE_CACHE_WAYS;
            unsafe {
                ShardMap::<K>::prefetch_l1(ext_tags.as_ptr().add(s1));
                ShardMap::<K>::prefetch_l1(ext_table.as_ptr().add(b1));
                ShardMap::<K>::prefetch_l1(ext_tags.as_ptr().add(s2));
                ShardMap::<K>::prefetch_l1(ext_table.as_ptr().add(b2));
                ShardMap::<K>::prefetch_l1(ext_tags.as_ptr().add(s3));
                ShardMap::<K>::prefetch_l1(ext_table.as_ptr().add(b3));
            }
            let seeds_bad: u64 = ((tok0.limiter_seed ^ expected_seed)
                | (tok1.limiter_seed ^ expected_seed))
                | ((tok2.limiter_seed ^ expected_seed) | (tok3.limiter_seed ^ expected_seed));
            if seeds_bad == 0 {
                let d0: RateLimitDecision = {
                    let tags0: &mut [u32; LEASE_CACHE_WAYS] =
                        unsafe { ext_tags.get_unchecked_mut(s0) };
                    let set0: &mut [LeaseState<K>] =
                        unsafe { ext_table.get_unchecked_mut(b0..b0 + LEASE_CACHE_WAYS) };
                    if let Some(d) = LeaseCache::<K>::try_consume_in_ext_set_with(
                        tags0,
                        set0,
                        (LeaseCache::<K>::ext_tag(tok0.hash), cur_ge, now_ns, limit),
                        tok0.key(),
                        eq_key,
                    ) {
                        d
                    } else {
                        self.eval_prehashed_lease_miss_with(
                            reader_slot,
                            set0,
                            tags0,
                            &mut cur_ge,
                            (tok0, expected_seed, now_ns),
                            eq_key,
                        )
                    }
                };
                let d1: RateLimitDecision = {
                    let tags1: &mut [u32; LEASE_CACHE_WAYS] =
                        unsafe { ext_tags.get_unchecked_mut(s1) };
                    let set1: &mut [LeaseState<K>] =
                        unsafe { ext_table.get_unchecked_mut(b1..b1 + LEASE_CACHE_WAYS) };
                    if let Some(d) = LeaseCache::<K>::try_consume_in_ext_set_with(
                        tags1,
                        set1,
                        (LeaseCache::<K>::ext_tag(tok1.hash), cur_ge, now_ns, limit),
                        tok1.key(),
                        eq_key,
                    ) {
                        d
                    } else {
                        self.eval_prehashed_lease_miss_with(
                            reader_slot,
                            set1,
                            tags1,
                            &mut cur_ge,
                            (tok1, expected_seed, now_ns),
                            eq_key,
                        )
                    }
                };
                let d2: RateLimitDecision = {
                    let tags2: &mut [u32; LEASE_CACHE_WAYS] =
                        unsafe { ext_tags.get_unchecked_mut(s2) };
                    let set2: &mut [LeaseState<K>] =
                        unsafe { ext_table.get_unchecked_mut(b2..b2 + LEASE_CACHE_WAYS) };
                    if let Some(d) = LeaseCache::<K>::try_consume_in_ext_set_with(
                        tags2,
                        set2,
                        (LeaseCache::<K>::ext_tag(tok2.hash), cur_ge, now_ns, limit),
                        tok2.key(),
                        eq_key,
                    ) {
                        d
                    } else {
                        self.eval_prehashed_lease_miss_with(
                            reader_slot,
                            set2,
                            tags2,
                            &mut cur_ge,
                            (tok2, expected_seed, now_ns),
                            eq_key,
                        )
                    }
                };
                let d3: RateLimitDecision = {
                    let tags3: &mut [u32; LEASE_CACHE_WAYS] =
                        unsafe { ext_tags.get_unchecked_mut(s3) };
                    let set3: &mut [LeaseState<K>] =
                        unsafe { ext_table.get_unchecked_mut(b3..b3 + LEASE_CACHE_WAYS) };
                    if let Some(d) = LeaseCache::<K>::try_consume_in_ext_set_with(
                        tags3,
                        set3,
                        (LeaseCache::<K>::ext_tag(tok3.hash), cur_ge, now_ns, limit),
                        tok3.key(),
                        eq_key,
                    ) {
                        d
                    } else {
                        self.eval_prehashed_lease_miss_with(
                            reader_slot,
                            set3,
                            tags3,
                            &mut cur_ge,
                            (tok3, expected_seed, now_ns),
                            eq_key,
                        )
                    }
                };
                unsafe {
                    dst.add(i).write(d0);
                    dst.add(i + 1).write(d1);
                    dst.add(i + 2).write(d2);
                    dst.add(i + 3).write(d3);
                }
            } else {
                let d0: RateLimitDecision = self.eval_prehashed_lease_miss_with(
                    reader_slot,
                    unsafe { ext_table.get_unchecked_mut(b0..b0 + LEASE_CACHE_WAYS) },
                    unsafe { ext_tags.get_unchecked_mut(s0) },
                    &mut cur_ge,
                    (tok0, expected_seed, now_ns),
                    eq_key,
                );
                let d1: RateLimitDecision = self.eval_prehashed_lease_miss_with(
                    reader_slot,
                    unsafe { ext_table.get_unchecked_mut(b1..b1 + LEASE_CACHE_WAYS) },
                    unsafe { ext_tags.get_unchecked_mut(s1) },
                    &mut cur_ge,
                    (tok1, expected_seed, now_ns),
                    eq_key,
                );
                let d2: RateLimitDecision = self.eval_prehashed_lease_miss_with(
                    reader_slot,
                    unsafe { ext_table.get_unchecked_mut(b2..b2 + LEASE_CACHE_WAYS) },
                    unsafe { ext_tags.get_unchecked_mut(s2) },
                    &mut cur_ge,
                    (tok2, expected_seed, now_ns),
                    eq_key,
                );
                let d3: RateLimitDecision = self.eval_prehashed_lease_miss_with(
                    reader_slot,
                    unsafe { ext_table.get_unchecked_mut(b3..b3 + LEASE_CACHE_WAYS) },
                    unsafe { ext_tags.get_unchecked_mut(s3) },
                    &mut cur_ge,
                    (tok3, expected_seed, now_ns),
                    eq_key,
                );
                unsafe {
                    dst.add(i).write(d0);
                    dst.add(i + 1).write(d1);
                    dst.add(i + 2).write(d2);
                    dst.add(i + 3).write(d3);
                }
            }
            i += 4;
        }
        while i < len {
            let tok: &PrehashedKey<K> = unsafe { keys.get_unchecked(i) };
            let set_idx: usize = (tok.hash as usize) & EXT_LEASE_SET_MASK;
            let set_base: usize = set_idx * LEASE_CACHE_WAYS;
            let set_tags: &mut [u32; LEASE_CACHE_WAYS] =
                unsafe { ext_tags.get_unchecked_mut(set_idx) };
            let set_slice: &mut [LeaseState<K>] =
                unsafe { ext_table.get_unchecked_mut(set_base..set_base + LEASE_CACHE_WAYS) };
            let dec: RateLimitDecision = if tok.limiter_seed == expected_seed
                && let Some(d) = LeaseCache::<K>::try_consume_in_ext_set_with(
                    set_tags,
                    set_slice,
                    (LeaseCache::<K>::ext_tag(tok.hash), cur_ge, now_ns, limit),
                    tok.key(),
                    eq_key,
                ) {
                d
            } else {
                self.eval_prehashed_lease_miss_with(
                    reader_slot,
                    set_slice,
                    set_tags,
                    &mut cur_ge,
                    (tok, expected_seed, now_ns),
                    eq_key,
                )
            };
            unsafe {
                dst.add(i).write(dec);
            }
            i += 1;
        }
        unsafe {
            out.set_len(len);
        }
    }

    /// Implements the `check_prehashed_batch_at_ns_into_with` operation on [`Self`].
    ///
    /// # Arguments
    ///
    /// - `&[&PrehashedKey<K>]` - Shared reference to a `[&PrehashedKey<K>]`.
    /// - `u64` - A `u64` parameter.
    /// - `&mut Vec<RateLimitDecision>` - Mutable reference to a `Vec<RateLimitDecision>` (mutated in place).
    /// - `E` - A generic type parameter.
    fn check_prehashed_batch_at_ns_into_with<E>(
        &self,
        keys: &[&PrehashedKey<K>],
        now_ns: u64,
        out: &mut Vec<RateLimitDecision>,
        eq_key: E,
    ) where
        K: Clone,
        E: Copy + Fn(&K, &K) -> bool,
    {
        out.clear();
        let len: usize = keys.len();
        if len == 0 {
            return;
        }
        out.reserve(len);
        let (tid, reader_slot): (u64, &ReaderSlot<K>) = self.current_thread_reader();
        let owned: bool = if reader_slot.get_owner_tid().load(Ordering::Relaxed) == tid {
            true
        } else {
            reader_slot
                .get_owner_tid()
                .compare_exchange(0, tid, Ordering::Relaxed, Ordering::Relaxed)
                .is_ok()
        };
        if !owned {
            for &tok in keys {
                out.push(self.check_prehashed_n_at_ns_with(tok, now_ns, 1, eq_key));
            }
            return;
        }
        let policy: &RateLimitPolicy = self.get_policy_ref();
        if len > LEASE_CACHE_WAYS && policy.limit() >= LEASE_MIN_CAPACITY {
            self.check_prehashed_batch_lease_ext_with(reader_slot, keys, now_ns, out, eq_key);
            return;
        }
        let mut batch_guard: BatchReaderGuard<'_> =
            BatchReaderGuard::acquire(reader_slot.get_active());
        match policy {
            RateLimitPolicy::Gcra(cfg) => {
                let burst_offset_u128: u128 = cfg.get_burst_offset_ns();
                if burst_offset_u128 <= u64::MAX as u128 {
                    let burst_offset: u64 = burst_offset_u128 as u64;
                    let increment: u64 = cfg.get_emission_interval_ns();
                    let max_used_before: u64 = burst_offset - increment;
                    let idle_tat: u64 = now_ns.saturating_add(increment);
                    self.check_prehashed_batch_loop_with(
                        keys,
                        now_ns,
                        &mut batch_guard,
                        out,
                        |atomic: &AtomicU64| {
                            GcraCell::check_one_batch_atomic(
                                atomic,
                                cfg,
                                now_ns,
                                burst_offset,
                                increment,
                                max_used_before,
                                idle_tat,
                            )
                        },
                        eq_key,
                    );
                } else {
                    self.check_prehashed_batch_loop_with(
                        keys,
                        now_ns,
                        &mut batch_guard,
                        out,
                        |atomic: &AtomicU64| GcraCell::check_n_atomic(atomic, cfg, now_ns, 1),
                        eq_key,
                    );
                }
            }
            RateLimitPolicy::FixedWindow(cfg) => {
                let window_ns: u64 = cfg.get_window_ns();
                let cur_win_full: u64 = cfg.div_window(now_ns);
                let cur_win_low: u64 = cur_win_full & cfg.get_window_mask();
                let win_prefix: u64 = cur_win_low << cfg.get_count_bits();
                let base_rem_ns: u64 = window_ns - (now_ns - cur_win_full.wrapping_mul(window_ns));
                self.check_prehashed_batch_loop_with(
                    keys,
                    now_ns,
                    &mut batch_guard,
                    out,
                    |atomic: &AtomicU64| {
                        FixedWindowCell::check_one_batch_atomic(
                            atomic,
                            cfg,
                            now_ns,
                            win_prefix,
                            base_rem_ns,
                        )
                    },
                    eq_key,
                );
            }
            RateLimitPolicy::TokenBucket(cfg) => {
                if cfg.get_step_tokens() == 1 {
                    let step_ns: u64 = cfg.get_step_ns();
                    let (cur_step_full, base_rem_ns): (u64, u64) = if step_ns == 1 {
                        (now_ns, 1)
                    } else {
                        let q: u64 = cfg.div_step_ns(now_ns);
                        (q, step_ns - (now_ns - q.wrapping_mul(step_ns)))
                    };
                    let cur_step_shifted: u64 = cur_step_full << cfg.get_token_bits();
                    self.check_prehashed_batch_loop_with(
                        keys,
                        now_ns,
                        &mut batch_guard,
                        out,
                        |atomic: &AtomicU64| {
                            TokenBucketCell::check_one_batch_atomic(
                                atomic,
                                cfg,
                                now_ns,
                                cur_step_shifted,
                                base_rem_ns,
                            )
                        },
                        eq_key,
                    );
                } else {
                    self.check_prehashed_batch_loop_with(
                        keys,
                        now_ns,
                        &mut batch_guard,
                        out,
                        |atomic: &AtomicU64| {
                            TokenBucketCell::check_n_atomic(atomic, cfg, now_ns, 1)
                        },
                        eq_key,
                    );
                }
            }
        }
    }

    /// Checks and consumes 1 unit for each pre-hashed key in `keys` at `now_ns` into reusable `out`.
    ///
    /// # Arguments
    ///
    /// - `&[&PrehashedKey<K>]` - Slice of pre-hashed key tokens.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    /// - `&mut Vec<RateLimitDecision>` - Reusable output buffer cleared and populated in key order.
    #[inline]
    pub fn check_prehashed_batch_at_ns_into(
        &self,
        keys: &[&PrehashedKey<K>],
        now_ns: u64,
        out: &mut Vec<RateLimitDecision>,
    ) where
        K: Clone,
    {
        self.check_prehashed_batch_at_ns_into_with(keys, now_ns, out, |a: &K, b: &K| a == b);
    }

    /// Checks and consumes 1 unit for each pinned [`KeyHandle`] in `handles` at `now_ns` into `out`
    /// using 4-way software-pipelined lease evaluation with a loop-hoisted global epoch check.
    ///
    /// # Arguments
    ///
    /// - `&[KeyHandle<K>]` - Slice of owned shard-pinned key handles to evaluate in order.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    /// - `&mut Vec<RateLimitDecision>` - Reusable output buffer cleared and populated in handle order.
    #[inline]
    pub fn check_handles_batch_at_ns_into(
        &self,
        handles: &[KeyHandle<K>],
        now_ns: u64,
        out: &mut Vec<RateLimitDecision>,
    ) where
        K: Clone,
    {
        out.clear();
        let len: usize = handles.len();
        if len == 0 {
            return;
        }
        out.reserve(len);
        let Self { inner, .. } = self;
        let cur_ge: u32 = self.get_global_epoch().load(Ordering::Relaxed) as u32;
        let self_addr: usize = Arc::as_ptr(inner) as usize;
        let policy: &RateLimitPolicy = self.get_policy_ref();
        let policy_limit: u64 = policy.limit();
        let is_fixed_window: bool = matches!(policy, RateLimitPolicy::FixedWindow(_));
        let dst: *mut RateLimitDecision = out.as_mut_ptr();
        let mut i: usize = 0;
        while i + 3 < len {
            if i + 8 < len {
                unsafe {
                    ShardMap::<K>::prefetch_l1(handles.as_ptr().add(i + 8));
                    ShardMap::<K>::prefetch_l1(handles.as_ptr().add(i + 9));
                }
            }
            let h0: &KeyHandle<K> = unsafe { handles.get_unchecked(i) };
            let h1: &KeyHandle<K> = unsafe { handles.get_unchecked(i + 1) };
            let h2: &KeyHandle<K> = unsafe { handles.get_unchecked(i + 2) };
            let h3: &KeyHandle<K> = unsafe { handles.get_unchecked(i + 3) };
            let r0: u32 = h0.remaining_lease.get();
            let r1: u32 = h1.remaining_lease.get();
            let r2: u32 = h2.remaining_lease.get();
            let r3: u32 = h3.remaining_lease.get();
            let e0: u64 = now_ns.wrapping_sub(h0.anchor_ns.get());
            let e1: u64 = now_ns.wrapping_sub(h1.anchor_ns.get());
            let e2: u64 = now_ns.wrapping_sub(h2.anchor_ns.get());
            let e3: u64 = now_ns.wrapping_sub(h3.anchor_ns.get());
            let g01: u32 = (h0.global_epoch.get() ^ cur_ge) | (h1.global_epoch.get() ^ cur_ge);
            let g23: u32 = (h2.global_epoch.get() ^ cur_ge) | (h3.global_epoch.get() ^ cur_ge);
            let p01: usize =
                ((h0.inner_ptr as usize) ^ self_addr) | ((h1.inner_ptr as usize) ^ self_addr);
            let p23: usize =
                ((h2.inner_ptr as usize) ^ self_addr) | ((h3.inner_ptr as usize) ^ self_addr);
            let meta_diff: usize = ((g01 | g23) as usize) | (p01 | p23);
            let v0: u64 = h0.valid_span_ns.get();
            let v1: u64 = h1.valid_span_ns.get();
            let v2: u64 = h2.valid_span_ns.get();
            let v3: u64 = h3.valid_span_ns.get();
            let s01: bool = (e0 < v0) & (e1 < v1);
            let s23: bool = (e2 < v2) & (e3 < v3);
            let min_rem: u32 = r0.min(r1).min(r2.min(r3));
            if (meta_diff == 0) & (min_rem > 0) & (s01 & s23) {
                let n0: u32 = r0 - 1;
                let n1: u32 = r1 - 1;
                let n2: u32 = r2 - 1;
                let n3: u32 = r3 - 1;
                h0.remaining_lease.set(n0);
                h1.remaining_lease.set(n1);
                h2.remaining_lease.set(n2);
                h3.remaining_lease.set(n3);
                let (rst0, rst1, rst2, rst3): (u64, u64, u64, u64) = if is_fixed_window {
                    (v0 - e0, v1 - e1, v2 - e2, v3 - e3)
                } else {
                    (
                        h0.reset_after_ns.get(),
                        h1.reset_after_ns.get(),
                        h2.reset_after_ns.get(),
                        h3.reset_after_ns.get(),
                    )
                };
                let d0: RateLimitDecision = RateLimitDecision::new(
                    true,
                    h0.base_remaining.get() + u64::from(n0),
                    rst0,
                    0,
                    policy_limit,
                );
                let d1: RateLimitDecision = RateLimitDecision::new(
                    true,
                    h1.base_remaining.get() + u64::from(n1),
                    rst1,
                    0,
                    policy_limit,
                );
                let d2: RateLimitDecision = RateLimitDecision::new(
                    true,
                    h2.base_remaining.get() + u64::from(n2),
                    rst2,
                    0,
                    policy_limit,
                );
                let d3: RateLimitDecision = RateLimitDecision::new(
                    true,
                    h3.base_remaining.get() + u64::from(n3),
                    rst3,
                    0,
                    policy_limit,
                );
                unsafe {
                    dst.add(i).write(d0);
                    dst.add(i + 1).write(d1);
                    dst.add(i + 2).write(d2);
                    dst.add(i + 3).write(d3);
                }
            } else {
                let d0: RateLimitDecision = h0.check_at_ns(now_ns);
                let d1: RateLimitDecision = h1.check_at_ns(now_ns);
                let d2: RateLimitDecision = h2.check_at_ns(now_ns);
                let d3: RateLimitDecision = h3.check_at_ns(now_ns);
                unsafe {
                    dst.add(i).write(d0);
                    dst.add(i + 1).write(d1);
                    dst.add(i + 2).write(d2);
                    dst.add(i + 3).write(d3);
                }
            }
            i += 4;
        }
        while i < len {
            let h: &KeyHandle<K> = unsafe { handles.get_unchecked(i) };
            unsafe {
                dst.add(i).write(h.check_at_ns(now_ns));
            }
            i += 1;
        }
        unsafe {
            out.set_len(len);
        }
    }

    /// Checks and consumes 1 unit for each pinned [`KeyHandle`] in `handles` at `now_ns`,
    /// writing compact boolean admission results into `out` via a 4-way zero-indirection pipeline.
    ///
    /// # Arguments
    ///
    /// - `&[KeyHandle<K>]` - Slice of owned shard-pinned key handles to evaluate in order.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    /// - `&mut Vec<bool>` - Reusable boolean output buffer cleared and populated in handle order.
    #[inline]
    pub fn check_handles_batch_allowed_at_ns_into(
        &self,
        handles: &[KeyHandle<K>],
        now_ns: u64,
        out: &mut Vec<bool>,
    ) where
        K: Clone,
    {
        out.clear();
        let len: usize = handles.len();
        if len == 0 {
            return;
        }
        out.reserve(len);
        let Self { inner, .. } = self;
        let cur_ge: u32 = self.get_global_epoch().load(Ordering::Relaxed) as u32;
        let self_addr: usize = Arc::as_ptr(inner) as usize;
        let dst: *mut bool = out.as_mut_ptr();
        let mut i: usize = 0;
        while i + 3 < len {
            if i + 8 < len {
                unsafe {
                    ShardMap::<K>::prefetch_l1(handles.as_ptr().add(i + 8));
                    ShardMap::<K>::prefetch_l1(handles.as_ptr().add(i + 9));
                }
            }
            let h0: &KeyHandle<K> = unsafe { handles.get_unchecked(i) };
            let h1: &KeyHandle<K> = unsafe { handles.get_unchecked(i + 1) };
            let h2: &KeyHandle<K> = unsafe { handles.get_unchecked(i + 2) };
            let h3: &KeyHandle<K> = unsafe { handles.get_unchecked(i + 3) };
            let r0: u32 = h0.remaining_lease.get();
            let r1: u32 = h1.remaining_lease.get();
            let r2: u32 = h2.remaining_lease.get();
            let r3: u32 = h3.remaining_lease.get();
            let meta_diff: usize = (((h0.global_epoch.get() ^ cur_ge)
                | (h1.global_epoch.get() ^ cur_ge)
                | (h2.global_epoch.get() ^ cur_ge)
                | (h3.global_epoch.get() ^ cur_ge)) as usize)
                | ((h0.inner_ptr as usize) ^ self_addr)
                | ((h1.inner_ptr as usize) ^ self_addr)
                | ((h2.inner_ptr as usize) ^ self_addr)
                | ((h3.inner_ptr as usize) ^ self_addr);
            let spans_ok: bool = (now_ns.wrapping_sub(h0.anchor_ns.get()) < h0.valid_span_ns.get())
                & (now_ns.wrapping_sub(h1.anchor_ns.get()) < h1.valid_span_ns.get())
                & (now_ns.wrapping_sub(h2.anchor_ns.get()) < h2.valid_span_ns.get())
                & (now_ns.wrapping_sub(h3.anchor_ns.get()) < h3.valid_span_ns.get());
            if (meta_diff == 0) & (r0.min(r1).min(r2).min(r3) > 0) & spans_ok {
                h0.remaining_lease.set(r0 - 1);
                h1.remaining_lease.set(r1 - 1);
                h2.remaining_lease.set(r2 - 1);
                h3.remaining_lease.set(r3 - 1);
                unsafe {
                    dst.add(i).cast::<[bool; 4]>().write_unaligned([true; 4]);
                }
            } else {
                unsafe {
                    dst.add(i).write(h0.check_at_ns(now_ns).is_allowed());
                    dst.add(i + 1).write(h1.check_at_ns(now_ns).is_allowed());
                    dst.add(i + 2).write(h2.check_at_ns(now_ns).is_allowed());
                    dst.add(i + 3).write(h3.check_at_ns(now_ns).is_allowed());
                }
            }
            i += 4;
        }
        while i < len {
            let h: &KeyHandle<K> = unsafe { handles.get_unchecked(i) };
            unsafe {
                dst.add(i).write(h.check_at_ns(now_ns).is_allowed());
            }
            i += 1;
        }
        unsafe {
            out.set_len(len);
        }
    }

    /// Checks and consumes 1 unit for each pinned [`KeyHandle`] in `handles` using a single clock read into `out`.
    ///
    /// # Arguments
    ///
    /// - `&[KeyHandle<K>]` - Slice of owned shard-pinned key handles to evaluate in order.
    /// - `&mut Vec<RateLimitDecision>` - Reusable output buffer cleared and populated in handle order.
    #[inline]
    pub fn check_handles_batch_into(
        &self,
        handles: &[KeyHandle<K>],
        out: &mut Vec<RateLimitDecision>,
    ) where
        K: Clone,
    {
        self.check_handles_batch_at_ns_into(handles, self.get_clock().now_ns(), out);
    }

    /// Checks and consumes 1 unit for each pinned [`KeyHandle`] in `handles` using a single clock read.
    ///
    /// # Arguments
    ///
    /// - `&[KeyHandle<K>]` - Slice of owned shard-pinned key handles to evaluate in order.
    ///
    /// # Returns
    ///
    /// - `Vec<RateLimitDecision>` - Decisions aligned with `handles`.
    #[inline]
    pub fn check_handles_batch(&self, handles: &[KeyHandle<K>]) -> Vec<RateLimitDecision>
    where
        K: Clone,
    {
        let mut out: Vec<RateLimitDecision> = Vec::with_capacity(handles.len());
        self.check_handles_batch_at_ns_into(handles, self.get_clock().now_ns(), &mut out);
        out
    }

    /// Checks and consumes 1 unit for each key in `keys` using a single monotonic clock read.
    ///
    /// # Arguments
    ///
    /// - `&[&Q]` - Slice of borrowed keys to evaluate in order.
    ///
    /// # Returns
    ///
    /// - `Vec<RateLimitDecision>` - Decisions aligned with `keys`.
    pub fn check_batch<Q>(&self, keys: &[&Q]) -> Vec<RateLimitDecision>
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ToOwned<Owned = K> + ?Sized,
    {
        self.check_batch_at_ns(keys, self.get_clock().now_ns())
    }

    /// Checks and consumes 1 unit for each key in `keys` at explicit monotonic timestamp `now_ns`.
    ///
    /// Amortizes the per-thread Dekker `SeqCst` reader fence once across contiguous warm hits.
    ///
    /// # Arguments
    ///
    /// - `&[&Q]` - Slice of borrowed keys to evaluate in order.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `Vec<RateLimitDecision>` - Decisions aligned with `keys`.
    pub fn check_batch_at_ns<Q>(&self, keys: &[&Q], now_ns: u64) -> Vec<RateLimitDecision>
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ToOwned<Owned = K> + ?Sized,
    {
        let mut decisions: Vec<RateLimitDecision> = Vec::with_capacity(keys.len());
        self.check_batch_at_ns_into(keys, now_ns, &mut decisions);
        decisions
    }

    /// Evicts all entries whose last-seen timestamp is strictly earlier than `cutoff_ns`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Exclusive monotonic cutoff timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `usize` - Total number of evicted keys across all shards.
    pub fn evict_older_than_ns(&self, cutoff_ns: u64) -> usize {
        if self.is_empty() {
            return 0;
        }
        let reader_slots: &[ReaderSlot<K>] = self.get_reader_slots();
        let overflow: &OverflowReaders = self.get_overflow_readers();
        let (tid, reader_slot): (u64, &ReaderSlot<K>) = self.current_thread_reader();
        let owned: bool = reader_slot.get_owner_tid().load(Ordering::Relaxed) == tid
            || reader_slot
                .get_owner_tid()
                .compare_exchange(0, tid, Ordering::Relaxed, Ordering::Relaxed)
                .is_ok();
        if !owned {
            return self.evict_older_than_overflow(
                cutoff_ns,
                reader_slot,
                reader_slots,
                overflow,
                tid,
            );
        }
        let mut removed: usize = 0;
        let mut batch_guard: BatchReaderGuard<'_> =
            BatchReaderGuard::acquire(reader_slot.get_active());
        for shard in self.get_shards() {
            if shard.get_count().load(Ordering::Relaxed) == 0 {
                continue;
            }
            let lock: &ShardRwLock<ShardMap<K>> = shard.get_map();
            let has_older: bool = if lock.get_writer_flag().load(Ordering::Relaxed) == 0 {
                let map_ref: &ShardMap<K> = unsafe { &*lock.get_data().get() };
                map_ref.has_older_than(cutoff_ns)
            } else {
                Self::shard_has_older_contended(
                    shard,
                    cutoff_ns,
                    reader_slot,
                    overflow,
                    tid,
                    &mut batch_guard,
                )
            };
            if has_older {
                removed += self.evict_shard_older_than(
                    shard,
                    cutoff_ns,
                    reader_slots,
                    overflow,
                    &mut batch_guard,
                );
            }
        }
        removed
    }

    /// Cold contended read-check path for `evict_older_than_ns` when a writer flag is active on a shard.
    ///
    /// # Arguments
    ///
    /// - `&KeyedShard<K>` - Shard with an active writer flag.
    /// - `u64` - Exclusive nanosecond cutoff timestamp.
    /// - `&ReaderSlot<K>` - Current thread's reader slot.
    /// - `&OverflowReaders` - Shared overflow reader counter.
    /// - `u64` - Current thread token.
    /// - `&mut BatchReaderGuard<'_>` - Active batch reader guard to pause across slow read.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the shard contains at least one stale entry.
    #[cold]
    #[inline(never)]
    fn shard_has_older_contended(
        shard: &KeyedShard<K>,
        cutoff_ns: u64,
        reader_slot: &ReaderSlot<K>,
        overflow: &OverflowReaders,
        tid: u64,
        batch_guard: &mut BatchReaderGuard<'_>,
    ) -> bool {
        batch_guard.pause();
        let found: bool = {
            let read_guard: ShardReadGuard<'_, ShardMap<K>> =
                shard.read_map(reader_slot, overflow, tid);
            read_guard.has_older_than(cutoff_ns)
        };
        batch_guard.resume();
        found
    }

    /// Cold write-eviction path for `evict_older_than_ns` when a shard has at least one stale entry.
    ///
    /// # Arguments
    ///
    /// - `&KeyedShard<K>` - Target shard to sweep under write lock.
    /// - `u64` - Exclusive nanosecond cutoff timestamp.
    /// - `&[ReaderSlot<K>]` - All per-thread reader slots.
    /// - `&OverflowReaders` - Shared overflow reader counter.
    /// - `&mut BatchReaderGuard<'_>` - Active batch reader guard paused during write lock.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of stale entries evicted from `shard`.
    #[cold]
    #[inline(never)]
    fn evict_shard_older_than(
        &self,
        shard: &KeyedShard<K>,
        cutoff_ns: u64,
        reader_slots: &[ReaderSlot<K>],
        overflow: &OverflowReaders,
        batch_guard: &mut BatchReaderGuard<'_>,
    ) -> usize {
        batch_guard.pause();
        let mut guard: ShardWriteGuard<'_, ShardMap<K>> = shard.write_map(reader_slots, overflow);
        let evicted: usize = guard.retain_newer_than(cutoff_ns);
        self.bump_shard_epoch(shard);
        shard.get_count().store(guard.len(), Ordering::Relaxed);
        self.get_total_len().fetch_sub(evicted, Ordering::Relaxed);
        drop(guard);
        batch_guard.resume();
        evicted
    }

    /// Cold overflow-reader fallback for `evict_older_than_ns` when the thread does not own its reader slot.
    ///
    /// # Arguments
    ///
    /// - `u64` - Exclusive nanosecond cutoff timestamp.
    /// - `&ReaderSlot<K>` - Current thread's hashed reader slot.
    /// - `&[ReaderSlot<K>]` - All per-thread reader slots.
    /// - `&OverflowReaders` - Shared overflow reader counter.
    /// - `u64` - Current thread token.
    ///
    /// # Returns
    ///
    /// - `usize` - Total number of evicted keys.
    #[cold]
    #[inline(never)]
    fn evict_older_than_overflow(
        &self,
        cutoff_ns: u64,
        reader_slot: &ReaderSlot<K>,
        reader_slots: &[ReaderSlot<K>],
        overflow: &OverflowReaders,
        tid: u64,
    ) -> usize {
        let mut removed: usize = 0;
        for shard in self.get_shards() {
            if shard.get_count().load(Ordering::Relaxed) == 0 {
                continue;
            }
            let has_older: bool = {
                let read_guard: ShardReadGuard<'_, ShardMap<K>> =
                    shard.read_map(reader_slot, overflow, tid);
                read_guard.has_older_than(cutoff_ns)
            };
            if !has_older {
                continue;
            }
            let mut guard: ShardWriteGuard<'_, ShardMap<K>> =
                shard.write_map(reader_slots, overflow);
            let evicted: usize = guard.retain_newer_than(cutoff_ns);
            self.bump_shard_epoch(shard);
            shard.get_count().store(guard.len(), Ordering::Relaxed);
            self.get_total_len().fetch_sub(evicted, Ordering::Relaxed);
            removed += evicted;
        }
        removed
    }
}

/// Zero-heap-chase `&str` fast-path methods for [`KeyedRateLimiter<InlineKey>`].
impl KeyedRateLimiter<InlineKey> {
    /// Checks and consumes 1 unit for `key` using the embedded monotonic clock with inline SSO storage.
    ///
    /// # Arguments
    ///
    /// - `&str` - Borrowed UTF-8 key slice.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_str(&self, key: &str) -> RateLimitDecision {
        self.check_str_n_at_ns(key, self.get_clock().now_ns(), 1)
    }

    /// Checks and consumes 1 unit for `key` at monotonic timestamp `now_ns` with inline SSO storage.
    ///
    /// # Arguments
    ///
    /// - `&str` - Borrowed UTF-8 key slice.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_str_at_ns(&self, key: &str, now_ns: u64) -> RateLimitDecision {
        self.check_str_n_at_ns(key, now_ns, 1)
    }

    /// Checks and consumes `cost` units for `key` at monotonic timestamp `now_ns` with inline SSO storage.
    ///
    /// # Arguments
    ///
    /// - `&str` - Borrowed UTF-8 key slice.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    /// - `u64` - Number of quota units to consume.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_str_n_at_ns(&self, key: &str, now_ns: u64, cost: u64) -> RateLimitDecision {
        self.check_n_at_ns_with(
            key,
            now_ns,
            cost,
            |q: &str| self.get_hasher().hash_str(q),
            InlineKey::from_str_slice,
            |stored: &InlineKey, query: &str| stored.eq_bytes(query.as_bytes()),
        )
    }

    /// Checks and consumes 1 unit for each `&str` key in `keys` at `now_ns` into reusable `out`.
    ///
    /// # Arguments
    ///
    /// - `&[&str]` - Slice of borrowed UTF-8 keys to evaluate in order.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    /// - `&mut Vec<RateLimitDecision>` - Reusable output buffer cleared and populated in key order.
    #[inline]
    pub fn check_str_batch_at_ns_into(
        &self,
        keys: &[&str],
        now_ns: u64,
        out: &mut Vec<RateLimitDecision>,
    ) {
        self.check_batch_at_ns_into_with(
            keys,
            now_ns,
            out,
            (
                |q: &str| self.get_hasher().hash_str(q),
                |a: &str, b: &str| self.get_hasher().hash_str_pair(a, b),
            ),
            InlineKey::from_str_slice,
            |stored: &InlineKey, query: &str| stored.eq_bytes(query.as_bytes()),
        );
    }

    /// Pre-hashes a `&str` into a compact SSO [`PrehashedKey<InlineKey>`] token with a snapshot slot hint.
    ///
    /// # Arguments
    ///
    /// - `&str` - Borrowed UTF-8 key slice.
    ///
    /// # Returns
    ///
    /// - `PrehashedKey<InlineKey>` - Pre-hashed inline key token.
    #[inline]
    pub fn prehash_str(&self, key: &str) -> PrehashedKey<InlineKey> {
        let hash: u64 = self.get_hasher().hash_str(key);
        let shard_idx: usize = ((hash >> KEYED_SHARD_SHIFT) as usize) & KEYED_SHARD_MASK;
        let shard: &KeyedShard<InlineKey> = unsafe { self.get_shards().get_unchecked(shard_idx) };
        let (tid, reader_slot): (u64, &ReaderSlot<InlineKey>) = self.current_thread_reader();
        let guard: ShardReadGuard<'_, ShardMap<InlineKey>> =
            shard.read_map(reader_slot, self.get_overflow_readers(), tid);
        let slot_hint: u32 =
            guard.find_slot_hint_with(hash, key, |stored: &InlineKey, query: &str| {
                stored.eq_bytes(query.as_bytes())
            });
        drop(guard);
        PrehashedKey {
            hash,
            shard_idx,
            limiter_seed: self.get_hasher().get_seed(),
            slot_hint,
            key: InlineKey::from_str_slice(key),
        }
    }

    /// Checks and consumes 1 unit for a pre-hashed [`InlineKey`] token at `now_ns` with zero hashing.
    ///
    /// # Arguments
    ///
    /// - `&PrehashedKey<InlineKey>` - Pre-hashed inline key token.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_prehashed_str_at_ns(
        &self,
        key: &PrehashedKey<InlineKey>,
        now_ns: u64,
    ) -> RateLimitDecision {
        self.check_prehashed_n_at_ns_with(key, now_ns, 1, InlineKey::eq_inline)
    }

    /// Creates a direct owned shard-pinned [`KeyHandle<InlineKey>`] for `&str` key `key`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Borrowed UTF-8 key slice.
    ///
    /// # Returns
    ///
    /// - `KeyHandle<InlineKey>` - Owned direct handle bound to this limiter.
    #[inline]
    pub fn key_handle_str(&self, key: &str) -> KeyHandle<InlineKey> {
        let hash: u64 = self.get_hasher().hash_str(key);
        let shard_idx: usize = ((hash >> KEYED_SHARD_SHIFT) as usize) & KEYED_SHARD_MASK;
        let shard: &KeyedShard<InlineKey> = unsafe { self.get_shards().get_unchecked(shard_idx) };
        let (tid, reader_slot): (u64, &ReaderSlot<InlineKey>) = self.current_thread_reader();
        let guard: ShardReadGuard<'_, ShardMap<InlineKey>> =
            shard.read_map(reader_slot, self.get_overflow_readers(), tid);
        let entry_ptr: *const KeyEntry = guard
            .get_by_hash_with(hash, key, |stored: &InlineKey, query: &str| {
                stored.eq_bytes(query.as_bytes())
            })
            .map_or(ptr::null(), |e: &KeyEntry| e as *const KeyEntry);
        let (shard_epoch, global_epoch): (u64, u32) = if entry_ptr.is_null() {
            (0, 0)
        } else {
            (
                shard.get_epoch().load(Ordering::Relaxed),
                self.get_global_epoch().load(Ordering::Relaxed) as u32,
            )
        };
        drop(guard);
        let Self { inner, .. } = self;
        let shard_ptr: *const KeyedShard<InlineKey> = shard as *const KeyedShard<InlineKey>;
        let inner_ptr: *const KeyedLimiterInner<InlineKey> = Arc::as_ptr(inner);
        KeyHandle {
            inner_ptr,
            anchor_ns: Cell::new(0),
            valid_span_ns: Cell::new(0),
            base_remaining: Cell::new(0),
            reset_after_ns: Cell::new(0),
            policy_limit: self.get_policy_ref().limit(),
            global_epoch: Cell::new(global_epoch),
            exact_window_reset: Cell::new(false),
            remaining_lease: Cell::new(0),
            shard_ptr,
            shard_epoch: Cell::new(shard_epoch),
            entry_ptr: Cell::new(entry_ptr),
            hash,
            limiter: self.clone(),
            key: InlineKey::from_str_slice(key),
        }
    }

    /// Checks and consumes 1 unit for each pre-hashed [`InlineKey`] token in `keys` at `now_ns` into `out`.
    ///
    /// # Arguments
    ///
    /// - `&[&PrehashedKey<InlineKey>]` - Slice of pre-hashed inline key tokens.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    /// - `&mut Vec<RateLimitDecision>` - Reusable output buffer cleared and populated in key order.
    #[inline]
    pub fn check_prehashed_str_batch_at_ns_into(
        &self,
        keys: &[&PrehashedKey<InlineKey>],
        now_ns: u64,
        out: &mut Vec<RateLimitDecision>,
    ) {
        self.check_prehashed_batch_at_ns_into_with(keys, now_ns, out, InlineKey::eq_inline);
    }
}

unsafe impl<K: Send + Sync> Send for KeyHandle<K> {}

/// Clone support for [`KeyHandle`].
impl<K> Clone for KeyHandle<K>
where
    K: Clone,
{
    /// Clones this direct key handle with a fresh empty inline lease so clones never double-spend permits.
    ///
    /// # Returns
    ///
    /// - `Self` - Cloned direct handle targeting the same key and shard.
    #[inline]
    fn clone(&self) -> Self {
        let Self {
            inner_ptr,
            global_epoch,
            limiter,
            shard_ptr,
            entry_ptr,
            shard_epoch,
            policy_limit,
            hash,
            key,
            ..
        } = self;
        Self {
            inner_ptr: *inner_ptr,
            anchor_ns: Cell::new(0),
            valid_span_ns: Cell::new(0),
            base_remaining: Cell::new(0),
            reset_after_ns: Cell::new(0),
            policy_limit: *policy_limit,
            global_epoch: Cell::new(global_epoch.get()),
            exact_window_reset: Cell::new(false),
            remaining_lease: Cell::new(0),
            shard_ptr: *shard_ptr,
            shard_epoch: Cell::new(shard_epoch.get()),
            entry_ptr: Cell::new(entry_ptr.get()),
            hash: *hash,
            limiter: limiter.clone(),
            key: key.clone(),
        }
    }
}

/// Debug formatting for [`KeyHandle`].
impl<K> fmt::Debug for KeyHandle<K>
where
    K: fmt::Debug,
{
    /// Formats key identity, pinned status, epoch, and remaining inline lease count.
    ///
    /// # Arguments
    ///
    /// - `&mut fmt::Formatter<'_>` - Output formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting outcome.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KeyHandle")
            .field("shard_epoch", &self.shard_epoch.get())
            .field("pinned", &!self.entry_ptr.get().is_null())
            .field("remaining_lease", &self.remaining_lease.get())
            .field("key", &self.key)
            .finish()
    }
}

/// Zero-probe direct shard-pinned operations for [`KeyHandle`].
impl<K> KeyHandle<K>
where
    K: Eq + Hash + Clone,
{
    /// Borrows the owned key associated with this handle.
    ///
    /// # Returns
    ///
    /// - `&K` - Reference to the owned key.
    #[inline(always)]
    pub fn key(&self) -> &K {
        let Self { key, .. } = self;
        key
    }

    /// Checks and consumes 1 unit for this pinned key using the limiter's embedded monotonic clock.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check(&self) -> RateLimitDecision {
        let Self { limiter, .. } = self;
        self.check_at_ns(limiter.get_clock().now_ns())
    }

    /// Checks and consumes `cost` units for this pinned key using the limiter's embedded monotonic clock.
    ///
    /// # Arguments
    ///
    /// - `u64` - Number of quota units to consume.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_n(&self, cost: u64) -> RateLimitDecision {
        let Self { limiter, .. } = self;
        self.check_n_at_ns(limiter.get_clock().now_ns(), cost)
    }

    /// Consumes 1 permit from an already-validated hot inline lease without repeating guard checks.
    ///
    /// # Arguments
    ///
    /// - `u64` - Elapsed nanoseconds `now_ns - anchor_ns` strictly less than `valid_span_ns`.
    /// - `u32` - Positive pre-loaded `remaining_lease` value (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admitted decision for the consumed permit.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn consume_hot_lease_unchecked(
        &self,
        elapsed_ns: u64,
        rem: u32,
    ) -> RateLimitDecision {
        let Self {
            policy_limit,
            valid_span_ns,
            base_remaining,
            reset_after_ns,
            exact_window_reset,
            remaining_lease,
            ..
        } = self;
        let next_rem: u32 = rem - 1;
        remaining_lease.set(next_rem);
        let rem_units: u64 = base_remaining.get() + u64::from(next_rem);
        let reset_ns: u64 = if exact_window_reset.get() {
            valid_span_ns.get() - elapsed_ns
        } else {
            reset_after_ns.get()
        };
        RateLimitDecision::new(true, rem_units, reset_ns, 0, *policy_limit)
    }

    /// Checks and consumes 1 unit for this pinned key at explicit monotonic timestamp `now_ns`.
    ///
    /// Uses an inline epoch-validated permit lease on high-capacity limiters (`limit >= 1024`),
    /// eliminating shard probing, key equality, reader-slot fences, and atomic RMWs on hits.
    ///
    /// # Arguments
    ///
    /// - `u64` - Monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_at_ns(&self, now_ns: u64) -> RateLimitDecision {
        let Self {
            inner_ptr,
            anchor_ns,
            valid_span_ns,
            global_epoch,
            remaining_lease,
            ..
        } = self;
        let rem: u32 = remaining_lease.get();
        let cur_ge: u32 = unsafe { &**inner_ptr }.global_epoch.load(Ordering::Relaxed) as u32;
        let elapsed: u64 = now_ns.wrapping_sub(anchor_ns.get());
        if (rem > 0) & (cur_ge == global_epoch.get()) & (elapsed < valid_span_ns.get()) {
            return self.consume_hot_lease_unchecked(elapsed, rem);
        }
        self.check_n_at_ns_cold(now_ns, 1)
    }

    /// Checks and consumes `cost` units for this pinned key at explicit monotonic timestamp `now_ns`.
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
    pub fn check_n_at_ns(&self, now_ns: u64, cost: u64) -> RateLimitDecision {
        if cost == 1 {
            return self.check_at_ns(now_ns);
        }
        self.check_n_at_ns_cold(now_ns, cost)
    }

    /// Cold pinned-entry refill and fallback path invoked on lease depletion, `cost != 1`, or epoch mismatch.
    ///
    /// # Arguments
    ///
    /// - `u64` - Monotonic timestamp in nanoseconds.
    /// - `u64` - Number of quota units to consume.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Resolved admission decision.
    #[cold]
    #[inline(never)]
    fn check_n_at_ns_cold(&self, now_ns: u64, cost: u64) -> RateLimitDecision {
        let Self {
            global_epoch,
            limiter,
            shard_ptr,
            entry_ptr,
            shard_epoch,
            policy_limit,
            anchor_ns,
            valid_span_ns,
            base_remaining,
            reset_after_ns,
            exact_window_reset,
            remaining_lease,
            hash,
            key,
            ..
        } = self;
        let shard: &KeyedShard<K> = unsafe { &**shard_ptr };
        let policy: &RateLimitPolicy = limiter.get_policy_ref();
        let (tid, reader_slot): (u64, &ReaderSlot<K>) = limiter.current_thread_reader();
        let guard: ShardReadGuard<'_, ShardMap<K>> =
            shard.read_map(reader_slot, limiter.get_overflow_readers(), tid);
        let cur_se: u64 = shard.get_epoch().load(Ordering::Relaxed);
        let entry_opt: Option<&KeyEntry> = if cur_se == shard_epoch.get() {
            Some(unsafe { &*entry_ptr.get() })
        } else if let Some(found) =
            guard.get_by_hash_with(*hash, key, |stored: &K, query: &K| stored == query)
        {
            entry_ptr.set(found as *const KeyEntry);
            shard_epoch.set(cur_se);
            Some(found)
        } else {
            None
        };
        if let Some(entry) = entry_opt {
            global_epoch.set(limiter.get_global_epoch().load(Ordering::Relaxed) as u32);
            if cost == 1 && *policy_limit >= LEASE_MIN_CAPACITY {
                let batch_size: u64 = LeaseState::<K>::lease_batch_size(*policy_limit);
                let batch_decision: RateLimitDecision =
                    policy.check_n_atomic(entry.get_state(), now_ns, batch_size);
                entry.touch(now_ns);
                if batch_decision.is_allowed() {
                    let is_fixed_window: bool = matches!(policy, RateLimitPolicy::FixedWindow(_));
                    let batch_rem: u64 = batch_decision.get_remaining();
                    let batch_reset: u64 = batch_decision.get_reset_after_ns();
                    let extra: u32 = (batch_size - 1) as u32;
                    remaining_lease.set(extra);
                    anchor_ns.set(now_ns);
                    let valid_until: u64 = if is_fixed_window {
                        now_ns.saturating_add(batch_reset)
                    } else {
                        now_ns.saturating_add(LEASE_MAX_DRIFT_NS)
                    };
                    valid_span_ns.set(valid_until - now_ns);
                    base_remaining.set(batch_rem);
                    reset_after_ns.set(batch_reset);
                    exact_window_reset.set(is_fixed_window);
                    return RateLimitDecision::new(
                        true,
                        batch_rem + u64::from(extra),
                        batch_reset,
                        0,
                        *policy_limit,
                    );
                }
                remaining_lease.set(0);
                return policy.check_n_atomic(entry.get_state(), now_ns, 1);
            }
            let decision: RateLimitDecision =
                policy.check_n_atomic(entry.get_state(), now_ns, cost);
            entry.touch(now_ns);
            return decision;
        }
        drop(guard);
        remaining_lease.set(0);
        limiter.check_n_at_ns_with(
            key,
            now_ns,
            cost,
            |_: &K| *hash,
            K::clone,
            |a: &K, b: &K| a == b,
        )
    }

    /// Inspects availability for this pinned key using the embedded clock without mutating state.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Non-mutating availability snapshot.
    #[inline(always)]
    pub fn peek(&self) -> RateLimitDecision {
        let Self { limiter, .. } = self;
        self.peek_at_ns(limiter.get_clock().now_ns())
    }

    /// Inspects availability for this pinned key at `now_ns` without mutating state.
    ///
    /// # Arguments
    ///
    /// - `u64` - Monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Non-mutating availability snapshot.
    #[inline(always)]
    pub fn peek_at_ns(&self, now_ns: u64) -> RateLimitDecision {
        let Self {
            limiter,
            shard_ptr,
            shard_epoch,
            entry_ptr,
            hash,
            key,
            ..
        } = self;
        let shard: &KeyedShard<K> = unsafe { &**shard_ptr };
        let (tid, reader_slot): (u64, &ReaderSlot<K>) = limiter.current_thread_reader();
        let guard: ShardReadGuard<'_, ShardMap<K>> =
            shard.read_map(reader_slot, limiter.get_overflow_readers(), tid);
        let cur_se: u64 = shard.get_epoch().load(Ordering::Relaxed);
        if cur_se == shard_epoch.get() {
            return limiter
                .get_policy_ref()
                .peek_atomic(unsafe { &*entry_ptr.get() }.get_state(), now_ns);
        }
        if let Some(found) =
            guard.get_by_hash_with(*hash, key, |stored: &K, query: &K| stored == query)
        {
            entry_ptr.set(found as *const KeyEntry);
            shard_epoch.set(cur_se);
            return limiter
                .get_policy_ref()
                .peek_atomic(found.get_state(), now_ns);
        }
        drop(guard);
        limiter.peek_at_ns(key, now_ns)
    }
}

#[cfg(test)]
#[path = "../../tests/evict_contention/mod.rs"]
mod tests;
