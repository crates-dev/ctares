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

/// Stack size in bytes (`8 MiB`) allocated per persistent CPU batch worker thread.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const WORKER_STACK_BYTES: usize = 8 * 1024 * 1024;

/// Minimum shared active query bits required to activate multi-query shared-plane CSA factoring.
#[cfg(target_endian = "little")]
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(any(target_arch = "aarch64", not(debug_assertions)))]
pub(crate) const SWAR_SHARED_MIN_BITS: usize = 8;

/// Maximum number of consecutive correlated queries fused into one shared-plane CSA group.
#[cfg(target_endian = "little")]
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(any(target_arch = "aarch64", not(debug_assertions)))]
pub(crate) const SWAR_SHARED_MAX_GROUP: usize = 16;

/// Number of `u64` words in the stack bitset used for O(k) shared-plane query grouping (`64 * 64 = 4096` bits).
#[cfg(target_endian = "little")]
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(any(target_arch = "aarch64", not(debug_assertions)))]
pub(crate) const SWAR_SHARED_BITSET_WORDS: usize = 64;

/// Minimum eligible query group length before applying locality clustering for cross-query plane reuse.
pub(crate) const SWAR_LOCALITY_SORT_MIN_QUERIES: usize = 8;

/// Minimum eligible query count to enable 2D inverted plane-stripe clustering on large corpora.
pub(crate) const SWAR_INVERTED_CLUSTER_MIN_QUERIES: usize = 64;

/// Minimum effective overlap threshold to activate mid-block upper-bound early-exit pruning.
pub(crate) const SWAR_PRUNE_MIN_THR: u32 = 8;

/// Effective overlap threshold above which upper-bound early exit uses a 3-bit (`>= 8`) prefix check.
pub(crate) const SWAR_PRUNE_HIGH_THR: u32 = 20;

/// Minimum remaining bit-planes required after the upper-bound checkpoint to justify early exit.
pub(crate) const SWAR_PRUNE_MIN_REM: usize = 4;

/// Minimum shared active query bits required to form a packed 2-query Jaccard pair.
#[cfg(target_endian = "little")]
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(any(target_arch = "aarch64", not(debug_assertions)))]
pub(crate) const SWAR_JACCARD_PAIR_MIN_SHARED: usize = 2;

/// Minimum common shared bits required to fuse consecutive Jaccard pairs into a multi-query prefix group.
#[cfg(target_endian = "little")]
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(any(target_arch = "aarch64", not(debug_assertions)))]
pub(crate) const SWAR_JACCARD_QUAD_MIN_SHARED: usize = 2;

/// Minimum words-per-plane row stride (`256 * 4 = 1024B`) before GotoBLAS 2D tile packing activates to eliminate cache-set aliasing and DTLB thrashing.
pub(crate) const SWAR_PACK_MIN_WPP: usize = 256;

/// Maximum bit-plane width eligible for persistent `32B`-per-plane L1D tile pre-packing (`2048 * 32B = 64 KiB` per tile).
pub(crate) const SWAR_PACK_MAX_WIDTH: usize = 2_048;

/// Number of `u32` words stored per plane inside each `32B`-per-plane pre-packed tile (`256` docs).
pub(crate) const SWAR_PACK_TILE_WORDS: usize = 8;

/// Minimum eligible query count required to amortize GotoBLAS 2D tile packing per doc-tile.
#[cfg(target_endian = "little")]
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(any(target_arch = "aarch64", not(debug_assertions)))]
pub(crate) const SWAR_PACK_MIN_QUERIES: usize = 32;

/// Number of 128-doc NEON blocks per L1D/L2 cache-line-aligned tile (`8 * 16B = 128B` matching Apple Silicon cache lines).
#[cfg(all(target_arch = "aarch64", target_endian = "little", target_os = "macos"))]
pub(crate) const SWAR_NEON_TILE_BLOCKS: usize = 8;

/// Number of 128-doc NEON blocks per tile for wide matrices (`<= 2048` planes; `4 * 16B = 64B`, fitting `2048 * 64B = 128 KiB` in Apple Silicon L1D).
#[cfg(all(target_arch = "aarch64", target_endian = "little", target_os = "macos"))]
pub(crate) const SWAR_NEON_TILE_BLOCKS_WIDE: usize = 4;

/// Number of 128-doc NEON blocks per tile for ultra-wide matrices (`> 2048` planes; `4 * 16B = 64B`).
#[cfg(all(target_arch = "aarch64", target_endian = "little", target_os = "macos"))]
pub(crate) const SWAR_NEON_TILE_BLOCKS_ULTRA_WIDE: usize = 4;

/// Number of 128-doc NEON blocks per L1D tile (`4 * 16B = 64B` on standard 64-byte cache-line ARM64).
#[cfg(target_arch = "aarch64")]
#[cfg(target_endian = "little")]
#[cfg(not(target_os = "macos"))]
pub(crate) const SWAR_NEON_TILE_BLOCKS: usize = 4;

/// Number of 128-doc NEON blocks per L1D tile for medium-width matrices on non-macOS ARM64 (`2 * 16B = 32B`).
#[cfg(target_arch = "aarch64")]
#[cfg(target_endian = "little")]
#[cfg(not(target_os = "macos"))]
pub(crate) const SWAR_NEON_TILE_BLOCKS_WIDE: usize = 2;

/// Number of 128-doc NEON blocks per L1D tile for ultra-wide matrices on non-macOS ARM64 (`2 * 16B = 32B`).
#[cfg(target_arch = "aarch64")]
#[cfg(target_endian = "little")]
#[cfg(not(target_os = "macos"))]
pub(crate) const SWAR_NEON_TILE_BLOCKS_ULTRA_WIDE: usize = 2;

/// Number of 256-doc AVX2 blocks per L1D tile (`4 * 32B = 128B`).
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
pub(crate) const SWAR_AVX2_TILE_BLOCKS: usize = 4;

/// Number of 512-doc AVX-512F blocks per L1D tile (`2 * 64B = 128B`).
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
pub(crate) const SWAR_AVX512_TILE_BLOCKS: usize = 2;
