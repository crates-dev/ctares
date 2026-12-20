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

/// Execution mode controlling CPU/GPU backend selection inside startup configurations.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum ComputeMode {
    /// Automatic empirical three-tier dispatch across CPU 1T, CPU MT, and GPU.
    #[default]
    Auto,
    /// Force single-threaded deterministic CPU execution without worker threads or GPU initialization.
    CpuSingle,
    /// Force CPU execution (single- or multi-threaded per thresholds) without GPU initialization.
    Cpu,
    /// Prefer GPU execution whenever an accelerator is available for non-empty workloads, else fall back to CPU.
    Gpu,
}
