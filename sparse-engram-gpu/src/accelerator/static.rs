use super::*;

/// Process-wide lazily initialized shared [`WgpuSdrAccelerator`] singleton.
pub(crate) static SHARED_ACCELERATOR: OnceLock<WgpuSdrAccelerator> = OnceLock::new();
