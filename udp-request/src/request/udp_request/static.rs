use super::*;

thread_local! {
    /// Reusable per-thread receive buffer avoiding 512 KB zeroed heap allocations per UDP request.
    pub(crate) static UDP_READ_SCRATCH: UnsafeCell<Vec<u8>> = const { UnsafeCell::new(Vec::new()) };
}
