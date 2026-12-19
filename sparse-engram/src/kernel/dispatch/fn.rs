use super::*;

/// Returns the default process-wide GPU accelerator when compiled with `feature = "gpu"`.
///
/// # Returns
///
/// - `Option<&'static dyn SdrAccelerator>` - Shared [`WgpuSdrAccelerator`] when `gpu` is enabled, otherwise `None`.
#[cfg(feature = "gpu")]
#[inline(always)]
#[must_use]
pub(crate) fn default_accelerator() -> Option<&'static dyn SdrAccelerator> {
    Some(WgpuSdrAccelerator::shared())
}

/// Returns `None` when compiled without the `gpu` feature so callers execute deterministically on CPU.
///
/// # Returns
///
/// - `Option<&'static dyn SdrAccelerator>` - Always `None` in CPU-only builds.
#[cfg(not(feature = "gpu"))]
#[inline(always)]
#[must_use]
pub(crate) fn default_accelerator() -> Option<&'static dyn SdrAccelerator> {
    None
}
