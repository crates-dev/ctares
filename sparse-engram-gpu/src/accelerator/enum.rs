/// Lifecycle status of a `WgpuSdrAccelerator` instance.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum GpuStatus {
    /// GPU initialization has not been attempted yet.
    #[default]
    Uninitialized,
    /// A compatible `wgpu` adapter, device, and compute pipeline are ready.
    Ready,
    /// GPU initialization was attempted but no compatible adapter or device could be opened.
    Unavailable,
    /// GPU execution was explicitly disabled via `WgpuAcceleratorConfig`.
    Disabled,
}
