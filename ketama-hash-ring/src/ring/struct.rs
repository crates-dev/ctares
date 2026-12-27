use super::*;

/// Metadata for one physical node stored separately from hot payloads in [`ConsistentHashRing`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RingNodeMeta {
    /// Unique stable identifier used to hash virtual replicas.
    pub(crate) id: String,
    /// Relative weight (`>= 1`) scaling virtual node count.
    pub(crate) weight: usize,
}

/// Weighted Ketama virtual-node consistent hash ring with L1 radix-indexed packed Eytzinger lookup.
#[derive(Clone, Debug)]
pub struct ConsistentHashRing<N> {
    /// Virtual nodes per unit of weight.
    pub(crate) virtual_nodes: usize,
    /// Cold physical node metadata (`id`, `weight`) parallel to `values`.
    pub(crate) node_meta: Vec<RingNodeMeta>,
    /// O(1) map from physical node identifier to index in `node_meta` and `values`.
    pub(crate) node_index: HashMap<String, usize>,
    /// Hot contiguous physical node payloads indexed by compact `u32`.
    pub(crate) values: Vec<N>,
    /// Sorted contiguous virtual-node hash points.
    pub(crate) ring_hashes: Vec<u64>,
    /// Parallel compact `u32` physical node index for each virtual point.
    pub(crate) ring_nodes: Vec<u32>,
    /// Packed `(hash << 12) | node_idx` ring entries with a trailing wrap-around sentinel (`values.len() <= 4096`).
    pub(crate) ring_packed: Vec<u64>,
    /// Compact 32-bit `(key20 << 12) | node_idx` ring entries with a trailing wrap-around sentinel (`values.len() <= 4096`).
    pub(crate) ring_packed32: Vec<u32>,
    /// Single-lookup 32-bit inline radix table (`>= 0`: `(key7 << 24) | (node_gt << 12) | node_le` for buckets with `<= 1` vnode; `< 0`: `(1 << 31) | (count << 24) | lo` overflow).
    pub(crate) radix_inline: Vec<u32>,
    /// Per-radix-bucket 1-indexed Eytzinger BFS keys (`(hash << 12) | node_idx` when `values.len() <= 4096`, else raw `hash`).
    pub(crate) eytzinger_keys: Vec<u64>,
    /// Fallback physical node index parallel to `eytzinger_keys` (populated only when `values.len() > 4096`).
    pub(crate) eytzinger_nodes: Vec<u32>,
    /// Original sorted ring slot index parallel to `eytzinger_keys` for clockwise replica walks.
    pub(crate) eytzinger_slots: Vec<u32>,
    /// Adaptive L1-resident prefix offset table (`4097` or `16385` entries) narrowing searches by `target >> radix_shift`.
    pub(crate) radix_offsets: Vec<u32>,
    /// Right-shift bit count (`52` for 12-bit radix, `50` for 14-bit radix on large rings).
    pub(crate) radix_shift: u32,
}
