use super::*;

thread_local! {
    /// Reusable per-thread scratch buffer avoiding 512 KB zeroed heap allocations per TCP request.
    pub(crate) static TCP_READ_SCRATCH: UnsafeCell<Vec<u8>> = const { UnsafeCell::new(Vec::new()) };
}
