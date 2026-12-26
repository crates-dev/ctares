use super::*;

/// Radix-indexed, interval-coalesced IPv4/IPv6 CIDR set for O(1)/O(log k) membership lookup.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IpCidrSet {
    /// Sorted, disjoint, coalesced IPv4 `[start, end]` ranges.
    pub(crate) v4_ranges: Vec<(u32, u32)>,
    /// Adaptive L2 sub-tables backing dense IPv4 `/8` buckets.
    pub(crate) v4_sub_buckets: Vec<u64>,
    /// Fast-path flag indicating full `0.0.0.0/0` coverage.
    pub(crate) v4_any: bool,
    /// Common upper-64-bit prefix value for the single-level IPv6 fast table.
    pub(crate) v6_fast_prefix_val: u64,
    /// Common upper-64-bit prefix mask for the single-level IPv6 fast table.
    pub(crate) v6_fast_prefix_mask: u64,
    /// Inline host mask below the indexed stride bits in the IPv6 fast table.
    pub(crate) v6_fast_rem_mask: u64,
    /// Right shift extracting the table index from the IPv6 upper 64 bits.
    pub(crate) v6_fast_shift: u32,
    /// Power-of-two index mask (`table.len() - 1`) for the IPv6 fast table.
    pub(crate) v6_fast_mask: usize,
    /// Single-level branchless IPv6 lookup table (non-empty when all prefixes are `<= /64` within 42 varying bits or `::/0`).
    pub(crate) v6_fast_table: Vec<u64>,
    /// Sorted, disjoint, coalesced IPv6 `[start, end]` ranges.
    pub(crate) v6_ranges: Vec<(u128, u128)>,
    /// Fixed 256-entry `/8` radix directory for IPv6 ranges (`None` when empty or wildcard).
    pub(crate) v6_buckets: RadixBuckets,
    /// Common-prefix adaptive sub-table descriptors `(prefix_val, prefix_mask, shift_and_mask, offset)`.
    pub(crate) v6_sub_meta: Vec<V6SubTableMeta>,
    /// Adaptive L2 sub-tables backing dense IPv6 `/8` buckets.
    pub(crate) v6_sub_buckets: Vec<u64>,
    /// Fast-path flag indicating full `::/0` coverage.
    pub(crate) v6_any: bool,
    /// Inline 256-entry `/8` radix directory for IPv4 ranges (placed last to keep hot metadata in the first cache lines).
    pub(crate) v4_buckets: V4RadixBuckets,
}

/// Incremental builder for constructing an optimized `IpCidrSet`.
#[derive(Clone, Debug, Default)]
pub struct IpCidrSetBuilder {
    /// Unsorted raw IPv4 `[start, end]` intervals collected prior to coalescing.
    pub(crate) v4_raw: Vec<(u32, u32)>,
    /// Unsorted raw IPv6 `[start, end]` intervals collected prior to coalescing.
    pub(crate) v6_raw: Vec<(u128, u128)>,
}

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

/// Arena-backed 4-bit stride Tree-Bitmap with a DIR-16 root and optional IPv6 DIR-16+8 L2 sub-tables.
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
    /// Compact 32-bit direct root table (256 KiB) packing leaf `best_val_plus_one`, `TBM_DIR_NODE_FLAG | node_idx`, or `TBM_DIR_L2_FLAG | l2_idx`.
    pub(crate) dir: Vec<u32>,
    /// Compact 32-bit 256-entry L2/L3 sub-tables (1 KiB each) backing dense `/16` and IPv6 `/24` buckets.
    pub(crate) dir_l2: Vec<u32>,
    /// Recycled L2 `/24` sub-table slot indices.
    pub(crate) free_l2: Vec<u32>,
    /// Number of active routes stored in this trie.
    pub(crate) len: usize,
}

/// Longest-prefix-match (LPM) IPv4/IPv6 CIDR routing map backed by a multi-bit Tree-Bitmap.
#[derive(Clone, Debug)]
pub struct IpCidrMap<V> {
    /// IPv4 Tree-Bitmap trie accelerated by a 16-bit flat direct root table.
    pub(crate) v4: TbmTrie<V>,
    /// IPv6 Tree-Bitmap trie accelerated by a 16-bit flat direct root table.
    pub(crate) v6: TbmTrie<V>,
}
