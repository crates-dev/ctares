use super::*;

/// 8-byte folded WyHash implementation for [`FastHasher`].
impl Hasher for FastHasher {
    /// Returns the accumulated 64-bit hash digest.
    ///
    /// # Returns
    ///
    /// - `u64` - Finalized hash value.
    #[inline(always)]
    fn finish(&self) -> u64 {
        let Self { state } = self;
        *state
    }

    /// Incorporates a single byte (`0xff` delimiter from `str::hash`) at zero multiply cost.
    ///
    /// # Arguments
    ///
    /// - `u8` - Trailing delimiter byte.
    #[inline(always)]
    fn write_u8(&mut self, i: u8) {
        let Self { state } = self;
        *state ^= u64::from(i);
    }

    /// Mixes a byte slice into the WyHash state in 8-byte unaligned loads.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Input bytes to hash.
    #[inline(always)]
    fn write(&mut self, bytes: &[u8]) {
        let Self { state } = self;
        let len: usize = bytes.len();
        let ptr: *const u8 = bytes.as_ptr();
        let (a, b): (u64, u64) = if len >= 8 {
            let mut st: u64 = *state;
            let mut off: usize = 0;
            while off + 16 < len {
                let w0: u64 = u64::from_le(unsafe { ptr.add(off).cast::<u64>().read_unaligned() });
                let w1: u64 =
                    u64::from_le(unsafe { ptr.add(off + 8).cast::<u64>().read_unaligned() });
                let p: u128 =
                    ((w0 ^ 0xe703_7ed1_a0b4_28db) as u128).wrapping_mul((w1 ^ st) as u128);
                st = (p as u64) ^ ((p >> 64) as u64);
                off += 16;
            }
            *state = st;
            let lo: u64 = u64::from_le(unsafe {
                ptr.add(len.saturating_sub(16))
                    .cast::<u64>()
                    .read_unaligned()
            });
            let hi: u64 = u64::from_le(unsafe { ptr.add(len - 8).cast::<u64>().read_unaligned() });
            (lo, hi)
        } else if len >= 4 {
            let lo: u64 = u32::from_le(unsafe { ptr.cast::<u32>().read_unaligned() }) as u64;
            let hi: u64 =
                u32::from_le(unsafe { ptr.add(len - 4).cast::<u32>().read_unaligned() }) as u64;
            (lo, hi)
        } else if len > 0 {
            let v: u64 = ((bytes[0] as u64) << 16)
                | ((bytes[len >> 1] as u64) << 8)
                | (bytes[len - 1] as u64);
            (v, 0)
        } else {
            (0, 0)
        };
        let prod: u128 = ((a ^ 0xa076_1d64_78bd_642f ^ (len as u64)) as u128)
            .wrapping_mul((b ^ *state ^ 0x8ebc_6af0_9c88_c6e3) as u128);
        *state = (prod as u64) ^ ((prod >> 64) as u64);
    }
}

/// Constructs [`FastHasher`] instances for [`HashSet`] exact-literal lookups.
impl BuildHasher for FastBuildHasher {
    type Hasher = FastHasher;

    /// Returns a fresh [`FastHasher`] initialized to `FNV_OFFSET_BASIS`.
    ///
    /// # Returns
    ///
    /// - `Self::Hasher` - Initialized hasher.
    #[inline(always)]
    fn build_hasher(&self) -> Self::Hasher {
        FastHasher {
            state: FNV_OFFSET_BASIS,
        }
    }
}

/// Default empty construction for [`GlobSet`].
impl Default for GlobSet {
    /// Creates an empty [`GlobSet`].
    ///
    /// # Returns
    ///
    /// - `Self` - Empty glob set.
    #[inline(always)]
    fn default() -> Self {
        Self::new()
    }
}

/// O(1) static directory-prefix dispatch operations for [`DirPrefixIndex`].
impl DirPrefixIndex {
    /// Creates an empty [`DirPrefixIndex`].
    ///
    /// # Returns
    ///
    /// - `Self` - Empty directory-prefix index.
    #[inline]
    pub(crate) fn new() -> Self {
        Self {
            keys: Vec::new(),
            table: Vec::new(),
            first_bits: [0u64; 4],
            second_bits: [0u64; 4],
            all_last2_bits: [0u64; 4],
            all_last_mask: 0,
            all_penult_mask: 0,
            key_count: 0,
            min_key_len: usize::MAX,
            max_key_len: 0,
            branches: Vec::new(),
        }
    }

    /// Computes an 8-bit hash index (`0..256`) for a 2-byte trailing suffix pair `(penult, last)`.
    ///
    /// # Arguments
    ///
    /// - `u8` - Penultimate byte.
    /// - `u8` - Last byte.
    ///
    /// # Returns
    ///
    /// - `usize` - Bit index in `0..256`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn last2_bit_index(penult: u8, last: u8) -> usize {
        let pair: u32 = u32::from(penult) | (u32::from(last) << 8);
        (pair.wrapping_mul(0x9E37_79B1) >> 24) as usize
    }

    /// Extracts an inline fast-branch descriptor `(fast_kind, inline_suf, suf_len)` when `branch` matches `key_slice` directly.
    ///
    /// # Arguments
    ///
    /// - `&CompiledBranch` - Compiled branch to inspect.
    /// - `usize` - Length of the directory-prefix key indexing this branch.
    ///
    /// # Returns
    ///
    /// - `(u8, [u8; 8], u8)` - `(fast_kind, inline_suf, suf_len)` with `fast_kind == 0` when fallback is required.
    #[inline]
    fn extract_inline_fast(branch: &CompiledBranch, key_len: usize) -> (u8, [u8; 8], u8) {
        let mut suf_buf: [u8; 8] = [0u8; 8];
        match branch {
            CompiledBranch::Prefix(pre) if pre.len() == key_len => (1, suf_buf, 0),
            CompiledBranch::StarPrefix(pre) if pre.len() == key_len => (2, suf_buf, 0),
            CompiledBranch::PrefixStarSuffix { prefix, suffix }
                if prefix.len() == key_len && suffix.len() <= 8 =>
            {
                let sb: &[u8] = suffix.as_bytes();
                suf_buf[..sb.len()].copy_from_slice(sb);
                (3, suf_buf, sb.len() as u8)
            }
            CompiledBranch::PrefixDoubleStarSuffix { prefix, suffix }
                if prefix.len() == key_len && suffix.len() <= 8 =>
            {
                let sb: &[u8] = suffix.as_bytes();
                suf_buf[..sb.len()].copy_from_slice(sb);
                (4, suf_buf, sb.len() as u8)
            }
            CompiledBranch::PrefixDoubleStarSlashStarSuffix { prefix, suffix }
                if prefix.len() == key_len && suffix.len() <= 8 =>
            {
                let sb: &[u8] = suffix.as_bytes();
                suf_buf[..sb.len()].copy_from_slice(sb);
                (5, suf_buf, sb.len() as u8)
            }
            _ => (0, suf_buf, 0),
        }
    }

    /// Returns whether no directory-prefix branches are indexed.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when empty.
    #[inline(always)]
    pub(crate) fn is_empty(&self) -> bool {
        let Self { table, .. } = self;
        table.is_empty()
    }

    /// Rehashes all directory-prefix slots into a larger power-of-two open-addressed table.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Contiguous directory-prefix key byte arena.
    /// - `&mut Vec<DirPrefixSlot>` - Target open-addressed slot vector to replace.
    /// - `usize` - New power-of-two capacity.
    #[cold]
    fn rehash(keys: &[u8], table: &mut Vec<DirPrefixSlot>, new_cap: usize) {
        let empty_slot: DirPrefixSlot = DirPrefixSlot {
            inline_key: [0u8; 16],
            inline_suf: [0u8; 8],
            key_start: u32::MAX,
            key_len: 0,
            head: u32::MAX,
            tail: u32::MAX,
            last_mask: 0,
            penult_mask: 0,
            fast_kind: 0,
            suf_len: 0,
        };
        let mut next: Vec<DirPrefixSlot> = vec![empty_slot; new_cap];
        let mask: usize = new_cap - 1;
        for &slot in table.iter() {
            if slot.key_start == u32::MAX {
                continue;
            }
            let ks: usize = slot.key_start as usize;
            let kl: usize = slot.key_len as usize;
            let mut idx: usize = (GlobSet::hash_prefix_bytes(&keys[ks..ks + kl]) as usize) & mask;
            while next[idx].key_start != u32::MAX {
                idx = (idx + 1) & mask;
            }
            next[idx] = slot;
        }
        *table = next;
    }

    /// Attempts to insert a case-sensitive branch into `dir1` or `dir2` without cloning its prefix key.
    ///
    /// # Arguments
    ///
    /// - `&mut Self` - 1-segment directory prefix index (`dir1`).
    /// - `&mut Self` - 2-segment directory prefix index (`dir2`).
    /// - `&mut [u64; 4]` - Union 2-byte trailing suffix-pair hash filter to update on insertion.
    /// - `(CompiledBranch, bool, usize)` - `(branch, path_aware, pat_idx)` entry.
    ///
    /// # Returns
    ///
    /// - `Option<(CompiledBranch, bool, usize)>` - `None` when indexed in a directory table, or `Some(item)` when no directory prefix applies.
    pub(crate) fn try_insert_dir_branch(
        dir1: &mut Self,
        dir2: &mut Self,
        dir_exact_last2: &mut [u64; 4],
        item: (CompiledBranch, bool, usize),
    ) -> Option<(CompiledBranch, bool, usize)> {
        let (branch, path_aware, pat_idx): (CompiledBranch, bool, usize) = item;
        let Some((key_slice, is_two_seg)) = branch_dir_prefix_depth(&branch) else {
            return Some((branch, path_aware, pat_idx));
        };
        let target: &mut Self = if is_two_seg { dir2 } else { dir1 };
        let Self {
            keys,
            table,
            first_bits,
            second_bits,
            all_last2_bits,
            all_last_mask,
            all_penult_mask,
            key_count,
            min_key_len,
            max_key_len,
            branches,
        } = target;
        let (_, _, req_penult, req_last, _, _): (
            Option<u8>,
            Option<u8>,
            Option<u8>,
            Option<u8>,
            bool,
            bool,
        ) = branch_anchor_profile(&branch);
        let b_last: u64 = match req_last {
            Some(byte) => 1u64 << (byte & 63),
            None => u64::MAX,
        };
        let b_penult: u64 = match req_penult {
            Some(byte) => 1u64 << (byte & 63),
            None => u64::MAX,
        };
        *all_last_mask |= b_last;
        *all_penult_mask |= b_penult;
        if let (Some(p), Some(l)) = (req_penult, req_last) {
            let h: usize = Self::last2_bit_index(p, l);
            all_last2_bits[h >> 6] |= 1u64 << (h & 63);
        } else {
            *all_last2_bits = [u64::MAX; 4];
        }
        dir_exact_last2[0] |= all_last2_bits[0];
        dir_exact_last2[1] |= all_last2_bits[1];
        dir_exact_last2[2] |= all_last2_bits[2];
        dir_exact_last2[3] |= all_last2_bits[3];
        let key_len: usize = key_slice.len();
        let (fast_kind, inline_suf, suf_len): (u8, [u8; 8], u8) =
            Self::extract_inline_fast(&branch, key_len);
        let b0: usize = key_slice[0] as usize;
        first_bits[b0 >> 6] |= 1u64 << (b0 & 63);
        let b1: usize = key_slice[1] as usize;
        second_bits[b1 >> 6] |= 1u64 << (b1 & 63);
        let key_hash: u64 = GlobSet::hash_prefix_bytes(key_slice);
        if table.is_empty() {
            Self::rehash(keys, table, 16);
        } else if (*key_count + 1) * 2 > table.len() {
            Self::rehash(keys, table, table.len() * 2);
        }
        let branch_idx: u32 = branches.len() as u32;
        let mask: usize = table.len() - 1;
        let mut slot_idx: usize = (key_hash as usize) & mask;
        loop {
            let slot: DirPrefixSlot = table[slot_idx];
            if slot.key_start == u32::MAX {
                let key_start: u32 = keys.len() as u32;
                keys.extend_from_slice(key_slice);
                let mut inline_key: [u8; 16] = [0u8; 16];
                if key_len <= 16 {
                    inline_key[..key_len].copy_from_slice(key_slice);
                }
                table[slot_idx] = DirPrefixSlot {
                    inline_key,
                    inline_suf,
                    key_start,
                    key_len: key_len as u32,
                    head: branch_idx,
                    tail: branch_idx,
                    last_mask: b_last,
                    penult_mask: b_penult,
                    fast_kind,
                    suf_len,
                };
                *key_count += 1;
                if key_len < *min_key_len {
                    *min_key_len = key_len;
                }
                if key_len > *max_key_len {
                    *max_key_len = key_len;
                }
                branches.push((branch, path_aware, pat_idx, u32::MAX));
                return None;
            }
            if (slot.key_len as usize) == key_len {
                let ks: usize = slot.key_start as usize;
                if &keys[ks..ks + key_len] == key_slice {
                    branches[slot.tail as usize].3 = branch_idx;
                    table[slot_idx].tail = branch_idx;
                    table[slot_idx].last_mask |= b_last;
                    table[slot_idx].penult_mask |= b_penult;
                    table[slot_idx].fast_kind = 0;
                    branches.push((branch, path_aware, pat_idx, u32::MAX));
                    return None;
                }
            }
            slot_idx = (slot_idx + 1) & mask;
        }
    }

    /// Probes the open-addressed table for `bytes`'s 1-segment or 2-segment prefix using a precomputed `last2` hash index.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Candidate UTF-8 bytes (`len >= 2`).
    /// - `bool` - When `true`, extracts a 2-segment `"seg1/seg2/"` key; otherwise 1-segment `"seg1/"`.
    /// - `usize` - Precomputed 8-bit `last2_bit_index` (`0..256`).
    ///
    /// # Returns
    ///
    /// - `Option<(&DirPrefixSlot, usize)>` - Matching slot and prefix key length if found and compatible.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn lookup_slot_with_h2(
        &self,
        bytes: &[u8],
        two_seg: bool,
        h2: usize,
    ) -> Option<(&DirPrefixSlot, usize)> {
        let Self {
            keys,
            table,
            first_bits,
            second_bits,
            all_last2_bits,
            min_key_len,
            max_key_len,
            ..
        } = self;
        let len: usize = bytes.len();
        let min_kl: usize = *min_key_len;
        if len < min_kl {
            return None;
        }
        if ((unsafe { *all_last2_bits.get_unchecked(h2 >> 6) } >> (h2 & 63)) & 1) == 0 {
            return None;
        }
        let ptr: *const u8 = bytes.as_ptr();
        let b0: usize = unsafe { *ptr } as usize;
        let b1: usize = unsafe { *ptr.add(1) } as usize;
        if (((first_bits[b0 >> 6] >> (b0 & 63)) & (second_bits[b1 >> 6] >> (b1 & 63))) & 1) == 0 {
            return None;
        }
        let max_kl: usize = *max_key_len;
        let key_len: usize = if min_kl == max_kl {
            if unsafe { *ptr.add(min_kl - 1) } != PATH_SEP_BYTE {
                return None;
            }
            min_kl
        } else {
            let scan_end: usize = len.min(max_kl);
            let rel1: usize = find_slash(unsafe { bytes.get_unchecked(1..scan_end) })?;
            let seg1_end: usize = rel1 + 2;
            let found_len: usize = if two_seg {
                if seg1_end >= scan_end {
                    return None;
                }
                let rel2: usize = find_slash(unsafe { bytes.get_unchecked(seg1_end..scan_end) })?;
                if rel2 == 0 {
                    return None;
                }
                seg1_end + rel2 + 1
            } else {
                seg1_end
            };
            if found_len < min_kl {
                return None;
            }
            found_len
        };
        let key: &[u8] = unsafe { bytes.get_unchecked(..key_len) };
        let mask: usize = table.len() - 1;
        let mut slot_idx: usize = (GlobSet::hash_prefix_bytes(key) as usize) & mask;
        loop {
            let slot: &DirPrefixSlot = unsafe { table.get_unchecked(slot_idx) };
            if slot.key_start == u32::MAX {
                return None;
            }
            if (slot.key_len as usize) == key_len {
                let key_eq: bool = if key_len <= 16 {
                    bytes_eq_fast(unsafe { slot.inline_key.get_unchecked(..key_len) }, key)
                } else {
                    let ks: usize = slot.key_start as usize;
                    bytes_eq_fast(unsafe { keys.get_unchecked(ks..ks + key_len) }, key)
                };
                if key_eq {
                    if slot.fast_kind == 0 {
                        let last_b: u8 = unsafe { *ptr.add(len - 1) };
                        let penult_b: u8 = unsafe { *ptr.add(len - 2) };
                        if (((slot.last_mask >> (last_b & 63))
                            & (slot.penult_mask >> (penult_b & 63)))
                            & 1)
                            == 0
                        {
                            return None;
                        }
                    }
                    return Some((slot, key_len));
                }
            }
            slot_idx = (slot_idx + 1) & mask;
        }
    }

    /// Evaluates a single-branch inline fast-match slot (`slot.fast_kind != 0`) without touching `self.branches`.
    ///
    /// # Arguments
    ///
    /// - `&DirPrefixSlot` - Matched slot with `fast_kind != 0`.
    /// - `usize` - Byte length of the matched directory prefix key.
    /// - `&[u8]` - Candidate UTF-8 bytes.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` iff the inline branch matches `bytes`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn match_slot_fast(slot: &DirPrefixSlot, key_len: usize, bytes: &[u8]) -> bool {
        let len: usize = bytes.len();
        let fk: u8 = slot.fast_kind;
        if fk <= 2 {
            return fk == 1 || !contains_slash(unsafe { bytes.get_unchecked(key_len..) });
        }
        let slen: usize = slot.suf_len as usize;
        let min_req: usize = key_len + slen + usize::from(fk == 5);
        if len < min_req {
            return false;
        }
        let suf_ok: bool = if len >= 8 {
            let tail_w: u64 =
                u64::from_le(unsafe { read_unaligned(bytes.as_ptr().add(len - 8).cast::<u64>()) });
            let want_w: u64 = u64::from_le_bytes(slot.inline_suf);
            (tail_w >> ((8 - slen) << 3)) == want_w
        } else {
            bytes_eq_fast(unsafe { bytes.get_unchecked(len - slen..) }, unsafe {
                slot.inline_suf.get_unchecked(..slen)
            })
        };
        if !suf_ok {
            return false;
        }
        if fk == 4 {
            return true;
        }
        let has_sl: bool = contains_slash(unsafe { bytes.get_unchecked(key_len..len - slen) });
        has_sl == (fk == 5)
    }

    /// Updates `best` with the lowest matching pattern index under `candidate`'s directory prefix using precomputed `h2`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Candidate string (`len >= 2`).
    /// - `bool` - When `true`, looks up a 2-segment prefix; otherwise 1-segment.
    /// - `usize` - Precomputed 8-bit `last2_bit_index` (`0..256`).
    /// - `&mut Option<usize>` - Running minimum pattern index updated in place if beaten.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn first_match_with_h2(
        &self,
        candidate: &str,
        two_seg: bool,
        h2: usize,
        best: &mut Option<usize>,
    ) {
        let bytes: &[u8] = candidate.as_bytes();
        let Some((slot, key_len)) = self.lookup_slot_with_h2(bytes, two_seg, h2) else {
            return;
        };
        let Self { branches, .. } = self;
        if slot.fast_kind != 0 {
            let pat_idx: usize = unsafe { branches.get_unchecked(slot.head as usize) }.2;
            if best.is_some_and(|cur: usize| pat_idx >= cur) {
                return;
            }
            if Self::match_slot_fast(slot, key_len, bytes) {
                *best = Some(pat_idx);
            }
            return;
        }
        let mut dir_idx: u32 = slot.head;
        while dir_idx != u32::MAX {
            let (branch, path_aware, pat_idx, next): &(CompiledBranch, bool, usize, u32) =
                unsafe { branches.get_unchecked(dir_idx as usize) };
            if best.is_some_and(|cur: usize| *pat_idx >= cur) {
                break;
            }
            if match_branch(branch, candidate, *path_aware) {
                *best = Some(*pat_idx);
                break;
            }
            dir_idx = *next;
        }
    }

    /// Appends all matching pattern indices under `candidate`'s directory prefix into `matched` using precomputed `h2`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Candidate string (`len >= 2`).
    /// - `bool` - When `true`, looks up a 2-segment prefix; otherwise 1-segment.
    /// - `usize` - Precomputed 8-bit `last2_bit_index` (`0..256`).
    /// - `&mut Vec<usize>` - Output vector receiving ascending matching pattern indices.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when at least one pattern index was pushed.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn matches_with_h2(
        &self,
        candidate: &str,
        two_seg: bool,
        h2: usize,
        matched: &mut Vec<usize>,
    ) -> bool {
        let bytes: &[u8] = candidate.as_bytes();
        let Some((slot, key_len)) = self.lookup_slot_with_h2(bytes, two_seg, h2) else {
            return false;
        };
        let Self { branches, .. } = self;
        if slot.fast_kind != 0 {
            if Self::match_slot_fast(slot, key_len, bytes) {
                let pat_idx: usize = unsafe { branches.get_unchecked(slot.head as usize) }.2;
                if matched.last() != Some(&pat_idx) {
                    matched.push(pat_idx);
                }
                return true;
            }
            return false;
        }
        let mut any: bool = false;
        let mut dir_idx: u32 = slot.head;
        while dir_idx != u32::MAX {
            let (branch, path_aware, pat_idx, next): &(CompiledBranch, bool, usize, u32) =
                unsafe { branches.get_unchecked(dir_idx as usize) };
            if matched.last() != Some(pat_idx) && match_branch(branch, candidate, *path_aware) {
                matched.push(*pat_idx);
                any = true;
            }
            dir_idx = *next;
        }
        any
    }

    /// Tests whether any branch indexed under `candidate`'s directory prefix matches using a precomputed `last2` hash index.
    ///
    /// # Arguments
    ///
    /// - `&str` - Candidate string (`len >= 2`).
    /// - `bool` - When `true`, looks up a 2-segment prefix; otherwise 1-segment.
    /// - `usize` - Precomputed 8-bit `last2_bit_index` (`0..256`).
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when any indexed branch matches.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn is_match_with_h2(&self, candidate: &str, two_seg: bool, h2: usize) -> bool {
        let bytes: &[u8] = candidate.as_bytes();
        let Some((slot, key_len)) = self.lookup_slot_with_h2(bytes, two_seg, h2) else {
            return false;
        };
        if slot.fast_kind != 0 {
            return Self::match_slot_fast(slot, key_len, bytes);
        }
        let Self { branches, .. } = self;
        let mut idx: u32 = slot.head;
        while idx != u32::MAX {
            let (branch, path_aware, _, next): &(CompiledBranch, bool, usize, u32) =
                unsafe { branches.get_unchecked(idx as usize) };
            if match_branch(branch, candidate, *path_aware) {
                return true;
            }
            idx = *next;
        }
        false
    }
}

/// Hoisted 8-bucket folded 3-byte SIMD Teddy prefilter operations for [`HoistedTeddy8`].
impl<'a> HoistedTeddy8<'a> {
    /// Loads the 6 folded Teddy nibble mask tables into SIMD registers once for batch reuse.
    ///
    /// # Arguments
    ///
    /// - `(&'a [u8; 16], &'a [u8; 16])` - `(lo0, hi0)` nibble tables for byte 0.
    /// - `(&'a [u8; 16], &'a [u8; 16])` - `(lo1, hi1)` nibble tables for byte 1.
    /// - `(&'a [u8; 16], &'a [u8; 16])` - `(lo2, hi2)` nibble tables for byte 2.
    ///
    /// # Returns
    ///
    /// - `Self` - Register-hoisted 8-bucket Teddy scanner.
    #[inline(always)]
    pub(crate) fn load(
        m0: (&'a [u8; 16], &'a [u8; 16]),
        m1: (&'a [u8; 16], &'a [u8; 16]),
        m2: (&'a [u8; 16], &'a [u8; 16]),
    ) -> Self {
        let (lo0, hi0): (&'a [u8; 16], &'a [u8; 16]) = m0;
        let (lo1, hi1): (&'a [u8; 16], &'a [u8; 16]) = m1;
        let (lo2, hi2): (&'a [u8; 16], &'a [u8; 16]) = m2;
        Self {
            lo0,
            hi0,
            lo1,
            hi1,
            lo2,
            hi2,
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            vlo0: unsafe { vld1q_u8(lo0.as_ptr()) },
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            vhi0: unsafe { vld1q_u8(hi0.as_ptr()) },
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            vlo1: unsafe { vld1q_u8(lo1.as_ptr()) },
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            vhi1: unsafe { vld1q_u8(hi1.as_ptr()) },
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            vlo2: unsafe { vld1q_u8(lo2.as_ptr()) },
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            vhi2: unsafe { vld1q_u8(hi2.as_ptr()) },
            #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
            vlo0_256: unsafe {
                _mm256_broadcastsi128_si256(_mm_loadu_si128(lo0.as_ptr().cast::<__m128i>()))
            },
            #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
            vhi0_256: unsafe {
                _mm256_broadcastsi128_si256(_mm_loadu_si128(hi0.as_ptr().cast::<__m128i>()))
            },
            #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
            vlo1_256: unsafe {
                _mm256_broadcastsi128_si256(_mm_loadu_si128(lo1.as_ptr().cast::<__m128i>()))
            },
            #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
            vhi1_256: unsafe {
                _mm256_broadcastsi128_si256(_mm_loadu_si128(hi1.as_ptr().cast::<__m128i>()))
            },
            #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
            vlo2_256: unsafe {
                _mm256_broadcastsi128_si256(_mm_loadu_si128(lo2.as_ptr().cast::<__m128i>()))
            },
            #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
            vhi2_256: unsafe {
                _mm256_broadcastsi128_si256(_mm_loadu_si128(hi2.as_ptr().cast::<__m128i>()))
            },
            #[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
            vlo0_128: unsafe { _mm_loadu_si128(lo0.as_ptr().cast::<__m128i>()) },
            #[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
            vhi0_128: unsafe { _mm_loadu_si128(hi0.as_ptr().cast::<__m128i>()) },
            #[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
            vlo1_128: unsafe { _mm_loadu_si128(lo1.as_ptr().cast::<__m128i>()) },
            #[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
            vhi1_128: unsafe { _mm_loadu_si128(hi1.as_ptr().cast::<__m128i>()) },
            #[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
            vlo2_128: unsafe { _mm_loadu_si128(lo2.as_ptr().cast::<__m128i>()) },
            #[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
            vhi2_128: unsafe { _mm_loadu_si128(hi2.as_ptr().cast::<__m128i>()) },
        }
    }

    /// Evaluates one 3-byte triple `(ptr[off], ptr[off+1], ptr[off+2])` against the scalar nibble tables.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Candidate byte pointer.
    /// - `usize` - Starting triple offset (`off + 2 < len`).
    ///
    /// # Returns
    ///
    /// - `u8` - 8-bit bucket mask hit at `off`.
    #[inline(always)]
    unsafe fn scan_scalar_triple(&self, ptr: *const u8, off: usize) -> u8 {
        let Self {
            lo0,
            hi0,
            lo1,
            hi1,
            lo2,
            hi2,
            ..
        } = self;
        let b0: usize = unsafe { *ptr.add(off) } as usize;
        let b1: usize = unsafe { *ptr.add(off + 1) } as usize;
        let b2: usize = unsafe { *ptr.add(off + 2) } as usize;
        (lo0[b0 & 0x0F] & hi0[b0 >> 4])
            & (lo1[b1 & 0x0F] & hi1[b1 >> 4])
            & (lo2[b2 & 0x0F] & hi2[b2 >> 4])
    }

    /// Scans `bytes` using 1-load-per-chunk `vextq_u8`/`alignr` SIMD Teddy with hoisted tables.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Candidate byte slice (`bytes.len() >= 3`).
    ///
    /// # Returns
    ///
    /// - `u8` - 8-bit mask of folded Teddy buckets hit anywhere in `bytes`.
    #[inline(always)]
    pub(crate) fn scan(&self, bytes: &[u8]) -> u8 {
        let len: usize = bytes.len();
        if len < 3 {
            return 0;
        }
        let ptr: *const u8 = bytes.as_ptr();
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        if len >= 16 {
            let Self {
                vlo0,
                vhi0,
                vlo1,
                vhi1,
                vlo2,
                vhi2,
                ..
            } = self;
            unsafe {
                let m0f: uint8x16_t = vdupq_n_u8(0x0F);
                let zero: uint8x16_t = vdupq_n_u8(0);
                let mut prev0: uint8x16_t = zero;
                let mut prev1: uint8x16_t = zero;
                let mut acc: uint8x16_t = zero;
                let mut i: usize = 0;
                while i + 16 <= len {
                    let v: uint8x16_t = vld1q_u8(ptr.add(i));
                    let nlo: uint8x16_t = vandq_u8(v, m0f);
                    let nhi: uint8x16_t = vshrq_n_u8(v, 4);
                    let r0: uint8x16_t = vandq_u8(vqtbl1q_u8(*vlo0, nlo), vqtbl1q_u8(*vhi0, nhi));
                    let r1: uint8x16_t = vandq_u8(vqtbl1q_u8(*vlo1, nlo), vqtbl1q_u8(*vhi1, nhi));
                    let r2: uint8x16_t = vandq_u8(vqtbl1q_u8(*vlo2, nlo), vqtbl1q_u8(*vhi2, nhi));
                    let s0: uint8x16_t = vextq_u8::<14>(prev0, r0);
                    let s1: uint8x16_t = vextq_u8::<15>(prev1, r1);
                    acc = vorrq_u8(acc, vandq_u8(vandq_u8(s0, s1), r2));
                    prev0 = r0;
                    prev1 = r1;
                    i += 16;
                }
                let mut extra_hit: u8 = 0;
                if i < len {
                    let tail: usize = len - 16;
                    if tail > i - 2 {
                        extra_hit = self.scan_scalar_triple(ptr, i - 2);
                    }
                    let v: uint8x16_t = vld1q_u8(ptr.add(tail));
                    let nlo: uint8x16_t = vandq_u8(v, m0f);
                    let nhi: uint8x16_t = vshrq_n_u8(v, 4);
                    let r0: uint8x16_t = vandq_u8(vqtbl1q_u8(*vlo0, nlo), vqtbl1q_u8(*vhi0, nhi));
                    let r1: uint8x16_t = vandq_u8(vqtbl1q_u8(*vlo1, nlo), vqtbl1q_u8(*vhi1, nhi));
                    let r2: uint8x16_t = vandq_u8(vqtbl1q_u8(*vlo2, nlo), vqtbl1q_u8(*vhi2, nhi));
                    let s0: uint8x16_t = vextq_u8::<14>(zero, r0);
                    let s1: uint8x16_t = vextq_u8::<15>(zero, r1);
                    acc = vorrq_u8(acc, vandq_u8(vandq_u8(s0, s1), r2));
                }
                if vmaxvq_u8(acc) == 0 {
                    return extra_hit;
                }
                let u64v: u64 = vgetq_lane_u64::<0>(vreinterpretq_u64_u8(acc))
                    | vgetq_lane_u64::<1>(vreinterpretq_u64_u8(acc));
                let u32v: u32 = (u64v as u32) | ((u64v >> 32) as u32);
                let u16v: u16 = (u32v as u16) | ((u32v >> 16) as u16);
                return extra_hit | (u16v as u8) | ((u16v >> 8) as u8);
            }
        }
        #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
        if len >= 32 {
            let Self {
                vlo0_256,
                vhi0_256,
                vlo1_256,
                vhi1_256,
                vlo2_256,
                vhi2_256,
                ..
            } = self;
            unsafe {
                let m0f: __m256i = _mm256_set1_epi8(0x0F);
                let zero: __m256i = _mm256_set1_epi8(0);
                let mut prev0: __m256i = zero;
                let mut prev1: __m256i = zero;
                let mut acc: __m256i = zero;
                let mut i: usize = 0;
                while i + 32 <= len {
                    let v: __m256i = _mm256_loadu_si256(ptr.add(i).cast::<__m256i>());
                    let nlo: __m256i = _mm256_and_si256(v, m0f);
                    let nhi: __m256i = _mm256_and_si256(_mm256_srli_epi16::<4>(v), m0f);
                    let r0: __m256i = _mm256_and_si256(
                        _mm256_shuffle_epi8(*vlo0_256, nlo),
                        _mm256_shuffle_epi8(*vhi0_256, nhi),
                    );
                    let r1: __m256i = _mm256_and_si256(
                        _mm256_shuffle_epi8(*vlo1_256, nlo),
                        _mm256_shuffle_epi8(*vhi1_256, nhi),
                    );
                    let r2: __m256i = _mm256_and_si256(
                        _mm256_shuffle_epi8(*vlo2_256, nlo),
                        _mm256_shuffle_epi8(*vhi2_256, nhi),
                    );
                    let mid0: __m256i = _mm256_permute2x128_si256::<0x21>(prev0, r0);
                    let mid1: __m256i = _mm256_permute2x128_si256::<0x21>(prev1, r1);
                    let s0: __m256i = _mm256_alignr_epi8::<14>(r0, mid0);
                    let s1: __m256i = _mm256_alignr_epi8::<15>(r1, mid1);
                    acc = _mm256_or_si256(acc, _mm256_and_si256(_mm256_and_si256(s0, s1), r2));
                    prev0 = r0;
                    prev1 = r1;
                    i += 32;
                }
                let mut extra_hit: u8 = 0;
                if i < len {
                    let tail: usize = len - 32;
                    if tail > i - 2 {
                        extra_hit = self.scan_scalar_triple(ptr, i - 2);
                    }
                    let v: __m256i = _mm256_loadu_si256(ptr.add(tail).cast::<__m256i>());
                    let nlo: __m256i = _mm256_and_si256(v, m0f);
                    let nhi: __m256i = _mm256_and_si256(_mm256_srli_epi16::<4>(v), m0f);
                    let r0: __m256i = _mm256_and_si256(
                        _mm256_shuffle_epi8(*vlo0_256, nlo),
                        _mm256_shuffle_epi8(*vhi0_256, nhi),
                    );
                    let r1: __m256i = _mm256_and_si256(
                        _mm256_shuffle_epi8(*vlo1_256, nlo),
                        _mm256_shuffle_epi8(*vhi1_256, nhi),
                    );
                    let r2: __m256i = _mm256_and_si256(
                        _mm256_shuffle_epi8(*vlo2_256, nlo),
                        _mm256_shuffle_epi8(*vhi2_256, nhi),
                    );
                    let mid0: __m256i = _mm256_permute2x128_si256::<0x21>(zero, r0);
                    let mid1: __m256i = _mm256_permute2x128_si256::<0x21>(zero, r1);
                    let s0: __m256i = _mm256_alignr_epi8::<14>(r0, mid0);
                    let s1: __m256i = _mm256_alignr_epi8::<15>(r1, mid1);
                    acc = _mm256_or_si256(acc, _mm256_and_si256(_mm256_and_si256(s0, s1), r2));
                }
                if _mm256_testz_si256(acc, acc) != 0 {
                    return extra_hit;
                }
                let mut lanes: [u8; 32] = [0u8; 32];
                _mm256_storeu_si256(lanes.as_mut_ptr().cast::<__m256i>(), acc);
                let mut hit: u8 = extra_hit;
                let mut k: usize = 0;
                while k < 32 {
                    hit |= lanes[k];
                    k += 1;
                }
                return hit;
            }
        }
        #[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
        if len >= 16 {
            let Self {
                vlo0_128,
                vhi0_128,
                vlo1_128,
                vhi1_128,
                vlo2_128,
                vhi2_128,
                ..
            } = self;
            unsafe {
                let m0f: __m128i = _mm_set1_epi8(0x0F);
                let zero: __m128i = _mm_set1_epi8(0);
                let mut prev0: __m128i = zero;
                let mut prev1: __m128i = zero;
                let mut acc: __m128i = zero;
                let mut i: usize = 0;
                while i + 16 <= len {
                    let v: __m128i = _mm_loadu_si128(ptr.add(i).cast::<__m128i>());
                    let nlo: __m128i = _mm_and_si128(v, m0f);
                    let nhi: __m128i = _mm_and_si128(_mm_srli_epi16::<4>(v), m0f);
                    let r0: __m128i = _mm_and_si128(
                        _mm_shuffle_epi8(*vlo0_128, nlo),
                        _mm_shuffle_epi8(*vhi0_128, nhi),
                    );
                    let r1: __m128i = _mm_and_si128(
                        _mm_shuffle_epi8(*vlo1_128, nlo),
                        _mm_shuffle_epi8(*vhi1_128, nhi),
                    );
                    let r2: __m128i = _mm_and_si128(
                        _mm_shuffle_epi8(*vlo2_128, nlo),
                        _mm_shuffle_epi8(*vhi2_128, nhi),
                    );
                    let s0: __m128i = _mm_alignr_epi8::<14>(r0, prev0);
                    let s1: __m128i = _mm_alignr_epi8::<15>(r1, prev1);
                    acc = _mm_or_si128(acc, _mm_and_si128(_mm_and_si128(s0, s1), r2));
                    prev0 = r0;
                    prev1 = r1;
                    i += 16;
                }
                let mut extra_hit: u8 = 0;
                if i < len {
                    let tail: usize = len - 16;
                    if tail > i - 2 {
                        extra_hit = self.scan_scalar_triple(ptr, i - 2);
                    }
                    let v: __m128i = _mm_loadu_si128(ptr.add(tail).cast::<__m128i>());
                    let nlo: __m128i = _mm_and_si128(v, m0f);
                    let nhi: __m128i = _mm_and_si128(_mm_srli_epi16::<4>(v), m0f);
                    let r0: __m128i = _mm_and_si128(
                        _mm_shuffle_epi8(*vlo0_128, nlo),
                        _mm_shuffle_epi8(*vhi0_128, nhi),
                    );
                    let r1: __m128i = _mm_and_si128(
                        _mm_shuffle_epi8(*vlo1_128, nlo),
                        _mm_shuffle_epi8(*vhi1_128, nhi),
                    );
                    let r2: __m128i = _mm_and_si128(
                        _mm_shuffle_epi8(*vlo2_128, nlo),
                        _mm_shuffle_epi8(*vhi2_128, nhi),
                    );
                    let s0: __m128i = _mm_alignr_epi8::<14>(r0, zero);
                    let s1: __m128i = _mm_alignr_epi8::<15>(r1, zero);
                    acc = _mm_or_si128(acc, _mm_and_si128(_mm_and_si128(s0, s1), r2));
                }
                let mut lanes: [u8; 16] = [0u8; 16];
                _mm_storeu_si128(lanes.as_mut_ptr().cast::<__m128i>(), acc);
                let mut hit: u8 = extra_hit;
                let mut k: usize = 0;
                while k < 16 {
                    hit |= lanes[k];
                    k += 1;
                }
                return hit;
            }
        }
        let limit: usize = len - 2;
        let mut hit_buckets: u8 = 0;
        let mut i: usize = 0;
        while i < limit {
            hit_buckets |= unsafe { self.scan_scalar_triple(ptr, i) };
            i += 1;
        }
        hit_buckets
    }
}

/// Construction and lookup operations for [`GlobSet`].
impl GlobSet {
    /// Creates an empty [`GlobSet`].
    ///
    /// # Returns
    ///
    /// - `Self` - Empty glob set.
    pub fn new() -> Self {
        Self {
            exact: HashMap::with_hasher(FastBuildHasher),
            min_exact_len: usize::MAX,
            max_exact_len: 0,
            dir1: DirPrefixIndex::new(),
            dir2: DirPrefixIndex::new(),
            dir_exact_last2: [0u64; 4],
            wildcard_count: 0,
            pattern_count: 0,
            branches: Vec::new(),
            first_masks: [0u64; 256],
            second_masks: [0u64; 256],
            penult_masks: [0u64; 256],
            last_masks: [0u64; 256],
            len1_mask: 0,
            empty_mask: 0,
            req_slash_mask: 0,
            teddy_mask: 0,
            teddy_count: 0,
            teddy_slots: [0u64; 16],
            teddy_lo0: [[0u8; 16]; 2],
            teddy_hi0: [[0u8; 16]; 2],
            teddy_lo1: [[0u8; 16]; 2],
            teddy_hi1: [[0u8; 16]; 2],
            teddy_lo2: [[0u8; 16]; 2],
            teddy_hi2: [[0u8; 16]; 2],
            teddy_fold_lo0: [0u8; 16],
            teddy_fold_hi0: [0u8; 16],
            teddy_fold_lo1: [0u8; 16],
            teddy_fold_hi1: [0u8; 16],
            teddy_fold_lo2: [0u8; 16],
            teddy_fold_hi2: [0u8; 16],
            extra_masks: Vec::new(),
            extra_summaries: Vec::new(),
        }
    }

    /// Computes a fast 64-bit WyHash digest for a non-empty directory-prefix slice.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Directory prefix key bytes (`len >= 2`).
    ///
    /// # Returns
    ///
    /// - `u64` - Well-avalanched 64-bit hash digest.
    #[inline(always)]
    pub(crate) fn hash_prefix_bytes(bytes: &[u8]) -> u64 {
        let len: usize = bytes.len();
        let ptr: *const u8 = bytes.as_ptr();
        let (a, b): (u64, u64) = if len >= 8 {
            let lo: u64 = u64::from_le(unsafe { ptr.cast::<u64>().read_unaligned() });
            let hi: u64 = u64::from_le(unsafe { ptr.add(len - 8).cast::<u64>().read_unaligned() });
            (lo, hi)
        } else if len >= 4 {
            let lo: u64 = u32::from_le(unsafe { ptr.cast::<u32>().read_unaligned() }) as u64;
            let hi: u64 =
                u32::from_le(unsafe { ptr.add(len - 4).cast::<u32>().read_unaligned() }) as u64;
            (lo, hi)
        } else {
            let v: u64 = ((bytes[0] as u64) << 16)
                | ((bytes[len >> 1] as u64) << 8)
                | (bytes[len - 1] as u64);
            (v, 0)
        };
        let prod: u128 = ((a ^ 0xa076_1d64_78bd_642f ^ (len as u64)) as u128)
            .wrapping_mul((b ^ 0xe703_7ed1_a0b4_28db) as u128);
        (prod as u64) ^ ((prod >> 64) as u64)
    }

    /// Selects a representative 3-byte adjacent fingerprint from a `Contains` literal (`len >= 3`), avoiding `'/'` when possible.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Non-empty literal byte slice of length `>= 3`.
    ///
    /// # Returns
    ///
    /// - `(u8, u8, u8)` - Adjacent byte triple guaranteed to appear in every matching candidate.
    #[inline]
    fn pick_teddy_triple(lit: &[u8]) -> (u8, u8, u8) {
        let len: usize = lit.len();
        let mid: usize = (len / 2).saturating_sub(1).min(len - 3);
        if lit[mid] != PATH_SEP_BYTE
            && lit[mid + 1] != PATH_SEP_BYTE
            && lit[mid + 2] != PATH_SEP_BYTE
        {
            return (lit[mid], lit[mid + 1], lit[mid + 2]);
        }
        let mut i: usize = 0;
        while i + 2 < len {
            if lit[i] != PATH_SEP_BYTE && lit[i + 1] != PATH_SEP_BYTE && lit[i + 2] != PATH_SEP_BYTE
            {
                return (lit[i], lit[i + 1], lit[i + 2]);
            }
            i += 1;
        }
        (lit[0], lit[1], lit[2])
    }

    /// Scans `bytes` in a single SIMD pass against all 16 Teddy buckets (`0..8` and `8..16` simultaneously).
    ///
    /// Loads each 16/32-byte candidate chunk and splits nibbles once, saturating parallel SIMD pipes
    /// across both 8-bucket groups instead of rescanning the candidate twice.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Candidate byte pointer.
    /// - `usize` - Number of adjacent 3-byte windows (`bytes.len() - 2`, `>= 1`).
    /// - `(&[[u8; 16]; 2], &[[u8; 16]; 2])` - Low/high nibble mask pairs for byte 0.
    /// - `(&[[u8; 16]; 2], &[[u8; 16]; 2])` - Low/high nibble mask pairs for byte 1.
    /// - `(&[[u8; 16]; 2], &[[u8; 16]; 2])` - Low/high nibble mask pairs for byte 2.
    ///
    /// # Returns
    ///
    /// - `u16` - 16-bit mask of Teddy buckets hit anywhere in `bytes`.
    #[inline]
    unsafe fn scan_teddy_16(
        ptr: *const u8,
        limit: usize,
        m0: (&[[u8; 16]; 2], &[[u8; 16]; 2]),
        m1: (&[[u8; 16]; 2], &[[u8; 16]; 2]),
        m2: (&[[u8; 16]; 2], &[[u8; 16]; 2]),
    ) -> u16 {
        let (lo0, hi0): (&[[u8; 16]; 2], &[[u8; 16]; 2]) = m0;
        let (lo1, hi1): (&[[u8; 16]; 2], &[[u8; 16]; 2]) = m1;
        let (lo2, hi2): (&[[u8; 16]; 2], &[[u8; 16]; 2]) = m2;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        if limit >= 16 {
            unsafe {
                let vlo0_a: uint8x16_t = vld1q_u8(lo0[0].as_ptr());
                let vhi0_a: uint8x16_t = vld1q_u8(hi0[0].as_ptr());
                let vlo1_a: uint8x16_t = vld1q_u8(lo1[0].as_ptr());
                let vhi1_a: uint8x16_t = vld1q_u8(hi1[0].as_ptr());
                let vlo2_a: uint8x16_t = vld1q_u8(lo2[0].as_ptr());
                let vhi2_a: uint8x16_t = vld1q_u8(hi2[0].as_ptr());
                let vlo0_b: uint8x16_t = vld1q_u8(lo0[1].as_ptr());
                let vhi0_b: uint8x16_t = vld1q_u8(hi0[1].as_ptr());
                let vlo1_b: uint8x16_t = vld1q_u8(lo1[1].as_ptr());
                let vhi1_b: uint8x16_t = vld1q_u8(hi1[1].as_ptr());
                let vlo2_b: uint8x16_t = vld1q_u8(lo2[1].as_ptr());
                let vhi2_b: uint8x16_t = vld1q_u8(hi2[1].as_ptr());
                let m0f: uint8x16_t = vdupq_n_u8(0x0F);
                let mut acc_a: uint8x16_t = vdupq_n_u8(0);
                let mut acc_b: uint8x16_t = vdupq_n_u8(0);
                let mut i: usize = 0;
                loop {
                    let off: usize = if i + 16 <= limit { i } else { limit - 16 };
                    let v0: uint8x16_t = vld1q_u8(ptr.add(off));
                    let v1: uint8x16_t = vld1q_u8(ptr.add(off + 1));
                    let v2: uint8x16_t = vld1q_u8(ptr.add(off + 2));
                    let nlo0: uint8x16_t = vandq_u8(v0, m0f);
                    let nhi0: uint8x16_t = vshrq_n_u8(v0, 4);
                    let nlo1: uint8x16_t = vandq_u8(v1, m0f);
                    let nhi1: uint8x16_t = vshrq_n_u8(v1, 4);
                    let nlo2: uint8x16_t = vandq_u8(v2, m0f);
                    let nhi2: uint8x16_t = vshrq_n_u8(v2, 4);
                    let pa0: uint8x16_t =
                        vandq_u8(vqtbl1q_u8(vlo0_a, nlo0), vqtbl1q_u8(vhi0_a, nhi0));
                    let pa1: uint8x16_t =
                        vandq_u8(vqtbl1q_u8(vlo1_a, nlo1), vqtbl1q_u8(vhi1_a, nhi1));
                    let pa2: uint8x16_t =
                        vandq_u8(vqtbl1q_u8(vlo2_a, nlo2), vqtbl1q_u8(vhi2_a, nhi2));
                    let pb0: uint8x16_t =
                        vandq_u8(vqtbl1q_u8(vlo0_b, nlo0), vqtbl1q_u8(vhi0_b, nhi0));
                    let pb1: uint8x16_t =
                        vandq_u8(vqtbl1q_u8(vlo1_b, nlo1), vqtbl1q_u8(vhi1_b, nhi1));
                    let pb2: uint8x16_t =
                        vandq_u8(vqtbl1q_u8(vlo2_b, nlo2), vqtbl1q_u8(vhi2_b, nhi2));
                    acc_a = vorrq_u8(acc_a, vandq_u8(vandq_u8(pa0, pa1), pa2));
                    acc_b = vorrq_u8(acc_b, vandq_u8(vandq_u8(pb0, pb1), pb2));
                    if off + 16 >= limit {
                        break;
                    }
                    i += 16;
                }
                let ua64: u64 = vgetq_lane_u64::<0>(vreinterpretq_u64_u8(acc_a))
                    | vgetq_lane_u64::<1>(vreinterpretq_u64_u8(acc_a));
                let ua32: u32 = (ua64 as u32) | ((ua64 >> 32) as u32);
                let ua16: u16 = (ua32 as u16) | ((ua32 >> 16) as u16);
                let hit_lo: u8 = (ua16 as u8) | ((ua16 >> 8) as u8);
                let ub64: u64 = vgetq_lane_u64::<0>(vreinterpretq_u64_u8(acc_b))
                    | vgetq_lane_u64::<1>(vreinterpretq_u64_u8(acc_b));
                let ub32: u32 = (ub64 as u32) | ((ub64 >> 32) as u32);
                let ub16: u16 = (ub32 as u16) | ((ub32 >> 16) as u16);
                let hit_hi: u8 = (ub16 as u8) | ((ub16 >> 8) as u8);
                return u16::from(hit_lo) | (u16::from(hit_hi) << 8);
            }
        }
        #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
        if limit >= 32 {
            unsafe {
                let vlo0_a: __m256i =
                    _mm256_broadcastsi128_si256(_mm_loadu_si128(lo0[0].as_ptr().cast::<__m128i>()));
                let vhi0_a: __m256i =
                    _mm256_broadcastsi128_si256(_mm_loadu_si128(hi0[0].as_ptr().cast::<__m128i>()));
                let vlo1_a: __m256i =
                    _mm256_broadcastsi128_si256(_mm_loadu_si128(lo1[0].as_ptr().cast::<__m128i>()));
                let vhi1_a: __m256i =
                    _mm256_broadcastsi128_si256(_mm_loadu_si128(hi1[0].as_ptr().cast::<__m128i>()));
                let vlo2_a: __m256i =
                    _mm256_broadcastsi128_si256(_mm_loadu_si128(lo2[0].as_ptr().cast::<__m128i>()));
                let vhi2_a: __m256i =
                    _mm256_broadcastsi128_si256(_mm_loadu_si128(hi2[0].as_ptr().cast::<__m128i>()));
                let vlo0_b: __m256i =
                    _mm256_broadcastsi128_si256(_mm_loadu_si128(lo0[1].as_ptr().cast::<__m128i>()));
                let vhi0_b: __m256i =
                    _mm256_broadcastsi128_si256(_mm_loadu_si128(hi0[1].as_ptr().cast::<__m128i>()));
                let vlo1_b: __m256i =
                    _mm256_broadcastsi128_si256(_mm_loadu_si128(lo1[1].as_ptr().cast::<__m128i>()));
                let vhi1_b: __m256i =
                    _mm256_broadcastsi128_si256(_mm_loadu_si128(hi1[1].as_ptr().cast::<__m128i>()));
                let vlo2_b: __m256i =
                    _mm256_broadcastsi128_si256(_mm_loadu_si128(lo2[1].as_ptr().cast::<__m128i>()));
                let vhi2_b: __m256i =
                    _mm256_broadcastsi128_si256(_mm_loadu_si128(hi2[1].as_ptr().cast::<__m128i>()));
                let m0f: __m256i = _mm256_set1_epi8(0x0F);
                let mut acc_a: __m256i = _mm256_set1_epi8(0);
                let mut acc_b: __m256i = _mm256_set1_epi8(0);
                let mut i: usize = 0;
                loop {
                    let off: usize = if i + 32 <= limit { i } else { limit - 32 };
                    let v0: __m256i = _mm256_loadu_si256(ptr.add(off).cast::<__m256i>());
                    let v1: __m256i = _mm256_loadu_si256(ptr.add(off + 1).cast::<__m256i>());
                    let v2: __m256i = _mm256_loadu_si256(ptr.add(off + 2).cast::<__m256i>());
                    let nlo0: __m256i = _mm256_and_si256(v0, m0f);
                    let nhi0: __m256i = _mm256_and_si256(_mm256_srli_epi16::<4>(v0), m0f);
                    let nlo1: __m256i = _mm256_and_si256(v1, m0f);
                    let nhi1: __m256i = _mm256_and_si256(_mm256_srli_epi16::<4>(v1), m0f);
                    let nlo2: __m256i = _mm256_and_si256(v2, m0f);
                    let nhi2: __m256i = _mm256_and_si256(_mm256_srli_epi16::<4>(v2), m0f);
                    let pa0: __m256i = _mm256_and_si256(
                        _mm256_shuffle_epi8(vlo0_a, nlo0),
                        _mm256_shuffle_epi8(vhi0_a, nhi0),
                    );
                    let pa1: __m256i = _mm256_and_si256(
                        _mm256_shuffle_epi8(vlo1_a, nlo1),
                        _mm256_shuffle_epi8(vhi1_a, nhi1),
                    );
                    let pa2: __m256i = _mm256_and_si256(
                        _mm256_shuffle_epi8(vlo2_a, nlo2),
                        _mm256_shuffle_epi8(vhi2_a, nhi2),
                    );
                    let pb0: __m256i = _mm256_and_si256(
                        _mm256_shuffle_epi8(vlo0_b, nlo0),
                        _mm256_shuffle_epi8(vhi0_b, nhi0),
                    );
                    let pb1: __m256i = _mm256_and_si256(
                        _mm256_shuffle_epi8(vlo1_b, nlo1),
                        _mm256_shuffle_epi8(vhi1_b, nhi1),
                    );
                    let pb2: __m256i = _mm256_and_si256(
                        _mm256_shuffle_epi8(vlo2_b, nlo2),
                        _mm256_shuffle_epi8(vhi2_b, nhi2),
                    );
                    acc_a =
                        _mm256_or_si256(acc_a, _mm256_and_si256(_mm256_and_si256(pa0, pa1), pa2));
                    acc_b =
                        _mm256_or_si256(acc_b, _mm256_and_si256(_mm256_and_si256(pb0, pb1), pb2));
                    if off + 32 >= limit {
                        break;
                    }
                    i += 32;
                }
                let mut lanes_a: [u8; 32] = [0u8; 32];
                let mut lanes_b: [u8; 32] = [0u8; 32];
                _mm256_storeu_si256(lanes_a.as_mut_ptr().cast::<__m256i>(), acc_a);
                _mm256_storeu_si256(lanes_b.as_mut_ptr().cast::<__m256i>(), acc_b);
                let mut hit_lo: u8 = 0;
                let mut hit_hi: u8 = 0;
                let mut k: usize = 0;
                while k < 32 {
                    hit_lo |= lanes_a[k];
                    hit_hi |= lanes_b[k];
                    k += 1;
                }
                return u16::from(hit_lo) | (u16::from(hit_hi) << 8);
            }
        }
        #[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
        if limit >= 16 {
            unsafe {
                let vlo0_a: __m128i = _mm_loadu_si128(lo0[0].as_ptr().cast::<__m128i>());
                let vhi0_a: __m128i = _mm_loadu_si128(hi0[0].as_ptr().cast::<__m128i>());
                let vlo1_a: __m128i = _mm_loadu_si128(lo1[0].as_ptr().cast::<__m128i>());
                let vhi1_a: __m128i = _mm_loadu_si128(hi1[0].as_ptr().cast::<__m128i>());
                let vlo2_a: __m128i = _mm_loadu_si128(lo2[0].as_ptr().cast::<__m128i>());
                let vhi2_a: __m128i = _mm_loadu_si128(hi2[0].as_ptr().cast::<__m128i>());
                let vlo0_b: __m128i = _mm_loadu_si128(lo0[1].as_ptr().cast::<__m128i>());
                let vhi0_b: __m128i = _mm_loadu_si128(hi0[1].as_ptr().cast::<__m128i>());
                let vlo1_b: __m128i = _mm_loadu_si128(lo1[1].as_ptr().cast::<__m128i>());
                let vhi1_b: __m128i = _mm_loadu_si128(hi1[1].as_ptr().cast::<__m128i>());
                let vlo2_b: __m128i = _mm_loadu_si128(lo2[1].as_ptr().cast::<__m128i>());
                let vhi2_b: __m128i = _mm_loadu_si128(hi2[1].as_ptr().cast::<__m128i>());
                let m0f: __m128i = _mm_set1_epi8(0x0F);
                let mut acc_a: __m128i = _mm_set1_epi8(0);
                let mut acc_b: __m128i = _mm_set1_epi8(0);
                let mut i: usize = 0;
                loop {
                    let off: usize = if i + 16 <= limit { i } else { limit - 16 };
                    let v0: __m128i = _mm_loadu_si128(ptr.add(off).cast::<__m128i>());
                    let v1: __m128i = _mm_loadu_si128(ptr.add(off + 1).cast::<__m128i>());
                    let v2: __m128i = _mm_loadu_si128(ptr.add(off + 2).cast::<__m128i>());
                    let nlo0: __m128i = _mm_and_si128(v0, m0f);
                    let nhi0: __m128i = _mm_and_si128(_mm_srli_epi16::<4>(v0), m0f);
                    let nlo1: __m128i = _mm_and_si128(v1, m0f);
                    let nhi1: __m128i = _mm_and_si128(_mm_srli_epi16::<4>(v1), m0f);
                    let nlo2: __m128i = _mm_and_si128(v2, m0f);
                    let nhi2: __m128i = _mm_and_si128(_mm_srli_epi16::<4>(v2), m0f);
                    let pa0: __m128i = _mm_and_si128(
                        _mm_shuffle_epi8(vlo0_a, nlo0),
                        _mm_shuffle_epi8(vhi0_a, nhi0),
                    );
                    let pa1: __m128i = _mm_and_si128(
                        _mm_shuffle_epi8(vlo1_a, nlo1),
                        _mm_shuffle_epi8(vhi1_a, nhi1),
                    );
                    let pa2: __m128i = _mm_and_si128(
                        _mm_shuffle_epi8(vlo2_a, nlo2),
                        _mm_shuffle_epi8(vhi2_a, nhi2),
                    );
                    let pb0: __m128i = _mm_and_si128(
                        _mm_shuffle_epi8(vlo0_b, nlo0),
                        _mm_shuffle_epi8(vhi0_b, nhi0),
                    );
                    let pb1: __m128i = _mm_and_si128(
                        _mm_shuffle_epi8(vlo1_b, nlo1),
                        _mm_shuffle_epi8(vhi1_b, nhi1),
                    );
                    let pb2: __m128i = _mm_and_si128(
                        _mm_shuffle_epi8(vlo2_b, nlo2),
                        _mm_shuffle_epi8(vhi2_b, nhi2),
                    );
                    acc_a = _mm_or_si128(acc_a, _mm_and_si128(_mm_and_si128(pa0, pa1), pa2));
                    acc_b = _mm_or_si128(acc_b, _mm_and_si128(_mm_and_si128(pb0, pb1), pb2));
                    if off + 16 >= limit {
                        break;
                    }
                    i += 16;
                }
                let mut lanes_a: [u8; 16] = [0u8; 16];
                let mut lanes_b: [u8; 16] = [0u8; 16];
                _mm_storeu_si128(lanes_a.as_mut_ptr().cast::<__m128i>(), acc_a);
                _mm_storeu_si128(lanes_b.as_mut_ptr().cast::<__m128i>(), acc_b);
                let mut hit_lo: u8 = 0;
                let mut hit_hi: u8 = 0;
                let mut k: usize = 0;
                while k < 16 {
                    hit_lo |= lanes_a[k];
                    hit_hi |= lanes_b[k];
                    k += 1;
                }
                return u16::from(hit_lo) | (u16::from(hit_hi) << 8);
            }
        }
        let mut hit_lo: u8 = 0;
        let mut hit_hi: u8 = 0;
        let mut i: usize = 0;
        while i < limit {
            let b0: usize = unsafe { *ptr.add(i) } as usize;
            let b1: usize = unsafe { *ptr.add(i + 1) } as usize;
            let b2: usize = unsafe { *ptr.add(i + 2) } as usize;
            let l0: usize = b0 & 0x0F;
            let h0: usize = b0 >> 4;
            let l1: usize = b1 & 0x0F;
            let h1: usize = b1 >> 4;
            let l2: usize = b2 & 0x0F;
            let h2: usize = b2 >> 4;
            hit_lo |=
                (lo0[0][l0] & hi0[0][h0]) & (lo1[0][l1] & hi1[0][h1]) & (lo2[0][l2] & hi2[0][h2]);
            hit_hi |=
                (lo0[1][l0] & hi0[1][h0]) & (lo1[1][l1] & hi1[1][h1]) & (lo2[1][l2] & hi2[1][h2]);
            i += 1;
        }
        u16::from(hit_lo) | (u16::from(hit_hi) << 8)
    }

    /// Scans `bytes` once against the 16-bucket 3-byte SIMD Teddy tables using an optional pre-hoisted scanner.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Candidate UTF-8 bytes.
    /// - `&mut u32` - Lazy Teddy cache (`0` = uncomputed, `0x1_0000 | hit_buckets` = computed).
    /// - `Option<&HoistedTeddy8<'_>>` - Pre-hoisted 8-bucket folded Teddy scanner when available.
    ///
    /// # Returns
    ///
    /// - `u16` - 16-bit mask of active Teddy buckets hit by `bytes`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn resolve_teddy_hits_with_hoisted(
        &self,
        bytes: &[u8],
        teddy_state: &mut u32,
        hoisted: Option<&HoistedTeddy8<'_>>,
    ) -> u16 {
        if *teddy_state != 0 {
            return (*teddy_state & 0xFFFF) as u16;
        }
        let len: usize = bytes.len();
        if len < 3 {
            *teddy_state = 0x1_0000;
            return 0;
        }
        let Self {
            teddy_count,
            teddy_lo0,
            teddy_hi0,
            teddy_lo1,
            teddy_hi1,
            teddy_lo2,
            teddy_hi2,
            teddy_fold_lo0,
            teddy_fold_hi0,
            teddy_fold_lo1,
            teddy_fold_hi1,
            teddy_fold_lo2,
            teddy_fold_hi2,
            ..
        } = self;
        let hit8: u8 = match hoisted {
            Some(h) => h.scan(bytes),
            None => HoistedTeddy8::load(
                (teddy_fold_lo0, teddy_fold_hi0),
                (teddy_fold_lo1, teddy_fold_hi1),
                (teddy_fold_lo2, teddy_fold_hi2),
            )
            .scan(bytes),
        };
        let combined: u16 = if hit8 == 0 {
            0
        } else if *teddy_count <= 8 {
            u16::from(hit8)
        } else {
            unsafe {
                Self::scan_teddy_16(
                    bytes.as_ptr(),
                    len - 2,
                    (teddy_lo0, teddy_hi0),
                    (teddy_lo1, teddy_hi1),
                    (teddy_lo2, teddy_hi2),
                )
            }
        };
        *teddy_state = 0x1_0000 | u32::from(combined);
        combined
    }

    /// Prunes a 64-branch block mask using the lazily computed 16-bucket SIMD Teddy hit mask.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Candidate UTF-8 bytes.
    /// - `u64` - Current 64-branch candidate bitmask.
    /// - `u64` - Bitmask of branches in this block covered by Teddy.
    /// - `&[u64; 16]` - Per-bucket branch bitmasks for this block.
    /// - `&mut u32` - Lazy candidate-wide Teddy hit cache.
    /// - `Option<&HoistedTeddy8<'_>>` - Pre-hoisted 8-bucket folded Teddy scanner when available.
    ///
    /// # Returns
    ///
    /// - `u64` - Pruned 64-branch candidate bitmask.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn apply_block_teddy_filter_hoisted(
        &self,
        bytes: &[u8],
        mask: u64,
        block_teddy_mask: u64,
        block_teddy_slots: &[u64; 16],
        teddy_state: &mut u32,
        hoisted: Option<&HoistedTeddy8<'_>>,
    ) -> u64 {
        if (mask & block_teddy_mask) == 0 {
            return mask;
        }
        let hit_buckets: u16 = self.resolve_teddy_hits_with_hoisted(bytes, teddy_state, hoisted);
        if hit_buckets == 0 {
            return mask & !block_teddy_mask;
        }
        let mut allowed: u64 = 0;
        let mut rem_b: u16 = hit_buckets;
        while rem_b != 0 {
            let bucket: usize = rem_b.trailing_zeros() as usize;
            rem_b &= rem_b - 1;
            allowed |= unsafe { *block_teddy_slots.get_unchecked(bucket) };
        }
        (mask & !block_teddy_mask) | (mask & allowed)
    }

    /// Prunes a 64-branch block mask using the lazily computed 16-bucket SIMD Teddy hit mask.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Candidate UTF-8 bytes.
    /// - `u64` - Current 64-branch candidate bitmask.
    /// - `u64` - Bitmask of branches in this block covered by Teddy.
    /// - `&[u64; 16]` - Per-bucket branch bitmasks for this block.
    /// - `&mut u32` - Lazy candidate-wide Teddy hit cache.
    ///
    /// # Returns
    ///
    /// - `u64` - Pruned 64-branch candidate bitmask.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn apply_block_teddy_filter(
        &self,
        bytes: &[u8],
        mask: u64,
        block_teddy_mask: u64,
        block_teddy_slots: &[u64; 16],
        teddy_state: &mut u32,
    ) -> u64 {
        self.apply_block_teddy_filter_hoisted(
            bytes,
            mask,
            block_teddy_mask,
            block_teddy_slots,
            teddy_state,
            None,
        )
    }

    /// Extracts the longest mandatory literal substring (`>= 3` bytes) from a case-sensitive branch for SIMD Teddy indexing.
    ///
    /// # Arguments
    ///
    /// - `&CompiledBranch` - Compiled wildcard branch.
    ///
    /// # Returns
    ///
    /// - `Option<&[u8]>` - Mandatory inner literal slice of at least 3 bytes, or `None`.
    #[inline]
    fn extract_teddy_literal(branch: &CompiledBranch) -> Option<&[u8]> {
        match branch {
            CompiledBranch::Contains(lit) if lit.len() >= 3 => Some(lit.as_bytes()),
            CompiledBranch::DoubleStarMidDoubleStarSlashStarSuffix { mid, .. }
            | CompiledBranch::PrefixStarSlashMidStarSuffix { mid, .. }
                if mid.len() >= 3 =>
            {
                Some(mid.as_bytes())
            }
            CompiledBranch::WildAnchors { steps, .. } => {
                let mut best: &[u8] = &[];
                for (_, lit, _) in steps {
                    if lit.len() > best.len() {
                        best = lit.as_bytes();
                    }
                }
                if best.len() >= 3 { Some(best) } else { None }
            }
            _ => None,
        }
    }

    /// Computes the active overflow-block bitmask for one 64-block summary chunk.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Candidate UTF-8 bytes.
    /// - `&ExtraBlockSummary` - 64-block 2-byte anchor summary.
    ///
    /// # Returns
    ///
    /// - `u64` - Bitmask of overflow blocks compatible with `bytes`.
    #[inline(always)]
    fn active_extra_blocks(bytes: &[u8], summary: &ExtraBlockSummary) -> u64 {
        let len: usize = bytes.len();
        if len >= 2 {
            unsafe {
                *summary
                    .first
                    .get_unchecked(*bytes.get_unchecked(0) as usize)
                    & *summary
                        .last
                        .get_unchecked(*bytes.get_unchecked(len - 1) as usize)
            }
        } else if len == 1 {
            let b0: usize = bytes[0] as usize;
            summary.first[b0] & summary.last[b0] & summary.len1
        } else {
            summary.empty
        }
    }

    /// Compiles a path-aware pattern string and inserts it into the set, optionally deferring wildcard table sweeps.
    ///
    /// # Arguments
    ///
    /// - `&str` - Glob pattern string to compile and add.
    /// - `Option<&mut DeferredWildMasks>` - Optional deferred wildcard mask accumulators.
    ///
    /// # Returns
    ///
    /// - `Result<(), GlobError>` - `Ok(())` on success or syntax error.
    fn add_str_inner(
        &mut self,
        pattern: &str,
        deferred: Option<&mut DeferredWildMasks>,
    ) -> Result<(), GlobError> {
        if let Some(branch) = try_compile_simple_branch(pattern, true) {
            let pat_idx: usize = {
                let Self { pattern_count, .. } = self;
                let idx: usize = *pattern_count;
                *pattern_count += 1;
                idx
            };
            match branch {
                CompiledBranch::Exact(lit) => {
                    self.add_exact_owned(lit, pat_idx);
                }
                other => {
                    let Self { wildcard_count, .. } = self;
                    *wildcard_count += 1;
                    self.add_wildcard_branch_inner(other, true, false, pat_idx, deferred);
                }
            }
            return Ok(());
        }
        self.add_pattern_inner(GlobPattern::compile(pattern)?, deferred);
        Ok(())
    }

    /// Compiles a path-aware pattern string and inserts it into the set.
    ///
    /// # Arguments
    ///
    /// - `&str` - Glob pattern string to compile and add.
    ///
    /// # Returns
    ///
    /// - `Result<(), GlobError>` - `Ok(())` on success or syntax error.
    pub fn add_str(&mut self, pattern: &str) -> Result<(), GlobError> {
        self.add_str_inner(pattern, None)
    }

    /// Compiles an iterator of path-aware glob patterns into a [`GlobSet`].
    ///
    /// Accumulates unconstrained (`None`) anchor bits per 64-branch block and flushes each 2 KB
    /// table once with SIMD OR instead of repeating full-table sweeps per wildcard branch.
    ///
    /// # Arguments
    ///
    /// - `I` - Iterator yielding pattern string references.
    ///
    /// # Returns
    ///
    /// - `Result<Self, GlobError>` - Compiled glob set or first pattern compile error.
    pub fn compile<I, S>(patterns: I) -> Result<Self, GlobError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut set: Self = Self::new();
        let mut deferred: DeferredWildMasks = DeferredWildMasks::default();
        for pat in patterns {
            set.add_str_inner(pat.as_ref(), Some(&mut deferred))?;
        }
        Self::flush_deferred_wild_masks(&mut set, &deferred);
        Ok(set)
    }

    /// ORs `bits` into every entry of a 256-entry `u64` anchor table using 4-way unrolled SIMD stores.
    ///
    /// # Arguments
    ///
    /// - `&mut [u64; 256]` - Target 256-entry anchor bitmask table.
    /// - `u64` - Bitmask to OR into all 256 slots.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn or_all_256(table: &mut [u64; 256], bits: u64) {
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        unsafe {
            let ptr: *mut u64 = table.as_mut_ptr();
            let vbits: uint64x2_t = vdupq_n_u64(bits);
            let mut b: usize = 0;
            while b < 256 {
                let p: *mut u64 = ptr.add(b);
                vst1q_u64(p, vorrq_u64(vld1q_u64(p), vbits));
                vst1q_u64(p.add(2), vorrq_u64(vld1q_u64(p.add(2)), vbits));
                vst1q_u64(p.add(4), vorrq_u64(vld1q_u64(p.add(4)), vbits));
                vst1q_u64(p.add(6), vorrq_u64(vld1q_u64(p.add(6)), vbits));
                b += 8;
            }
        }
        #[cfg(target_arch = "x86_64")]
        #[cfg(target_feature = "avx2")]
        unsafe {
            let ptr: *mut u64 = table.as_mut_ptr();
            let vbits: __m256i = _mm256_set1_epi64x(bits as i64);
            let mut b: usize = 0;
            while b < 256 {
                let p: *mut __m256i = ptr.add(b).cast::<__m256i>();
                _mm256_storeu_si256(p, _mm256_or_si256(_mm256_loadu_si256(p), vbits));
                _mm256_storeu_si256(
                    p.add(1),
                    _mm256_or_si256(_mm256_loadu_si256(p.add(1)), vbits),
                );
                _mm256_storeu_si256(
                    p.add(2),
                    _mm256_or_si256(_mm256_loadu_si256(p.add(2)), vbits),
                );
                _mm256_storeu_si256(
                    p.add(3),
                    _mm256_or_si256(_mm256_loadu_si256(p.add(3)), vbits),
                );
                b += 16;
            }
        }
        #[cfg(target_arch = "x86_64")]
        #[cfg(not(target_feature = "avx2"))]
        #[cfg(target_feature = "sse2")]
        unsafe {
            let ptr: *mut u64 = table.as_mut_ptr();
            let vbits: __m128i = _mm_set1_epi64x(bits as i64);
            let mut b: usize = 0;
            while b < 256 {
                let p: *mut __m128i = ptr.add(b).cast::<__m128i>();
                _mm_storeu_si128(p, _mm_or_si128(_mm_loadu_si128(p), vbits));
                _mm_storeu_si128(p.add(1), _mm_or_si128(_mm_loadu_si128(p.add(1)), vbits));
                _mm_storeu_si128(p.add(2), _mm_or_si128(_mm_loadu_si128(p.add(2)), vbits));
                _mm_storeu_si128(p.add(3), _mm_or_si128(_mm_loadu_si128(p.add(3)), vbits));
                b += 8;
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        #[cfg(not(all(target_arch = "x86_64", target_feature = "sse2")))]
        {
            let mut b: usize = 0;
            while b < 256 {
                table[b] |= bits;
                b += 1;
            }
        }
    }

    /// Flushes accumulated deferred unconstrained anchor bits into block 0, overflow blocks, and summaries.
    ///
    /// # Arguments
    ///
    /// - `&mut Self` - Target glob set under construction.
    /// - `&DeferredWildMasks` - Accumulated deferred wild masks for block 0, overflow blocks, and summaries.
    fn flush_deferred_wild_masks(set: &mut Self, deferred: &DeferredWildMasks) {
        let Self {
            first_masks,
            second_masks,
            penult_masks,
            last_masks,
            extra_masks,
            extra_summaries,
            ..
        } = set;
        let wild0: [u64; 4] = deferred.block0;
        if wild0[0] != 0 {
            Self::or_all_256(first_masks, wild0[0]);
        }
        if wild0[1] != 0 {
            Self::or_all_256(second_masks, wild0[1]);
        }
        if wild0[2] != 0 {
            Self::or_all_256(penult_masks, wild0[2]);
        }
        if wild0[3] != 0 {
            Self::or_all_256(last_masks, wild0[3]);
        }
        for (block, w) in extra_masks.iter_mut().zip(deferred.extra.iter()) {
            if w[0] != 0 {
                Self::or_all_256(&mut block.first, w[0]);
            }
            if w[1] != 0 {
                Self::or_all_256(&mut block.second, w[1]);
            }
            if w[2] != 0 {
                Self::or_all_256(&mut block.penult, w[2]);
            }
            if w[3] != 0 {
                Self::or_all_256(&mut block.last, w[3]);
            }
        }
        for (summary, sw) in extra_summaries.iter_mut().zip(deferred.summary.iter()) {
            if sw[0] != 0 {
                Self::or_all_256(&mut summary.first, sw[0]);
            }
            if sw[1] != 0 {
                Self::or_all_256(&mut summary.last, sw[1]);
            }
        }
    }

    /// Marks one byte constraint in a 256-entry anchor bitmask table, or defers `None` into `wild`.
    ///
    /// # Arguments
    ///
    /// - `&mut [u64; 256]` - Target 256-entry bitmask table.
    /// - `Option<&mut u64>` - Optional deferred wild-mask accumulator for batch compilation.
    /// - `Option<u8>` - Optional required byte value (`None` allows every byte).
    /// - `u64` - Single bit identifying this branch within its 64-branch block.
    /// - `bool` - Whether ASCII letter matching is case-insensitive.
    #[inline]
    fn set_byte_mask(
        table: &mut [u64; 256],
        wild: Option<&mut u64>,
        req: Option<u8>,
        bit: u64,
        case_insensitive: bool,
    ) {
        match req {
            Some(byte) => {
                table[byte as usize] |= bit;
                if case_insensitive && byte.is_ascii_lowercase() {
                    table[byte.to_ascii_uppercase() as usize] |= bit;
                }
            }
            None => match wild {
                Some(acc) => {
                    *acc |= bit;
                }
                None => {
                    Self::or_all_256(table, bit);
                }
            },
        }
    }

    /// Computes the filtered 64-branch candidate bitmask from 4-byte edge tables and lazy SIMD slash prefiltering.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Candidate byte slice.
    /// - `(&[u64; 256], &[u64; 256], &[u64; 256], &[u64; 256])` - `(first, second, penult, last)` mask tables.
    /// - `(u64, u64, u64)` - `(len1_mask, empty_mask, req_slash_mask)`.
    /// - `&mut u8` - Lazy slash-presence cache (`0` = unknown, `1` = absent, `2` = present).
    ///
    /// # Returns
    ///
    /// - `u64` - Filtered 64-branch candidate mask.
    #[inline(always)]
    fn prefilter_block_mask(
        bytes: &[u8],
        tables: (&[u64; 256], &[u64; 256], &[u64; 256], &[u64; 256]),
        flags: (u64, u64, u64),
        slash_state: &mut u8,
    ) -> u64 {
        let (first, second, penult, last): (&[u64; 256], &[u64; 256], &[u64; 256], &[u64; 256]) =
            tables;
        let (len1, empty, req_slash): (u64, u64, u64) = flags;
        let len: usize = bytes.len();
        let mut mask: u64 = if len >= 2 {
            unsafe {
                *first.get_unchecked(*bytes.get_unchecked(0) as usize)
                    & *second.get_unchecked(*bytes.get_unchecked(1) as usize)
                    & *penult.get_unchecked(*bytes.get_unchecked(len - 2) as usize)
                    & *last.get_unchecked(*bytes.get_unchecked(len - 1) as usize)
            }
        } else if len == 1 {
            let b0: usize = bytes[0] as usize;
            first[b0] & last[b0] & len1
        } else {
            empty
        };
        if (mask & req_slash) != 0 {
            if *slash_state == 0 {
                *slash_state = if has_byte_simd(bytes, PATH_SEP_BYTE) {
                    2
                } else {
                    1
                };
            }
            if *slash_state == 1 {
                mask &= !req_slash;
            }
        }
        mask
    }

    /// Records 4-byte and slash anchor bitmask entries for one wildcard branch into a 64-branch mask block.
    ///
    /// # Arguments
    ///
    /// - `(&mut [u64; 256], &mut [u64; 256])` - `(first, second)` leading byte mask tables.
    /// - `(&mut [u64; 256], &mut [u64; 256])` - `(penult, last)` trailing byte mask tables.
    /// - `(&mut u64, &mut u64, &mut u64)` - `(len1, empty, req_slash)` slots.
    /// - `Option<&mut [u64; 4]>` - Optional deferred wild-mask accumulators for `(first, second, penult, last)`.
    /// - `u64` - Single bit identifying this branch within its 64-branch block.
    /// - `&CompiledBranch` - Compiled wildcard branch being indexed.
    /// - `bool` - Whether ASCII letter matching is case-insensitive.
    ///
    /// # Returns
    ///
    /// - `(Option<u8>, Option<u8>, bool)` - `(req_first, req_last, allows_len1)` for overflow summary reuse.
    fn record_anchor_bit(
        head_tables: (&mut [u64; 256], &mut [u64; 256]),
        tail_tables: (&mut [u64; 256], &mut [u64; 256]),
        slots: (&mut u64, &mut u64, &mut u64),
        wild: Option<&mut [u64; 4]>,
        bit: u64,
        branch: &CompiledBranch,
        case_insensitive: bool,
    ) -> (Option<u8>, Option<u8>, bool) {
        let (first_table, second_table): (&mut [u64; 256], &mut [u64; 256]) = head_tables;
        let (penult_table, last_table): (&mut [u64; 256], &mut [u64; 256]) = tail_tables;
        let (len1_slot, empty_slot, req_slash_slot): (&mut u64, &mut u64, &mut u64) = slots;
        let (req_first, req_second, req_penult, req_last, allows_len1, req_slash): (
            Option<u8>,
            Option<u8>,
            Option<u8>,
            Option<u8>,
            bool,
            bool,
        ) = branch_anchor_profile(branch);
        if let Some(w) = wild {
            Self::set_byte_mask(
                first_table,
                Some(&mut w[0]),
                req_first,
                bit,
                case_insensitive,
            );
            Self::set_byte_mask(
                second_table,
                Some(&mut w[1]),
                req_second,
                bit,
                case_insensitive,
            );
            Self::set_byte_mask(
                penult_table,
                Some(&mut w[2]),
                req_penult,
                bit,
                case_insensitive,
            );
            Self::set_byte_mask(last_table, Some(&mut w[3]), req_last, bit, case_insensitive);
        } else {
            Self::set_byte_mask(first_table, None, req_first, bit, case_insensitive);
            Self::set_byte_mask(second_table, None, req_second, bit, case_insensitive);
            Self::set_byte_mask(penult_table, None, req_penult, bit, case_insensitive);
            Self::set_byte_mask(last_table, None, req_last, bit, case_insensitive);
        }
        if allows_len1 {
            *len1_slot |= bit;
        }
        if req_first.is_none() && req_last.is_none() {
            *empty_slot |= bit;
        }
        if req_slash {
            *req_slash_slot |= bit;
        }
        (req_first, req_last, allows_len1)
    }

    /// Resolves an ASCII-lowercased view of `candidate` lazily on first case-insensitive branch,
    /// using the caller's 256-byte stack buffer for short inputs and falling back to `heap_lower`.
    ///
    /// # Arguments
    ///
    /// - `&'a str` - Original candidate string.
    /// - `&'a mut [MaybeUninit<u8>; 256]` - Stack buffer for zero-allocation lowercasing.
    /// - `&'a mut String` - Heap fallback buffer for inputs longer than 256 bytes.
    /// - `&mut u8` - Cache state (`0` = uninitialized, `1` = already lowercase, `2` = stack, `3` = heap).
    ///
    /// # Returns
    ///
    /// - `&'a str` - Lowercased candidate view.
    #[inline(always)]
    fn resolve_lowered<'a>(
        candidate: &'a str,
        stack_buf: &'a mut [MaybeUninit<u8>; 256],
        heap_lower: &'a mut String,
        lower_state: &mut u8,
    ) -> &'a str {
        let bytes: &[u8] = candidate.as_bytes();
        let len: usize = bytes.len();
        if *lower_state == 0 {
            if len <= 256 {
                unsafe {
                    ascii_lowercase_simd_into(bytes, stack_buf.as_mut_ptr().cast::<u8>());
                }
                *lower_state = 2;
            } else {
                *heap_lower = candidate.to_ascii_lowercase();
                *lower_state = 3;
            }
        }
        if *lower_state == 2 {
            unsafe { from_utf8_unchecked(from_raw_parts(stack_buf.as_ptr().cast::<u8>(), len)) }
        } else {
            heap_lower.as_str()
        }
    }

    /// Evaluates one wildcard branch against `candidate`, reusing a lazily computed lowercase view.
    ///
    /// # Arguments
    ///
    /// - `&CompiledBranch` - Compiled wildcard branch.
    /// - `&str` - Candidate string.
    /// - `bool` - Whether single-segment wildcards stop at `/`.
    /// - `bool` - Whether ASCII letters match case-insensitively.
    /// - `&mut [MaybeUninit<u8>; 256]` - Stack lowercase cache buffer.
    /// - `&mut String` - Heap lowercase fallback buffer.
    /// - `&mut u8` - Lazy lowercase cache state.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `branch` matches `candidate`.
    #[inline(always)]
    fn match_branch_cached(
        branch: &CompiledBranch,
        candidate: &str,
        path_aware: bool,
        case_insensitive: bool,
        stack_buf: &mut [MaybeUninit<u8>; 256],
        heap_lower: &mut String,
        lower_state: &mut u8,
    ) -> bool {
        if case_insensitive {
            if *lower_state == 0
                && candidate.len() > 256
                && let Some(matched) = try_match_branch_ci(branch, candidate)
            {
                return matched;
            }
            let lowered: &str =
                Self::resolve_lowered(candidate, stack_buf, heap_lower, lower_state);
            return match_branch(branch, lowered, path_aware);
        }
        match_branch(branch, candidate, path_aware)
    }

    /// Inserts an owned exact literal pattern into the exact-match table and updates length/last2 bounds.
    ///
    /// # Arguments
    ///
    /// - `String` - Exact literal string to insert.
    /// - `usize` - Stable pattern index assigned by `GlobSet`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn add_exact_owned(&mut self, lit: String, pat_idx: usize) {
        let Self {
            exact,
            min_exact_len,
            max_exact_len,
            dir_exact_last2,
            ..
        } = self;
        let len: usize = lit.len();
        if len < *min_exact_len {
            *min_exact_len = len;
        }
        if len > *max_exact_len {
            *max_exact_len = len;
        }
        let lb: &[u8] = lit.as_bytes();
        if len >= 2 {
            let h: usize = DirPrefixIndex::last2_bit_index(lb[len - 2], lb[len - 1]);
            dir_exact_last2[h >> 6] |= 1u64 << (h & 63);
        } else {
            *dir_exact_last2 = [u64::MAX; 4];
        }
        let _: &mut usize = exact.entry(lit).or_insert(pat_idx);
    }

    /// Inserts one compiled wildcard branch into directory-prefix tables or anchor/Teddy mask blocks.
    ///
    /// # Arguments
    ///
    /// - `CompiledBranch` - Compiled wildcard branch to insert.
    /// - `bool` - Whether `*` and `?` stop at `/`.
    /// - `bool` - Whether matching is ASCII case-insensitive.
    /// - `usize` - Stable pattern index assigned by `GlobSet`.
    /// - `Option<&mut DeferredWildMasks>` - Optional deferred wildcard mask accumulators.
    fn add_wildcard_branch_inner(
        &mut self,
        branch: CompiledBranch,
        path_aware: bool,
        case_insensitive: bool,
        pat_idx: usize,
        deferred: Option<&mut DeferredWildMasks>,
    ) {
        let Self {
            dir1,
            dir2,
            dir_exact_last2,
            branches,
            first_masks,
            second_masks,
            penult_masks,
            last_masks,
            len1_mask,
            empty_mask,
            req_slash_mask,
            teddy_mask,
            teddy_count,
            teddy_slots,
            teddy_lo0,
            teddy_hi0,
            teddy_lo1,
            teddy_hi1,
            teddy_lo2,
            teddy_hi2,
            teddy_fold_lo0,
            teddy_fold_hi0,
            teddy_fold_lo1,
            teddy_fold_hi1,
            teddy_fold_lo2,
            teddy_fold_hi2,
            extra_masks,
            extra_summaries,
            ..
        } = self;
        let branch: CompiledBranch = if !case_insensitive {
            let Some((rem_branch, _, _)) = DirPrefixIndex::try_insert_dir_branch(
                dir1,
                dir2,
                dir_exact_last2,
                (branch, path_aware, pat_idx),
            ) else {
                return;
            };
            rem_branch
        } else {
            branch
        };
        let idx: usize = branches.len();
        let bit: u64 = 1u64 << (idx & 63);
        let teddy_bucket: Option<usize> =
            if !case_insensitive && let Some(lit_bytes) = Self::extract_teddy_literal(&branch) {
                let bucket: usize = *teddy_count & 15;
                *teddy_count += 1;
                let grp: usize = bucket >> 3;
                let bbit: u8 = 1u8 << (bucket & 7);
                let (b0, b1, b2): (u8, u8, u8) = Self::pick_teddy_triple(lit_bytes);
                teddy_lo0[grp][(b0 & 0x0F) as usize] |= bbit;
                teddy_hi0[grp][(b0 >> 4) as usize] |= bbit;
                teddy_lo1[grp][(b1 & 0x0F) as usize] |= bbit;
                teddy_hi1[grp][(b1 >> 4) as usize] |= bbit;
                teddy_lo2[grp][(b2 & 0x0F) as usize] |= bbit;
                teddy_hi2[grp][(b2 >> 4) as usize] |= bbit;
                teddy_fold_lo0[(b0 & 0x0F) as usize] |= bbit;
                teddy_fold_hi0[(b0 >> 4) as usize] |= bbit;
                teddy_fold_lo1[(b1 & 0x0F) as usize] |= bbit;
                teddy_fold_hi1[(b1 >> 4) as usize] |= bbit;
                teddy_fold_lo2[(b2 & 0x0F) as usize] |= bbit;
                teddy_fold_hi2[(b2 >> 4) as usize] |= bbit;
                Some(bucket)
            } else {
                None
            };
        if idx < 64 {
            let wild0: Option<&mut [u64; 4]> =
                deferred.map(|d: &mut DeferredWildMasks| &mut d.block0);
            let _: (Option<u8>, Option<u8>, bool) = Self::record_anchor_bit(
                (first_masks, second_masks),
                (penult_masks, last_masks),
                (len1_mask, empty_mask, req_slash_mask),
                wild0,
                bit,
                &branch,
                case_insensitive,
            );
            if let Some(bucket) = teddy_bucket {
                teddy_slots[bucket] |= bit;
                *teddy_mask |= bit;
            }
        } else {
            let block_idx: usize = (idx >> 6) - 1;
            if block_idx >= extra_masks.len() {
                extra_masks.push(AnchorBlock {
                    first: [0u64; 256],
                    second: [0u64; 256],
                    penult: [0u64; 256],
                    last: [0u64; 256],
                    len1: 0,
                    empty: 0,
                    req_slash: 0,
                    teddy_mask: 0,
                    teddy_slots: [0u64; 16],
                });
            }
            let summary_idx: usize = block_idx >> 6;
            if summary_idx >= extra_summaries.len() {
                extra_summaries.push(ExtraBlockSummary {
                    first: [0u64; 256],
                    last: [0u64; 256],
                    len1: 0,
                    empty: 0,
                });
            }
            let block: &mut AnchorBlock = &mut extra_masks[block_idx];
            let (block_wild, sum_wild): (Option<&mut [u64; 4]>, Option<&mut [u64; 2]>) =
                match deferred {
                    Some(d) => {
                        if block_idx >= d.extra.len() {
                            d.extra.push([0u64; 4]);
                        }
                        if summary_idx >= d.summary.len() {
                            d.summary.push([0u64; 2]);
                        }
                        (
                            Some(&mut d.extra[block_idx]),
                            Some(&mut d.summary[summary_idx]),
                        )
                    }
                    None => (None, None),
                };
            let (req_first, req_last, allows_len1): (Option<u8>, Option<u8>, bool) =
                Self::record_anchor_bit(
                    (&mut block.first, &mut block.second),
                    (&mut block.penult, &mut block.last),
                    (&mut block.len1, &mut block.empty, &mut block.req_slash),
                    block_wild,
                    bit,
                    &branch,
                    case_insensitive,
                );
            if let Some(bucket) = teddy_bucket {
                block.teddy_slots[bucket] |= bit;
                block.teddy_mask |= bit;
            }
            let summary_bit: u64 = 1u64 << (block_idx & 63);
            let summary: &mut ExtraBlockSummary = &mut extra_summaries[summary_idx];
            if let Some(sw) = sum_wild {
                Self::set_byte_mask(
                    &mut summary.first,
                    Some(&mut sw[0]),
                    req_first,
                    summary_bit,
                    case_insensitive,
                );
                Self::set_byte_mask(
                    &mut summary.last,
                    Some(&mut sw[1]),
                    req_last,
                    summary_bit,
                    case_insensitive,
                );
            } else {
                Self::set_byte_mask(
                    &mut summary.first,
                    None,
                    req_first,
                    summary_bit,
                    case_insensitive,
                );
                Self::set_byte_mask(
                    &mut summary.last,
                    None,
                    req_last,
                    summary_bit,
                    case_insensitive,
                );
            }
            if allows_len1 {
                summary.len1 |= summary_bit;
            }
            if req_first.is_none() && req_last.is_none() {
                summary.empty |= summary_bit;
            }
        }
        branches.push((branch, path_aware, case_insensitive, pat_idx));
    }

    /// Inserts a compiled [`GlobPattern`] into the set, optionally deferring wildcard table sweeps.
    ///
    /// # Arguments
    ///
    /// - `GlobPattern` - Compiled pattern to insert.
    /// - `Option<&mut DeferredWildMasks>` - Optional deferred wildcard mask accumulators.
    fn add_pattern_inner(
        &mut self,
        pattern: GlobPattern,
        mut deferred: Option<&mut DeferredWildMasks>,
    ) {
        let pat_idx: usize = {
            let Self { pattern_count, .. } = self;
            let idx: usize = *pattern_count;
            *pattern_count += 1;
            idx
        };
        if !pattern.is_case_insensitive()
            && let Some(lit) = pattern.exact_literal()
        {
            self.add_exact_owned(lit.to_owned(), pat_idx);
        } else {
            let Self { wildcard_count, .. } = self;
            *wildcard_count += 1;
            let (pat_branches, path_aware, case_insensitive): (Vec<CompiledBranch>, bool, bool) =
                pattern.into_compiled_parts();
            for branch in pat_branches {
                self.add_wildcard_branch_inner(
                    branch,
                    path_aware,
                    case_insensitive,
                    pat_idx,
                    deferred.as_deref_mut(),
                );
            }
        }
    }

    /// Adds a compiled [`GlobPattern`] into the set.
    ///
    /// # Arguments
    ///
    /// - `GlobPattern` - Compiled pattern to insert.
    pub fn add_pattern(&mut self, pattern: GlobPattern) {
        self.add_pattern_inner(pattern, None);
    }

    /// Returns the total number of patterns stored in the set.
    ///
    /// # Returns
    ///
    /// - `usize` - Combined count of exact and wildcard patterns.
    #[inline(always)]
    pub fn len(&self) -> usize {
        let Self {
            exact,
            wildcard_count,
            ..
        } = self;
        exact.len() + *wildcard_count
    }

    /// Returns whether the set contains zero patterns.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when empty.
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Tests whether `candidate` matches at least one pattern using caller-owned scratch and optional hoisted Teddy scanner.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input string to match.
    /// - `&mut [MaybeUninit<u8>; 256]` - Reusable stack lowercase buffer.
    /// - `&mut String` - Reusable heap lowercase fallback buffer.
    /// - `Option<&HoistedTeddy8<'_>>` - Pre-hoisted 8-bucket folded Teddy scanner when available.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when any member pattern matches.
    #[inline]
    fn is_match_with_scratch(
        &self,
        candidate: &str,
        stack_buf: &mut [MaybeUninit<u8>; 256],
        heap_lower: &mut String,
        hoisted: Option<&HoistedTeddy8<'_>>,
    ) -> bool {
        let Self {
            exact,
            dir1,
            dir2,
            dir_exact_last2,
            branches,
            first_masks,
            second_masks,
            penult_masks,
            last_masks,
            len1_mask,
            empty_mask,
            req_slash_mask,
            teddy_mask,
            teddy_slots,
            extra_masks,
            extra_summaries,
            ..
        } = self;
        let bytes: &[u8] = candidate.as_bytes();
        let has_exact: bool = !exact.is_empty();
        let has_dir2: bool = !dir2.is_empty();
        let has_dir1: bool = !dir1.is_empty();
        if (has_exact || has_dir2) || has_dir1 {
            let (may_hit, h2): (bool, usize) = Self::probe_last2_h2(bytes, dir_exact_last2);
            if may_hit && self.match_dir_or_exact(candidate, has_exact, has_dir2, has_dir1, h2) {
                return true;
            }
        }
        if branches.is_empty() {
            return false;
        }
        let mut lower_state: u8 = 0;
        let mut slash_state: u8 = 0;
        let mut teddy_state: u32 = 0;
        let mut mask: u64 = self.apply_block_teddy_filter_hoisted(
            bytes,
            Self::raw_anchor_mask(
                bytes,
                (first_masks, second_masks, penult_masks, last_masks),
                (*len1_mask, *empty_mask),
            ),
            *teddy_mask,
            teddy_slots,
            &mut teddy_state,
            hoisted,
        );
        if (mask & *req_slash_mask) != 0 {
            slash_state = if has_byte_simd(bytes, PATH_SEP_BYTE) {
                2
            } else {
                1
            };
            if slash_state == 1 {
                mask &= !*req_slash_mask;
            }
        }
        while mask != 0 {
            let idx: usize = mask.trailing_zeros() as usize;
            mask &= mask - 1;
            let (branch, path_aware, case_insensitive, _): &(CompiledBranch, bool, bool, usize) =
                unsafe { branches.get_unchecked(idx) };
            if Self::match_branch_cached(
                branch,
                candidate,
                *path_aware,
                *case_insensitive,
                stack_buf,
                heap_lower,
                &mut lower_state,
            ) {
                return true;
            }
        }
        for (sum_idx, summary) in extra_summaries.iter().enumerate() {
            let mut active: u64 = Self::active_extra_blocks(bytes, summary);
            let block_base: usize = sum_idx << 6;
            while active != 0 {
                let rel_blk: usize = active.trailing_zeros() as usize;
                active &= active - 1;
                let block_idx: usize = block_base + rel_blk;
                let block: &AnchorBlock = unsafe { extra_masks.get_unchecked(block_idx) };
                let base: usize = (block_idx + 1) << 6;
                let mut extra_mask: u64 = self.apply_block_teddy_filter_hoisted(
                    bytes,
                    Self::prefilter_block_mask(
                        bytes,
                        (&block.first, &block.second, &block.penult, &block.last),
                        (block.len1, block.empty, block.req_slash),
                        &mut slash_state,
                    ),
                    block.teddy_mask,
                    &block.teddy_slots,
                    &mut teddy_state,
                    hoisted,
                );
                while extra_mask != 0 {
                    let idx: usize = base + (extra_mask.trailing_zeros() as usize);
                    extra_mask &= extra_mask - 1;
                    let (branch, path_aware, case_insensitive, _): &(
                        CompiledBranch,
                        bool,
                        bool,
                        usize,
                    ) = unsafe { branches.get_unchecked(idx) };
                    if Self::match_branch_cached(
                        branch,
                        candidate,
                        *path_aware,
                        *case_insensitive,
                        stack_buf,
                        heap_lower,
                        &mut lower_state,
                    ) {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Tests whether `candidate` matches at least one pattern in the set.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input string to match.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when any member pattern matches.
    #[inline]
    pub fn is_match(&self, candidate: &str) -> bool {
        let mut stack_buf: [MaybeUninit<u8>; 256] = [MaybeUninit::uninit(); 256];
        let mut heap_lower: String = String::new();
        self.is_match_with_scratch(candidate, &mut stack_buf, &mut heap_lower, None)
    }

    /// Issues a non-blocking L1 data-cache prefetch for a candidate byte pointer.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to prefetch into L1 cache.
    #[inline(always)]
    unsafe fn prefetch_l1(ptr: *const u8) {
        #[cfg(target_arch = "aarch64")]
        unsafe {
            asm!("prfm pldl1keep, [{p}]", p = in(reg) ptr, options(nostack, readonly, preserves_flags));
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            _mm_prefetch(ptr.cast::<i8>(), _MM_HINT_T0);
        }
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        let _: *const u8 = ptr;
    }

    /// Computes the raw 4-byte anchor prefilter mask for `bytes` without slash checking.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Candidate UTF-8 bytes.
    /// - `(&[u64; 256], &[u64; 256], &[u64; 256], &[u64; 256])` - `(first, second, penult, last)` anchor bitmask tables.
    /// - `(u64, u64)` - `(len1_mask, empty_mask)`.
    ///
    /// # Returns
    ///
    /// - `u64` - Candidate 64-branch anchor mask prior to slash filtering.
    #[inline(always)]
    fn raw_anchor_mask(
        bytes: &[u8],
        tables: (&[u64; 256], &[u64; 256], &[u64; 256], &[u64; 256]),
        len_flags: (u64, u64),
    ) -> u64 {
        let (first, second, penult, last): (&[u64; 256], &[u64; 256], &[u64; 256], &[u64; 256]) =
            tables;
        let (len1, empty): (u64, u64) = len_flags;
        let len: usize = bytes.len();
        if len >= 2 {
            unsafe {
                *first.get_unchecked(*bytes.get_unchecked(0) as usize)
                    & *second.get_unchecked(*bytes.get_unchecked(1) as usize)
                    & *penult.get_unchecked(*bytes.get_unchecked(len - 2) as usize)
                    & *last.get_unchecked(*bytes.get_unchecked(len - 1) as usize)
            }
        } else if len == 1 {
            let b0: usize = bytes[0] as usize;
            first[b0] & last[b0] & len1
        } else {
            empty
        }
    }

    /// Evaluates a candidate against the first 64-branch block given a precomputed raw anchor mask and pre-scanned Teddy `hit8` mask.
    ///
    /// # Arguments
    ///
    /// - `&str` - Candidate string.
    /// - `u64` - Precomputed raw anchor mask for the first 64 branches.
    /// - `u8` - Non-zero 8-bucket folded Teddy hit mask from a hoisted batch scan.
    /// - `&mut [MaybeUninit<u8>; 256]` - Reusable stack lowercase buffer.
    /// - `&mut String` - Reusable heap lowercase fallback buffer.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when any branch in the first 64 matches `candidate`.
    #[cold]
    fn eval_first_block_with_hoisted_hit(
        &self,
        candidate: &str,
        mut mask: u64,
        hit8: u8,
        stack_buf: &mut [MaybeUninit<u8>; 256],
        heap_lower: &mut String,
    ) -> bool {
        let Self {
            branches,
            req_slash_mask,
            teddy_mask,
            teddy_count,
            teddy_slots,
            teddy_lo0,
            teddy_hi0,
            teddy_lo1,
            teddy_hi1,
            teddy_lo2,
            teddy_hi2,
            ..
        } = self;
        let bytes: &[u8] = candidate.as_bytes();
        let hit_buckets: u16 = if *teddy_count <= 8 {
            u16::from(hit8)
        } else {
            unsafe {
                Self::scan_teddy_16(
                    bytes.as_ptr(),
                    bytes.len() - 2,
                    (teddy_lo0, teddy_hi0),
                    (teddy_lo1, teddy_hi1),
                    (teddy_lo2, teddy_hi2),
                )
            }
        };
        if hit_buckets == 0 {
            mask &= !*teddy_mask;
        } else {
            let mut allowed: u64 = 0;
            let mut rem_b: u16 = hit_buckets;
            while rem_b != 0 {
                let bucket: usize = rem_b.trailing_zeros() as usize;
                rem_b &= rem_b - 1;
                allowed |= unsafe { *teddy_slots.get_unchecked(bucket) };
            }
            mask = (mask & !*teddy_mask) | (mask & allowed);
        }
        if mask == 0 {
            return false;
        }
        if (mask & *req_slash_mask) != 0 && !has_byte_simd(bytes, PATH_SEP_BYTE) {
            mask &= !*req_slash_mask;
        }
        let mut lower_state: u8 = 0;
        while mask != 0 {
            let idx: usize = mask.trailing_zeros() as usize;
            mask &= mask - 1;
            let (branch, path_aware, case_insensitive, _): &(CompiledBranch, bool, bool, usize) =
                unsafe { branches.get_unchecked(idx) };
            if Self::match_branch_cached(
                branch,
                candidate,
                *path_aware,
                *case_insensitive,
                stack_buf,
                heap_lower,
                &mut lower_state,
            ) {
                return true;
            }
        }
        false
    }

    /// Evaluates a candidate against the first 64-branch block given a precomputed non-zero `raw_mask`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Candidate string.
    /// - `u64` - Precomputed raw anchor mask for the first 64 branches.
    /// - `&mut [MaybeUninit<u8>; 256]` - Reusable stack lowercase buffer.
    /// - `&mut String` - Reusable heap lowercase fallback buffer.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when any branch in the first 64 matches `candidate`.
    #[inline(always)]
    fn eval_first_block_with_mask(
        &self,
        candidate: &str,
        mut mask: u64,
        stack_buf: &mut [MaybeUninit<u8>; 256],
        heap_lower: &mut String,
    ) -> bool {
        let Self {
            branches,
            req_slash_mask,
            ..
        } = self;
        let bytes: &[u8] = candidate.as_bytes();
        if (mask & *req_slash_mask) != 0 && !has_byte_simd(bytes, PATH_SEP_BYTE) {
            mask &= !*req_slash_mask;
        }
        let mut lower_state: u8 = 0;
        while mask != 0 {
            let idx: usize = mask.trailing_zeros() as usize;
            mask &= mask - 1;
            let (branch, path_aware, case_insensitive, _): &(CompiledBranch, bool, bool, usize) =
                unsafe { branches.get_unchecked(idx) };
            if Self::match_branch_cached(
                branch,
                candidate,
                *path_aware,
                *case_insensitive,
                stack_buf,
                heap_lower,
                &mut lower_state,
            ) {
                return true;
            }
        }
        false
    }

    /// Evaluates one candidate against exact, 2-segment dir, and 1-segment dir tables reusing precomputed `h2`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Candidate path string.
    /// - `bool` - Whether `exact` contains entries.
    /// - `bool` - Whether `dir2` contains entries.
    /// - `bool` - Whether `dir1` contains entries.
    /// - `usize` - Precomputed 8-bit `last2_bit_index` (`usize::MAX` when `candidate.len() < 2`).
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when any exact or directory-prefix pattern matches.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn match_dir_or_exact(
        &self,
        candidate: &str,
        has_exact: bool,
        has_dir2: bool,
        has_dir1: bool,
        h2: usize,
    ) -> bool {
        let Self {
            exact,
            min_exact_len,
            max_exact_len,
            dir1,
            dir2,
            ..
        } = self;
        let len: usize = candidate.len();
        if has_exact
            && len >= *min_exact_len
            && len <= *max_exact_len
            && exact.contains_key(candidate)
        {
            return true;
        }
        if h2 == usize::MAX {
            return false;
        }
        (has_dir2 && dir2.is_match_with_h2(candidate, true, h2))
            || (has_dir1 && dir1.is_match_with_h2(candidate, false, h2))
    }

    /// Computes `(may_match, h2)` against `last2_bits` in one `u16` load and multiply (`h2 = usize::MAX` if `len < 2`).
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Candidate UTF-8 bytes.
    /// - `&[u64; 4]` - 256-bit 2-byte trailing suffix-pair filter.
    ///
    /// # Returns
    ///
    /// - `(bool, usize)` - `(may_match, h2)`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn probe_last2_h2(bytes: &[u8], last2_bits: &[u64; 4]) -> (bool, usize) {
        let len: usize = bytes.len();
        if len < 2 {
            let allow_short: bool =
                (last2_bits[0] & last2_bits[1] & last2_bits[2] & last2_bits[3]) == u64::MAX;
            return (allow_short, usize::MAX);
        }
        let ptr: *const u8 = bytes.as_ptr();
        let pair: u32 = u32::from(u16::from_le(unsafe {
            read_unaligned(ptr.add(len - 2).cast::<u16>())
        }));
        let h: usize = (pair.wrapping_mul(0x9E37_79B1) >> 24) as usize;
        let ok: bool = ((unsafe { *last2_bits.get_unchecked(h >> 6) } >> (h & 63)) & 1) != 0;
        (ok, h)
    }

    /// Tests a batch of `candidates` for membership against the set into reusable `out` using hoisted SIMD Teddy and 4-way prefetched anchor filtering.
    ///
    /// Hoists folded 8-bucket Teddy SIMD tables once across the entire batch and software-prefetches
    /// upcoming candidate strings 4-ahead with zero per-candidate heap allocation.
    ///
    /// # Arguments
    ///
    /// - `&[S]` - Slice of candidate strings to evaluate.
    /// - `&mut Vec<bool>` - Reusable output buffer cleared and populated in input order.
    #[inline]
    pub fn matches_batch_into<S>(&self, candidates: &[S], out: &mut Vec<bool>)
    where
        S: AsRef<str>,
    {
        out.clear();
        let len: usize = candidates.len();
        if len == 0 {
            return;
        }
        out.reserve(len);
        let dst: *mut bool = out.as_mut_ptr();
        let Self {
            exact,
            dir1,
            dir2,
            dir_exact_last2,
            branches,
            first_masks,
            second_masks,
            penult_masks,
            last_masks,
            len1_mask,
            empty_mask,
            teddy_mask,
            teddy_fold_lo0,
            teddy_fold_hi0,
            teddy_fold_lo1,
            teddy_fold_hi1,
            teddy_fold_lo2,
            teddy_fold_hi2,
            extra_masks,
            extra_summaries,
            ..
        } = self;
        if branches.is_empty() {
            let has_exact: bool = !exact.is_empty();
            let has_dir1: bool = !dir1.is_empty();
            let has_dir2: bool = !dir2.is_empty();
            let mut i: usize = 0;
            while i + 4 <= len {
                if i + 8 <= len {
                    unsafe {
                        Self::prefetch_l1(candidates.get_unchecked(i + 4).as_ref().as_ptr());
                        Self::prefetch_l1(candidates.get_unchecked(i + 5).as_ref().as_ptr());
                        Self::prefetch_l1(candidates.get_unchecked(i + 6).as_ref().as_ptr());
                        Self::prefetch_l1(candidates.get_unchecked(i + 7).as_ref().as_ptr());
                    }
                }
                let s0: &str = unsafe { candidates.get_unchecked(i).as_ref() };
                let s1: &str = unsafe { candidates.get_unchecked(i + 1).as_ref() };
                let s2: &str = unsafe { candidates.get_unchecked(i + 2).as_ref() };
                let s3: &str = unsafe { candidates.get_unchecked(i + 3).as_ref() };
                let (p0, h0): (bool, usize) = Self::probe_last2_h2(s0.as_bytes(), dir_exact_last2);
                let (p1, h1): (bool, usize) = Self::probe_last2_h2(s1.as_bytes(), dir_exact_last2);
                let (p2, h2): (bool, usize) = Self::probe_last2_h2(s2.as_bytes(), dir_exact_last2);
                let (p3, h3): (bool, usize) = Self::probe_last2_h2(s3.as_bytes(), dir_exact_last2);
                if !((p0 | p1) | (p2 | p3)) {
                    unsafe {
                        dst.add(i).write(false);
                        dst.add(i + 1).write(false);
                        dst.add(i + 2).write(false);
                        dst.add(i + 3).write(false);
                    }
                    i += 4;
                    continue;
                }
                let r0: bool = p0 && self.match_dir_or_exact(s0, has_exact, has_dir2, has_dir1, h0);
                let r1: bool = p1 && self.match_dir_or_exact(s1, has_exact, has_dir2, has_dir1, h1);
                let r2: bool = p2 && self.match_dir_or_exact(s2, has_exact, has_dir2, has_dir1, h2);
                let r3: bool = p3 && self.match_dir_or_exact(s3, has_exact, has_dir2, has_dir1, h3);
                unsafe {
                    dst.add(i).write(r0);
                    dst.add(i + 1).write(r1);
                    dst.add(i + 2).write(r2);
                    dst.add(i + 3).write(r3);
                }
                i += 4;
            }
            while i < len {
                let s: &str = unsafe { candidates.get_unchecked(i).as_ref() };
                let (p, h): (bool, usize) = Self::probe_last2_h2(s.as_bytes(), dir_exact_last2);
                let r: bool = p && self.match_dir_or_exact(s, has_exact, has_dir2, has_dir1, h);
                unsafe {
                    dst.add(i).write(r);
                }
                i += 1;
            }
            unsafe {
                out.set_len(len);
            }
            return;
        }
        if extra_masks.is_empty() {
            let has_exact: bool = !exact.is_empty();
            let has_dir1: bool = !dir1.is_empty();
            let has_dir2: bool = !dir2.is_empty();
            let has_dir_or_exact: bool = (has_exact || has_dir1) || has_dir2;
            let tables: (&[u64; 256], &[u64; 256], &[u64; 256], &[u64; 256]) =
                (first_masks, second_masks, penult_masks, last_masks);
            let flags: (u64, u64) = (*len1_mask, *empty_mask);
            let mut stack_buf: [MaybeUninit<u8>; 256] = [MaybeUninit::uninit(); 256];
            let mut heap_lower: String = String::new();
            let t_mask: u64 = *teddy_mask;
            if t_mask != 0 {
                let hoisted: HoistedTeddy8<'_> = HoistedTeddy8::load(
                    (teddy_fold_lo0, teddy_fold_hi0),
                    (teddy_fold_lo1, teddy_fold_hi1),
                    (teddy_fold_lo2, teddy_fold_hi2),
                );
                let mut i: usize = 0;
                while i + 4 <= len {
                    if i + 8 <= len {
                        unsafe {
                            Self::prefetch_l1(candidates.get_unchecked(i + 4).as_ref().as_ptr());
                            Self::prefetch_l1(candidates.get_unchecked(i + 5).as_ref().as_ptr());
                            Self::prefetch_l1(candidates.get_unchecked(i + 6).as_ref().as_ptr());
                            Self::prefetch_l1(candidates.get_unchecked(i + 7).as_ref().as_ptr());
                        }
                    }
                    let s0: &str = unsafe { candidates.get_unchecked(i).as_ref() };
                    let s1: &str = unsafe { candidates.get_unchecked(i + 1).as_ref() };
                    let s2: &str = unsafe { candidates.get_unchecked(i + 2).as_ref() };
                    let s3: &str = unsafe { candidates.get_unchecked(i + 3).as_ref() };
                    let (e0, e1, e2, e3): (bool, bool, bool, bool) = if has_dir_or_exact {
                        let (p0, h0): (bool, usize) =
                            Self::probe_last2_h2(s0.as_bytes(), dir_exact_last2);
                        let (p1, h1): (bool, usize) =
                            Self::probe_last2_h2(s1.as_bytes(), dir_exact_last2);
                        let (p2, h2): (bool, usize) =
                            Self::probe_last2_h2(s2.as_bytes(), dir_exact_last2);
                        let (p3, h3): (bool, usize) =
                            Self::probe_last2_h2(s3.as_bytes(), dir_exact_last2);
                        (
                            p0 && self.match_dir_or_exact(s0, has_exact, has_dir2, has_dir1, h0),
                            p1 && self.match_dir_or_exact(s1, has_exact, has_dir2, has_dir1, h1),
                            p2 && self.match_dir_or_exact(s2, has_exact, has_dir2, has_dir1, h2),
                            p3 && self.match_dir_or_exact(s3, has_exact, has_dir2, has_dir1, h3),
                        )
                    } else {
                        (false, false, false, false)
                    };
                    let m0: u64 = if e0 {
                        0
                    } else {
                        Self::raw_anchor_mask(s0.as_bytes(), tables, flags)
                    };
                    let m1: u64 = if e1 {
                        0
                    } else {
                        Self::raw_anchor_mask(s1.as_bytes(), tables, flags)
                    };
                    let m2: u64 = if e2 {
                        0
                    } else {
                        Self::raw_anchor_mask(s2.as_bytes(), tables, flags)
                    };
                    let m3: u64 = if e3 {
                        0
                    } else {
                        Self::raw_anchor_mask(s3.as_bytes(), tables, flags)
                    };
                    if ((m0 | m1) | (m2 | m3)) == 0 {
                        unsafe {
                            dst.add(i).write(e0);
                            dst.add(i + 1).write(e1);
                            dst.add(i + 2).write(e2);
                            dst.add(i + 3).write(e3);
                        }
                    } else {
                        let cands4: [&str; 4] = [s0, s1, s2, s3];
                        let hits4: [bool; 4] = [e0, e1, e2, e3];
                        let masks4: [u64; 4] = [m0, m1, m2, m3];
                        let mut lane: usize = 0;
                        while lane < 4 {
                            let res: bool = if hits4[lane] {
                                true
                            } else {
                                let mut m: u64 = masks4[lane];
                                if m == 0 {
                                    false
                                } else if (m & t_mask) != 0 {
                                    let s: &str = cands4[lane];
                                    let hit8: u8 = hoisted.scan(s.as_bytes());
                                    if hit8 == 0 {
                                        m &= !t_mask;
                                        m != 0
                                            && self.eval_first_block_with_mask(
                                                s,
                                                m,
                                                &mut stack_buf,
                                                &mut heap_lower,
                                            )
                                    } else {
                                        self.eval_first_block_with_hoisted_hit(
                                            s,
                                            m,
                                            hit8,
                                            &mut stack_buf,
                                            &mut heap_lower,
                                        )
                                    }
                                } else {
                                    self.eval_first_block_with_mask(
                                        cands4[lane],
                                        m,
                                        &mut stack_buf,
                                        &mut heap_lower,
                                    )
                                }
                            };
                            unsafe {
                                dst.add(i + lane).write(res);
                            }
                            lane += 1;
                        }
                    }
                    i += 4;
                }
                while i < len {
                    let s: &str = unsafe { candidates.get_unchecked(i).as_ref() };
                    let dir_hit: bool = if has_dir_or_exact {
                        let (p, h): (bool, usize) =
                            Self::probe_last2_h2(s.as_bytes(), dir_exact_last2);
                        p && self.match_dir_or_exact(s, has_exact, has_dir2, has_dir1, h)
                    } else {
                        false
                    };
                    let matched: bool = if dir_hit {
                        true
                    } else {
                        let mut m: u64 = Self::raw_anchor_mask(s.as_bytes(), tables, flags);
                        if m == 0 {
                            false
                        } else if (m & t_mask) != 0 {
                            let hit8: u8 = hoisted.scan(s.as_bytes());
                            if hit8 == 0 {
                                m &= !t_mask;
                                m != 0
                                    && self.eval_first_block_with_mask(
                                        s,
                                        m,
                                        &mut stack_buf,
                                        &mut heap_lower,
                                    )
                            } else {
                                self.eval_first_block_with_hoisted_hit(
                                    s,
                                    m,
                                    hit8,
                                    &mut stack_buf,
                                    &mut heap_lower,
                                )
                            }
                        } else {
                            self.eval_first_block_with_mask(s, m, &mut stack_buf, &mut heap_lower)
                        }
                    };
                    unsafe {
                        dst.add(i).write(matched);
                    }
                    i += 1;
                }
                unsafe {
                    out.set_len(len);
                }
                return;
            }
            let mut i: usize = 0;
            while i + 4 <= len {
                if i + 8 <= len {
                    unsafe {
                        Self::prefetch_l1(candidates.get_unchecked(i + 4).as_ref().as_ptr());
                        Self::prefetch_l1(candidates.get_unchecked(i + 5).as_ref().as_ptr());
                        Self::prefetch_l1(candidates.get_unchecked(i + 6).as_ref().as_ptr());
                        Self::prefetch_l1(candidates.get_unchecked(i + 7).as_ref().as_ptr());
                    }
                }
                let s0: &str = unsafe { candidates.get_unchecked(i).as_ref() };
                let s1: &str = unsafe { candidates.get_unchecked(i + 1).as_ref() };
                let s2: &str = unsafe { candidates.get_unchecked(i + 2).as_ref() };
                let s3: &str = unsafe { candidates.get_unchecked(i + 3).as_ref() };
                let (e0, e1, e2, e3): (bool, bool, bool, bool) = if has_dir_or_exact {
                    let (p0, h0): (bool, usize) =
                        Self::probe_last2_h2(s0.as_bytes(), dir_exact_last2);
                    let (p1, h1): (bool, usize) =
                        Self::probe_last2_h2(s1.as_bytes(), dir_exact_last2);
                    let (p2, h2): (bool, usize) =
                        Self::probe_last2_h2(s2.as_bytes(), dir_exact_last2);
                    let (p3, h3): (bool, usize) =
                        Self::probe_last2_h2(s3.as_bytes(), dir_exact_last2);
                    (
                        p0 && self.match_dir_or_exact(s0, has_exact, has_dir2, has_dir1, h0),
                        p1 && self.match_dir_or_exact(s1, has_exact, has_dir2, has_dir1, h1),
                        p2 && self.match_dir_or_exact(s2, has_exact, has_dir2, has_dir1, h2),
                        p3 && self.match_dir_or_exact(s3, has_exact, has_dir2, has_dir1, h3),
                    )
                } else {
                    (false, false, false, false)
                };
                let m0: u64 = if e0 {
                    0
                } else {
                    Self::raw_anchor_mask(s0.as_bytes(), tables, flags)
                };
                let m1: u64 = if e1 {
                    0
                } else {
                    Self::raw_anchor_mask(s1.as_bytes(), tables, flags)
                };
                let m2: u64 = if e2 {
                    0
                } else {
                    Self::raw_anchor_mask(s2.as_bytes(), tables, flags)
                };
                let m3: u64 = if e3 {
                    0
                } else {
                    Self::raw_anchor_mask(s3.as_bytes(), tables, flags)
                };
                if ((m0 | m1) | (m2 | m3)) == 0 {
                    unsafe {
                        dst.add(i).write(e0);
                        dst.add(i + 1).write(e1);
                        dst.add(i + 2).write(e2);
                        dst.add(i + 3).write(e3);
                    }
                } else {
                    let r0: bool = e0
                        || (m0 != 0
                            && self.eval_first_block_with_mask(
                                s0,
                                m0,
                                &mut stack_buf,
                                &mut heap_lower,
                            ));
                    let r1: bool = e1
                        || (m1 != 0
                            && self.eval_first_block_with_mask(
                                s1,
                                m1,
                                &mut stack_buf,
                                &mut heap_lower,
                            ));
                    let r2: bool = e2
                        || (m2 != 0
                            && self.eval_first_block_with_mask(
                                s2,
                                m2,
                                &mut stack_buf,
                                &mut heap_lower,
                            ));
                    let r3: bool = e3
                        || (m3 != 0
                            && self.eval_first_block_with_mask(
                                s3,
                                m3,
                                &mut stack_buf,
                                &mut heap_lower,
                            ));
                    unsafe {
                        dst.add(i).write(r0);
                        dst.add(i + 1).write(r1);
                        dst.add(i + 2).write(r2);
                        dst.add(i + 3).write(r3);
                    }
                }
                i += 4;
            }
            while i < len {
                let s: &str = unsafe { candidates.get_unchecked(i).as_ref() };
                let dir_hit: bool = if has_dir_or_exact {
                    let (p, h): (bool, usize) = Self::probe_last2_h2(s.as_bytes(), dir_exact_last2);
                    p && self.match_dir_or_exact(s, has_exact, has_dir2, has_dir1, h)
                } else {
                    false
                };
                let r: bool = dir_hit || {
                    let m: u64 = Self::raw_anchor_mask(s.as_bytes(), tables, flags);
                    m != 0 && self.eval_first_block_with_mask(s, m, &mut stack_buf, &mut heap_lower)
                };
                unsafe {
                    dst.add(i).write(r);
                }
                i += 1;
            }
            unsafe {
                out.set_len(len);
            }
            return;
        }
        let hoisted_storage: HoistedTeddy8<'_> = HoistedTeddy8::load(
            (teddy_fold_lo0, teddy_fold_hi0),
            (teddy_fold_lo1, teddy_fold_hi1),
            (teddy_fold_lo2, teddy_fold_hi2),
        );
        let hoisted_opt: Option<&HoistedTeddy8<'_>> = Some(&hoisted_storage);
        let mut stack_buf: [MaybeUninit<u8>; 256] = [MaybeUninit::uninit(); 256];
        let mut heap_lower: String = String::new();
        let has_dir_or_exact: bool = (!exact.is_empty() || !dir1.is_empty()) || !dir2.is_empty();
        if !has_dir_or_exact && extra_summaries.len() == 1 {
            let tables: (&[u64; 256], &[u64; 256], &[u64; 256], &[u64; 256]) =
                (first_masks, second_masks, penult_masks, last_masks);
            let flags: (u64, u64) = (*len1_mask, *empty_mask);
            let sum0: &ExtraBlockSummary = unsafe { extra_summaries.get_unchecked(0) };
            let mut i: usize = 0;
            while i + 4 <= len {
                if i + 8 <= len {
                    unsafe {
                        Self::prefetch_l1(candidates.get_unchecked(i + 4).as_ref().as_ptr());
                        Self::prefetch_l1(candidates.get_unchecked(i + 5).as_ref().as_ptr());
                        Self::prefetch_l1(candidates.get_unchecked(i + 6).as_ref().as_ptr());
                        Self::prefetch_l1(candidates.get_unchecked(i + 7).as_ref().as_ptr());
                    }
                }
                let s0: &str = unsafe { candidates.get_unchecked(i).as_ref() };
                let s1: &str = unsafe { candidates.get_unchecked(i + 1).as_ref() };
                let s2: &str = unsafe { candidates.get_unchecked(i + 2).as_ref() };
                let s3: &str = unsafe { candidates.get_unchecked(i + 3).as_ref() };
                let b0: &[u8] = s0.as_bytes();
                let b1: &[u8] = s1.as_bytes();
                let b2: &[u8] = s2.as_bytes();
                let b3: &[u8] = s3.as_bytes();
                let a0: u64 =
                    Self::raw_anchor_mask(b0, tables, flags) | Self::active_extra_blocks(b0, sum0);
                let a1: u64 =
                    Self::raw_anchor_mask(b1, tables, flags) | Self::active_extra_blocks(b1, sum0);
                let a2: u64 =
                    Self::raw_anchor_mask(b2, tables, flags) | Self::active_extra_blocks(b2, sum0);
                let a3: u64 =
                    Self::raw_anchor_mask(b3, tables, flags) | Self::active_extra_blocks(b3, sum0);
                if ((a0 | a1) | (a2 | a3)) == 0 {
                    unsafe {
                        dst.add(i).write(false);
                        dst.add(i + 1).write(false);
                        dst.add(i + 2).write(false);
                        dst.add(i + 3).write(false);
                    }
                } else {
                    unsafe {
                        dst.add(i).write(
                            a0 != 0
                                && self.is_match_with_scratch(
                                    s0,
                                    &mut stack_buf,
                                    &mut heap_lower,
                                    hoisted_opt,
                                ),
                        );
                        dst.add(i + 1).write(
                            a1 != 0
                                && self.is_match_with_scratch(
                                    s1,
                                    &mut stack_buf,
                                    &mut heap_lower,
                                    hoisted_opt,
                                ),
                        );
                        dst.add(i + 2).write(
                            a2 != 0
                                && self.is_match_with_scratch(
                                    s2,
                                    &mut stack_buf,
                                    &mut heap_lower,
                                    hoisted_opt,
                                ),
                        );
                        dst.add(i + 3).write(
                            a3 != 0
                                && self.is_match_with_scratch(
                                    s3,
                                    &mut stack_buf,
                                    &mut heap_lower,
                                    hoisted_opt,
                                ),
                        );
                    }
                }
                i += 4;
            }
            while i < len {
                let s: &str = unsafe { candidates.get_unchecked(i).as_ref() };
                let b: &[u8] = s.as_bytes();
                let active: u64 =
                    Self::raw_anchor_mask(b, tables, flags) | Self::active_extra_blocks(b, sum0);
                unsafe {
                    dst.add(i).write(
                        active != 0
                            && self.is_match_with_scratch(
                                s,
                                &mut stack_buf,
                                &mut heap_lower,
                                hoisted_opt,
                            ),
                    );
                }
                i += 1;
            }
            unsafe {
                out.set_len(len);
            }
            return;
        }
        let mut i: usize = 0;
        while i + 4 <= len {
            if i + 8 <= len {
                unsafe {
                    Self::prefetch_l1(candidates.get_unchecked(i + 4).as_ref().as_ptr());
                    Self::prefetch_l1(candidates.get_unchecked(i + 5).as_ref().as_ptr());
                    Self::prefetch_l1(candidates.get_unchecked(i + 6).as_ref().as_ptr());
                    Self::prefetch_l1(candidates.get_unchecked(i + 7).as_ref().as_ptr());
                }
            }
            unsafe {
                dst.add(i).write(self.is_match_with_scratch(
                    candidates.get_unchecked(i).as_ref(),
                    &mut stack_buf,
                    &mut heap_lower,
                    hoisted_opt,
                ));
                dst.add(i + 1).write(self.is_match_with_scratch(
                    candidates.get_unchecked(i + 1).as_ref(),
                    &mut stack_buf,
                    &mut heap_lower,
                    hoisted_opt,
                ));
                dst.add(i + 2).write(self.is_match_with_scratch(
                    candidates.get_unchecked(i + 2).as_ref(),
                    &mut stack_buf,
                    &mut heap_lower,
                    hoisted_opt,
                ));
                dst.add(i + 3).write(self.is_match_with_scratch(
                    candidates.get_unchecked(i + 3).as_ref(),
                    &mut stack_buf,
                    &mut heap_lower,
                    hoisted_opt,
                ));
            }
            i += 4;
        }
        while i < len {
            unsafe {
                dst.add(i).write(self.is_match_with_scratch(
                    candidates.get_unchecked(i).as_ref(),
                    &mut stack_buf,
                    &mut heap_lower,
                    hoisted_opt,
                ));
            }
            i += 1;
        }
        unsafe {
            out.set_len(len);
        }
    }

    /// Tests a batch of `candidates` against any pattern in this set into reusable `out` via vectorized 4-way anchor + SIMD Teddy filtering.
    ///
    /// # Arguments
    ///
    /// - `&[S]` - Slice of candidate strings to evaluate.
    /// - `&mut Vec<bool>` - Reusable output buffer cleared and populated in input order.
    #[inline(always)]
    pub fn matches_any_batch_into<S>(&self, candidates: &[S], out: &mut Vec<bool>)
    where
        S: AsRef<str>,
    {
        self.matches_batch_into(candidates, out);
    }

    /// Returns the lowest insertion index of any pattern matching `candidate`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input string to match.
    ///
    /// # Returns
    ///
    /// - `Option<usize>` - Earliest matching pattern index, or `None` when unmatched.
    pub fn first_match(&self, candidate: &str) -> Option<usize> {
        let Self {
            exact,
            min_exact_len,
            max_exact_len,
            dir1,
            dir2,
            dir_exact_last2,
            branches,
            first_masks,
            second_masks,
            penult_masks,
            last_masks,
            len1_mask,
            empty_mask,
            req_slash_mask,
            teddy_mask,
            teddy_slots,
            extra_masks,
            extra_summaries,
            ..
        } = self;
        let bytes: &[u8] = candidate.as_bytes();
        let len: usize = bytes.len();
        let mut best: Option<usize> = None;
        let (may_dir_exact, h2): (bool, usize) = Self::probe_last2_h2(bytes, dir_exact_last2);
        if may_dir_exact {
            if len >= *min_exact_len && len <= *max_exact_len {
                best = exact.get(candidate).copied();
                if best == Some(0) {
                    return best;
                }
            }
            if h2 != usize::MAX {
                if !dir2.is_empty() {
                    dir2.first_match_with_h2(candidate, true, h2, &mut best);
                    if best == Some(0) {
                        return best;
                    }
                }
                if !dir1.is_empty() {
                    dir1.first_match_with_h2(candidate, false, h2, &mut best);
                    if best == Some(0) {
                        return best;
                    }
                }
            }
        }
        if branches.is_empty() {
            return best;
        }
        let mut stack_buf: [MaybeUninit<u8>; 256] = [MaybeUninit::uninit(); 256];
        let mut heap_lower: String = String::new();
        let mut lower_state: u8 = 0;
        let mut slash_state: u8 = 0;
        let mut teddy_state: u32 = 0;
        let mut mask: u64 = self.apply_block_teddy_filter(
            bytes,
            Self::prefilter_block_mask(
                bytes,
                (first_masks, second_masks, penult_masks, last_masks),
                (*len1_mask, *empty_mask, *req_slash_mask),
                &mut slash_state,
            ),
            *teddy_mask,
            teddy_slots,
            &mut teddy_state,
        );
        while mask != 0 {
            let idx: usize = mask.trailing_zeros() as usize;
            mask &= mask - 1;
            let (branch, path_aware, case_insensitive, pat_idx): &(
                CompiledBranch,
                bool,
                bool,
                usize,
            ) = unsafe { branches.get_unchecked(idx) };
            if best.is_some_and(|cur: usize| *pat_idx >= cur) {
                return best;
            }
            if Self::match_branch_cached(
                branch,
                candidate,
                *path_aware,
                *case_insensitive,
                &mut stack_buf,
                &mut heap_lower,
                &mut lower_state,
            ) {
                return Some(*pat_idx);
            }
        }
        for (sum_idx, summary) in extra_summaries.iter().enumerate() {
            let mut active: u64 = Self::active_extra_blocks(bytes, summary);
            let block_base: usize = sum_idx << 6;
            while active != 0 {
                let rel_blk: usize = active.trailing_zeros() as usize;
                active &= active - 1;
                let block_idx: usize = block_base + rel_blk;
                let block: &AnchorBlock = unsafe { extra_masks.get_unchecked(block_idx) };
                let base: usize = (block_idx + 1) << 6;
                let mut extra_mask: u64 = self.apply_block_teddy_filter(
                    bytes,
                    Self::prefilter_block_mask(
                        bytes,
                        (&block.first, &block.second, &block.penult, &block.last),
                        (block.len1, block.empty, block.req_slash),
                        &mut slash_state,
                    ),
                    block.teddy_mask,
                    &block.teddy_slots,
                    &mut teddy_state,
                );
                while extra_mask != 0 {
                    let idx: usize = base + (extra_mask.trailing_zeros() as usize);
                    extra_mask &= extra_mask - 1;
                    let (branch, path_aware, case_insensitive, pat_idx): &(
                        CompiledBranch,
                        bool,
                        bool,
                        usize,
                    ) = unsafe { branches.get_unchecked(idx) };
                    if best.is_some_and(|cur: usize| *pat_idx >= cur) {
                        return best;
                    }
                    if Self::match_branch_cached(
                        branch,
                        candidate,
                        *path_aware,
                        *case_insensitive,
                        &mut stack_buf,
                        &mut heap_lower,
                        &mut lower_state,
                    ) {
                        return Some(*pat_idx);
                    }
                }
            }
        }
        best
    }

    /// Returns sorted unique insertion indices of all patterns matching `candidate`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input string to match.
    ///
    /// # Returns
    ///
    /// - `Vec<usize>` - Ascending unique matching pattern indices.
    pub fn matches(&self, candidate: &str) -> Vec<usize> {
        let Self {
            exact,
            min_exact_len,
            max_exact_len,
            dir1,
            dir2,
            dir_exact_last2,
            branches,
            first_masks,
            second_masks,
            penult_masks,
            last_masks,
            len1_mask,
            empty_mask,
            req_slash_mask,
            teddy_mask,
            teddy_slots,
            extra_masks,
            extra_summaries,
            ..
        } = self;
        let bytes: &[u8] = candidate.as_bytes();
        let len: usize = bytes.len();
        let mut exact_idx: Option<usize> = None;
        let mut matched: Vec<usize> = Vec::new();
        let mut has_dir2_matches: bool = false;
        let mut has_dir1_matches: bool = false;
        let (may_dir_exact, h2): (bool, usize) = Self::probe_last2_h2(bytes, dir_exact_last2);
        if may_dir_exact {
            if len >= *min_exact_len && len <= *max_exact_len {
                exact_idx = exact.get(candidate).copied();
            }
            if h2 != usize::MAX {
                if !dir2.is_empty() {
                    has_dir2_matches = dir2.matches_with_h2(candidate, true, h2, &mut matched);
                }
                if !dir1.is_empty() {
                    has_dir1_matches = dir1.matches_with_h2(candidate, false, h2, &mut matched);
                }
            }
        }
        let dir_count: usize = matched.len();
        let has_dir_matches: bool = has_dir1_matches || has_dir2_matches;
        let mut needs_sort: bool = has_dir1_matches && has_dir2_matches;
        if !branches.is_empty() {
            let mut stack_buf: [MaybeUninit<u8>; 256] = [MaybeUninit::uninit(); 256];
            let mut heap_lower: String = String::new();
            let mut lower_state: u8 = 0;
            let mut slash_state: u8 = 0;
            let mut teddy_state: u32 = 0;
            let mut mask: u64 = self.apply_block_teddy_filter(
                bytes,
                Self::prefilter_block_mask(
                    bytes,
                    (first_masks, second_masks, penult_masks, last_masks),
                    (*len1_mask, *empty_mask, *req_slash_mask),
                    &mut slash_state,
                ),
                *teddy_mask,
                teddy_slots,
                &mut teddy_state,
            );
            while mask != 0 {
                let idx: usize = mask.trailing_zeros() as usize;
                mask &= mask - 1;
                let (branch, path_aware, case_insensitive, pat_idx): &(
                    CompiledBranch,
                    bool,
                    bool,
                    usize,
                ) = unsafe { branches.get_unchecked(idx) };
                if matched.last() == Some(pat_idx) {
                    continue;
                }
                if Self::match_branch_cached(
                    branch,
                    candidate,
                    *path_aware,
                    *case_insensitive,
                    &mut stack_buf,
                    &mut heap_lower,
                    &mut lower_state,
                ) {
                    matched.push(*pat_idx);
                }
            }
            for (sum_idx, summary) in extra_summaries.iter().enumerate() {
                let mut active: u64 = Self::active_extra_blocks(bytes, summary);
                let block_base: usize = sum_idx << 6;
                while active != 0 {
                    let rel_blk: usize = active.trailing_zeros() as usize;
                    active &= active - 1;
                    let block_idx: usize = block_base + rel_blk;
                    let block: &AnchorBlock = unsafe { extra_masks.get_unchecked(block_idx) };
                    let base: usize = (block_idx + 1) << 6;
                    let mut extra_mask: u64 = self.apply_block_teddy_filter(
                        bytes,
                        Self::prefilter_block_mask(
                            bytes,
                            (&block.first, &block.second, &block.penult, &block.last),
                            (block.len1, block.empty, block.req_slash),
                            &mut slash_state,
                        ),
                        block.teddy_mask,
                        &block.teddy_slots,
                        &mut teddy_state,
                    );
                    while extra_mask != 0 {
                        let idx: usize = base + (extra_mask.trailing_zeros() as usize);
                        extra_mask &= extra_mask - 1;
                        let (branch, path_aware, case_insensitive, pat_idx): &(
                            CompiledBranch,
                            bool,
                            bool,
                            usize,
                        ) = unsafe { branches.get_unchecked(idx) };
                        if matched.last() == Some(pat_idx) {
                            continue;
                        }
                        if Self::match_branch_cached(
                            branch,
                            candidate,
                            *path_aware,
                            *case_insensitive,
                            &mut stack_buf,
                            &mut heap_lower,
                            &mut lower_state,
                        ) {
                            matched.push(*pat_idx);
                        }
                    }
                }
            }
        }
        if has_dir_matches && matched.len() > dir_count {
            needs_sort = true;
        }
        if needs_sort {
            matched.sort_unstable();
            matched.dedup();
        }
        if let Some(eidx) = exact_idx {
            let pos: usize = matched.partition_point(|&v: &usize| v < eidx);
            matched.insert(pos, eidx);
        }
        matched
    }
}
