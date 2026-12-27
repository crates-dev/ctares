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
            dir_v4_19: Vec::new(),
            dir_v4_19_ext: Vec::new(),
            free_dir_v4_19_ext: Vec::new(),
            dir_v4_hot: Vec::new(),
            dir_v6_hot: Vec::new(),
            dir_v4_hot_ext_count: 0,
            dir_l2: Vec::new(),
            free_l2: Vec::new(),
            dir_l32: Vec::new(),
            free_l32: Vec::new(),
            dir_l32_ext: Vec::new(),
            free_l32_ext: Vec::new(),
            dir_l48: Vec::new(),
            free_l48: Vec::new(),
            dir_l48_flat: Vec::new(),
            free_l48_flat: Vec::new(),
            leaves: Vec::new(),
            free_leaves: Vec::new(),
            leaves_v4: Vec::new(),
            free_leaves_v4: Vec::new(),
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

    /// Allocates a fresh or recycled 65536-entry flat IPv6 `/32` table slot in `self.dir_l32`.
    ///
    /// # Returns
    ///
    /// - `u32` - Zero-based flat `/32` table slot index (`offset = idx * TBM_V6_L32_ENTRIES`).
    fn alloc_l32(&mut self) -> u32 {
        let Self {
            dir_l32, free_l32, ..
        } = self;
        if let Some(reused) = free_l32.pop() {
            let base: usize = (reused as usize) * TBM_V6_L32_ENTRIES;
            dir_l32[base..base + TBM_V6_L32_ENTRIES].fill(0);
            return reused;
        }
        let idx: u32 = (dir_l32.len() / TBM_V6_L32_ENTRIES) as u32;
        dir_l32.resize(dir_l32.len() + TBM_V6_L32_ENTRIES, 0);
        idx
    }

    /// Frees a flat 65536-entry IPv6 `/32` table at `tbl_idx`, reclaiming all compact side-leaves, overflow entries, and L4 `/48` tables inside it.
    ///
    /// # Arguments
    ///
    /// - `u32` - Zero-based flat `/32` table slot index in `self.dir_l32`.
    fn free_l32_table(&mut self, tbl_idx: u32) {
        let base: usize = (tbl_idx as usize) * TBM_V6_L32_ENTRIES;
        let mut slot: usize = 0;
        while slot < TBM_V6_L32_ENTRIES {
            let entry: u32 = {
                let Self { dir_l32, .. } = self;
                let e: u32 = dir_l32[base + slot];
                dir_l32[base + slot] = 0;
                e
            };
            self.reclaim_l32_u32_entry(entry);
            slot += 1;
        }
        let Self { free_l32, .. } = self;
        free_l32.push(tbl_idx);
    }

    /// Allocates a fresh or recycled 64-bit overflow slot in `self.dir_l32_ext`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Full 64-bit depth-32 entry (`inline single-route`, `dir_l48`, or `TbmNode`).
    ///
    /// # Returns
    ///
    /// - `u32` - Zero-based slot index in `self.dir_l32_ext`.
    fn alloc_l32_ext(&mut self, val: u64) -> u32 {
        let Self {
            dir_l32_ext,
            free_l32_ext,
            ..
        } = self;
        if let Some(reused) = free_l32_ext.pop() {
            dir_l32_ext[reused as usize] = val;
            return reused;
        }
        if dir_l32_ext.is_empty() {
            dir_l32_ext.push(0);
        }
        let idx: u32 = dir_l32_ext.len() as u32;
        dir_l32_ext.push(val);
        idx
    }

    /// Recycles any [`TbmLeaf`], `dir_l32_ext` slot, or IPv6 L4 `/48` table owned by a replaced 32-bit `dir_l32` entry.
    ///
    /// # Arguments
    ///
    /// - `u32` - Previous 32-bit flat `/32` directory entry being overwritten.
    #[inline(always)]
    fn reclaim_l32_u32_entry(&mut self, prev: u32) {
        if (prev as i32) >= 0 {
            return;
        }
        if (prev & TBM_L32_LEAF_FLAG) != 0 {
            let Self { free_leaves, .. } = self;
            free_leaves.push(prev & TBM_L32_PAYLOAD_MASK);
        } else {
            let ext_idx: u32 = prev & TBM_L32_PAYLOAD_MASK;
            let ext_val: u64 = {
                let Self {
                    dir_l32_ext,
                    free_l32_ext,
                    ..
                } = self;
                let v: u64 = dir_l32_ext[ext_idx as usize];
                dir_l32_ext[ext_idx as usize] = 0;
                free_l32_ext.push(ext_idx);
                v
            };
            self.reclaim_l32_entry(ext_val);
        }
    }

    /// Packs a depth-32 IPv6 directory entry into a compact 32-bit `dir_l32` word (`>= 0` pure direct handle, `11` `TbmLeaf`, or `10` `dir_l32_ext`).
    ///
    /// # Arguments
    ///
    /// - `u32` - Best covering route `val_id + 1` from strictly shorter prefixes.
    /// - `Option<u32>` - Optional Tree-Bitmap node index at depth 32.
    ///
    /// # Returns
    ///
    /// - `u32` - Compact 32-bit entry for `self.dir_l32`.
    fn pack_v6_l32_entry_u32(&mut self, best_plus_one: u32, node_opt: Option<u32>) -> u32 {
        let packed: u64 = self.pack_v6_l32_entry(best_plus_one, node_opt);
        if (packed as i64) >= 0 {
            let fb: u32 = (packed & TBM_INLINE_VAL_MASK) as u32;
            let val: u32 = ((packed >> TBM_INLINE_VAL_SHIFT) & TBM_INLINE_VAL_MASK) as u32;
            if fb == val {
                return fb;
            }
            let ext_idx: u32 = self.alloc_l32_ext(packed);
            return TBM_L32_EXT_TAG | ext_idx;
        }
        if (packed & (TBM_DIR_TAG_MASK | TBM_V6_LEAF_FULL128_FLAG)) == TBM_DIR_LEAF_TAG {
            return TBM_L32_LEAF_TAG | ((packed & TBM_DIR_PAYLOAD_MASK) as u32);
        }
        let ext_idx: u32 = self.alloc_l32_ext(packed);
        TBM_L32_EXT_TAG | ext_idx
    }

    /// Packs a depth-48 IPv6 directory entry into a compact 32-bit `dir_l48_flat` word (`>= 0` pure direct handle, `11` `TbmLeaf`, or `10` `dir_l32_ext`).
    ///
    /// # Arguments
    ///
    /// - `u32` - Best covering route `val_id + 1` from strictly shorter prefixes.
    /// - `Option<u32>` - Optional Tree-Bitmap node index at depth 48.
    ///
    /// # Returns
    ///
    /// - `u32` - Compact 32-bit entry for `self.dir_l48_flat`.
    fn pack_v6_l48_entry_u32(&mut self, best_plus_one: u32, node_opt: Option<u32>) -> u32 {
        let packed: u64 = self.pack_dir_entry(
            best_plus_one,
            node_opt,
            TBM_LEAF_MAX_EXTRA_BITS,
            TBM_V6_L48_DEPTH,
        );
        if (packed as i64) >= 0 {
            let fb: u32 = (packed & TBM_INLINE_VAL_MASK) as u32;
            let val: u32 = ((packed >> TBM_INLINE_VAL_SHIFT) & TBM_INLINE_VAL_MASK) as u32;
            if fb == val {
                return fb;
            }
            let ext_idx: u32 = self.alloc_l32_ext(packed);
            return TBM_L32_EXT_TAG | ext_idx;
        }
        if (packed & (TBM_DIR_TAG_MASK | TBM_V6_LEAF_FULL128_FLAG)) == TBM_DIR_LEAF_TAG {
            return TBM_L32_LEAF_TAG | ((packed & TBM_DIR_PAYLOAD_MASK) as u32);
        }
        let ext_idx: u32 = self.alloc_l32_ext(packed);
        TBM_L32_EXT_TAG | ext_idx
    }

    /// Allocates a fresh or recycled 65536-entry flat 32-bit IPv6 `/48` direct table in `self.dir_l48_flat`.
    ///
    /// # Returns
    ///
    /// - `u32` - Zero-based flat `/48` table slot index (`offset = idx * TBM_V6_L32_ENTRIES`).
    fn alloc_l48_flat(&mut self) -> u32 {
        let Self {
            dir_l48_flat,
            free_l48_flat,
            ..
        } = self;
        if let Some(reused) = free_l48_flat.pop() {
            let base: usize = (reused as usize) * TBM_V6_L32_ENTRIES;
            dir_l48_flat[base..base + TBM_V6_L32_ENTRIES].fill(0);
            return reused;
        }
        let idx: u32 = (dir_l48_flat.len() / TBM_V6_L32_ENTRIES) as u32;
        dir_l48_flat.resize(dir_l48_flat.len() + TBM_V6_L32_ENTRIES, 0);
        idx
    }

    /// Frees a 65536-entry flat 32-bit IPv6 `/48` direct table at `tbl_idx`, reclaiming all leaves and overflow entries inside it.
    ///
    /// # Arguments
    ///
    /// - `u32` - Zero-based flat `/48` table slot index in `self.dir_l48_flat`.
    fn free_l48_flat_table(&mut self, tbl_idx: u32) {
        let base: usize = (tbl_idx as usize) * TBM_V6_L32_ENTRIES;
        let mut slot: usize = 0;
        while slot < TBM_V6_L32_ENTRIES {
            let entry: u32 = {
                let Self { dir_l48_flat, .. } = self;
                let e: u32 = dir_l48_flat[base + slot];
                dir_l48_flat[base + slot] = 0;
                e
            };
            self.reclaim_l32_u32_entry(entry);
            slot += 1;
        }
        let Self { free_l48_flat, .. } = self;
        free_l48_flat.push(tbl_idx);
    }

    /// Recursively fills slots of a 65536-entry flat 32-bit IPv6 `/48` table in `self.dir_l48_flat` from `depth` (`32..=48`) to `48`.
    ///
    /// # Arguments
    ///
    /// - `Option<u32>` - Current Tree-Bitmap node index at `depth`.
    /// - `u8` - Current prefix bit depth (`32, 36, 40, 44, or 48`).
    /// - `usize` - Base offset into `self.dir_l48_flat` (`l48_flat_idx * TBM_V6_L32_ENTRIES`).
    /// - `usize` - Accumulated sub-prefix offset within `0..65536`.
    /// - `u32` - Best inherited route `val_id + 1` from ancestor nodes.
    fn fill_l48_flat_subtable(
        &mut self,
        node_opt: Option<u32>,
        depth: u8,
        l48_base: usize,
        sub_prefix: usize,
        best_plus_one: u32,
    ) {
        if depth == TBM_V6_L48_DEPTH {
            let prev: u32 = {
                let Self { dir_l48_flat, .. } = self;
                dir_l48_flat[l48_base + sub_prefix]
            };
            self.reclaim_l32_u32_entry(prev);
            let packed: u32 = self.pack_v6_l48_entry_u32(best_plus_one, node_opt);
            let Self { dir_l48_flat, .. } = self;
            dir_l48_flat[l48_base + sub_prefix] = packed;
            return;
        }
        let Some(node_idx) = node_opt else {
            let rem_bits: u8 = TBM_V6_L48_DEPTH - depth;
            let count: usize = 1usize << rem_bits;
            let start: usize = l48_base + (sub_prefix << rem_bits);
            let Self { dir_l48_flat, .. } = self;
            dir_l48_flat[start..start + count].fill(best_plus_one);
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
            self.fill_l48_flat_subtable(
                next_child,
                depth + TBM_STRIDE_BITS,
                l48_base,
                (sub_prefix << TBM_STRIDE_BITS) | nibble,
                next_best,
            );
            nibble += 1;
        }
    }

    /// Allocates or recycles one 64-bit overflow entry in `dir_v4_19_ext` and returns its tagged 32-bit `dir_v4_19` handle.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<u64>` - Backing `dir_v4_19_ext` table.
    /// - `&mut Vec<u32>` - Recycled free-list for `dir_v4_19_ext`.
    /// - `u64` - 64-bit directory entry to store in `dir_v4_19_ext`.
    ///
    /// # Returns
    ///
    /// - `u32` - Tagged `dir_v4_19` slot (`TBM_DIR19_EXT_FLAG | idx`).
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn alloc_dir_v4_19_ext(
        dir_v4_19_ext: &mut Vec<u64>,
        free_dir_v4_19_ext: &mut Vec<u32>,
        entry: u64,
    ) -> u32 {
        let idx: u32 = if let Some(recycled) = free_dir_v4_19_ext.pop() {
            dir_v4_19_ext[recycled as usize] = entry;
            recycled
        } else {
            let next: u32 = dir_v4_19_ext.len() as u32;
            dir_v4_19_ext.push(entry);
            next
        };
        TBM_DIR19_EXT_FLAG | idx
    }

    /// Writes one `dir_v4_19` slot while recycling any previous `dir_v4_19_ext` handle held by that slot.
    ///
    /// # Arguments
    ///
    /// - `&mut [u32]` - Backing `dir_v4_19` slice (`524288` entries).
    /// - `&mut Vec<u32>` - Recycled free-list for `dir_v4_19_ext`.
    /// - `usize` - Target `/19` slot index.
    /// - `u32` - New 32-bit `dir_v4_19` value (direct handle or tagged `dir_v4_19_ext` index).
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn write_dir_v4_19_slot(
        dir_v4_19: &mut [u32],
        free_dir_v4_19_ext: &mut Vec<u32>,
        idx19: usize,
        val: u32,
    ) {
        let prev: u32 = dir_v4_19[idx19];
        if (prev as i32) < 0 {
            free_dir_v4_19_ext.push(prev & TBM_DIR19_PAYLOAD_MASK);
        }
        dir_v4_19[idx19] = val;
    }

    /// Synchronizes the eight `/19` slots in `dir_v4_19` backing one `/16` root `dir` slot.
    ///
    /// # Arguments
    ///
    /// - `&mut [u32]` - Backing `dir_v4_19` slice (`524288` entries).
    /// - `&mut Vec<u64>` - Backing `dir_v4_19_ext` overflow vector.
    /// - `&mut Vec<u32>` - Recycled free-list for `dir_v4_19_ext`.
    /// - `&[TbmLeafV4]` - Compact 32-byte IPv4 side-leaf arena.
    /// - `usize` - Target `/16` root slot index (`0..65536`).
    /// - `u64` - New 64-bit `/16` root directory entry.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn sync_dir_v4_19_slot(
        dir_v4_19: &mut [u32],
        dir_v4_19_ext: &mut Vec<u64>,
        free_dir_v4_19_ext: &mut Vec<u32>,
        leaves_v4: &[TbmLeafV4],
        slot16: usize,
        entry: u64,
    ) {
        let base19: usize = slot16 << 3;
        if (entry as i64) >= 0 {
            let fb: u32 = (entry & TBM_INLINE_VAL_MASK) as u32;
            let val: u32 = ((entry >> TBM_INLINE_VAL_SHIFT) & TBM_INLINE_VAL_MASK) as u32;
            if val == fb {
                let mut q: usize = 0;
                while q < 8 {
                    Self::write_dir_v4_19_slot(dir_v4_19, free_dir_v4_19_ext, base19 + q, fb);
                    q += 1;
                }
                return;
            }
            let rem_shift: u32 = ((entry >> TBM_INLINE_REM_SHIFT) & 0xF) as u32;
            let net16: u16 = ((entry >> TBM_INLINE_NET_SHIFT) & 0xFFFF) as u16;
            let mask: u16 = (!0u16) << rem_shift;
            let mut q: usize = 0;
            while q < 8 {
                let q_bits: u16 = (q as u16) << 13;
                let slot_val: u32 = if (q_bits & (mask & 0xE000)) != (net16 & 0xE000) {
                    fb
                } else if (mask & 0x1FFF) == 0 {
                    val
                } else {
                    Self::alloc_dir_v4_19_ext(dir_v4_19_ext, free_dir_v4_19_ext, entry)
                };
                Self::write_dir_v4_19_slot(dir_v4_19, free_dir_v4_19_ext, base19 + q, slot_val);
                q += 1;
            }
            return;
        }
        if (entry & TBM_DIR_TAG_MASK) != TBM_DIR_LEAF_TAG {
            let mut q: usize = 0;
            while q < 8 {
                let ext_handle: u32 =
                    Self::alloc_dir_v4_19_ext(dir_v4_19_ext, free_dir_v4_19_ext, entry);
                Self::write_dir_v4_19_slot(dir_v4_19, free_dir_v4_19_ext, base19 + q, ext_handle);
                q += 1;
            }
            return;
        }
        let leaf: &TbmLeafV4 = &leaves_v4[(entry & TBM_DIR_PAYLOAD_MASK) as usize];
        let leaf_fb: u32 = ((entry >> TBM_V4_LEAF_FB_SHIFT) & TBM_INLINE_VAL_MASK) as u32;
        let mut q: usize = 0;
        while q < 8 {
            let q_bits: u16 = (q as u16) << 13;
            let mut q_fb: u32 = leaf_fb;
            let mut deeper_cnt: u32 = 0;
            let mut d_net: u16 = 0;
            let mut d_mask: u16 = 0;
            let mut d_val: u32 = 0;
            let mut j: usize = TBM_LEAF_MAX_ROUTES;
            while j > 0 {
                j -= 1;
                let raw_v: u32 = leaf.vals[j];
                if raw_v == 0 {
                    continue;
                }
                let val: u32 = {
                    #[cfg(target_arch = "aarch64")]
                    {
                        raw_v & TBM_LEAF_VAL_MASK
                    }
                    #[cfg(not(target_arch = "aarch64"))]
                    {
                        raw_v
                    }
                };
                let net: u16 = leaf.nets[j];
                let mask: u16 = leaf.masks[j];
                if (q_bits & (mask & 0xE000)) != (net & 0xE000) {
                    continue;
                }
                if (mask & 0x1FFF) == 0 {
                    q_fb = val;
                } else {
                    deeper_cnt += 1;
                    d_net = net;
                    d_mask = mask;
                    d_val = val;
                }
            }
            let slot_val: u32 = if deeper_cnt == 0 {
                q_fb
            } else if deeper_cnt == 1 {
                let rem_shift: u32 = d_mask.trailing_zeros();
                let inline_e: u64 = (q_fb as u64)
                    | ((d_val as u64) << TBM_INLINE_VAL_SHIFT)
                    | ((d_net as u64) << TBM_INLINE_NET_SHIFT)
                    | ((rem_shift as u64) << TBM_INLINE_REM_SHIFT);
                Self::alloc_dir_v4_19_ext(dir_v4_19_ext, free_dir_v4_19_ext, inline_e)
            } else {
                Self::alloc_dir_v4_19_ext(dir_v4_19_ext, free_dir_v4_19_ext, entry)
            };
            Self::write_dir_v4_19_slot(dir_v4_19, free_dir_v4_19_ext, base19 + q, slot_val);
            q += 1;
        }
    }

    /// Lazily materializes the 2 MiB 32-bit `dir_v4_19` table and its compact `dir_v4_19_ext` overflow table from `dir`.
    #[cold]
    #[inline(never)]
    fn materialize_dir_v4_19(&mut self) {
        let Self {
            dir,
            dir_v4_19,
            dir_v4_19_ext,
            free_dir_v4_19_ext,
            leaves_v4,
            ..
        } = self;
        dir_v4_19.resize(TBM_V4_DIR19_ENTRIES, 0);
        dir_v4_19_ext.clear();
        dir_v4_19_ext.push(0);
        let mut s: usize = 0;
        while s < dir.len() {
            Self::sync_dir_v4_19_slot(
                dir_v4_19,
                dir_v4_19_ext,
                free_dir_v4_19_ext,
                leaves_v4,
                s,
                dir[s],
            );
            s += 1;
        }
    }

    /// Allocates a fresh or recycled 256-entry IPv6 L4 `/48` direct sub-table in `self.dir_l48`.
    ///
    /// # Returns
    ///
    /// - `u32` - Zero-based L4 `/48` table slot index (`offset = idx * TBM_V6_L48_ENTRIES`).
    fn alloc_l48(&mut self) -> u32 {
        let Self {
            dir_l48, free_l48, ..
        } = self;
        if let Some(reused) = free_l48.pop() {
            let base: usize = (reused as usize) * TBM_V6_L48_ENTRIES;
            dir_l48[base..base + TBM_V6_L48_ENTRIES].fill(0);
            return reused;
        }
        let idx: u32 = (dir_l48.len() / TBM_V6_L48_ENTRIES) as u32;
        dir_l48.resize(dir_l48.len() + TBM_V6_L48_ENTRIES, 0);
        idx
    }

    /// Frees a 256-entry IPv6 L4 `/48` sub-table at `tbl_idx`, reclaiming all compact side-leaves inside it.
    ///
    /// # Arguments
    ///
    /// - `u32` - Zero-based L4 `/48` table slot index in `self.dir_l48`.
    fn free_l48_table(&mut self, tbl_idx: u32) {
        let Self {
            dir_l48,
            free_l48,
            free_leaves,
            ..
        } = self;
        let base: usize = (tbl_idx as usize) * TBM_V6_L48_ENTRIES;
        let mut slot: usize = 0;
        while slot < TBM_V6_L48_ENTRIES {
            let entry: u64 = dir_l48[base + slot];
            if (entry & TBM_DIR_TAG_MASK) == TBM_DIR_LEAF_TAG {
                free_leaves.push((entry & TBM_DIR_PAYLOAD_MASK) as u32);
            }
            dir_l48[base + slot] = 0;
            slot += 1;
        }
        free_l48.push(tbl_idx);
    }

    /// Recycles any [`TbmLeaf`] or IPv6 L4 `/48` table owned by a replaced depth-32 entry.
    ///
    /// # Arguments
    ///
    /// - `u64` - Previous tagged 64-bit depth-32 directory entry being overwritten.
    #[inline(always)]
    fn reclaim_l32_entry(&mut self, prev: u64) {
        let tag: u64 = prev & TBM_DIR_TAG_MASK;
        if tag == TBM_DIR_LEAF_TAG {
            let Self { free_leaves, .. } = self;
            free_leaves.push((prev & TBM_DIR_PAYLOAD_MASK) as u32);
        } else if tag == TBM_DIR_L32_TAG {
            if (prev & TBM_DIR_L32_FLAT_FLAG) != 0 {
                self.free_l48_flat_table((prev & TBM_DIR_PAYLOAD_MASK) as u32);
            } else {
                self.free_l48_table((prev & TBM_DIR_L32_L3_MASK) as u32);
            }
        }
    }

    /// Recursively fills slots of a 256-entry IPv6 L4 `/48` sub-table in `self.dir_l48` from `depth` (`40` or `44`) to `48`.
    ///
    /// # Arguments
    ///
    /// - `Option<u32>` - Current Tree-Bitmap node index at `depth`.
    /// - `u8` - Current prefix bit depth (`40, 44, or 48`).
    /// - `usize` - Base offset into `self.dir_l48` (`l48_idx * TBM_V6_L48_ENTRIES`).
    /// - `usize` - Accumulated sub-prefix offset within `0..256`.
    /// - `u32` - Best inherited route `val_id + 1` from ancestor nodes.
    fn fill_l48_subtable(
        &mut self,
        node_opt: Option<u32>,
        depth: u8,
        l48_base: usize,
        sub_prefix: usize,
        best_plus_one: u32,
    ) {
        if depth == TBM_V6_L48_DEPTH {
            let packed: u64 = self.pack_dir_entry(
                best_plus_one,
                node_opt,
                TBM_LEAF_MAX_EXTRA_BITS,
                TBM_V6_L48_DEPTH,
            );
            let Self { dir_l48, .. } = self;
            dir_l48[l48_base + sub_prefix] = packed;
            return;
        }
        let Some(node_idx) = node_opt else {
            let rem_bits: u8 = TBM_V6_L48_DEPTH - depth;
            let count: usize = 1usize << rem_bits;
            let start: usize = l48_base + (sub_prefix << rem_bits);
            let Self { dir_l48, .. } = self;
            dir_l48[start..start + count].fill(Self::encode_direct_leaf(best_plus_one));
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
            self.fill_l48_subtable(
                next_child,
                depth + TBM_STRIDE_BITS,
                l48_base,
                (sub_prefix << TBM_STRIDE_BITS) | nibble,
                next_best,
            );
            nibble += 1;
        }
    }

    /// Packs a depth-32 IPv6 directory slot, promoting single-`/40` multi-route subtrees to a 256-entry L4 `/48` direct stride (`dir_l48`).
    ///
    /// # Arguments
    ///
    /// - `u32` - Best covering route `val_id + 1` from strictly shorter prefixes.
    /// - `Option<u32>` - Optional Tree-Bitmap node index at depth 32.
    ///
    /// # Returns
    ///
    /// - `u64` - Tagged 64-bit depth-32 entry (`inline`, `dir_l48` jump, `TbmLeaf`, or `TbmNode`).
    fn pack_v6_l32_entry(&mut self, best_plus_one: u32, node_opt: Option<u32>) -> u64 {
        if let Some(node_idx) = node_opt {
            let (jump, promote_flat_l48): (Option<(u8, u32, u32)>, bool) = {
                let Self { nodes, pool, .. } = self;
                let pool_ptr: *const u32 = pool.as_ptr();
                let multi_route: bool =
                    Self::find_compact_routes(nodes, pool_ptr, node_idx, TBM_LEAF_MAX_EXTRA_BITS)
                        .is_none_or(|(_, cnt): CompactRoutes| cnt > 1)
                        && Self::find_single_deep_v6_route(
                            nodes,
                            pool_ptr,
                            node_idx,
                            TBM_V6_L3_DEPTH,
                        )
                        .is_none();
                if multi_route {
                    let single_jump: Option<(u8, u32, u32)> =
                        Self::find_single_byte2_jump(nodes, pool_ptr, node_idx, best_plus_one);
                    let flat_ok: bool = single_jump.is_none()
                        && nodes[node_idx as usize].child_bitmap.count_ones()
                            >= TBM_V6_L48_FLAT_MIN_CHILDREN;
                    (single_jump, flat_ok)
                } else {
                    (None, false)
                }
            };
            if let Some((byte4, node40_idx, fb_best)) = jump {
                let l48_idx: u32 = self.alloc_l48();
                self.fill_l48_subtable(
                    Some(node40_idx),
                    40,
                    (l48_idx as usize) * TBM_V6_L48_ENTRIES,
                    0,
                    fb_best,
                );
                return TBM_DIR_L32_TAG
                    | (u64::from(byte4) << TBM_DIR_L32_BYTE2_SHIFT)
                    | (u64::from(fb_best) << TBM_DIR_L32_FB_SHIFT)
                    | u64::from(l48_idx);
            }
            if promote_flat_l48 {
                let l48_flat_idx: u32 = self.alloc_l48_flat();
                self.fill_l48_flat_subtable(
                    Some(node_idx),
                    TBM_V6_L3_DEPTH,
                    (l48_flat_idx as usize) * TBM_V6_L32_ENTRIES,
                    0,
                    best_plus_one,
                );
                return TBM_DIR_L32_FLAT_TAG | u64::from(l48_flat_idx);
            }
        }
        self.pack_dir_entry(
            best_plus_one,
            node_opt,
            TBM_LEAF_MAX_EXTRA_BITS,
            TBM_V6_L3_DEPTH,
        )
    }

    /// Reclaims any sub-table (`L2`, flat `L32`, compressed `L3`, or `TbmLeaf`) owned by a replaced root `dir` entry.
    ///
    /// # Arguments
    ///
    /// - `u64` - Previous tagged 64-bit root directory entry.
    /// - `bool` - Whether this trie stores IPv6 prefixes (enabling nested L3 reclamation).
    fn reclaim_root_entry(&mut self, prev: u64, is_v6: bool) {
        let tag: u64 = prev & TBM_DIR_TAG_MASK;
        if tag == TBM_DIR_LEAF_TAG {
            if is_v6 {
                let Self { free_leaves, .. } = self;
                free_leaves.push((prev & TBM_DIR_PAYLOAD_MASK) as u32);
            } else {
                let Self { free_leaves_v4, .. } = self;
                free_leaves_v4.push((prev & TBM_DIR_PAYLOAD_MASK) as u32);
            }
        } else if tag == TBM_DIR_EXT_FLAG {
            self.free_subtable((prev & TBM_DIR_PAYLOAD_MASK) as u32, is_v6);
        } else if tag == TBM_DIR_L32_TAG {
            if (prev & TBM_DIR_L32_FLAT_FLAG) != 0 {
                self.free_l32_table((prev & TBM_DIR_PAYLOAD_MASK) as u32);
            } else {
                self.free_subtable((prev & TBM_DIR_L32_L3_MASK) as u32, false);
            }
        }
    }

    /// Counts how many nested L3 `/32` sub-tables are referenced inside an IPv6 L2 `/24` table.
    ///
    /// # Arguments
    ///
    /// - `&[u64]` - Backing `dir_l2` slice.
    /// - `u32` - Zero-based L2 table slot index.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of L3 sub-table slots inside `l2_idx`.
    fn count_l3_children(dir_l2: &[u64], l2_idx: u32) -> usize {
        let base: usize = (l2_idx as usize) * TBM_V6_L2_ENTRIES;
        let mut count: usize = 0;
        let mut slot: usize = 0;
        while slot < TBM_V6_L2_ENTRIES {
            let entry: u64 = dir_l2[base + slot];
            if (entry & TBM_DIR_TAG_MASK) == TBM_DIR_EXT_FLAG {
                count += 1;
            }
            slot += 1;
        }
        count
    }

    /// Detects whether an IPv6 depth-16 node funnels all deeper routes through a single `/24` (`byte2`).
    ///
    /// # Arguments
    ///
    /// - `&[TbmNode]` - Tree-Bitmap node arena.
    /// - `*const u32` - Base pointer to the slab pool.
    /// - `u32` - Depth-16 Tree-Bitmap node index.
    /// - `u32` - Inherited fallback route handle from strictly shorter prefixes.
    ///
    /// # Returns
    ///
    /// - `Option<(u8, u32, u32)>` - `(byte2, depth24_node_idx, effective_fallback)` when eligible for a compressed `/16 -> /32` jump.
    fn find_single_byte2_jump(
        nodes: &[TbmNode],
        pool_ptr: *const u32,
        node16_idx: u32,
        mut fallback_best: u32,
    ) -> Option<(u8, u32, u32)> {
        let node16: &TbmNode = &nodes[node16_idx as usize];
        if (node16.internal_bitmap & 1) != 0 {
            fallback_best = unsafe { node16.val_at(pool_ptr, 0) } + 1;
        }
        if node16.internal_bitmap > 1 || node16.child_bitmap.count_ones() != 1 {
            return None;
        }
        let n0: u32 = node16.child_bitmap.trailing_zeros();
        let node20_idx: u32 = unsafe { node16.child_at(pool_ptr, 0) };
        let node20: &TbmNode = &nodes[node20_idx as usize];
        if node20.internal_bitmap != 0 || node20.child_bitmap.count_ones() != 1 {
            return None;
        }
        let n1: u32 = node20.child_bitmap.trailing_zeros();
        let node24_idx: u32 = unsafe { node20.child_at(pool_ptr, 0) };
        Some((((n0 << 4) | n1) as u8, node24_idx, fallback_best))
    }

    /// Recursively fills slots of a flat 65536-entry IPv6 `/32` table in `self.dir_l32` from `depth` to `32`.
    ///
    /// # Arguments
    ///
    /// - `Option<u32>` - Current Tree-Bitmap node index at `depth`.
    /// - `u8` - Current prefix bit depth (`16, 20, 24, 28, or 32`).
    /// - `usize` - Base offset into `self.dir_l32` (`l32_idx * TBM_V6_L32_ENTRIES`).
    /// - `usize` - Accumulated sub-prefix offset within `0..65536`.
    /// - `u32` - Best inherited route `val_id + 1` from ancestor nodes.
    fn fill_l32_subtable(
        &mut self,
        node_opt: Option<u32>,
        depth: u8,
        l32_base: usize,
        sub_prefix: usize,
        best_plus_one: u32,
    ) {
        if depth == TBM_V6_L3_DEPTH {
            let prev: u32 = {
                let Self { dir_l32, .. } = self;
                dir_l32[l32_base + sub_prefix]
            };
            self.reclaim_l32_u32_entry(prev);
            let packed: u32 = self.pack_v6_l32_entry_u32(best_plus_one, node_opt);
            let Self { dir_l32, .. } = self;
            dir_l32[l32_base + sub_prefix] = packed;
            return;
        }
        let Some(node_idx) = node_opt else {
            let rem_bits: u8 = TBM_V6_L3_DEPTH - depth;
            let count: usize = 1usize << rem_bits;
            let start: usize = l32_base + (sub_prefix << rem_bits);
            let Self { dir_l32, .. } = self;
            dir_l32[start..start + count].fill(best_plus_one);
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
            self.fill_l32_subtable(
                next_child,
                depth + TBM_STRIDE_BITS,
                l32_base,
                (sub_prefix << TBM_STRIDE_BITS) | nibble,
                next_best,
            );
            nibble += 1;
        }
    }

    /// Allocates a fresh or recycled 32-byte IPv4 compact side-leaf slot in `self.leaves_v4`.
    ///
    /// # Arguments
    ///
    /// - `TbmLeafV4` - Populated 4-route IPv4 side-leaf.
    ///
    /// # Returns
    ///
    /// - `u32` - Zero-based slot index in `self.leaves_v4`.
    fn alloc_leaf_v4(&mut self, leaf: TbmLeafV4) -> u32 {
        let Self {
            leaves_v4,
            free_leaves_v4,
            ..
        } = self;
        if let Some(reused) = free_leaves_v4.pop() {
            leaves_v4[reused as usize] = leaf;
            return reused;
        }
        let idx: u32 = leaves_v4.len() as u32;
        leaves_v4.push(leaf);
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

    /// Updates a single `dir_v4_hot` slot while keeping `dir_v4_hot_ext_count` exact.
    ///
    /// # Arguments
    ///
    /// - `&mut [u16]` - Backing `dir_v4_hot` slice.
    /// - `&mut u32` - Running count of slots marked `TBM_V4_HOT_EXT_FLAG`.
    /// - `usize` - Slot index in `0..65536`.
    /// - `u16` - Replacement hot tag value.
    #[inline(always)]
    fn write_v4_hot_slot(dir_v4_hot: &mut [u16], ext_count: &mut u32, idx: usize, val: u16) {
        let prev_ext: u32 = u32::from((dir_v4_hot[idx] & TBM_V4_HOT_EXT_FLAG) != 0);
        let next_ext: u32 = u32::from((val & TBM_V4_HOT_EXT_FLAG) != 0);
        dir_v4_hot[idx] = val;
        *ext_count = (*ext_count + next_ext) - prev_ext;
    }

    /// Fills a contiguous range of `dir_v4_hot` slots while keeping `dir_v4_hot_ext_count` exact.
    ///
    /// # Arguments
    ///
    /// - `&mut [u16]` - Backing `dir_v4_hot` slice.
    /// - `&mut u32` - Running count of slots marked `TBM_V4_HOT_EXT_FLAG`.
    /// - `usize` - Inclusive start slot index.
    /// - `usize` - Number of slots to overwrite.
    /// - `u16` - Replacement hot tag value.
    #[inline(always)]
    fn fill_v4_hot_range(
        dir_v4_hot: &mut [u16],
        ext_count: &mut u32,
        start: usize,
        count: usize,
        val: u16,
    ) {
        let mut prev_ext: u32 = 0;
        let mut k: usize = 0;
        while k < count {
            prev_ext += u32::from((dir_v4_hot[start + k] & TBM_V4_HOT_EXT_FLAG) != 0);
            dir_v4_hot[start + k] = val;
            k += 1;
        }
        let next_ext: u32 = u32::from((val & TBM_V4_HOT_EXT_FLAG) != 0) * (count as u32);
        *ext_count = (*ext_count + next_ext) - prev_ext;
    }

    /// Encodes a flat `/32` table index as `l32_idx + 1` (`1..=65535`) for `dir_v6_hot`, or `0` on overflow.
    ///
    /// # Arguments
    ///
    /// - `u32` - Allocated flat `/32` table index into `dir_l32`.
    ///
    /// # Returns
    ///
    /// - `u16` - 16-bit hot tag (`l32_idx + 1`, or `0`).
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn encode_v6_hot_l32(l32_idx: u32) -> u16 {
        u16::try_from(l32_idx.wrapping_add(1)).unwrap_or(0)
    }

    /// Detects whether an IPv6 subtree below `start_depth` holds exactly one deeper route of any length up to `/128`.
    ///
    /// # Arguments
    ///
    /// - `&[TbmNode]` - Tree-Bitmap node arena.
    /// - `*const u32` - Base pointer to the slab pool.
    /// - `u32` - Starting node index at `start_depth`.
    /// - `u8` - Bit depth of `node_idx` (`16, 24, 32, or 48`).
    ///
    /// # Returns
    ///
    /// - `Option<Full128Route>` - `(net_hi, mask_hi, net_lo, mask_lo, val_plus_one)` when exactly one deeper route exists.
    fn find_single_deep_v6_route(
        nodes: &[TbmNode],
        pool_ptr: *const u32,
        node_idx: u32,
        start_depth: u8,
    ) -> Option<Full128Route> {
        let mut cur_idx: u32 = node_idx;
        let mut extra_depth: u8 = 0;
        let mut cur_bits: u128 = 0;
        loop {
            let node: &TbmNode = &nodes[cur_idx as usize];
            let rem_int: u16 = if extra_depth == 0 {
                node.internal_bitmap & !1u16
            } else {
                node.internal_bitmap
            };
            if rem_int != 0 {
                if rem_int.count_ones() != 1 || node.child_bitmap != 0 {
                    return None;
                }
                let bit_pos: u32 = rem_int.trailing_zeros();
                let sub_len: u32 = 31 - (bit_pos + 1).leading_zeros();
                let sub_val: u32 = bit_pos - ((1u32 << sub_len) - 1);
                let total_extra: u8 = extra_depth + (sub_len as u8);
                let total_depth: u8 = start_depth + total_extra;
                let full_rel: u128 = (cur_bits << sub_len) | u128::from(sub_val);
                let shift: u32 = u32::from(TBM_V6_MAX_BITS - total_depth);
                let net128: u128 = full_rel << shift;
                let mask128: u128 = ((1u128 << total_extra) - 1) << shift;
                let rank: usize =
                    (node.internal_bitmap & ((1u16 << bit_pos) - 1)).count_ones() as usize;
                let val_id: u32 = unsafe { node.val_at(pool_ptr, rank) };
                return Some((
                    (net128 >> 64) as u64,
                    (mask128 >> 64) as u64,
                    net128 as u64,
                    mask128 as u64,
                    val_id + 1,
                ));
            }
            if node.child_bitmap.count_ones() != 1 {
                return None;
            }
            let nibble: u32 = node.child_bitmap.trailing_zeros();
            cur_bits = (cur_bits << TBM_STRIDE_BITS) | u128::from(nibble);
            extra_depth += TBM_STRIDE_BITS;
            cur_idx = unsafe { node.child_at(pool_ptr, 0) };
        }
    }

    /// Encodes a 16-bit hot tag for an IPv4 direct-leaf handle (`< 0x8000`) or returns `TBM_V4_HOT_EXT_FLAG` when out of range.
    ///
    /// # Arguments
    ///
    /// - `u32` - Direct-leaf route handle (`val_id + 1`, or `0`).
    ///
    /// # Returns
    ///
    /// - `u16` - 16-bit hot tag for `dir_v4_hot`.
    #[inline(always)]
    const fn encode_v4_hot_direct(best_plus_one: u32) -> u16 {
        if best_plus_one < (TBM_V4_HOT_EXT_FLAG as u32) {
            best_plus_one as u16
        } else {
            TBM_V4_HOT_EXT_FLAG
        }
    }

    /// Packs a unified 64-bit IPv4 DIR-16 root entry and its 16-bit hot prefix tag, storing 2..=4 deeper routes in a 32-byte [`TbmLeafV4`] with fallback in bits `52..32`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Best covering route `val_id + 1` from prefixes strictly shorter than depth 16.
    /// - `Option<u32>` - Optional Tree-Bitmap node arena index at depth 16.
    ///
    /// # Returns
    ///
    /// - `(u64, u16)` - Compact 64-bit tagged IPv4 root entry paired with its 16-bit hot table tag.
    #[inline(always)]
    fn pack_v4_dir_entry(&mut self, mut best_plus_one: u32, node_opt: Option<u32>) -> (u64, u16) {
        let Some(node_idx) = node_opt else {
            return (
                Self::encode_direct_leaf(best_plus_one),
                Self::encode_v4_hot_direct(best_plus_one),
            );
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
                return (
                    Self::encode_direct_leaf(best_plus_one),
                    Self::encode_v4_hot_direct(best_plus_one),
                );
            }
            Self::find_compact_routes(nodes, pool_ptr, node_idx, TBM_INLINE_MAX_EXTRA_BITS)
        };
        if let Some((routes, cnt)) = compact_res {
            if cnt == 1 {
                let (extra_len, net32, _, val_plus_one): (u8, u32, u32, u32) = routes[0];
                let net_sub16: u16 = (net32 >> 16) as u16;
                let rem_shift: u64 = u64::from(16u8 - extra_len);
                let packed: u64 = (best_plus_one as u64)
                    | ((val_plus_one as u64) << TBM_INLINE_VAL_SHIFT)
                    | (u64::from(net_sub16) << TBM_INLINE_NET_SHIFT)
                    | (rem_shift << TBM_INLINE_REM_SHIFT);
                return (packed, TBM_V4_HOT_EXT_FLAG);
            }
            let mut nets: [u16; 4] = [1; 4];
            let mut masks: [u16; 4] = [0; 4];
            let mut vals: [u32; 4] = [0; 4];
            let mut k: usize = 0;
            while k < cnt {
                nets[k] = (routes[k].1 >> 16) as u16;
                masks[k] = (routes[k].2 >> 16) as u16;
                #[cfg(target_arch = "aarch64")]
                {
                    vals[k] = routes[k].3 | TBM_LEAF_PRIO_TAGS[k];
                }
                #[cfg(not(target_arch = "aarch64"))]
                {
                    vals[k] = routes[k].3;
                }
                k += 1;
            }
            let leaf_idx: u32 = self.alloc_leaf_v4(TbmLeafV4 { nets, masks, vals });
            return (
                TBM_DIR_LEAF_TAG
                    | (u64::from(best_plus_one) << TBM_V4_LEAF_FB_SHIFT)
                    | u64::from(leaf_idx),
                TBM_V4_HOT_EXT_FLAG,
            );
        }
        let Self { nodes, .. } = self;
        nodes[node_idx as usize].dir_best = best_plus_one;
        (TBM_DIR_NODE_TAG | u64::from(node_idx), TBM_V4_HOT_EXT_FLAG)
    }

    /// Packs a unified 64-bit direct entry from `best_plus_one` and an optional node at `start_depth`.
    ///
    /// Compresses single-route subtrees up to `+16` bits deeper inline inside the 64-bit word (zero extra loads),
    /// compresses 1-route (`17..=32` bits) or 2..=4-route (`<= 32` bits) subtrees into a single 64-byte [`TbmLeaf`],
    /// compresses single deep IPv6 routes (`33..=112` extra bits) into a full-128-bit [`TbmLeaf`] (`TBM_V6_LEAF_FULL128_FLAG`),
    /// records `best_plus_one` in `TbmNode::dir_best` for larger subtrees (`TBM_DIR_NODE_TAG | node_idx`),
    /// or returns the unified direct leaf encoding for `best_plus_one`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Best covering route `val_id + 1` from prefixes strictly shorter than `start_depth`.
    /// - `Option<u32>` - Optional Tree-Bitmap node arena index at `depth == start_depth`.
    /// - `u8` - Maximum extra prefix bits compressible below `start_depth` (`min(32, max_bits - start_depth)`).
    /// - `u8` - Directory slot prefix depth for IPv6 full-128-bit single-route compression (`0` for IPv4).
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
        v6_start_depth: u8,
    ) -> u64 {
        let Some(node_idx) = node_opt else {
            return Self::encode_direct_leaf(best_plus_one);
        };
        let (compact_res, deep_v6_res): (Option<CompactRoutes>, Option<Full128Route>) = {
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
            let compact: Option<CompactRoutes> =
                Self::find_compact_routes(nodes, pool_ptr, node_idx, max_extra_bits);
            let deep_v6: Option<Full128Route> = if compact.is_none() && v6_start_depth != 0 {
                Self::find_single_deep_v6_route(nodes, pool_ptr, node_idx, v6_start_depth)
            } else {
                None
            };
            (compact, deep_v6)
        };
        if let Some((routes, cnt)) = compact_res {
            if cnt == 1 {
                let (extra_len, net32, _, val_plus_one): (u8, u32, u32, u32) = routes[0];
                let net_sub16: u16 = (net32 >> 16) as u16;
                if extra_len <= TBM_INLINE_MAX_EXTRA_BITS {
                    let rem_shift: u64 = u64::from(16u8 - extra_len);
                    return (best_plus_one as u64)
                        | ((val_plus_one as u64) << TBM_INLINE_VAL_SHIFT)
                        | (u64::from(net_sub16) << TBM_INLINE_NET_SHIFT)
                        | (rem_shift << TBM_INLINE_REM_SHIFT);
                }
                if (net32 & 0xFFFF) == 0 {
                    let rem_shift: u64 = u64::from(32u8 - extra_len);
                    return (best_plus_one as u64)
                        | ((val_plus_one as u64) << TBM_INLINE_VAL_SHIFT)
                        | (u64::from(net_sub16) << TBM_INLINE_NET_SHIFT)
                        | (rem_shift << TBM_INLINE_REM_SHIFT)
                        | TBM_INLINE_WIDE32_FLAG;
                }
            }
            let mut nets: [u32; 4] = [1; 4];
            let mut masks: [u32; 4] = [0; 4];
            let mut vals: [u32; 4] = [0; 4];
            let mut k: usize = 0;
            while k < cnt {
                nets[k] = routes[k].1;
                masks[k] = routes[k].2;
                #[cfg(target_arch = "aarch64")]
                {
                    vals[k] = routes[k].3 | TBM_LEAF_PRIO_TAGS[k];
                }
                #[cfg(not(target_arch = "aarch64"))]
                {
                    vals[k] = routes[k].3;
                }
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
        if let Some((net_hi, mask_hi, net_lo, mask_lo, val_plus_one)) = deep_v6_res {
            let leaf_idx: u32 = self.alloc_leaf(TbmLeaf {
                nets: [
                    net_hi as u32,
                    (net_hi >> 32) as u32,
                    net_lo as u32,
                    (net_lo >> 32) as u32,
                ],
                masks: [
                    mask_hi as u32,
                    (mask_hi >> 32) as u32,
                    mask_lo as u32,
                    (mask_lo >> 32) as u32,
                ],
                vals: [val_plus_one, 0, 0, 0],
                fallback: best_plus_one,
            });
            return (TBM_DIR_LEAF_TAG | u64::from(leaf_idx)) | TBM_V6_LEAF_FULL128_FLAG;
        }
        let Self { nodes, .. } = self;
        nodes[node_idx as usize].dir_best = best_plus_one;
        TBM_DIR_NODE_TAG | u64::from(node_idx)
    }

    /// Frees a 256-entry direct sub-table at `tbl_idx`, reclaiming any nested IPv6 L3/L4 sub-tables and compact side-leaves.
    ///
    /// # Arguments
    ///
    /// - `u32` - Zero-based table slot index in `self.dir_l2`.
    /// - `bool` - When `true`, also reclaims child L3 sub-tables.
    fn free_subtable(&mut self, tbl_idx: u32, reclaim_children: bool) {
        let base: usize = (tbl_idx as usize) * TBM_V6_L2_ENTRIES;
        let mut slot: usize = 0;
        while slot < TBM_V6_L2_ENTRIES {
            let entry: u64 = {
                let Self { dir_l2, .. } = self;
                let e: u64 = dir_l2[base + slot];
                dir_l2[base + slot] = 0;
                e
            };
            let tag: u64 = entry & TBM_DIR_TAG_MASK;
            if tag == TBM_DIR_LEAF_TAG || tag == TBM_DIR_L32_TAG {
                self.reclaim_l32_entry(entry);
            } else if reclaim_children && tag == TBM_DIR_EXT_FLAG {
                let child_idx: u32 = (entry & TBM_DIR_PAYLOAD_MASK) as u32;
                let c_base: usize = (child_idx as usize) * TBM_V6_L2_ENTRIES;
                let mut c_slot: usize = 0;
                while c_slot < TBM_V6_L2_ENTRIES {
                    let c_entry: u64 = {
                        let Self { dir_l2, .. } = self;
                        let ce: u64 = dir_l2[c_base + c_slot];
                        dir_l2[c_base + c_slot] = 0;
                        ce
                    };
                    self.reclaim_l32_entry(c_entry);
                    c_slot += 1;
                }
                let Self { free_l2, .. } = self;
                free_l2.push(child_idx);
            }
            slot += 1;
        }
        let Self { free_l2, .. } = self;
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
            self.reclaim_l32_entry(prev);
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
            let packed: u64 = if !allow_child_l3 && target_depth == TBM_V6_L3_DEPTH {
                self.pack_v6_l32_entry(best_plus_one, node_opt)
            } else {
                let v6_depth: u8 = if max_bits == TBM_V6_MAX_BITS {
                    target_depth
                } else {
                    0
                };
                self.pack_dir_entry(best_plus_one, node_opt, max_extra, v6_depth)
            };
            let Self { dir_l2, .. } = self;
            dir_l2[l2_base + sub_prefix] = packed;
            return;
        }
        let Some(node_idx) = node_opt else {
            let rem_bits: u8 = target_depth - depth;
            let count: usize = 1usize << rem_bits;
            let start: usize = l2_base + (sub_prefix << rem_bits);
            let Self { dir_l2, .. } = self;
            let fill_val: u64 = Self::encode_direct_leaf(best_plus_one);
            dir_l2[start..start + count].fill(fill_val);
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
            let prev_tag: u64 = prev & TBM_DIR_TAG_MASK;
            let had_l2: bool = prev_tag == TBM_DIR_EXT_FLAG;
            let had_flat_l32: bool =
                prev_tag == TBM_DIR_L32_TAG && (prev & TBM_DIR_L32_FLAT_FLAG) != 0;
            let want_l2: bool = {
                let Self { nodes, pool, .. } = self;
                node_opt.is_some_and(|idx: u32| {
                    nodes[idx as usize].child_bitmap.count_ones() >= min_children
                        && Self::find_compact_routes(nodes, pool.as_ptr(), idx, max_extra).is_none()
                })
            };
            if want_l2 {
                if is_v6 && had_flat_l32 {
                    let l32_idx: u32 = (prev & TBM_DIR_PAYLOAD_MASK) as u32;
                    self.fill_l32_subtable(
                        node_opt,
                        dir_bits,
                        (l32_idx as usize) * TBM_V6_L32_ENTRIES,
                        0,
                        best_plus_one,
                    );
                    return;
                }
                if !had_l2 {
                    self.reclaim_root_entry(prev, is_v6);
                }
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
                    let Self {
                        dir,
                        dir_v4_19,
                        dir_v4_19_ext,
                        free_dir_v4_19_ext,
                        dir_v4_hot,
                        dir_v6_hot,
                        dir_v4_hot_ext_count,
                        leaves_v4,
                        ..
                    } = self;
                    let l2_entry: u64 = TBM_DIR_EXT_FLAG | u64::from(l2_idx);
                    dir[slot_prefix] = l2_entry;
                    if is_v6 {
                        dir_v6_hot[slot_prefix] = 0;
                    } else {
                        Self::write_v4_hot_slot(
                            dir_v4_hot,
                            dir_v4_hot_ext_count,
                            slot_prefix,
                            TBM_V4_HOT_EXT_FLAG,
                        );
                        if !dir_v4_19.is_empty() {
                            Self::sync_dir_v4_19_slot(
                                dir_v4_19,
                                dir_v4_19_ext,
                                free_dir_v4_19_ext,
                                leaves_v4,
                                slot_prefix,
                                l2_entry,
                            );
                        }
                    }
                }
                self.fill_subtable(
                    node_opt,
                    (dir_bits, TBM_V6_L2_DEPTH),
                    (is_v6, max_bits),
                    (l2_idx as usize) * TBM_V6_L2_ENTRIES,
                    0,
                    best_plus_one,
                );
                if is_v6 && {
                    let Self { dir_l2, .. } = self;
                    Self::count_l3_children(dir_l2, l2_idx) >= TBM_V6_L32_PROMOTE_L3_COUNT
                } {
                    self.free_subtable(l2_idx, true);
                    let l32_idx: u32 = self.alloc_l32();
                    {
                        let Self {
                            dir, dir_v6_hot, ..
                        } = self;
                        let flat_tag: u64 = TBM_DIR_L32_TAG | TBM_DIR_L32_FLAT_FLAG;
                        dir[slot_prefix] = flat_tag | u64::from(l32_idx);
                        dir_v6_hot[slot_prefix] = Self::encode_v6_hot_l32(l32_idx);
                    }
                    self.fill_l32_subtable(
                        node_opt,
                        dir_bits,
                        (l32_idx as usize) * TBM_V6_L32_ENTRIES,
                        0,
                        best_plus_one,
                    );
                }
                return;
            }
            if is_v6 {
                let single_jump: Option<(u8, u32, u32)> = {
                    let Self { nodes, pool, .. } = self;
                    node_opt.and_then(|idx: u32| {
                        let pool_ptr: *const u32 = pool.as_ptr();
                        if Self::find_compact_routes(nodes, pool_ptr, idx, max_extra).is_some()
                            || Self::find_single_deep_v6_route(nodes, pool_ptr, idx, dir_bits)
                                .is_some()
                        {
                            return None;
                        }
                        Self::find_single_byte2_jump(nodes, pool_ptr, idx, best_plus_one)
                    })
                };
                if let Some((byte2, node24_idx, fb_best)) = single_jump {
                    let had_jump: bool =
                        prev_tag == TBM_DIR_L32_TAG && (prev & TBM_DIR_L32_FLAT_FLAG) == 0;
                    if !had_jump {
                        self.reclaim_root_entry(prev, true);
                    }
                    let l3_idx: u32 = if had_jump {
                        (prev & TBM_DIR_L32_L3_MASK) as u32
                    } else {
                        let fresh: u32 = self.alloc_l2();
                        let base: usize = (fresh as usize) * TBM_V6_L2_ENTRIES;
                        let Self { dir_l2, .. } = self;
                        dir_l2[base..base + TBM_V6_L2_ENTRIES].fill(0);
                        fresh
                    };
                    {
                        let Self {
                            dir, dir_v6_hot, ..
                        } = self;
                        dir[slot_prefix] = TBM_DIR_L32_TAG
                            | (u64::from(byte2) << TBM_DIR_L32_BYTE2_SHIFT)
                            | (u64::from(fb_best) << TBM_DIR_L32_FB_SHIFT)
                            | u64::from(l3_idx);
                        dir_v6_hot[slot_prefix] = 0;
                    }
                    self.fill_subtable(
                        Some(node24_idx),
                        (TBM_V6_L2_DEPTH, TBM_V6_L3_DEPTH),
                        (false, max_bits),
                        (l3_idx as usize) * TBM_V6_L2_ENTRIES,
                        0,
                        fb_best,
                    );
                    return;
                }
            }
            self.reclaim_root_entry(prev, is_v6);
            if is_v6 {
                let packed: u64 = self.pack_dir_entry(best_plus_one, node_opt, max_extra, dir_bits);
                let Self {
                    dir, dir_v6_hot, ..
                } = self;
                dir[slot_prefix] = packed;
                dir_v6_hot[slot_prefix] = 0;
            } else {
                let (packed, hot_tag): (u64, u16) = self.pack_v4_dir_entry(best_plus_one, node_opt);
                let need_mat: bool = {
                    let Self {
                        dir,
                        dir_v4_19,
                        dir_v4_19_ext,
                        free_dir_v4_19_ext,
                        dir_v4_hot,
                        dir_v4_hot_ext_count,
                        leaves_v4,
                        ..
                    } = self;
                    dir[slot_prefix] = packed;
                    Self::write_v4_hot_slot(dir_v4_hot, dir_v4_hot_ext_count, slot_prefix, hot_tag);
                    if !dir_v4_19.is_empty() {
                        Self::sync_dir_v4_19_slot(
                            dir_v4_19,
                            dir_v4_19_ext,
                            free_dir_v4_19_ext,
                            leaves_v4,
                            slot_prefix,
                            packed,
                        );
                        false
                    } else {
                        leaves_v4.len() >= TBM_V4_DIR19_MIN_LEAVES
                    }
                };
                if need_mat {
                    self.materialize_dir_v4_19();
                }
            }
            return;
        }
        let Some(node_idx) = node_opt else {
            let rem_bits: u8 = dir_bits - depth;
            let count: usize = 1usize << rem_bits;
            let start: usize = slot_prefix << rem_bits;
            let fill_val: u64 = Self::encode_direct_leaf(best_plus_one);
            let is_v6: bool = max_bits == TBM_V6_MAX_BITS;
            let Self {
                dir,
                dir_v4_19,
                free_dir_v4_19_ext,
                dir_v4_hot,
                dir_v6_hot,
                dir_v4_hot_ext_count,
                ..
            } = self;
            dir[start..start + count].fill(fill_val);
            if is_v6 {
                dir_v6_hot[start..start + count].fill(0);
            } else {
                Self::fill_v4_hot_range(
                    dir_v4_hot,
                    dir_v4_hot_ext_count,
                    start,
                    count,
                    Self::encode_v4_hot_direct(best_plus_one),
                );
                if !dir_v4_19.is_empty() {
                    let mut idx19: usize = start << 3;
                    let end19: usize = (start + count) << 3;
                    while idx19 < end19 {
                        Self::write_dir_v4_19_slot(
                            dir_v4_19,
                            free_dir_v4_19_ext,
                            idx19,
                            best_plus_one,
                        );
                        idx19 += 1;
                    }
                }
            }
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

    /// Incrementally refreshes affected slots inside an existing flat `/48` table when updating a prefix `>= 36` under depth 32.
    ///
    /// # Arguments
    ///
    /// - `u64` - Existing depth-32 64-bit directory entry.
    /// - `Option<u32>` - Current Tree-Bitmap node index at depth 32.
    /// - `u128` - Canonical masked network address being updated.
    /// - `u8` - Updated prefix bit length.
    /// - `u32` - Best inherited route handle `val_id + 1` at depth 32.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if the flat `/48` table was retained and updated incrementally.
    fn try_refresh_l48_flat(
        &mut self,
        existing_l32: u64,
        mut cur_opt: Option<u32>,
        net: u128,
        prefix_len: u8,
        mut best: u32,
    ) -> bool {
        if prefix_len < TBM_V6_L3_DEPTH + TBM_STRIDE_BITS
            || (existing_l32 & TBM_DIR_L32_FLAT_MASK) != TBM_DIR_L32_FLAT_TAG
        {
            return false;
        }
        let keep_l48_flat: bool = {
            let Self { nodes, .. } = self;
            cur_opt.is_some_and(|idx: u32| {
                nodes[idx as usize].child_bitmap.count_ones() >= TBM_V6_L48_FLAT_MIN_CHILDREN
            })
        };
        if !keep_l48_flat {
            return false;
        }
        let l48_base: usize = ((existing_l32 & TBM_DIR_PAYLOAD_MASK) as usize) * TBM_V6_L32_ENTRIES;
        let l48_limit: u8 = prefix_len.min(TBM_V6_L48_DEPTH) & !(TBM_STRIDE_BITS - 1);
        let mut depth: u8 = TBM_V6_L3_DEPTH;
        let mut sub_prefix: usize = 0;
        while depth < l48_limit {
            let shift: u8 = TBM_V6_MAX_BITS - depth - TBM_STRIDE_BITS;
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
        self.fill_l48_flat_subtable(cur_opt, depth, l48_base, sub_prefix, best);
        true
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
            let existing_tag: u64 = existing & TBM_DIR_TAG_MASK;
            let max_extra_l1: u8 = (max_bits - dir_bits).min(TBM_LEAF_MAX_EXTRA_BITS);
            if is_v6 && existing_tag == TBM_DIR_L32_TAG {
                if (existing & TBM_DIR_L32_FLAT_FLAG) != 0 {
                    let keep_l32: bool = {
                        let Self { nodes, pool, .. } = self;
                        cur_opt.is_some_and(|idx: u32| {
                            nodes[idx as usize].child_bitmap.count_ones() >= min_children
                                && Self::find_compact_routes(
                                    nodes,
                                    pool.as_ptr(),
                                    idx,
                                    max_extra_l1,
                                )
                                .is_none()
                        })
                    };
                    if keep_l32 {
                        let l32_base: usize =
                            ((existing & TBM_DIR_PAYLOAD_MASK) as usize) * TBM_V6_L32_ENTRIES;
                        let l32_limit: u8 =
                            prefix_len.min(TBM_V6_L3_DEPTH) & !(TBM_STRIDE_BITS - 1);
                        let mut sub_prefix: usize = 0;
                        while depth < l32_limit {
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
                            sub_prefix = (sub_prefix << TBM_STRIDE_BITS) | nibble;
                            depth += TBM_STRIDE_BITS;
                        }
                        if depth == TBM_V6_L3_DEPTH {
                            let existing_slot: u32 = {
                                let Self { dir_l32, .. } = self;
                                dir_l32[l32_base + sub_prefix]
                            };
                            if (existing_slot as i32) < 0
                                && (existing_slot & TBM_L32_LEAF_FLAG) == 0
                            {
                                let ext_e: u64 = {
                                    let Self { dir_l32_ext, .. } = self;
                                    dir_l32_ext[(existing_slot & TBM_L32_PAYLOAD_MASK) as usize]
                                };
                                if self.try_refresh_l48_flat(ext_e, cur_opt, net, prefix_len, best)
                                {
                                    return;
                                }
                            }
                        }
                        self.fill_l32_subtable(cur_opt, depth, l32_base, sub_prefix, best);
                        return;
                    }
                } else if prefix_len >= TBM_V6_L2_DEPTH {
                    let keep_jump: Option<(u32, u32)> = {
                        let Self { nodes, pool, .. } = self;
                        cur_opt.and_then(|idx: u32| {
                            let pool_ptr: *const u32 = pool.as_ptr();
                            if Self::find_compact_routes(nodes, pool_ptr, idx, max_extra_l1)
                                .is_some()
                            {
                                return None;
                            }
                            let (_, node24_idx, fb_best): (u8, u32, u32) =
                                Self::find_single_byte2_jump(nodes, pool_ptr, idx, best)?;
                            Some((node24_idx, fb_best))
                        })
                    };
                    if let Some((node24_idx, fb_best)) = keep_jump {
                        let l3_base: usize =
                            ((existing & TBM_DIR_L32_L3_MASK) as usize) * TBM_V6_L2_ENTRIES;
                        let l3_limit: u8 = prefix_len.min(TBM_V6_L3_DEPTH) & !(TBM_STRIDE_BITS - 1);
                        let mut l3_sub: usize = 0;
                        cur_opt = Some(node24_idx);
                        best = fb_best;
                        depth = TBM_V6_L2_DEPTH;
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
                        if depth == TBM_V6_L3_DEPTH {
                            let existing_l3: u64 = {
                                let Self { dir_l2, .. } = self;
                                dir_l2[l3_base + l3_sub]
                            };
                            if self.try_refresh_l48_flat(
                                existing_l3,
                                cur_opt,
                                net,
                                prefix_len,
                                best,
                            ) {
                                return;
                            }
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
            }
            let keep_l2: bool = existing_tag == TBM_DIR_EXT_FLAG && {
                let Self { nodes, pool, .. } = self;
                cur_opt.is_some_and(|idx: u32| {
                    nodes[idx as usize].child_bitmap.count_ones() >= min_children
                        && Self::find_compact_routes(nodes, pool.as_ptr(), idx, max_extra_l1)
                            .is_none()
                })
            };
            if keep_l2 {
                let root16_node: Option<u32> = cur_opt;
                let root16_best: u32 = best;
                let l2_idx: u32 = (existing & TBM_DIR_PAYLOAD_MASK) as u32;
                let l2_base: usize = (l2_idx as usize) * TBM_V6_L2_ENTRIES;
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
                    let keep_l3: bool = (existing_l2 & TBM_DIR_TAG_MASK) == TBM_DIR_EXT_FLAG && {
                        let Self { nodes, pool, .. } = self;
                        cur_opt.is_some_and(|idx: u32| {
                            nodes[idx as usize].child_bitmap.count_ones() >= TBM_V6_L2_MIN_CHILDREN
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
                        if depth == TBM_V6_L3_DEPTH {
                            let existing_l3: u64 = {
                                let Self { dir_l2, .. } = self;
                                dir_l2[l3_base + l3_sub]
                            };
                            if self.try_refresh_l48_flat(
                                existing_l3,
                                cur_opt,
                                net,
                                prefix_len,
                                best,
                            ) {
                                return;
                            }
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
                if is_v6 && {
                    let Self { dir_l2, .. } = self;
                    Self::count_l3_children(dir_l2, l2_idx) >= TBM_V6_L32_PROMOTE_L3_COUNT
                } {
                    self.free_subtable(l2_idx, true);
                    let l32_idx: u32 = self.alloc_l32();
                    {
                        let Self {
                            dir, dir_v6_hot, ..
                        } = self;
                        let flat_tag: u64 = TBM_DIR_L32_TAG | TBM_DIR_L32_FLAT_FLAG;
                        dir[slot_prefix] = flat_tag | u64::from(l32_idx);
                        dir_v6_hot[slot_prefix] = Self::encode_v6_hot_l32(l32_idx);
                    }
                    self.fill_l32_subtable(
                        root16_node,
                        dir_bits,
                        (l32_idx as usize) * TBM_V6_L32_ENTRIES,
                        0,
                        root16_best,
                    );
                }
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
            let Self {
                dir,
                dir_v4_hot,
                dir_v6_hot,
                ..
            } = self;
            dir.resize(1usize << dir_bits, 0);
            if max_bits == TBM_V4_MAX_BITS {
                dir_v4_hot.resize(1usize << dir_bits, 0);
            } else {
                dir_v6_hot.resize(1usize << dir_bits, 0);
            }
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
                dir_v4_19,
                dir_v4_19_ext,
                free_dir_v4_19_ext,
                dir_v4_hot,
                dir_v6_hot,
                dir_v4_hot_ext_count,
                dir_l2,
                free_l2,
                dir_l32,
                free_l32,
                dir_l32_ext,
                free_l32_ext,
                dir_l48,
                free_l48,
                dir_l48_flat,
                free_l48_flat,
                leaves,
                free_leaves,
                leaves_v4,
                free_leaves_v4,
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
                dir_v4_19.clear();
                dir_v4_19_ext.clear();
                free_dir_v4_19_ext.clear();
                dir_v4_hot.clear();
                dir_v6_hot.clear();
                *dir_v4_hot_ext_count = 0;
                dir_l2.clear();
                free_l2.clear();
                dir_l32.clear();
                free_l32.clear();
                dir_l32_ext.clear();
                free_l32_ext.clear();
                dir_l48.clear();
                free_l48.clear();
                dir_l48_flat.clear();
                free_l48_flat.clear();
                leaves.clear();
                free_leaves.clear();
                leaves_v4.clear();
                free_leaves_v4.clear();
                return taken;
            }
            taken
        };
        self.refresh_dir_for_prefix(net, prefix_len, max_bits, dir_bits);
        removed
    }

    /// Evaluates a unified 64-bit IPv4 DIR-16 inline leaf entry (`(entry as i64) >= 0`, `WIDE32 == 0`) with pure scalar ops.
    ///
    /// # Arguments
    ///
    /// - `u64` - Unified 64-bit IPv4 DIR-16 inline leaf entry (`(entry as i64) >= 0`).
    /// - `u32` - Host-order IPv4 address.
    ///
    /// # Returns
    ///
    /// - `u32` - Winning route handle (`val_id + 1`, or `0`).
    #[inline(always)]
    const fn eval_inline_leaf_v4_16(entry: u64, raw: u32) -> u32 {
        let rem_shift: u32 = ((entry >> TBM_INLINE_REM_SHIFT) & 0xF) as u32;
        let diff16: u32 = (raw ^ ((entry >> TBM_INLINE_NET_SHIFT) as u32)) & 0xFFFF;
        if (diff16 >> rem_shift) == 0 {
            ((entry >> TBM_INLINE_VAL_SHIFT) & TBM_INLINE_VAL_MASK) as u32
        } else {
            (entry & TBM_INLINE_VAL_MASK) as u32
        }
    }

    /// Evaluates a unified 64-bit inline direct/single-leaf entry (`entry >= 0` as `i64`) covering `<= 16` extra bits or `17..=32` zero-low-16 extra bits.
    ///
    /// # Arguments
    ///
    /// - `u64` - Unified 64-bit inline leaf entry (`(entry as i64) >= 0`).
    /// - `u32` - 32-bit MSB-aligned sub-prefix extracted immediately below the directory slot depth.
    ///
    /// # Returns
    ///
    /// - `u32` - Winning route handle (`val_id + 1`, or `0`).
    #[inline(always)]
    const fn eval_inline_leaf(entry: u64, sub32: u32) -> u32 {
        let rem_shift: u32 = ((entry >> TBM_INLINE_REM_SHIFT) & 0xF) as u32;
        let eff_shift: u32 = rem_shift + (((!entry >> TBM_INLINE_REM_SHIFT) & 16) as u32);
        let net32: u32 = (((entry >> TBM_INLINE_NET_SHIFT) & 0xFFFF) as u32) << 16;
        let matched: bool = ((sub32 ^ net32) >> eff_shift) == 0;
        if matched {
            ((entry >> TBM_INLINE_VAL_SHIFT) & TBM_INLINE_VAL_MASK) as u32
        } else {
            (entry & TBM_INLINE_VAL_MASK) as u32
        }
    }

    /// Tests whether a 64-bit directory entry requires slow-path handling (neither inline leaf nor `TbmLeaf`).
    ///
    /// # Arguments
    ///
    /// - `u64` - Tagged 64-bit directory entry.
    ///
    /// # Returns
    ///
    /// - `u64` - Non-zero (`TBM_DIR_EXT_FLAG`) when `entry` is an L2/L3 sub-table or `TbmNode`, else `0`.
    #[inline(always)]
    const fn is_non_leaf_ext(entry: u64) -> u64 {
        (entry & TBM_DIR_EXT_FLAG) & !((entry << 1) & (entry << 2))
    }

    /// Evaluates a 32-byte IPv4 compact 4-route side-leaf in branchless SIMD longest-prefix order using a register-passed fallback.
    ///
    /// # Arguments
    ///
    /// - `&TbmLeafV4` - 32-byte IPv4 side-leaf sorted longest-prefix first.
    /// - `u16` - Low 16 bits (`raw & 0xFFFF`) of the host-order IPv4 address.
    /// - `u32` - Inherited fallback route handle (`val_id + 1`, or `0`) unpacked from the 64-bit `dir` entry.
    ///
    /// # Returns
    ///
    /// - `u32` - Winning route handle (`val_id + 1`, or `0`).
    #[inline(always)]
    fn eval_compact_leaf_v4(leaf: &TbmLeafV4, sub16: u16, fallback: u32) -> u32 {
        #[cfg(target_arch = "aarch64")]
        {
            unsafe {
                let nm: uint16x8_t = vld1q_u16(leaf.nets.as_ptr());
                let vsub: uint16x4_t = vdup_n_u16(sub16);
                let eq16: uint16x4_t =
                    vceq_u16(vand_u16(vsub, vget_high_u16(nm)), vget_low_u16(nm));
                let eq32: uint32x4_t = vreinterpretq_u32_s32(vmovl_s16(vreinterpret_s16_u16(eq16)));
                let vvals: uint32x4_t = vld1q_u32(leaf.vals.as_ptr());
                let best_tagged: u32 = vmaxvq_u32(vandq_u32(eq32, vvals));
                if best_tagged != 0 {
                    best_tagged & TBM_LEAF_VAL_MASK
                } else {
                    fallback
                }
            }
        }
        #[cfg(target_arch = "x86_64")]
        {
            unsafe {
                let nm: __m128i = _mm_loadu_si128(leaf.nets.as_ptr().cast::<__m128i>());
                let vsub: __m128i = _mm_set1_epi16(sub16 as i16);
                let vmasks: __m128i = _mm_srli_si128::<8>(nm);
                let eq: __m128i = _mm_cmpeq_epi16(_mm_and_si128(vsub, vmasks), nm);
                let hit_mask: u32 = _mm_movemask_epi8(eq) as u32;
                let slot: usize = (hit_mask.trailing_zeros() >> 1) as usize;
                if slot < 4 {
                    *leaf.vals.as_ptr().add(slot)
                } else {
                    fallback
                }
            }
        }
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        {
            let mut best: u32 = fallback;
            if (sub16 & leaf.masks[3]) == leaf.nets[3] {
                best = leaf.vals[3];
            }
            if (sub16 & leaf.masks[2]) == leaf.nets[2] {
                best = leaf.vals[2];
            }
            if (sub16 & leaf.masks[1]) == leaf.nets[1] {
                best = leaf.vals[1];
            }
            if (sub16 & leaf.masks[0]) == leaf.nets[0] {
                best = leaf.vals[0];
            }
            best
        }
    }

    /// Evaluates four 32-byte IPv4 compact 4-route side-leaves simultaneously using NEON `vpmaxq_u32` reduction and zero-spill register fallbacks.
    ///
    /// # Arguments
    ///
    /// - `[&TbmLeafV4; 4]` - Four IPv4 compact side-leaf references.
    /// - `[u16; 4]` - Four low-16-bit IPv4 host suffixes.
    /// - `[u32; 4]` - Four inherited fallback handles unpacked from the 64-bit `dir` entries.
    ///
    /// # Returns
    ///
    /// - `[u32; 4]` - Four winning route handles (`val_id + 1`, or `0`).
    #[inline(always)]
    fn eval_compact_leaf_v4_4(leaves: [&TbmLeafV4; 4], subs: [u16; 4], fbs: [u32; 4]) -> [u32; 4] {
        #[cfg(target_arch = "aarch64")]
        {
            unsafe {
                let nm0: uint16x8_t = vld1q_u16(leaves[0].nets.as_ptr());
                let nm1: uint16x8_t = vld1q_u16(leaves[1].nets.as_ptr());
                let nm2: uint16x8_t = vld1q_u16(leaves[2].nets.as_ptr());
                let nm3: uint16x8_t = vld1q_u16(leaves[3].nets.as_ptr());
                let eq0: uint32x4_t =
                    vreinterpretq_u32_s32(vmovl_s16(vreinterpret_s16_u16(vceq_u16(
                        vand_u16(vdup_n_u16(subs[0]), vget_high_u16(nm0)),
                        vget_low_u16(nm0),
                    ))));
                let eq1: uint32x4_t =
                    vreinterpretq_u32_s32(vmovl_s16(vreinterpret_s16_u16(vceq_u16(
                        vand_u16(vdup_n_u16(subs[1]), vget_high_u16(nm1)),
                        vget_low_u16(nm1),
                    ))));
                let eq2: uint32x4_t =
                    vreinterpretq_u32_s32(vmovl_s16(vreinterpret_s16_u16(vceq_u16(
                        vand_u16(vdup_n_u16(subs[2]), vget_high_u16(nm2)),
                        vget_low_u16(nm2),
                    ))));
                let eq3: uint32x4_t =
                    vreinterpretq_u32_s32(vmovl_s16(vreinterpret_s16_u16(vceq_u16(
                        vand_u16(vdup_n_u16(subs[3]), vget_high_u16(nm3)),
                        vget_low_u16(nm3),
                    ))));
                let m0: uint32x4_t = vandq_u32(eq0, vld1q_u32(leaves[0].vals.as_ptr()));
                let m1: uint32x4_t = vandq_u32(eq1, vld1q_u32(leaves[1].vals.as_ptr()));
                let m2: uint32x4_t = vandq_u32(eq2, vld1q_u32(leaves[2].vals.as_ptr()));
                let m3: uint32x4_t = vandq_u32(eq3, vld1q_u32(leaves[3].vals.as_ptr()));
                let best4: uint32x4_t = vpmaxq_u32(vpmaxq_u32(m0, m1), vpmaxq_u32(m2, m3));
                let vfb: uint32x4_t = vsetq_lane_u32::<3>(
                    fbs[3],
                    vsetq_lane_u32::<2>(fbs[2], vsetq_lane_u32::<1>(fbs[1], vdupq_n_u32(fbs[0]))),
                );
                let vmask: uint32x4_t = vdupq_n_u32(TBM_LEAF_VAL_MASK);
                let out4: uint32x4_t = vbslq_u32(vceqzq_u32(best4), vfb, vandq_u32(best4, vmask));
                [
                    vgetq_lane_u32::<0>(out4),
                    vgetq_lane_u32::<1>(out4),
                    vgetq_lane_u32::<2>(out4),
                    vgetq_lane_u32::<3>(out4),
                ]
            }
        }
        #[cfg(not(target_arch = "aarch64"))]
        {
            [
                Self::eval_compact_leaf_v4(leaves[0], subs[0], fbs[0]),
                Self::eval_compact_leaf_v4(leaves[1], subs[1], fbs[1]),
                Self::eval_compact_leaf_v4(leaves[2], subs[2], fbs[2]),
                Self::eval_compact_leaf_v4(leaves[3], subs[3], fbs[3]),
            ]
        }
    }

    /// Evaluates a full-128-bit single IPv6 route packed into a 64-byte [`TbmLeaf`] (`TBM_V6_LEAF_FULL128_FLAG`).
    ///
    /// # Arguments
    ///
    /// - `&TbmLeaf` - 64-byte leaf packing `(net_hi, net_lo)` in `nets`, `(mask_hi, mask_lo)` in `masks`, and route handle in `vals[0]`.
    /// - `u64` - Upper 64 bits of the IPv6 address.
    /// - `u64` - Lower 64 bits of the IPv6 address.
    ///
    /// # Returns
    ///
    /// - `u32` - Winning route handle (`val_id + 1`, or `0`).
    #[inline(always)]
    fn eval_full128_leaf(leaf: &TbmLeaf, hi: u64, lo: u64) -> u32 {
        #[cfg(target_endian = "little")]
        {
            // SAFETY: `TbmLeaf` is 64-byte aligned with `[u32; 4]` `nets` and `masks` holding little-endian `(hi, lo)` pairs.
            let (net_hi, net_lo, mask_hi, mask_lo): (u64, u64, u64, u64) = unsafe {
                let np: *const u64 = leaf.nets.as_ptr().cast::<u64>();
                let mp: *const u64 = leaf.masks.as_ptr().cast::<u64>();
                (*np, *np.add(1), *mp, *mp.add(1))
            };
            if (((hi & mask_hi) ^ net_hi) | ((lo & mask_lo) ^ net_lo)) == 0 {
                leaf.vals[0]
            } else {
                leaf.fallback
            }
        }
        #[cfg(not(target_endian = "little"))]
        {
            let net_hi: u64 = (leaf.nets[0] as u64) | ((leaf.nets[1] as u64) << 32);
            let net_lo: u64 = (leaf.nets[2] as u64) | ((leaf.nets[3] as u64) << 32);
            let mask_hi: u64 = (leaf.masks[0] as u64) | ((leaf.masks[1] as u64) << 32);
            let mask_lo: u64 = (leaf.masks[2] as u64) | ((leaf.masks[3] as u64) << 32);
            if (((hi & mask_hi) ^ net_hi) | ((lo & mask_lo) ^ net_lo)) == 0 {
                leaf.vals[0]
            } else {
                leaf.fallback
            }
        }
    }

    /// Evaluates a 64-byte compact 4-route side-leaf in branchless SIMD longest-prefix order.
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
    fn eval_compact_leaf(leaf: &TbmLeaf, sub32: u32) -> u32 {
        #[cfg(target_arch = "aarch64")]
        {
            unsafe {
                let vsub: uint32x4_t = vdupq_n_u32(sub32);
                let vmasks: uint32x4_t = vld1q_u32(leaf.masks.as_ptr());
                let vnets: uint32x4_t = vld1q_u32(leaf.nets.as_ptr());
                let vvals: uint32x4_t = vld1q_u32(leaf.vals.as_ptr());
                let eq: uint32x4_t = vceqq_u32(vandq_u32(vsub, vmasks), vnets);
                let best_tagged: u32 = vmaxvq_u32(vandq_u32(eq, vvals));
                if best_tagged != 0 {
                    best_tagged & TBM_LEAF_VAL_MASK
                } else {
                    leaf.fallback
                }
            }
        }
        #[cfg(target_arch = "x86_64")]
        {
            unsafe {
                let vsub: __m128i = _mm_set1_epi32(sub32 as i32);
                let vmasks: __m128i = _mm_loadu_si128(leaf.masks.as_ptr().cast::<__m128i>());
                let vnets: __m128i = _mm_loadu_si128(leaf.nets.as_ptr().cast::<__m128i>());
                let eq: __m128i = _mm_cmpeq_epi32(_mm_and_si128(vsub, vmasks), vnets);
                let hit_mask: u32 = (_mm_movemask_ps(_mm_castsi128_ps(eq)) as u32) | 16;
                *leaf.vals.as_ptr().add(hit_mask.trailing_zeros() as usize)
            }
        }
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        {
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
            values, dir_v4_hot, ..
        } = self;
        if dir_v4_hot.is_empty() {
            return None;
        }
        let idx: usize = (raw >> TBM_V4_DIR_SHIFT) as usize;
        let hot: u16 = unsafe { *dir_v4_hot.get_unchecked(idx) };
        if (hot & TBM_V4_HOT_EXT_FLAG) == 0 {
            return Self::resolve_value(values, u32::from(hot));
        }
        self.lookup_v4_ext(raw, idx)
    }

    /// Out-of-line IPv4 directory slow path resolving inline single-route, compact side-leaf, L2 `/24`, or Tree-Bitmap entries.
    ///
    /// # Arguments
    ///
    /// - `u32` - Host-order IPv4 address.
    /// - `usize` - Precomputed `/16` directory slot index.
    ///
    /// # Returns
    ///
    /// - `Option<&V>` - Borrowed value of the longest matching prefix, or `None`.
    #[cold]
    #[inline(never)]
    fn lookup_v4_ext(&self, raw: u32, idx: usize) -> Option<&V> {
        let Self {
            nodes,
            pool,
            values,
            dir,
            dir_l2,
            leaves,
            leaves_v4,
            ..
        } = self;
        let mut entry: u64 = unsafe { *dir.get_unchecked(idx) };
        if (entry as i64) >= 0 {
            return Self::resolve_value(values, Self::eval_inline_leaf_v4_16(entry, raw));
        }
        if (entry & TBM_DIR_LEAF_FLAG) != 0 {
            let leaf: &TbmLeafV4 = unsafe {
                &*leaves_v4
                    .as_ptr()
                    .add((entry & TBM_DIR_PAYLOAD_MASK) as usize)
            };
            let fb: u32 = ((entry >> TBM_V4_LEAF_FB_SHIFT) & TBM_INLINE_VAL_MASK) as u32;
            return Self::resolve_value(values, Self::eval_compact_leaf_v4(leaf, raw as u16, fb));
        }
        let mut shift: u32 = TBM_V4_START_SHIFT;
        let mut sub32: u32 = raw << 16;
        if (entry & TBM_DIR_NODE_FLAG) == 0 {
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

    /// Resolves a post-directory IPv4 entry (`inline leaf`, `TbmLeaf`, or `TbmNode` walk) into a packed route handle (`val_id + 1`, or `0`).
    ///
    /// # Arguments
    ///
    /// - `TbmArena` - `(nodes_ptr, pool_ptr, leaves_ptr)` arena base pointers.
    /// - `u32` - Host-order IPv4 address.
    /// - `u32` - 32-bit MSB-aligned sub-prefix immediately below the resolved directory depth.
    /// - `u64` - Resolved non-L2 64-bit entry.
    /// - `u32` - Initial Tree-Bitmap nibble shift when `(entry as i64) < 0`.
    ///
    /// # Returns
    ///
    /// - `u32` - Winning route handle (`val_id + 1`, or `0`).
    #[inline(always)]
    fn resolve_v4_entry_handle(
        arena: TbmArena,
        raw: u32,
        sub32: u32,
        entry: u64,
        mut shift: u32,
    ) -> u32 {
        let (nodes_ptr, pool_ptr, leaves_ptr): (*const TbmNode, *const u32, *const TbmLeaf) = arena;
        if (entry as i64) >= 0 {
            return Self::eval_inline_leaf(entry, sub32);
        }
        if (entry & TBM_DIR_LEAF_FLAG) != 0 {
            let leaf: &TbmLeaf =
                unsafe { &*leaves_ptr.add((entry & TBM_DIR_PAYLOAD_MASK) as usize) };
            return Self::eval_compact_leaf(leaf, sub32);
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
        best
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
        shift: u32,
    ) -> Option<&V> {
        Self::resolve_value(
            values,
            Self::resolve_v4_entry_handle(arena, raw, sub32, entry, shift),
        )
    }

    /// Resolves the longest-prefix IPv6 route matching `raw` via 2-level direct `/16 -> /32`, 3-level DIR-16+8+8, compact side-leaves, and 4-bit Tree-Bitmap.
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
            dir_l32,
            dir_l32_ext,
            dir_l48,
            dir_l48_flat,
            leaves,
            ..
        } = self;
        if dir.is_empty() {
            return None;
        }
        let hi: u64 = (raw >> 64) as u64;
        let lo: u64 = raw as u64;
        let mut entry: u64 = unsafe { *dir.get_unchecked((hi >> TBM_V6_HI_DIR_SHIFT) as usize) };
        if (entry as i64) >= 0 {
            return Self::resolve_value(values, Self::eval_inline_leaf(entry, (hi >> 16) as u32));
        }
        let mut shift: u32 = TBM_V6_START_SHIFT;
        let mut sub32: u32 = (hi >> 16) as u32;
        if (entry & TBM_DIR_NODE_FLAG) == 0 {
            if (entry & TBM_DIR_LEAF_FLAG) != 0 {
                if (entry & TBM_DIR_L32_FLAT_FLAG) != 0 {
                    let l32_base: usize =
                        ((entry & TBM_DIR_PAYLOAD_MASK) as usize) * TBM_V6_L32_ENTRIES;
                    let sub16: usize = ((hi >> TBM_V6_L3_SHIFT) & 0xFFFF) as usize;
                    let e32: u32 = unsafe { *dir_l32.get_unchecked(l32_base + sub16) };
                    if (e32 as i32) >= 0 {
                        return Self::resolve_value(values, e32);
                    }
                    if (e32 & TBM_L32_LEAF_FLAG) != 0 {
                        let leaf: &TbmLeaf =
                            unsafe { &*leaves.as_ptr().add((e32 & TBM_L32_PAYLOAD_MASK) as usize) };
                        return Self::resolve_value(
                            values,
                            Self::eval_compact_leaf(leaf, hi as u32),
                        );
                    }
                    entry = unsafe {
                        *dir_l32_ext.get_unchecked((e32 & TBM_L32_PAYLOAD_MASK) as usize)
                    };
                } else {
                    let exp_b2: u64 = (entry >> TBM_DIR_L32_BYTE2_SHIFT) & TBM_V6_L2_INDEX_MASK;
                    let cur_b2: u64 = (hi >> TBM_V6_L2_SHIFT) & TBM_V6_L2_INDEX_MASK;
                    if cur_b2 != exp_b2 {
                        return Self::resolve_value(
                            values,
                            ((entry >> TBM_DIR_L32_FB_SHIFT) & TBM_INLINE_VAL_MASK) as u32,
                        );
                    }
                    let l3_base: usize =
                        ((entry & TBM_DIR_L32_L3_MASK) as usize) * TBM_V6_L2_ENTRIES;
                    let byte3: usize = ((hi >> TBM_V6_L3_SHIFT) & TBM_V6_L2_INDEX_MASK) as usize;
                    entry = unsafe { *dir_l2.get_unchecked(l3_base + byte3) };
                }
                if (entry as i64) >= 0 {
                    return Self::resolve_value(values, Self::eval_inline_leaf(entry, hi as u32));
                }
                shift = TBM_V6_L3_START_SHIFT;
                sub32 = hi as u32;
            } else {
                let l2_base: usize = ((entry & TBM_DIR_PAYLOAD_MASK) as usize) * TBM_V6_L2_ENTRIES;
                let byte2: usize = ((hi >> TBM_V6_L2_SHIFT) & TBM_V6_L2_INDEX_MASK) as usize;
                entry = unsafe { *dir_l2.get_unchecked(l2_base + byte2) };
                if (entry as i64) >= 0 {
                    return Self::resolve_value(
                        values,
                        Self::eval_inline_leaf(entry, (hi >> 8) as u32),
                    );
                }
                shift = TBM_V6_L2_START_SHIFT;
                sub32 = (hi >> 8) as u32;
                if (entry & TBM_DIR_NODE_FLAG) == 0 {
                    let l3_base: usize =
                        ((entry & TBM_DIR_PAYLOAD_MASK) as usize) * TBM_V6_L2_ENTRIES;
                    let byte3: usize = ((hi >> TBM_V6_L3_SHIFT) & TBM_V6_L2_INDEX_MASK) as usize;
                    entry = unsafe { *dir_l2.get_unchecked(l3_base + byte3) };
                    if (entry as i64) >= 0 {
                        return Self::resolve_value(
                            values,
                            Self::eval_inline_leaf(entry, hi as u32),
                        );
                    }
                    shift = TBM_V6_L3_START_SHIFT;
                    sub32 = hi as u32;
                }
            }
            if (entry & TBM_DIR_TAG_MASK) == TBM_DIR_L32_TAG {
                if (entry & TBM_DIR_L32_FLAT_FLAG) != 0 {
                    let l48_base: usize =
                        ((entry & TBM_DIR_PAYLOAD_MASK) as usize) * TBM_V6_L32_ENTRIES;
                    let sub16: usize = ((hi >> TBM_V6_L48_SHIFT) & 0xFFFF) as usize;
                    let e32: u32 = unsafe { *dir_l48_flat.get_unchecked(l48_base + sub16) };
                    if (e32 as i32) >= 0 {
                        return Self::resolve_value(values, e32);
                    }
                    sub32 = (((hi & 0xFFFF) as u32) << 16) | ((lo >> 48) as u32);
                    if (e32 & TBM_L32_LEAF_FLAG) != 0 {
                        let leaf: &TbmLeaf =
                            unsafe { &*leaves.as_ptr().add((e32 & TBM_L32_PAYLOAD_MASK) as usize) };
                        return Self::resolve_value(values, Self::eval_compact_leaf(leaf, sub32));
                    }
                    entry = unsafe {
                        *dir_l32_ext.get_unchecked((e32 & TBM_L32_PAYLOAD_MASK) as usize)
                    };
                    shift = TBM_V6_L48_START_SHIFT;
                } else {
                    let exp_b4: u64 = (entry >> TBM_DIR_L32_BYTE2_SHIFT) & TBM_V6_L2_INDEX_MASK;
                    let cur_b4: u64 = (hi >> TBM_V6_L40_SHIFT) & TBM_V6_L2_INDEX_MASK;
                    if cur_b4 != exp_b4 {
                        return Self::resolve_value(
                            values,
                            ((entry >> TBM_DIR_L32_FB_SHIFT) & TBM_INLINE_VAL_MASK) as u32,
                        );
                    }
                    let l48_base: usize =
                        ((entry & TBM_DIR_L32_L3_MASK) as usize) * TBM_V6_L48_ENTRIES;
                    let byte5: usize = ((hi >> TBM_V6_L48_SHIFT) & TBM_V6_L2_INDEX_MASK) as usize;
                    entry = unsafe { *dir_l48.get_unchecked(l48_base + byte5) };
                    shift = TBM_V6_L48_START_SHIFT;
                    sub32 = (((hi & 0xFFFF) as u32) << 16) | ((lo >> 48) as u32);
                }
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
            return Self::resolve_value(values, Self::eval_inline_leaf(entry, sub32));
        }
        if (entry & TBM_DIR_LEAF_FLAG) != 0 {
            let leaf: &TbmLeaf =
                unsafe { &*leaves_ptr.add((entry & TBM_DIR_PAYLOAD_MASK) as usize) };
            let best: u32 = if (entry & TBM_V6_LEAF_FULL128_FLAG) != 0 {
                Self::eval_full128_leaf(leaf, addr.0, addr.1)
            } else {
                Self::eval_compact_leaf(leaf, sub32)
            };
            return Self::resolve_value(values, best);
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

    /// Resolves four packed `val_id + 1` handles into `dst[0..4]` with a single branchless fast path when all four matched.
    ///
    /// # Arguments
    ///
    /// - `&'a [Option<V>]` - Backing route value storage.
    /// - `[u32; 4]` - Four packed handles (`0` = no match, `val_id + 1` = matched route).
    /// - `*mut Option<&'a V>` - Destination pointer holding at least four writable slots.
    #[inline(always)]
    unsafe fn write_resolved_4<'a>(values: &'a [Option<V>], ws: [u32; 4], dst: *mut Option<&'a V>) {
        if (ws[0] != 0) & (ws[1] != 0) & (ws[2] != 0) & (ws[3] != 0) {
            #[cfg(not(debug_assertions))]
            unsafe {
                dst.write(Some(
                    values
                        .get_unchecked((ws[0] - 1) as usize)
                        .as_ref()
                        .unwrap_unchecked(),
                ));
                dst.add(1).write(Some(
                    values
                        .get_unchecked((ws[1] - 1) as usize)
                        .as_ref()
                        .unwrap_unchecked(),
                ));
                dst.add(2).write(Some(
                    values
                        .get_unchecked((ws[2] - 1) as usize)
                        .as_ref()
                        .unwrap_unchecked(),
                ));
                dst.add(3).write(Some(
                    values
                        .get_unchecked((ws[3] - 1) as usize)
                        .as_ref()
                        .unwrap_unchecked(),
                ));
                return;
            }
            #[cfg(debug_assertions)]
            unsafe {
                dst.write(values.get_unchecked((ws[0] - 1) as usize).as_ref());
                dst.add(1)
                    .write(values.get_unchecked((ws[1] - 1) as usize).as_ref());
                dst.add(2)
                    .write(values.get_unchecked((ws[2] - 1) as usize).as_ref());
                dst.add(3)
                    .write(values.get_unchecked((ws[3] - 1) as usize).as_ref());
                return;
            }
        }
        unsafe {
            dst.write(Self::resolve_value(values, ws[0]));
            dst.add(1).write(Self::resolve_value(values, ws[1]));
            dst.add(2).write(Self::resolve_value(values, ws[2]));
            dst.add(3).write(Self::resolve_value(values, ws[3]));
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

    /// Resolves a rare non-inline, non-leaf IPv4 entry (`TbmNode` walk or L2 `/24` sub-table) into a packed route handle (`val_id + 1`, or `0`).
    ///
    /// # Arguments
    ///
    /// - `TbmArena` - `(nodes_ptr, pool_ptr, leaves_ptr)` arena base pointers.
    /// - `*const u64` - Base pointer to L2 `/24` sub-tables.
    /// - `u32` - Host-order IPv4 address.
    /// - `u64` - Tagged non-inline 64-bit directory entry.
    ///
    /// # Returns
    ///
    /// - `u32` - Winning route handle (`val_id + 1`, or `0`).
    #[cold]
    #[inline(never)]
    fn resolve_v4_batch_slow_handle(
        arena: TbmArena,
        dir_l2_ptr: *const u64,
        cur_raw: u32,
        cur_e: u64,
    ) -> u32 {
        if (cur_e & TBM_DIR_NODE_FLAG) != 0 {
            Self::resolve_v4_entry_handle(arena, cur_raw, cur_raw << 16, cur_e, TBM_V4_START_SHIFT)
        } else {
            let l2_off: usize = ((cur_e & TBM_DIR_PAYLOAD_MASK) as usize) * TBM_V6_L2_ENTRIES
                + (((cur_raw >> TBM_V4_L2_SHIFT) & 0xFF) as usize);
            let l2_e: u64 = unsafe { *dir_l2_ptr.add(l2_off) };
            Self::resolve_v4_entry_handle(
                arena,
                cur_raw,
                cur_raw << 24,
                l2_e,
                TBM_V4_L2_START_SHIFT,
            )
        }
    }

    /// Resolves a rare non-inline, non-leaf IPv6 batch entry (`TbmNode` walk or root fallback) out-of-line to keep the hot batch loop compact.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Target IPv6 Tree-Bitmap trie.
    /// - `TbmArena` - `(nodes_ptr, pool_ptr, leaves_ptr)` arena base pointers.
    /// - `&'a [Option<V>]` - Backing route value storage.
    /// - `u128` - Full host-order IPv6 address.
    /// - `u64` - Tagged non-inline `/32` directory entry or `TBM_DIR_EXT_FLAG` fallback sentinel.
    ///
    /// # Returns
    ///
    /// - `Option<&'a V>` - Borrowed route value or `None`.
    #[cold]
    #[inline(never)]
    fn resolve_v6_batch_slow<'a>(
        &'a self,
        arena: TbmArena,
        values: &'a [Option<V>],
        raw: u128,
        cur_e: u64,
    ) -> Option<&'a V> {
        if (cur_e & TBM_DIR_TAG_MASK) == TBM_DIR_L32_TAG {
            let hi: u64 = (raw >> 64) as u64;
            let lo: u64 = raw as u64;
            let sub32: u32 = (((hi & 0xFFFF) as u32) << 16) | ((lo >> 48) as u32);
            if (cur_e & TBM_DIR_L32_FLAT_FLAG) != 0 {
                let Self {
                    dir_l48_flat,
                    dir_l32_ext,
                    ..
                } = self;
                let l48_base: usize =
                    ((cur_e & TBM_DIR_PAYLOAD_MASK) as usize) * TBM_V6_L32_ENTRIES;
                let sub16: usize = ((hi >> TBM_V6_L48_SHIFT) & 0xFFFF) as usize;
                let e32: u32 = unsafe { *dir_l48_flat.get_unchecked(l48_base + sub16) };
                if (e32 as i32) >= 0 {
                    return Self::resolve_value(values, e32);
                }
                if (e32 & TBM_L32_LEAF_FLAG) != 0 {
                    let leaf: &TbmLeaf =
                        unsafe { &*arena.2.add((e32 & TBM_L32_PAYLOAD_MASK) as usize) };
                    return Self::resolve_value(values, Self::eval_compact_leaf(leaf, sub32));
                }
                let l48_e: u64 =
                    unsafe { *dir_l32_ext.get_unchecked((e32 & TBM_L32_PAYLOAD_MASK) as usize) };
                return Self::resolve_v6_entry(
                    arena,
                    values,
                    (hi, lo),
                    sub32,
                    l48_e,
                    TBM_V6_L48_START_SHIFT,
                );
            }
            let exp_b4: u64 = (cur_e >> TBM_DIR_L32_BYTE2_SHIFT) & TBM_V6_L2_INDEX_MASK;
            let cur_b4: u64 = (hi >> TBM_V6_L40_SHIFT) & TBM_V6_L2_INDEX_MASK;
            if cur_b4 != exp_b4 {
                return Self::resolve_value(
                    values,
                    ((cur_e >> TBM_DIR_L32_FB_SHIFT) & TBM_INLINE_VAL_MASK) as u32,
                );
            }
            let Self { dir_l48, .. } = self;
            let l48_base: usize = ((cur_e & TBM_DIR_L32_L3_MASK) as usize) * TBM_V6_L48_ENTRIES;
            let byte5: usize = ((hi >> TBM_V6_L48_SHIFT) & TBM_V6_L2_INDEX_MASK) as usize;
            let l48_e: u64 = unsafe { *dir_l48.get_unchecked(l48_base + byte5) };
            return Self::resolve_v6_entry(
                arena,
                values,
                (hi, lo),
                sub32,
                l48_e,
                TBM_V6_L48_START_SHIFT,
            );
        }
        let cur_hi: u64 = (raw >> 64) as u64;
        let lo: u64 = raw as u64;
        Self::resolve_v6_entry(
            arena,
            values,
            (cur_hi, lo),
            cur_hi as u32,
            cur_e,
            TBM_V6_L3_START_SHIFT,
        )
    }

    /// Resolves a rare IPv4 batch quad containing at least one L2 `/24` or `TbmNode` entry out-of-line.
    ///
    /// # Arguments
    ///
    /// - `TbmArena` - `(nodes_ptr, pool_ptr, leaves_ptr)` arena base pointers.
    /// - `*const u64` - Base pointer to L2 `/24` sub-tables.
    /// - `*const TbmLeafV4` - Base pointer to 32-byte IPv4 compact side-leaves.
    /// - `&'a [Option<V>]` - Backing route value storage.
    /// - `[(u32, u64); 4]` - Four `(raw_ip, dir_entry)` pairs.
    /// - `*mut Option<&'a V>` - Destination pointer holding four writable slots.
    #[cold]
    #[inline(never)]
    fn resolve_v4_quad_slow<'a>(
        arena: TbmArena,
        dir_l2_ptr: *const u64,
        leaves_v4_ptr: *const TbmLeafV4,
        values: &'a [Option<V>],
        lanes: [(u32, u64); 4],
        dst: *mut Option<&'a V>,
    ) {
        let mut k: usize = 0;
        while k < 4 {
            let (cur_raw, cur_e): (u32, u64) = lanes[k];
            let h: u32 = if (cur_e as i64) >= 0 {
                Self::eval_inline_leaf_v4_16(cur_e, cur_raw)
            } else if Self::is_non_leaf_ext(cur_e) == 0 {
                let leaf: &TbmLeafV4 =
                    unsafe { &*leaves_v4_ptr.add((cur_e & TBM_DIR_PAYLOAD_MASK) as usize) };
                let fb: u32 = ((cur_e >> TBM_V4_LEAF_FB_SHIFT) & TBM_INLINE_VAL_MASK) as u32;
                Self::eval_compact_leaf_v4(leaf, cur_raw as u16, fb)
            } else {
                Self::resolve_v4_batch_slow_handle(arena, dir_l2_ptr, cur_raw, cur_e)
            };
            unsafe {
                dst.add(k).write(Self::resolve_value(values, h));
            }
            k += 1;
        }
    }

    /// Resolves one IPv4 hot-batch lane from its 16-bit hot tag or cold 64-bit `dir` entry.
    ///
    /// # Arguments
    ///
    /// - `TbmArena` - `(nodes_ptr, pool_ptr, leaves_ptr)` arena base pointers.
    /// - `*const u64` - Base pointer to the 64-bit `dir` table.
    /// - `*const u64` - Base pointer to L2 `/24` sub-tables.
    /// - `*const TbmLeafV4` - Base pointer to 32-byte IPv4 compact side-leaves.
    /// - `u32` - Host-order IPv4 address.
    /// - `u16` - 16-bit tag loaded from `dir_v4_hot`.
    ///
    /// # Returns
    ///
    /// - `u32` - Winning route handle (`val_id + 1`, or `0`).
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn resolve_v4_hot_lane(
        arena: TbmArena,
        dir_ptr: *const u64,
        dir_l2_ptr: *const u64,
        leaves_v4_ptr: *const TbmLeafV4,
        cur_raw: u32,
        cur_h: u16,
    ) -> u32 {
        if (cur_h & TBM_V4_HOT_EXT_FLAG) == 0 {
            return u32::from(cur_h);
        }
        let cur_e: u64 = unsafe { *dir_ptr.add((cur_raw >> TBM_V4_DIR_SHIFT) as usize) };
        if (cur_e as i64) >= 0 {
            Self::eval_inline_leaf_v4_16(cur_e, cur_raw)
        } else if Self::is_non_leaf_ext(cur_e) == 0 {
            let leaf: &TbmLeafV4 =
                unsafe { &*leaves_v4_ptr.add((cur_e & TBM_DIR_PAYLOAD_MASK) as usize) };
            let fb: u32 = ((cur_e >> TBM_V4_LEAF_FB_SHIFT) & TBM_INLINE_VAL_MASK) as u32;
            Self::eval_compact_leaf_v4(leaf, cur_raw as u16, fb)
        } else {
            Self::resolve_v4_batch_slow_handle(arena, dir_l2_ptr, cur_raw, cur_e)
        }
    }

    /// Resolves a batch of IPv4 items via the 128 KiB L1D-resident `dir_v4_hot` tag table when direct-leaf density is high.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Target IPv4 Tree-Bitmap trie.
    /// - `&[T]` - Input IPv4 items (`len >= BATCH_PREFETCH_AHEAD + 4`).
    /// - `*mut Option<&'a V>` - Pre-reserved output pointer.
    /// - `&F` - Conversion closure from `T` to host-order `u32`.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of leading items resolved in groups of eight and four.
    #[inline(never)]
    fn lookup_v4_batch_hot_quads<'a, T, F>(
        &'a self,
        items: &[T],
        dst: *mut Option<&'a V>,
        to_u32: &F,
    ) -> usize
    where
        T: Copy,
        F: Fn(T) -> u32,
    {
        let Self {
            nodes,
            pool,
            values,
            dir,
            dir_v4_hot,
            dir_l2,
            leaves,
            leaves_v4,
            ..
        } = self;
        let dir_ptr: *const u64 = dir.as_ptr();
        let dir_hot_ptr: *const u16 = dir_v4_hot.as_ptr();
        let dir_l2_ptr: *const u64 = dir_l2.as_ptr();
        let leaves_v4_ptr: *const TbmLeafV4 = leaves_v4.as_ptr();
        let arena: TbmArena = (nodes.as_ptr(), pool.as_ptr(), leaves.as_ptr());
        let stage: usize = BATCH_PREFETCH_AHEAD;
        let steady_hot_end: usize = items.len() - stage;
        let mut i: usize = 0;
        while i + 16 <= steady_hot_end {
            let mut pk: usize = 0;
            while pk < 16 {
                let pf: u32 = to_u32(unsafe { *items.get_unchecked(i + stage + pk) });
                unsafe {
                    IpCidrSet::prefetch_l1(dir_hot_ptr.add((pf >> TBM_V4_DIR_SHIFT) as usize));
                }
                pk += 1;
            }
            let mut rs: [u32; 16] = [0; 16];
            let mut hs: [u16; 16] = [0; 16];
            let mut lk: usize = 0;
            while lk < 16 {
                let r: u32 = to_u32(unsafe { *items.get_unchecked(i + lk) });
                rs[lk] = r;
                hs[lk] = unsafe { *dir_hot_ptr.add((r >> TBM_V4_DIR_SHIFT) as usize) };
                lk += 1;
            }
            let all_direct: bool = {
                #[cfg(target_arch = "aarch64")]
                {
                    unsafe {
                        let v0: uint16x8_t = vld1q_u16(hs.as_ptr());
                        let v1: uint16x8_t = vld1q_u16(hs.as_ptr().add(8));
                        vmaxvq_u16(vorrq_u16(v0, v1)) < TBM_V4_HOT_EXT_FLAG
                    }
                }
                #[cfg(not(target_arch = "aarch64"))]
                {
                    let mut or_h: u16 = 0;
                    let mut ok: usize = 0;
                    while ok < 16 {
                        or_h |= hs[ok];
                        ok += 1;
                    }
                    (or_h & TBM_V4_HOT_EXT_FLAG) == 0
                }
            };
            if all_direct {
                let mut wk: usize = 0;
                while wk < 16 {
                    unsafe {
                        Self::write_resolved_4(
                            values,
                            [
                                u32::from(hs[wk]),
                                u32::from(hs[wk + 1]),
                                u32::from(hs[wk + 2]),
                                u32::from(hs[wk + 3]),
                            ],
                            dst.add(i + wk),
                        );
                    }
                    wk += 4;
                }
            } else {
                let mut ws: [u32; 16] = [0; 16];
                let mut k: usize = 0;
                while k < 16 {
                    ws[k] = Self::resolve_v4_hot_lane(
                        arena,
                        dir_ptr,
                        dir_l2_ptr,
                        leaves_v4_ptr,
                        rs[k],
                        hs[k],
                    );
                    k += 1;
                }
                let mut wk: usize = 0;
                while wk < 16 {
                    unsafe {
                        Self::write_resolved_4(
                            values,
                            [ws[wk], ws[wk + 1], ws[wk + 2], ws[wk + 3]],
                            dst.add(i + wk),
                        );
                    }
                    wk += 4;
                }
            }
            i += 16;
        }
        while i + 8 <= steady_hot_end {
            let pf0: u32 = to_u32(unsafe { *items.get_unchecked(i + stage) });
            let pf1: u32 = to_u32(unsafe { *items.get_unchecked(i + stage + 1) });
            let pf2: u32 = to_u32(unsafe { *items.get_unchecked(i + stage + 2) });
            let pf3: u32 = to_u32(unsafe { *items.get_unchecked(i + stage + 3) });
            let pf4: u32 = to_u32(unsafe { *items.get_unchecked(i + stage + 4) });
            let pf5: u32 = to_u32(unsafe { *items.get_unchecked(i + stage + 5) });
            let pf6: u32 = to_u32(unsafe { *items.get_unchecked(i + stage + 6) });
            let pf7: u32 = to_u32(unsafe { *items.get_unchecked(i + stage + 7) });
            unsafe {
                IpCidrSet::prefetch_l1(dir_hot_ptr.add((pf0 >> TBM_V4_DIR_SHIFT) as usize));
                IpCidrSet::prefetch_l1(dir_hot_ptr.add((pf1 >> TBM_V4_DIR_SHIFT) as usize));
                IpCidrSet::prefetch_l1(dir_hot_ptr.add((pf2 >> TBM_V4_DIR_SHIFT) as usize));
                IpCidrSet::prefetch_l1(dir_hot_ptr.add((pf3 >> TBM_V4_DIR_SHIFT) as usize));
                IpCidrSet::prefetch_l1(dir_hot_ptr.add((pf4 >> TBM_V4_DIR_SHIFT) as usize));
                IpCidrSet::prefetch_l1(dir_hot_ptr.add((pf5 >> TBM_V4_DIR_SHIFT) as usize));
                IpCidrSet::prefetch_l1(dir_hot_ptr.add((pf6 >> TBM_V4_DIR_SHIFT) as usize));
                IpCidrSet::prefetch_l1(dir_hot_ptr.add((pf7 >> TBM_V4_DIR_SHIFT) as usize));
            }
            let r0: u32 = to_u32(unsafe { *items.get_unchecked(i) });
            let r1: u32 = to_u32(unsafe { *items.get_unchecked(i + 1) });
            let r2: u32 = to_u32(unsafe { *items.get_unchecked(i + 2) });
            let r3: u32 = to_u32(unsafe { *items.get_unchecked(i + 3) });
            let r4: u32 = to_u32(unsafe { *items.get_unchecked(i + 4) });
            let r5: u32 = to_u32(unsafe { *items.get_unchecked(i + 5) });
            let r6: u32 = to_u32(unsafe { *items.get_unchecked(i + 6) });
            let r7: u32 = to_u32(unsafe { *items.get_unchecked(i + 7) });
            let hs: [u16; 8] = unsafe {
                [
                    *dir_hot_ptr.add((r0 >> TBM_V4_DIR_SHIFT) as usize),
                    *dir_hot_ptr.add((r1 >> TBM_V4_DIR_SHIFT) as usize),
                    *dir_hot_ptr.add((r2 >> TBM_V4_DIR_SHIFT) as usize),
                    *dir_hot_ptr.add((r3 >> TBM_V4_DIR_SHIFT) as usize),
                    *dir_hot_ptr.add((r4 >> TBM_V4_DIR_SHIFT) as usize),
                    *dir_hot_ptr.add((r5 >> TBM_V4_DIR_SHIFT) as usize),
                    *dir_hot_ptr.add((r6 >> TBM_V4_DIR_SHIFT) as usize),
                    *dir_hot_ptr.add((r7 >> TBM_V4_DIR_SHIFT) as usize),
                ]
            };
            let all_direct: bool = {
                #[cfg(target_arch = "aarch64")]
                {
                    unsafe { vmaxvq_u16(vld1q_u16(hs.as_ptr())) < TBM_V4_HOT_EXT_FLAG }
                }
                #[cfg(not(target_arch = "aarch64"))]
                {
                    ((((hs[0] | hs[1]) | (hs[2] | hs[3])) | ((hs[4] | hs[5]) | (hs[6] | hs[7])))
                        & TBM_V4_HOT_EXT_FLAG)
                        == 0
                }
            };
            if all_direct {
                unsafe {
                    Self::write_resolved_4(
                        values,
                        [
                            u32::from(hs[0]),
                            u32::from(hs[1]),
                            u32::from(hs[2]),
                            u32::from(hs[3]),
                        ],
                        dst.add(i),
                    );
                    Self::write_resolved_4(
                        values,
                        [
                            u32::from(hs[4]),
                            u32::from(hs[5]),
                            u32::from(hs[6]),
                            u32::from(hs[7]),
                        ],
                        dst.add(i + 4),
                    );
                }
            } else {
                let rs: [u32; 8] = [r0, r1, r2, r3, r4, r5, r6, r7];
                let mut ws: [u32; 8] = [0; 8];
                let mut k: usize = 0;
                while k < 8 {
                    ws[k] = Self::resolve_v4_hot_lane(
                        arena,
                        dir_ptr,
                        dir_l2_ptr,
                        leaves_v4_ptr,
                        rs[k],
                        hs[k],
                    );
                    k += 1;
                }
                unsafe {
                    Self::write_resolved_4(values, [ws[0], ws[1], ws[2], ws[3]], dst.add(i));
                    Self::write_resolved_4(values, [ws[4], ws[5], ws[6], ws[7]], dst.add(i + 4));
                }
            }
            i += 8;
        }
        while i + 4 <= steady_hot_end {
            let pf0: u32 = to_u32(unsafe { *items.get_unchecked(i + stage) });
            let pf1: u32 = to_u32(unsafe { *items.get_unchecked(i + stage + 1) });
            let pf2: u32 = to_u32(unsafe { *items.get_unchecked(i + stage + 2) });
            let pf3: u32 = to_u32(unsafe { *items.get_unchecked(i + stage + 3) });
            unsafe {
                IpCidrSet::prefetch_l1(dir_hot_ptr.add((pf0 >> TBM_V4_DIR_SHIFT) as usize));
                IpCidrSet::prefetch_l1(dir_hot_ptr.add((pf1 >> TBM_V4_DIR_SHIFT) as usize));
                IpCidrSet::prefetch_l1(dir_hot_ptr.add((pf2 >> TBM_V4_DIR_SHIFT) as usize));
                IpCidrSet::prefetch_l1(dir_hot_ptr.add((pf3 >> TBM_V4_DIR_SHIFT) as usize));
            }
            let r0: u32 = to_u32(unsafe { *items.get_unchecked(i) });
            let r1: u32 = to_u32(unsafe { *items.get_unchecked(i + 1) });
            let r2: u32 = to_u32(unsafe { *items.get_unchecked(i + 2) });
            let r3: u32 = to_u32(unsafe { *items.get_unchecked(i + 3) });
            let h0: u16 = unsafe { *dir_hot_ptr.add((r0 >> TBM_V4_DIR_SHIFT) as usize) };
            let h1: u16 = unsafe { *dir_hot_ptr.add((r1 >> TBM_V4_DIR_SHIFT) as usize) };
            let h2: u16 = unsafe { *dir_hot_ptr.add((r2 >> TBM_V4_DIR_SHIFT) as usize) };
            let h3: u16 = unsafe { *dir_hot_ptr.add((r3 >> TBM_V4_DIR_SHIFT) as usize) };
            if (((h0 | h1) | (h2 | h3)) & TBM_V4_HOT_EXT_FLAG) == 0 {
                unsafe {
                    Self::write_resolved_4(
                        values,
                        [u32::from(h0), u32::from(h1), u32::from(h2), u32::from(h3)],
                        dst.add(i),
                    );
                }
            } else {
                let lanes: [(u32, u16); 4] = [(r0, h0), (r1, h1), (r2, h2), (r3, h3)];
                let mut ws: [u32; 4] = [0; 4];
                let mut k: usize = 0;
                while k < 4 {
                    let (cur_raw, cur_h): (u32, u16) = lanes[k];
                    ws[k] = Self::resolve_v4_hot_lane(
                        arena,
                        dir_ptr,
                        dir_l2_ptr,
                        leaves_v4_ptr,
                        cur_raw,
                        cur_h,
                    );
                    k += 1;
                }
                unsafe {
                    Self::write_resolved_4(values, ws, dst.add(i));
                }
            }
            i += 4;
        }
        i
    }

    /// Resolves a batch of IPv4 items into `out` using 64-bit inline-leaf DIR-24-8, compact 4-route side-leaves, and a lean 4-wide software-pipelined SIMD walker.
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
            dir_v4_19,
            dir_v4_19_ext,
            dir_v4_hot_ext_count,
            dir_l2,
            leaves,
            leaves_v4,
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
        let leaves_v4_ptr: *const TbmLeafV4 = leaves_v4.as_ptr();
        let nodes_ptr: *const TbmNode = nodes.as_ptr();
        let pool_ptr: *const u32 = pool.as_ptr();
        let arena: TbmArena = (nodes_ptr, pool_ptr, leaves_ptr);
        let mut i: usize = 0;
        let stage: usize = BATCH_PREFETCH_AHEAD;
        if *dir_v4_hot_ext_count <= TBM_V4_HOT_BATCH_MAX_EXT && len >= stage + 4 {
            i = self.lookup_v4_batch_hot_quads(items, dst, &to_u32);
        } else if !dir_v4_19.is_empty() && len >= TBM_INTERLEAVE_WIDTH + 16 {
            let dir19_ptr: *const u32 = dir_v4_19.as_ptr();
            let ext19_ptr: *const u64 = dir_v4_19_ext.as_ptr();
            let pf_dist: usize = TBM_INTERLEAVE_WIDTH;
            let mut p0: usize = 0;
            while p0 < pf_dist {
                let raw: u32 = to_u32(unsafe { *items.get_unchecked(p0) });
                unsafe {
                    IpCidrSet::prefetch_l1(dir19_ptr.add((raw >> TBM_V4_DIR19_SHIFT) as usize));
                }
                p0 += 1;
            }
            let mut pr0: u32 = to_u32(unsafe { *items.get_unchecked(0) });
            let mut pr1: u32 = to_u32(unsafe { *items.get_unchecked(1) });
            let mut pr2: u32 = to_u32(unsafe { *items.get_unchecked(2) });
            let mut pr3: u32 = to_u32(unsafe { *items.get_unchecked(3) });
            let mut pr4: u32 = to_u32(unsafe { *items.get_unchecked(4) });
            let mut pr5: u32 = to_u32(unsafe { *items.get_unchecked(5) });
            let mut pr6: u32 = to_u32(unsafe { *items.get_unchecked(6) });
            let mut pr7: u32 = to_u32(unsafe { *items.get_unchecked(7) });
            let mut pe0: u32 = unsafe { *dir19_ptr.add((pr0 >> TBM_V4_DIR19_SHIFT) as usize) };
            let mut pe1: u32 = unsafe { *dir19_ptr.add((pr1 >> TBM_V4_DIR19_SHIFT) as usize) };
            let mut pe2: u32 = unsafe { *dir19_ptr.add((pr2 >> TBM_V4_DIR19_SHIFT) as usize) };
            let mut pe3: u32 = unsafe { *dir19_ptr.add((pr3 >> TBM_V4_DIR19_SHIFT) as usize) };
            let mut pe4: u32 = unsafe { *dir19_ptr.add((pr4 >> TBM_V4_DIR19_SHIFT) as usize) };
            let mut pe5: u32 = unsafe { *dir19_ptr.add((pr5 >> TBM_V4_DIR19_SHIFT) as usize) };
            let mut pe6: u32 = unsafe { *dir19_ptr.add((pr6 >> TBM_V4_DIR19_SHIFT) as usize) };
            let mut pe7: u32 = unsafe { *dir19_ptr.add((pr7 >> TBM_V4_DIR19_SHIFT) as usize) };
            let steady19_end: usize = len - pf_dist;
            while i + 16 <= steady19_end {
                let pf_base: usize = i + pf_dist;
                let mut pk: usize = 0;
                while pk < 8 {
                    let pf: u32 = to_u32(unsafe { *items.get_unchecked(pf_base + pk) });
                    unsafe {
                        IpCidrSet::prefetch_l1(dir19_ptr.add((pf >> TBM_V4_DIR19_SHIFT) as usize));
                    }
                    pk += 1;
                }
                let nr0: u32 = to_u32(unsafe { *items.get_unchecked(i + 8) });
                let nr1: u32 = to_u32(unsafe { *items.get_unchecked(i + 9) });
                let nr2: u32 = to_u32(unsafe { *items.get_unchecked(i + 10) });
                let nr3: u32 = to_u32(unsafe { *items.get_unchecked(i + 11) });
                let ne0: u32 = unsafe { *dir19_ptr.add((nr0 >> TBM_V4_DIR19_SHIFT) as usize) };
                let ne1: u32 = unsafe { *dir19_ptr.add((nr1 >> TBM_V4_DIR19_SHIFT) as usize) };
                let ne2: u32 = unsafe { *dir19_ptr.add((nr2 >> TBM_V4_DIR19_SHIFT) as usize) };
                let ne3: u32 = unsafe { *dir19_ptr.add((nr3 >> TBM_V4_DIR19_SHIFT) as usize) };
                let x0: u64 = unsafe {
                    *ext19_ptr.add(if (pe0 as i32) < 0 {
                        (pe0 & TBM_DIR19_PAYLOAD_MASK) as usize
                    } else {
                        0
                    })
                };
                let x1: u64 = unsafe {
                    *ext19_ptr.add(if (pe1 as i32) < 0 {
                        (pe1 & TBM_DIR19_PAYLOAD_MASK) as usize
                    } else {
                        0
                    })
                };
                let x2: u64 = unsafe {
                    *ext19_ptr.add(if (pe2 as i32) < 0 {
                        (pe2 & TBM_DIR19_PAYLOAD_MASK) as usize
                    } else {
                        0
                    })
                };
                let x3: u64 = unsafe {
                    *ext19_ptr.add(if (pe3 as i32) < 0 {
                        (pe3 & TBM_DIR19_PAYLOAD_MASK) as usize
                    } else {
                        0
                    })
                };
                if (((x0 | x1) | (x2 | x3)) as i64) >= 0 {
                    let ws: [u32; 4] = [
                        if (pe0 as i32) < 0 {
                            Self::eval_inline_leaf_v4_16(x0, pr0)
                        } else {
                            pe0
                        },
                        if (pe1 as i32) < 0 {
                            Self::eval_inline_leaf_v4_16(x1, pr1)
                        } else {
                            pe1
                        },
                        if (pe2 as i32) < 0 {
                            Self::eval_inline_leaf_v4_16(x2, pr2)
                        } else {
                            pe2
                        },
                        if (pe3 as i32) < 0 {
                            Self::eval_inline_leaf_v4_16(x3, pr3)
                        } else {
                            pe3
                        },
                    ];
                    unsafe {
                        Self::write_resolved_4(values, ws, dst.add(i));
                    }
                } else {
                    let lanes: [(u32, u32, u64); 4] = [
                        (pr0, pe0, x0),
                        (pr1, pe1, x1),
                        (pr2, pe2, x2),
                        (pr3, pe3, x3),
                    ];
                    let mut ws: [u32; 4] = [0; 4];
                    let mut k: usize = 0;
                    while k < 4 {
                        let (rk, e32, ek): (u32, u32, u64) = lanes[k];
                        ws[k] = if (e32 as i32) >= 0 {
                            e32
                        } else if (ek as i64) >= 0 {
                            Self::eval_inline_leaf_v4_16(ek, rk)
                        } else if Self::is_non_leaf_ext(ek) == 0 {
                            let leaf: &TbmLeafV4 = unsafe {
                                &*leaves_v4_ptr.add((ek & TBM_DIR_PAYLOAD_MASK) as usize)
                            };
                            let fb: u32 =
                                ((ek >> TBM_V4_LEAF_FB_SHIFT) & TBM_INLINE_VAL_MASK) as u32;
                            Self::eval_compact_leaf_v4(leaf, rk as u16, fb)
                        } else {
                            Self::resolve_v4_batch_slow_handle(arena, dir_l2_ptr, rk, ek)
                        };
                        k += 1;
                    }
                    unsafe {
                        Self::write_resolved_4(values, ws, dst.add(i));
                    }
                }
                pr0 = nr0;
                pr1 = nr1;
                pr2 = nr2;
                pr3 = nr3;
                pe0 = ne0;
                pe1 = ne1;
                pe2 = ne2;
                pe3 = ne3;
                let nr4: u32 = to_u32(unsafe { *items.get_unchecked(i + 12) });
                let nr5: u32 = to_u32(unsafe { *items.get_unchecked(i + 13) });
                let nr6: u32 = to_u32(unsafe { *items.get_unchecked(i + 14) });
                let nr7: u32 = to_u32(unsafe { *items.get_unchecked(i + 15) });
                let ne4: u32 = unsafe { *dir19_ptr.add((nr4 >> TBM_V4_DIR19_SHIFT) as usize) };
                let ne5: u32 = unsafe { *dir19_ptr.add((nr5 >> TBM_V4_DIR19_SHIFT) as usize) };
                let ne6: u32 = unsafe { *dir19_ptr.add((nr6 >> TBM_V4_DIR19_SHIFT) as usize) };
                let ne7: u32 = unsafe { *dir19_ptr.add((nr7 >> TBM_V4_DIR19_SHIFT) as usize) };
                let x4: u64 = unsafe {
                    *ext19_ptr.add(if (pe4 as i32) < 0 {
                        (pe4 & TBM_DIR19_PAYLOAD_MASK) as usize
                    } else {
                        0
                    })
                };
                let x5: u64 = unsafe {
                    *ext19_ptr.add(if (pe5 as i32) < 0 {
                        (pe5 & TBM_DIR19_PAYLOAD_MASK) as usize
                    } else {
                        0
                    })
                };
                let x6: u64 = unsafe {
                    *ext19_ptr.add(if (pe6 as i32) < 0 {
                        (pe6 & TBM_DIR19_PAYLOAD_MASK) as usize
                    } else {
                        0
                    })
                };
                let x7: u64 = unsafe {
                    *ext19_ptr.add(if (pe7 as i32) < 0 {
                        (pe7 & TBM_DIR19_PAYLOAD_MASK) as usize
                    } else {
                        0
                    })
                };
                if (((x4 | x5) | (x6 | x7)) as i64) >= 0 {
                    let ws: [u32; 4] = [
                        if (pe4 as i32) < 0 {
                            Self::eval_inline_leaf_v4_16(x4, pr4)
                        } else {
                            pe4
                        },
                        if (pe5 as i32) < 0 {
                            Self::eval_inline_leaf_v4_16(x5, pr5)
                        } else {
                            pe5
                        },
                        if (pe6 as i32) < 0 {
                            Self::eval_inline_leaf_v4_16(x6, pr6)
                        } else {
                            pe6
                        },
                        if (pe7 as i32) < 0 {
                            Self::eval_inline_leaf_v4_16(x7, pr7)
                        } else {
                            pe7
                        },
                    ];
                    unsafe {
                        Self::write_resolved_4(values, ws, dst.add(i + 4));
                    }
                } else {
                    let lanes: [(u32, u32, u64); 4] = [
                        (pr4, pe4, x4),
                        (pr5, pe5, x5),
                        (pr6, pe6, x6),
                        (pr7, pe7, x7),
                    ];
                    let mut ws: [u32; 4] = [0; 4];
                    let mut k: usize = 0;
                    while k < 4 {
                        let (rk, e32, ek): (u32, u32, u64) = lanes[k];
                        ws[k] = if (e32 as i32) >= 0 {
                            e32
                        } else if (ek as i64) >= 0 {
                            Self::eval_inline_leaf_v4_16(ek, rk)
                        } else if Self::is_non_leaf_ext(ek) == 0 {
                            let leaf: &TbmLeafV4 = unsafe {
                                &*leaves_v4_ptr.add((ek & TBM_DIR_PAYLOAD_MASK) as usize)
                            };
                            let fb: u32 =
                                ((ek >> TBM_V4_LEAF_FB_SHIFT) & TBM_INLINE_VAL_MASK) as u32;
                            Self::eval_compact_leaf_v4(leaf, rk as u16, fb)
                        } else {
                            Self::resolve_v4_batch_slow_handle(arena, dir_l2_ptr, rk, ek)
                        };
                        k += 1;
                    }
                    unsafe {
                        Self::write_resolved_4(values, ws, dst.add(i + 4));
                    }
                }
                pr4 = nr4;
                pr5 = nr5;
                pr6 = nr6;
                pr7 = nr7;
                pe4 = ne4;
                pe5 = ne5;
                pe6 = ne6;
                pe7 = ne7;
                i += 8;
            }
        } else if len >= stage * 2 + 8 {
            let dummy_leaf_v4: TbmLeafV4 = TbmLeafV4 {
                nets: [1; 4],
                masks: [0; 4],
                vals: [0; 4],
            };
            let has_leaves: bool = !leaves_v4.is_empty();
            let safe_leaves_v4_ptr: *const TbmLeafV4 = if has_leaves {
                leaves_v4_ptr
            } else {
                &dummy_leaf_v4 as *const TbmLeafV4
            };
            let mut ring_e: [u64; BATCH_PREFETCH_AHEAD] = [0u64; BATCH_PREFETCH_AHEAD];
            let mut p0: usize = 0;
            while p0 < stage {
                let raw: u32 = to_u32(unsafe { *items.get_unchecked(p0) });
                let e: u64 = unsafe { *dir_ptr.add((raw >> TBM_V4_DIR_SHIFT) as usize) };
                ring_e[p0] = e;
                if has_leaves {
                    let li: usize = if (e & TBM_DIR_TAG_MASK) == TBM_DIR_LEAF_TAG {
                        (e & TBM_DIR_PAYLOAD_MASK) as usize
                    } else {
                        0
                    };
                    unsafe {
                        IpCidrSet::prefetch_l1(safe_leaves_v4_ptr.add(li));
                    }
                }
                let pf_raw: u32 = to_u32(unsafe { *items.get_unchecked(p0 + stage) });
                unsafe {
                    IpCidrSet::prefetch_l1(dir_ptr.add((pf_raw >> TBM_V4_DIR_SHIFT) as usize));
                }
                p0 += 1;
            }
            let steady_end: usize = len - stage * 2;
            while i + 4 <= steady_end {
                let s0: usize = i & (BATCH_PREFETCH_AHEAD - 1);
                let r0: u32 = to_u32(unsafe { *items.get_unchecked(i) });
                let r1: u32 = to_u32(unsafe { *items.get_unchecked(i + 1) });
                let r2: u32 = to_u32(unsafe { *items.get_unchecked(i + 2) });
                let r3: u32 = to_u32(unsafe { *items.get_unchecked(i + 3) });
                let e0: u64 = ring_e[s0];
                let e1: u64 = ring_e[s0 + 1];
                let e2: u64 = ring_e[s0 + 2];
                let e3: u64 = ring_e[s0 + 3];
                let pf_base: usize = i + stage * 2;
                let pf0: u32 = to_u32(unsafe { *items.get_unchecked(pf_base) });
                let pf1: u32 = to_u32(unsafe { *items.get_unchecked(pf_base + 1) });
                let pf2: u32 = to_u32(unsafe { *items.get_unchecked(pf_base + 2) });
                let pf3: u32 = to_u32(unsafe { *items.get_unchecked(pf_base + 3) });
                unsafe {
                    IpCidrSet::prefetch_l1(dir_ptr.add((pf0 >> TBM_V4_DIR_SHIFT) as usize));
                    IpCidrSet::prefetch_l1(dir_ptr.add((pf1 >> TBM_V4_DIR_SHIFT) as usize));
                    IpCidrSet::prefetch_l1(dir_ptr.add((pf2 >> TBM_V4_DIR_SHIFT) as usize));
                    IpCidrSet::prefetch_l1(dir_ptr.add((pf3 >> TBM_V4_DIR_SHIFT) as usize));
                }
                let st_base: usize = i + stage;
                let nr0: u32 = to_u32(unsafe { *items.get_unchecked(st_base) });
                let nr1: u32 = to_u32(unsafe { *items.get_unchecked(st_base + 1) });
                let nr2: u32 = to_u32(unsafe { *items.get_unchecked(st_base + 2) });
                let nr3: u32 = to_u32(unsafe { *items.get_unchecked(st_base + 3) });
                let ne0: u64 = unsafe { *dir_ptr.add((nr0 >> TBM_V4_DIR_SHIFT) as usize) };
                let ne1: u64 = unsafe { *dir_ptr.add((nr1 >> TBM_V4_DIR_SHIFT) as usize) };
                let ne2: u64 = unsafe { *dir_ptr.add((nr2 >> TBM_V4_DIR_SHIFT) as usize) };
                let ne3: u64 = unsafe { *dir_ptr.add((nr3 >> TBM_V4_DIR_SHIFT) as usize) };
                ring_e[s0] = ne0;
                ring_e[s0 + 1] = ne1;
                ring_e[s0 + 2] = ne2;
                ring_e[s0 + 3] = ne3;
                if has_leaves {
                    let nli0: usize = if (ne0 as i64) < 0 {
                        (ne0 as u32) as usize
                    } else {
                        0
                    };
                    let nli1: usize = if (ne1 as i64) < 0 {
                        (ne1 as u32) as usize
                    } else {
                        0
                    };
                    let nli2: usize = if (ne2 as i64) < 0 {
                        (ne2 as u32) as usize
                    } else {
                        0
                    };
                    let nli3: usize = if (ne3 as i64) < 0 {
                        (ne3 as u32) as usize
                    } else {
                        0
                    };
                    unsafe {
                        IpCidrSet::prefetch_l1(safe_leaves_v4_ptr.wrapping_add(nli0));
                        IpCidrSet::prefetch_l1(safe_leaves_v4_ptr.wrapping_add(nli1));
                        IpCidrSet::prefetch_l1(safe_leaves_v4_ptr.wrapping_add(nli2));
                        IpCidrSet::prefetch_l1(safe_leaves_v4_ptr.wrapping_add(nli3));
                    }
                }
                let slow01: u64 = Self::is_non_leaf_ext(e0) | Self::is_non_leaf_ext(e1);
                let slow23: u64 = Self::is_non_leaf_ext(e2) | Self::is_non_leaf_ext(e3);
                let slow_any: u64 = slow01 | slow23;
                if slow_any == 0 {
                    let hs: [u32; 4] = [
                        Self::eval_inline_leaf_v4_16(e0, r0),
                        Self::eval_inline_leaf_v4_16(e1, r1),
                        Self::eval_inline_leaf_v4_16(e2, r2),
                        Self::eval_inline_leaf_v4_16(e3, r3),
                    ];
                    let ws: [u32; 4] = if has_leaves {
                        let li0: usize = if (e0 as i64) < 0 {
                            (e0 & TBM_DIR_PAYLOAD_MASK) as usize
                        } else {
                            0
                        };
                        let li1: usize = if (e1 as i64) < 0 {
                            (e1 & TBM_DIR_PAYLOAD_MASK) as usize
                        } else {
                            0
                        };
                        let li2: usize = if (e2 as i64) < 0 {
                            (e2 & TBM_DIR_PAYLOAD_MASK) as usize
                        } else {
                            0
                        };
                        let li3: usize = if (e3 as i64) < 0 {
                            (e3 & TBM_DIR_PAYLOAD_MASK) as usize
                        } else {
                            0
                        };
                        let [lf0, lf1, lf2, lf3]: [u32; 4] = Self::eval_compact_leaf_v4_4(
                            unsafe {
                                [
                                    &*safe_leaves_v4_ptr.add(li0),
                                    &*safe_leaves_v4_ptr.add(li1),
                                    &*safe_leaves_v4_ptr.add(li2),
                                    &*safe_leaves_v4_ptr.add(li3),
                                ]
                            },
                            [r0 as u16, r1 as u16, r2 as u16, r3 as u16],
                            [
                                ((e0 >> TBM_V4_LEAF_FB_SHIFT) & TBM_INLINE_VAL_MASK) as u32,
                                ((e1 >> TBM_V4_LEAF_FB_SHIFT) & TBM_INLINE_VAL_MASK) as u32,
                                ((e2 >> TBM_V4_LEAF_FB_SHIFT) & TBM_INLINE_VAL_MASK) as u32,
                                ((e3 >> TBM_V4_LEAF_FB_SHIFT) & TBM_INLINE_VAL_MASK) as u32,
                            ],
                        );
                        [
                            if (e0 as i64) < 0 { lf0 } else { hs[0] },
                            if (e1 as i64) < 0 { lf1 } else { hs[1] },
                            if (e2 as i64) < 0 { lf2 } else { hs[2] },
                            if (e3 as i64) < 0 { lf3 } else { hs[3] },
                        ]
                    } else {
                        hs
                    };
                    unsafe {
                        Self::write_resolved_4(values, ws, dst.add(i));
                    }
                } else {
                    Self::resolve_v4_quad_slow(
                        arena,
                        dir_l2_ptr,
                        leaves_v4_ptr,
                        values,
                        [(r0, e0), (r1, e1), (r2, e2), (r3, e3)],
                        unsafe { dst.add(i) },
                    );
                }
                i += 4;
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

    /// Prefetches the `/32`, flat `/48`, or L2/leaf/node target of an IPv6 root entry and returns a direct 32-bit slot pointer plus depth-48 flag.
    ///
    /// # Arguments
    ///
    /// - `*const u64` - Base pointer to L2/L3 sub-tables.
    /// - `*const u32` - Base pointer to 32-bit flat IPv6 `/32` tables.
    /// - `*const u32` - Base pointer to 32-bit flat IPv6 `/48` tables.
    /// - `*const TbmLeaf` - Base pointer to compact 4-route side-leaves.
    /// - `*const TbmNode` - Base pointer to Tree-Bitmap nodes.
    /// - `u64` - Root directory entry loaded from `dir[hi >> 48]`.
    /// - `u64` - Upper 64 bits of the IPv6 address.
    ///
    /// # Returns
    ///
    /// - `(*const u32, bool)` - Prefetched flat `/32` or `/48` slot pointer (or `&TBM_L32_FALLBACK_SENTINEL`) paired with a flag indicating depth-48 flat `/48` origin.
    #[inline(always)]
    unsafe fn prefetch_v6_stage1(
        dir_l2_ptr: *const u64,
        dir_l32_ptr: *const u32,
        dir_l48_flat_ptr: *const u32,
        leaves_ptr: *const TbmLeaf,
        nodes_ptr: *const TbmNode,
        e1: u64,
        hi: u64,
    ) -> (*const u32, bool) {
        if (e1 as i64) < 0 {
            if (e1 & TBM_DIR_NODE_FLAG) == 0 {
                if (e1 & TBM_DIR_LEAF_FLAG) != 0 {
                    if (e1 & TBM_DIR_L32_FLAT_FLAG) != 0 {
                        let off: usize = ((e1 & TBM_DIR_PAYLOAD_MASK) as usize)
                            * TBM_V6_L32_ENTRIES
                            + (((hi >> TBM_V6_L3_SHIFT) & 0xFFFF) as usize);
                        let ptr: *const u32 = unsafe { dir_l32_ptr.add(off) };
                        unsafe {
                            IpCidrSet::prefetch_l1(ptr);
                        }
                        return (ptr, false);
                    }
                    let exp_b2: u64 = (e1 >> TBM_DIR_L32_BYTE2_SHIFT) & TBM_V6_L2_INDEX_MASK;
                    let cur_b2: u64 = (hi >> TBM_V6_L2_SHIFT) & TBM_V6_L2_INDEX_MASK;
                    if cur_b2 == exp_b2 {
                        let off: usize = ((e1 & TBM_DIR_L32_L3_MASK) as usize) * TBM_V6_L2_ENTRIES
                            + (((hi >> TBM_V6_L3_SHIFT) & TBM_V6_L2_INDEX_MASK) as usize);
                        let e3: u64 = unsafe { *dir_l2_ptr.add(off) };
                        if (e3 & TBM_DIR_L32_FLAT_MASK) == TBM_DIR_L32_FLAT_TAG {
                            let foff: usize = ((e3 & TBM_DIR_PAYLOAD_MASK) as usize)
                                * TBM_V6_L32_ENTRIES
                                + (((hi >> TBM_V6_L48_SHIFT) & 0xFFFF) as usize);
                            let ptr: *const u32 = unsafe { dir_l48_flat_ptr.add(foff) };
                            unsafe {
                                IpCidrSet::prefetch_l1(ptr);
                            }
                            return (ptr, true);
                        }
                    }
                    return (&TBM_L32_FALLBACK_SENTINEL as *const u32, false);
                }
                let off: usize = ((e1 & TBM_DIR_PAYLOAD_MASK) as usize) * TBM_V6_L2_ENTRIES
                    + (((hi >> TBM_V6_L2_SHIFT) & TBM_V6_L2_INDEX_MASK) as usize);
                unsafe {
                    IpCidrSet::prefetch_l1(dir_l2_ptr.add(off));
                }
                return (&TBM_L32_FALLBACK_SENTINEL as *const u32, false);
            }
            let pf_ptr: *const u8 = if (e1 & TBM_DIR_LEAF_FLAG) != 0 {
                unsafe {
                    leaves_ptr
                        .add((e1 & TBM_DIR_PAYLOAD_MASK) as usize)
                        .cast::<u8>()
                }
            } else {
                unsafe {
                    nodes_ptr
                        .add((e1 & TBM_DIR_PAYLOAD_MASK) as usize)
                        .cast::<u8>()
                }
            };
            unsafe {
                IpCidrSet::prefetch_l1(pf_ptr);
            }
        }
        (&TBM_L32_FALLBACK_SENTINEL as *const u32, false)
    }

    /// Resolves four IPv6 batch entries containing at least one tagged non-direct handle via inline/compact leaves or slow trie walk.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Target IPv6 Tree-Bitmap trie.
    /// - `&[T]` - Input IPv6 items.
    /// - `usize` - Base item index for the four entries.
    /// - `[u32; 4]` - Four fetched `dir_l32` or `dir_l48_flat` entries.
    /// - `[bool; 4]` - Per-lane flag indicating whether the entry came from `dir_l48_flat` (depth 48).
    /// - `&F` - Conversion closure from `T` to host-order `u128`.
    /// - `*mut Option<&'a V>` - Destination pointer holding four writable slots.
    #[cold]
    #[inline(never)]
    fn resolve_v6_quad_tagged_cold<'a, T, F>(
        &'a self,
        items: &[T],
        base: usize,
        es: [u32; 4],
        is_l48: [bool; 4],
        to_u128: &F,
        dst: *mut Option<&'a V>,
    ) where
        T: Copy,
        F: Fn(T) -> u128,
    {
        let Self {
            nodes,
            pool,
            values,
            dir_l32_ext,
            leaves,
            ..
        } = self;
        let arena: TbmArena = (nodes.as_ptr(), pool.as_ptr(), leaves.as_ptr());
        let dir_l32_ext_ptr: *const u64 = dir_l32_ext.as_ptr();
        let leaves_ptr: *const TbmLeaf = leaves.as_ptr();
        let mut k: usize = 0;
        while k < 4 {
            let ce: u32 = es[k];
            let res: Option<&'a V> = if (ce as i32) >= 0 {
                Self::resolve_value(values, ce)
            } else if (ce & TBM_L32_LEAF_FLAG) == 0 {
                let ext: u64 =
                    unsafe { *dir_l32_ext_ptr.add((ce & TBM_L32_PAYLOAD_MASK) as usize) };
                let raw: u128 = to_u128(unsafe { *items.get_unchecked(base + k) });
                let hi: u64 = (raw >> 64) as u64;
                if is_l48[k] {
                    let lo: u64 = raw as u64;
                    let sub32: u32 = (((hi & 0xFFFF) as u32) << 16) | ((lo >> 48) as u32);
                    Self::resolve_v6_entry(
                        arena,
                        values,
                        (hi, lo),
                        sub32,
                        ext,
                        TBM_V6_L48_START_SHIFT,
                    )
                } else if (ext as i64) >= 0 {
                    Self::resolve_value(values, Self::eval_inline_leaf(ext, hi as u32))
                } else {
                    self.resolve_v6_batch_slow(arena, values, raw, ext)
                }
            } else if ce != TBM_L32_FALLBACK_SENTINEL {
                let raw: u128 = to_u128(unsafe { *items.get_unchecked(base + k) });
                let hi: u64 = (raw >> 64) as u64;
                let sub32: u32 = if is_l48[k] {
                    (((hi & 0xFFFF) as u32) << 16) | (((raw as u64) >> 48) as u32)
                } else {
                    hi as u32
                };
                let leaf: &TbmLeaf =
                    unsafe { &*leaves_ptr.add((ce & TBM_L32_PAYLOAD_MASK) as usize) };
                Self::resolve_value(values, Self::eval_compact_leaf(leaf, sub32))
            } else {
                let raw: u128 = to_u128(unsafe { *items.get_unchecked(base + k) });
                self.lookup_v6(raw)
            };
            unsafe {
                dst.add(k).write(res);
            }
            k += 1;
        }
    }

    /// Resolves a batch of IPv6 items into `out` using 32-bit direct `/16 -> /32` tables, flat `/48` tables, L4 `/48` tables, compact side-leaves, and a software-pipelined walker.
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
            values,
            dir,
            dir_v6_hot,
            dir_l2,
            dir_l32,
            dir_l32_ext,
            dir_l48_flat,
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
        let dir_v6_hot_ptr: *const u16 = dir_v6_hot.as_ptr();
        let dir_l2_ptr: *const u64 = dir_l2.as_ptr();
        let dir_l32_ptr: *const u32 = dir_l32.as_ptr();
        let dir_l48_flat_ptr: *const u32 = dir_l48_flat.as_ptr();
        let dummy_ext: u64 = 0;
        let dir_l32_ext_ptr: *const u64 = if dir_l32_ext.is_empty() {
            &dummy_ext as *const u64
        } else {
            dir_l32_ext.as_ptr()
        };
        let leaves_ptr: *const TbmLeaf = leaves.as_ptr();
        let nodes_ptr: *const TbmNode = nodes.as_ptr();
        let mut i: usize = 0;
        let ring_n: usize = TBM_INTERLEAVE_WIDTH;
        if len >= ring_n + 8 {
            let mut r_ptr: [*const u32; TBM_INTERLEAVE_WIDTH] =
                [&TBM_L32_FALLBACK_SENTINEL as *const u32; TBM_INTERLEAVE_WIDTH];
            let mut r_l48: [bool; TBM_INTERLEAVE_WIDTH] = [false; TBM_INTERLEAVE_WIDTH];
            let mut p0: usize = 0;
            while p0 < ring_n {
                let hi: u64 = (to_u128(unsafe { *items.get_unchecked(p0) }) >> 64) as u64;
                let slot16: usize = (hi >> TBM_V6_HI_DIR_SHIFT) as usize;
                let h1: u16 = unsafe { *dir_v6_hot_ptr.add(slot16) };
                let (ptr, is_l48): (*const u32, bool) = if h1 != 0 {
                    let ptr: *const u32 = unsafe {
                        dir_l32_ptr.add(
                            (((h1 - 1) as usize) << 16)
                                | (((hi >> TBM_V6_L3_SHIFT) & 0xFFFF) as usize),
                        )
                    };
                    unsafe {
                        IpCidrSet::prefetch_l1(ptr);
                    }
                    (ptr, false)
                } else {
                    let e1: u64 = unsafe { *dir_ptr.add(slot16) };
                    unsafe {
                        Self::prefetch_v6_stage1(
                            dir_l2_ptr,
                            dir_l32_ptr,
                            dir_l48_flat_ptr,
                            leaves_ptr,
                            nodes_ptr,
                            e1,
                            hi,
                        )
                    }
                };
                r_ptr[p0] = ptr;
                r_l48[p0] = is_l48;
                p0 += 1;
            }
            let steady_end: usize = len - ring_n;
            while i + 4 <= steady_end {
                let s_p: usize = i & (TBM_INTERLEAVE_WIDTH - 1);
                let cur_e0: u32 = unsafe { *r_ptr[s_p] };
                let cur_e1: u32 = unsafe { *r_ptr[s_p + 1] };
                let cur_e2: u32 = unsafe { *r_ptr[s_p + 2] };
                let cur_e3: u32 = unsafe { *r_ptr[s_p + 3] };
                let cur_l48: [bool; 4] =
                    [r_l48[s_p], r_l48[s_p + 1], r_l48[s_p + 2], r_l48[s_p + 3]];
                let st0_base: usize = i + ring_n;
                let n_hi0: u64 = (to_u128(unsafe { *items.get_unchecked(st0_base) }) >> 64) as u64;
                let n_hi1: u64 =
                    (to_u128(unsafe { *items.get_unchecked(st0_base + 1) }) >> 64) as u64;
                let n_hi2: u64 =
                    (to_u128(unsafe { *items.get_unchecked(st0_base + 2) }) >> 64) as u64;
                let n_hi3: u64 =
                    (to_u128(unsafe { *items.get_unchecked(st0_base + 3) }) >> 64) as u64;
                let sl0: usize = (n_hi0 >> TBM_V6_HI_DIR_SHIFT) as usize;
                let sl1: usize = (n_hi1 >> TBM_V6_HI_DIR_SHIFT) as usize;
                let sl2: usize = (n_hi2 >> TBM_V6_HI_DIR_SHIFT) as usize;
                let sl3: usize = (n_hi3 >> TBM_V6_HI_DIR_SHIFT) as usize;
                let n_h0: u16 = unsafe { *dir_v6_hot_ptr.add(sl0) };
                let n_h1: u16 = unsafe { *dir_v6_hot_ptr.add(sl1) };
                let n_h2: u16 = unsafe { *dir_v6_hot_ptr.add(sl2) };
                let n_h3: u16 = unsafe { *dir_v6_hot_ptr.add(sl3) };
                if n_h0.min(n_h1).min(n_h2.min(n_h3)) != 0 {
                    let np0: *const u32 = unsafe {
                        dir_l32_ptr.add(
                            (((n_h0 - 1) as usize) << 16)
                                | (((n_hi0 >> TBM_V6_L3_SHIFT) & 0xFFFF) as usize),
                        )
                    };
                    let np1: *const u32 = unsafe {
                        dir_l32_ptr.add(
                            (((n_h1 - 1) as usize) << 16)
                                | (((n_hi1 >> TBM_V6_L3_SHIFT) & 0xFFFF) as usize),
                        )
                    };
                    let np2: *const u32 = unsafe {
                        dir_l32_ptr.add(
                            (((n_h2 - 1) as usize) << 16)
                                | (((n_hi2 >> TBM_V6_L3_SHIFT) & 0xFFFF) as usize),
                        )
                    };
                    let np3: *const u32 = unsafe {
                        dir_l32_ptr.add(
                            (((n_h3 - 1) as usize) << 16)
                                | (((n_hi3 >> TBM_V6_L3_SHIFT) & 0xFFFF) as usize),
                        )
                    };
                    r_ptr[s_p] = np0;
                    r_ptr[s_p + 1] = np1;
                    r_ptr[s_p + 2] = np2;
                    r_ptr[s_p + 3] = np3;
                    r_l48[s_p] = false;
                    r_l48[s_p + 1] = false;
                    r_l48[s_p + 2] = false;
                    r_l48[s_p + 3] = false;
                    unsafe {
                        IpCidrSet::prefetch_l1(np0);
                        IpCidrSet::prefetch_l1(np1);
                        IpCidrSet::prefetch_l1(np2);
                        IpCidrSet::prefetch_l1(np3);
                    }
                } else {
                    let n_e0: u64 = unsafe { *dir_ptr.add(sl0) };
                    let n_e1: u64 = unsafe { *dir_ptr.add(sl1) };
                    let n_e2: u64 = unsafe { *dir_ptr.add(sl2) };
                    let n_e3: u64 = unsafe { *dir_ptr.add(sl3) };
                    let (p0, l0): (*const u32, bool) = unsafe {
                        Self::prefetch_v6_stage1(
                            dir_l2_ptr,
                            dir_l32_ptr,
                            dir_l48_flat_ptr,
                            leaves_ptr,
                            nodes_ptr,
                            n_e0,
                            n_hi0,
                        )
                    };
                    let (p1, l1): (*const u32, bool) = unsafe {
                        Self::prefetch_v6_stage1(
                            dir_l2_ptr,
                            dir_l32_ptr,
                            dir_l48_flat_ptr,
                            leaves_ptr,
                            nodes_ptr,
                            n_e1,
                            n_hi1,
                        )
                    };
                    let (p2, l2): (*const u32, bool) = unsafe {
                        Self::prefetch_v6_stage1(
                            dir_l2_ptr,
                            dir_l32_ptr,
                            dir_l48_flat_ptr,
                            leaves_ptr,
                            nodes_ptr,
                            n_e2,
                            n_hi2,
                        )
                    };
                    let (p3, l3): (*const u32, bool) = unsafe {
                        Self::prefetch_v6_stage1(
                            dir_l2_ptr,
                            dir_l32_ptr,
                            dir_l48_flat_ptr,
                            leaves_ptr,
                            nodes_ptr,
                            n_e3,
                            n_hi3,
                        )
                    };
                    r_ptr[s_p] = p0;
                    r_ptr[s_p + 1] = p1;
                    r_ptr[s_p + 2] = p2;
                    r_ptr[s_p + 3] = p3;
                    r_l48[s_p] = l0;
                    r_l48[s_p + 1] = l1;
                    r_l48[s_p + 2] = l2;
                    r_l48[s_p + 3] = l3;
                }
                let cur_lo: u32 = cur_e0 | cur_e1;
                let cur_hi: u32 = cur_e2 | cur_e3;
                let cur_or: u32 = cur_lo | cur_hi;
                if (cur_or as i32) >= 0 {
                    unsafe {
                        Self::write_resolved_4(
                            values,
                            [cur_e0, cur_e1, cur_e2, cur_e3],
                            dst.add(i),
                        );
                    }
                } else {
                    let leaf_lo: u32 = (cur_e0 & TBM_L32_LEAF_FLAG) | (cur_e1 & TBM_L32_LEAF_FLAG);
                    let leaf_hi: u32 = (cur_e2 & TBM_L32_LEAF_FLAG) | (cur_e3 & TBM_L32_LEAF_FLAG);
                    let leaf_any: u32 = leaf_lo | leaf_hi;
                    if leaf_any == 0 {
                        let x0: u64 = unsafe {
                            *dir_l32_ext_ptr.add(if (cur_e0 as i32) < 0 {
                                (cur_e0 & TBM_L32_PAYLOAD_MASK) as usize
                            } else {
                                0
                            })
                        };
                        let x1: u64 = unsafe {
                            *dir_l32_ext_ptr.add(if (cur_e1 as i32) < 0 {
                                (cur_e1 & TBM_L32_PAYLOAD_MASK) as usize
                            } else {
                                0
                            })
                        };
                        let x2: u64 = unsafe {
                            *dir_l32_ext_ptr.add(if (cur_e2 as i32) < 0 {
                                (cur_e2 & TBM_L32_PAYLOAD_MASK) as usize
                            } else {
                                0
                            })
                        };
                        let x3: u64 = unsafe {
                            *dir_l32_ext_ptr.add(if (cur_e3 as i32) < 0 {
                                (cur_e3 & TBM_L32_PAYLOAD_MASK) as usize
                            } else {
                                0
                            })
                        };
                        let x_lo: u64 = x0 | x1;
                        let x_hi: u64 = x2 | x3;
                        if ((x_lo | x_hi) as i64) >= 0 {
                            let ws: [u32; 4] = [
                                if (cur_e0 as i32) < 0 {
                                    let raw: u128 = to_u128(unsafe { *items.get_unchecked(i) });
                                    let hi: u64 = (raw >> 64) as u64;
                                    let sub: u32 = if cur_l48[0] {
                                        (((hi & 0xFFFF) as u32) << 16)
                                            | (((raw as u64) >> 48) as u32)
                                    } else {
                                        hi as u32
                                    };
                                    Self::eval_inline_leaf(x0, sub)
                                } else {
                                    cur_e0
                                },
                                if (cur_e1 as i32) < 0 {
                                    let raw: u128 = to_u128(unsafe { *items.get_unchecked(i + 1) });
                                    let hi: u64 = (raw >> 64) as u64;
                                    let sub: u32 = if cur_l48[1] {
                                        (((hi & 0xFFFF) as u32) << 16)
                                            | (((raw as u64) >> 48) as u32)
                                    } else {
                                        hi as u32
                                    };
                                    Self::eval_inline_leaf(x1, sub)
                                } else {
                                    cur_e1
                                },
                                if (cur_e2 as i32) < 0 {
                                    let raw: u128 = to_u128(unsafe { *items.get_unchecked(i + 2) });
                                    let hi: u64 = (raw >> 64) as u64;
                                    let sub: u32 = if cur_l48[2] {
                                        (((hi & 0xFFFF) as u32) << 16)
                                            | (((raw as u64) >> 48) as u32)
                                    } else {
                                        hi as u32
                                    };
                                    Self::eval_inline_leaf(x2, sub)
                                } else {
                                    cur_e2
                                },
                                if (cur_e3 as i32) < 0 {
                                    let raw: u128 = to_u128(unsafe { *items.get_unchecked(i + 3) });
                                    let hi: u64 = (raw >> 64) as u64;
                                    let sub: u32 = if cur_l48[3] {
                                        (((hi & 0xFFFF) as u32) << 16)
                                            | (((raw as u64) >> 48) as u32)
                                    } else {
                                        hi as u32
                                    };
                                    Self::eval_inline_leaf(x3, sub)
                                } else {
                                    cur_e3
                                },
                            ];
                            unsafe {
                                Self::write_resolved_4(values, ws, dst.add(i));
                            }
                        } else {
                            self.resolve_v6_quad_tagged_cold(
                                items,
                                i,
                                [cur_e0, cur_e1, cur_e2, cur_e3],
                                cur_l48,
                                &to_u128,
                                unsafe { dst.add(i) },
                            );
                        }
                    } else {
                        self.resolve_v6_quad_tagged_cold(
                            items,
                            i,
                            [cur_e0, cur_e1, cur_e2, cur_e3],
                            cur_l48,
                            &to_u128,
                            unsafe { dst.add(i) },
                        );
                    }
                }
                i += 4;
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
        let Self { dir_v4_hot, .. } = self;
        if !dir_v4_hot.is_empty() {
            unsafe {
                IpCidrSet::prefetch_l1(dir_v4_hot.as_ptr().add((raw >> TBM_V4_DIR_SHIFT) as usize));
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
        let Self { dir_v6_hot, .. } = self;
        if !dir_v6_hot.is_empty() {
            let hi: u64 = (raw >> 64) as u64;
            unsafe {
                IpCidrSet::prefetch_l1(
                    dir_v6_hot
                        .as_ptr()
                        .add((hi >> TBM_V6_HI_DIR_SHIFT) as usize),
                );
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
