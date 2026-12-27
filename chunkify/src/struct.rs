use super::*;

/// Tracks per-file chunk upload completion with zero-allocation inline bitset and sequential merge buffer.
pub(crate) struct ChunkUploadState {
    /// Expected total chunk count for this file.
    pub(crate) total_chunks: usize,
    /// Inline bitset tracking uploaded flags for chunks `0..64`.
    pub(crate) inline_mask: u64,
    /// Overflow bitset words for uploads exceeding 64 chunks.
    pub(crate) overflow: Vec<u8>,
    /// Number of distinct chunks uploaded so far.
    pub(crate) uploaded_count: usize,
    /// Contiguous in-order chunk payload buffer eliminating merge re-reads when chunks arrive sequentially.
    pub(crate) seq_cache: Vec<u8>,
    /// Whether `seq_cache` holds exact contiguous bytes for chunks `0..uploaded_count`.
    pub(crate) seq_valid: bool,
    /// Open file descriptor for the first sequential chunk enabling zero-create rename+append merges on Unix.
    pub(crate) first_chunk_file: Option<File>,
    /// Byte length already written to `first_chunk_file`.
    pub(crate) first_chunk_len: usize,
}

/// Configuration for chunking operations.
///
/// Contains all necessary parameters for performing chunked file operations.
#[derive(Data)]
pub struct ChunkStrategy<'a> {
    /// The starting index for chunking operations.
    #[get(pub(crate), type(copy))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) start_chunk_index: usize,
    /// Directory where chunks will be uploaded.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) upload_dir: &'a str,
    /// Function for generating chunk file names.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) file_name_func: Box<dyn ChunkNaming<'a>>,
    /// Unique identifier for the file being chunked.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) file_id: &'a str,
    /// Original name of the file being chunked.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) file_name: &'a str,
    /// Total number of chunks to create.
    #[get(pub(crate), type(copy))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) total_chunks: usize,
}

/// SIMD-accelerated UTF-8 character counting, boundary alignment, and chunk splitting namespace.
pub struct Utf8Chunker;

/// FastCDC normalized content-defined chunker using 2x-unrolled Gear-hash and SIMD multi-block fingerprinting.
#[derive(Clone, Copy, Data, Debug, Eq, PartialEq)]
pub struct GearChunker {
    /// Minimum chunk length in bytes before boundary detection begins.
    #[get(type(copy))]
    pub(crate) min_size: usize,
    /// Target average chunk length separating strict and relaxed normalization masks.
    #[get(type(copy))]
    pub(crate) avg_size: usize,
    /// Hard upper bound on any emitted chunk length in bytes.
    #[get(type(copy))]
    pub(crate) max_size: usize,
    /// Strict Gear-hash bitmask applied in `[min_size, avg_size)`.
    #[get(type(copy))]
    pub(crate) mask_s: u64,
    /// Relaxed Gear-hash bitmask applied in `[avg_size, max_size)`.
    #[get(type(copy))]
    pub(crate) mask_l: u64,
}
