/// Number of fixed ring buckets in the lock-free sliding window (`2^4 = 16`).
pub(crate) const SLIDING_WINDOW_BUCKETS: usize = 16;

/// Bitmask mapping a bucket epoch to a ring slot in `0..16`.
pub(crate) const SLIDING_WINDOW_MASK: usize = SLIDING_WINDOW_BUCKETS - 1;

/// Right-shift converting a bucket epoch into its ring wrap cycle (`epoch >> 4`).
pub(crate) const SLIDING_WINDOW_SHIFT: u32 = 4;

/// Bit width reserved for the per-bucket saturating counter (`67,108,863` per bucket).
pub(crate) const BUCKET_COUNT_BITS: u32 = 26;

/// Bitmask extracting the 26-bit counter from a packed bucket word.
pub(crate) const BUCKET_COUNT_MASK: u64 = (1u64 << BUCKET_COUNT_BITS) - 1;

/// Bit width reserved for the sliding-window wrap cycle inside the bucket tag.
pub(crate) const BUCKET_CYCLE_BITS: u32 = 28;

/// Bitmask extracting the 28-bit cycle from a bucket tag.
pub(crate) const BUCKET_CYCLE_MASK: u64 = (1u64 << BUCKET_CYCLE_BITS) - 1;

/// Half-ring threshold for monotonic modular cycle comparison.
pub(crate) const BUCKET_CYCLE_HALF: u64 = 1u64 << (BUCKET_CYCLE_BITS - 1);

/// Bit width reserved for the breaker generation inside the bucket tag.
pub(crate) const BUCKET_GEN_BITS: u32 = 10;

/// Bitmask extracting the 10-bit generation tag.
pub(crate) const BUCKET_GEN_MASK: u64 = (1u64 << BUCKET_GEN_BITS) - 1;

/// Highest ring-bucket index (`15`) used to detect full-window saturation.
pub(crate) const SLIDING_WINDOW_LAST_SLOT: u64 = (SLIDING_WINDOW_BUCKETS - 1) as u64;

/// Half-ring threshold for monotonic modular generation comparison.
pub(crate) const BUCKET_GEN_HALF: u64 = 1u64 << (BUCKET_GEN_BITS - 1);

/// Number of thread-affinity stripe groups preventing cross-core cache-line bouncing.
pub(crate) const SUCCESS_THREAD_GROUPS: usize = 8;

/// Bitmask selecting one of the eight thread-affinity stripe groups (`0..8`).
pub(crate) const SUCCESS_THREAD_GROUP_MASK: usize = SUCCESS_THREAD_GROUPS - 1;

/// Left-shift converting a thread-affinity group index into its 4-lane stripe base offset.
pub(crate) const SUCCESS_STRIPE_SHIFT: u32 = 2;

/// Number of cache-line-isolated ILP lanes per thread group (`2^2 = 4`).
pub(crate) const SUCCESS_STRIPE_COUNT: usize = 4;

/// Mask selecting one of the four ILP lanes within a thread group (`0..4`).
pub(crate) const SUCCESS_STRIPE_MASK: usize = SUCCESS_STRIPE_COUNT - 1;

/// Number of contiguous owner-exclusive ILP lanes per bucket (`2^3 = 8`, 64 bytes per slot).
pub(crate) const OWNER_ILP_LANES: usize = 8;

/// Mask selecting one of the eight owner-exclusive ILP lanes (`0..8`).
pub(crate) const OWNER_ILP_MASK: usize = OWNER_ILP_LANES - 1;

/// Total cache-line-isolated success stripes (`8` thread groups x `4` ILP lanes = `32`).
pub(crate) const SUCCESS_TOTAL_STRIPES: usize = SUCCESS_THREAD_GROUPS * SUCCESS_STRIPE_COUNT;

/// Headroom below `BUCKET_COUNT_MASK` allowing wait-free `fetch_add` without tag overflow.
pub(crate) const BUCKET_COUNT_SAFE_MAX: u64 = BUCKET_COUNT_MASK - 65_535;
