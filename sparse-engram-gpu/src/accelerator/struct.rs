use super::*;

/// Metadata describing the initialized `wgpu` adapter and effective storage limits.
#[derive(Clone, Debug, Default, Eq, Getter, Hash, PartialEq)]
pub struct GpuDeviceInfo {
    /// Human-readable GPU adapter name reported by the driver.
    pub(crate) name: String,
    /// Lowercase graphics/compute backend identifier (such as `"metal"` or `"vulkan"`).
    pub(crate) backend: String,
    /// Adapter device class identifier (such as `"IntegratedGpu"`, `"DiscreteGpu"`, or `"Cpu"`).
    pub(crate) device_type: String,
    /// Driver identifier reported by the underlying graphics API.
    pub(crate) driver: String,
    /// Effective maximum storage buffer binding size in bytes negotiated on the device.
    #[get(type(copy))]
    pub(crate) max_storage_buffer_binding_size: u64,
    /// Effective maximum buffer allocation size in bytes negotiated on the device.
    #[get(type(copy))]
    pub(crate) max_buffer_size: u64,
}

/// Runtime telemetry snapshot reported by [`WgpuSdrAccelerator::stats`].
#[derive(Clone, Copy, Debug, Default, Eq, Getter, Hash, PartialEq)]
pub struct WgpuAcceleratorStats {
    /// Total number of batch overlap queries completed on the GPU.
    #[get(type(copy))]
    pub(crate) dispatches: u64,
    /// Total number of transposed bit-plane matrices uploaded to GPU storage buffers.
    #[get(type(copy))]
    pub(crate) uploads: u64,
    /// Total number of `query_batch` invocations that returned `None` to trigger CPU fallback.
    #[get(type(copy))]
    pub(crate) fallbacks: u64,
    /// Index revision currently cached on the GPU, if any.
    #[get(skip)]
    pub(crate) resident_revision: Option<u64>,
    /// Resident GPU bit-plane buffer size in bytes (`0` when no matrix is cached).
    #[get(type(copy))]
    pub(crate) resident_bytes: usize,
}

/// Reusable per-device scratch and staging buffers avoiding repeated GPU allocations across batches.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[derive(Debug, Getter, GetterMut)]
pub(crate) struct GpuScratch {
    /// Uniform buffer holding [`QueryParams`] for the active dispatch.
    pub(crate) params_buffer: Buffer,
    /// Storage buffer holding the GPU atomic hit counter.
    pub(crate) hit_count_buffer: Buffer,
    /// Host-readable staging buffer for reading back the GPU atomic hit counter.
    pub(crate) hit_count_staging: Buffer,
    /// Storage buffer holding concatenated active query bit indices.
    pub(crate) query_bits_buffer: Buffer,
    /// Allocated byte capacity of `query_bits_buffer`.
    #[get(type(copy))]
    pub(crate) query_bits_capacity_bytes: u64,
    /// Storage buffer holding prefix offsets for each query in the batch.
    pub(crate) query_offsets_buffer: Buffer,
    /// Allocated byte capacity of `query_offsets_buffer`.
    #[get(type(copy))]
    pub(crate) query_offsets_capacity_bytes: u64,
    /// Storage buffer receiving compact GPU `Hit` records.
    pub(crate) hits_buffer: Buffer,
    /// Host-readable staging buffer for reading back compact GPU `Hit` records.
    pub(crate) hits_staging: Buffer,
    /// Allocated record capacity of `hits_buffer` and `hits_staging`.
    #[get(type(copy))]
    pub(crate) hits_capacity_records: usize,
}

/// Lazily initialized `wgpu` device, compute pipeline, limits, and reusable scratch buffers.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[derive(Debug, Getter)]
pub(crate) struct GpuContext {
    /// Active `wgpu` logical device.
    pub(crate) device: Device,
    /// Active `wgpu` command submission queue.
    pub(crate) queue: Queue,
    /// Explicit bind-group layout matching the bit-plane compute shader.
    pub(crate) bind_group_layout: BindGroupLayout,
    /// Compiled WGSL compute pipeline for transposed bit-plane overlap evaluation.
    pub(crate) pipeline: ComputePipeline,
    /// Immutable metadata snapshot of the selected adapter and negotiated limits.
    pub(crate) info: GpuDeviceInfo,
    /// Maximum compute workgroups allowed per dispatch dimension.
    #[get(type(copy))]
    pub(crate) max_workgroups_per_dim: u32,
    /// Latch set by the `wgpu` device-lost callback so lost devices trigger clean CPU fallback.
    pub(crate) device_lost: Arc<AtomicBool>,
    /// Synchronized reusable scratch and staging buffers for batch execution.
    pub(crate) scratch: Mutex<GpuScratch>,
}

/// Lightweight deterministic content probe verified on resident cache hits to prevent cross-index and ABA aliasing.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[derive(Clone, Debug, Eq, Getter, PartialEq)]
pub(crate) struct CacheProbe {
    /// Sampled query SDR evaluated against the candidate index on cache hit.
    pub(crate) query: Sdr,
    /// Inclusive minimum overlap threshold used when evaluating `query`.
    #[get(type(copy))]
    pub(crate) min_overlap: u32,
    /// Deterministic 64-bit FNV-1a digest of the expected `(id, overlap)` hit list.
    #[get(type(copy))]
    pub(crate) digest: u64,
}

/// GPU-resident transposed bit-plane matrix cached against an [`InvertedBitIndex`] snapshot.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[derive(Debug, Getter)]
pub(crate) struct ResidentBitPlanes {
    /// Address identity of the source [`InvertedBitIndex`] reference at upload time.
    #[get(type(copy))]
    pub(crate) index_ptr: usize,
    /// Mutation revision of the source [`InvertedBitIndex`].
    #[get(type(copy))]
    pub(crate) revision: u64,
    /// Fixed SDR width of the indexed corpus.
    #[get(type(copy))]
    pub(crate) width: u16,
    /// Distinct indexed item count captured alongside the revision check.
    #[get(type(copy))]
    pub(crate) item_count: usize,
    /// Estimated RAM footprint of the source index captured at upload time.
    #[get(type(copy))]
    pub(crate) estimated_ram_bytes: usize,
    /// Record-ID slot capacity covered per bit-plane (`0` when empty).
    #[get(type(copy))]
    pub(crate) item_capacity: usize,
    /// Number of packed `u32` words stored per bit-plane row.
    #[get(type(copy))]
    pub(crate) words_per_plane: usize,
    /// Resident GPU storage buffer size in bytes (`0` when empty).
    #[get(type(copy))]
    pub(crate) byte_len: usize,
    /// Deterministic content probes verified on every cache hit to eliminate ABA aliasing.
    pub(crate) probes: Vec<CacheProbe>,
    /// Uploaded read-only GPU storage buffer, or `None` when the index is empty.
    #[get(skip)]
    pub(crate) buffer: Option<Buffer>,
}

/// Cross-platform `wgpu` compute implementation of [`SdrAccelerator`] with lazy init and CPU fallback.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[derive(Debug, Getter)]
pub struct WgpuSdrAccelerator {
    /// Immutable configuration controlling initialization, memory caps, and adapter selection.
    #[get(type(copy))]
    pub(crate) config: WgpuAcceleratorConfig,
    /// One-time lazy `wgpu` context initialized on first availability check or GPU dispatch.
    #[get(pub(crate))]
    pub(crate) context: OnceLock<Option<GpuContext>>,
    /// Revision-keyed resident transposed bit-plane matrix uploaded to GPU memory.
    #[get(pub(crate))]
    pub(crate) resident: RwLock<Option<Arc<ResidentBitPlanes>>>,
    /// Atomic counter of completed GPU batch dispatches.
    #[get(pub(crate))]
    pub(crate) dispatches: AtomicU64,
    /// Atomic counter of uploaded bit-plane snapshots.
    #[get(pub(crate))]
    pub(crate) uploads: AtomicU64,
    /// Atomic counter of `query_batch` fallbacks returning `None`.
    #[get(pub(crate))]
    pub(crate) fallbacks: AtomicU64,
}

/// Zero-dependency CPU-fallback implementation of [`SdrAccelerator`] on non-desktop targets.
#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
#[derive(Debug, Getter)]
pub struct WgpuSdrAccelerator {
    /// Immutable configuration controlling initialization, memory caps, and adapter selection.
    #[get(type(copy))]
    pub(crate) config: WgpuAcceleratorConfig,
    /// Atomic counter of `query_batch` fallbacks returning `None`.
    #[get(pub(crate))]
    pub(crate) fallbacks: AtomicU64,
}
