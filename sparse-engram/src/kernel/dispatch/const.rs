/// Canonical lowercase name for [`ComputeBackend::CpuSingle`].
pub(crate) const BACKEND_CPU_SINGLE: &str = "cpu_single";

/// Canonical lowercase name for [`ComputeBackend::CpuMulti`].
pub(crate) const BACKEND_CPU_MULTI: &str = "cpu_multi";

/// Canonical lowercase name for [`ComputeBackend::Gpu`].
pub(crate) const BACKEND_GPU: &str = "gpu";

/// Canonical lowercase name for [`ComputeMode::Auto`].
pub(crate) const MODE_AUTO: &str = "auto";

/// Canonical lowercase name for [`ComputeMode::CpuSingle`].
pub(crate) const MODE_CPU_SINGLE: &str = "cpu_single";

/// Canonical lowercase name for [`ComputeMode::Cpu`].
pub(crate) const MODE_CPU: &str = "cpu";

/// Canonical lowercase name for [`ComputeMode::Gpu`].
pub(crate) const MODE_GPU: &str = "gpu";

/// Default minimum `corpus_len * query_count` work threshold for multi-threaded CPU batch overlap.
pub(crate) const DEFAULT_BATCH_CPU_MT_WORK: usize = 400_000;

/// Default minimum query count for multi-threaded CPU batch overlap dispatch.
pub(crate) const DEFAULT_BATCH_CPU_MT_MIN_QUERIES: usize = 4;

/// Default minimum `corpus_len * query_count` work threshold for resident GPU batch overlap dispatch.
pub(crate) const DEFAULT_BATCH_GPU_RESIDENT_WORK: usize = 1_000_000;

/// Default minimum query count required to dispatch a non-resident (cold) corpus to the GPU.
pub(crate) const DEFAULT_BATCH_GPU_COLD_MIN_QUERIES: usize = 256;

/// Default minimum overlap threshold required for GPU batch dispatch (avoids dense `min_overlap = 1` readback).
pub(crate) const DEFAULT_BATCH_GPU_MIN_OVERLAP: usize = 2;

/// Default minimum item count for multi-threaded CPU pairwise similarity dispatch.
pub(crate) const DEFAULT_PAIRWISE_CPU_MT_MIN_ITEMS: usize = 1_000;

/// Default minimum item count for resident GPU pairwise similarity dispatch.
pub(crate) const DEFAULT_PAIRWISE_GPU_MIN_ITEMS: usize = 5_000;

/// Default minimum segment count for resident GPU single-step cortex synapse counting.
pub(crate) const DEFAULT_CORTEX_GPU_SINGLE_MIN_SEGMENTS: usize = 524_288;

/// Default minimum `segment_count * batch_size` work threshold for multi-threaded CPU cortex batch counting.
pub(crate) const DEFAULT_CORTEX_CPU_MT_BATCH_WORK: usize = 250_000;

/// Default minimum `segment_count * batch_size` work threshold for resident GPU cortex batch counting.
pub(crate) const DEFAULT_CORTEX_GPU_BATCH_WORK: usize = 524_288;

/// Default minimum batch size required for resident GPU cortex batch counting.
pub(crate) const DEFAULT_CORTEX_GPU_BATCH_MIN_QUERIES: usize = 16;

/// Maximum serialized/resident byte budget allowed for a single [`BitPlaneMatrix`] (`512 MiB`).
pub(crate) const MAX_BIT_PLANE_BYTES: usize = 512 * 1024 * 1024;

/// Number of record-ID bits packed into one `u32` word of a [`BitPlaneMatrix`] plane.
pub(crate) const BIT_PLANE_WORD_BITS: usize = 32;

/// Right-shift mapping a record identifier to its word offset within a bit-plane row.
pub(crate) const BIT_PLANE_WORD_SHIFT: usize = 5;

/// Bitmask selecting the lane index (`0..32`) within a packed `u32` bit-plane word.
pub(crate) const BIT_PLANE_WORD_MASK: usize = BIT_PLANE_WORD_BITS - 1;

/// Number of record-ID bits processed per 64-bit SWAR vertical-adder chunk.
pub(crate) const SWAR_CHUNK_BITS: usize = 64;

/// Maximum query bit length handled by the 6-register SWAR vertical adder (`2^6 - 1 = 63`).
pub(crate) const SWAR_FAST_MAX_BITS: usize = 63;

/// Number of vertical carry planes supporting arbitrary `u16`-width queries (`2^16`).
pub(crate) const SWAR_WIDE_PLANES: usize = 16;

/// Minimum batch query count to amortize building a transient [`BitPlaneMatrix`] for CPU SWAR evaluation.
pub(crate) const SWAR_BATCH_MIN_QUERIES: usize = 64;

/// Minimum indexed item count before CPU batch execution switches to 64-bit SWAR bit-plane evaluation.
pub(crate) const SWAR_BATCH_MIN_CORPUS: usize = 256;

/// Maximum transient [`BitPlaneMatrix`] byte footprint (`1 MiB`) allowed for automatic CPU SWAR batch evaluation.
pub(crate) const SWAR_AUTO_MAX_BYTES: usize = 1_048_576;

/// Spin iterations executed by a persistent CPU batch worker before parking in the OS kernel.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const WORKER_SPIN_LIMIT: u32 = 256;
