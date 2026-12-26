/// Default number of virtual nodes per unit of node weight on a [`ConsistentHashRing`].
pub const DEFAULT_VIRTUAL_NODES: usize = 128;

/// Lookahead distance for prefetching Eytzinger bucket roots in batch ring lookups.
pub(crate) const RING_BATCH_BUCKET_PREFETCH: usize = 16;
