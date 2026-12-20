use super::*;

/// Default GPU accelerator configuration favoring hardware high-performance adapters with bounded memory caps.
impl Default for WgpuAcceleratorConfig {
    /// Returns the default [`WgpuAcceleratorConfig`].
    ///
    /// # Returns
    ///
    /// - `Self` - Configuration initialized with [`ComputeMode::Auto`], `256 MiB` bit-plane cap, and `1,048,576` hit cap.
    #[inline(always)]
    fn default() -> Self {
        Self {
            mode: ComputeMode::Auto,
            max_bit_plane_bytes: DEFAULT_MAX_BIT_PLANE_BYTES,
            max_hits_per_batch: DEFAULT_MAX_HITS_PER_BATCH,
            prefer_high_performance: true,
            allow_fallback_adapter: false,
        }
    }
}

/// Constructors and mode inspection helpers for [`WgpuAcceleratorConfig`].
impl WgpuAcceleratorConfig {
    /// Creates a [`WgpuAcceleratorConfig`] populated with default settings.
    ///
    /// # Returns
    ///
    /// - `Self` - Default GPU accelerator configuration using [`ComputeMode::Auto`].
    #[inline(always)]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a [`WgpuAcceleratorConfig`] configured with the requested [`ComputeMode`].
    ///
    /// # Arguments
    ///
    /// - `ComputeMode` - Execution mode controlling whether GPU initialization and dispatch are enabled.
    ///
    /// # Returns
    ///
    /// - `Self` - Accelerator configuration using `mode`.
    #[inline(always)]
    #[must_use]
    pub fn with_mode(mode: ComputeMode) -> Self {
        let mut config: Self = Self::default();
        let _: &mut Self = config.set_mode(mode);
        config
    }

    /// Creates a [`WgpuAcceleratorConfig`] with GPU initialization and dispatch disabled ([`ComputeMode::Cpu`]).
    ///
    /// # Returns
    ///
    /// - `Self` - Disabled configuration that always triggers deterministic CPU fallback without initializing `wgpu`.
    #[inline(always)]
    #[must_use]
    pub fn disabled() -> Self {
        Self::with_mode(ComputeMode::Cpu)
    }

    /// Returns `true` when the configured [`ComputeMode`] permits GPU initialization and dispatch.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` for [`ComputeMode::Auto`] and [`ComputeMode::Gpu`], `false` for [`ComputeMode::CpuSingle`] and [`ComputeMode::Cpu`].
    #[inline(always)]
    #[must_use]
    pub fn is_gpu_enabled(&self) -> bool {
        matches!(self.get_mode(), ComputeMode::Auto | ComputeMode::Gpu)
    }
}
