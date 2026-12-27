use super::*;

/// Implements the `BroadcastMapTrait` for any type that also implements `Clone` and `Debug`.
/// This blanket implementation allows any clonable and debuggable type to be used in the broadcast system.
impl<T> BroadcastMapTrait for T where T: Clone + Debug {}

/// Compact UTF-8 key operations for `SmallKey`.
impl SmallKey {
    /// Constructs a `SmallKey` storing short strings inline and longer strings on the heap.
    ///
    /// # Arguments
    ///
    /// - `&str` - Source UTF-8 key slice.
    ///
    /// # Returns
    ///
    /// - `Self` - Compact inline or heap-backed key.
    #[inline(always)]
    pub(super) fn from_slice(key: &str) -> Self {
        let raw: &[u8] = key.as_bytes();
        let len: usize = raw.len();
        if len <= SMALL_KEY_CAP {
            let mut buf: [u8; SMALL_KEY_CAP] = [0u8; SMALL_KEY_CAP];
            buf[..len].copy_from_slice(raw);
            return Self::Inline {
                len: len as u8,
                bytes: buf,
            };
        }
        Self::Heap(key.to_owned())
    }

    /// Borrows the key as a UTF-8 string slice.
    ///
    /// # Returns
    ///
    /// - `&str` - String slice view of the stored key.
    #[inline(always)]
    pub(super) fn as_str(&self) -> &str {
        match self {
            Self::Inline { len, bytes } => unsafe {
                str::from_utf8_unchecked(bytes.get_unchecked(..(*len as usize)))
            },
            Self::Heap(text) => text.as_str(),
        }
    }

    /// Compares this key directly against `other` UTF-8 bytes without slice indirection or `memcmp`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Candidate UTF-8 key bytes.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when both byte sequences are identical.
    #[inline(always)]
    pub(super) fn eq_bytes(&self, other: &[u8]) -> bool {
        match self {
            Self::Inline { len, bytes } => {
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
            Self::Heap(text) => text.as_bytes() == other,
        }
    }

    /// Compares two `SmallKey` values with a branchless 22-byte inline fast path.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Second `SmallKey` to compare against.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when both keys contain identical UTF-8 bytes.
    #[inline(always)]
    pub(super) fn eq_small(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Inline {
                    len: a_len,
                    bytes: a_bytes,
                },
                Self::Inline {
                    len: b_len,
                    bytes: b_bytes,
                },
            ) => {
                let a: *const u8 = a_bytes.as_ptr();
                let b: *const u8 = b_bytes.as_ptr();
                unsafe {
                    let a0: u64 = a.cast::<u64>().read_unaligned();
                    let b0: u64 = b.cast::<u64>().read_unaligned();
                    let a1: u64 = a.add(8).cast::<u64>().read_unaligned();
                    let b1: u64 = b.add(8).cast::<u64>().read_unaligned();
                    let a2: u64 = a.add(14).cast::<u64>().read_unaligned();
                    let b2: u64 = b.add(14).cast::<u64>().read_unaligned();
                    (*a_len == *b_len) & (((a0 ^ b0) | (a1 ^ b1) | (a2 ^ b2)) == 0)
                }
            }
            (Self::Heap(a), Self::Heap(b)) => a == b,
            _ => false,
        }
    }
}

/// Construction and inspection helpers for [`PrehashedKey`].
impl PrehashedKey {
    /// Precomputes the 64-bit hash and shard index for `key`.
    ///
    /// # Arguments
    ///
    /// - `K` - Topic key convertible to `str`.
    ///
    /// # Returns
    ///
    /// - `Self` - Pre-hashed key ready for zero-hash [`BroadcastMap`] lookups and sends.
    #[inline(always)]
    pub fn new<K>(key: K) -> Self
    where
        K: AsRef<str>,
    {
        let key_ref: &str = key.as_ref();
        let hash: u64 = hash_bytes(HASH_SECRET_0, key_ref.as_bytes());
        let shard_idx: usize = ((hash >> MAP_SHARD_SHIFT) as usize) & MAP_SHARD_MASK;
        Self {
            hash,
            shard_idx,
            map_id: 0,
            shard_epoch: 0,
            slot_hint: PREHASHED_SLOT_NONE,
            key: SmallKey::from_slice(key_ref),
        }
    }

    /// Borrows the topic key as a UTF-8 string slice.
    ///
    /// # Returns
    ///
    /// - `&str` - Stored UTF-8 topic key.
    #[inline(always)]
    pub fn as_str(&self) -> &str {
        let Self { key, .. } = self;
        key.as_str()
    }

    /// Returns the precomputed 64-bit hash digest of this topic key.
    ///
    /// # Returns
    ///
    /// - `u64` - Precomputed 64-bit hash digest.
    #[inline(always)]
    pub fn hash(&self) -> u64 {
        let Self { hash, .. } = self;
        *hash
    }
}

/// String-slice view for [`PrehashedKey`].
impl AsRef<str> for PrehashedKey {
    /// Borrows this pre-hashed topic key as `&str`.
    ///
    /// # Returns
    ///
    /// - `&str` - Stored UTF-8 topic key.
    #[inline(always)]
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

/// Value equality for [`PrehashedKey`] using hash fast-reject and branchless inline comparison.
impl PartialEq for PrehashedKey {
    /// Returns `true` when two pre-hashed keys represent the exact same UTF-8 string.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Other pre-hashed key.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if both keys match.
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        let Self {
            hash: lhs_hash,
            key: lhs_key,
            ..
        } = self;
        let Self {
            hash: rhs_hash,
            key: rhs_key,
            ..
        } = other;
        *lhs_hash == *rhs_hash && lhs_key.eq_small(rhs_key)
    }
}

/// Reflexive equality marker for [`PrehashedKey`].
impl Eq for PrehashedKey {}

/// Open-addressing hash table operations for `BroadcastShardTable`.
impl<T> BroadcastShardTable<T>
where
    T: BroadcastTrait,
{
    /// Creates a zero-allocation empty shard table.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty table with zero allocated capacity.
    #[inline(always)]
    pub(super) fn new() -> Self {
        Self {
            cap: 0,
            len: 0,
            tombstones: 0,
            inline_ctrl: [SLOT_EMPTY; SHARD_INLINE_CTRL_CAP],
            slots: Box::new([]),
            ctrl: Box::new([]),
        }
    }

    /// Allocates an uninitialized boxed slot slice of length `cap`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of slot entries to allocate.
    ///
    /// # Returns
    ///
    /// - `Box<[MaybeUninit<BroadcastSlot<T>>]>` - Uninitialized slot buffer.
    fn alloc_slots(cap: usize) -> Box<[MaybeUninit<BroadcastSlot<T>>]> {
        let mut vec: Vec<MaybeUninit<BroadcastSlot<T>>> = Vec::with_capacity(cap);
        unsafe {
            vec.set_len(cap);
        }
        vec.into_boxed_slice()
    }

    /// Returns the number of live channels stored in this shard table.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of stored channels.
    #[inline(always)]
    pub(super) fn len(&self) -> usize {
        let Self { len, .. } = self;
        *len as usize
    }

    /// Drops all occupied entries using 16-byte SIMD control scans and resets this table to its zero-allocation empty state.
    pub(super) fn clear(&mut self) {
        let Self {
            cap,
            len,
            tombstones,
            inline_ctrl,
            slots,
            ctrl,
        } = self;
        let cap_val: usize = *cap as usize;
        if *len > 0 {
            let ctrl_slice: &[u8] = if cap_val <= SHARD_INLINE_CTRL_CAP {
                &inline_ctrl[..cap_val]
            } else {
                ctrl
            };
            let mut group: usize = 0;
            while group < cap_val {
                let group_vec: CtrlGroup =
                    unsafe { Self::load_ctrl_group(ctrl_slice.as_ptr(), group) };
                let mut occ: CtrlMask = Self::match_occupied_group(group_vec);
                while occ != 0 {
                    let idx: usize = group + ((occ.trailing_zeros() >> CTRL_LANE_SHIFT) as usize);
                    unsafe {
                        slots.get_unchecked_mut(idx).assume_init_drop();
                    }
                    occ &= occ - 1;
                }
                group += CTRL_GROUP_WIDTH;
            }
        }
        *cap = 0;
        *len = 0;
        *tombstones = 0;
        *inline_ctrl = [SLOT_EMPTY; SHARD_INLINE_CTRL_CAP];
        *slots = Box::new([]);
        *ctrl = Box::new([]);
    }

    /// Appends owned copies of all live keys stored in this table to `out`.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<String>` - Destination key list.
    pub(super) fn push_keys(&self, out: &mut Vec<String>) {
        let Self {
            cap,
            inline_ctrl,
            ctrl,
            slots,
            ..
        } = self;
        let cap_val: usize = *cap as usize;
        let ctrl_ptr: *const u8 = if cap_val <= SHARD_INLINE_CTRL_CAP {
            inline_ctrl.as_ptr()
        } else {
            ctrl.as_ptr()
        };
        let mut group: usize = 0;
        while group < cap_val {
            let group_vec: CtrlGroup = unsafe { Self::load_ctrl_group(ctrl_ptr, group) };
            let mut occ: CtrlMask = Self::match_occupied_group(group_vec);
            while occ != 0 {
                let idx: usize = group + ((occ.trailing_zeros() >> CTRL_LANE_SHIFT) as usize);
                let slot: &BroadcastSlot<T> = unsafe { slots.get_unchecked(idx).assume_init_ref() };
                out.push(slot.key.as_str().to_owned());
                occ &= occ - 1;
            }
            group += CTRL_GROUP_WIDTH;
        }
    }

    /// Writes all live `(key, channel)` entries into a debug map formatter.
    ///
    /// # Arguments
    ///
    /// - `&mut fmt::DebugMap<'_, '_>` - Destination debug map formatter.
    pub(super) fn fmt_entries(&self, map_dbg: &mut fmt::DebugMap<'_, '_>) {
        let Self {
            cap,
            inline_ctrl,
            ctrl,
            slots,
            ..
        } = self;
        let cap_val: usize = *cap as usize;
        let ctrl_slice: &[u8] = if cap_val <= SHARD_INLINE_CTRL_CAP {
            &inline_ctrl[..cap_val]
        } else {
            ctrl
        };
        let mut idx: usize = 0;
        while idx < cap_val {
            if ctrl_slice[idx] >= SLOT_OCCUPIED_BIT {
                let slot: &BroadcastSlot<T> = unsafe { slots.get_unchecked(idx).assume_init_ref() };
                map_dbg.entry(&slot.key.as_str(), &slot.value);
            }
            idx += 1;
        }
    }

    /// Returns `true` if this table currently contains any channel with zero active receivers.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether at least one channel is eligible for pruning.
    #[inline]
    pub(super) fn has_empty_channels(&self) -> bool {
        let Self {
            cap,
            inline_ctrl,
            ctrl,
            slots,
            ..
        } = self;
        let cap_val: usize = *cap as usize;
        let ctrl_ptr: *const u8 = if cap_val <= SHARD_INLINE_CTRL_CAP {
            inline_ctrl.as_ptr()
        } else {
            ctrl.as_ptr()
        };
        let mut group: usize = 0;
        while group < cap_val {
            let group_vec: CtrlGroup = unsafe { Self::load_ctrl_group(ctrl_ptr, group) };
            let mut occ: CtrlMask = Self::match_occupied_group(group_vec);
            while occ != 0 {
                let idx: usize = group + ((occ.trailing_zeros() >> CTRL_LANE_SHIFT) as usize);
                let slot: &BroadcastSlot<T> = unsafe { slots.get_unchecked(idx).assume_init_ref() };
                if !slot.value.has_receivers() {
                    return true;
                }
                occ &= occ - 1;
            }
            group += CTRL_GROUP_WIDTH;
        }
        false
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

    /// Compresses a 16-lane NEON byte equality mask into a 64-bit bitmask (`bit 4*i` per lane).
    ///
    /// # Arguments
    ///
    /// - `uint8x16_t` - Per-lane `0xFF`/`0x00` NEON equality result.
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
    #[inline(always)]
    unsafe fn load_ctrl_group(ptr: *const u8, offset: usize) -> (u64, u64) {
        let lo: u64 = unsafe { read_u64_le_at(ptr, offset) };
        let hi: u64 = unsafe { read_u64_le_at(ptr, offset + 8) };
        (lo, hi)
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
    #[inline(always)]
    fn match_empty_group(group: (u64, u64)) -> u128 {
        ((swar_match_zero(group.1) as u128) << 64) | (swar_match_zero(group.0) as u128)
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
    #[inline(always)]
    fn match_byte_group(group: (u64, u64), needle: u8) -> u128 {
        ((swar_match_byte(group.1, needle) as u128) << 64)
            | (swar_match_byte(group.0, needle) as u128)
    }

    /// Computes the 1-byte occupied H2 fingerprint tag from a 64-bit hash.
    ///
    /// # Arguments
    ///
    /// - `u64` - 64-bit key hash.
    ///
    /// # Returns
    ///
    /// - `u8` - Control tag with `SLOT_OCCUPIED_BIT` set.
    #[inline(always)]
    fn h2_tag(hash: u64) -> u8 {
        SLOT_OCCUPIED_BIT | ((hash >> SLOT_H2_SHIFT) as u8)
    }

    /// Inserts a known-unique `slot` into freshly cleared `ctrl` and `slots` buffers.
    ///
    /// # Arguments
    ///
    /// - `&mut [u8]` - Control metadata slice of power-of-two length.
    /// - `&mut [MaybeUninit<BroadcastSlot<T>>]` - Parallel slot storage slice of identical length.
    /// - `BroadcastSlot<T>` - Unique slot entry to place.
    #[inline(always)]
    fn place_unique(
        ctrl: &mut [u8],
        slots: &mut [MaybeUninit<BroadcastSlot<T>>],
        slot: BroadcastSlot<T>,
    ) {
        let mask: usize = ctrl.len() - 1;
        let group_mask: usize = mask & !CTRL_GROUP_MASK;
        let hash: u64 = slot.hash;
        let h2: u8 = Self::h2_tag(hash);
        let mut group: usize = (hash as usize) & group_mask;
        loop {
            let group_vec: CtrlGroup = unsafe { Self::load_ctrl_group(ctrl.as_ptr(), group) };
            let empty_mask: CtrlMask = Self::match_empty_group(group_vec);
            if empty_mask != 0 {
                let idx: usize =
                    group + ((empty_mask.trailing_zeros() >> CTRL_LANE_SHIFT) as usize);
                ctrl[idx] = h2;
                slots[idx].write(slot);
                return;
            }
            group = (group + CTRL_GROUP_WIDTH) & mask;
        }
    }

    /// Out-of-line SIMD/SWAR fallback invoked only when a Stage-2 speculative slot hint misses.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit hash of `key`.
    /// - `&str` - Key slice.
    ///
    /// # Returns
    ///
    /// - `Option<&Broadcast<T>>` - Matching channel reference if present.
    #[cold]
    #[inline(never)]
    fn get_by_hash_cold(&self, hash: u64, key: &str) -> Option<&Broadcast<T>> {
        self.get_by_hash(hash, key)
    }

    /// Locates the current slot index for `(hash, key)` inside this overflow table.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit hash of `key`.
    /// - `&str` - Key slice.
    ///
    /// # Returns
    ///
    /// - `u32` - Slot index in `0..cap`, or `PREHASHED_SLOT_NONE` if absent.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(super) fn find_slot_index(&self, hash: u64, key: &str) -> u32 {
        let Self {
            cap,
            inline_ctrl,
            ctrl,
            slots,
            ..
        } = self;
        let cap_val: usize = *cap as usize;
        let ctrl_ptr: *const u8 = if cap_val <= SHARD_INLINE_CTRL_CAP {
            inline_ctrl.as_ptr()
        } else {
            ctrl.as_ptr()
        };
        let mask: usize = cap_val - 1;
        let group_mask: usize = mask & !CTRL_GROUP_MASK;
        let h2: u8 = Self::h2_tag(hash);
        let key_bytes: &[u8] = key.as_bytes();
        let mut group: usize = (hash as usize) & group_mask;
        loop {
            let group_vec: CtrlGroup = unsafe { Self::load_ctrl_group(ctrl_ptr, group) };
            let mut matches: CtrlMask = Self::match_byte_group(group_vec, h2);
            while matches != 0 {
                let idx: usize = group + ((matches.trailing_zeros() >> CTRL_LANE_SHIFT) as usize);
                matches &= matches - 1;
                let slot: &BroadcastSlot<T> = unsafe { slots.get_unchecked(idx).assume_init_ref() };
                if (slot.hash == hash) & slot.key.eq_bytes(key_bytes) {
                    return idx as u32;
                }
            }
            if Self::match_empty_group(group_vec) != 0 {
                return PREHASHED_SLOT_NONE;
            }
            group = (group + CTRL_GROUP_WIDTH) & mask;
        }
    }

    /// Looks up a channel starting from a Stage-2 speculative slot `hint`, falling back out-of-line on miss.
    ///
    /// # Arguments
    ///
    /// - `usize` - Speculative slot index from `prefetch_slot_and_channel` (or `SLOT_HINT_NONE`).
    /// - `u64` - Precomputed 64-bit hash of `key`.
    /// - `&str` - Key slice.
    ///
    /// # Returns
    ///
    /// - `Option<&Broadcast<T>>` - Matching channel reference if present.
    #[inline(always)]
    pub(super) fn get_by_hint_or_hash(
        &self,
        hint: usize,
        hash: u64,
        key: &str,
    ) -> Option<&Broadcast<T>> {
        let Self { cap, slots, .. } = self;
        if hint < (*cap as usize) {
            let slot: &BroadcastSlot<T> = unsafe { slots.get_unchecked(hint).assume_init_ref() };
            if (slot.hash == hash) & slot.key.eq_bytes(key.as_bytes()) {
                return Some(&slot.value);
            }
        }
        self.get_by_hash_cold(hash, key)
    }

    /// Looks up a channel by precomputed `hash` and string `key` using 16-byte SIMD/SWAR control probing.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit hash of `key`.
    /// - `&str` - Key slice.
    ///
    /// # Returns
    ///
    /// - `Option<&Broadcast<T>>` - Matching channel reference if present.
    #[inline(always)]
    pub(super) fn get_by_hash(&self, hash: u64, key: &str) -> Option<&Broadcast<T>> {
        let Self {
            cap,
            inline_ctrl,
            ctrl,
            slots,
            ..
        } = self;
        let cap_val: usize = *cap as usize;
        let ctrl_ptr: *const u8 = if cap_val <= SHARD_INLINE_CTRL_CAP {
            inline_ctrl.as_ptr()
        } else {
            ctrl.as_ptr()
        };
        let mask: usize = cap_val - 1;
        let group_mask: usize = mask & !CTRL_GROUP_MASK;
        let h2: u8 = Self::h2_tag(hash);
        let key_bytes: &[u8] = key.as_bytes();
        let mut group: usize = (hash as usize) & group_mask;
        loop {
            let group_vec: CtrlGroup = unsafe { Self::load_ctrl_group(ctrl_ptr, group) };
            let mut matches: CtrlMask = Self::match_byte_group(group_vec, h2);
            while matches != 0 {
                let idx: usize = group + ((matches.trailing_zeros() >> CTRL_LANE_SHIFT) as usize);
                matches &= matches - 1;
                let slot: &BroadcastSlot<T> = unsafe { slots.get_unchecked(idx).assume_init_ref() };
                if slot.hash == hash && slot.key.eq_bytes(key_bytes) {
                    return Some(&slot.value);
                }
            }
            if Self::match_empty_group(group_vec) != 0 {
                return None;
            }
            group = (group + CTRL_GROUP_WIDTH) & mask;
        }
    }

    /// Rebuilds the shard table at power-of-two capacity `new_cap`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Power-of-two capacity (`>= SHARD_TABLE_MIN_CAP`).
    fn rehash(&mut self, new_cap: usize) {
        let Self {
            cap,
            inline_ctrl,
            ctrl,
            slots,
            tombstones,
            ..
        } = self;
        let old_cap: usize = *cap as usize;
        let mut new_inline: [u8; SHARD_INLINE_CTRL_CAP] = [SLOT_EMPTY; SHARD_INLINE_CTRL_CAP];
        let mut new_ctrl: Box<[u8]> = if new_cap <= SHARD_INLINE_CTRL_CAP {
            Box::new([])
        } else {
            vec![SLOT_EMPTY; new_cap].into_boxed_slice()
        };
        let new_slots: Box<[MaybeUninit<BroadcastSlot<T>>]> = Self::alloc_slots(new_cap);
        let old_slots: Box<[MaybeUninit<BroadcastSlot<T>>]> = mem::replace(slots, new_slots);
        let dst_ctrl: &mut [u8] = if new_cap <= SHARD_INLINE_CTRL_CAP {
            &mut new_inline[..new_cap]
        } else {
            &mut new_ctrl
        };
        if old_cap > 0 {
            let old_ctrl: &[u8] = if old_cap <= SHARD_INLINE_CTRL_CAP {
                &inline_ctrl[..old_cap]
            } else {
                ctrl
            };
            let mut group: usize = 0;
            while group < old_cap {
                let group_vec: CtrlGroup =
                    unsafe { Self::load_ctrl_group(old_ctrl.as_ptr(), group) };
                let mut occ: CtrlMask = Self::match_occupied_group(group_vec);
                while occ != 0 {
                    let idx: usize = group + ((occ.trailing_zeros() >> CTRL_LANE_SHIFT) as usize);
                    let slot: BroadcastSlot<T> =
                        unsafe { old_slots.get_unchecked(idx).assume_init_read() };
                    Self::place_unique(dst_ctrl, slots, slot);
                    occ &= occ - 1;
                }
                group += CTRL_GROUP_WIDTH;
            }
        }
        *cap = new_cap as u32;
        *inline_ctrl = new_inline;
        *ctrl = new_ctrl;
        *tombstones = 0;
    }

    /// Ensures the table has free headroom before inserting a new key and returns its capacity.
    ///
    /// # Returns
    ///
    /// - `usize` - Non-zero power-of-two slot capacity.
    fn ensure_capacity(&mut self) -> usize {
        let (cap, live, tombs): (usize, usize, usize) = {
            let Self {
                cap,
                len,
                tombstones,
                ..
            } = self;
            (*cap as usize, *len as usize, *tombstones as usize)
        };
        if cap == 0 {
            self.rehash(SHARD_TABLE_MIN_CAP);
            return SHARD_TABLE_MIN_CAP;
        }
        if (live + tombs + 1) * 8 >= cap * 7 {
            let next_cap: usize = if (live + 1) * 2 <= cap { cap } else { cap * 2 };
            self.rehash(next_cap);
            return next_cap;
        }
        cap
    }

    /// Inserts or replaces `(hash, key, value)`, returning the previous channel if one existed.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit hash of `key`.
    /// - `&str` - Key string slice.
    /// - `Broadcast<T>` - Channel value to store.
    ///
    /// # Returns
    ///
    /// - `Option<Broadcast<T>>` - Previous channel if replaced.
    pub(super) fn insert_with_hash(
        &mut self,
        hash: u64,
        key: &str,
        value: Broadcast<T>,
    ) -> Option<Broadcast<T>> {
        let cap: usize = self.ensure_capacity();
        let Self {
            inline_ctrl,
            ctrl: heap_ctrl,
            slots,
            len,
            tombstones,
            ..
        } = self;
        let ctrl: &mut [u8] = if cap <= SHARD_INLINE_CTRL_CAP {
            &mut inline_ctrl[..cap]
        } else {
            heap_ctrl
        };
        let mask: usize = cap - 1;
        let group_mask: usize = mask & !CTRL_GROUP_MASK;
        let h2: u8 = Self::h2_tag(hash);
        let key_bytes: &[u8] = key.as_bytes();
        let mut group: usize = (hash as usize) & group_mask;
        let mut first_tombstone: Option<usize> = None;
        loop {
            let group_vec: CtrlGroup = unsafe { Self::load_ctrl_group(ctrl.as_ptr(), group) };
            let mut matches: CtrlMask = Self::match_byte_group(group_vec, h2);
            while matches != 0 {
                let idx: usize = group + ((matches.trailing_zeros() >> CTRL_LANE_SHIFT) as usize);
                matches &= matches - 1;
                let slot: &mut BroadcastSlot<T> =
                    unsafe { slots.get_unchecked_mut(idx).assume_init_mut() };
                if slot.key.eq_bytes(key_bytes) {
                    return Some(mem::replace(&mut slot.value, value));
                }
            }
            if first_tombstone.is_none() {
                let tomb_mask: CtrlMask = Self::match_byte_group(group_vec, SLOT_TOMBSTONE);
                if tomb_mask != 0 {
                    first_tombstone =
                        Some(group + ((tomb_mask.trailing_zeros() >> CTRL_LANE_SHIFT) as usize));
                }
            }
            let empty_mask: CtrlMask = Self::match_empty_group(group_vec);
            if empty_mask != 0 {
                let target: usize = match first_tombstone {
                    Some(tomb_idx) => {
                        *tombstones -= 1;
                        tomb_idx
                    }
                    None => group + ((empty_mask.trailing_zeros() >> CTRL_LANE_SHIFT) as usize),
                };
                ctrl[target] = h2;
                slots[target].write(BroadcastSlot {
                    hash,
                    key: SmallKey::from_slice(key),
                    value,
                });
                *len += 1;
                return None;
            }
            group = (group + CTRL_GROUP_WIDTH) & mask;
        }
    }

    /// Removes and returns the channel matching `(hash, key)`, if present.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit hash of `key`.
    /// - `&str` - Key string slice.
    ///
    /// # Returns
    ///
    /// - `Option<Broadcast<T>>` - Removed channel if present.
    pub(super) fn remove_by_hash(&mut self, hash: u64, key: &str) -> Option<Broadcast<T>> {
        let Self {
            cap,
            inline_ctrl,
            ctrl: heap_ctrl,
            slots,
            len,
            tombstones,
        } = self;
        let cap_val: usize = *cap as usize;
        let ctrl: &mut [u8] = if cap_val <= SHARD_INLINE_CTRL_CAP {
            &mut inline_ctrl[..cap_val]
        } else {
            heap_ctrl
        };
        let mask: usize = cap_val - 1;
        let group_mask: usize = mask & !CTRL_GROUP_MASK;
        let h2: u8 = Self::h2_tag(hash);
        let key_bytes: &[u8] = key.as_bytes();
        let mut group: usize = (hash as usize) & group_mask;
        loop {
            let group_vec: CtrlGroup = unsafe { Self::load_ctrl_group(ctrl.as_ptr(), group) };
            let mut matches: CtrlMask = Self::match_byte_group(group_vec, h2);
            while matches != 0 {
                let idx: usize = group + ((matches.trailing_zeros() >> CTRL_LANE_SHIFT) as usize);
                matches &= matches - 1;
                let slot: &BroadcastSlot<T> = unsafe { slots.get_unchecked(idx).assume_init_ref() };
                if slot.key.eq_bytes(key_bytes) {
                    if Self::match_empty_group(group_vec) != 0 {
                        ctrl[idx] = SLOT_EMPTY;
                    } else {
                        ctrl[idx] = SLOT_TOMBSTONE;
                        *tombstones += 1;
                    }
                    let removed: BroadcastSlot<T> =
                        unsafe { slots.get_unchecked(idx).assume_init_read() };
                    *len -= 1;
                    return Some(removed.value);
                }
            }
            if Self::match_empty_group(group_vec) != 0 {
                return None;
            }
            group = (group + CTRL_GROUP_WIDTH) & mask;
        }
    }

    /// Removes all entries in this table whose receiver count is zero and returns the removed count.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of channels pruned from this table.
    pub(super) fn prune_empty(&mut self) -> usize {
        let Self {
            cap,
            inline_ctrl,
            ctrl: heap_ctrl,
            slots,
            len,
            tombstones,
        } = self;
        let cap_val: usize = *cap as usize;
        let ctrl: &mut [u8] = if cap_val <= SHARD_INLINE_CTRL_CAP {
            &mut inline_ctrl[..cap_val]
        } else {
            heap_ctrl
        };
        let mut removed: usize = 0;
        let mut group: usize = 0;
        while group < cap_val {
            let group_vec: CtrlGroup = unsafe { Self::load_ctrl_group(ctrl.as_ptr(), group) };
            let group_has_empty: bool = Self::match_empty_group(group_vec) != 0;
            let mut occ: CtrlMask = Self::match_occupied_group(group_vec);
            while occ != 0 {
                let idx: usize = group + ((occ.trailing_zeros() >> CTRL_LANE_SHIFT) as usize);
                let is_empty: bool = unsafe {
                    slots
                        .get_unchecked(idx)
                        .assume_init_ref()
                        .value
                        .receiver_count()
                        == 0
                };
                if is_empty {
                    if group_has_empty {
                        ctrl[idx] = SLOT_EMPTY;
                    } else {
                        ctrl[idx] = SLOT_TOMBSTONE;
                        *tombstones += 1;
                    }
                    unsafe {
                        slots.get_unchecked_mut(idx).assume_init_drop();
                    }
                    *len -= 1;
                    removed += 1;
                }
                occ &= occ - 1;
            }
            group += CTRL_GROUP_WIDTH;
        }
        removed
    }
}

/// Deep table clone preserving slot layout and control metadata for `BroadcastShardTable`.
impl<T> Clone for BroadcastShardTable<T>
where
    T: BroadcastTrait,
{
    /// Clones every occupied slot into an independent table allocation.
    ///
    /// # Returns
    ///
    /// - `Self` - Independent deep clone of this shard table.
    fn clone(&self) -> Self {
        let Self {
            cap,
            len,
            tombstones,
            inline_ctrl,
            slots,
            ctrl,
        } = self;
        let cap_val: usize = *cap as usize;
        let mut new_slots: Box<[MaybeUninit<BroadcastSlot<T>>]> = Self::alloc_slots(cap_val);
        let ctrl_slice: &[u8] = if cap_val <= SHARD_INLINE_CTRL_CAP {
            &inline_ctrl[..cap_val]
        } else {
            ctrl
        };
        let mut idx: usize = 0;
        while idx < cap_val {
            if ctrl_slice[idx] >= SLOT_OCCUPIED_BIT {
                let cloned: BroadcastSlot<T> =
                    unsafe { slots.get_unchecked(idx).assume_init_ref().clone() };
                new_slots[idx].write(cloned);
            }
            idx += 1;
        }
        Self {
            cap: *cap,
            len: *len,
            tombstones: *tombstones,
            inline_ctrl: *inline_ctrl,
            slots: new_slots,
            ctrl: ctrl.clone(),
        }
    }
}

/// Drops all initialized slots inside `BroadcastShardTable`.
impl<T> Drop for BroadcastShardTable<T>
where
    T: BroadcastTrait,
{
    /// Drops every slot marked occupied in control metadata.
    fn drop(&mut self) {
        self.clear();
    }
}

/// 2-slot cache-line-inline + overflow hash table storage operations for `ShardStorage`.
impl<T> ShardStorage<T>
where
    T: BroadcastTrait,
{
    /// Creates an empty zero-allocation shard storage.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty shard storage.
    #[inline(always)]
    pub(super) fn new() -> Self {
        Self {
            inline_len: 0,
            inline_slots: [const { MaybeUninit::uninit() }; 2],
            overflow: None,
        }
    }

    /// Returns the total number of live channels stored in inline slots and overflow table.
    ///
    /// # Returns
    ///
    /// - `usize` - Total live channel count.
    #[inline(always)]
    pub(super) fn len(&self) -> usize {
        let Self {
            inline_len,
            overflow,
            ..
        } = self;
        let over: usize = match overflow {
            Some(table) => table.len(),
            None => 0,
        };
        (*inline_len as usize) + over
    }

    /// Drops all inline and overflow channels and resets this shard to empty.
    pub(super) fn clear(&mut self) {
        let Self {
            inline_len,
            inline_slots,
            overflow,
        } = self;
        let n: usize = *inline_len as usize;
        let mut idx: usize = 0;
        while idx < n {
            unsafe {
                inline_slots.get_unchecked_mut(idx).assume_init_drop();
            }
            idx += 1;
        }
        *inline_len = 0;
        *overflow = None;
    }

    /// Out-of-line lookup in the heap overflow table when both inline shard slots miss.
    ///
    /// # Arguments
    ///
    /// - `&'a BroadcastShardTable<T>` - Shard overflow hash table.
    /// - `u64` - Precomputed 64-bit hash of `key`.
    /// - `&str` - Key slice.
    ///
    /// # Returns
    ///
    /// - `Option<&'a Broadcast<T>>` - Matching channel reference if present.
    #[cold]
    #[inline(never)]
    fn get_overflow_cold<'a>(
        table: &'a BroadcastShardTable<T>,
        hash: u64,
        key: &str,
    ) -> Option<&'a Broadcast<T>> {
        table.get_by_hash(hash, key)
    }

    /// Looks up a channel by precomputed `hash` and string `key`, checking both inline slots first.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit hash of `key`.
    /// - `&str` - Key slice.
    ///
    /// # Returns
    ///
    /// - `Option<&Broadcast<T>>` - Matching channel reference if present.
    #[inline(always)]
    pub(super) fn get_by_hash(&self, hash: u64, key: &str) -> Option<&Broadcast<T>> {
        let Self {
            inline_len,
            inline_slots,
            overflow,
        } = self;
        let key_bytes: &[u8] = key.as_bytes();
        let n: usize = *inline_len as usize;
        if n >= 1 {
            let s0: &BroadcastSlot<T> = unsafe { inline_slots.get_unchecked(0).assume_init_ref() };
            if (s0.hash == hash) & s0.key.eq_bytes(key_bytes) {
                return Some(&s0.value);
            }
            if n >= 2 {
                let s1: &BroadcastSlot<T> =
                    unsafe { inline_slots.get_unchecked(1).assume_init_ref() };
                if (s1.hash == hash) & s1.key.eq_bytes(key_bytes) {
                    return Some(&s1.value);
                }
            }
        }
        if let Some(table) = overflow {
            return Self::get_overflow_cold(table, hash, key);
        }
        None
    }

    /// Resolves a channel directly from a verified epoch-bound slot hint with zero key comparison or probing.
    ///
    /// # Arguments
    ///
    /// - `u32` - Verified slot hint (`0..2` inline, `2 + idx` overflow table).
    ///
    /// # Returns
    ///
    /// - `&Broadcast<T>` - Direct reference to the bound channel sender.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(super) fn get_by_bound_hint(&self, slot_hint: u32) -> &Broadcast<T> {
        let Self {
            inline_slots,
            overflow,
            ..
        } = self;
        let idx: usize = slot_hint as usize;
        if idx < 2 {
            return &unsafe { inline_slots.get_unchecked(idx).assume_init_ref() }.value;
        }
        let table: &BroadcastShardTable<T> = unsafe { overflow.as_deref().unwrap_unchecked() };
        &unsafe { table.slots.get_unchecked(idx - 2).assume_init_ref() }.value
    }

    /// Locates the current slot index for `(hash, key)` (`0..2` inline, `2 + idx` overflow, or `PREHASHED_SLOT_NONE`).
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit hash of `key`.
    /// - `&str` - Key slice.
    ///
    /// # Returns
    ///
    /// - `u32` - Bound slot hint or `PREHASHED_SLOT_NONE` if absent.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(super) fn find_slot_hint(&self, hash: u64, key: &str) -> u32 {
        let Self {
            inline_len,
            inline_slots,
            overflow,
        } = self;
        let key_bytes: &[u8] = key.as_bytes();
        let n: usize = *inline_len as usize;
        let mut idx: usize = 0;
        while idx < n {
            let slot: &BroadcastSlot<T> =
                unsafe { inline_slots.get_unchecked(idx).assume_init_ref() };
            if (slot.hash == hash) & slot.key.eq_bytes(key_bytes) {
                return idx as u32;
            }
            idx += 1;
        }
        if let Some(table) = overflow {
            let ov_idx: u32 = table.find_slot_index(hash, key);
            if ov_idx != PREHASHED_SLOT_NONE {
                return ov_idx + 2;
            }
        }
        PREHASHED_SLOT_NONE
    }

    /// Looks up a channel using a pre-hashed [`PrehashedKey`], avoiding key hashing and length branches.
    ///
    /// # Arguments
    ///
    /// - `&PrehashedKey` - Pre-hashed topic key.
    ///
    /// # Returns
    ///
    /// - `Option<&Broadcast<T>>` - Matching channel reference if present.
    #[inline(always)]
    pub(super) fn get_by_prehashed(&self, key: &PrehashedKey) -> Option<&Broadcast<T>> {
        let Self {
            inline_len,
            inline_slots,
            overflow,
        } = self;
        let hash: u64 = key.hash;
        let n: usize = *inline_len as usize;
        if n >= 1 {
            let s0: &BroadcastSlot<T> = unsafe { inline_slots.get_unchecked(0).assume_init_ref() };
            if (s0.hash == hash) & s0.key.eq_small(&key.key) {
                return Some(&s0.value);
            }
            if n >= 2 {
                let s1: &BroadcastSlot<T> =
                    unsafe { inline_slots.get_unchecked(1).assume_init_ref() };
                if (s1.hash == hash) & s1.key.eq_small(&key.key) {
                    return Some(&s1.value);
                }
            }
        }
        if let Some(table) = overflow {
            return Self::get_overflow_cold(table, hash, key.as_str());
        }
        None
    }

    /// Looks up a channel using inline slots first and falling back to a hinted overflow table lookup.
    ///
    /// # Arguments
    ///
    /// - `usize` - Speculative overflow slot index from `prefetch_slot_and_channel`.
    /// - `u64` - Precomputed 64-bit hash of `key`.
    /// - `&str` - Key slice.
    ///
    /// # Returns
    ///
    /// - `Option<&Broadcast<T>>` - Matching channel reference if present.
    #[inline(always)]
    pub(super) fn get_by_hint_or_hash(
        &self,
        hint: usize,
        hash: u64,
        key: &str,
    ) -> Option<&Broadcast<T>> {
        let Self {
            inline_len,
            inline_slots,
            overflow,
        } = self;
        let key_bytes: &[u8] = key.as_bytes();
        let n: usize = *inline_len as usize;
        if n >= 1 {
            let s0: &BroadcastSlot<T> = unsafe { inline_slots.get_unchecked(0).assume_init_ref() };
            if (s0.hash == hash) & s0.key.eq_bytes(key_bytes) {
                return Some(&s0.value);
            }
            if n >= 2 {
                let s1: &BroadcastSlot<T> =
                    unsafe { inline_slots.get_unchecked(1).assume_init_ref() };
                if (s1.hash == hash) & s1.key.eq_bytes(key_bytes) {
                    return Some(&s1.value);
                }
            }
        }
        if let Some(table) = overflow {
            return table.get_by_hint_or_hash(hint, hash, key);
        }
        None
    }

    /// Inserts or replaces `(hash, key, value)`, placing the first two distinct keys inline.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit hash of `key`.
    /// - `&str` - Key string slice.
    /// - `Broadcast<T>` - Channel value to store.
    ///
    /// # Returns
    ///
    /// - `Option<Broadcast<T>>` - Previous channel if replaced.
    #[inline]
    pub(super) fn insert_with_hash(
        &mut self,
        hash: u64,
        key: &str,
        value: Broadcast<T>,
    ) -> Option<Broadcast<T>> {
        let Self {
            inline_len,
            inline_slots,
            overflow,
        } = self;
        let key_bytes: &[u8] = key.as_bytes();
        let n: usize = *inline_len as usize;
        let mut idx: usize = 0;
        while idx < n {
            let slot: &mut BroadcastSlot<T> =
                unsafe { inline_slots.get_unchecked_mut(idx).assume_init_mut() };
            if (slot.hash == hash) & slot.key.eq_bytes(key_bytes) {
                return Some(mem::replace(&mut slot.value, value));
            }
            idx += 1;
        }
        if n < 2 {
            let prev: Option<Broadcast<T>> = if let Some(table) = overflow {
                let removed: Option<Broadcast<T>> = table.remove_by_hash(hash, key);
                if table.len() == 0 {
                    *overflow = None;
                }
                removed
            } else {
                None
            };
            inline_slots[n].write(BroadcastSlot {
                hash,
                key: SmallKey::from_slice(key),
                value,
            });
            *inline_len = (n + 1) as u8;
            return prev;
        }
        let table: &mut BroadcastShardTable<T> =
            overflow.get_or_insert_with(|| Box::new(BroadcastShardTable::new()));
        table.insert_with_hash(hash, key, value)
    }

    /// Removes and returns the channel matching `(hash, key)`, if present.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit hash of `key`.
    /// - `&str` - Key string slice.
    ///
    /// # Returns
    ///
    /// - `Option<Broadcast<T>>` - Removed channel if present.
    #[inline]
    pub(super) fn remove_by_hash(&mut self, hash: u64, key: &str) -> Option<Broadcast<T>> {
        let Self {
            inline_len,
            inline_slots,
            overflow,
        } = self;
        let key_bytes: &[u8] = key.as_bytes();
        let n: usize = *inline_len as usize;
        let mut idx: usize = 0;
        while idx < n {
            let matched: bool = {
                let slot: &BroadcastSlot<T> =
                    unsafe { inline_slots.get_unchecked(idx).assume_init_ref() };
                (slot.hash == hash) & slot.key.eq_bytes(key_bytes)
            };
            if matched {
                let removed: BroadcastSlot<T> =
                    unsafe { inline_slots.get_unchecked(idx).assume_init_read() };
                let last: usize = n - 1;
                if idx != last {
                    let moved: BroadcastSlot<T> =
                        unsafe { inline_slots.get_unchecked(last).assume_init_read() };
                    inline_slots[idx].write(moved);
                }
                *inline_len = last as u8;
                return Some(removed.value);
            }
            idx += 1;
        }
        if let Some(table) = overflow {
            let removed: Option<Broadcast<T>> = table.remove_by_hash(hash, key);
            if table.len() == 0 {
                *overflow = None;
            }
            return removed;
        }
        None
    }

    /// Appends owned copies of all live keys stored in this shard to `out`.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<String>` - Destination key list.
    pub(super) fn push_keys(&self, out: &mut Vec<String>) {
        let Self {
            inline_len,
            inline_slots,
            overflow,
        } = self;
        let n: usize = *inline_len as usize;
        let mut idx: usize = 0;
        while idx < n {
            let slot: &BroadcastSlot<T> =
                unsafe { inline_slots.get_unchecked(idx).assume_init_ref() };
            out.push(slot.key.as_str().to_owned());
            idx += 1;
        }
        if let Some(table) = overflow {
            table.push_keys(out);
        }
    }

    /// Writes all live `(key, channel)` entries in this shard into a debug map formatter.
    ///
    /// # Arguments
    ///
    /// - `&mut fmt::DebugMap<'_, '_>` - Destination debug map formatter.
    pub(super) fn fmt_entries(&self, map_dbg: &mut fmt::DebugMap<'_, '_>) {
        let Self {
            inline_len,
            inline_slots,
            overflow,
        } = self;
        let n: usize = *inline_len as usize;
        let mut idx: usize = 0;
        while idx < n {
            let slot: &BroadcastSlot<T> =
                unsafe { inline_slots.get_unchecked(idx).assume_init_ref() };
            map_dbg.entry(&slot.key.as_str(), &slot.value);
            idx += 1;
        }
        if let Some(table) = overflow {
            table.fmt_entries(map_dbg);
        }
    }

    /// Returns `true` if any channel in this shard has zero active receivers.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether at least one channel is eligible for pruning.
    #[inline]
    pub(super) fn has_empty_channels(&self) -> bool {
        let Self {
            inline_len,
            inline_slots,
            overflow,
        } = self;
        let n: usize = *inline_len as usize;
        let mut idx: usize = 0;
        while idx < n {
            let slot: &BroadcastSlot<T> =
                unsafe { inline_slots.get_unchecked(idx).assume_init_ref() };
            if !slot.value.has_receivers() {
                return true;
            }
            idx += 1;
        }
        if let Some(table) = overflow {
            return table.has_empty_channels();
        }
        false
    }

    /// Removes all channels with zero active receivers from this shard and returns the count removed.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of empty channels removed.
    pub(super) fn prune_empty(&mut self) -> usize {
        let Self {
            inline_len,
            inline_slots,
            overflow,
        } = self;
        let mut removed: usize = 0;
        let mut n: usize = *inline_len as usize;
        let mut idx: usize = 0;
        while idx < n {
            let is_empty: bool = unsafe {
                inline_slots
                    .get_unchecked(idx)
                    .assume_init_ref()
                    .value
                    .receiver_count()
                    == 0
            };
            if is_empty {
                unsafe {
                    inline_slots.get_unchecked_mut(idx).assume_init_drop();
                }
                n -= 1;
                if idx != n {
                    let moved: BroadcastSlot<T> =
                        unsafe { inline_slots.get_unchecked(n).assume_init_read() };
                    inline_slots[idx].write(moved);
                }
                removed += 1;
            } else {
                idx += 1;
            }
        }
        *inline_len = n as u8;
        if let Some(table) = overflow {
            removed += table.prune_empty();
            if table.len() == 0 {
                *overflow = None;
            }
        }
        removed
    }
}

/// Deep clone preserving inline and overflow channels for `ShardStorage`.
impl<T> Clone for ShardStorage<T>
where
    T: BroadcastTrait,
{
    /// Clones inline slots and optional overflow table independently.
    ///
    /// # Returns
    ///
    /// - `Self` - Independent deep clone of this shard storage.
    fn clone(&self) -> Self {
        let Self {
            inline_len,
            inline_slots,
            overflow,
        } = self;
        let mut out: Self = Self::new();
        let n: usize = *inline_len as usize;
        let mut idx: usize = 0;
        while idx < n {
            let cloned: BroadcastSlot<T> =
                unsafe { inline_slots.get_unchecked(idx).assume_init_ref().clone() };
            out.inline_slots[idx].write(cloned);
            idx += 1;
        }
        out.inline_len = *inline_len;
        out.overflow = overflow.clone();
        out
    }
}

/// Drops all initialized inline and overflow channels in `ShardStorage`.
impl<T> Drop for ShardStorage<T>
where
    T: BroadcastTrait,
{
    /// Drops all occupied inline slots and any overflow table.
    fn drop(&mut self) {
        self.clear();
    }
}

/// Constructors for `OverflowReaders`.
impl OverflowReaders {
    /// Creates a zeroed shared overflow reader counter.
    ///
    /// # Returns
    ///
    /// - `Self` - Zeroed overflow counter.
    #[inline(always)]
    pub(super) const fn new() -> Self {
        Self {
            readers: AtomicU32::new(0),
        }
    }
}

/// Asymmetric zero-RMW reader-side Dekker RW lock operations for `BroadcastShard`.
impl<T> BroadcastShard<T>
where
    T: BroadcastTrait,
{
    /// Creates a new unlocked empty shard.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty shard instance.
    #[inline(always)]
    pub(super) fn new() -> Self {
        Self {
            writer_flag: AtomicU32::new(0),
            count: AtomicUsize::new(0),
            epoch: AtomicU64::new(1),
            storage: UnsafeCell::new(ShardStorage::new()),
        }
    }

    /// Advances the shard structural mutation epoch to invalidate cached bound [`PrehashedKey`] hints.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(super) fn bump_epoch(&self) {
        let Self { epoch, .. } = self;
        let next: u64 = epoch.load(Ordering::Relaxed).wrapping_add(1).max(1);
        epoch.store(next, Ordering::Release);
    }

    /// Creates a new unlocked shard wrapping pre-populated `storage` and `len`.
    ///
    /// # Arguments
    ///
    /// - `ShardStorage<T>` - Initial shard storage.
    /// - `usize` - Number of live channels inside `storage`.
    ///
    /// # Returns
    ///
    /// - `Self` - Constructed shard.
    #[inline(always)]
    pub(super) const fn from_storage(storage: ShardStorage<T>, len: usize) -> Self {
        Self {
            writer_flag: AtomicU32::new(0),
            count: AtomicUsize::new(len),
            epoch: AtomicU64::new(1),
            storage: UnsafeCell::new(storage),
        }
    }

    /// Registers Linux `MEMBARRIER_CMD_PRIVATE_EXPEDITED` once per process for zero-fence reads.
    #[inline(always)]
    pub(super) fn ensure_membarrier_registered() {
        ensure_membarrier_registered();
    }

    /// Issues an asymmetric process-wide memory barrier on writer entry/drain on Linux and Windows.
    #[inline(always)]
    fn issue_asymmetric_writer_barrier() {
        issue_asymmetric_writer_barrier();
    }

    /// Issues the reader-entry ordering barrier paired with `issue_asymmetric_writer_barrier`.
    #[inline(always)]
    pub(super) fn reader_entry_barrier() {
        #[cfg(target_os = "linux")]
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        compiler_fence(Ordering::SeqCst);
        #[cfg(target_os = "windows")]
        compiler_fence(Ordering::SeqCst);
        #[cfg(not(target_os = "windows"))]
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        #[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
        fence(Ordering::SeqCst);
    }

    /// Marks an owned reader slot active and checks whether any writer is active or draining.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU32` - Caller's owned reader nesting counter.
    /// - `u32` - Previously observed nesting depth.
    /// - `&AtomicU32` - Shard writer flag.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when no writer is active or draining.
    #[inline(always)]
    fn enter_owned_reader(active: &AtomicU32, prev: u32, writer_flag: &AtomicU32) -> bool {
        #[cfg(target_os = "linux")]
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        {
            active.store(prev + 1, Ordering::Relaxed);
            compiler_fence(Ordering::SeqCst);
            writer_flag.load(Ordering::Relaxed) == 0
        }
        #[cfg(target_os = "windows")]
        {
            active.store(prev + 1, Ordering::Relaxed);
            compiler_fence(Ordering::SeqCst);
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

    /// Releases an owned reader slot with asymmetric compiler-fence ordering on Linux/Windows or `Release` elsewhere.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU32` - Caller's owned reader nesting counter.
    /// - `u32` - Previous nesting depth to restore.
    #[inline(always)]
    pub(super) fn exit_owned_reader(active: &AtomicU32, prev: u32) {
        #[cfg(target_os = "linux")]
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        {
            compiler_fence(Ordering::Release);
            active.store(prev, Ordering::Relaxed);
        }
        #[cfg(target_os = "windows")]
        {
            compiler_fence(Ordering::Release);
            active.store(prev, Ordering::Relaxed);
        }
        #[cfg(not(target_os = "windows"))]
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        #[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
        {
            active.store(prev, Ordering::Release);
        }
    }

    /// Acquires a shared read guard using the caller's owned `ReaderSlot` with zero RMW ops.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Target shard instance.
    /// - `&'a ReaderSlot` - Caller's cache-line-isolated reader slot.
    /// - `&'a OverflowReaders` - Shared fallback counter if another thread owns `slot`.
    /// - `u64` - Non-zero thread identifier of the caller.
    ///
    /// # Returns
    ///
    /// - `BroadcastReadGuard<'a, T>` - Panic-safe shared read guard.
    #[inline(always)]
    pub(super) fn read_with_slot<'a>(
        &'a self,
        slot: &'a ReaderSlot,
        overflow: &'a OverflowReaders,
        tid: u64,
    ) -> BroadcastReadGuard<'a, T> {
        let Self {
            writer_flag,
            storage,
            ..
        } = self;
        let ReaderSlot { owner_tid, active } = slot;
        if owner_tid.load(Ordering::Relaxed) == tid {
            let prev: u32 = active.load(Ordering::Relaxed);
            if Self::enter_owned_reader(active, prev, writer_flag) {
                return BroadcastReadGuard {
                    counter: active,
                    owned_prev: prev,
                    storage: storage.get() as *const ShardStorage<T>,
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
    /// - `&'a self` - Target shard instance.
    /// - `&'a ReaderSlot` - Candidate reader slot.
    /// - `&'a OverflowReaders` - Shared overflow fallback counter.
    /// - `u64` - Non-zero thread identifier of the caller.
    ///
    /// # Returns
    ///
    /// - `BroadcastReadGuard<'a, T>` - Panic-safe shared read guard.
    #[cold]
    #[inline(never)]
    fn read_unowned<'a>(
        &'a self,
        slot: &'a ReaderSlot,
        overflow: &'a OverflowReaders,
        tid: u64,
    ) -> BroadcastReadGuard<'a, T> {
        let Self {
            writer_flag,
            storage,
            ..
        } = self;
        let ReaderSlot { owner_tid, active } = slot;
        let owner: u64 =
            match owner_tid.compare_exchange(0, tid, Ordering::Relaxed, Ordering::Relaxed) {
                Ok(_) => tid,
                Err(existing) => existing,
            };
        if owner == tid {
            return self.read_slow_owned(active, 0);
        }
        let OverflowReaders { readers: shared } = overflow;
        let mut spins: u32 = 0;
        loop {
            shared.fetch_add(1, Ordering::SeqCst);
            if writer_flag.load(Ordering::SeqCst) == 0 {
                return BroadcastReadGuard {
                    counter: shared,
                    owned_prev: GUARD_SHARED_OVERFLOW,
                    storage: storage.get() as *const ShardStorage<T>,
                };
            }
            shared.fetch_sub(1, Ordering::Release);
            while writer_flag.load(Ordering::Acquire) != 0 {
                Self::backoff_spin(&mut spins);
            }
        }
    }

    /// Cold contention path for an owned `ReaderSlot` when a writer holds or drains the shard.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Target shard instance.
    /// - `&'a AtomicU32` - Owned thread-private reader nesting counter.
    /// - `u32` - Previous nesting depth prior to failed entry.
    ///
    /// # Returns
    ///
    /// - `BroadcastReadGuard<'a, T>` - Panic-safe shared read guard.
    #[cold]
    #[inline(never)]
    fn read_slow_owned<'a>(
        &'a self,
        active: &'a AtomicU32,
        prev: u32,
    ) -> BroadcastReadGuard<'a, T> {
        let Self {
            writer_flag,
            storage,
            ..
        } = self;
        active.store(prev, Ordering::Release);
        let mut spins: u32 = 0;
        loop {
            while writer_flag.load(Ordering::Acquire) != 0 {
                Self::backoff_spin(&mut spins);
            }
            active.store(prev + 1, Ordering::SeqCst);
            if writer_flag.load(Ordering::SeqCst) == 0 {
                return BroadcastReadGuard {
                    counter: active,
                    owned_prev: prev,
                    storage: storage.get() as *const ShardStorage<T>,
                };
            }
            active.store(prev, Ordering::Release);
        }
    }

    /// Spins briefly before yielding the current thread during lock contention.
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
    pub(super) fn acquire_write_flag(&self) {
        let Self { writer_flag, .. } = self;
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
    /// - `&[ReaderSlot]` - All per-thread reader slots belonging to the parent map.
    /// - `&OverflowReaders` - Shared overflow reader counter belonging to the parent map.
    #[inline]
    pub(super) fn drain_all_readers(reader_slots: &[ReaderSlot], overflow: &OverflowReaders) {
        Self::issue_asymmetric_writer_barrier();
        let len: usize = reader_slots.len();
        let mut idx: usize = 0;
        while idx + 3 < len {
            let s0: &AtomicU32 = &unsafe { reader_slots.get_unchecked(idx) }.active;
            let s1: &AtomicU32 = &unsafe { reader_slots.get_unchecked(idx + 1) }.active;
            let s2: &AtomicU32 = &unsafe { reader_slots.get_unchecked(idx + 2) }.active;
            let s3: &AtomicU32 = &unsafe { reader_slots.get_unchecked(idx + 3) }.active;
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
        let OverflowReaders { readers } = overflow;
        let mut overflow_spins: u32 = 0;
        while readers.load(Ordering::Relaxed) != 0 {
            Self::backoff_spin(&mut overflow_spins);
        }
        Self::issue_asymmetric_writer_barrier();
    }

    /// Acquires an exclusive write guard and drains all reader slots and overflow readers via Dekker ordering.
    ///
    /// # Arguments
    ///
    /// - `&[ReaderSlot]` - All per-thread reader slots belonging to the parent map.
    /// - `&OverflowReaders` - Shared overflow reader counter belonging to the parent map.
    ///
    /// # Returns
    ///
    /// - `BroadcastWriteGuard<'_, T>` - Panic-safe exclusive write guard.
    #[inline]
    pub(super) fn write_draining(
        &self,
        reader_slots: &[ReaderSlot],
        overflow: &OverflowReaders,
    ) -> BroadcastWriteGuard<'_, T> {
        self.acquire_write_flag();
        Self::drain_all_readers(reader_slots, overflow);
        BroadcastWriteGuard { shard: self }
    }
}

unsafe impl<T> Send for BroadcastShard<T>
where
    T: BroadcastTrait,
    Broadcast<T>: Send,
{
}

unsafe impl<T> Sync for BroadcastShard<T>
where
    T: BroadcastTrait,
    Broadcast<T>: Send + Sync,
{
}

/// Branchless owned-slot reader release on drop for `OwnedReadGuard`.
impl Drop for OwnedReadGuard<'_> {
    /// Restores the owned thread-private reader nesting depth.
    #[inline(always)]
    fn drop(&mut self) {
        let Self { counter, prev } = self;
        BroadcastShard::<()>::exit_owned_reader(counter, *prev);
    }
}

/// Cold overflow release helper for `BroadcastReadGuard`.
impl<T> BroadcastReadGuard<'_, T>
where
    T: BroadcastTrait,
{
    /// Decrements the shared overflow reader counter with `Release` ordering.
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

/// Deref support for `BroadcastReadGuard`.
impl<T> Deref for BroadcastReadGuard<'_, T>
where
    T: BroadcastTrait,
{
    type Target = ShardStorage<T>;

    /// Returns a shared reference to the protected shard storage.
    ///
    /// # Returns
    ///
    /// - `&Self::Target` - Protected storage reference.
    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        let Self { storage, .. } = self;
        unsafe { &**storage }
    }
}

/// Release on drop for `BroadcastReadGuard`.
impl<T> Drop for BroadcastReadGuard<'_, T>
where
    T: BroadcastTrait,
{
    /// Releases the reader slot with `Release` ordering (plain store for owned slots).
    #[inline(always)]
    fn drop(&mut self) {
        let Self {
            counter,
            owned_prev,
            ..
        } = self;
        let prev: u32 = *owned_prev;
        if prev != GUARD_SHARED_OVERFLOW {
            BroadcastShard::<T>::exit_owned_reader(counter, prev);
        } else {
            Self::release_overflow(counter);
        }
    }
}

/// Deref support for `BroadcastWriteGuard`.
impl<T> Deref for BroadcastWriteGuard<'_, T>
where
    T: BroadcastTrait,
{
    type Target = ShardStorage<T>;

    /// Returns a shared reference to the protected shard storage.
    ///
    /// # Returns
    ///
    /// - `&Self::Target` - Protected storage reference.
    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        let Self { shard } = self;
        unsafe { &*shard.storage.get() }
    }
}

/// DerefMut support for `BroadcastWriteGuard`.
impl<T> DerefMut for BroadcastWriteGuard<'_, T>
where
    T: BroadcastTrait,
{
    /// Returns an exclusive mutable reference to the protected shard storage.
    ///
    /// # Returns
    ///
    /// - `&mut Self::Target` - Protected mutable storage reference.
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut Self::Target {
        let Self { shard } = self;
        unsafe { &mut *shard.storage.get() }
    }
}

/// Release on drop for `BroadcastWriteGuard`.
impl<T> Drop for BroadcastWriteGuard<'_, T>
where
    T: BroadcastTrait,
{
    /// Clears `writer_flag` with `Release` ordering.
    #[inline(always)]
    fn drop(&mut self) {
        let Self { shard } = self;
        shard.writer_flag.store(0, Ordering::Release);
    }
}

/// Release on drop for `BroadcastBatchWriteGuard`.
impl<T> Drop for BroadcastBatchWriteGuard<'_, T>
where
    T: BroadcastTrait,
{
    /// Clears every locked shard's `writer_flag` with `Release` ordering.
    #[inline(always)]
    fn drop(&mut self) {
        let Self { shards, mask } = self;
        let mut bits: u128 = *mask;
        while bits != 0 {
            let idx: usize = bits.trailing_zeros() as usize;
            bits &= bits - 1;
            unsafe { shards.get_unchecked(idx) }
                .writer_flag
                .store(0, Ordering::Release);
        }
    }
}

/// Amortized single-fence reader slot operations for `BroadcastBatchGuard`.
impl<'a> BroadcastBatchGuard<'a> {
    /// Enters an owned `ReaderSlot` once with asymmetric Dekker visibility.
    ///
    /// # Arguments
    ///
    /// - `&'a AtomicU32` - Owned thread-private reader nesting counter.
    ///
    /// # Returns
    ///
    /// - `Self` - Active panic-safe batch reader guard.
    #[inline(always)]
    pub(super) fn enter(active: &'a AtomicU32) -> Self {
        let prev: u32 = active.load(Ordering::Relaxed);
        active.store(prev + 1, Ordering::Relaxed);
        BroadcastShard::<()>::reader_entry_barrier();
        Self {
            active,
            prev,
            held: true,
        }
    }

    /// Temporarily releases the reader slot before falling back on writer contention.
    #[inline(always)]
    pub(super) fn pause(&mut self) {
        let Self { active, prev, held } = self;
        BroadcastShard::<()>::exit_owned_reader(active, *prev);
        *held = false;
    }

    /// Re-acquires the reader slot after a writer-contention fallback.
    #[inline(always)]
    pub(super) fn resume(&mut self) {
        let Self { active, prev, held } = self;
        active.store(*prev + 1, Ordering::Relaxed);
        BroadcastShard::<()>::reader_entry_barrier();
        *held = true;
    }
}

/// Panic-safe release for `BroadcastBatchGuard`.
impl Drop for BroadcastBatchGuard<'_> {
    /// Restores the reader nesting count when the batch exits or unwinds.
    #[inline(always)]
    fn drop(&mut self) {
        let Self { active, prev, held } = self;
        if *held {
            BroadcastShard::<()>::exit_owned_reader(active, *prev);
            *held = false;
        }
    }
}

/// Core 64-shard lookup and mutation helpers for `BroadcastShardedMap`.
impl<T> BroadcastShardedMap<T>
where
    T: BroadcastTrait,
{
    /// Creates a new empty 64-shard storage container with 64 cache-line-isolated reader slots.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty sharded map.
    #[inline(always)]
    pub(super) fn new() -> Self {
        BroadcastShard::<T>::ensure_membarrier_registered();
        Self {
            map_id: NEXT_MAP_ID.fetch_add(1, Ordering::Relaxed),
            total_len: AtomicUsize::new(0),
            reader_slots: unsafe { Box::new_zeroed().assume_init() },
            overflow_readers: OverflowReaders::new(),
            shards: unsafe { Box::new_zeroed().assume_init() },
        }
    }

    /// Returns `(thread_token, reader_slot)` for the calling OS thread with zero TLS calls on macOS ARM64.
    ///
    /// # Returns
    ///
    /// - `(u64, &ReaderSlot)` - Non-zero thread token and its cache-line-isolated reader slot.
    #[inline(always)]
    pub(super) fn current_thread_reader(&self) -> (u64, &ReaderSlot) {
        let Self { reader_slots, .. } = self;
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
            (tid, unsafe { reader_slots.get_unchecked(slot_idx) })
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
            (tid, unsafe { reader_slots.get_unchecked(slot_idx) })
        }
    }

    /// Acquires a shared read guard on `shard` using the calling thread's isolated reader slot.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Owning broadcast map storage.
    /// - `&'a BroadcastShard<T>` - Target shard reference belonging to `self`.
    ///
    /// # Returns
    ///
    /// - `BroadcastReadGuard<'a, T>` - Panic-safe shared read guard.
    #[inline(always)]
    pub(super) fn read_shard<'a>(
        &'a self,
        shard: &'a BroadcastShard<T>,
    ) -> BroadcastReadGuard<'a, T> {
        let Self {
            overflow_readers, ..
        } = self;
        let (tid, slot): (u64, &ReaderSlot) = self.current_thread_reader();
        shard.read_with_slot(slot, overflow_readers, tid)
    }

    /// Acquires an exclusive write guard on `shard`, draining all per-thread reader slots.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Owning broadcast map storage.
    /// - `&'a BroadcastShard<T>` - Target shard reference belonging to `self`.
    ///
    /// # Returns
    ///
    /// - `BroadcastWriteGuard<'a, T>` - Panic-safe exclusive write guard.
    #[inline(always)]
    pub(super) fn write_shard<'a>(
        &'a self,
        shard: &'a BroadcastShard<T>,
    ) -> BroadcastWriteGuard<'a, T> {
        let Self {
            reader_slots,
            overflow_readers,
            ..
        } = self;
        shard.write_draining(reader_slots.as_slice(), overflow_readers)
    }

    /// Computes `(hash, shard_ref)` for `key` in one pass.
    ///
    /// # Arguments
    ///
    /// - `&str` - Key slice.
    ///
    /// # Returns
    ///
    /// - `(u64, &BroadcastShard<T>)` - Precomputed 64-bit hash and target shard reference.
    #[inline(always)]
    pub(super) fn hash_and_shard(&self, key: &str) -> (u64, &BroadcastShard<T>) {
        let Self { shards, .. } = self;
        let hash: u64 = hash_bytes(HASH_SECRET_0, key.as_bytes());
        let shard_idx: usize = ((hash >> MAP_SHARD_SHIFT) as usize) & MAP_SHARD_MASK;
        let shard: &BroadcastShard<T> = unsafe { shards.get_unchecked(shard_idx) };
        (hash, shard)
    }
}

/// Isolated deep-table clone for `BroadcastShardedMap`.
impl<T> Clone for BroadcastShardedMap<T>
where
    T: BroadcastTrait,
{
    /// Clones every shard storage independently while sharing underlying `Broadcast<T>` senders.
    ///
    /// # Returns
    ///
    /// - `Self` - Independently mutable clone of the sharded map.
    fn clone(&self) -> Self {
        let Self { shards, .. } = self;
        let mut total: usize = 0;
        let cloned: Box<[BroadcastShard<T>; MAP_SHARD_COUNT]> =
            Box::new(array::from_fn(|idx: usize| {
                let shard: &BroadcastShard<T> = &shards[idx];
                if shard.count.load(Ordering::Relaxed) == 0 {
                    return BroadcastShard::new();
                }
                let guard: BroadcastReadGuard<'_, T> = self.read_shard(shard);
                let storage_copy: ShardStorage<T> = (*guard).clone();
                let shard_len: usize = storage_copy.len();
                drop(guard);
                total += shard_len;
                BroadcastShard::from_storage(storage_copy, shard_len)
            }));
        Self {
            map_id: NEXT_MAP_ID.fetch_add(1, Ordering::Relaxed),
            total_len: AtomicUsize::new(total),
            reader_slots: unsafe { Box::new_zeroed().assume_init() },
            overflow_readers: OverflowReaders::new(),
            shards: cloned,
        }
    }
}

/// Debug formatting for `BroadcastShardedMap`.
impl<T> fmt::Debug for BroadcastShardedMap<T>
where
    T: BroadcastTrait,
{
    /// Formats all live `(key, channel)` entries across all 64 shards.
    ///
    /// # Arguments
    ///
    /// - `&mut fmt::Formatter<'_>` - Destination formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting outcome.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { shards, .. } = self;
        let mut map_dbg: fmt::DebugMap<'_, '_> = f.debug_map();
        for shard in shards.iter() {
            let guard: BroadcastReadGuard<'_, T> = self.read_shard(shard);
            guard.fmt_entries(&mut map_dbg);
        }
        map_dbg.finish()
    }
}

/// Provides a default implementation for `BroadcastMap` instances.
///
/// The default broadcast map is initialized with 64 cache-line-aligned shards.
impl<T> Default for BroadcastMap<T>
where
    T: BroadcastTrait,
{
    /// Creates a new, empty `BroadcastMap` instance.
    ///
    /// # Returns
    ///
    /// - `BroadcastMap<T>` - An empty broadcast map.
    #[inline(always)]
    fn default() -> Self {
        Self(BroadcastShardedMap::new())
    }
}

/// Implements core functionalities for the `BroadcastMap` struct.
impl<T> BroadcastMap<T>
where
    T: BroadcastTrait,
{
    /// Creates a new, empty `BroadcastMap` instance.
    ///
    /// This is a convenience constructor that simply calls `default()`.
    ///
    /// # Returns
    ///
    /// - `BroadcastMap<T>` - An empty broadcast map.
    #[inline(always)]
    pub fn new() -> Self {
        Self::default()
    }

    /// Retrieves an immutable reference to the private channel storage.
    ///
    /// # Returns
    ///
    /// - `&BroadcastMapStorage<T>` - Reference to the internal map.
    #[inline(always)]
    fn get(&self) -> &BroadcastMapStorage<T> {
        &self.0
    }

    /// Inserts a new broadcast channel into the map with a specified key and capacity.
    ///
    /// If a broadcast channel with the given key already exists, it will be replaced.
    ///
    /// # Arguments
    ///
    /// - `K` - Key convertible to `str`.
    /// - `usize` - Maximum number of buffered messages.
    ///
    /// # Returns
    ///
    /// - `Option<Broadcast<T>>` - Previous broadcast channel if replaced.
    #[inline(always)]
    pub fn insert<K>(&self, key: K, capacity: usize) -> Option<Broadcast<T>>
    where
        K: AsRef<str>,
    {
        let key_ref: &str = key.as_ref();
        let broadcast: Broadcast<T> = Broadcast::new(capacity);
        let map: &BroadcastMapStorage<T> = self.get();
        let (hash, shard): (u64, &BroadcastShard<T>) = map.hash_and_shard(key_ref);
        let mut guard: BroadcastWriteGuard<'_, T> = map.write_shard(shard);
        let prev: Option<Broadcast<T>> = guard.insert_with_hash(hash, key_ref, broadcast);
        shard.bump_epoch();
        if prev.is_none() {
            shard.count.store(guard.len(), Ordering::Relaxed);
            map.total_len.fetch_add(1, Ordering::Relaxed);
        }
        prev
    }

    /// Pre-hashes `key` and binds its current `(shard_idx, slot_hint, shard_epoch)` against this map.
    ///
    /// Bound keys skip SWAR probing and key-equality checks on [`BroadcastMap::try_send_prehashed`],
    /// [`BroadcastMap::try_send_batch_prehashed`], and [`BroadcastMap::try_send_slice_prehashed`] while
    /// falling back safely across structural mutations or distinct map instances.
    ///
    /// # Arguments
    ///
    /// - `K` - Topic key convertible to `str`.
    ///
    /// # Returns
    ///
    /// - `PrehashedKey` - Pre-hashed key carrying a bound shard slot hint when `key` exists in this map.
    #[inline]
    pub fn prehash_key<K>(&self, key: K) -> PrehashedKey
    where
        K: AsRef<str>,
    {
        let key_ref: &str = key.as_ref();
        let hash: u64 = hash_bytes(HASH_SECRET_0, key_ref.as_bytes());
        let shard_idx: usize = ((hash >> MAP_SHARD_SHIFT) as usize) & MAP_SHARD_MASK;
        let map: &BroadcastMapStorage<T> = self.get();
        let shard: &BroadcastShard<T> = unsafe { map.shards.get_unchecked(shard_idx) };
        let guard: BroadcastReadGuard<'_, T> = map.read_shard(shard);
        let slot_hint: u32 = guard.find_slot_hint(hash, key_ref);
        let shard_epoch: u64 = shard.epoch.load(Ordering::Relaxed);
        drop(guard);
        let (map_id, bound_epoch): (u64, u64) = if slot_hint != PREHASHED_SLOT_NONE {
            (map.map_id, shard_epoch)
        } else {
            (0, 0)
        };
        PrehashedKey {
            hash,
            shard_idx,
            map_id,
            shard_epoch: bound_epoch,
            slot_hint,
            key: SmallKey::from_slice(key_ref),
        }
    }

    /// Retrieves the number of active receivers for the broadcast channel associated with the given key.
    ///
    /// # Arguments
    ///
    /// - `K` - Key convertible to `str`.
    ///
    /// # Returns
    ///
    /// - `Option<usize>` - Number of receivers if channel exists.
    #[inline(always)]
    pub fn receiver_count<K>(&self, key: K) -> Option<usize>
    where
        K: AsRef<str>,
    {
        let key_ref: &str = key.as_ref();
        let map: &BroadcastMapStorage<T> = self.get();
        let (hash, shard): (u64, &BroadcastShard<T>) = map.hash_and_shard(key_ref);
        if shard.count.load(Ordering::Relaxed) == 0 {
            return None;
        }
        let guard: BroadcastReadGuard<'_, T> = map.read_shard(shard);
        guard
            .get_by_hash(hash, key_ref)
            .map(|receiver: &Broadcast<T>| receiver.receiver_count())
    }

    /// Subscribes a new receiver to the broadcast channel associated with the given key.
    ///
    /// # Arguments
    ///
    /// - `K` - Key convertible to `str`.
    ///
    /// # Returns
    ///
    /// - `Option<BroadcastReceiver<T>>` - New tracked receiver if channel exists.
    #[inline(always)]
    pub fn subscribe<K>(&self, key: K) -> Option<BroadcastReceiver<T>>
    where
        K: AsRef<str>,
    {
        let key_ref: &str = key.as_ref();
        let map: &BroadcastMapStorage<T> = self.get();
        let (hash, shard): (u64, &BroadcastShard<T>) = map.hash_and_shard(key_ref);
        if shard.count.load(Ordering::Relaxed) == 0 {
            return None;
        }
        let guard: BroadcastReadGuard<'_, T> = map.read_shard(shard);
        guard
            .get_by_hash(hash, key_ref)
            .map(|receiver: &Broadcast<T>| receiver.subscribe())
    }

    /// Subscribes a new receiver to the broadcast channel associated with the given key.
    /// If the channel does not exist, it will be created with the specified capacity before subscribing.
    ///
    /// # Arguments
    ///
    /// - `K` - Key convertible to `str`.
    /// - `usize` - Capacity for new channel if needed.
    ///
    /// # Returns
    ///
    /// - `BroadcastReceiver<T>` - New tracked receiver for the channel.
    #[inline(always)]
    pub fn subscribe_or_insert<K>(&self, key: K, capacity: usize) -> BroadcastReceiver<T>
    where
        K: AsRef<str>,
    {
        let key_ref: &str = key.as_ref();
        let map: &BroadcastMapStorage<T> = self.get();
        let (hash, shard): (u64, &BroadcastShard<T>) = map.hash_and_shard(key_ref);
        if shard.count.load(Ordering::Relaxed) != 0 {
            let guard: BroadcastReadGuard<'_, T> = map.read_shard(shard);
            if let Some(sender) = guard.get_by_hash(hash, key_ref) {
                return sender.subscribe();
            }
        }
        Self::subscribe_or_insert_cold(map, shard, hash, key_ref, capacity)
    }

    /// Cold insertion path for `subscribe_or_insert` holding an exclusive shard write guard.
    ///
    /// # Arguments
    ///
    /// - `&BroadcastMapStorage<T>` - Owning sharded map storage.
    /// - `&BroadcastShard<T>` - Target shard partition.
    /// - `u64` - Precomputed 64-bit hash of `key_ref`.
    /// - `&str` - Key string slice.
    /// - `usize` - Buffer capacity if a new channel must be created.
    ///
    /// # Returns
    ///
    /// - `BroadcastReceiver<T>` - New tracked receiver for the existing or newly inserted channel.
    #[cold]
    #[inline(never)]
    fn subscribe_or_insert_cold(
        map: &BroadcastMapStorage<T>,
        shard: &BroadcastShard<T>,
        hash: u64,
        key_ref: &str,
        capacity: usize,
    ) -> BroadcastReceiver<T> {
        let mut guard: BroadcastWriteGuard<'_, T> = map.write_shard(shard);
        if let Some(sender) = guard.get_by_hash(hash, key_ref) {
            return sender.subscribe();
        }
        let (broadcast, rx): (Broadcast<T>, BroadcastReceiver<T>) =
            Broadcast::new_subscribed(capacity);
        let _: Option<Broadcast<T>> = guard.insert_with_hash(hash, key_ref, broadcast);
        shard.bump_epoch();
        shard.count.store(guard.len(), Ordering::Relaxed);
        map.total_len.fetch_add(1, Ordering::Relaxed);
        rx
    }

    /// Attempts to send a message to the broadcast channel associated with the given key.
    ///
    /// # Arguments
    ///
    /// - `K` - Key convertible to `str`.
    /// - `T` - Message to broadcast.
    ///
    /// # Returns
    ///
    /// - `Result<Option<usize>, SendError<T>>` - Send result with receiver count or error.
    #[inline(always)]
    pub fn try_send<K>(&self, key: K, data: T) -> Result<Option<usize>, SendError<T>>
    where
        K: AsRef<str>,
    {
        let key_ref: &str = key.as_ref();
        let map: &BroadcastMapStorage<T> = self.get();
        let (hash, shard): (u64, &BroadcastShard<T>) = map.hash_and_shard(key_ref);
        let (tid, slot): (u64, &ReaderSlot) = map.current_thread_reader();
        if slot.owner_tid.load(Ordering::Relaxed) == tid {
            let prev: u32 = slot.active.load(Ordering::Relaxed);
            let ok: bool =
                BroadcastShard::<T>::enter_owned_reader(&slot.active, prev, &shard.writer_flag);
            let _guard: OwnedReadGuard<'_> = OwnedReadGuard {
                counter: &slot.active,
                prev,
            };
            if ok {
                let table: &ShardStorage<T> = unsafe { &*shard.storage.get() };
                return match table.get_by_hash(hash, key_ref) {
                    Some(sender) => sender.send_with_tid(data, tid).map(Some),
                    None => Ok(None),
                };
            }
        }
        Self::try_send_slow(map, shard, slot, tid, hash, key_ref, data)
    }

    /// Cold fallback for `try_send` on first-touch slot claim, slot overflow, or active writer contention.
    ///
    /// # Arguments
    ///
    /// - `&BroadcastMapStorage<T>` - Owning sharded map storage.
    /// - `&BroadcastShard<T>` - Target shard partition.
    /// - `&ReaderSlot` - Candidate thread reader slot.
    /// - `u64` - Calling thread token.
    /// - `u64` - Precomputed 64-bit hash of `key_ref`.
    /// - `&str` - Channel key slice.
    /// - `T` - Payload message to broadcast.
    ///
    /// # Returns
    ///
    /// - `Result<Option<usize>, SendError<T>>` - Send result with receiver count or error.
    #[cold]
    #[inline(never)]
    fn try_send_slow(
        map: &BroadcastMapStorage<T>,
        shard: &BroadcastShard<T>,
        slot: &ReaderSlot,
        tid: u64,
        hash: u64,
        key_ref: &str,
        data: T,
    ) -> Result<Option<usize>, SendError<T>> {
        let guard: BroadcastReadGuard<'_, T> =
            shard.read_with_slot(slot, &map.overflow_readers, tid);
        match guard.get_by_hash(hash, key_ref) {
            Some(sender) => sender.send_with_tid(data, tid).map(Some),
            None => Ok(None),
        }
    }

    /// Attempts to send a message using a pre-hashed [`PrehashedKey`], bypassing string hashing
    /// and shard-index computation on the hot path.
    ///
    /// # Arguments
    ///
    /// - `&PrehashedKey` - Pre-hashed topic key.
    /// - `T` - Message payload to broadcast.
    ///
    /// # Returns
    ///
    /// - `Result<Option<usize>, SendError<T>>` - Send result with receiver count or error.
    #[inline(always)]
    pub fn try_send_prehashed(
        &self,
        key: &PrehashedKey,
        data: T,
    ) -> Result<Option<usize>, SendError<T>> {
        let map: &BroadcastMapStorage<T> = self.get();
        let shard: &BroadcastShard<T> = unsafe { map.shards.get_unchecked(key.shard_idx) };
        let (tid, slot): (u64, &ReaderSlot) = map.current_thread_reader();
        if slot.owner_tid.load(Ordering::Relaxed) == tid {
            let prev: u32 = slot.active.load(Ordering::Relaxed);
            let ok: bool =
                BroadcastShard::<T>::enter_owned_reader(&slot.active, prev, &shard.writer_flag);
            let _guard: OwnedReadGuard<'_> = OwnedReadGuard {
                counter: &slot.active,
                prev,
            };
            if ok {
                let table: &ShardStorage<T> = unsafe { &*shard.storage.get() };
                let sender_opt: Option<&Broadcast<T>> = if (key.map_id == map.map_id)
                    & (key.shard_epoch == shard.epoch.load(Ordering::Relaxed))
                {
                    Some(table.get_by_bound_hint(key.slot_hint))
                } else {
                    table.get_by_prehashed(key)
                };
                return match sender_opt {
                    Some(sender) => sender.send_with_tid(data, tid).map(Some),
                    None => Ok(None),
                };
            }
        }
        Self::try_send_prehashed_slow(map, shard, slot, tid, key, data)
    }

    /// Cold fallback for `try_send_prehashed` on first-touch slot claim, slot overflow, or active writer contention.
    ///
    /// # Arguments
    ///
    /// - `&BroadcastMapStorage<T>` - Owning sharded map storage.
    /// - `&BroadcastShard<T>` - Target shard partition.
    /// - `&ReaderSlot` - Candidate thread reader slot.
    /// - `u64` - Calling thread token.
    /// - `&PrehashedKey` - Pre-hashed topic key.
    /// - `T` - Message payload to broadcast.
    ///
    /// # Returns
    ///
    /// - `Result<Option<usize>, SendError<T>>` - Send result with receiver count or error.
    #[cold]
    #[inline(never)]
    fn try_send_prehashed_slow(
        map: &BroadcastMapStorage<T>,
        shard: &BroadcastShard<T>,
        slot: &ReaderSlot,
        tid: u64,
        key: &PrehashedKey,
        data: T,
    ) -> Result<Option<usize>, SendError<T>> {
        let guard: BroadcastReadGuard<'_, T> =
            shard.read_with_slot(slot, &map.overflow_readers, tid);
        match guard.get_by_prehashed(key) {
            Some(sender) => sender.send_with_tid(data, tid).map(Some),
            None => Ok(None),
        }
    }

    /// Cold fallback handling a single batched send when the target shard has an active writer.
    ///
    /// # Arguments
    ///
    /// - `&str` - Channel key slice.
    /// - `T` - Payload message to broadcast.
    /// - `&mut BroadcastBatchGuard<'_>` - Active amortized batch reader guard.
    ///
    /// # Returns
    ///
    /// - `usize` - `1` if delivered to at least one active receiver, otherwise `0`.
    #[cold]
    #[inline(never)]
    fn send_batch_contended(
        &self,
        key_ref: &str,
        data: T,
        guard: &mut BroadcastBatchGuard<'_>,
    ) -> usize {
        guard.pause();
        let ok: usize = usize::from(matches!(self.try_send(key_ref, data), Ok(Some(_))));
        guard.resume();
        ok
    }

    /// Cold fallback handling a single pre-hashed batched send when the target shard has an active writer.
    ///
    /// # Arguments
    ///
    /// - `&PrehashedKey` - Pre-hashed topic key.
    /// - `T` - Payload message to broadcast.
    /// - `&mut BroadcastBatchGuard<'_>` - Active amortized batch reader guard.
    ///
    /// # Returns
    ///
    /// - `usize` - `1` if delivered to at least one active receiver, otherwise `0`.
    #[cold]
    #[inline(never)]
    fn send_batch_prehashed_contended(
        &self,
        key: &PrehashedKey,
        data: T,
        guard: &mut BroadcastBatchGuard<'_>,
    ) -> usize {
        guard.pause();
        let ok: usize = usize::from(matches!(self.try_send_prehashed(key, data), Ok(Some(_))));
        guard.resume();
        ok
    }

    /// Out-of-line burst coalescing helper keeping the 512-byte `StackChunk` off the distinct-key hot frame.
    ///
    /// # Arguments
    ///
    /// - `&Broadcast<T>` - Resolved target channel sender.
    /// - `&str` - Key string slice shared by this consecutive run.
    /// - `T` - First payload in the run.
    /// - `T` - Second payload in the run.
    /// - `&mut I` - Remaining batch iterator.
    /// - `u64` - Hoisted calling thread token.
    ///
    /// # Returns
    ///
    /// - `(usize, Option<(K, T)>)` - Delivered count and the first non-matching lookahead item if any.
    #[inline(never)]
    fn commit_burst_run<K, I>(
        sender: &Broadcast<T>,
        key0: &str,
        d0: T,
        d1: T,
        iter: &mut I,
        tid: u64,
    ) -> (usize, Option<(K, T)>)
    where
        K: AsRef<str>,
        I: Iterator<Item = (K, T)>,
    {
        let mut pending: Option<(K, T)> = None;
        let mut sent: usize = 0;
        if sender.has_receivers() {
            let (d0, d1): (T, T) =
                match sender.try_send_burst_direct(d0, d1, iter, tid, |rk: &K| {
                    fast_bytes_eq(key0.as_bytes(), rk.as_ref().as_bytes())
                }) {
                    Ok(done) => return done,
                    Err(pair) => pair,
                };
            let mut chunk: StackChunk<T> = StackChunk::new();
            unsafe {
                chunk.push_unchecked(d0);
                chunk.push_unchecked(d1);
            }
            sent = 2;
            for (rk, rd) in iter.by_ref() {
                if !fast_bytes_eq(key0.as_bytes(), rk.as_ref().as_bytes()) {
                    pending = Some((rk, rd));
                    break;
                }
                unsafe {
                    chunk.push_unchecked(rd);
                }
                sent += 1;
                if chunk.len == SEND_BATCH_CHUNK {
                    sender.commit_staged_chunk(&mut chunk);
                }
            }
            if chunk.len > 0 {
                sender.commit_staged_chunk(&mut chunk);
            }
        } else {
            for (rk, rd) in iter.by_ref() {
                if !fast_bytes_eq(key0.as_bytes(), rk.as_ref().as_bytes()) {
                    pending = Some((rk, rd));
                    break;
                }
            }
        }
        (sent, pending)
    }

    /// Out-of-line pre-hashed burst coalescing helper keeping `StackChunk` off the distinct-key hot frame.
    ///
    /// # Arguments
    ///
    /// - `&Broadcast<T>` - Resolved target channel sender.
    /// - `&PrehashedKey` - Pre-hashed key shared by this consecutive run.
    /// - `T` - First payload in the run.
    /// - `T` - Second payload in the run.
    /// - `&mut I` - Remaining pre-hashed batch iterator.
    /// - `u64` - Hoisted calling thread token.
    ///
    /// # Returns
    ///
    /// - `(usize, Option<(&'a PrehashedKey, T)>)` - Delivered count and first non-matching lookahead item.
    #[inline(never)]
    fn commit_burst_run_prehashed<'a, I>(
        sender: &Broadcast<T>,
        cur_key: &PrehashedKey,
        d0: T,
        d1: T,
        iter: &mut I,
        tid: u64,
    ) -> (usize, Option<(&'a PrehashedKey, T)>)
    where
        I: Iterator<Item = (&'a PrehashedKey, T)>,
    {
        let mut pending: Option<(&'a PrehashedKey, T)> = None;
        let mut sent: usize = 0;
        if sender.has_receivers() {
            let (d0, d1): (T, T) =
                match sender.try_send_burst_direct(d0, d1, iter, tid, |rk: &&'a PrehashedKey| {
                    ptr::eq(*rk, cur_key)
                }) {
                    Ok(done) => return done,
                    Err(pair) => pair,
                };
            let mut chunk: StackChunk<T> = StackChunk::new();
            unsafe {
                chunk.push_unchecked(d0);
                chunk.push_unchecked(d1);
            }
            sent = 2;
            for (run_key, run_data) in iter.by_ref() {
                if !ptr::eq(run_key, cur_key) {
                    pending = Some((run_key, run_data));
                    break;
                }
                unsafe {
                    chunk.push_unchecked(run_data);
                }
                sent += 1;
                if chunk.len == SEND_BATCH_CHUNK {
                    sender.commit_staged_chunk(&mut chunk);
                }
            }
            if chunk.len > 0 {
                sender.commit_staged_chunk(&mut chunk);
            }
        } else {
            for (run_key, run_data) in iter.by_ref() {
                if !ptr::eq(run_key, cur_key) {
                    pending = Some((run_key, run_data));
                    break;
                }
            }
        }
        (sent, pending)
    }

    /// Resolves a pre-hashed key inside an already-validated unlocked shard using its bound slot hint first.
    ///
    /// # Arguments
    ///
    /// - `&'a BroadcastShard<T>` - Unlocked target shard partition.
    /// - `u64` - Owning map instance identifier.
    /// - `&PrehashedKey` - Pre-hashed topic key.
    ///
    /// # Returns
    ///
    /// - `Option<&'a Broadcast<T>>` - Matching channel reference if present.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn resolve_prehashed_in_shard<'a>(
        shard: &'a BroadcastShard<T>,
        map_id: u64,
        key: &PrehashedKey,
    ) -> Option<&'a Broadcast<T>> {
        let table: &ShardStorage<T> = unsafe { &*shard.storage.get() };
        if (key.map_id == map_id) & (key.shard_epoch == shard.epoch.load(Ordering::Relaxed)) {
            return Some(table.get_by_bound_hint(key.slot_hint));
        }
        table.get_by_prehashed(key)
    }

    /// Resolves and sends one pre-hashed message inside an active batch reader epoch.
    ///
    /// # Arguments
    ///
    /// - `&BroadcastShard<T>` - Target shard partition.
    /// - `&PrehashedKey` - Pre-hashed topic key.
    /// - `T` - Payload message to broadcast.
    /// - `u64` - Hoisted calling thread token.
    /// - `&mut BroadcastBatchGuard<'_>` - Active amortized batch reader guard.
    ///
    /// # Returns
    ///
    /// - `usize` - `1` if delivered to at least one active receiver, otherwise `0`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn eval_batch_prehashed_one(
        &self,
        shard: &BroadcastShard<T>,
        key: &PrehashedKey,
        data: T,
        tid: u64,
        guard: &mut BroadcastBatchGuard<'_>,
    ) -> usize {
        if shard.writer_flag.load(Ordering::Relaxed) == 0 {
            if let Some(sender) = Self::resolve_prehashed_in_shard(shard, self.get().map_id, key) {
                return usize::from(sender.send_with_tid(data, tid).is_ok());
            }
            return 0;
        }
        self.send_batch_prehashed_contended(key, data, guard)
    }

    /// Commits a contiguous run of identical `TopicHandle` pointers starting at `start`.
    ///
    /// # Arguments
    ///
    /// - `&TopicHandle<T>` - Leading topic handle of the burst run.
    /// - `&[(&TopicHandle<T>, T)]` - Full handle batch slice.
    /// - `usize` - Starting index of the run (`items[start].0 == items[start + 1].0`).
    /// - `u64` - Hoisted calling thread token.
    ///
    /// # Returns
    ///
    /// - `(usize, usize)` - Delivered message count and exclusive ending index of the run.
    #[inline]
    fn commit_handle_slice_run(
        h0: &TopicHandle<T>,
        items: &[(&TopicHandle<T>, T)],
        start: usize,
        tid: u64,
    ) -> (usize, usize) {
        let len: usize = items.len();
        let mut run_end: usize = start + 2;
        while run_end < len && ptr::eq(h0, unsafe { items.get_unchecked(run_end) }.0) {
            run_end += 1;
        }
        let run: &[(&TopicHandle<T>, T)] = unsafe { items.get_unchecked(start..run_end) };
        let sent: usize =
            h0.channel()
                .send_mapped_slice_with_tid(run, tid, |pair: &(&TopicHandle<T>, T)| pair.1.clone());
        (sent, run_end)
    }

    /// Sends four pre-hashed messages together using bound slot hints and 4-way overlapped biased-owner commits.
    ///
    /// # Arguments
    ///
    /// - `&BroadcastMapStorage<T>` - Owning sharded map storage.
    /// - `(&PrehashedKey, &PrehashedKey, &PrehashedKey, &PrehashedKey)` - Quad of pre-hashed topic keys.
    /// - `(T, T, T, T)` - Quad of payload messages.
    /// - `u64` - Hoisted calling thread token.
    /// - `&mut BroadcastBatchGuard<'_>` - Active amortized batch reader guard.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of messages delivered (`0..=4`).
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn eval_batch_prehashed_quad(
        &self,
        map: &BroadcastMapStorage<T>,
        keys: (&PrehashedKey, &PrehashedKey, &PrehashedKey, &PrehashedKey),
        data: (T, T, T, T),
        tid: u64,
        guard: &mut BroadcastBatchGuard<'_>,
    ) -> usize {
        let (k0, k1, k2, k3): (&PrehashedKey, &PrehashedKey, &PrehashedKey, &PrehashedKey) = keys;
        let (d0, d1, d2, d3): (T, T, T, T) = data;
        let s0: &BroadcastShard<T> = unsafe { map.shards.get_unchecked(k0.shard_idx) };
        let s1: &BroadcastShard<T> = unsafe { map.shards.get_unchecked(k1.shard_idx) };
        let s2: &BroadcastShard<T> = unsafe { map.shards.get_unchecked(k2.shard_idx) };
        let s3: &BroadcastShard<T> = unsafe { map.shards.get_unchecked(k3.shard_idx) };
        if (s0.writer_flag.load(Ordering::Relaxed)
            | s1.writer_flag.load(Ordering::Relaxed)
            | s2.writer_flag.load(Ordering::Relaxed)
            | s3.writer_flag.load(Ordering::Relaxed))
            == 0
        {
            let map_id: u64 = map.map_id;
            if let (Some(c0), Some(c1), Some(c2), Some(c3)) = (
                Self::resolve_prehashed_in_shard(s0, map_id, k0),
                Self::resolve_prehashed_in_shard(s1, map_id, k1),
                Self::resolve_prehashed_in_shard(s2, map_id, k2),
                Self::resolve_prehashed_in_shard(s3, map_id, k3),
            ) {
                return Broadcast::send_quad_with_tid((c0, c1, c2, c3), (d0, d1, d2, d3), tid);
            }
        }
        self.eval_batch_prehashed_pair(map, (k0, k1), (d0, d1), tid, guard)
            + self.eval_batch_prehashed_pair(map, (k2, k3), (d2, d3), tid, guard)
    }

    /// Sends two pre-hashed messages together with overlapped Dekker biased-owner entry and
    /// direct bound slot-hint lookup.
    ///
    /// # Arguments
    ///
    /// - `&BroadcastMapStorage<T>` - Owning sharded map storage.
    /// - `(&PrehashedKey, &PrehashedKey)` - Pair of pre-hashed topic keys.
    /// - `(T, T)` - Pair of payload messages.
    /// - `u64` - Hoisted calling thread token.
    /// - `&mut BroadcastBatchGuard<'_>` - Active amortized batch reader guard.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of messages delivered (`0..=2`).
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn eval_batch_prehashed_pair(
        &self,
        map: &BroadcastMapStorage<T>,
        keys: (&PrehashedKey, &PrehashedKey),
        data: (T, T),
        tid: u64,
        guard: &mut BroadcastBatchGuard<'_>,
    ) -> usize {
        let (k0, k1): (&PrehashedKey, &PrehashedKey) = keys;
        let (d0, d1): (T, T) = data;
        let s0: &BroadcastShard<T> = unsafe { map.shards.get_unchecked(k0.shard_idx) };
        let s1: &BroadcastShard<T> = unsafe { map.shards.get_unchecked(k1.shard_idx) };
        if (s0.writer_flag.load(Ordering::Relaxed) | s1.writer_flag.load(Ordering::Relaxed)) == 0 {
            let map_id: u64 = map.map_id;
            if let (Some(c0), Some(c1)) = (
                Self::resolve_prehashed_in_shard(s0, map_id, k0),
                Self::resolve_prehashed_in_shard(s1, map_id, k1),
            ) {
                return Broadcast::send_pair_with_tid(c0, c1, d0, d1, tid);
            }
        }
        self.eval_batch_prehashed_one(s0, k0, d0, tid, guard)
            + self.eval_batch_prehashed_one(s1, k1, d1, tid, guard)
    }

    /// Sends a batch of `(&PrehashedKey, message)` pairs while amortizing the thread's Dekker reader
    /// fence, coalescing consecutive identical-key runs, and overlapping 2-way biased-owner commits.
    ///
    /// # Arguments
    ///
    /// - `I` - Iterator yielding `(&'a PrehashedKey, T)` pairs.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of messages delivered to existing channels with at least one active receiver.
    #[inline]
    pub fn try_send_batch_prehashed<'a, I>(&self, items: I) -> usize
    where
        I: IntoIterator<Item = (&'a PrehashedKey, T)>,
    {
        let mut sent: usize = 0;
        let Some((tid, slot)) = self.try_claim_batch_slot() else {
            for (key, data) in items {
                if matches!(self.try_send_prehashed(key, data), Ok(Some(_))) {
                    sent += 1;
                }
            }
            return sent;
        };
        let mut iter: I::IntoIter = items.into_iter();
        let Some((mut k0, mut d0)) = iter.next() else {
            return 0;
        };
        let map: &BroadcastMapStorage<T> = self.get();
        let mut guard: BroadcastBatchGuard<'_> = BroadcastBatchGuard::enter(&slot.active);
        loop {
            let Some((k1, d1)) = iter.next() else {
                let s0: &BroadcastShard<T> = unsafe { map.shards.get_unchecked(k0.shard_idx) };
                sent += self.eval_batch_prehashed_one(s0, k0, d0, tid, &mut guard);
                break;
            };
            if ptr::eq(k0, k1) {
                let s0: &BroadcastShard<T> = unsafe { map.shards.get_unchecked(k0.shard_idx) };
                let pending: Option<(&'a PrehashedKey, T)> =
                    if s0.writer_flag.load(Ordering::Relaxed) == 0 {
                        if let Some(sender) = Self::resolve_prehashed_in_shard(s0, map.map_id, k0) {
                            let (run_sent, run_pending): (usize, Option<(&'a PrehashedKey, T)>) =
                                Self::commit_burst_run_prehashed(
                                    sender, k0, d0, d1, &mut iter, tid,
                                );
                            sent += run_sent;
                            run_pending
                        } else {
                            let mut found: Option<(&'a PrehashedKey, T)> = None;
                            for (rk, rd) in iter.by_ref() {
                                if !ptr::eq(rk, k0) {
                                    found = Some((rk, rd));
                                    break;
                                }
                            }
                            found
                        }
                    } else {
                        sent += self.send_batch_prehashed_contended(k0, d0, &mut guard);
                        sent += self.send_batch_prehashed_contended(k1, d1, &mut guard);
                        None
                    };
                let Some((nk, nd)) = pending.or_else(|| iter.next()) else {
                    break;
                };
                k0 = nk;
                d0 = nd;
                continue;
            }
            if let Some((k2, d2)) = iter.next() {
                if let Some((k3, d3)) = iter.next() {
                    sent += self.eval_batch_prehashed_quad(
                        map,
                        (k0, k1, k2, k3),
                        (d0, d1, d2, d3),
                        tid,
                        &mut guard,
                    );
                    let Some((nk, nd)) = iter.next() else {
                        break;
                    };
                    k0 = nk;
                    d0 = nd;
                    continue;
                }
                sent += self.eval_batch_prehashed_pair(map, (k0, k1), (d0, d1), tid, &mut guard);
                let s2: &BroadcastShard<T> = unsafe { map.shards.get_unchecked(k2.shard_idx) };
                sent += self.eval_batch_prehashed_one(s2, k2, d2, tid, &mut guard);
                break;
            }
            sent += self.eval_batch_prehashed_pair(map, (k0, k1), (d0, d1), tid, &mut guard);
            break;
        }
        sent
    }

    /// Sends a slice of `(&PrehashedKey, message)` pairs with amortized reader fencing, 2-way hardware
    /// shard prefetching, overlapped 2-way biased-owner commits, and pointer-equality burst coalescing.
    ///
    /// # Arguments
    ///
    /// - `&[(&PrehashedKey, T)]` - Slice of `(prehashed_key, payload)` pairs cloned into matching channels.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of messages delivered to existing channels with at least one active receiver.
    #[inline]
    pub fn try_send_slice_prehashed(&self, items: &[(&PrehashedKey, T)]) -> usize {
        let len: usize = items.len();
        let slot_opt: Option<(u64, &ReaderSlot)> = if len >= 2 {
            self.try_claim_batch_slot()
        } else {
            None
        };
        let Some((tid, slot)) = slot_opt else {
            return self.try_send_batch_prehashed(
                items
                    .iter()
                    .map(|(k, v): &(&PrehashedKey, T)| (*k, v.clone())),
            );
        };
        let map: &BroadcastMapStorage<T> = self.get();
        let mut guard: BroadcastBatchGuard<'_> = BroadcastBatchGuard::enter(&slot.active);
        let mut sent: usize = 0;
        let mut i: usize = 0;
        while i + 3 < len {
            let (k0, d0): &(&PrehashedKey, T) = unsafe { items.get_unchecked(i) };
            let (k1, d1): &(&PrehashedKey, T) = unsafe { items.get_unchecked(i + 1) };
            let (k2, d2): &(&PrehashedKey, T) = unsafe { items.get_unchecked(i + 2) };
            let (k3, d3): &(&PrehashedKey, T) = unsafe { items.get_unchecked(i + 3) };
            if ptr::eq(*k0, *k1) {
                let shard: &BroadcastShard<T> = unsafe { map.shards.get_unchecked(k0.shard_idx) };
                if shard.writer_flag.load(Ordering::Relaxed) == 0 {
                    let mut run_end: usize = i + 2;
                    while run_end < len && ptr::eq(*k0, unsafe { items.get_unchecked(run_end) }.0) {
                        run_end += 1;
                    }
                    if let Some(sender) = Self::resolve_prehashed_in_shard(shard, map.map_id, k0) {
                        let run: &[(&PrehashedKey, T)] = unsafe { items.get_unchecked(i..run_end) };
                        sent += sender.send_mapped_slice_with_tid(
                            run,
                            tid,
                            |pair: &(&PrehashedKey, T)| pair.1.clone(),
                        );
                    }
                    i = run_end;
                    continue;
                }
            }
            if i + 7 < len {
                unsafe {
                    prefetch_l1(
                        map.shards
                            .get_unchecked(items.get_unchecked(i + 4).0.shard_idx)
                            as *const BroadcastShard<T>,
                    );
                    prefetch_l1(
                        map.shards
                            .get_unchecked(items.get_unchecked(i + 5).0.shard_idx)
                            as *const BroadcastShard<T>,
                    );
                    prefetch_l1(
                        map.shards
                            .get_unchecked(items.get_unchecked(i + 6).0.shard_idx)
                            as *const BroadcastShard<T>,
                    );
                    prefetch_l1(
                        map.shards
                            .get_unchecked(items.get_unchecked(i + 7).0.shard_idx)
                            as *const BroadcastShard<T>,
                    );
                }
            }
            sent += self.eval_batch_prehashed_quad(
                map,
                (k0, k1, k2, k3),
                (d0.clone(), d1.clone(), d2.clone(), d3.clone()),
                tid,
                &mut guard,
            );
            i += 4;
        }
        while i + 1 < len {
            let (k0, d0): &(&PrehashedKey, T) = unsafe { items.get_unchecked(i) };
            let (k1, d1): &(&PrehashedKey, T) = unsafe { items.get_unchecked(i + 1) };
            sent += self.eval_batch_prehashed_pair(
                map,
                (k0, k1),
                (d0.clone(), d1.clone()),
                tid,
                &mut guard,
            );
            i += 2;
        }
        if i < len {
            let (k, d): &(&PrehashedKey, T) = unsafe { items.get_unchecked(i) };
            let s: &BroadcastShard<T> = unsafe { map.shards.get_unchecked(k.shard_idx) };
            sent += self.eval_batch_prehashed_one(s, k, d.clone(), tid, &mut guard);
        }
        sent
    }

    /// Broadcasts a slice of `(&TopicHandle<T>, T)` pairs with zero map lookups, zero shard fencing,
    /// 4-way software-pipelined biased-owner commits, L1 channel prefetching, and burst run coalescing.
    ///
    /// # Arguments
    ///
    /// - `&[(&TopicHandle<T>, T)]` - Slice of `(topic_handle, payload)` pairs to broadcast.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of messages delivered to channels with at least one active receiver.
    #[inline]
    pub fn try_send_handles(&self, items: &[(&TopicHandle<T>, T)]) -> usize {
        let len: usize = items.len();
        if len == 0 {
            return 0;
        }
        let tid: u64 = current_thread_token();
        let mut sent: usize = 0;
        let mut i: usize = 0;
        while i + 7 < len {
            let (h0, d0): &(&TopicHandle<T>, T) = unsafe { items.get_unchecked(i) };
            let (h1, d1): &(&TopicHandle<T>, T) = unsafe { items.get_unchecked(i + 1) };
            if ptr::eq(*h0, *h1) {
                let (run_sent, run_end): (usize, usize) =
                    Self::commit_handle_slice_run(h0, items, i, tid);
                sent += run_sent;
                i = run_end;
                continue;
            }
            let (h2, d2): &(&TopicHandle<T>, T) = unsafe { items.get_unchecked(i + 2) };
            let (h3, d3): &(&TopicHandle<T>, T) = unsafe { items.get_unchecked(i + 3) };
            let (h4, d4): &(&TopicHandle<T>, T) = unsafe { items.get_unchecked(i + 4) };
            let (h5, d5): &(&TopicHandle<T>, T) = unsafe { items.get_unchecked(i + 5) };
            let (h6, d6): &(&TopicHandle<T>, T) = unsafe { items.get_unchecked(i + 6) };
            let (h7, d7): &(&TopicHandle<T>, T) = unsafe { items.get_unchecked(i + 7) };
            if i + 15 < len {
                unsafe {
                    prefetch_l1(items.get_unchecked(i + 8).0.channel().inner_ptr());
                    prefetch_l1(items.get_unchecked(i + 9).0.channel().inner_ptr());
                    prefetch_l1(items.get_unchecked(i + 10).0.channel().inner_ptr());
                    prefetch_l1(items.get_unchecked(i + 11).0.channel().inner_ptr());
                    prefetch_l1(items.get_unchecked(i + 12).0.channel().inner_ptr());
                    prefetch_l1(items.get_unchecked(i + 13).0.channel().inner_ptr());
                    prefetch_l1(items.get_unchecked(i + 14).0.channel().inner_ptr());
                    prefetch_l1(items.get_unchecked(i + 15).0.channel().inner_ptr());
                }
            }
            sent += Broadcast::send_oct_with_tid(
                [
                    h0.channel(),
                    h1.channel(),
                    h2.channel(),
                    h3.channel(),
                    h4.channel(),
                    h5.channel(),
                    h6.channel(),
                    h7.channel(),
                ],
                [
                    d0.clone(),
                    d1.clone(),
                    d2.clone(),
                    d3.clone(),
                    d4.clone(),
                    d5.clone(),
                    d6.clone(),
                    d7.clone(),
                ],
                tid,
            );
            i += 8;
        }
        while i + 3 < len {
            let (h0, d0): &(&TopicHandle<T>, T) = unsafe { items.get_unchecked(i) };
            let (h1, d1): &(&TopicHandle<T>, T) = unsafe { items.get_unchecked(i + 1) };
            let (h2, d2): &(&TopicHandle<T>, T) = unsafe { items.get_unchecked(i + 2) };
            let (h3, d3): &(&TopicHandle<T>, T) = unsafe { items.get_unchecked(i + 3) };
            if ptr::eq(*h0, *h1) {
                let (run_sent, run_end): (usize, usize) =
                    Self::commit_handle_slice_run(h0, items, i, tid);
                sent += run_sent;
                i = run_end;
                continue;
            }
            sent += Broadcast::send_quad_with_tid(
                (h0.channel(), h1.channel(), h2.channel(), h3.channel()),
                (d0.clone(), d1.clone(), d2.clone(), d3.clone()),
                tid,
            );
            i += 4;
        }
        while i + 1 < len {
            let (h0, d0): &(&TopicHandle<T>, T) = unsafe { items.get_unchecked(i) };
            let (h1, d1): &(&TopicHandle<T>, T) = unsafe { items.get_unchecked(i + 1) };
            sent += Broadcast::send_pair_with_tid(
                h0.channel(),
                h1.channel(),
                d0.clone(),
                d1.clone(),
                tid,
            );
            i += 2;
        }
        if i < len {
            let (h, d): &(&TopicHandle<T>, T) = unsafe { items.get_unchecked(i) };
            sent += usize::from(h.channel().send_with_tid(d.clone(), tid).is_ok());
        }
        sent
    }

    /// Evaluates four batched sends with 4-way overlapped biased-owner Dekker commits when uncontended.
    ///
    /// # Arguments
    ///
    /// - `[&BroadcastShard<T>; 4]` - Quad of target shard partitions.
    /// - `(u64, u64, u64, u64)` - Precomputed 64-bit hashes for all four keys.
    /// - `(&str, &str, &str, &str)` - Quad of channel key slices.
    /// - `(T, T, T, T)` - Quad of payload messages.
    /// - `u64` - Hoisted calling thread token.
    /// - `&mut BroadcastBatchGuard<'_>` - Active amortized batch reader guard.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of messages delivered (`0..=4`).
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn eval_batch_send_quad(
        &self,
        shards: [&BroadcastShard<T>; 4],
        hashes: (u64, u64, u64, u64),
        keys: (&str, &str, &str, &str),
        data: (T, T, T, T),
        tid: u64,
        guard: &mut BroadcastBatchGuard<'_>,
    ) -> usize {
        let [s0, s1, s2, s3]: [&BroadcastShard<T>; 4] = shards;
        let (h0, h1, h2, h3): (u64, u64, u64, u64) = hashes;
        let (key0, key1, key2, key3): (&str, &str, &str, &str) = keys;
        let (d0, d1, d2, d3): (T, T, T, T) = data;
        if (s0.writer_flag.load(Ordering::Relaxed)
            | s1.writer_flag.load(Ordering::Relaxed)
            | s2.writer_flag.load(Ordering::Relaxed)
            | s3.writer_flag.load(Ordering::Relaxed))
            == 0
        {
            let t0: &ShardStorage<T> = unsafe { &*s0.storage.get() };
            let t1: &ShardStorage<T> = unsafe { &*s1.storage.get() };
            let t2: &ShardStorage<T> = unsafe { &*s2.storage.get() };
            let t3: &ShardStorage<T> = unsafe { &*s3.storage.get() };
            if let (Some(c0), Some(c1), Some(c2), Some(c3)) = (
                t0.get_by_hash(h0, key0),
                t1.get_by_hash(h1, key1),
                t2.get_by_hash(h2, key2),
                t3.get_by_hash(h3, key3),
            ) {
                return Broadcast::send_quad_with_tid((c0, c1, c2, c3), (d0, d1, d2, d3), tid);
            }
        }
        self.eval_batch_send_pair((s0, s1), (h0, h1), (key0, key1), (d0, d1), tid, guard)
            + self.eval_batch_send_pair((s2, s3), (h2, h3), (key2, key3), (d2, d3), tid, guard)
    }

    /// Evaluates a pair of batched sends with a single shared Dekker biased-owner fence when uncontended.
    ///
    /// # Arguments
    ///
    /// - `(&BroadcastShard<T>, &BroadcastShard<T>)` - Pair of target shard partitions.
    /// - `(u64, u64)` - Precomputed 64-bit hashes for both keys.
    /// - `(&str, &str)` - Pair of channel key slices.
    /// - `(T, T)` - Pair of payload messages.
    /// - `u64` - Hoisted calling thread token.
    /// - `&mut BroadcastBatchGuard<'_>` - Active amortized batch reader guard.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of messages delivered (`0..=2`).
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn eval_batch_send_pair(
        &self,
        shards: (&BroadcastShard<T>, &BroadcastShard<T>),
        hashes: (u64, u64),
        keys: (&str, &str),
        data: (T, T),
        tid: u64,
        guard: &mut BroadcastBatchGuard<'_>,
    ) -> usize {
        let (s0, s1): (&BroadcastShard<T>, &BroadcastShard<T>) = shards;
        let (h0, h1): (u64, u64) = hashes;
        let (key0, key1): (&str, &str) = keys;
        let (d0, d1): (T, T) = data;
        if (s0.writer_flag.load(Ordering::Relaxed) | s1.writer_flag.load(Ordering::Relaxed)) == 0 {
            let t0: &ShardStorage<T> = unsafe { &*s0.storage.get() };
            let t1: &ShardStorage<T> = unsafe { &*s1.storage.get() };
            if let (Some(c0), Some(c1)) = (t0.get_by_hash(h0, key0), t1.get_by_hash(h1, key1)) {
                return Broadcast::send_pair_with_tid(c0, c1, d0, d1, tid);
            }
        }
        self.eval_batch_send(s0, (h0, SLOT_HINT_NONE), key0, d0, tid, guard)
            + self.eval_batch_send(s1, (h1, SLOT_HINT_NONE), key1, d1, tid, guard)
    }

    /// Evaluates one batched send inside an active reader epoch using a Stage-2 speculative slot hint.
    ///
    /// # Arguments
    ///
    /// - `&BroadcastShard<T>` - Target shard partition.
    /// - `(u64, usize)` - Precomputed `(hash, slot_hint)` pair for `key_ref`.
    /// - `&str` - Channel key slice.
    /// - `T` - Payload message to broadcast.
    /// - `u64` - Hoisted calling thread token.
    /// - `&mut BroadcastBatchGuard<'_>` - Active amortized batch reader guard.
    ///
    /// # Returns
    ///
    /// - `usize` - `1` if delivered to at least one active receiver, otherwise `0`.
    #[inline(always)]
    fn eval_batch_send(
        &self,
        shard: &BroadcastShard<T>,
        hash_hint: (u64, usize),
        key_ref: &str,
        data: T,
        tid: u64,
        guard: &mut BroadcastBatchGuard<'_>,
    ) -> usize {
        let (hash, slot_hint): (u64, usize) = hash_hint;
        if shard.writer_flag.load(Ordering::Relaxed) == 0 {
            let table: &ShardStorage<T> = unsafe { &*shard.storage.get() };
            if let Some(sender) = table.get_by_hint_or_hash(slot_hint, hash, key_ref)
                && sender.send_with_tid(data, tid).is_ok()
            {
                return 1;
            }
            return 0;
        }
        self.send_batch_contended(key_ref, data, guard)
    }

    /// Attempts to claim the calling thread's isolated reader slot for amortized batch sends.
    ///
    /// # Returns
    ///
    /// - `Option<(u64, &ReaderSlot)>` - Calling thread token and owned reader slot, or `None` under collision.
    #[inline(always)]
    fn try_claim_batch_slot(&self) -> Option<(u64, &ReaderSlot)> {
        let map: &BroadcastMapStorage<T> = self.get();
        let (tid, slot): (u64, &ReaderSlot) = map.current_thread_reader();
        let owned: bool = if slot.owner_tid.load(Ordering::Relaxed) == tid {
            true
        } else {
            slot.owner_tid
                .compare_exchange(0, tid, Ordering::Relaxed, Ordering::Relaxed)
                .is_ok()
        };
        owned.then_some((tid, slot))
    }

    /// Sends a batch of `(key, message)` pairs while amortizing the thread's Dekker reader fence,
    /// parallelizing 2-key hashing in registers with shard prefetching, and coalescing consecutive
    /// identical-key runs into 64-item single-lock ring commits.
    ///
    /// # Arguments
    ///
    /// - `I` - Iterator yielding `(K, T)` channel key and payload pairs.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of messages delivered to existing channels with at least one active receiver.
    #[inline]
    pub fn try_send_batch<K, I>(&self, items: I) -> usize
    where
        K: AsRef<str>,
        I: IntoIterator<Item = (K, T)>,
    {
        let mut sent: usize = 0;
        let Some((tid, slot)) = self.try_claim_batch_slot() else {
            for (key, data) in items {
                if matches!(self.try_send(key, data), Ok(Some(_))) {
                    sent += 1;
                }
            }
            return sent;
        };
        let mut iter: I::IntoIter = items.into_iter();
        let Some((mut k0, mut d0)) = iter.next() else {
            return 0;
        };
        let map: &BroadcastMapStorage<T> = self.get();
        let mut guard: BroadcastBatchGuard<'_> = BroadcastBatchGuard::enter(&slot.active);
        let Some((mut k1, mut d1)) = iter.next() else {
            let (h0, s0): (u64, &BroadcastShard<T>) = map.hash_and_shard(k0.as_ref());
            return self.eval_batch_send(
                s0,
                (h0, SLOT_HINT_NONE),
                k0.as_ref(),
                d0,
                tid,
                &mut guard,
            );
        };
        let (mut h0, mut h1): (u64, u64) = hash_bytes_pair(
            HASH_SECRET_0,
            k0.as_ref().as_bytes(),
            k1.as_ref().as_bytes(),
        );
        let mut s0: &BroadcastShard<T> = unsafe {
            map.shards
                .get_unchecked(((h0 >> MAP_SHARD_SHIFT) as usize) & MAP_SHARD_MASK)
        };
        let mut s1: &BroadcastShard<T> = unsafe {
            map.shards
                .get_unchecked(((h1 >> MAP_SHARD_SHIFT) as usize) & MAP_SHARD_MASK)
        };
        unsafe {
            prefetch_l1(s0 as *const BroadcastShard<T>);
            prefetch_l1(s1 as *const BroadcastShard<T>);
        }
        loop {
            let key0: &str = k0.as_ref();
            let key1: &str = k1.as_ref();
            if (h0 == h1) & fast_bytes_eq(key0.as_bytes(), key1.as_bytes()) {
                let mut pending: Option<(K, T)> = None;
                if s0.writer_flag.load(Ordering::Relaxed) == 0 {
                    let table: &ShardStorage<T> = unsafe { &*s0.storage.get() };
                    if let Some(sender) = table.get_by_hash(h0, key0) {
                        let (run_sent, run_pending): (usize, Option<(K, T)>) =
                            Self::commit_burst_run(sender, key0, d0, d1, &mut iter, tid);
                        sent += run_sent;
                        pending = run_pending;
                    } else {
                        for (rk, rd) in iter.by_ref() {
                            if !fast_bytes_eq(key0.as_bytes(), rk.as_ref().as_bytes()) {
                                pending = Some((rk, rd));
                                break;
                            }
                        }
                    }
                } else {
                    sent += self.send_batch_contended(key0, d0, &mut guard);
                    sent += self.send_batch_contended(key1, d1, &mut guard);
                }
                let Some((nk0, nd0)) = pending.or_else(|| iter.next()) else {
                    break;
                };
                let Some((nk1, nd1)) = iter.next() else {
                    let (nh0, ns0): (u64, &BroadcastShard<T>) = map.hash_and_shard(nk0.as_ref());
                    sent += self.eval_batch_send(
                        ns0,
                        (nh0, SLOT_HINT_NONE),
                        nk0.as_ref(),
                        nd0,
                        tid,
                        &mut guard,
                    );
                    break;
                };
                let (nh0, nh1): (u64, u64) = hash_bytes_pair(
                    HASH_SECRET_0,
                    nk0.as_ref().as_bytes(),
                    nk1.as_ref().as_bytes(),
                );
                k0 = nk0;
                d0 = nd0;
                k1 = nk1;
                d1 = nd1;
                h0 = nh0;
                h1 = nh1;
                s0 = unsafe {
                    map.shards
                        .get_unchecked(((h0 >> MAP_SHARD_SHIFT) as usize) & MAP_SHARD_MASK)
                };
                s1 = unsafe {
                    map.shards
                        .get_unchecked(((h1 >> MAP_SHARD_SHIFT) as usize) & MAP_SHARD_MASK)
                };
                continue;
            }
            let next_a: Option<(K, T)> = iter.next();
            let next_b: Option<(K, T)> = if next_a.is_some() { iter.next() } else { None };
            match (next_a, next_b) {
                (Some((k2, d2)), Some((k3, d3))) => {
                    let key2: &str = k2.as_ref();
                    let key3: &str = k3.as_ref();
                    let (h2, h3): (u64, u64) =
                        hash_bytes_pair(HASH_SECRET_0, key2.as_bytes(), key3.as_bytes());
                    let s2: &BroadcastShard<T> = unsafe {
                        map.shards
                            .get_unchecked(((h2 >> MAP_SHARD_SHIFT) as usize) & MAP_SHARD_MASK)
                    };
                    let s3: &BroadcastShard<T> = unsafe {
                        map.shards
                            .get_unchecked(((h3 >> MAP_SHARD_SHIFT) as usize) & MAP_SHARD_MASK)
                    };
                    unsafe {
                        prefetch_l1(s2 as *const BroadcastShard<T>);
                        prefetch_l1(s3 as *const BroadcastShard<T>);
                    }
                    sent += self.eval_batch_send_quad(
                        [s0, s1, s2, s3],
                        (h0, h1, h2, h3),
                        (key0, key1, key2, key3),
                        (d0, d1, d2, d3),
                        tid,
                        &mut guard,
                    );
                    let Some((nk0, nd0)) = iter.next() else {
                        break;
                    };
                    let Some((nk1, nd1)) = iter.next() else {
                        let (nh0, ns0): (u64, &BroadcastShard<T>) =
                            map.hash_and_shard(nk0.as_ref());
                        sent += self.eval_batch_send(
                            ns0,
                            (nh0, SLOT_HINT_NONE),
                            nk0.as_ref(),
                            nd0,
                            tid,
                            &mut guard,
                        );
                        break;
                    };
                    let (nh0, nh1): (u64, u64) = hash_bytes_pair(
                        HASH_SECRET_0,
                        nk0.as_ref().as_bytes(),
                        nk1.as_ref().as_bytes(),
                    );
                    k0 = nk0;
                    d0 = nd0;
                    k1 = nk1;
                    d1 = nd1;
                    h0 = nh0;
                    h1 = nh1;
                    s0 = unsafe {
                        map.shards
                            .get_unchecked(((h0 >> MAP_SHARD_SHIFT) as usize) & MAP_SHARD_MASK)
                    };
                    s1 = unsafe {
                        map.shards
                            .get_unchecked(((h1 >> MAP_SHARD_SHIFT) as usize) & MAP_SHARD_MASK)
                    };
                    unsafe {
                        prefetch_l1(s0 as *const BroadcastShard<T>);
                        prefetch_l1(s1 as *const BroadcastShard<T>);
                    }
                }
                (Some((k2, d2)), None) => {
                    sent += self.eval_batch_send_pair(
                        (s0, s1),
                        (h0, h1),
                        (key0, key1),
                        (d0, d1),
                        tid,
                        &mut guard,
                    );
                    let (h2, s2): (u64, &BroadcastShard<T>) = map.hash_and_shard(k2.as_ref());
                    sent += self.eval_batch_send(
                        s2,
                        (h2, SLOT_HINT_NONE),
                        k2.as_ref(),
                        d2,
                        tid,
                        &mut guard,
                    );
                    break;
                }
                (None, _) => {
                    sent += self.eval_batch_send_pair(
                        (s0, s1),
                        (h0, h1),
                        (key0, key1),
                        (d0, d1),
                        tid,
                        &mut guard,
                    );
                    break;
                }
            }
        }
        sent
    }

    /// Sends a slice of `(key, message)` pairs with amortized reader fencing, 4-way overlapped
    /// biased-owner Dekker commits, 2-way parallel hashing, L1 shard prefetching, and consecutive
    /// identical-key run coalescing.
    ///
    /// # Arguments
    ///
    /// - `&[(K, T)]` - Slice of `(key, payload)` pairs cloned into matching broadcast channels.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of messages delivered to existing channels with at least one active receiver.
    #[inline]
    pub fn try_send_slice<K>(&self, items: &[(K, T)]) -> usize
    where
        K: AsRef<str>,
    {
        let len: usize = items.len();
        if len == 0 {
            return 0;
        }
        let Some((tid, slot)) = self.try_claim_batch_slot() else {
            return self
                .try_send_batch(items.iter().map(|(k, v): &(K, T)| (k.as_ref(), v.clone())));
        };
        let map: &BroadcastMapStorage<T> = self.get();
        let mut guard: BroadcastBatchGuard<'_> = BroadcastBatchGuard::enter(&slot.active);
        let mut sent: usize = 0;
        let mut i: usize = 0;
        while i + 3 < len {
            let (k0, d0): &(K, T) = unsafe { items.get_unchecked(i) };
            let (k1, d1): &(K, T) = unsafe { items.get_unchecked(i + 1) };
            let key0: &str = k0.as_ref();
            let key1: &str = k1.as_ref();
            let (h0, h1): (u64, u64) =
                hash_bytes_pair(HASH_SECRET_0, key0.as_bytes(), key1.as_bytes());
            let s0: &BroadcastShard<T> = unsafe {
                map.shards
                    .get_unchecked(((h0 >> MAP_SHARD_SHIFT) as usize) & MAP_SHARD_MASK)
            };
            if (h0 == h1) & fast_bytes_eq(key0.as_bytes(), key1.as_bytes()) {
                let mut run_end: usize = i + 2;
                while run_end < len
                    && fast_bytes_eq(
                        key0.as_bytes(),
                        unsafe { items.get_unchecked(run_end) }
                            .0
                            .as_ref()
                            .as_bytes(),
                    )
                {
                    run_end += 1;
                }
                if s0.writer_flag.load(Ordering::Relaxed) == 0 {
                    let table: &ShardStorage<T> = unsafe { &*s0.storage.get() };
                    if let Some(sender) = table.get_by_hash(h0, key0) {
                        let run: &[(K, T)] = unsafe { items.get_unchecked(i..run_end) };
                        sent += sender
                            .send_mapped_slice_with_tid(run, tid, |pair: &(K, T)| pair.1.clone());
                    }
                    i = run_end;
                    continue;
                }
                let mut j: usize = i;
                while j < run_end {
                    sent += self.send_batch_contended(
                        key0,
                        unsafe { items.get_unchecked(j) }.1.clone(),
                        &mut guard,
                    );
                    j += 1;
                }
                i = run_end;
                continue;
            }
            let (k2, d2): &(K, T) = unsafe { items.get_unchecked(i + 2) };
            let (k3, d3): &(K, T) = unsafe { items.get_unchecked(i + 3) };
            let key2: &str = k2.as_ref();
            let key3: &str = k3.as_ref();
            let (h2, h3): (u64, u64) =
                hash_bytes_pair(HASH_SECRET_0, key2.as_bytes(), key3.as_bytes());
            let s1: &BroadcastShard<T> = unsafe {
                map.shards
                    .get_unchecked(((h1 >> MAP_SHARD_SHIFT) as usize) & MAP_SHARD_MASK)
            };
            let s2: &BroadcastShard<T> = unsafe {
                map.shards
                    .get_unchecked(((h2 >> MAP_SHARD_SHIFT) as usize) & MAP_SHARD_MASK)
            };
            let s3: &BroadcastShard<T> = unsafe {
                map.shards
                    .get_unchecked(((h3 >> MAP_SHARD_SHIFT) as usize) & MAP_SHARD_MASK)
            };
            unsafe {
                prefetch_l1(s0 as *const BroadcastShard<T>);
                prefetch_l1(s1 as *const BroadcastShard<T>);
                prefetch_l1(s2 as *const BroadcastShard<T>);
                prefetch_l1(s3 as *const BroadcastShard<T>);
            }
            sent += self.eval_batch_send_quad(
                [s0, s1, s2, s3],
                (h0, h1, h2, h3),
                (key0, key1, key2, key3),
                (d0.clone(), d1.clone(), d2.clone(), d3.clone()),
                tid,
                &mut guard,
            );
            i += 4;
        }
        while i + 1 < len {
            let (k0, d0): &(K, T) = unsafe { items.get_unchecked(i) };
            let (k1, d1): &(K, T) = unsafe { items.get_unchecked(i + 1) };
            let key0: &str = k0.as_ref();
            let key1: &str = k1.as_ref();
            let (h0, h1): (u64, u64) =
                hash_bytes_pair(HASH_SECRET_0, key0.as_bytes(), key1.as_bytes());
            let s0: &BroadcastShard<T> = unsafe {
                map.shards
                    .get_unchecked(((h0 >> MAP_SHARD_SHIFT) as usize) & MAP_SHARD_MASK)
            };
            let s1: &BroadcastShard<T> = unsafe {
                map.shards
                    .get_unchecked(((h1 >> MAP_SHARD_SHIFT) as usize) & MAP_SHARD_MASK)
            };
            sent += self.eval_batch_send_pair(
                (s0, s1),
                (h0, h1),
                (key0, key1),
                (d0.clone(), d1.clone()),
                tid,
                &mut guard,
            );
            i += 2;
        }
        if i < len {
            let (k, d): &(K, T) = unsafe { items.get_unchecked(i) };
            let key_ref: &str = k.as_ref();
            let (h, s): (u64, &BroadcastShard<T>) = map.hash_and_shard(key_ref);
            sent +=
                self.eval_batch_send(s, (h, SLOT_HINT_NONE), key_ref, d.clone(), tid, &mut guard);
        }
        sent
    }

    /// Sends a message to the broadcast channel associated with the given key.
    ///
    /// # Arguments
    ///
    /// - `K` - Key convertible to `str`.
    /// - `T` - Message to broadcast.
    ///
    /// # Returns
    ///
    /// - `Option<usize>` - The receiver count if the channel exists.
    ///
    /// # Panics
    ///
    /// Panics if the send operation fails (e.g., if the channel is closed).
    #[inline(always)]
    pub fn send<K>(&self, key: K, data: T) -> Option<usize>
    where
        K: AsRef<str>,
    {
        self.try_send(key, data).unwrap()
    }

    /// Sends a batch of `(key, message)` pairs with consecutive identical-key run coalescing across channels.
    ///
    /// # Arguments
    ///
    /// - `I` - Iterator yielding `(K, T)` channel key and message pairs.
    ///
    /// # Returns
    ///
    /// - `usize` - Total number of messages delivered to existing channels with active receivers.
    #[inline]
    pub fn send_batch<K, I>(&self, items: I) -> usize
    where
        K: AsRef<str>,
        I: IntoIterator<Item = (K, T)>,
    {
        self.try_send_batch(items)
    }

    /// Unsubscribes and removes the broadcast channel associated with the given key from the map.
    ///
    /// # Arguments
    ///
    /// - `K` - Key convertible to `str`.
    ///
    /// # Returns
    ///
    /// - `Option<Broadcast<T>>` - The removed broadcast channel if it existed, or `None` if no channel was associated with the key.
    #[inline(always)]
    pub fn unsubscribe<K>(&self, key: K) -> Option<Broadcast<T>>
    where
        K: AsRef<str>,
    {
        let key_ref: &str = key.as_ref();
        let map: &BroadcastMapStorage<T> = self.get();
        let (hash, shard): (u64, &BroadcastShard<T>) = map.hash_and_shard(key_ref);
        if shard.count.load(Ordering::Relaxed) == 0 {
            return None;
        }
        {
            let guard: BroadcastReadGuard<'_, T> = map.read_shard(shard);
            guard.get_by_hash(hash, key_ref)?;
        }
        Self::unsubscribe_cold(map, shard, hash, key_ref)
    }

    /// Cold write-lock removal path for `unsubscribe` after a read-side existence hit.
    ///
    /// # Arguments
    ///
    /// - `&BroadcastMapStorage<T>` - Owning sharded map storage.
    /// - `&BroadcastShard<T>` - Target shard partition.
    /// - `u64` - Precomputed 64-bit hash of `key_ref`.
    /// - `&str` - Key string slice.
    ///
    /// # Returns
    ///
    /// - `Option<Broadcast<T>>` - The removed broadcast channel if still present.
    #[cold]
    #[inline(never)]
    fn unsubscribe_cold(
        map: &BroadcastMapStorage<T>,
        shard: &BroadcastShard<T>,
        hash: u64,
        key_ref: &str,
    ) -> Option<Broadcast<T>> {
        let mut guard: BroadcastWriteGuard<'_, T> = map.write_shard(shard);
        let removed: Option<Broadcast<T>> = guard.remove_by_hash(hash, key_ref);
        if removed.is_some() {
            shard.bump_epoch();
            shard.count.store(guard.len(), Ordering::Relaxed);
            map.total_len.fetch_sub(1, Ordering::Relaxed);
        }
        removed
    }

    /// Returns the total number of channels stored across all shards in O(1) time.
    ///
    /// # Returns
    ///
    /// - `usize` - Total live channel count.
    #[inline(always)]
    pub fn len(&self) -> usize {
        self.get().total_len.load(Ordering::Relaxed)
    }

    /// Returns `true` when no channels are currently stored in the map in O(1) time.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether the map has zero channels.
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Checks whether a channel exists for `key`.
    ///
    /// # Arguments
    ///
    /// - `K` - Key convertible to `str`.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `key` is present.
    #[inline(always)]
    pub fn contains_key<K>(&self, key: K) -> bool
    where
        K: AsRef<str>,
    {
        let key_ref: &str = key.as_ref();
        let map: &BroadcastMapStorage<T> = self.get();
        let (hash, shard): (u64, &BroadcastShard<T>) = map.hash_and_shard(key_ref);
        if shard.count.load(Ordering::Relaxed) == 0 {
            return false;
        }
        let guard: BroadcastReadGuard<'_, T> = map.read_shard(shard);
        guard.get_by_hash(hash, key_ref).is_some()
    }

    /// Returns a cloned [`Broadcast`] handle for `key` if it exists.
    ///
    /// # Arguments
    ///
    /// - `K` - Key convertible to `str`.
    ///
    /// # Returns
    ///
    /// - `Option<Broadcast<T>>` - Cloned channel handle if present.
    #[inline(always)]
    pub fn get_channel<K>(&self, key: K) -> Option<Broadcast<T>>
    where
        K: AsRef<str>,
    {
        let key_ref: &str = key.as_ref();
        let map: &BroadcastMapStorage<T> = self.get();
        let (hash, shard): (u64, &BroadcastShard<T>) = map.hash_and_shard(key_ref);
        if shard.count.load(Ordering::Relaxed) == 0 {
            return None;
        }
        let guard: BroadcastReadGuard<'_, T> = map.read_shard(shard);
        guard.get_by_hash(hash, key_ref).cloned()
    }

    /// Returns an existing [`Broadcast`] handle for `key`, or atomically creates one with `capacity`.
    ///
    /// # Arguments
    ///
    /// - `K` - Key convertible to `str`.
    /// - `usize` - Buffer capacity when creating a new channel.
    ///
    /// # Returns
    ///
    /// - `Broadcast<T>` - Existing or newly created channel handle.
    #[inline(always)]
    pub fn get_or_insert<K>(&self, key: K, capacity: usize) -> Broadcast<T>
    where
        K: AsRef<str>,
    {
        let key_ref: &str = key.as_ref();
        let map: &BroadcastMapStorage<T> = self.get();
        let (hash, shard): (u64, &BroadcastShard<T>) = map.hash_and_shard(key_ref);
        if shard.count.load(Ordering::Relaxed) != 0 {
            let guard: BroadcastReadGuard<'_, T> = map.read_shard(shard);
            if let Some(sender) = guard.get_by_hash(hash, key_ref) {
                return sender.clone();
            }
        }
        Self::get_or_insert_cold(map, shard, hash, key_ref, capacity)
    }

    /// Cold insertion path for `get_or_insert` holding an exclusive shard write guard.
    ///
    /// # Arguments
    ///
    /// - `&BroadcastMapStorage<T>` - Owning sharded map storage.
    /// - `&BroadcastShard<T>` - Target shard partition.
    /// - `u64` - Precomputed 64-bit hash of `key_ref`.
    /// - `&str` - Key string slice.
    /// - `usize` - Buffer capacity if a new channel must be created.
    ///
    /// # Returns
    ///
    /// - `Broadcast<T>` - Existing or newly created channel handle.
    #[cold]
    #[inline(never)]
    fn get_or_insert_cold(
        map: &BroadcastMapStorage<T>,
        shard: &BroadcastShard<T>,
        hash: u64,
        key_ref: &str,
        capacity: usize,
    ) -> Broadcast<T> {
        let mut guard: BroadcastWriteGuard<'_, T> = map.write_shard(shard);
        if let Some(sender) = guard.get_by_hash(hash, key_ref) {
            return sender.clone();
        }
        let broadcast: Broadcast<T> = Broadcast::new(capacity);
        let _: Option<Broadcast<T>> = guard.insert_with_hash(hash, key_ref, broadcast.clone());
        shard.bump_epoch();
        shard.count.store(guard.len(), Ordering::Relaxed);
        map.total_len.fetch_add(1, Ordering::Relaxed);
        broadcast
    }

    /// Returns a pinned zero-probe [`BroadcastTopic`] handle for `key` if it currently exists.
    ///
    /// # Arguments
    ///
    /// - `K` - Key convertible to `str`.
    ///
    /// # Returns
    ///
    /// - `Option<BroadcastTopic<T>>` - Pinned topic handle if present.
    #[inline(always)]
    pub fn pin_topic<K>(&self, key: K) -> Option<BroadcastTopic<T>>
    where
        K: AsRef<str>,
    {
        self.get_channel(key)
            .map(|channel: Broadcast<T>| BroadcastTopic { channel })
    }

    /// Returns a pinned zero-probe [`BroadcastTopic`] handle for `key`, creating the channel if absent.
    ///
    /// # Arguments
    ///
    /// - `K` - Key convertible to `str`.
    /// - `usize` - Buffer capacity when creating a new channel.
    ///
    /// # Returns
    ///
    /// - `BroadcastTopic<T>` - Pinned topic handle referencing the existing or newly created channel.
    #[inline(always)]
    pub fn pin_or_insert<K>(&self, key: K, capacity: usize) -> BroadcastTopic<T>
    where
        K: AsRef<str>,
    {
        BroadcastTopic {
            channel: self.get_or_insert(key, capacity),
        }
    }

    /// Returns a direct cached-ring [`TopicHandle`] for `key` if it currently exists.
    ///
    /// # Arguments
    ///
    /// - `K` - Key convertible to `str`.
    ///
    /// # Returns
    ///
    /// - `Option<TopicHandle<T>>` - Direct cached-ring handle if present.
    #[inline(always)]
    pub fn topic_handle<K>(&self, key: K) -> Option<TopicHandle<T>>
    where
        K: AsRef<str>,
    {
        self.get_channel(key).map(TopicHandle::from_channel)
    }

    /// Returns a direct cached-ring [`TopicHandle`] for `key`, creating the channel if absent.
    ///
    /// # Arguments
    ///
    /// - `K` - Key convertible to `str`.
    /// - `usize` - Buffer capacity when creating a new channel.
    ///
    /// # Returns
    ///
    /// - `TopicHandle<T>` - Direct cached-ring handle referencing the existing or newly created channel.
    #[inline(always)]
    pub fn topic_handle_or_insert<K>(&self, key: K, capacity: usize) -> TopicHandle<T>
    where
        K: AsRef<str>,
    {
        TopicHandle::from_channel(self.get_or_insert(key, capacity))
    }

    /// Collects a snapshot of all currently registered channel keys across all shards.
    ///
    /// # Returns
    ///
    /// - `Vec<String>` - All keys present at the time of inspection.
    pub fn keys(&self) -> Vec<String> {
        let total: usize = self.len();
        if total == 0 {
            return Vec::new();
        }
        let map: &BroadcastMapStorage<T> = self.get();
        let mut result: Vec<String> = Vec::with_capacity(total);
        if let Some((_, slot)) = self.try_claim_batch_slot() {
            let mut batch_guard: BroadcastBatchGuard<'_> = BroadcastBatchGuard::enter(&slot.active);
            for shard in map.shards.iter() {
                if shard.count.load(Ordering::Relaxed) == 0 {
                    continue;
                }
                if shard.writer_flag.load(Ordering::Relaxed) == 0 {
                    let table: &ShardStorage<T> = unsafe { &*shard.storage.get() };
                    table.push_keys(&mut result);
                } else {
                    batch_guard.pause();
                    let guard: BroadcastReadGuard<'_, T> = map.read_shard(shard);
                    guard.push_keys(&mut result);
                    drop(guard);
                    batch_guard.resume();
                }
            }
            return result;
        }
        for shard in map.shards.iter() {
            if shard.count.load(Ordering::Relaxed) == 0 {
                continue;
            }
            let guard: BroadcastReadGuard<'_, T> = map.read_shard(shard);
            guard.push_keys(&mut result);
        }
        result
    }

    /// Removes all channels across all shards using a single amortized Dekker reader drain.
    pub fn clear(&self) {
        if self.is_empty() {
            return;
        }
        let map: &BroadcastMapStorage<T> = self.get();
        let mut guard: BroadcastBatchWriteGuard<'_, T> = BroadcastBatchWriteGuard {
            shards: &map.shards,
            mask: 0,
        };
        let mut idx: usize = 0;
        while idx < MAP_SHARD_COUNT {
            let shard: &BroadcastShard<T> = unsafe { map.shards.get_unchecked(idx) };
            if shard.count.load(Ordering::Relaxed) != 0 {
                shard.acquire_write_flag();
                guard.mask |= 1u128 << idx;
            }
            idx += 1;
        }
        let mut bits: u128 = guard.mask;
        BroadcastShard::<T>::drain_all_readers(map.reader_slots.as_slice(), &map.overflow_readers);
        let mut cleared: usize = 0;
        while bits != 0 {
            let shard_idx: usize = bits.trailing_zeros() as usize;
            bits &= bits - 1;
            let shard: &BroadcastShard<T> = unsafe { map.shards.get_unchecked(shard_idx) };
            let storage: &mut ShardStorage<T> = unsafe { &mut *shard.storage.get() };
            let prev_len: usize = storage.len();
            storage.clear();
            shard.bump_epoch();
            shard.count.store(0, Ordering::Relaxed);
            cleared += prev_len;
        }
        drop(guard);
        map.total_len.fetch_sub(cleared, Ordering::Relaxed);
    }

    /// Atomically removes all channels with zero active receivers across all shards.
    ///
    /// # Returns
    ///
    /// - `usize` - Total number of empty channels pruned.
    pub fn prune_empty(&self) -> usize {
        if self.is_empty() {
            return 0;
        }
        let map: &BroadcastMapStorage<T> = self.get();
        let mut dirty_mask: u128 = 0;
        if let Some((_, slot)) = self.try_claim_batch_slot() {
            let mut batch_guard: BroadcastBatchGuard<'_> = BroadcastBatchGuard::enter(&slot.active);
            let mut idx: usize = 0;
            while idx < MAP_SHARD_COUNT {
                let shard: &BroadcastShard<T> = unsafe { map.shards.get_unchecked(idx) };
                if shard.count.load(Ordering::Relaxed) != 0 {
                    let has_empty: bool = if shard.writer_flag.load(Ordering::Relaxed) == 0 {
                        let table: &ShardStorage<T> = unsafe { &*shard.storage.get() };
                        table.has_empty_channels()
                    } else {
                        batch_guard.pause();
                        let found: bool = {
                            let read_guard: BroadcastReadGuard<'_, T> = map.read_shard(shard);
                            read_guard.has_empty_channels()
                        };
                        batch_guard.resume();
                        found
                    };
                    if has_empty {
                        dirty_mask |= 1u128 << idx;
                    }
                }
                idx += 1;
            }
            drop(batch_guard);
        } else {
            let mut idx: usize = 0;
            while idx < MAP_SHARD_COUNT {
                let shard: &BroadcastShard<T> = unsafe { map.shards.get_unchecked(idx) };
                if shard.count.load(Ordering::Relaxed) != 0 {
                    let read_guard: BroadcastReadGuard<'_, T> = map.read_shard(shard);
                    if read_guard.has_empty_channels() {
                        dirty_mask |= 1u128 << idx;
                    }
                }
                idx += 1;
            }
        }
        if dirty_mask == 0 {
            return 0;
        }
        let mut write_guard: BroadcastBatchWriteGuard<'_, T> = BroadcastBatchWriteGuard {
            shards: &map.shards,
            mask: 0,
        };
        let mut lock_bits: u128 = dirty_mask;
        while lock_bits != 0 {
            let shard_idx: usize = lock_bits.trailing_zeros() as usize;
            lock_bits &= lock_bits - 1;
            unsafe { map.shards.get_unchecked(shard_idx) }.acquire_write_flag();
            write_guard.mask |= 1u128 << shard_idx;
        }
        BroadcastShard::<T>::drain_all_readers(map.reader_slots.as_slice(), &map.overflow_readers);
        let mut removed: usize = 0;
        let mut sweep_bits: u128 = dirty_mask;
        while sweep_bits != 0 {
            let shard_idx: usize = sweep_bits.trailing_zeros() as usize;
            sweep_bits &= sweep_bits - 1;
            let shard: &BroadcastShard<T> = unsafe { map.shards.get_unchecked(shard_idx) };
            let storage: &mut ShardStorage<T> = unsafe { &mut *shard.storage.get() };
            let evicted: usize = storage.prune_empty();
            shard.bump_epoch();
            shard.count.store(storage.len(), Ordering::Relaxed);
            removed += evicted;
        }
        drop(write_guard);
        map.total_len.fetch_sub(removed, Ordering::Relaxed);
        removed
    }

    /// Atomically removes `key` only if it currently exists and has zero active receivers.
    ///
    /// Uses a lock-free empty-shard pre-check to reject empty shards without locking, then
    /// confirms and removes under a single exclusive shard write lock.
    ///
    /// # Arguments
    ///
    /// - `K` - Key convertible to `str`.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the channel was empty and removed.
    pub fn unsubscribe_if_empty<K>(&self, key: K) -> bool
    where
        K: AsRef<str>,
    {
        let key_ref: &str = key.as_ref();
        let map: &BroadcastMapStorage<T> = self.get();
        let (hash, shard): (u64, &BroadcastShard<T>) = map.hash_and_shard(key_ref);
        if shard.count.load(Ordering::Relaxed) == 0 {
            return false;
        }
        let (tid, slot): (u64, &ReaderSlot) = map.current_thread_reader();
        if slot.owner_tid.load(Ordering::Relaxed) == tid {
            let prev: u32 = slot.active.load(Ordering::Relaxed);
            let ok: bool =
                BroadcastShard::<T>::enter_owned_reader(&slot.active, prev, &shard.writer_flag);
            let _guard: OwnedReadGuard<'_> = OwnedReadGuard {
                counter: &slot.active,
                prev,
            };
            if ok {
                let table: &ShardStorage<T> = unsafe { &*shard.storage.get() };
                let maybe_empty: bool = match table.get_by_hash(hash, key_ref) {
                    Some(sender) => sender.receiver_count() == 0,
                    None => false,
                };
                if !maybe_empty {
                    return false;
                }
            }
        }
        Self::unsubscribe_if_empty_cold(map, shard, hash, key_ref)
    }

    /// Cold exclusive-write confirmation path for `unsubscribe_if_empty`.
    ///
    /// # Arguments
    ///
    /// - `&BroadcastMapStorage<T>` - Owning sharded map storage.
    /// - `&BroadcastShard<T>` - Target shard partition.
    /// - `u64` - Precomputed 64-bit hash of `key_ref`.
    /// - `&str` - Key string slice.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the channel remained empty under the write lock and was removed.
    #[cold]
    #[inline(never)]
    fn unsubscribe_if_empty_cold(
        map: &BroadcastMapStorage<T>,
        shard: &BroadcastShard<T>,
        hash: u64,
        key_ref: &str,
    ) -> bool {
        let mut guard: BroadcastWriteGuard<'_, T> = map.write_shard(shard);
        let is_empty: bool = match guard.get_by_hash(hash, key_ref) {
            Some(sender) => sender.receiver_count() == 0,
            None => false,
        };
        if is_empty {
            let _: Option<Broadcast<T>> = guard.remove_by_hash(hash, key_ref);
            shard.bump_epoch();
            shard.count.store(guard.len(), Ordering::Relaxed);
            map.total_len.fetch_sub(1, Ordering::Relaxed);
            return true;
        }
        false
    }
}

/// Direct zero-probe publish and subscribe operations for [`BroadcastTopic`].
impl<T> BroadcastTopic<T>
where
    T: BroadcastTrait,
{
    /// Returns a reference to the underlying [`Broadcast`] sender handle.
    ///
    /// # Returns
    ///
    /// - `&Broadcast<T>` - Borrowed channel sender handle.
    #[inline(always)]
    pub fn channel(&self) -> &Broadcast<T> {
        let Self { channel } = self;
        channel
    }

    /// Consumes this topic handle and returns the underlying [`Broadcast`] sender.
    ///
    /// # Returns
    ///
    /// - `Broadcast<T>` - Owned channel sender handle.
    #[inline(always)]
    pub fn into_channel(self) -> Broadcast<T> {
        let Self { channel } = self;
        channel
    }

    /// Sends a single message directly to the pinned channel without map lookup or shard fencing.
    ///
    /// # Arguments
    ///
    /// - `T` - Message payload to broadcast.
    ///
    /// # Returns
    ///
    /// - `Result<usize, SendError<T>>` - Active receiver count on success or `SendError` if zero receivers.
    #[inline(always)]
    pub fn try_send(&self, data: T) -> Result<usize, SendError<T>> {
        self.channel().send(data)
    }

    /// Broadcasts an iterator of messages directly to the pinned channel in 64-item lock commits.
    ///
    /// # Arguments
    ///
    /// - `I` - Iterator yielding messages to broadcast.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of messages delivered to active receivers.
    #[inline]
    pub fn send_batch<I>(&self, items: I) -> usize
    where
        I: IntoIterator<Item = T>,
    {
        self.channel().send_batch(items)
    }

    /// Broadcasts a slice of messages directly to the pinned channel in 64-item lock commits.
    ///
    /// # Arguments
    ///
    /// - `&[T]` - Slice of messages cloned into the channel ring buffer.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of messages delivered (`items.len()` if active receivers exist, else `0`).
    #[inline]
    pub fn send_slice(&self, items: &[T]) -> usize {
        self.channel().send_slice(items)
    }

    /// Subscribes a new tracked receiver directly to the pinned channel.
    ///
    /// # Returns
    ///
    /// - `BroadcastReceiver<T>` - New tracked receiver handle.
    #[inline(always)]
    pub fn subscribe(&self) -> BroadcastReceiver<T> {
        self.channel().subscribe()
    }

    /// Returns the number of active receivers currently subscribed to this pinned channel.
    ///
    /// # Returns
    ///
    /// - `usize` - Active receiver count.
    #[inline(always)]
    pub fn receiver_count(&self) -> usize {
        self.channel().receiver_count()
    }
}

/// Debug formatting for [`TopicHandle`].
impl<T> fmt::Debug for TopicHandle<T>
where
    T: BroadcastTrait,
{
    /// Formats the cached topic handle via its underlying [`Broadcast`] channel.
    ///
    /// # Arguments
    ///
    /// - `&mut fmt::Formatter<'_>` - Output formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting outcome.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct(DEBUG_TOPIC_HANDLE_NAME)
            .field(DEBUG_FIELD_CHANNEL, self.channel())
            .finish()
    }
}

/// Direct cached-ring publish and subscribe operations for [`TopicHandle`].
impl<T> TopicHandle<T>
where
    T: BroadcastTrait,
{
    /// Builds a [`TopicHandle`] wrapping `channel`.
    ///
    /// # Arguments
    ///
    /// - `Broadcast<T>` - Shared broadcast channel handle.
    ///
    /// # Returns
    ///
    /// - `Self` - Direct topic handle.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(super) fn from_channel(channel: Broadcast<T>) -> Self {
        Self { channel }
    }

    /// Returns a reference to the underlying [`Broadcast`] sender handle.
    ///
    /// # Returns
    ///
    /// - `&Broadcast<T>` - Borrowed channel sender handle.
    #[inline(always)]
    pub fn channel(&self) -> &Broadcast<T> {
        let Self { channel } = self;
        channel
    }

    /// Consumes this handle and returns the underlying [`Broadcast`] sender.
    ///
    /// # Returns
    ///
    /// - `Broadcast<T>` - Owned channel sender handle.
    #[inline(always)]
    pub fn into_channel(self) -> Broadcast<T> {
        let Self { channel } = self;
        channel
    }

    /// Sends a single message directly to the cached channel without map lookup or shard fencing.
    ///
    /// # Arguments
    ///
    /// - `T` - Message payload to broadcast.
    ///
    /// # Returns
    ///
    /// - `Result<usize, SendError<T>>` - Active receiver count on success or `SendError` if zero receivers.
    #[inline(always)]
    pub fn try_send(&self, data: T) -> Result<usize, SendError<T>> {
        self.channel().send(data)
    }

    /// Broadcasts an iterator of messages directly to the pinned channel in 64-item lock commits.
    ///
    /// # Arguments
    ///
    /// - `I` - Iterator yielding messages to broadcast.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of messages delivered to active receivers.
    #[inline]
    pub fn try_send_batch<I>(&self, items: I) -> usize
    where
        I: IntoIterator<Item = T>,
    {
        self.channel().send_batch(items)
    }

    /// Broadcasts a slice of messages directly to the pinned channel in 64-item lock commits.
    ///
    /// # Arguments
    ///
    /// - `&[T]` - Slice of messages cloned into the channel ring buffer.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of messages delivered (`items.len()` if active receivers exist, else `0`).
    #[inline]
    pub fn try_send_slice(&self, items: &[T]) -> usize {
        self.channel().send_slice(items)
    }

    /// Subscribes a new tracked receiver directly to the pinned channel.
    ///
    /// # Returns
    ///
    /// - `BroadcastReceiver<T>` - New tracked receiver handle.
    #[inline(always)]
    pub fn subscribe(&self) -> BroadcastReceiver<T> {
        self.channel().subscribe()
    }

    /// Returns the number of active receivers currently subscribed to this channel.
    ///
    /// # Returns
    ///
    /// - `usize` - Active receiver count.
    #[inline(always)]
    pub fn receiver_count(&self) -> usize {
        self.channel().receiver_count()
    }
}

#[cfg(test)]
#[path = "../../tests/batch_writer_contention/mod.rs"]
mod tests;
