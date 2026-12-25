use super::*;

/// Number of `usize` words reserved for inline small-closure storage.
pub(crate) const INLINE_TASK_WORDS: usize = 3;

/// Maximum byte size of a closure stored inline without heap allocation.
pub(crate) const INLINE_TASK_BYTES: usize = INLINE_TASK_WORDS * size_of::<usize>();

/// Alignment of the inline closure storage buffer.
pub(crate) const INLINE_TASK_ALIGN: usize = align_of::<usize>();

/// Initial pre-allocated task vector capacity per worker queue.
pub(crate) const INITIAL_QUEUE_CAP: usize = 256;

/// Number of `spin_loop` iterations a worker performs before parking on its condvar.
pub(crate) const WORKER_SPIN_LIMIT: u32 = 64;

/// Right shift determining consecutive task batch size routed to each worker slot (`1 << 0 = 1`, round-robin).
pub(crate) const DISPATCH_BATCH_SHIFT: u32 = 0;

/// Debug label rendered for the internal shared task queue.
pub(crate) const SHARED_QUEUE_DEBUG_NAME: &str = "SharedQueue";
