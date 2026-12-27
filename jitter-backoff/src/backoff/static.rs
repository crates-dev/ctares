use super::*;

/// Monotonic salt ensuring distinct initial thread-local seeds across concurrent threads.
pub(crate) static NEXT_SEED_SALT: AtomicU64 = AtomicU64::new(1);

thread_local! {
    /// Per-thread odd Weyl counter lazily initialized once from wall-clock entropy (`0` = uninitialized).
    pub(crate) static THREAD_SEED_STATE: Cell<u64> = const { Cell::new(0) };
}
