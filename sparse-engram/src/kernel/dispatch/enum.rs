/// Execution backend selected or actually used for batch sparse overlap workloads.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum ComputeBackend {
    /// Single-threaded deterministic CPU execution (default for latency-sensitive workloads).
    #[default]
    CpuSingle,
    /// Multi-threaded deterministic CPU execution via scoped worker threads.
    CpuMulti,
    /// External GPU accelerator backend invoked through `SdrAccelerator`.
    Gpu,
}
