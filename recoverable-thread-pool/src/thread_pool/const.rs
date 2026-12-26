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
pub(crate) const FAST_RING_CAP: usize = 2_048;

/// Bitmask for modular indexing into [`FAST_RING_CAP`].
pub(crate) const FAST_RING_MASK: usize = FAST_RING_CAP - 1;

/// Maximum number of tasks drained from a worker's fast ring per batch.
pub(crate) const FAST_RING_DRAIN_MAX: usize = 256;

/// Maximum number of tasks popped from a local Chase-Lev deque in a single fenced batch.
pub(crate) const DEQUE_POP_BATCH: usize = 32;

/// Number of exponential backoff rounds a worker performs before stealing or parking.
pub(crate) const WORKER_SPIN_LIMIT: u32 = 32;

/// Right shift determining consecutive task batch size routed to each worker slot (`1 << 7 = 128`).
pub(crate) const DISPATCH_BATCH_SHIFT: u32 = 7;

/// Non-zero mixing seed for per-worker xorshift64 randomized 2-choice stealing.
pub(crate) const STEAL_RNG_SEED: u64 = 0x9E37_79B9_7F4A_7C15;

/// Debug label rendered for the internal shared task queue.
pub(crate) const SHARED_QUEUE_DEBUG_NAME: &str = "SharedQueue";
