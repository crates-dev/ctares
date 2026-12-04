use super::*;

/// Provides display formatting for chunk strategy errors.
impl fmt::Display for ChunkStrategyError {
    /// Formats the chunk strategy error for display.
    ///
    /// # Arguments
    ///
    /// - `&mut fmt::Formatter<'_>` - Formatter for the output.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Result of the formatting operation.
    #[inline(always)]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ChunkStrategyError::MissingFileId => f.write_str(MSG_MISSING_FILE_ID_HEADER),
            ChunkStrategyError::InvalidChunkIndex => f.write_str(MSG_INVALID_CHUNK_INDEX_HEADER),
            ChunkStrategyError::MissingChunkIndex => f.write_str(MSG_MISSING_CHUNK_INDEX_HEADER),
            ChunkStrategyError::InvalidTotalChunks => f.write_str(MSG_INVALID_TOTAL_CHUNKS_HEADER),
            ChunkStrategyError::MissingTotalChunks => f.write_str(MSG_MISSING_TOTAL_CHUNKS_HEADER),
            ChunkStrategyError::MissingFileName => f.write_str(MSG_MISSING_FILE_NAME_HEADER),
            ChunkStrategyError::EmptyChunkData => f.write_str(MSG_EMPTY_CHUNK_DATA),
            ChunkStrategyError::CreateDirectory(msg) => {
                write!(f, "Failed to create directory: {msg}")
            }
            ChunkStrategyError::CreateChunkFile(msg) => {
                write!(f, "Failed to create chunk file: {msg}")
            }
            ChunkStrategyError::WriteChunk(msg) => write!(f, "Failed to write chunk: {msg}"),
            ChunkStrategyError::CreateOutputFile(msg) => {
                write!(f, "Failed to create output file: {msg}")
            }
            ChunkStrategyError::ReadChunk(msg) => write!(f, "Failed to read chunk: {msg}"),
            ChunkStrategyError::WriteOutput(msg) => {
                write!(f, "Failed to write to output file: {msg}")
            }
            ChunkStrategyError::Merge => f.write_str(MSG_MERGE_FAILED),
            ChunkStrategyError::IndexOutOfBounds(chunk_index, total_chunks) => {
                write!(
                    f,
                    "Index {chunk_index} out of bounds(total: {total_chunks})"
                )
            }
        }
    }
}

/// Marks ChunkStrategyError as a standard error type.
impl error::Error for ChunkStrategyError {}

/// Converts ChunkStrategyError to a byte vector.
///
/// Used for error responses in HTTP handlers.
impl From<ChunkStrategyError> for Vec<u8> {
    /// Converts the error into its byte representation.
    ///
    /// # Arguments
    ///
    /// - `ChunkStrategyError` - The error to convert.
    ///
    /// # Returns
    ///
    /// - `Self` - The UTF-8 bytes of the error message.
    #[inline(always)]
    fn from(error: ChunkStrategyError) -> Self {
        error.to_string().into_bytes()
    }
}

/// Blanket implementation for chunk naming functions.
impl<'a, F> ChunkNaming<'a> for F where F: Fn(&'a str, usize) -> String + Send + Sync {}

/// Inherent implementation of [`ChunkUploadState`].
impl ChunkUploadState {
    /// Creates an upload state tracker sized for `total_chunks` chunks.
    ///
    /// # Arguments
    ///
    /// - `usize` - Total chunk count for the file.
    ///
    /// # Returns
    ///
    /// - `Self` - Fresh upload state with zero uploaded chunks.
    #[inline(always)]
    fn with_total(total_chunks: usize) -> Self {
        let overflow: Vec<u64> = if total_chunks > 64 {
            vec![0u64; (total_chunks - 64).div_ceil(64)]
        } else {
            Vec::new()
        };
        Self {
            total_chunks,
            inline_mask: 0,
            overflow,
            uploaded_count: 0,
        }
    }

    /// Returns whether every chunk `0..total_chunks` has been uploaded.
    ///
    /// # Arguments
    ///
    /// - `usize` - Expected total chunk count.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when complete.
    #[inline(always)]
    fn is_complete(&self, total_chunks: usize) -> bool {
        let Self {
            total_chunks: expected,
            uploaded_count,
            ..
        } = self;
        *expected == total_chunks && *uploaded_count == total_chunks
    }

    /// Marks `chunk_index` uploaded, resetting state if `total_chunks` changed.
    ///
    /// # Arguments
    ///
    /// - `usize` - Chunk index to mark uploaded.
    /// - `usize` - Expected total chunk count.
    ///
    /// # Returns
    ///
    /// - `Result<(), ChunkStrategyError>` - `Ok(())` on success, or `IndexOutOfBounds` if out of range.
    #[inline(always)]
    fn mark_uploaded(
        &mut self,
        chunk_index: usize,
        total_chunks: usize,
    ) -> Result<(), ChunkStrategyError> {
        let Self {
            total_chunks: state_total,
            inline_mask,
            overflow,
            uploaded_count,
        } = self;
        if *state_total != total_chunks {
            *state_total = total_chunks;
            *inline_mask = 0;
            *uploaded_count = 0;
            let extra_words: usize = if total_chunks > 64 {
                (total_chunks - 64).div_ceil(64)
            } else {
                0
            };
            overflow.clear();
            overflow.resize(extra_words, 0);
        }
        if chunk_index >= *state_total {
            return Err(ChunkStrategyError::IndexOutOfBounds(
                chunk_index,
                total_chunks,
            ));
        }
        if chunk_index < 64 {
            let bit: u64 = 1u64 << chunk_index;
            if (*inline_mask & bit) == 0 {
                *inline_mask |= bit;
                *uploaded_count += 1;
            }
            return Ok(());
        }
        let extra_idx: usize = chunk_index - 64;
        let word_idx: usize = extra_idx >> 6;
        let bit: u64 = 1u64 << (extra_idx & 63);
        if (overflow[word_idx] & bit) == 0 {
            overflow[word_idx] |= bit;
            *uploaded_count += 1;
        }
        Ok(())
    }
}

/// Implementation of chunk strategy methods.
impl<'a> ChunkStrategy<'a> {
    /// Creates a new chunk strategy instance.
    ///
    /// # Arguments
    ///
    /// - `usize` - Starting chunk index (0-based)
    /// - `&'a str` - Directory path for chunk storage
    /// - `&'a str` - Unique file identifier
    /// - `&'a str` - Original filename
    /// - `usize` - Total chunks count
    /// - `F` - Function implementing ChunkNaming trait
    ///
    /// # Returns
    ///
    /// - `Result<ChunkStrategy<'a>, ChunkStrategyError>` - Result containing strategy or error
    pub fn new<F>(
        start_chunk_index: usize,
        upload_dir: &'a str,
        file_id: &'a str,
        file_name: &'a str,
        total_chunks: usize,
        file_name_func: F,
    ) -> Result<ChunkStrategy<'a>, ChunkStrategyError>
    where
        F: ChunkNaming<'a> + 'static,
    {
        if start_chunk_index >= total_chunks {
            return Err(ChunkStrategyError::IndexOutOfBounds(
                start_chunk_index,
                total_chunks,
            ));
        }
        Ok(Self {
            upload_dir,
            start_chunk_index,
            file_id,
            file_name,
            total_chunks,
            file_name_func: Box::new(file_name_func),
        })
    }

    /// Gets the generated relative filename for a chunk.
    ///
    /// # Arguments
    ///
    /// - `&'a str` - File identifier
    /// - `usize` - Chunk index (0-based)
    ///
    /// # Returns
    ///
    /// - `String` - Generated chunk filename
    #[inline(always)]
    fn get_chunk_json_path(&self, file_id: &'a str, chunk_index: usize) -> String {
        (self.get_file_name_func())(file_id, chunk_index)
    }

    /// Builds the full `PathBuf` for a chunk file.
    ///
    /// # Arguments
    ///
    /// - `&'a str` - File identifier
    /// - `usize` - Chunk index (0-based)
    ///
    /// # Returns
    ///
    /// - `PathBuf` - Full path to chunk file
    #[inline(always)]
    fn get_chunk_path_buf(&self, file_id: &'a str, chunk_index: usize) -> PathBuf {
        Path::new(self.get_upload_dir()).join(self.get_chunk_json_path(file_id, chunk_index))
    }

    /// Writes chunk bytes to `chunk_path`, creating directories lazily only when missing.
    ///
    /// # Arguments
    ///
    /// - `&Path` - Target chunk file path.
    /// - `&[u8]` - Chunk bytes to write.
    ///
    /// # Returns
    ///
    /// - `Result<(), ChunkStrategyError>` - Result of the write operation.
    fn write_chunk_file(
        &self,
        chunk_path: &Path,
        chunk_data: &[u8],
    ) -> Result<(), ChunkStrategyError> {
        let open_res: Result<File, Error> = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(chunk_path);
        let mut file: File = match open_res {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                let upload_dir: &Path = Path::new(self.get_upload_dir());
                create_dir_all(upload_dir)
                    .map_err(|err: Error| ChunkStrategyError::CreateDirectory(err.to_string()))?;
                if let Some(parent_dir) = chunk_path.parent()
                    && parent_dir != upload_dir
                {
                    create_dir_all(parent_dir).map_err(|err: Error| {
                        ChunkStrategyError::WriteChunk(format!(
                            "Failed to write chunk to {}: {err}",
                            chunk_path.display()
                        ))
                    })?;
                }
                OpenOptions::new()
                    .write(true)
                    .create(true)
                    .truncate(true)
                    .open(chunk_path)
                    .map_err(|err: Error| {
                        ChunkStrategyError::WriteChunk(format!(
                            "Failed to write chunk to {}: {err}",
                            chunk_path.display()
                        ))
                    })?
            }
            Err(error) => {
                return Err(ChunkStrategyError::WriteChunk(format!(
                    "Failed to write chunk to {}: {error}",
                    chunk_path.display()
                )));
            }
        };
        Write::write_all(&mut file, chunk_data).map_err(|error: Error| {
            ChunkStrategyError::WriteChunk(format!(
                "Failed to write chunk to {}: {error}",
                chunk_path.display()
            ))
        })?;
        Ok(())
    }

    /// Streams all uploaded chunk files into the final merged file using a reusable thread-local buffer.
    ///
    /// # Returns
    ///
    /// - `Result<(), ChunkStrategyError>` - Result of the merge I/O operation.
    fn merge_chunks_sync(&self) -> Result<(), ChunkStrategyError> {
        let upload_dir: &str = self.get_upload_dir();
        let final_path: PathBuf = Path::new(upload_dir).join(self.get_file_name());
        let mut output_file: File = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&final_path)
            .map_err(|error: Error| ChunkStrategyError::CreateOutputFile(error.to_string()))?;
        let file_id: &'a str = self.get_file_id();
        let start_idx: usize = self.get_start_chunk_index();
        let total_chunks: usize = self.get_total_chunks();
        let mut chunk_path: PathBuf = PathBuf::with_capacity(upload_dir.len() + file_id.len() + 32);
        MERGE_SCRATCH_BUF.with(|cell: &RefCell<Vec<u8>>| {
            let mut buf: cell::RefMut<'_, Vec<u8>> = cell.borrow_mut();
            buf.clear();
            if buf.capacity() < MERGE_WRITER_CAPACITY {
                buf.reserve(MERGE_WRITER_CAPACITY);
            }
            for idx in start_idx..total_chunks {
                chunk_path.clear();
                chunk_path.push(upload_dir);
                chunk_path.push(self.get_chunk_json_path(file_id, idx));
                let mut chunk_file: File = File::open(&chunk_path).map_err(|error: Error| {
                    ChunkStrategyError::ReadChunk(format!(
                        "Failed to read chunk from {}: {error}",
                        chunk_path.display()
                    ))
                })?;
                loop {
                    let existing_len: usize = buf.len();
                    let cap: usize = buf.capacity();
                    if existing_len == cap {
                        output_file.write_all(&buf).map_err(|error: Error| {
                            ChunkStrategyError::WriteOutput(error.to_string())
                        })?;
                        buf.clear();
                    }
                    let cur_len: usize = buf.len();
                    let avail: usize = (buf.capacity() - cur_len).min(MERGE_COPY_BUF_SIZE);
                    buf.resize(cur_len + avail, 0);
                    let bytes_read: usize = chunk_file
                        .read(&mut buf[cur_len..cur_len + avail])
                        .map_err(|error: Error| {
                            ChunkStrategyError::ReadChunk(format!(
                                "Failed to read chunk from {}: {error}",
                                chunk_path.display()
                            ))
                        })?;
                    buf.truncate(cur_len + bytes_read);
                    if bytes_read == 0 {
                        break;
                    }
                }
                drop(chunk_file);
                let _: Result<(), Error> = remove_file(&chunk_path);
            }
            if !buf.is_empty() {
                output_file
                    .write_all(&buf)
                    .map_err(|error: Error| ChunkStrategyError::WriteOutput(error.to_string()))?;
                buf.clear();
            }
            Ok(())
        })
    }
}

/// Implementation of handle strategy for chunk operations.
impl<'a> HandleStrategy<'a> for ChunkStrategy<'a> {
    /// Saves a chunk with index validation.
    ///
    /// # Arguments
    ///
    /// - `&'a [u8]` - Chunk data.
    /// - `usize` - Chunk index.
    ///
    /// # Returns
    ///
    /// - `Result<(), ChunkStrategyError>` - Result of save operation.
    async fn save_chunk(
        &self,
        chunk_data: &'a [u8],
        chunk_index: usize,
    ) -> Result<(), ChunkStrategyError> {
        let file_id: &'a str = self.get_file_id();
        let total_chunks: usize = self.get_total_chunks();
        let chunk_path: PathBuf = self.get_chunk_path_buf(file_id, chunk_index);
        self.write_chunk_file(&chunk_path, chunk_data)?;
        if let Some(mut state) = UPLOADING_FILES.get_mut(file_id) {
            return state.mark_uploaded(chunk_index, total_chunks);
        }
        let mut entry: RefMut<'_, String, ChunkUploadState> = UPLOADING_FILES
            .entry(file_id.to_owned())
            .or_insert_with(|| ChunkUploadState::with_total(total_chunks));
        entry.mark_uploaded(chunk_index, total_chunks)
    }

    /// Merges all chunks into the final file.
    ///
    /// # Returns
    ///
    /// - `Result<(), ChunkStrategyError>` - Result of merge operation.
    async fn merge_chunks(&self) -> Result<(), ChunkStrategyError> {
        let file_id: &'a str = self.get_file_id();
        let total_chunks: usize = self.get_total_chunks();
        let removed: Option<(String, ChunkUploadState)> = UPLOADING_FILES
            .remove_if(file_id, |_: &String, state: &ChunkUploadState| {
                state.is_complete(total_chunks)
            });
        if removed.is_none() {
            return Err(ChunkStrategyError::Merge);
        }
        self.merge_chunks_sync()
    }
}
