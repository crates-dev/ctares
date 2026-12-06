/// One physical node entry stored in a [`ConsistentHashRing`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RingNode<N> {
    /// Unique stable identifier used to hash virtual replicas.
    pub(crate) id: String,
    /// Relative weight (`>= 1`) scaling virtual node count.
    pub(crate) weight: usize,
    /// User-supplied node value.
    pub(crate) value: N,
}

/// Weighted Ketama virtual-node consistent hash ring with L1 radix-indexed lookup.
#[derive(Clone, Debug)]
pub struct ConsistentHashRing<N> {
    /// Virtual nodes per unit of weight.
    pub(crate) virtual_nodes: usize,
    /// Physical nodes indexed by compact `u32`.
    pub(crate) nodes: Vec<RingNode<N>>,
    /// Sorted contiguous virtual-node hash points.
    pub(crate) ring_hashes: Vec<u64>,
    /// Parallel compact `u32` physical node index for each virtual point.
    pub(crate) ring_nodes: Vec<u32>,
    /// 1025-entry prefix offset table narrowing searches by `target >> 54` to O(1) scan.
    pub(crate) radix_offsets: Vec<u32>,
}
