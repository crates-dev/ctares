use super::*;

/// Construction and bitmap helpers for [`TbmNode`].
impl TbmNode {
    /// Creates an empty 16-byte 4-bit Tree-Bitmap node.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty node with cleared bitmaps and zeroed slots.
    #[inline(always)]
    pub(crate) const fn new() -> Self {
        Self {
            internal_bitmap: 0,
            child_bitmap: 0,
            val_slot: 0,
            child_slot: 0,
            dir_best: 0,
        }
    }

    /// Computes the bit position (`0..=14`) in `internal_bitmap` for sub-prefix `(sub_len, sub_val)`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Sub-prefix length within the 4-bit stride (`0..=3`).
    /// - `u32` - Sub-prefix bit pattern (`0..(1 << sub_len)`).
    ///
    /// # Returns
    ///
    /// - `u32` - Bit index in `0..=14`.
    #[inline(always)]
    pub(crate) const fn internal_bit_pos(sub_len: u32, sub_val: u32) -> u32 {
        ((1u32 << sub_len) - 1) + sub_val
    }

    /// Returns the packed value handle at logical rank `idx` (`< internal_bitmap.count_ones()`).
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Base pointer to `TbmTrie::pool`.
    /// - `usize` - Zero-based rank among set bits in `internal_bitmap`.
    ///
    /// # Returns
    ///
    /// - `u32` - Stored value slot index.
    #[inline(always)]
    pub(crate) unsafe fn val_at(&self, pool_ptr: *const u32, idx: usize) -> u32 {
        let Self {
            internal_bitmap,
            val_slot,
            ..
        } = self;
        if (*internal_bitmap & (*internal_bitmap - 1)) == 0 {
            *val_slot
        } else {
            unsafe { *pool_ptr.add((*val_slot as usize) + idx) }
        }
    }

    /// Returns the child node index at logical rank `idx` (`< child_bitmap.count_ones()`).
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Base pointer to `TbmTrie::pool`.
    /// - `usize` - Zero-based rank among set bits in `child_bitmap`.
    ///
    /// # Returns
    ///
    /// - `u32` - Stored child node arena index.
    #[inline(always)]
    pub(crate) unsafe fn child_at(&self, pool_ptr: *const u32, idx: usize) -> u32 {
        let Self {
            child_bitmap,
            child_slot,
            ..
        } = self;
        if (*child_bitmap & (*child_bitmap - 1)) == 0 {
            *child_slot
        } else {
            unsafe { *pool_ptr.add((*child_slot as usize) + idx) }
        }
    }

    /// Finds the longest matching internal prefix value (`+1`) for `nibble`, or `0` if none matches.
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Base pointer to `TbmTrie::pool`.
    /// - `usize` - 4-bit nibble value (`0..=15`).
    ///
    /// # Returns
    ///
    /// - `u32` - `val_id + 1` of the longest internal match, or `0` when absent.
    #[inline(always)]
    pub(crate) unsafe fn best_internal_for_nibble(
        &self,
        pool_ptr: *const u32,
        nibble: usize,
    ) -> u32 {
        let Self {
            internal_bitmap,
            val_slot,
            ..
        } = self;
        let masked: u16 = *internal_bitmap & unsafe { *TBM_PREFIX_MASKS.get_unchecked(nibble) };
        if masked == 0 {
            return 0;
        }
        if (*internal_bitmap & (*internal_bitmap - 1)) == 0 {
            return *val_slot + 1;
        }
        let bit: u32 = TBM_BITMAP_TOP_BIT - masked.leading_zeros();
        let idx: usize = (*internal_bitmap & ((1u16 << bit) - 1)).count_ones() as usize;
        (unsafe { *pool_ptr.add((*val_slot as usize) + idx) }) + 1
    }

    /// Returns the child node index for `nibble`, or `None` when absent.
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Base pointer to `TbmTrie::pool`.
    /// - `usize` - 4-bit nibble value (`0..=15`).
    ///
    /// # Returns
    ///
    /// - `Option<u32>` - Arena index of the child node if present.
    #[inline(always)]
    pub(crate) unsafe fn child_for_nibble(
        &self,
        pool_ptr: *const u32,
        nibble: usize,
    ) -> Option<u32> {
        let Self {
            child_bitmap,
            child_slot,
            ..
        } = self;
        let cbit: u16 = 1u16 << nibble;
        if (*child_bitmap & cbit) == 0 {
            return None;
        }
        if (*child_bitmap & (*child_bitmap - 1)) == 0 {
            return Some(*child_slot);
        }
        let cidx: usize = (*child_bitmap & (cbit - 1)).count_ones() as usize;
        Some(unsafe { *pool_ptr.add((*child_slot as usize) + cidx) })
    }
}

/// Core 4-bit Tree-Bitmap operations shared by IPv4 and IPv6 routing tables.
impl<V> TbmTrie<V> {
    /// Creates an empty zero-allocation [`TbmTrie`].
    ///
    /// # Returns
    ///
    /// - `Self` - Empty trie.
    #[inline(always)]
    pub(crate) fn new() -> Self {
        Self {
            nodes: Vec::new(),
            pool: Vec::new(),
            free_pool: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
            values: Vec::new(),
            free_values: Vec::new(),
            free_nodes: Vec::new(),
            dir: Vec::new(),
            dir_l2: Vec::new(),
            free_l2: Vec::new(),
            leaves: Vec::new(),
            free_leaves: Vec::new(),
            len: 0,
        }
    }

    /// Maps an entry count (`2..=16`) to its slab size class (`0..=3`, capacity `2 << class`).
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of stored elements (`2..=16`).
    ///
    /// # Returns
    ///
    /// - `usize` - Slab size class index in `0..=3`.
    #[inline(always)]
    const fn pool_class(count: usize) -> usize {
        if count <= 2 {
            0
        } else if count <= 4 {
            1
        } else if count <= 8 {
            2
        } else {
            3
        }
    }

    /// Allocates a pool block of capacity `2 << cls` from `free_pool[cls]` or extends `pool`.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<u32>` - Flat node payload pool.
    /// - `&mut [Vec<u32>; 4]` - Recycled offset lists per size class.
    /// - `usize` - Size class index (`0..=3`).
    ///
    /// # Returns
    ///
    /// - `u32` - Starting offset in `pool`.
    #[inline(always)]
    fn alloc_pool_block(pool: &mut Vec<u32>, free_pool: &mut [Vec<u32>; 4], cls: usize) -> u32 {
        if let Some(off) = free_pool[cls].pop() {
            return off;
        }
        let off: u32 = pool.len() as u32;
        pool.resize(pool.len() + (2usize << cls), 0);
        off
    }

    /// Inserts `(bit, item)` into a node's `(bitmap, slot)` pair backed by the flat slab pool.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<u32>` - Flat node payload pool.
    /// - `&mut [Vec<u32>; 4]` - Recycled offset lists per size class.
    /// - `&mut u16` - Target bitmap (`internal_bitmap` or `child_bitmap`).
    /// - `&mut u32` - Target slot (`val_slot` or `child_slot`).
    /// - `u16` - Single-bit mask not currently set in `bitmap`.
    /// - `u32` - Value or child index to insert.
    fn pool_insert(
        pool: &mut Vec<u32>,
        free_pool: &mut [Vec<u32>; 4],
        bitmap: &mut u16,
        slot: &mut u32,
        bit: u16,
        item: u32,
    ) {
        let prev: u16 = *bitmap;
        *bitmap = prev | bit;
        if prev == 0 {
            *slot = item;
            return;
        }
        if (prev & (prev - 1)) == 0 {
            let off: u32 = Self::alloc_pool_block(pool, free_pool, 0);
            let base: usize = off as usize;
            if bit < prev {
                pool[base] = item;
                pool[base + 1] = *slot;
            } else {
                pool[base] = *slot;
                pool[base + 1] = item;
            }
            *slot = off;
            return;
        }
        let old_len: usize = prev.count_ones() as usize;
        let pos: usize = (prev & (bit - 1)).count_ones() as usize;
        let old_cls: usize = Self::pool_class(old_len);
        let new_cls: usize = Self::pool_class(old_len + 1);
        let old_base: usize = *slot as usize;
        if old_cls == new_cls {
            pool.copy_within(old_base + pos..old_base + old_len, old_base + pos + 1);
            pool[old_base + pos] = item;
        } else {
            let new_off: u32 = Self::alloc_pool_block(pool, free_pool, new_cls);
            let new_base: usize = new_off as usize;
            pool.copy_within(old_base..old_base + pos, new_base);
            pool[new_base + pos] = item;
            pool.copy_within(old_base + pos..old_base + old_len, new_base + pos + 1);
            free_pool[old_cls].push(*slot);
            *slot = new_off;
        }
    }

    /// Removes `bit` from a node's `(bitmap, slot)` pair, collapsing or shrinking its pool block as needed.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<u32>` - Flat node payload pool.
    /// - `&mut [Vec<u32>; 4]` - Recycled offset lists per size class.
    /// - `&mut u16` - Target bitmap (`internal_bitmap` or `child_bitmap`).
    /// - `&mut u32` - Target slot (`val_slot` or `child_slot`).
    /// - `u16` - Single-bit mask currently set in `bitmap`.
    ///
    /// # Returns
    ///
    /// - `u32` - Removed value or child index.
    fn pool_remove(
        pool: &mut Vec<u32>,
        free_pool: &mut [Vec<u32>; 4],
        bitmap: &mut u16,
        slot: &mut u32,
        bit: u16,
    ) -> u32 {
        let prev: u16 = *bitmap;
        let next: u16 = prev & !bit;
        *bitmap = next;
        if next == 0 {
            return *slot;
        }
        let old_len: usize = prev.count_ones() as usize;
        let pos: usize = (prev & (bit - 1)).count_ones() as usize;
        let old_base: usize = *slot as usize;
        let removed: u32 = pool[old_base + pos];
        let new_len: usize = old_len - 1;
        let old_cls: usize = Self::pool_class(old_len);
        if new_len == 1 {
            let surviving: u32 = pool[old_base + (1 - pos)];
            free_pool[old_cls].push(*slot);
            *slot = surviving;
            return removed;
        }
        let new_cls: usize = Self::pool_class(new_len);
        if old_cls == new_cls {
            pool.copy_within(old_base + pos + 1..old_base + old_len, old_base + pos);
        } else {
            let new_off: u32 = Self::alloc_pool_block(pool, free_pool, new_cls);
            let new_base: usize = new_off as usize;
            pool.copy_within(old_base..old_base + pos, new_base);
            pool.copy_within(old_base + pos + 1..old_base + old_len, new_base + pos);
            free_pool[old_cls].push(*slot);
            *slot = new_off;
        }
        removed
    }

    /// Returns the number of live routes stored in this trie.
    ///
    /// # Returns
    ///
    /// - `usize` - Active route count.
    #[inline(always)]
    pub(crate) fn len(&self) -> usize {
        let Self { len, .. } = self;
        *len
    }

    /// Allocates a fresh or recycled node index in `self.nodes`.
    ///
    /// # Returns
    ///
    /// - `u32` - Allocated node arena index.
    fn alloc_node(&mut self) -> u32 {
        let Self {
            nodes, free_nodes, ..
        } = self;
        if let Some(reused) = free_nodes.pop() {
            nodes[reused as usize] = TbmNode::new();
            return reused;
        }
        let idx: u32 = nodes.len() as u32;
        nodes.push(TbmNode::new());
        idx
    }

    /// Allocates a fresh or recycled value slot in `self.values` and stores `value`.
    ///
    /// # Arguments
    ///
    /// - `V` - Route value to store.
    ///
    /// # Returns
    ///
    /// - `u32` - Allocated value slot index.
    fn alloc_value(&mut self, value: V) -> u32 {
        let Self {
            values,
            free_values,
            ..
        } = self;
        if let Some(reused) = free_values.pop() {
            values[reused as usize] = Some(value);
            return reused;
        }
        let idx: u32 = values.len() as u32;
        values.push(Some(value));
        idx
    }

    /// Allocates a fresh or recycled 256-entry L2 `/24` table slot in `self.dir_l2`.
    ///
    /// # Returns
    ///
    /// - `u32` - Zero-based L2 table slot index (`offset = idx * TBM_V6_L2_ENTRIES`).
    fn alloc_l2(&mut self) -> u32 {
        let Self {
            dir_l2, free_l2, ..
        } = self;
        if let Some(reused) = free_l2.pop() {
            return reused;
        }
        let idx: u32 = (dir_l2.len() / TBM_V6_L2_ENTRIES) as u32;
        dir_l2.resize(dir_l2.len() + TBM_V6_L2_ENTRIES, 0);
        idx
    }

    /// Allocates a fresh or recycled 64-byte compact side-leaf slot in `self.leaves`.
    ///
    /// # Arguments
    ///
    /// - `TbmLeaf` - Populated 4-route compact side-leaf payload.
    ///
    /// # Returns
    ///
    /// - `u32` - Zero-based slot index in `self.leaves`.
    fn alloc_leaf(&mut self, leaf: TbmLeaf) -> u32 {
        let Self {
            leaves,
            free_leaves,
            ..
        } = self;
        if let Some(reused) = free_leaves.pop() {
            leaves[reused as usize] = leaf;
            return reused;
        }
        let idx: u32 = leaves.len() as u32;
        leaves.push(leaf);
        idx
    }

    /// Recycles `prev`'s side-leaf slot when `prev` points to a [`TbmLeaf`] entry.
    ///
    /// # Arguments
    ///
    /// - `u64` - Previous tagged 64-bit directory entry being overwritten.
    #[inline(always)]
    fn reclaim_leaf_entry(&mut self, prev: u64) {
        if (prev & TBM_DIR_TAG_MASK) == TBM_DIR_LEAF_TAG {
            let Self { free_leaves, .. } = self;
            free_leaves.push((prev & TBM_DIR_PAYLOAD_MASK) as u32);
        }
    }

    /// Encodes a pure direct leaf `best_plus_one` into the unified 64-bit inline leaf layout (`val == fb == best_plus_one`).
    ///
    /// # Arguments
    ///
    /// - `u32` - Covering route handle (`val_id + 1`, or `0`).
    ///
    /// # Returns
    ///
    /// - `u64` - Unified 64-bit direct leaf entry (`>= 0` as `i64`).
    #[inline(always)]
    const fn encode_direct_leaf(best_plus_one: u32) -> u64 {
        let v: u64 = best_plus_one as u64;
        v | (v << TBM_INLINE_VAL_SHIFT)
    }

    /// Collects up to 4 deeper routes (`1..=max_extra_bits <= 32`) beneath `node_idx`, sorted longest-prefix first.
    ///
    /// # Arguments
    ///
    /// - `&[TbmNode]` - Tree-Bitmap node arena.
    /// - `*const u32` - Base pointer to the slab pool.
    /// - `u32` - Starting node index at `start_depth`.
    /// - `u8` - Maximum additional prefix bits allowed below `start_depth` (`<= 32`).
    ///
    /// # Returns
    ///
    /// - `Option<CompactRoutes>` - `(routes, count)` of `(extra_len, net32, mask32, val_plus_one)` when `1..=4` eligible routes exist.
    fn find_compact_routes(
        nodes: &[TbmNode],
        pool_ptr: *const u32,
        node_idx: u32,
        max_extra_bits: u8,
    ) -> Option<CompactRoutes> {
        let mut routes: [(u8, u32, u32, u32); TBM_LEAF_MAX_ROUTES] =
            [(0, 0, 0, 0); TBM_LEAF_MAX_ROUTES];
        let mut found: usize = 0;
        let mut stack: [(u32, u8, u32); 16] = [(0, 0, 0); 16];
        stack[0] = (node_idx, 0, 0);
        let mut sp: usize = 1;
        while sp > 0 {
            sp -= 1;
            let (cur_idx, extra_depth, rel_bits): (u32, u8, u32) = stack[sp];
            let node: &TbmNode = &nodes[cur_idx as usize];
            let mut rem_int: u16 = if extra_depth == 0 {
                node.internal_bitmap & !1u16
            } else {
                node.internal_bitmap
            };
            while rem_int != 0 {
                if found == TBM_LEAF_MAX_ROUTES {
                    return None;
                }
                let bit_pos: u32 = rem_int.trailing_zeros();
                rem_int &= rem_int - 1;
                let sub_len: u32 = 31 - (bit_pos + 1).leading_zeros();
                let total_extra: u8 = extra_depth + (sub_len as u8);
                if total_extra > max_extra_bits {
                    return None;
                }
                let sub_val: u32 = bit_pos - ((1u32 << sub_len) - 1);
                let full_rel: u32 = (rel_bits << sub_len) | sub_val;
                let shift: u32 = 32u32 - u32::from(total_extra);
                let net32: u32 = if shift == 0 {
                    full_rel
                } else {
                    full_rel << shift
                };
                let mask32: u32 = if shift == 0 {
                    u32::MAX
                } else {
                    !((1u32 << shift) - 1)
                };
                let rank: usize =
                    (node.internal_bitmap & ((1u16 << bit_pos) - 1)).count_ones() as usize;
                let val_id: u32 = unsafe { node.val_at(pool_ptr, rank) };
                routes[found] = (total_extra, net32, mask32, val_id + 1);
                found += 1;
            }
            let mut rem_ch: u16 = node.child_bitmap;
            if rem_ch != 0 {
                let next_extra: u8 = extra_depth + TBM_STRIDE_BITS;
                if next_extra > max_extra_bits {
                    return None;
                }
                while rem_ch != 0 {
                    if sp == 16 {
                        return None;
                    }
                    let nibble: u32 = rem_ch.trailing_zeros();
                    rem_ch &= rem_ch - 1;
                    let c_rank: usize =
                        (node.child_bitmap & ((1u16 << nibble) - 1)).count_ones() as usize;
                    let child_idx: u32 = unsafe { node.child_at(pool_ptr, c_rank) };
                    stack[sp] = (
                        child_idx,
                        next_extra,
                        (rel_bits << TBM_STRIDE_BITS) | nibble,
                    );
                    sp += 1;
                }
            }
        }
        let mut i: usize = 1;
        while i < found {
            let key: (u8, u32, u32, u32) = routes[i];
            let mut j: usize = i;
            while j > 0 && routes[j - 1].0 < key.0 {
                routes[j] = routes[j - 1];
                j -= 1;
            }
            routes[j] = key;
            i += 1;
        }
        Some((routes, found))
    }

    /// Packs a unified 64-bit direct entry from `best_plus_one` and an optional node at `start_depth`.
    ///
    /// Compresses single-route subtrees up to `+16` bits deeper inline inside the 64-bit word (zero extra loads),
    /// compresses 1-route (`17..=32` bits) or 2..=4-route (`<= 32` bits) subtrees into a single 64-byte [`TbmLeaf`],
    /// records `best_plus_one` in `TbmNode::dir_best` for larger subtrees (`TBM_DIR_NODE_TAG | node_idx`),
    /// or returns the unified direct leaf encoding for `best_plus_one`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Best covering route `val_id + 1` from prefixes strictly shorter than `start_depth`.
    /// - `Option<u32>` - Optional Tree-Bitmap node arena index at `depth == start_depth`.
    /// - `u8` - Maximum extra prefix bits compressible below `start_depth` (`min(32, max_bits - start_depth)`).
    ///
    /// # Returns
    ///
    /// - `u64` - Compact 64-bit tagged direct entry.
    #[inline(always)]
    fn pack_dir_entry(
        &mut self,
        mut best_plus_one: u32,
        node_opt: Option<u32>,
        max_extra_bits: u8,
    ) -> u64 {
        let Some(node_idx) = node_opt else {
            return Self::encode_direct_leaf(best_plus_one);
        };
        let compact_res: Option<CompactRoutes> = {
            let Self { nodes, pool, .. } = self;
            let pool_ptr: *const u32 = pool.as_ptr();
            let has_deeper: bool = {
                let node: &TbmNode = &nodes[node_idx as usize];
                if (node.internal_bitmap & 1) != 0 {
                    best_plus_one = unsafe { node.val_at(pool_ptr, 0) } + 1;
                }
                (node.internal_bitmap > 1) || (node.child_bitmap != 0)
            };
            if !has_deeper {
                return Self::encode_direct_leaf(best_plus_one);
            }
            Self::find_compact_routes(nodes, pool_ptr, node_idx, max_extra_bits)
        };
        if let Some((routes, cnt)) = compact_res {
            if cnt == 1 && routes[0].0 <= TBM_INLINE_MAX_EXTRA_BITS {
                let (extra_len, net32, _, val_plus_one): (u8, u32, u32, u32) = routes[0];
                let net_sub16: u16 = (net32 >> 16) as u16;
                let rem_shift: u64 = u64::from(16u8 - extra_len);
                return (best_plus_one as u64)
                    | ((val_plus_one as u64) << TBM_INLINE_VAL_SHIFT)
                    | (u64::from(net_sub16) << TBM_INLINE_NET_SHIFT)
                    | (rem_shift << TBM_INLINE_REM_SHIFT);
            }
            let mut nets: [u32; 4] = [1; 4];
            let mut masks: [u32; 4] = [0; 4];
            let mut vals: [u32; 4] = [0; 4];
            let mut k: usize = 0;
            while k < cnt {
                nets[k] = routes[k].1;
                masks[k] = routes[k].2;
                vals[k] = routes[k].3;
                k += 1;
            }
            let leaf_idx: u32 = self.alloc_leaf(TbmLeaf {
                nets,
                masks,
                vals,
                fallback: best_plus_one,
            });
            return TBM_DIR_LEAF_TAG | u64::from(leaf_idx);
        }
        let Self { nodes, .. } = self;
        nodes[node_idx as usize].dir_best = best_plus_one;
        TBM_DIR_NODE_TAG | u64::from(node_idx)
    }

    /// Frees a 256-entry direct sub-table at `tbl_idx`, reclaiming any nested IPv6 L3 sub-tables and compact side-leaves.
    ///
    /// # Arguments
    ///
    /// - `u32` - Zero-based table slot index in `self.dir_l2`.
    /// - `bool` - When `true`, also reclaims child L3 sub-tables.
    fn free_subtable(&mut self, tbl_idx: u32, reclaim_children: bool) {
        let Self {
            dir_l2,
            free_l2,
            free_leaves,
            ..
        } = self;
        let base: usize = (tbl_idx as usize) * TBM_V6_L2_ENTRIES;
        let mut slot: usize = 0;
        while slot < TBM_V6_L2_ENTRIES {
            let entry: u64 = dir_l2[base + slot];
            if (entry & TBM_DIR_TAG_MASK) == TBM_DIR_LEAF_TAG {
                free_leaves.push((entry & TBM_DIR_PAYLOAD_MASK) as u32);
                dir_l2[base + slot] = 0;
            } else if reclaim_children && (entry as i64) < 0 && (entry & TBM_DIR_NODE_FLAG) == 0 {
                let child_idx: u32 = (entry & TBM_DIR_PAYLOAD_MASK) as u32;
                let c_base: usize = (child_idx as usize) * TBM_V6_L2_ENTRIES;
                let mut c_slot: usize = 0;
                while c_slot < TBM_V6_L2_ENTRIES {
                    let c_entry: u64 = dir_l2[c_base + c_slot];
                    if (c_entry & TBM_DIR_TAG_MASK) == TBM_DIR_LEAF_TAG {
                        free_leaves.push((c_entry & TBM_DIR_PAYLOAD_MASK) as u32);
                    }
                    dir_l2[c_base + c_slot] = 0;
                    c_slot += 1;
                }
                free_l2.push(child_idx);
                dir_l2[base + slot] = 0;
            }
            slot += 1;
        }
        free_l2.push(tbl_idx);
    }

    /// Recursively fills `self.dir_l2` slots covering 8 bits (`target_depth - 8..target_depth`) beneath `node_opt`.
    ///
    /// When `allow_child_l3` is `true` (IPv6 L2 `/24` tables), dense `/24` leaves promote to nested L3 `/32` tables
    /// in the same `self.dir_l2` pool (`DIR-16+8+8`).
    ///
    /// # Arguments
    ///
    /// - `Option<u32>` - Current Tree-Bitmap node index at `depths.0`.
    /// - `(u8, u8)` - `(current_depth, target_depth)` where `target_depth` is `24` or `32`.
    /// - `(bool, u8)` - `(allow_child_l3, max_bits)`.
    /// - `usize` - Base offset into `self.dir_l2` (`tbl_idx * TBM_V6_L2_ENTRIES`).
    /// - `usize` - Accumulated sub-prefix offset within `0..256`.
    /// - `u32` - Best inherited route `val_id + 1` from ancestor nodes.
    fn fill_subtable(
        &mut self,
        node_opt: Option<u32>,
        depths: (u8, u8),
        cfg: (bool, u8),
        l2_base: usize,
        sub_prefix: usize,
        best_plus_one: u32,
    ) {
        let (depth, target_depth): (u8, u8) = depths;
        let (allow_child_l3, max_bits): (bool, u8) = cfg;
        if depth == target_depth {
            let prev: u64 = {
                let Self { dir_l2, .. } = self;
                dir_l2[l2_base + sub_prefix]
            };
            self.reclaim_leaf_entry(prev);
            let max_extra: u8 = (max_bits - target_depth).min(TBM_LEAF_MAX_EXTRA_BITS);
            if allow_child_l3 {
                let had_l3: bool = (prev as i64) < 0 && (prev & TBM_DIR_NODE_FLAG) == 0;
                let want_l3: bool = {
                    let Self { nodes, pool, .. } = self;
                    node_opt.is_some_and(|idx: u32| {
                        nodes[idx as usize].child_bitmap.count_ones() >= TBM_V6_L2_MIN_CHILDREN
                            && Self::find_compact_routes(nodes, pool.as_ptr(), idx, max_extra)
                                .is_none()
                    })
                };
                if want_l3 {
                    let l3_idx: u32 = if had_l3 {
                        (prev & TBM_DIR_PAYLOAD_MASK) as u32
                    } else {
                        let fresh: u32 = self.alloc_l2();
                        let c_base: usize = (fresh as usize) * TBM_V6_L2_ENTRIES;
                        let Self { dir_l2, .. } = self;
                        dir_l2[c_base..c_base + TBM_V6_L2_ENTRIES].fill(0);
                        fresh
                    };
                    {
                        let Self { dir_l2, .. } = self;
                        dir_l2[l2_base + sub_prefix] = TBM_DIR_EXT_FLAG | u64::from(l3_idx);
                    }
                    self.fill_subtable(
                        node_opt,
                        (target_depth, TBM_V6_L3_DEPTH),
                        (false, max_bits),
                        (l3_idx as usize) * TBM_V6_L2_ENTRIES,
                        0,
                        best_plus_one,
                    );
                    return;
                }
                if had_l3 {
                    self.free_subtable((prev & TBM_DIR_PAYLOAD_MASK) as u32, false);
                }
            }
            let packed: u64 = self.pack_dir_entry(best_plus_one, node_opt, max_extra);
            let Self { dir_l2, .. } = self;
            dir_l2[l2_base + sub_prefix] = packed;
            return;
        }
        let Some(node_idx) = node_opt else {
            let rem_bits: u8 = target_depth - depth;
            let count: usize = 1usize << rem_bits;
            let start: usize = l2_base + (sub_prefix << rem_bits);
            let Self { dir_l2, .. } = self;
            dir_l2[start..start + count].fill(Self::encode_direct_leaf(best_plus_one));
            return;
        };
        let mut nibble: usize = 0;
        while nibble < 16 {
            let (next_best, next_child): (u32, Option<u32>) = {
                let Self { nodes, pool, .. } = self;
                let pool_ptr: *const u32 = pool.as_ptr();
                let node: &TbmNode = &nodes[node_idx as usize];
                let hit: u32 = unsafe { node.best_internal_for_nibble(pool_ptr, nibble) };
                let eff_best: u32 = if hit != 0 { hit } else { best_plus_one };
                (eff_best, unsafe { node.child_for_nibble(pool_ptr, nibble) })
            };
            self.fill_subtable(
                next_child,
                (depth + TBM_STRIDE_BITS, target_depth),
                cfg,
                l2_base,
                (sub_prefix << TBM_STRIDE_BITS) | nibble,
                next_best,
            );
            nibble += 1;
        }
    }

    /// Recursively fills `self.dir` slots beneath `node_opt` starting at stride `depth`.
    ///
    /// # Arguments
    ///
    /// - `Option<u32>` - Current Tree-Bitmap node index at `depth` (if present).
    /// - `u8` - Current bit depth (`0, 4, 8, ... <= dir_bits`).
    /// - `u8` - Target direct-table prefix width (`dir_bits`, multiple of 4).
    /// - `u8` - Address bit width (`32` or `128`).
    /// - `usize` - Current direct-table prefix slot accumulator.
    /// - `u32` - Best inherited route `val_id + 1` from ancestor nodes.
    fn fill_dir_subtree(
        &mut self,
        node_opt: Option<u32>,
        depth: u8,
        dir_bits: u8,
        max_bits: u8,
        slot_prefix: usize,
        best_plus_one: u32,
    ) {
        if depth == dir_bits {
            let is_v6: bool = max_bits == TBM_V6_MAX_BITS;
            let min_children: u32 = if is_v6 {
                TBM_V6_L2_MIN_CHILDREN
            } else {
                TBM_V4_L2_MIN_CHILDREN
            };
            let max_extra: u8 = (max_bits - dir_bits).min(TBM_LEAF_MAX_EXTRA_BITS);
            let prev: u64 = {
                let Self { dir, .. } = self;
                dir[slot_prefix]
            };
            self.reclaim_leaf_entry(prev);
            let had_l2: bool = (prev as i64) < 0 && (prev & TBM_DIR_NODE_FLAG) == 0;
            let want_l2: bool = {
                let Self { nodes, pool, .. } = self;
                node_opt.is_some_and(|idx: u32| {
                    nodes[idx as usize].child_bitmap.count_ones() >= min_children
                        && Self::find_compact_routes(nodes, pool.as_ptr(), idx, max_extra).is_none()
                })
            };
            if want_l2 {
                let l2_idx: u32 = if had_l2 {
                    (prev & TBM_DIR_PAYLOAD_MASK) as u32
                } else {
                    let fresh: u32 = self.alloc_l2();
                    let base: usize = (fresh as usize) * TBM_V6_L2_ENTRIES;
                    let Self { dir_l2, .. } = self;
                    dir_l2[base..base + TBM_V6_L2_ENTRIES].fill(0);
                    fresh
                };
                {
                    let Self { dir, .. } = self;
                    dir[slot_prefix] = TBM_DIR_EXT_FLAG | u64::from(l2_idx);
                }
                self.fill_subtable(
                    node_opt,
                    (dir_bits, TBM_V6_L2_DEPTH),
                    (is_v6, max_bits),
                    (l2_idx as usize) * TBM_V6_L2_ENTRIES,
                    0,
                    best_plus_one,
                );
                return;
            }
            if had_l2 {
                self.free_subtable((prev & TBM_DIR_PAYLOAD_MASK) as u32, is_v6);
            }
            let packed: u64 = self.pack_dir_entry(best_plus_one, node_opt, max_extra);
            let Self { dir, .. } = self;
            dir[slot_prefix] = packed;
            return;
        }
        let Some(node_idx) = node_opt else {
            let rem_bits: u8 = dir_bits - depth;
            let count: usize = 1usize << rem_bits;
            let start: usize = slot_prefix << rem_bits;
            let Self { dir, .. } = self;
            dir[start..start + count].fill(Self::encode_direct_leaf(best_plus_one));
            return;
        };
        let mut nibble: usize = 0;
        while nibble < 16 {
            let (next_best, next_child): (u32, Option<u32>) = {
                let Self { nodes, pool, .. } = self;
                let pool_ptr: *const u32 = pool.as_ptr();
                let node: &TbmNode = &nodes[node_idx as usize];
                let hit: u32 = unsafe { node.best_internal_for_nibble(pool_ptr, nibble) };
                let eff_best: u32 = if hit != 0 { hit } else { best_plus_one };
                (eff_best, unsafe { node.child_for_nibble(pool_ptr, nibble) })
            };
            self.fill_dir_subtree(
                next_child,
                depth + TBM_STRIDE_BITS,
                dir_bits,
                max_bits,
                (slot_prefix << TBM_STRIDE_BITS) | nibble,
                next_best,
            );
            nibble += 1;
        }
    }

    /// Refreshes the minimal affected slice of `self.dir` or `self.dir_l2` (L2 `/24` and IPv6 L3 `/32`) after inserting or removing `(net, prefix_len)`.
    ///
    /// # Arguments
    ///
    /// - `u128` - Canonical masked network address.
    /// - `u8` - Route prefix length.
    /// - `u8` - Address bit width (`32` or `128`).
    /// - `u8` - Direct-table bit width (`16`).
    fn refresh_dir_for_prefix(&mut self, net: u128, prefix_len: u8, max_bits: u8, dir_bits: u8) {
        let descend_limit: u8 = prefix_len.min(dir_bits) & !(TBM_STRIDE_BITS - 1);
        let mut cur_opt: Option<u32> = Some(0);
        let mut best: u32 = 0;
        let mut slot_prefix: usize = 0;
        let mut depth: u8 = 0;
        while depth < descend_limit {
            let shift: u8 = max_bits - depth - TBM_STRIDE_BITS;
            let nibble: usize = ((net >> shift) & TBM_NIBBLE_MASK) as usize;
            if let Some(node_idx) = cur_opt {
                let Self { nodes, pool, .. } = self;
                let pool_ptr: *const u32 = pool.as_ptr();
                let node: &TbmNode = &nodes[node_idx as usize];
                let hit: u32 = unsafe { node.best_internal_for_nibble(pool_ptr, nibble) };
                if hit != 0 {
                    best = hit;
                }
                cur_opt = unsafe { node.child_for_nibble(pool_ptr, nibble) };
            }
            slot_prefix = (slot_prefix << TBM_STRIDE_BITS) | nibble;
            depth += TBM_STRIDE_BITS;
        }
        if depth == dir_bits && prefix_len >= dir_bits + TBM_STRIDE_BITS {
            let is_v6: bool = max_bits == TBM_V6_MAX_BITS;
            let min_children: u32 = if is_v6 {
                TBM_V6_L2_MIN_CHILDREN
            } else {
                TBM_V4_L2_MIN_CHILDREN
            };
            let existing: u64 = {
                let Self { dir, .. } = self;
                dir[slot_prefix]
            };
            let max_extra_l1: u8 = (max_bits - dir_bits).min(TBM_LEAF_MAX_EXTRA_BITS);
            let keep_l2: bool = (existing as i64) < 0 && (existing & TBM_DIR_NODE_FLAG) == 0 && {
                let Self { nodes, pool, .. } = self;
                cur_opt.is_some_and(|idx: u32| {
                    nodes[idx as usize].child_bitmap.count_ones() >= min_children
                        && Self::find_compact_routes(nodes, pool.as_ptr(), idx, max_extra_l1)
                            .is_none()
                })
            };
            if keep_l2 {
                let l2_base: usize =
                    ((existing & TBM_DIR_PAYLOAD_MASK) as usize) * TBM_V6_L2_ENTRIES;
                let l2_limit: u8 = prefix_len.min(TBM_V6_L2_DEPTH) & !(TBM_STRIDE_BITS - 1);
                let mut sub_prefix: usize = 0;
                while depth < l2_limit {
                    let shift: u8 = max_bits - depth - TBM_STRIDE_BITS;
                    let nibble: usize = ((net >> shift) & TBM_NIBBLE_MASK) as usize;
                    if let Some(node_idx) = cur_opt {
                        let Self { nodes, pool, .. } = self;
                        let pool_ptr: *const u32 = pool.as_ptr();
                        let node: &TbmNode = &nodes[node_idx as usize];
                        let hit: u32 = unsafe { node.best_internal_for_nibble(pool_ptr, nibble) };
                        if hit != 0 {
                            best = hit;
                        }
                        cur_opt = unsafe { node.child_for_nibble(pool_ptr, nibble) };
                    }
                    sub_prefix = (sub_prefix << TBM_STRIDE_BITS) | nibble;
                    depth += TBM_STRIDE_BITS;
                }
                if is_v6
                    && depth == TBM_V6_L2_DEPTH
                    && prefix_len >= TBM_V6_L2_DEPTH + TBM_STRIDE_BITS
                {
                    let existing_l2: u64 = {
                        let Self { dir_l2, .. } = self;
                        dir_l2[l2_base + sub_prefix]
                    };
                    let max_extra_l2: u8 =
                        (max_bits - TBM_V6_L2_DEPTH).min(TBM_LEAF_MAX_EXTRA_BITS);
                    let keep_l3: bool =
                        (existing_l2 as i64) < 0 && (existing_l2 & TBM_DIR_NODE_FLAG) == 0 && {
                            let Self { nodes, pool, .. } = self;
                            cur_opt.is_some_and(|idx: u32| {
                                nodes[idx as usize].child_bitmap.count_ones()
                                    >= TBM_V6_L2_MIN_CHILDREN
                                    && Self::find_compact_routes(
                                        nodes,
                                        pool.as_ptr(),
                                        idx,
                                        max_extra_l2,
                                    )
                                    .is_none()
                            })
                        };
                    if keep_l3 {
                        let l3_base: usize =
                            ((existing_l2 & TBM_DIR_PAYLOAD_MASK) as usize) * TBM_V6_L2_ENTRIES;
                        let l3_limit: u8 = prefix_len.min(TBM_V6_L3_DEPTH) & !(TBM_STRIDE_BITS - 1);
                        let mut l3_sub: usize = 0;
                        while depth < l3_limit {
                            let shift: u8 = max_bits - depth - TBM_STRIDE_BITS;
                            let nibble: usize = ((net >> shift) & TBM_NIBBLE_MASK) as usize;
                            if let Some(node_idx) = cur_opt {
                                let Self { nodes, pool, .. } = self;
                                let pool_ptr: *const u32 = pool.as_ptr();
                                let node: &TbmNode = &nodes[node_idx as usize];
                                let hit: u32 =
                                    unsafe { node.best_internal_for_nibble(pool_ptr, nibble) };
                                if hit != 0 {
                                    best = hit;
                                }
                                cur_opt = unsafe { node.child_for_nibble(pool_ptr, nibble) };
                            }
                            l3_sub = (l3_sub << TBM_STRIDE_BITS) | nibble;
                            depth += TBM_STRIDE_BITS;
                        }
                        self.fill_subtable(
                            cur_opt,
                            (depth, TBM_V6_L3_DEPTH),
                            (false, max_bits),
                            l3_base,
                            l3_sub,
                            best,
                        );
                        return;
                    }
                }
                self.fill_subtable(
                    cur_opt,
                    (depth, TBM_V6_L2_DEPTH),
                    (is_v6, max_bits),
                    l2_base,
                    sub_prefix,
                    best,
                );
                return;
            }
        }
        self.fill_dir_subtree(cur_opt, depth, dir_bits, max_bits, slot_prefix, best);
    }

    /// Inserts or replaces `(net, prefix_len) -> value` in this Tree-Bitmap trie.
    ///
    /// # Arguments
    ///
    /// - `u128` - Canonical masked network address.
    /// - `u8` - Prefix length (`0..=max_bits`).
    /// - `u8` - Address bit width (`32` or `128`).
    /// - `u8` - Direct-table bit width (`12` or `8`).
    /// - `V` - Route payload value.
    ///
    /// # Returns
    ///
    /// - `Option<V>` - Replaced previous value if `(net, prefix_len)` already existed.
    pub(crate) fn insert(
        &mut self,
        net: u128,
        prefix_len: u8,
        max_bits: u8,
        dir_bits: u8,
        value: V,
    ) -> Option<V> {
        let is_empty_nodes: bool = {
            let Self { nodes, .. } = self;
            nodes.is_empty()
        };
        if is_empty_nodes {
            let _: u32 = self.alloc_node();
            let Self { dir, .. } = self;
            dir.resize(1usize << dir_bits, 0);
        }
        let mut cur: usize = 0;
        let mut depth: u8 = 0;
        while depth + TBM_STRIDE_BITS <= prefix_len {
            let shift: u8 = max_bits - depth - TBM_STRIDE_BITS;
            let nibble: usize = ((net >> shift) & TBM_NIBBLE_MASK) as usize;
            let cbit: u16 = 1u16 << nibble;
            let existing: Option<u32> = {
                let Self { nodes, pool, .. } = self;
                unsafe { nodes[cur].child_for_nibble(pool.as_ptr(), nibble) }
            };
            let next_node: u32 = match existing {
                Some(child) => child,
                None => {
                    let created: u32 = self.alloc_node();
                    let Self {
                        nodes,
                        pool,
                        free_pool,
                        ..
                    } = self;
                    let node: &mut TbmNode = &mut nodes[cur];
                    Self::pool_insert(
                        pool,
                        free_pool,
                        &mut node.child_bitmap,
                        &mut node.child_slot,
                        cbit,
                        created,
                    );
                    created
                }
            };
            cur = next_node as usize;
            depth += TBM_STRIDE_BITS;
        }
        let sub_len: u32 = u32::from(prefix_len - depth);
        let sub_val: u32 = if sub_len == 0 {
            0
        } else {
            ((net >> (max_bits - prefix_len)) & ((1u128 << sub_len) - 1)) as u32
        };
        let bit_pos: u32 = TbmNode::internal_bit_pos(sub_len, sub_val);
        let bit: u16 = 1u16 << bit_pos;
        let existing_val_id: Option<usize> = {
            let Self { nodes, pool, .. } = self;
            if (nodes[cur].internal_bitmap & bit) != 0 {
                let v_pos: usize = (nodes[cur].internal_bitmap & (bit - 1)).count_ones() as usize;
                Some(unsafe { nodes[cur].val_at(pool.as_ptr(), v_pos) } as usize)
            } else {
                None
            }
        };
        if let Some(val_id) = existing_val_id {
            let Self { values, .. } = self;
            return values[val_id].replace(value);
        }
        let val_id: u32 = self.alloc_value(value);
        {
            let Self {
                nodes,
                pool,
                free_pool,
                len,
                ..
            } = self;
            let node: &mut TbmNode = &mut nodes[cur];
            Self::pool_insert(
                pool,
                free_pool,
                &mut node.internal_bitmap,
                &mut node.val_slot,
                bit,
                val_id,
            );
            *len += 1;
        }
        self.refresh_dir_for_prefix(net, prefix_len, max_bits, dir_bits);
        None
    }

    /// Removes the exact route `(net, prefix_len)` from this Tree-Bitmap trie and prunes empty nodes.
    ///
    /// # Arguments
    ///
    /// - `u128` - Canonical masked network address.
    /// - `u8` - Prefix length (`0..=max_bits`).
    /// - `u8` - Address bit width (`32` or `128`).
    /// - `u8` - Direct-table bit width (`12` or `8`).
    ///
    /// # Returns
    ///
    /// - `Option<V>` - Removed value if present, or `None`.
    pub(crate) fn remove(
        &mut self,
        net: u128,
        prefix_len: u8,
        max_bits: u8,
        dir_bits: u8,
    ) -> Option<V> {
        let mut path: [(u32, usize); 32] = [(0, 0); 32];
        let mut path_len: usize = 0;
        let mut cur: usize = 0;
        let removed: Option<V> = {
            let Self {
                nodes,
                pool,
                free_pool,
                values,
                free_values,
                free_nodes,
                dir,
                dir_l2,
                free_l2,
                leaves,
                free_leaves,
                len,
            } = self;
            if nodes.is_empty() {
                return None;
            }
            let mut depth: u8 = 0;
            while depth + TBM_STRIDE_BITS <= prefix_len {
                let shift: u8 = max_bits - depth - TBM_STRIDE_BITS;
                let nibble: usize = ((net >> shift) & TBM_NIBBLE_MASK) as usize;
                let next_node: u32 = unsafe { nodes[cur].child_for_nibble(pool.as_ptr(), nibble) }?;
                path[path_len] = (cur as u32, nibble);
                path_len += 1;
                cur = next_node as usize;
                depth += TBM_STRIDE_BITS;
            }
            let sub_len: u32 = u32::from(prefix_len - depth);
            let sub_val: u32 = if sub_len == 0 {
                0
            } else {
                ((net >> (max_bits - prefix_len)) & ((1u128 << sub_len) - 1)) as u32
            };
            let bit_pos: u32 = TbmNode::internal_bit_pos(sub_len, sub_val);
            let bit: u16 = 1u16 << bit_pos;
            if (nodes[cur].internal_bitmap & bit) == 0 {
                return None;
            }
            let cur_node: &mut TbmNode = &mut nodes[cur];
            let val_id: u32 = Self::pool_remove(
                pool,
                free_pool,
                &mut cur_node.internal_bitmap,
                &mut cur_node.val_slot,
                bit,
            );
            let taken: Option<V> = values[val_id as usize].take();
            free_values.push(val_id);
            *len -= 1;
            while path_len > 0 && nodes[cur].internal_bitmap == 0 && nodes[cur].child_bitmap == 0 {
                let dead_node: u32 = cur as u32;
                path_len -= 1;
                let (parent, nibble): (u32, usize) = path[path_len];
                let p_idx: usize = parent as usize;
                let p_node: &mut TbmNode = &mut nodes[p_idx];
                let _: u32 = Self::pool_remove(
                    pool,
                    free_pool,
                    &mut p_node.child_bitmap,
                    &mut p_node.child_slot,
                    1u16 << nibble,
                );
                free_nodes.push(dead_node);
                cur = p_idx;
            }
            if *len == 0 {
                nodes.clear();
                pool.clear();
                for fl in free_pool.iter_mut() {
                    fl.clear();
                }
                values.clear();
                free_values.clear();
                free_nodes.clear();
                dir.clear();
                dir_l2.clear();
                free_l2.clear();
                leaves.clear();
                free_leaves.clear();
                return taken;
            }
            taken
        };
        self.refresh_dir_for_prefix(net, prefix_len, max_bits, dir_bits);
        removed
    }

    /// Evaluates a unified 64-bit inline direct/single-leaf entry (`entry >= 0` as `i64`) in 5 branchless integer ops.
    ///
    /// # Arguments
    ///
    /// - `u64` - Unified 64-bit inline leaf entry (`(entry as i64) >= 0`).
    /// - `u32` - 16-bit sub-prefix extracted immediately below the directory slot depth.
    ///
    /// # Returns
    ///
    /// - `u32` - Winning route handle (`val_id + 1`, or `0`).
    #[inline(always)]
    const fn eval_inline_leaf(entry: u64, sub16: u32) -> u32 {
        let rem_shift: u32 = ((entry >> TBM_INLINE_REM_SHIFT) & 0xF) as u32;
        let net_sub16: u32 = ((entry >> TBM_INLINE_NET_SHIFT) & 0xFFFF) as u32;
        let matched: bool = (((sub16 ^ net_sub16) as u16) >> rem_shift) == 0;
        if matched {
            ((entry >> TBM_INLINE_VAL_SHIFT) & TBM_INLINE_VAL_MASK) as u32
        } else {
            (entry & TBM_INLINE_VAL_MASK) as u32
        }
    }

    /// Evaluates a 64-byte compact 4-route side-leaf in branchless longest-prefix order.
    ///
    /// # Arguments
    ///
    /// - `&TbmLeaf` - 64-byte compact side-leaf sorted longest-prefix first.
    /// - `u32` - 32-bit MSB-aligned sub-prefix extracted immediately below the directory depth.
    ///
    /// # Returns
    ///
    /// - `u32` - Winning route handle (`val_id + 1`, or `0`).
    #[inline(always)]
    const fn eval_compact_leaf(leaf: &TbmLeaf, sub32: u32) -> u32 {
        let mut best: u32 = leaf.fallback;
        if (sub32 & leaf.masks[3]) == leaf.nets[3] {
            best = leaf.vals[3];
        }
        if (sub32 & leaf.masks[2]) == leaf.nets[2] {
            best = leaf.vals[2];
        }
        if (sub32 & leaf.masks[1]) == leaf.nets[1] {
            best = leaf.vals[1];
        }
        if (sub32 & leaf.masks[0]) == leaf.nets[0] {
            best = leaf.vals[0];
        }
        best
    }

    /// Resolves the longest-prefix IPv4 route matching `raw` via adaptive 64-bit inline-leaf DIR-24-8, compact side-leaves, and 4-bit Tree-Bitmap.
    ///
    /// # Arguments
    ///
    /// - `u32` - Host-order IPv4 address.
    ///
    /// # Returns
    ///
    /// - `Option<&V>` - Borrowed value of the longest matching prefix, or `None`.
    #[inline(always)]
    pub(crate) fn lookup_v4(&self, raw: u32) -> Option<&V> {
        let Self {
            nodes,
            pool,
            values,
            dir,
            dir_l2,
            leaves,
            ..
        } = self;
        if dir.is_empty() {
            return None;
        }
        let mut entry: u64 = unsafe { *dir.get_unchecked((raw >> TBM_V4_DIR_SHIFT) as usize) };
        let mut shift: u32 = TBM_V4_START_SHIFT;
        let mut sub32: u32 = raw << 16;
        if (entry as i64) < 0 && (entry & TBM_DIR_NODE_FLAG) == 0 {
            let l2_base: usize = ((entry & TBM_DIR_PAYLOAD_MASK) as usize) * TBM_V6_L2_ENTRIES;
            let octet3: usize = ((raw >> TBM_V4_L2_SHIFT) & 0xFF) as usize;
            entry = unsafe { *dir_l2.get_unchecked(l2_base + octet3) };
            shift = TBM_V4_L2_START_SHIFT;
            sub32 = raw << 24;
        }
        Self::resolve_v4_entry(
            (nodes.as_ptr(), pool.as_ptr(), leaves.as_ptr()),
            values,
            raw,
            sub32,
            entry,
            shift,
        )
    }

    /// Resolves a post-directory IPv4 entry (`inline leaf`, `TbmLeaf`, or `TbmNode` walk) into an `Option<&V>`.
    ///
    /// # Arguments
    ///
    /// - `TbmArena` - `(nodes_ptr, pool_ptr, leaves_ptr)` arena base pointers.
    /// - `&[Option<V>]` - Backing route value storage.
    /// - `u32` - Host-order IPv4 address.
    /// - `u32` - 32-bit MSB-aligned sub-prefix immediately below the resolved directory depth.
    /// - `u64` - Resolved non-L2 64-bit entry.
    /// - `u32` - Initial Tree-Bitmap nibble shift when `(entry as i64) < 0`.
    ///
    /// # Returns
    ///
    /// - `Option<&V>` - Borrowed route value or `None`.
    #[inline(always)]
    fn resolve_v4_entry(
        arena: TbmArena,
        values: &[Option<V>],
        raw: u32,
        sub32: u32,
        entry: u64,
        mut shift: u32,
    ) -> Option<&V> {
        let (nodes_ptr, pool_ptr, leaves_ptr): (*const TbmNode, *const u32, *const TbmLeaf) = arena;
        if (entry as i64) >= 0 {
            return Self::resolve_value(values, Self::eval_inline_leaf(entry, sub32 >> 16));
        }
        if (entry & TBM_DIR_LEAF_FLAG) != 0 {
            let leaf: &TbmLeaf =
                unsafe { &*leaves_ptr.add((entry & TBM_DIR_PAYLOAD_MASK) as usize) };
            return Self::resolve_value(values, Self::eval_compact_leaf(leaf, sub32));
        }
        let mut best: u32 = 0;
        let mut n: u32 = ((entry & TBM_DIR_PAYLOAD_MASK) as u32) + 1;
        unsafe {
            Self::step_v4_lane::<true>(nodes_ptr, pool_ptr, raw, shift, &mut best, &mut n);
        }
        shift = shift.wrapping_sub(4);
        while n != 0 {
            unsafe {
                Self::step_v4_lane::<false>(nodes_ptr, pool_ptr, raw, shift, &mut best, &mut n);
            }
            shift = shift.wrapping_sub(4);
        }
        Self::resolve_value(values, best)
    }

    /// Resolves the longest-prefix IPv6 route matching `raw` via 3-level 64-bit inline-leaf DIR-16+8+8, compact side-leaves, and 4-bit Tree-Bitmap.
    ///
    /// # Arguments
    ///
    /// - `u128` - Host-order IPv6 address.
    ///
    /// # Returns
    ///
    /// - `Option<&V>` - Borrowed value of the longest matching prefix, or `None`.
    #[inline(always)]
    pub(crate) fn lookup_v6(&self, raw: u128) -> Option<&V> {
        let Self {
            nodes,
            pool,
            values,
            dir,
            dir_l2,
            leaves,
            ..
        } = self;
        if dir.is_empty() {
            return None;
        }
        let hi: u64 = (raw >> 64) as u64;
        let lo: u64 = raw as u64;
        let mut entry: u64 = unsafe { *dir.get_unchecked((hi >> TBM_V6_HI_DIR_SHIFT) as usize) };
        let mut shift: u32 = TBM_V6_START_SHIFT;
        let mut sub32: u32 = (hi >> 16) as u32;
        if (entry as i64) < 0 && (entry & TBM_DIR_NODE_FLAG) == 0 {
            let l2_base: usize = ((entry & TBM_DIR_PAYLOAD_MASK) as usize) * TBM_V6_L2_ENTRIES;
            let byte2: usize = ((hi >> TBM_V6_L2_SHIFT) & TBM_V6_L2_INDEX_MASK) as usize;
            entry = unsafe { *dir_l2.get_unchecked(l2_base + byte2) };
            shift = TBM_V6_L2_START_SHIFT;
            sub32 = (hi >> 8) as u32;
            if (entry as i64) < 0 && (entry & TBM_DIR_NODE_FLAG) == 0 {
                let l3_base: usize = ((entry & TBM_DIR_PAYLOAD_MASK) as usize) * TBM_V6_L2_ENTRIES;
                let byte3: usize = ((hi >> TBM_V6_L3_SHIFT) & TBM_V6_L2_INDEX_MASK) as usize;
                entry = unsafe { *dir_l2.get_unchecked(l3_base + byte3) };
                shift = TBM_V6_L3_START_SHIFT;
                sub32 = hi as u32;
            }
        }
        Self::resolve_v6_entry(
            (nodes.as_ptr(), pool.as_ptr(), leaves.as_ptr()),
            values,
            (hi, lo),
            sub32,
            entry,
            shift,
        )
    }

    /// Resolves a post-directory IPv6 entry (`inline leaf`, `TbmLeaf`, or `TbmNode` walk) into an `Option<&V>`.
    ///
    /// # Arguments
    ///
    /// - `TbmArena` - `(nodes_ptr, pool_ptr, leaves_ptr)` arena base pointers.
    /// - `&[Option<V>]` - Backing route value storage.
    /// - `(u64, u64)` - `(hi, lo)` 64-bit halves of the IPv6 address.
    /// - `u32` - 32-bit MSB-aligned sub-prefix immediately below the resolved directory depth.
    /// - `u64` - Resolved non-L2/L3 64-bit entry.
    /// - `u32` - Initial Tree-Bitmap nibble shift when `(entry as i64) < 0`.
    ///
    /// # Returns
    ///
    /// - `Option<&V>` - Borrowed route value or `None`.
    #[inline(always)]
    fn resolve_v6_entry(
        arena: TbmArena,
        values: &[Option<V>],
        addr: (u64, u64),
        sub32: u32,
        entry: u64,
        mut shift: u32,
    ) -> Option<&V> {
        let (nodes_ptr, pool_ptr, leaves_ptr): (*const TbmNode, *const u32, *const TbmLeaf) = arena;
        if (entry as i64) >= 0 {
            return Self::resolve_value(values, Self::eval_inline_leaf(entry, sub32 >> 16));
        }
        if (entry & TBM_DIR_LEAF_FLAG) != 0 {
            let leaf: &TbmLeaf =
                unsafe { &*leaves_ptr.add((entry & TBM_DIR_PAYLOAD_MASK) as usize) };
            return Self::resolve_value(values, Self::eval_compact_leaf(leaf, sub32));
        }
        let (hi, lo): (u64, u64) = addr;
        let mut best: u32 = 0;
        let mut n: u32 = ((entry & TBM_DIR_PAYLOAD_MASK) as u32) + 1;
        unsafe {
            Self::step_v6_lane::<true>(nodes_ptr, pool_ptr, hi, lo, shift, &mut best, &mut n);
        }
        shift = shift.wrapping_sub(4);
        while n != 0 {
            unsafe {
                Self::step_v6_lane::<false>(nodes_ptr, pool_ptr, hi, lo, shift, &mut best, &mut n);
            }
            shift = shift.wrapping_sub(4);
        }
        Self::resolve_value(values, best)
    }

    /// Resolves a packed `val_id + 1` handle into an `Option<&V>`.
    ///
    /// # Arguments
    ///
    /// - `&[Option<V>]` - Backing route value storage.
    /// - `u32` - Packed handle (`0` = no match, `val_id + 1` = matched route).
    ///
    /// # Returns
    ///
    /// - `Option<&V>` - Borrowed route payload or `None`.
    #[inline(always)]
    fn resolve_value(values: &[Option<V>], best: u32) -> Option<&V> {
        if best == 0 {
            None
        } else {
            #[cfg(not(debug_assertions))]
            {
                // SAFETY: Every live `val_id + 1` handle reachable from the trie or directory tables holds `Some(v)`.
                Some(unsafe {
                    values
                        .get_unchecked((best - 1) as usize)
                        .as_ref()
                        .unwrap_unchecked()
                })
            }
            #[cfg(debug_assertions)]
            {
                unsafe { values.get_unchecked((best - 1) as usize) }.as_ref()
            }
        }
    }

    /// Advances one IPv4 Tree-Bitmap lane by one 4-bit stride level and prefetches its next-depth node.
    ///
    /// # Arguments
    ///
    /// - `*const TbmNode` - Base pointer to the Tree-Bitmap node arena.
    /// - `*const u32` - Base pointer to the flat slab pool.
    /// - `u32` - Host-order IPv4 address for this lane.
    /// - `u32` - Current nibble shift (`12, 8, 4, 0, wrapping`).
    /// - `&mut u32` - Running best route handle (`val_id + 1`).
    /// - `&mut u32` - Current node handle (`node_idx + 1`, set to `0` when walk terminates).
    #[inline(always)]
    unsafe fn step_v4_lane<const FIRST: bool>(
        nodes_ptr: *const TbmNode,
        pool_ptr: *const u32,
        raw: u32,
        shift: u32,
        best: &mut u32,
        node_plus_one: &mut u32,
    ) {
        let node: &TbmNode = unsafe { &*nodes_ptr.add((*node_plus_one - 1) as usize) };
        if FIRST {
            *best = node.dir_best;
        }
        let nibble: usize = if shift < 32 {
            ((raw >> shift) & 0xF) as usize
        } else {
            0
        };
        let hit: u32 = unsafe { node.best_internal_for_nibble(pool_ptr, nibble) };
        if hit != 0 {
            *best = hit;
        }
        if shift >= 32 {
            *node_plus_one = 0;
            return;
        }
        if let Some(next) = unsafe { node.child_for_nibble(pool_ptr, nibble) } {
            *node_plus_one = next + 1;
            unsafe {
                IpCidrSet::prefetch_l1(nodes_ptr.add(next as usize));
            }
        } else {
            *node_plus_one = 0;
        }
    }

    /// Issues an L1 prefetch for a non-inline 64-bit target (`sub-table`, `TbmLeaf`, or `TbmNode`).
    ///
    /// # Arguments
    ///
    /// - `*const u64` - Base pointer to L2/L3 sub-tables.
    /// - `*const TbmLeaf` - Base pointer to compact 4-route side-leaves.
    /// - `*const TbmNode` - Base pointer to Tree-Bitmap nodes.
    /// - `u64` - Tagged 64-bit directory entry.
    /// - `usize` - Precomputed sub-table entry offset when `entry` points to an L2/L3 table.
    #[inline(always)]
    unsafe fn prefetch_ext_target(
        dir_l2_ptr: *const u64,
        leaves_ptr: *const TbmLeaf,
        nodes_ptr: *const TbmNode,
        entry: u64,
        sub_off: usize,
    ) {
        if (entry as i64) < 0 {
            let payload: usize = (entry & TBM_DIR_PAYLOAD_MASK) as usize;
            let pf_ptr: *const u8 = if (entry & TBM_DIR_NODE_FLAG) == 0 {
                unsafe { dir_l2_ptr.add(sub_off).cast::<u8>() }
            } else if (entry & TBM_DIR_LEAF_FLAG) != 0 {
                unsafe { leaves_ptr.add(payload).cast::<u8>() }
            } else {
                unsafe { nodes_ptr.add(payload).cast::<u8>() }
            };
            unsafe {
                IpCidrSet::prefetch_l1(pf_ptr);
            }
        }
    }

    /// Resolves a batch of IPv4 items into `out` using 64-bit inline-leaf DIR-24-8, compact 4-route side-leaves, and a 2-stage software-pipelined walker.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Target IPv4 Tree-Bitmap trie.
    /// - `&[T]` - Input IPv4 items.
    /// - `&mut Vec<Option<&'a V>>` - Reusable output buffer cleared and populated in input order.
    /// - `F` - Conversion closure from `T` to host-order `u32`.
    #[inline(always)]
    pub(crate) fn lookup_v4_batch_core<'a, T, F>(
        &'a self,
        items: &[T],
        out: &mut Vec<Option<&'a V>>,
        to_u32: F,
    ) where
        T: Copy,
        F: Fn(T) -> u32,
    {
        out.clear();
        let len: usize = items.len();
        if len == 0 {
            return;
        }
        let Self {
            nodes,
            pool,
            values,
            dir,
            dir_l2,
            leaves,
            ..
        } = self;
        if dir.is_empty() {
            out.resize(len, None);
            return;
        }
        out.reserve(len);
        let dst: *mut Option<&'a V> = out.as_mut_ptr();
        let dir_ptr: *const u64 = dir.as_ptr();
        let dir_l2_ptr: *const u64 = dir_l2.as_ptr();
        let leaves_ptr: *const TbmLeaf = leaves.as_ptr();
        let nodes_ptr: *const TbmNode = nodes.as_ptr();
        let pool_ptr: *const u32 = pool.as_ptr();
        let mut i: usize = 0;
        let ring_n: usize = TBM_INTERLEAVE_WIDTH;
        let lookahead: usize = ring_n * 2;
        if len >= lookahead {
            let mut r_raw: [u32; TBM_INTERLEAVE_WIDTH] = [0; TBM_INTERLEAVE_WIDTH];
            let mut r_dir: [u64; TBM_INTERLEAVE_WIDTH] = [0; TBM_INTERLEAVE_WIDTH];
            let mut p0: usize = 0;
            while p0 < ring_n {
                let raw: u32 = to_u32(unsafe { *items.get_unchecked(p0) });
                unsafe {
                    IpCidrSet::prefetch_l1(dir_ptr.add((raw >> TBM_V4_DIR_SHIFT) as usize));
                }
                p0 += 1;
            }
            let mut p1: usize = 0;
            while p1 < ring_n {
                let pf: u32 = to_u32(unsafe { *items.get_unchecked(p1 + ring_n) });
                unsafe {
                    IpCidrSet::prefetch_l1(dir_ptr.add((pf >> TBM_V4_DIR_SHIFT) as usize));
                }
                let raw: u32 = to_u32(unsafe { *items.get_unchecked(p1) });
                let e: u64 = unsafe { *dir_ptr.add((raw >> TBM_V4_DIR_SHIFT) as usize) };
                r_raw[p1] = raw;
                r_dir[p1] = e;
                let l2_off: usize = ((e & TBM_DIR_PAYLOAD_MASK) as usize) * TBM_V6_L2_ENTRIES
                    + (((raw >> TBM_V4_L2_SHIFT) & 0xFF) as usize);
                unsafe {
                    Self::prefetch_ext_target(dir_l2_ptr, leaves_ptr, nodes_ptr, e, l2_off);
                }
                p1 += 1;
            }
            let steady_end: usize = len - lookahead;
            while i < steady_end {
                let slot: usize = i & (TBM_INTERLEAVE_WIDTH - 1);
                let cur_raw: u32 = r_raw[slot];
                let cur_e: u64 = r_dir[slot];
                let pf_raw: u32 = to_u32(unsafe { *items.get_unchecked(i + lookahead) });
                unsafe {
                    IpCidrSet::prefetch_l1(dir_ptr.add((pf_raw >> TBM_V4_DIR_SHIFT) as usize));
                }
                let st1_raw: u32 = to_u32(unsafe { *items.get_unchecked(i + ring_n) });
                let st1_e: u64 = unsafe { *dir_ptr.add((st1_raw >> TBM_V4_DIR_SHIFT) as usize) };
                r_raw[slot] = st1_raw;
                r_dir[slot] = st1_e;
                let st1_l2: usize = ((st1_e & TBM_DIR_PAYLOAD_MASK) as usize) * TBM_V6_L2_ENTRIES
                    + (((st1_raw >> TBM_V4_L2_SHIFT) & 0xFF) as usize);
                unsafe {
                    Self::prefetch_ext_target(dir_l2_ptr, leaves_ptr, nodes_ptr, st1_e, st1_l2);
                }
                let res: Option<&'a V> = if (cur_e as i64) >= 0 {
                    Self::resolve_value(values, Self::eval_inline_leaf(cur_e, cur_raw & 0xFFFF))
                } else if (cur_e & TBM_DIR_NODE_FLAG) != 0 {
                    Self::resolve_v4_entry(
                        (nodes_ptr, pool_ptr, leaves_ptr),
                        values,
                        cur_raw,
                        cur_raw << 16,
                        cur_e,
                        TBM_V4_START_SHIFT,
                    )
                } else {
                    let l2_off: usize = ((cur_e & TBM_DIR_PAYLOAD_MASK) as usize)
                        * TBM_V6_L2_ENTRIES
                        + (((cur_raw >> TBM_V4_L2_SHIFT) & 0xFF) as usize);
                    let l2_e: u64 = unsafe { *dir_l2_ptr.add(l2_off) };
                    Self::resolve_v4_entry(
                        (nodes_ptr, pool_ptr, leaves_ptr),
                        values,
                        cur_raw,
                        cur_raw << 24,
                        l2_e,
                        TBM_V4_L2_START_SHIFT,
                    )
                };
                unsafe {
                    dst.add(i).write(res);
                }
                i += 1;
            }
            let drain_end: usize = i + ring_n;
            while i < drain_end {
                let slot: usize = i & (TBM_INTERLEAVE_WIDTH - 1);
                let cur_raw: u32 = r_raw[slot];
                let cur_e: u64 = r_dir[slot];
                let res: Option<&'a V> = if (cur_e as i64) >= 0 {
                    Self::resolve_value(values, Self::eval_inline_leaf(cur_e, cur_raw & 0xFFFF))
                } else if (cur_e & TBM_DIR_NODE_FLAG) != 0 {
                    Self::resolve_v4_entry(
                        (nodes_ptr, pool_ptr, leaves_ptr),
                        values,
                        cur_raw,
                        cur_raw << 16,
                        cur_e,
                        TBM_V4_START_SHIFT,
                    )
                } else {
                    let l2_off: usize = ((cur_e & TBM_DIR_PAYLOAD_MASK) as usize)
                        * TBM_V6_L2_ENTRIES
                        + (((cur_raw >> TBM_V4_L2_SHIFT) & 0xFF) as usize);
                    let l2_e: u64 = unsafe { *dir_l2_ptr.add(l2_off) };
                    Self::resolve_v4_entry(
                        (nodes_ptr, pool_ptr, leaves_ptr),
                        values,
                        cur_raw,
                        cur_raw << 24,
                        l2_e,
                        TBM_V4_L2_START_SHIFT,
                    )
                };
                unsafe {
                    dst.add(i).write(res);
                }
                i += 1;
            }
        }
        while i < len {
            let raw: u32 = to_u32(unsafe { *items.get_unchecked(i) });
            unsafe {
                dst.add(i).write(self.lookup_v4(raw));
            }
            i += 1;
        }
        unsafe {
            out.set_len(len);
        }
    }

    /// Advances one IPv6 Tree-Bitmap lane by one 4-bit stride level and prefetches its next-depth node.
    ///
    /// # Arguments
    ///
    /// - `*const TbmNode` - Base pointer to the Tree-Bitmap node arena.
    /// - `*const u32` - Base pointer to the flat slab pool.
    /// - `u64` - Upper 64 bits of the IPv6 address.
    /// - `u64` - Lower 64 bits of the IPv6 address.
    /// - `u32` - Current nibble shift (`108, 104, ..., 0, wrapping`).
    /// - `&mut u32` - Running best route handle (`val_id + 1`).
    /// - `&mut u32` - Current node handle (`node_idx + 1`, set to `0` when walk terminates).
    #[inline(always)]
    unsafe fn step_v6_lane<const FIRST: bool>(
        nodes_ptr: *const TbmNode,
        pool_ptr: *const u32,
        hi: u64,
        lo: u64,
        shift: u32,
        best: &mut u32,
        node_plus_one: &mut u32,
    ) {
        let node: &TbmNode = unsafe { &*nodes_ptr.add((*node_plus_one - 1) as usize) };
        if FIRST {
            *best = node.dir_best;
        }
        let nibble: usize = if shift >= 128 {
            0
        } else if shift >= 64 {
            ((hi >> (shift - 64)) & 0xF) as usize
        } else {
            ((lo >> shift) & 0xF) as usize
        };
        let hit: u32 = unsafe { node.best_internal_for_nibble(pool_ptr, nibble) };
        if hit != 0 {
            *best = hit;
        }
        if shift >= 128 {
            *node_plus_one = 0;
            return;
        }
        if let Some(next) = unsafe { node.child_for_nibble(pool_ptr, nibble) } {
            *node_plus_one = next + 1;
            unsafe {
                IpCidrSet::prefetch_l1(nodes_ptr.add(next as usize));
            }
        } else {
            *node_plus_one = 0;
        }
    }

    /// Resolves a batch of IPv6 items into `out` using 64-bit inline-leaf DIR-16+8+8 tables and a branchless 3-stage software-pipelined walker.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Target IPv6 Tree-Bitmap trie.
    /// - `&[T]` - Input IPv6 items.
    /// - `&mut Vec<Option<&'a V>>` - Reusable output buffer cleared and populated in input order.
    /// - `F` - Conversion closure from `T` to host-order `u128`.
    #[inline(always)]
    pub(crate) fn lookup_v6_batch_core<'a, T, F>(
        &'a self,
        items: &[T],
        out: &mut Vec<Option<&'a V>>,
        to_u128: F,
    ) where
        T: Copy,
        F: Fn(T) -> u128,
    {
        out.clear();
        let len: usize = items.len();
        if len == 0 {
            return;
        }
        let Self {
            nodes,
            pool,
            values,
            dir,
            dir_l2,
            leaves,
            ..
        } = self;
        if dir.is_empty() {
            out.resize(len, None);
            return;
        }
        out.reserve(len);
        let dst: *mut Option<&'a V> = out.as_mut_ptr();
        let dir_ptr: *const u64 = dir.as_ptr();
        let dir_l2_ptr: *const u64 = dir_l2.as_ptr();
        let leaves_ptr: *const TbmLeaf = leaves.as_ptr();
        let nodes_ptr: *const TbmNode = nodes.as_ptr();
        let pool_ptr: *const u32 = pool.as_ptr();
        let mut i: usize = 0;
        let has_l2: bool = !dir_l2.is_empty();
        let ring_n: usize = TBM_INTERLEAVE_WIDTH;
        if len >= ring_n * 2 {
            let mut r_hi: [u64; TBM_INTERLEAVE_WIDTH] = [0; TBM_INTERLEAVE_WIDTH];
            let mut r_e: [u64; TBM_INTERLEAVE_WIDTH] = [0; TBM_INTERLEAVE_WIDTH];
            let mut r_l2: [u8; TBM_INTERLEAVE_WIDTH] = [0; TBM_INTERLEAVE_WIDTH];
            let mut p0: usize = 0;
            while p0 < ring_n {
                let hi: u64 = (to_u128(unsafe { *items.get_unchecked(p0) }) >> 64) as u64;
                let e1: u64 = unsafe { *dir_ptr.add((hi >> TBM_V6_HI_DIR_SHIFT) as usize) };
                let is_l2: bool = has_l2 && (e1 as i64) < 0 && (e1 & TBM_DIR_NODE_FLAG) == 0;
                let e2: u64 = if is_l2 {
                    let l2_off: usize = ((e1 & TBM_DIR_PAYLOAD_MASK) as usize) * TBM_V6_L2_ENTRIES
                        + (((hi >> TBM_V6_L2_SHIFT) & TBM_V6_L2_INDEX_MASK) as usize);
                    unsafe { *dir_l2_ptr.add(l2_off) }
                } else {
                    e1
                };
                let l3_off: usize = ((e2 & TBM_DIR_PAYLOAD_MASK) as usize) * TBM_V6_L2_ENTRIES
                    + (((hi >> TBM_V6_L3_SHIFT) & TBM_V6_L2_INDEX_MASK) as usize);
                r_hi[p0] = hi;
                r_e[p0] = e2;
                r_l2[p0] = u8::from(is_l2);
                unsafe {
                    Self::prefetch_ext_target(dir_l2_ptr, leaves_ptr, nodes_ptr, e2, l3_off);
                }
                p0 += 1;
            }
            let steady_end: usize = len - ring_n;
            while i < steady_end {
                let slot: usize = i & (TBM_INTERLEAVE_WIDTH - 1);
                let cur_hi: u64 = r_hi[slot];
                let cur_e: u64 = r_e[slot];
                let was_l2: u8 = r_l2[slot];
                let st1_hi: u64 =
                    (to_u128(unsafe { *items.get_unchecked(i + ring_n) }) >> 64) as u64;
                let st1_e1: u64 = unsafe { *dir_ptr.add((st1_hi >> TBM_V6_HI_DIR_SHIFT) as usize) };
                let st1_is_l2: bool =
                    has_l2 && (st1_e1 as i64) < 0 && (st1_e1 & TBM_DIR_NODE_FLAG) == 0;
                let st1_e2: u64 = if st1_is_l2 {
                    let st1_l2_off: usize = ((st1_e1 & TBM_DIR_PAYLOAD_MASK) as usize)
                        * TBM_V6_L2_ENTRIES
                        + (((st1_hi >> TBM_V6_L2_SHIFT) & TBM_V6_L2_INDEX_MASK) as usize);
                    unsafe { *dir_l2_ptr.add(st1_l2_off) }
                } else {
                    st1_e1
                };
                let st1_l3_off: usize = ((st1_e2 & TBM_DIR_PAYLOAD_MASK) as usize)
                    * TBM_V6_L2_ENTRIES
                    + (((st1_hi >> TBM_V6_L3_SHIFT) & TBM_V6_L2_INDEX_MASK) as usize);
                r_hi[slot] = st1_hi;
                r_e[slot] = st1_e2;
                r_l2[slot] = u8::from(st1_is_l2);
                unsafe {
                    Self::prefetch_ext_target(
                        dir_l2_ptr, leaves_ptr, nodes_ptr, st1_e2, st1_l3_off,
                    );
                }
                let res: Option<&'a V> = if (cur_e as i64) < 0 && (cur_e & TBM_DIR_NODE_FLAG) == 0 {
                    let l3_off: usize = ((cur_e & TBM_DIR_PAYLOAD_MASK) as usize)
                        * TBM_V6_L2_ENTRIES
                        + (((cur_hi >> TBM_V6_L3_SHIFT) & TBM_V6_L2_INDEX_MASK) as usize);
                    let e3: u64 = unsafe { *dir_l2_ptr.add(l3_off) };
                    if (e3 as i64) >= 0 {
                        Self::resolve_value(
                            values,
                            Self::eval_inline_leaf(e3, ((cur_hi >> 16) as u32) & 0xFFFF),
                        )
                    } else if (e3 & TBM_DIR_LEAF_FLAG) != 0 {
                        let leaf: &TbmLeaf =
                            unsafe { &*leaves_ptr.add((e3 & TBM_DIR_PAYLOAD_MASK) as usize) };
                        Self::resolve_value(values, Self::eval_compact_leaf(leaf, cur_hi as u32))
                    } else {
                        let lo: u64 = to_u128(unsafe { *items.get_unchecked(i) }) as u64;
                        Self::resolve_v6_entry(
                            (nodes_ptr, pool_ptr, leaves_ptr),
                            values,
                            (cur_hi, lo),
                            cur_hi as u32,
                            e3,
                            TBM_V6_L3_START_SHIFT,
                        )
                    }
                } else if (cur_e as i64) >= 0 {
                    let sub16: u32 = if was_l2 != 0 {
                        ((cur_hi >> 24) as u32) & 0xFFFF
                    } else {
                        ((cur_hi >> 32) as u32) & 0xFFFF
                    };
                    Self::resolve_value(values, Self::eval_inline_leaf(cur_e, sub16))
                } else {
                    let sub32: u32 = if was_l2 != 0 {
                        (cur_hi >> 8) as u32
                    } else {
                        (cur_hi >> 16) as u32
                    };
                    let cur_shift: u32 = if was_l2 != 0 {
                        TBM_V6_L2_START_SHIFT
                    } else {
                        TBM_V6_START_SHIFT
                    };
                    let lo: u64 = to_u128(unsafe { *items.get_unchecked(i) }) as u64;
                    Self::resolve_v6_entry(
                        (nodes_ptr, pool_ptr, leaves_ptr),
                        values,
                        (cur_hi, lo),
                        sub32,
                        cur_e,
                        cur_shift,
                    )
                };
                unsafe {
                    dst.add(i).write(res);
                }
                i += 1;
            }
            let drain_end: usize = i + ring_n;
            while i < drain_end {
                let slot: usize = i & (TBM_INTERLEAVE_WIDTH - 1);
                let cur_hi: u64 = r_hi[slot];
                let cur_e: u64 = r_e[slot];
                let was_l2: u8 = r_l2[slot];
                let res: Option<&'a V> = if (cur_e as i64) < 0 && (cur_e & TBM_DIR_NODE_FLAG) == 0 {
                    let l3_off: usize = ((cur_e & TBM_DIR_PAYLOAD_MASK) as usize)
                        * TBM_V6_L2_ENTRIES
                        + (((cur_hi >> TBM_V6_L3_SHIFT) & TBM_V6_L2_INDEX_MASK) as usize);
                    let e3: u64 = unsafe { *dir_l2_ptr.add(l3_off) };
                    let lo: u64 = to_u128(unsafe { *items.get_unchecked(i) }) as u64;
                    Self::resolve_v6_entry(
                        (nodes_ptr, pool_ptr, leaves_ptr),
                        values,
                        (cur_hi, lo),
                        cur_hi as u32,
                        e3,
                        TBM_V6_L3_START_SHIFT,
                    )
                } else {
                    let sub32: u32 = if was_l2 != 0 {
                        (cur_hi >> 8) as u32
                    } else {
                        (cur_hi >> 16) as u32
                    };
                    let cur_shift: u32 = if was_l2 != 0 {
                        TBM_V6_L2_START_SHIFT
                    } else {
                        TBM_V6_START_SHIFT
                    };
                    let lo: u64 = to_u128(unsafe { *items.get_unchecked(i) }) as u64;
                    Self::resolve_v6_entry(
                        (nodes_ptr, pool_ptr, leaves_ptr),
                        values,
                        (cur_hi, lo),
                        sub32,
                        cur_e,
                        cur_shift,
                    )
                };
                unsafe {
                    dst.add(i).write(res);
                }
                i += 1;
            }
        }
        while i < len {
            let raw: u128 = to_u128(unsafe { *items.get_unchecked(i) });
            unsafe {
                dst.add(i).write(self.lookup_v6(raw));
            }
            i += 1;
        }
        unsafe {
            out.set_len(len);
        }
    }

    /// Prefetches the DIR-12 entry for an IPv4 address if the directory is populated.
    ///
    /// # Arguments
    ///
    /// - `u32` - Host-order IPv4 address.
    #[inline(always)]
    pub(crate) fn prefetch_dir_v4(&self, raw: u32) {
        let Self { dir, .. } = self;
        if !dir.is_empty() {
            unsafe {
                IpCidrSet::prefetch_l1(dir.as_ptr().add((raw >> TBM_V4_DIR_SHIFT) as usize));
            }
        }
    }

    /// Prefetches the DIR-12 entry for an IPv6 address if the directory is populated.
    ///
    /// # Arguments
    ///
    /// - `u128` - Host-order IPv6 address.
    #[inline(always)]
    pub(crate) fn prefetch_dir_v6(&self, raw: u128) {
        let Self { dir, .. } = self;
        if !dir.is_empty() {
            let hi: u64 = (raw >> 64) as u64;
            unsafe {
                IpCidrSet::prefetch_l1(dir.as_ptr().add((hi >> TBM_V6_HI_DIR_SHIFT) as usize));
            }
        }
    }

    /// Compares two Tree-Bitmap subtrees canonically by logical prefix structure and stored values.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Other trie to compare against.
    /// - `usize` - Node index in `self`.
    /// - `usize` - Node index in `other`.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when both subtrees encode identical prefix-to-value mappings.
    fn subtree_eq(&self, other: &Self, a_idx: usize, b_idx: usize) -> bool
    where
        V: PartialEq,
    {
        let Self {
            nodes: a_nodes,
            pool: a_pool,
            values: a_values,
            ..
        } = self;
        let Self {
            nodes: b_nodes,
            pool: b_pool,
            values: b_values,
            ..
        } = other;
        let a: &TbmNode = &a_nodes[a_idx];
        let b: &TbmNode = &b_nodes[b_idx];
        if a.internal_bitmap != b.internal_bitmap || a.child_bitmap != b.child_bitmap {
            return false;
        }
        let a_ptr: *const u32 = a_pool.as_ptr();
        let b_ptr: *const u32 = b_pool.as_ptr();
        let val_cnt: usize = a.internal_bitmap.count_ones() as usize;
        let mut vi: usize = 0;
        while vi < val_cnt {
            if a_values[unsafe { a.val_at(a_ptr, vi) } as usize]
                != b_values[unsafe { b.val_at(b_ptr, vi) } as usize]
            {
                return false;
            }
            vi += 1;
        }
        let child_cnt: usize = a.child_bitmap.count_ones() as usize;
        let mut ci: usize = 0;
        while ci < child_cnt {
            if !self.subtree_eq(other, unsafe { a.child_at(a_ptr, ci) } as usize, unsafe {
                b.child_at(b_ptr, ci)
            }
                as usize)
            {
                return false;
            }
            ci += 1;
        }
        true
    }
}

/// Canonical insertion-order-independent equality for [`TbmTrie`].
impl<V> PartialEq for TbmTrie<V>
where
    V: PartialEq,
{
    /// Compares two tries by logical route sets regardless of arena allocation history.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Other trie to compare against.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when both tries contain identical prefixes and equal values.
    fn eq(&self, other: &Self) -> bool {
        if self.len() != other.len() {
            return false;
        }
        if self.len() == 0 {
            return true;
        }
        self.subtree_eq(other, 0, 0)
    }
}

/// Reflexive equality marker for [`TbmTrie`].
impl<V> Eq for TbmTrie<V> where V: Eq {}
