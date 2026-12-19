use super::*;

/// Configuration controlling lazy GPU initialization, VRAM limits, and hit-buffer caps for [`WgpuSdrAccelerator`].
#[derive(Clone, Copy, Data, Debug, Eq, Hash, PartialEq)]
pub struct WgpuAcceleratorConfig {
    /// Whether GPU initialization and dispatch are enabled (`false` forces deterministic CPU fallback).
    #[get(type(copy))]
    pub(crate) enabled: bool,
    /// Maximum resident bit-plane buffer size in bytes before falling back to CPU execution.
    #[get(type(copy))]
    pub(crate) max_bit_plane_bytes: usize,
    /// Maximum number of overlap hits collected per batch dispatch before triggering exact CPU fallback.
    #[get(type(copy))]
    pub(crate) max_hits_per_batch: usize,
    /// Whether adapter selection prefers high-performance GPUs over low-power adapters.
    #[get(type(copy))]
    pub(crate) prefer_high_performance: bool,
    /// Whether software fallback adapters are accepted when no hardware GPU is available.
    #[get(type(copy))]
    pub(crate) allow_fallback_adapter: bool,
}
