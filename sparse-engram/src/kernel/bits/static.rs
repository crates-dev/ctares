use super::*;

/// Monotonic atomic counter assigning a process-unique instance ID to every [`InvertedBitIndex`].
pub(crate) static NEXT_INDEX_INSTANCE_ID: AtomicU64 = AtomicU64::new(1);

thread_local! {
    /// Per-thread reusable dense `u8` overlap scratch buffer avoiding repeated heap allocations on large indexes.
    pub(crate) static THREAD_DENSE_SCRATCH: RefCell<DenseScratch> = RefCell::new(DenseScratch::default());
}
