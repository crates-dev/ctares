/// Compact 16-byte 4-bit stride Tree-Bitmap node indexed by hardware popcount with inline single-entry fast paths.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TbmNode {
    /// 15-bit internal prefix bitmap covering sub-prefix lengths `0..=3`.
    pub(crate) internal_bitmap: u16,
    /// 16-bit external child bitmap indicating populated 4-bit nibble children.
    pub(crate) child_bitmap: u16,
    /// Inline value slot handle when `internal_bitmap.count_ones() == 1`, else offset into `TbmTrie::pool`.
    pub(crate) val_slot: u32,
    /// Inline child node index when `child_bitmap.count_ones() == 1`, else offset into `TbmTrie::pool`.
    pub(crate) child_slot: u32,
    /// Inherited best route handle (`val_id + 1`) from ancestors strictly above this node when referenced from a 32-bit direct table entry.
    pub(crate) dir_best: u32,
}

/// Arena-backed 4-bit stride Tree-Bitmap with a 64-bit inline-leaf DIR-16 root and L2/L3 sub-tables.
#[derive(Clone, Debug)]
pub(crate) struct TbmTrie<V> {
    /// Compact 16-byte Tree-Bitmap node arena (index `0` is always the root when non-empty).
    pub(crate) nodes: Vec<TbmNode>,
    /// Flat power-of-two slab pool storing packed `u32` value/child arrays for multi-entry nodes.
    pub(crate) pool: Vec<u32>,
    /// Recycled pool block offsets grouped by power-of-two capacity class (`2, 4, 8, 16`).
    pub(crate) free_pool: [Vec<u32>; 4],
    /// Value storage indexed by compact `u32` handles stored in `TbmNode`.
    pub(crate) values: Vec<Option<V>>,
    /// Recycled empty value slot indices.
    pub(crate) free_values: Vec<u32>,
    /// Recycled pruned node indices.
    pub(crate) free_nodes: Vec<u32>,
    /// 64-bit direct root table (512 KiB) packing direct/inline single-leaf prefixes (`>= 0`), L2 sub-tables (`bit 63`), or `TbmNode` walks (`bits 63..62`).
    pub(crate) dir: Vec<u64>,
    /// 64-bit 256-entry L2/L3 sub-tables (2 KiB each) packing direct/inline single-leaf prefixes, nested IPv6 L3 tables, or `TbmNode` walks.
    pub(crate) dir_l2: Vec<u64>,
    /// Recycled L2/L3 sub-table slot indices.
    pub(crate) free_l2: Vec<u32>,
    /// Number of active routes stored in this trie.
    pub(crate) len: usize,
}
