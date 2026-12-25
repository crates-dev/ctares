#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
use super::*;

/// Canonical lowercase name for [`GpuStatus::Ready`].
pub(crate) const STATUS_READY: &str = "ready";

/// Canonical lowercase name for [`GpuStatus::Disabled`].
pub(crate) const STATUS_DISABLED: &str = "disabled";

/// Canonical lowercase name for [`GpuStatus::Unavailable`].
pub(crate) const STATUS_UNAVAILABLE: &str = "unavailable";

/// Canonical lowercase name for [`GpuStatus::Uninitialized`].
pub(crate) const STATUS_UNINITIALIZED: &str = "uninitialized";

/// Eight zero bytes used to reset `[hit_count, overflow_flag]` before each GPU dispatch.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub(crate) const ZERO_HIT_META_BYTES: [u8; 8] = [0; 8];

/// Initial hit-record capacity allocated in scratch buffers.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub(crate) const INITIAL_HITS_CAPACITY: usize = 1;

/// Minimum non-zero storage buffer byte length required by WebGPU bindings.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub(crate) const MIN_STORAGE_BUFFER_BYTES: u64 = size_of::<u32>() as u64;

/// Initial query-offsets storage buffer byte length (two `u32` entries).
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub(crate) const INITIAL_QUERY_OFFSETS_BYTES: u64 = (2 * size_of::<u32>()) as u64;

/// Maximum upper-bound hit buffer byte length copied inline in the compute submission (`64 KiB`); larger batches perform an exact-size second-stage copy after reading `hit_count`.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub(crate) const INLINE_STAGING_COPY_BYTES: u64 = 65_536;

/// Number of `u32` words staged per stack chunk when streaming bit-planes into a `wgpu` mapped buffer.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub(crate) const UPLOAD_CHUNK_WORDS: usize = 4_096;

/// Stack chunk size in bytes used when streaming bit-planes into a `wgpu` mapped buffer (`16 KiB`).
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub(crate) const UPLOAD_CHUNK_BYTES: usize = UPLOAD_CHUNK_WORDS * size_of::<u32>();

/// Maximum number of distinct GPU-resident transposed bit-plane matrices retained in LRU order.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub(crate) const MAX_RESIDENT_CACHE_SLOTS: usize = 4;
