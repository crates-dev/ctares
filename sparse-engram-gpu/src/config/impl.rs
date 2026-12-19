use super::*;

/// Default GPU accelerator configuration favoring hardware high-performance adapters with bounded memory caps.
impl Default for WgpuAcceleratorConfig {
    /// Returns the default [`WgpuAcceleratorConfig`].
    ///
    /// # Returns
    ///
    /// - `Self` - Enabled configuration with `256 MiB` bit-plane cap and `1,048,576` hit cap.
    #[inline(always)]
    fn default() -> Self {
        Self {
            enabled: true,
            max_bit_plane_bytes: DEFAULT_MAX_BIT_PLANE_BYTES,
            max_hits_per_batch: DEFAULT_MAX_HITS_PER_BATCH,
            prefer_high_performance: true,
            allow_fallback_adapter: false,
        }
    }
}

/// Constructors for [`WgpuAcceleratorConfig`].
impl WgpuAcceleratorConfig {
    /// Creates a [`WgpuAcceleratorConfig`] populated with default settings.
    ///
    /// # Returns
    ///
    /// - `Self` - Default GPU accelerator configuration.
    #[inline(always)]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a [`WgpuAcceleratorConfig`] with GPU initialization and dispatch disabled.
    ///
    /// # Returns
    ///
    /// - `Self` - Disabled configuration that always triggers deterministic CPU fallback without initializing `wgpu`.
    #[inline(always)]
    #[must_use]
    pub fn disabled() -> Self {
        let mut config: Self = Self::default();
        let _: &mut Self = config.set_enabled(false);
        config
    }
}
