use super::*;

/// Default resting neuromodulator levels for [`NeuromodulatorState`].
impl Default for NeuromodulatorState {
    /// Creates a baseline state with `ach_bps = 5_000`, `ne_bps = 2_000`, and `da_bps = 0`.
    #[inline(always)]
    fn default() -> Self {
        Self::new(DEFAULT_ACH_BPS, DEFAULT_NE_BPS, 0)
    }
}
