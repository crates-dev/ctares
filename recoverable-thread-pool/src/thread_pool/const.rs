use super::*;

/// Number of `usize` words reserved for inline small-closure storage.
pub(crate) const INLINE_TASK_WORDS: usize = 3;

/// Maximum byte size of a closure stored inline without heap allocation.
pub(crate) const INLINE_TASK_BYTES: usize = INLINE_TASK_WORDS * size_of::<usize>();

/// Alignment of the inline closure storage buffer.
pub(crate) const INLINE_TASK_ALIGN: usize = align_of::<usize>();

/// Initial power-of-two capacity of each per-worker Chase-Lev work-stealing deque.
pub(crate) const DEQUE_INITIAL_CAP: usize = 256;

/// Initial pre-allocated capacity of each per-worker O(1)-swapped contiguous inbox buffer.
pub(crate) const INITIAL_INBOX_CAP: usize = 256;

/// Power-of-two slot capacity of each per-worker wait-free-producer SPSC fast ring.
pub(crate) const FAST_RING_CAP: usize = 8_192;

/// Bitmask for modular indexing into [`FAST_RING_CAP`].
pub(crate) const FAST_RING_MASK: usize = FAST_RING_CAP - 1;

/// Maximum number of tasks drained from a worker's fast ring per batch.
pub(crate) const FAST_RING_DRAIN_MAX: usize = 512;

/// Maximum number of tasks packed per worker ring chunk in `execute_batch` and `submit_many`.
pub(crate) const BATCH_STREAM_CHUNK: usize = 512;

/// Default per-worker chunk size for [`ProducerBatch`] amortizing cross-thread allocations and ring publishes.
pub(crate) const PRODUCER_BATCH_DEFAULT_CHUNK: usize = 2_048;

/// High bit of `FastRingProducer::tail` armed while the owning worker is parked on non-membarrier OSes.
#[cfg(not(target_os = "windows"))]
#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
#[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
pub(crate) const TAIL_PARKED_BIT: usize = 1usize << (usize::BITS - 1);

/// Mask extracting the monotonic ring tail index from `FastRingProducer::tail` on non-membarrier OSes.
#[cfg(not(target_os = "windows"))]
#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
#[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
pub(crate) const TAIL_INDEX_MASK: usize = !TAIL_PARKED_BIT;

/// Maximum number of tasks popped from a local Chase-Lev deque in a single fenced batch.
pub(crate) const DEQUE_POP_BATCH: usize = 64;

/// Number of exponential backoff rounds a worker performs before stealing or parking.
pub(crate) const WORKER_SPIN_LIMIT: u32 = 24;

/// Initial spin pause iterations after an empty ring poll to coalesce producer cache-line writes.
pub(crate) const WORKER_INIT_PAUSE: u32 = 96;

/// Maximum spin pause iterations per backoff round before stealing or parking.
pub(crate) const WORKER_MAX_PAUSE: u32 = 256;

/// Right shift determining consecutive task batch size routed to each worker slot (`1 << 0 = 1` round-robin).
pub(crate) const DISPATCH_BATCH_SHIFT: u32 = 0;

/// Number of initial tasks a single producer keeps on its home ring before expanding round-robin,
/// preventing multi-producer barrier warmup from claiming peer home rings.
pub(crate) const SP_HOME_WARMUP_TASKS: usize = 4_096;

/// Unclaimed sentinel for [`SingleProducerLane::owner_tid`].
pub(crate) const SP_LANE_UNCLAIMED: usize = 0;

/// Permanently disabled sentinel for [`SingleProducerLane::owner_tid`] once multiple producers contend.
pub(crate) const SP_LANE_DISABLED: usize = 2;

/// Linux `SYS_membarrier` syscall number on x86_64.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub(crate) const SYS_MEMBARRIER: isize = 324;

/// Linux `SYS_membarrier` syscall number on aarch64.
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
pub(crate) const SYS_MEMBARRIER: isize = 283;

/// Linux `membarrier` command issuing an expedited process-wide memory barrier.
#[cfg(target_os = "linux")]
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
pub(crate) const MEMBARRIER_CMD_PRIVATE_EXPEDITED: i32 = 8;

/// Linux `membarrier` command registering the process for expedited private barriers.
#[cfg(target_os = "linux")]
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
pub(crate) const MEMBARRIER_CMD_REGISTER_PRIVATE_EXPEDITED: i32 = 16;

/// Non-zero mixing seed for per-worker xorshift64 randomized 2-choice stealing.
pub(crate) const STEAL_RNG_SEED: u64 = 0x9E37_79B9_7F4A_7C15;

/// Debug label rendered for the internal shared task queue.
pub(crate) const SHARED_QUEUE_DEBUG_NAME: &str = "SharedQueue";
