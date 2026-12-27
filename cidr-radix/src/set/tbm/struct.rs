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

/// Compact 32-byte IPv4 side-leaf storing up to 4 deeper routes (`<= 16` extra bits) sorted longest-prefix first.
#[repr(C, align(32))]
#[derive(Clone, Copy, Debug)]
pub(crate) struct TbmLeafV4 {
    /// MSB-aligned 16-bit masked sub-prefix network addresses (`1` with mask `0` marks an unused slot).
    pub(crate) nets: [u16; 4],
    /// 16-bit prefix masks matching `nets` (`0` for unused slots).
    pub(crate) masks: [u16; 4],
    /// Priority-tagged route handles (`val_id + 1`) matching `nets` (inherited fallback lives in the 64-bit `dir` entry).
    pub(crate) vals: [u32; 4],
}

/// Cache-line-aligned 64-byte compact side-leaf storing up to 4 deeper routes (`<= 32` extra bits) sorted longest-prefix first.
#[repr(C, align(64))]
#[derive(Clone, Copy, Debug)]
pub(crate) struct TbmLeaf {
    /// MSB-aligned 32-bit masked sub-prefix network addresses (`1` with mask `0` marks an unused slot).
    pub(crate) nets: [u32; 4],
    /// 32-bit prefix masks matching `nets` (`0` for unused slots).
    pub(crate) masks: [u32; 4],
    /// Route handles (`val_id + 1`) matching `nets`.
    pub(crate) vals: [u32; 4],
    /// Inherited covering route handle (`val_id + 1`, or `0`) when none of the 4 routes match.
    pub(crate) fallback: u32,
}

/// Arena-backed 4-bit stride Tree-Bitmap with a 64-bit inline-leaf DIR-16 root, compact side-leaves, and L2/L3 sub-tables.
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
    /// 64-bit direct root table (512 KiB) packing direct/inline single-leaf prefixes (`>= 0`), L2 sub-tables (`10`), `TbmNode` walks (`110`), or `TbmLeaf` side-leaves (`111`).
    pub(crate) dir: Vec<u64>,
    /// Lazily materialized 19-bit 32-bit IPv4 expanded batch directory (2 MiB) storing direct handles (`>= 0`) or `dir_v4_19_ext` indices (`< 0`).
    pub(crate) dir_v4_19: Vec<u32>,
    /// Compact 64-bit overflow entries referenced by tagged `dir_v4_19` slots (inline single-route, `TbmLeafV4`, L2, or `TbmNode`).
    pub(crate) dir_v4_19_ext: Vec<u64>,
    /// Recycled slot indices into `dir_v4_19_ext`.
    pub(crate) free_dir_v4_19_ext: Vec<u32>,
    /// 16-bit L1/L2-resident IPv4 fast-path tag table (128 KiB) storing direct-leaf handles (`< 0x8000`) or `TBM_V4_HOT_EXT_FLAG` for cold `dir` lookup.
    pub(crate) dir_v4_hot: Vec<u16>,
    /// 16-bit L1/L2-resident IPv6 fast-path tag table (128 KiB) storing `l32_idx + 1` (`1..=65535`) for flat `/32` tables or `0` for `dir` fallback.
    pub(crate) dir_v6_hot: Vec<u16>,
    /// 64-bit 256-entry L2/L3 sub-tables (2 KiB each) packing direct/inline single-leaf prefixes, nested IPv6 L3 tables, `TbmNode` walks, or `TbmLeaf` side-leaves.
    pub(crate) dir_l2: Vec<u64>,
    /// Recycled L2/L3 sub-table slot indices.
    pub(crate) free_l2: Vec<u32>,
    /// 32-bit 65536-entry flat IPv6 `/32` direct tables (256 KiB each) storing direct route handles (`>= 0`), `TbmLeaf` indices (`11`), or `dir_l32_ext` indices (`10`).
    pub(crate) dir_l32: Vec<u32>,
    /// Recycled flat IPv6 `/32` direct table slot indices.
    pub(crate) free_l32: Vec<u32>,
    /// Overflow 64-bit entries referenced by tagged 32-bit `dir_l32` slots (`inline single-route`, `dir_l48`, or `TbmNode`).
    pub(crate) dir_l32_ext: Vec<u64>,
    /// Recycled slot indices into `dir_l32_ext`.
    pub(crate) free_l32_ext: Vec<u32>,
    /// 64-bit 256-entry IPv6 L4 `/48` direct sub-tables (2 KiB each) bypassing `TbmLeaf` indirection for dense `/48../64` prefixes.
    pub(crate) dir_l48: Vec<u64>,
    /// Recycled IPv6 L4 `/48` direct sub-table slot indices.
    pub(crate) free_l48: Vec<u32>,
    /// 32-bit 65536-entry flat IPv6 `/48` direct tables (256 KiB each) accelerating dense multi-`/40` `/32` blocks in one array load.
    pub(crate) dir_l48_flat: Vec<u32>,
    /// Recycled flat IPv6 `/48` direct table slot indices.
    pub(crate) free_l48_flat: Vec<u32>,
    /// Cache-line-aligned 64-byte compact 4-route side-leaf arena eliminating L2 bloat and multi-hop pointer chases.
    pub(crate) leaves: Vec<TbmLeaf>,
    /// Recycled compact side-leaf slot indices.
    pub(crate) free_leaves: Vec<u32>,
    /// Compact 32-byte IPv4 3-route side-leaf arena with branchless slot-3 fallback.
    pub(crate) leaves_v4: Vec<TbmLeafV4>,
    /// Recycled IPv4 compact side-leaf slot indices.
    pub(crate) free_leaves_v4: Vec<u32>,
    /// Number of active routes stored in this trie.
    pub(crate) len: usize,
    /// Number of entries in `dir_v4_hot` currently marked with `TBM_V4_HOT_EXT_FLAG`.
    pub(crate) dir_v4_hot_ext_count: u32,
}
