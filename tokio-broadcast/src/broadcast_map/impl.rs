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

    /// Borrows the key's underlying UTF-8 bytes without allocation.
    ///
    /// # Returns
    ///
    /// - `&[u8]` - UTF-8 byte slice of the stored key.
    #[inline(always)]
    pub(super) fn as_bytes(&self) -> &[u8] {
        match self {
            Self::Inline { len, bytes } => unsafe { bytes.get_unchecked(..(*len as usize)) },
            Self::Heap(text) => text.as_bytes(),
        }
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
}

/// Open-addressing hash table operations for `BroadcastShardTable`.
impl<T> BroadcastShardTable<T>
where
    T: BroadcastTrait,
{
    /// Allocates an empty open-addressing table with initial inline capacity `SHARD_TABLE_MIN_CAP`.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty table with inline control metadata and pre-allocated `slots`.
    fn with_min_capacity() -> Self {
        let mut slots: Vec<Option<BroadcastSlot<T>>> = Vec::with_capacity(SHARD_TABLE_MIN_CAP);
        slots.resize_with(SHARD_TABLE_MIN_CAP, || None);
        Self {
            cap: SHARD_TABLE_MIN_CAP,
            inline_ctrl: [SLOT_EMPTY; SHARD_INLINE_CTRL_CAP],
            ctrl: Vec::new(),
            slots,
            len: 0,
            tombstones: 0,
        }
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
    /// - `&mut [Option<BroadcastSlot<T>>]` - Parallel slot storage slice of identical length.
    /// - `BroadcastSlot<T>` - Unique slot entry to place.
    #[inline(always)]
    fn place_unique(
        ctrl: &mut [u8],
        slots: &mut [Option<BroadcastSlot<T>>],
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
                slots[idx] = Some(slot);
                return;
            }
            group = (group + CTRL_GROUP_WIDTH) & mask;
        }
    }

    /// Creates a table initialized with two distinct slots when promoting from `ShardStorage::One`.
    ///
    /// # Arguments
    ///
    /// - `BroadcastSlot<T>` - Existing single slot.
    /// - `BroadcastSlot<T>` - Newly inserted distinct slot.
    ///
    /// # Returns
    ///
    /// - `Self` - Populated open-addressing table holding both entries.
    pub(super) fn from_two(first: BroadcastSlot<T>, second: BroadcastSlot<T>) -> Self {
        let mut table: Self = Self::with_min_capacity();
        Self::place_unique(
            &mut table.inline_ctrl[..SHARD_TABLE_MIN_CAP],
            &mut table.slots,
            first,
        );
        Self::place_unique(
            &mut table.inline_ctrl[..SHARD_TABLE_MIN_CAP],
            &mut table.slots,
            second,
        );
        table.len = 2;
        table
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
    #[inline]
    pub(super) fn get_by_hash(&self, hash: u64, key: &str) -> Option<&Broadcast<T>> {
        let Self {
            cap,
            inline_ctrl,
            ctrl,
            slots,
            ..
        } = self;
        let cap_val: usize = *cap;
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
                let slot: &BroadcastSlot<T> =
                    unsafe { slots.get_unchecked(idx).as_ref().unwrap_unchecked() };
                if slot.hash == hash && fast_bytes_eq(slot.key.as_bytes(), key_bytes) {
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
        let mut new_inline: [u8; SHARD_INLINE_CTRL_CAP] = [SLOT_EMPTY; SHARD_INLINE_CTRL_CAP];
        let mut new_ctrl: Vec<u8> = if new_cap <= SHARD_INLINE_CTRL_CAP {
            Vec::new()
        } else {
            vec![SLOT_EMPTY; new_cap]
        };
        let mut new_slots: Vec<Option<BroadcastSlot<T>>> = Vec::with_capacity(new_cap);
        new_slots.resize_with(new_cap, || None);
        let old_slots: Vec<Option<BroadcastSlot<T>>> = mem::replace(slots, new_slots);
        let dst_ctrl: &mut [u8] = if new_cap <= SHARD_INLINE_CTRL_CAP {
            &mut new_inline[..new_cap]
        } else {
            &mut new_ctrl
        };
        for slot in old_slots.into_iter().flatten() {
            Self::place_unique(dst_ctrl, slots, slot);
        }
        *cap = new_cap;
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
            (*cap, *len, *tombstones)
        };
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
                    unsafe { slots.get_unchecked_mut(idx).as_mut().unwrap_unchecked() };
                if fast_bytes_eq(slot.key.as_bytes(), key_bytes) {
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
                slots[target] = Some(BroadcastSlot {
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
        let cap_val: usize = *cap;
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
                let slot: &BroadcastSlot<T> =
                    unsafe { slots.get_unchecked(idx).as_ref().unwrap_unchecked() };
                if fast_bytes_eq(slot.key.as_bytes(), key_bytes) {
                    if Self::match_empty_group(group_vec) != 0 {
                        ctrl[idx] = SLOT_EMPTY;
                    } else {
                        ctrl[idx] = SLOT_TOMBSTONE;
                        *tombstones += 1;
                    }
                    let removed: BroadcastSlot<T> =
                        unsafe { slots.get_unchecked_mut(idx).take().unwrap_unchecked() };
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
        let cap_val: usize = *cap;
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
            let mut lane: usize = 0;
            while lane < CTRL_GROUP_WIDTH {
                let idx: usize = group + lane;
                if ctrl[idx] >= SLOT_OCCUPIED_BIT {
                    let is_empty: bool = unsafe {
                        slots
                            .get_unchecked(idx)
                            .as_ref()
                            .unwrap_unchecked()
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
                        slots[idx] = None;
                        *len -= 1;
                        removed += 1;
                    }
                }
                lane += 1;
            }
            group += CTRL_GROUP_WIDTH;
        }
        removed
    }
}

/// Inline-or-table storage operations for `ShardStorage`.
impl<T> ShardStorage<T>
where
    T: BroadcastTrait,
{
    /// Looks up a channel by precomputed `hash` and string `key`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit hash of `key`.
    /// - `&str` - Key string slice.
    ///
    /// # Returns
    ///
    /// - `Option<&Broadcast<T>>` - Matching channel reference if present.
    #[inline(always)]
    pub(super) fn get_by_hash(&self, hash: u64, key: &str) -> Option<&Broadcast<T>> {
        match self {
            Self::One(slot) => {
                if slot.hash == hash && fast_bytes_eq(slot.key.as_bytes(), key.as_bytes()) {
                    Some(&slot.value)
                } else {
                    None
                }
            }
            Self::Empty => None,
            Self::Many(table) => table.get_by_hash(hash, key),
        }
    }

    /// Inserts or replaces `(hash, key, value)`, promoting `One` to `Many` on distinct keys.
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
        if let Self::Many(table) = self {
            return table.insert_with_hash(hash, key, value);
        }
        if let Self::One(slot) = self
            && slot.hash == hash
            && fast_bytes_eq(slot.key.as_bytes(), key.as_bytes())
        {
            return Some(mem::replace(&mut slot.value, value));
        }
        let incoming: BroadcastSlot<T> = BroadcastSlot {
            hash,
            key: SmallKey::from_slice(key),
            value,
        };
        *self = match mem::replace(self, Self::Empty) {
            Self::One(existing) => {
                Self::Many(Box::new(BroadcastShardTable::from_two(existing, incoming)))
            }
            _ => Self::One(incoming),
        };
        None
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
        if let Self::Many(table) = self {
            let removed: Option<Broadcast<T>> = table.remove_by_hash(hash, key);
            if table.len == 0 {
                *self = Self::Empty;
            }
            return removed;
        }
        if let Self::One(slot) = mem::replace(self, Self::Empty) {
            if fast_bytes_eq(slot.key.as_bytes(), key.as_bytes()) {
                return Some(slot.value);
            }
            *self = Self::One(slot);
        }
        None
    }

    /// Returns the number of live channels stored in this shard.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of stored channels.
    #[inline(always)]
    pub(super) fn len(&self) -> usize {
        match self {
            Self::Empty => 0,
            Self::One(_) => 1,
            Self::Many(table) => table.len,
        }
    }

    /// Appends owned copies of all keys stored in this shard to `out`.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<String>` - Destination key list.
    pub(super) fn push_keys(&self, out: &mut Vec<String>) {
        match self {
            Self::Empty => {}
            Self::One(slot) => out.push(slot.key.as_str().to_owned()),
            Self::Many(table) => {
                for slot in table.slots.iter().flatten() {
                    out.push(slot.key.as_str().to_owned());
                }
            }
        }
    }

    /// Returns `true` if a multi-entry shard table currently contains any channel with zero active receivers.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether a `Many` shard table has at least one channel eligible for pruning.
    #[inline]
    pub(super) fn has_empty_in_many(&self) -> bool {
        matches!(
            self,
            Self::Many(table)
                if table
                    .slots
                    .iter()
                    .flatten()
                    .any(|slot: &BroadcastSlot<T>| slot.value.receiver_count() == 0)
        )
    }

    /// Removes all channels with zero active receivers from this shard and returns the count removed.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of empty channels removed.
    pub(super) fn prune_empty(&mut self) -> usize {
        match self {
            Self::Many(table) => {
                let removed: usize = table.prune_empty();
                if table.len == 0 {
                    *self = Self::Empty;
                }
                removed
            }
            Self::One(slot) if slot.value.receiver_count() == 0 => {
                *self = Self::Empty;
                1
            }
            Self::One(_) | Self::Empty => 0,
        }
    }
}

/// Constructors for `ReaderSlot`.
impl ReaderSlot {
    /// Creates an unclaimed zeroed cache-line-isolated reader slot.
    ///
    /// # Returns
    ///
    /// - `Self` - Unclaimed reader slot.
    #[inline(always)]
    pub(super) const fn new() -> Self {
        Self {
            owner_tid: AtomicU64::new(0),
            active: AtomicU32::new(0),
        }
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
    pub(super) const fn new() -> Self {
        Self {
            writer_flag: AtomicU32::new(0),
            count: AtomicUsize::new(0),
            storage: UnsafeCell::new(ShardStorage::Empty),
        }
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
        let Self { writer_flag, .. } = self;
        let mut spins: u32 = 0;
        while writer_flag
            .compare_exchange_weak(0, 1, Ordering::SeqCst, Ordering::Relaxed)
            .is_err()
        {
            Self::backoff_spin(&mut spins);
        }
        Self::issue_asymmetric_writer_barrier();
        for slot in reader_slots {
            let ReaderSlot { active, .. } = slot;
            let mut drain_spins: u32 = 0;
            while active.load(Ordering::SeqCst) != 0 {
                Self::backoff_spin(&mut drain_spins);
            }
        }
        let OverflowReaders { readers } = overflow;
        let mut overflow_spins: u32 = 0;
        while readers.load(Ordering::SeqCst) != 0 {
            Self::backoff_spin(&mut overflow_spins);
        }
        Self::issue_asymmetric_writer_barrier();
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
            total_len: AtomicUsize::new(0),
            reader_slots: Box::new(array::from_fn(|_: usize| ReaderSlot::new())),
            overflow_readers: OverflowReaders::new(),
            shards: Box::new(array::from_fn(|_: usize| BroadcastShard::new())),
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
            total_len: AtomicUsize::new(total),
            reader_slots: Box::new(array::from_fn(|_: usize| ReaderSlot::new())),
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
            match &*guard {
                ShardStorage::Empty => {}
                ShardStorage::One(slot) => {
                    map_dbg.entry(&slot.key.as_str(), &slot.value);
                }
                ShardStorage::Many(table) => {
                    for slot in table.slots.iter().flatten() {
                        map_dbg.entry(&slot.key.as_str(), &slot.value);
                    }
                }
            }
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
        if prev.is_none() {
            shard.count.store(guard.len(), Ordering::Relaxed);
            map.total_len.fetch_add(1, Ordering::Relaxed);
        }
        prev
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
        {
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
        let broadcast: Broadcast<T> = Broadcast::new(capacity);
        let rx: BroadcastReceiver<T> = broadcast.subscribe();
        let _: Option<Broadcast<T>> = guard.insert_with_hash(hash, key_ref, broadcast);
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
        let guard: BroadcastReadGuard<'_, T> = map.read_shard(shard);
        match guard.get_by_hash(hash, key_ref) {
            Some(sender) => sender.send(data).map(Some),
            None => Ok(None),
        }
    }

    /// Evaluates one batched send inside an active reader epoch, pausing on writer contention.
    ///
    /// # Arguments
    ///
    /// - `&BroadcastShard<T>` - Target shard partition.
    /// - `u64` - Precomputed 64-bit hash of `key_ref`.
    /// - `&str` - Channel key slice.
    /// - `T` - Payload message to broadcast.
    /// - `&mut BroadcastBatchGuard<'_>` - Active amortized batch reader guard.
    ///
    /// # Returns
    ///
    /// - `usize` - `1` if delivered to at least one active receiver, otherwise `0`.
    #[inline(always)]
    fn eval_batch_send(
        &self,
        shard: &BroadcastShard<T>,
        hash: u64,
        key_ref: &str,
        data: T,
        guard: &mut BroadcastBatchGuard<'_>,
    ) -> usize {
        if shard.writer_flag.load(Ordering::Relaxed) == 0 {
            let storage: &ShardStorage<T> = unsafe { &*shard.storage.get() };
            if let Some(sender) = storage.get_by_hash(hash, key_ref)
                && sender.send(data).is_ok()
            {
                return 1;
            }
            return 0;
        }
        guard.pause();
        let ok: usize = usize::from(matches!(self.try_send(key_ref, data), Ok(Some(_))));
        guard.resume();
        ok
    }

    /// Attempts to claim the calling thread's isolated reader slot for amortized batch sends.
    ///
    /// # Returns
    ///
    /// - `Option<&ReaderSlot>` - Owned reader slot when claimed, or `None` under slot collision.
    #[inline(always)]
    fn try_claim_batch_slot(&self) -> Option<&ReaderSlot> {
        let map: &BroadcastMapStorage<T> = self.get();
        let (tid, slot): (u64, &ReaderSlot) = map.current_thread_reader();
        let owned: bool = if slot.owner_tid.load(Ordering::Relaxed) == tid {
            true
        } else {
            slot.owner_tid
                .compare_exchange(0, tid, Ordering::Relaxed, Ordering::Relaxed)
                .is_ok()
        };
        owned.then_some(slot)
    }

    /// Sends a batch of `(key, message)` pairs while amortizing the thread's Dekker reader fence
    /// and coalescing consecutive identical-key runs into 32-item single-lock ring commits.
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
        let Some(slot) = self.try_claim_batch_slot() else {
            for (key, data) in items {
                if matches!(self.try_send(key, data), Ok(Some(_))) {
                    sent += 1;
                }
            }
            return sent;
        };
        let mut iter: I::IntoIter = items.into_iter();
        let Some((mut cur_key, mut cur_data)) = iter.next() else {
            return 0;
        };
        let map: &BroadcastMapStorage<T> = self.get();
        let tid: u64 = current_thread_token();
        let mut guard: BroadcastBatchGuard<'_> = BroadcastBatchGuard::enter(&slot.active);
        let (mut hash, mut shard): (u64, &BroadcastShard<T>) = map.hash_and_shard(cur_key.as_ref());
        loop {
            let key_ref: &str = cur_key.as_ref();
            if shard.writer_flag.load(Ordering::Relaxed) == 0 {
                let storage: &ShardStorage<T> = unsafe { &*shard.storage.get() };
                if let Some(sender) = storage.get_by_hash(hash, key_ref) {
                    match iter.next() {
                        None => {
                            sent += usize::from(sender.send_with_tid(cur_data, tid).is_ok());
                            break;
                        }
                        Some((next_key, next_data)) => {
                            let (next_hash, next_shard): (u64, &BroadcastShard<T>) =
                                map.hash_and_shard(next_key.as_ref());
                            unsafe {
                                prefetch_l1(next_shard as *const BroadcastShard<T>);
                            }
                            if !fast_bytes_eq(key_ref.as_bytes(), next_key.as_ref().as_bytes()) {
                                sent += usize::from(sender.send_with_tid(cur_data, tid).is_ok());
                                cur_key = next_key;
                                cur_data = next_data;
                                hash = next_hash;
                                shard = next_shard;
                                continue;
                            }
                            let mut chunk: StackChunk<T> = StackChunk::new();
                            let mut pending_next: Option<(K, T)> = None;
                            if sender.has_receivers() {
                                unsafe {
                                    chunk.push_unchecked(cur_data);
                                    chunk.push_unchecked(next_data);
                                }
                                sent += 2;
                                for (run_key, run_data) in iter.by_ref() {
                                    if !fast_bytes_eq(
                                        key_ref.as_bytes(),
                                        run_key.as_ref().as_bytes(),
                                    ) {
                                        pending_next = Some((run_key, run_data));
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
                                    if !fast_bytes_eq(
                                        key_ref.as_bytes(),
                                        run_key.as_ref().as_bytes(),
                                    ) {
                                        pending_next = Some((run_key, run_data));
                                        break;
                                    }
                                }
                            }
                            match pending_next {
                                Some((nk, nd)) => {
                                    let (nh, ns): (u64, &BroadcastShard<T>) =
                                        map.hash_and_shard(nk.as_ref());
                                    cur_key = nk;
                                    cur_data = nd;
                                    hash = nh;
                                    shard = ns;
                                    continue;
                                }
                                None => break,
                            }
                        }
                    }
                }
            } else {
                guard.pause();
                sent += usize::from(matches!(self.try_send(key_ref, cur_data), Ok(Some(_))));
                guard.resume();
            }
            match iter.next() {
                Some((nk, nd)) => {
                    let (nh, ns): (u64, &BroadcastShard<T>) = map.hash_and_shard(nk.as_ref());
                    cur_key = nk;
                    cur_data = nd;
                    hash = nh;
                    shard = ns;
                }
                None => break,
            }
        }
        sent
    }

    /// Sends a slice of `(key, message)` pairs with amortized reader fencing, 4-ahead shard prefetching,
    /// and consecutive identical-key run coalescing.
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
        let slot_opt: Option<&ReaderSlot> = if len >= BATCH_PREFETCH_MIN_LEN {
            self.try_claim_batch_slot()
        } else {
            None
        };
        let Some(slot) = slot_opt else {
            return self
                .try_send_batch(items.iter().map(|(k, v): &(K, T)| (k.as_ref(), v.clone())));
        };
        let map: &BroadcastMapStorage<T> = self.get();
        let mut guard: BroadcastBatchGuard<'_> = BroadcastBatchGuard::enter(&slot.active);
        let mut pipe: [(u64, *const BroadcastShard<T>); BATCH_SHARD_PREFETCH] =
            [(0u64, ptr::null()); BATCH_SHARD_PREFETCH];
        let mut w: usize = 0;
        while w < BATCH_SHARD_PREFETCH {
            let (h, s): (u64, &BroadcastShard<T>) =
                map.hash_and_shard(unsafe { items.get_unchecked(w) }.0.as_ref());
            let s_ptr: *const BroadcastShard<T> = s as *const BroadcastShard<T>;
            pipe[w] = (h, s_ptr);
            unsafe {
                prefetch_l1(s_ptr);
            }
            w += 1;
        }
        let mut sent: usize = 0;
        let mut i: usize = 0;
        while i < len {
            let p_idx: usize = i & (BATCH_SHARD_PREFETCH - 1);
            let (hash, shard_ptr): (u64, *const BroadcastShard<T>) = pipe[p_idx];
            let (key, data): &(K, T) = unsafe { items.get_unchecked(i) };
            let key_ref: &str = key.as_ref();
            let shard: &BroadcastShard<T> = unsafe { &*shard_ptr };
            if i + 1 < len
                && fast_bytes_eq(
                    key_ref.as_bytes(),
                    unsafe { items.get_unchecked(i + 1) }.0.as_ref().as_bytes(),
                )
                && shard.writer_flag.load(Ordering::Relaxed) == 0
            {
                let storage: &ShardStorage<T> = unsafe { &*shard.storage.get() };
                let mut run_end: usize = i + 2;
                while run_end < len
                    && fast_bytes_eq(
                        key_ref.as_bytes(),
                        unsafe { items.get_unchecked(run_end) }
                            .0
                            .as_ref()
                            .as_bytes(),
                    )
                {
                    run_end += 1;
                }
                if let Some(sender) = storage.get_by_hash(hash, key_ref)
                    && sender.has_receivers()
                {
                    let mut chunk: StackChunk<T> = StackChunk::new();
                    let mut j: usize = i;
                    while j < run_end {
                        unsafe {
                            chunk.push_unchecked(items.get_unchecked(j).1.clone());
                        }
                        sent += 1;
                        if chunk.len == SEND_BATCH_CHUNK {
                            sender.commit_staged_chunk(&mut chunk);
                        }
                        j += 1;
                    }
                    if chunk.len > 0 {
                        sender.commit_staged_chunk(&mut chunk);
                    }
                }
                i = run_end;
                let refill: usize = BATCH_SHARD_PREFETCH.min(len - i);
                let mut r: usize = 0;
                while r < refill {
                    let (rh, rs): (u64, &BroadcastShard<T>) =
                        map.hash_and_shard(unsafe { items.get_unchecked(i + r) }.0.as_ref());
                    let rs_ptr: *const BroadcastShard<T> = rs as *const BroadcastShard<T>;
                    pipe[(i + r) & (BATCH_SHARD_PREFETCH - 1)] = (rh, rs_ptr);
                    unsafe {
                        prefetch_l1(rs_ptr);
                    }
                    r += 1;
                }
                continue;
            }
            let next_pf: usize = i + BATCH_SHARD_PREFETCH;
            if next_pf < len {
                let (pf_h, pf_s): (u64, &BroadcastShard<T>) =
                    map.hash_and_shard(unsafe { items.get_unchecked(next_pf) }.0.as_ref());
                let pf_ptr: *const BroadcastShard<T> = pf_s as *const BroadcastShard<T>;
                pipe[p_idx] = (pf_h, pf_ptr);
                unsafe {
                    prefetch_l1(pf_ptr);
                }
            }
            sent += self.eval_batch_send(shard, hash, key_ref, data.clone(), &mut guard);
            i += 1;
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
        let mut guard: BroadcastWriteGuard<'_, T> = map.write_shard(shard);
        let removed: Option<Broadcast<T>> = guard.remove_by_hash(hash, key_ref);
        if removed.is_some() {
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
        {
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

    /// Collects a snapshot of all currently registered channel keys across all shards.
    ///
    /// # Returns
    ///
    /// - `Vec<String>` - All keys present at the time of inspection.
    pub fn keys(&self) -> Vec<String> {
        let map: &BroadcastMapStorage<T> = self.get();
        let mut result: Vec<String> = Vec::with_capacity(self.len());
        for shard in map.shards.iter() {
            let guard: BroadcastReadGuard<'_, T> = map.read_shard(shard);
            guard.push_keys(&mut result);
        }
        result
    }

    /// Removes all channels across all shards.
    pub fn clear(&self) {
        if self.is_empty() {
            return;
        }
        let map: &BroadcastMapStorage<T> = self.get();
        for shard in map.shards.iter() {
            if shard.count.load(Ordering::Relaxed) == 0 {
                continue;
            }
            let mut guard: BroadcastWriteGuard<'_, T> = map.write_shard(shard);
            let prev_len: usize = guard.len();
            *guard = ShardStorage::Empty;
            shard.count.store(0, Ordering::Relaxed);
            map.total_len.fetch_sub(prev_len, Ordering::Relaxed);
        }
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
        let mut removed: usize = 0;
        for shard in map.shards.iter() {
            let shard_len: usize = shard.count.load(Ordering::Relaxed);
            if shard_len == 0 {
                continue;
            }
            if shard_len > 1 {
                let read_guard: BroadcastReadGuard<'_, T> = map.read_shard(shard);
                if !read_guard.has_empty_in_many() {
                    continue;
                }
            }
            let mut guard: BroadcastWriteGuard<'_, T> = map.write_shard(shard);
            let evicted: usize = guard.prune_empty();
            if evicted > 0 {
                shard.count.store(guard.len(), Ordering::Relaxed);
                map.total_len.fetch_sub(evicted, Ordering::Relaxed);
                removed += evicted;
            }
        }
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

#[cfg(test)]
#[path = "../../tests/batch_writer_contention/mod.rs"]
mod tests;
