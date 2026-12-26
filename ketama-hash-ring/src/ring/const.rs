/// Default number of virtual nodes per unit of node weight on a [`ConsistentHashRing`].
pub const DEFAULT_VIRTUAL_NODES: usize = 128;

/// Stack chunk size used to amortize key hashing and software prefetching in batch routing.
pub(crate) const RING_BATCH_CHUNK: usize = 64;

/// Lookahead distance for prefetching Eytzinger bucket roots in batch ring lookups.
pub(crate) const RING_BATCH_BUCKET_PREFETCH: usize = 16;
