use super::*;

/// Tracks per-file chunk upload completion with zero-allocation inline bitset for `<= 64` chunks.
pub(crate) struct ChunkUploadState {
    /// Expected total chunk count for this file.
    pub(crate) total_chunks: usize,
    /// Inline bitset tracking uploaded flags for chunks `0..64`.
    pub(crate) inline_mask: u64,
    /// Overflow bitset words for uploads exceeding 64 chunks.
    pub(crate) overflow: Vec<u64>,
    /// Number of distinct chunks uploaded so far.
    pub(crate) uploaded_count: usize,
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
