use super::*;

/// Number of bits packed into one `u32` bit-plane word.
pub(crate) const WORD_BITS: usize = 32;

/// 64-bit FNV-1a prime multiplier used for deterministic probe hit digests.
pub(crate) const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

/// Canonical lowercase name for [`GpuStatus::Ready`].
pub(crate) const STATUS_READY: &str = "ready";

/// Canonical lowercase name for [`GpuStatus::Disabled`].
pub(crate) const STATUS_DISABLED: &str = "disabled";

/// 64-bit FNV-1a offset basis used for deterministic probe hit digests.
pub(crate) const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;

/// Maximum number of active bit indices sampled per document for cache-coherence probes.
pub(crate) const PROBE_BITS_PER_DOC: usize = 4;

/// Canonical lowercase name for [`GpuStatus::Unavailable`].
pub(crate) const STATUS_UNAVAILABLE: &str = "unavailable";

/// Stack chunk size in bytes used when streaming bit-planes into a mapped GPU buffer (`16 KiB`).
pub(crate) const UPLOAD_CHUNK_BYTES: usize = UPLOAD_CHUNK_WORDS * size_of::<u32>();

/// Number of `u32` words staged per stack chunk when streaming bit-planes into a mapped GPU buffer.
pub(crate) const UPLOAD_CHUNK_WORDS: usize = 4_096;

/// Eight zero bytes used to reset `[hit_count, overflow_flag]` before each GPU dispatch.
pub(crate) const ZERO_HIT_META_BYTES: [u8; 8] = [0; 8];

/// Maximum number of empty bit-plane indices sampled for cache-coherence probes.
pub(crate) const PROBE_EMPTY_BITS_MAX: usize = 4;

/// Canonical lowercase name for [`GpuStatus::Uninitialized`].
pub(crate) const STATUS_UNINITIALIZED: &str = "uninitialized";

/// Initial hit-record capacity allocated in scratch buffers.
pub(crate) const INITIAL_HITS_CAPACITY: usize = 1;

/// Minimum non-zero storage buffer byte length required by WebGPU bindings.
pub(crate) const MIN_STORAGE_BUFFER_BYTES: u64 = size_of::<u32>() as u64;

/// Initial query-offsets storage buffer byte length (two `u32` entries).
pub(crate) const INITIAL_QUERY_OFFSETS_BYTES: u64 = (2 * size_of::<u32>()) as u64;
