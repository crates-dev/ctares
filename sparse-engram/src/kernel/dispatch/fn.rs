use super::*;

/// Returns the default process-wide GPU accelerator when `mode` permits GPU execution, or `None` for CPU-only modes.
///
/// # Arguments
///
/// - `ComputeMode` - Execution mode configured for the calling engine or router.
///
/// # Returns
///
/// - `Option<&'static dyn SdrAccelerator>` - Shared [`WgpuSdrAccelerator`] for [`ComputeMode::Auto`] and [`ComputeMode::Gpu`], otherwise `None`.
#[inline(always)]
#[must_use]
pub(crate) fn default_accelerator_for_mode(
    mode: ComputeMode,
) -> Option<&'static dyn SdrAccelerator> {
    match mode {
        ComputeMode::CpuSingle | ComputeMode::Cpu => None,
        ComputeMode::Auto | ComputeMode::Gpu => Some(WgpuSdrAccelerator::shared()),
    }
}

/// Returns whether runtime CPU detection confirms x86_64 AVX2 instruction support.
///
/// # Returns
///
/// - `bool` - `true` when AVX2 instructions are supported at runtime.
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "avx2"))]
#[cfg(not(debug_assertions))]
#[inline(always)]
pub(crate) fn has_x86_avx2() -> bool {
    is_x86_feature_detected!("avx2")
}

/// Returns whether runtime CPU detection confirms x86_64 AVX-512F instruction support.
///
/// # Returns
///
/// - `bool` - `true` when AVX-512F instructions are supported at runtime.
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "avx512f"))]
#[cfg(not(debug_assertions))]
#[inline(always)]
pub(crate) fn has_x86_avx512f() -> bool {
    is_x86_feature_detected!("avx512f")
}
