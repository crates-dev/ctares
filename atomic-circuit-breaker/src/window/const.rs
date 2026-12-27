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

/// Window activity bit indicating the single owner has recorded at least one success.
pub(crate) const FLAG_OWNER_SUCCESSES: u32 = 1 << 0;

/// Window activity bit indicating the single owner has recorded at least one failure.
pub(crate) const FLAG_OWNER_FAILURES: u32 = 1 << 1;

/// Window activity bit indicating concurrent or batch failures were written to shared lanes.
pub(crate) const FLAG_SHARED_FAILURES: u32 = 1 << 2;

/// Window activity bit indicating concurrent or batch successes were written to shared stripes.
pub(crate) const FLAG_SHARED_SUCCESSES: u32 = 1 << 3;

/// Window activity bit indicating `owner_consec` tracks the owner consecutive failure streak explicitly.
pub(crate) const FLAG_OWNER_CONSEC_ACTIVE: u32 = 1 << 4;

/// Window activity bit indicating the owner consecutive failure streak may currently be non-zero.
pub(crate) const FLAG_CONSEC_DIRTY: u32 = 1 << 5;

/// Window activity bit indicating the owner recorded a success into a non-zero ILP lane (`1..8`).
pub(crate) const FLAG_OWNER_SUCCESSES_MULTI_LANE: u32 = 1 << 6;

/// Window activity bit indicating the owner recorded a failure into a non-zero ILP lane (`1..8`).
pub(crate) const FLAG_OWNER_FAILURES_MULTI_LANE: u32 = 1 << 7;

/// Combined mask indicating both owner successes and multi-lane owner ILP lanes are active.
pub(crate) const FLAG_OWNER_SUCCESSES_ALL_LANES: u32 =
    FLAG_OWNER_SUCCESSES | FLAG_OWNER_SUCCESSES_MULTI_LANE;

/// Combined mask indicating both owner failures and multi-lane owner ILP lanes are active.
pub(crate) const FLAG_OWNER_FAILURES_ALL_LANES: u32 =
    FLAG_OWNER_FAILURES | FLAG_OWNER_FAILURES_MULTI_LANE;

/// Combined mask testing whether any success (owner or shared) has been recorded since last clear.
pub(crate) const FLAG_ANY_SUCCESS: u32 = FLAG_OWNER_SUCCESSES | FLAG_SHARED_SUCCESSES;

/// Combined mask indicating a success must check and clear an active consecutive failure streak.
pub(crate) const FLAG_NEEDS_CONSEC_CLEAR: u32 = FLAG_CONSEC_DIRTY | FLAG_SHARED_FAILURES;

/// Combined mask testing single-branch clean owner success fast path without consecutive streak clear.
#[cfg(target_arch = "aarch64")]
pub(crate) const FLAG_OWNER_SUCCESS_CLEAN_MASK: u32 =
    FLAG_OWNER_SUCCESSES | FLAG_NEEDS_CONSEC_CLEAR;

/// Combined mask testing single-branch clean multi-lane owner success fast path without consecutive streak clear.
pub(crate) const FLAG_OWNER_SUCCESS_MULTI_CLEAN_MASK: u32 =
    FLAG_OWNER_SUCCESSES_MULTI_LANE | FLAG_NEEDS_CONSEC_CLEAR;

/// Combined mask indicating both owner failures and explicit `owner_consec` tracking are active.
pub(crate) const FLAG_EXPLICIT_OWNER_CONSEC: u32 = FLAG_OWNER_FAILURES | FLAG_OWNER_CONSEC_ACTIVE;

/// Combined mask testing single-lane dirty explicit owner consecutive tracking without shared failures.
#[cfg(target_arch = "aarch64")]
pub(crate) const FLAG_EXPLICIT_DIRTY_MASK: u32 = FLAG_EXPLICIT_OWNER_CONSEC
    + FLAG_SHARED_FAILURES
    + FLAG_OWNER_FAILURES_MULTI_LANE
    + FLAG_CONSEC_DIRTY;

/// Expected masked `window_flags` value for the single-lane dirty explicit owner failure batch fast path.
#[cfg(target_arch = "aarch64")]
pub(crate) const FLAG_EXPLICIT_DIRTY_EXPECTED: u32 = FLAG_EXPLICIT_OWNER_CONSEC | FLAG_CONSEC_DIRTY;
