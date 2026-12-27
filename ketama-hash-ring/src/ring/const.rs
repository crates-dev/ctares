/// Default number of virtual nodes per unit of node weight on a [`ConsistentHashRing`].
pub const DEFAULT_VIRTUAL_NODES: usize = 128;

/// Lookahead distance for prefetching bucket data in batch ring lookups.
pub(crate) const RING_BATCH_BUCKET_PREFETCH: usize = 32;

/// Stage-1 pipeline depth for 2-stage radix-header + packed-payload prefetching in batch ring lookups.
pub(crate) const RING_BATCH_STAGE_PREFETCH: usize = 16;

/// Right shift extracting the top 10 MSB radix bucket index for ring rebuild bucket sort.
pub(crate) const RING_REBUILD_RADIX_SHIFT: u32 = 54;

/// Number of MSB radix buckets (`1 << 10`) used during large ring rebuilds.
pub(crate) const RING_REBUILD_RADIX_BUCKETS: usize = 1024;

/// Minimum virtual-node count activating 10-bit MSB radix bucket sort in [`ConsistentHashRing::rebuild_ring`].
pub(crate) const RING_REBUILD_RADIX_THRESHOLD: usize = 1024;
