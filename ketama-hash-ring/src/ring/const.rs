/// Default number of virtual nodes per unit of node weight on a [`ConsistentHashRing`].
pub const DEFAULT_VIRTUAL_NODES: usize = 128;

/// Lookahead distance for prefetching bucket data in batch ring lookups.
pub(crate) const RING_BATCH_BUCKET_PREFETCH: usize = 32;

/// Stage-1 pipeline depth for 2-stage radix-header + packed-payload prefetching in batch ring lookups.
pub(crate) const RING_BATCH_STAGE_PREFETCH: usize = 16;
