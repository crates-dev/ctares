use super::*;

/// Process-wide lazily initialized shared [`WgpuSdrAccelerator`] singleton.
pub(crate) static SHARED_ACCELERATOR: OnceLock<WgpuSdrAccelerator> = OnceLock::new();

/// Process-wide mutex serializing `wgpu` device initialization and destruction against software Vulkan driver races.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub(crate) static GPU_LIFECYCLE_LOCK: Mutex<()> = Mutex::new(());
