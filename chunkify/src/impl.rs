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
        let overflow: Vec<u8> = if total_chunks > 64 {
            vec![0u8; (total_chunks - 64).div_ceil(8)]
        } else {
            Vec::new()
        };
        let seq_cache: Vec<u8> = SEQ_CACHE_POOL.with(|cell: &UnsafeCell<Vec<u8>>| {
            let slot: &mut Vec<u8> = unsafe { &mut *cell.get() };
            let mut reused: Vec<u8> = mem::take(slot);
            reused.clear();
            reused
        });
        Self {
            total_chunks,
            inline_mask: 0,
            overflow,
            uploaded_count: 0,
            seq_cache,
            seq_valid: true,
            first_chunk_file: None,
            first_chunk_len: 0,
        }
    }

    /// Marks `chunk_index` uploaded and appends to `seq_cache` when chunks arrive sequentially.
    ///
    /// # Arguments
    ///
    /// - `usize` - Chunk index to mark uploaded.
    /// - `usize` - Expected total chunk count.
    /// - `usize` - Configured starting chunk index.
    /// - `&[u8]` - Uploaded chunk bytes.
    /// - `Option<File>` - Optional open file handle for the initial chunk on Unix.
    #[inline(always)]
    fn mark_uploaded(
        &mut self,
        chunk_index: usize,
        total_chunks: usize,
        start_chunk_index: usize,
        chunk_data: &[u8],
        first_handle: Option<File>,
    ) {
        let Self {
            total_chunks: state_total,
            inline_mask,
            overflow,
            uploaded_count,
            seq_cache,
            seq_valid,
            first_chunk_file,
            first_chunk_len,
        } = self;
        if *state_total != total_chunks {
            *state_total = total_chunks;
            *inline_mask = 0;
            *uploaded_count = 0;
            let extra_bytes: usize = if total_chunks > 64 {
                (total_chunks - 64).div_ceil(8)
            } else {
                0
            };
            overflow.clear();
            overflow.resize(extra_bytes, 0);
            seq_cache.clear();
            *seq_valid = true;
            *first_chunk_file = None;
            *first_chunk_len = 0;
        }
        if *seq_valid {
            let expected_idx: usize = start_chunk_index.saturating_add(*uploaded_count);
            let next_bytes: usize = seq_cache.len().saturating_add(chunk_data.len());
            if chunk_index == expected_idx && next_bytes <= MAX_CACHED_MERGE_BYTES {
                if *uploaded_count == 0 {
                    let est: usize = total_chunks
                        .saturating_sub(start_chunk_index)
                        .saturating_mul(chunk_data.len())
                        .min(MAX_CACHED_MERGE_BYTES);
                    if seq_cache.capacity() < est {
                        seq_cache.reserve(est - seq_cache.len());
                    }
                    *first_chunk_file = first_handle;
                    *first_chunk_len = chunk_data.len();
                }
                seq_cache.extend_from_slice(chunk_data);
            } else {
                *seq_valid = false;
                *seq_cache = Vec::new();
                *first_chunk_file = None;
                *first_chunk_len = 0;
            }
        }
        if chunk_index < 64 {
            let bit: u64 = 1u64 << chunk_index;
            if (*inline_mask & bit) == 0 {
                *inline_mask |= bit;
                *uploaded_count += 1;
            }
            return;
        }
        let extra_idx: usize = chunk_index - 64;
        let byte_idx: usize = extra_idx >> 3;
        let bit: u8 = 1u8 << (extra_idx & 7);
        if (overflow[byte_idx] & bit) == 0 {
            overflow[byte_idx] |= bit;
            *uploaded_count += 1;
        }
    }

    /// Returns whether `chunk_index` is currently marked as uploaded.
    ///
    /// # Arguments
    ///
    /// - `usize` - Chunk index (`< total_chunks`).
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the chunk has been uploaded.
    #[inline(always)]
    fn is_uploaded(&self, chunk_index: usize) -> bool {
        let Self {
            inline_mask,
            overflow,
            ..
        } = self;
        if chunk_index < 64 {
            return (*inline_mask & (1u64 << chunk_index)) != 0;
        }
        let extra_idx: usize = chunk_index - 64;
        let byte_idx: usize = extra_idx >> 3;
        (overflow[byte_idx] & (1u8 << (extra_idx & 7))) != 0
    }
}

/// Implementation of chunk strategy methods.
impl<'a> ChunkStrategy<'a> {
    /// Non-generic core constructor for `ChunkStrategy`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Starting chunk index (0-based).
    /// - `&'a str` - Directory path for chunk storage.
    /// - `&'a str` - Unique file identifier.
    /// - `&'a str` - Original filename.
    /// - `usize` - Total chunks count.
    /// - `Box<dyn ChunkNaming<'a>>` - Boxed chunk naming function.
    ///
    /// # Returns
    ///
    /// - `Result<ChunkStrategy<'a>, ChunkStrategyError>` - Result containing strategy or error.
    fn from_boxed(
        start_chunk_index: usize,
        upload_dir: &'a str,
        file_id: &'a str,
        file_name: &'a str,
        total_chunks: usize,
        file_name_func: Box<dyn ChunkNaming<'a>>,
    ) -> Result<ChunkStrategy<'a>, ChunkStrategyError> {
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
            file_name_func,
        })
    }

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
    #[inline(always)]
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
        Self::from_boxed(
            start_chunk_index,
            upload_dir,
            file_id,
            file_name,
            total_chunks,
            Box::new(file_name_func),
        )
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

    /// Returns a sequential cache buffer to the thread-local pool for reuse on future uploads.
    ///
    /// # Arguments
    ///
    /// - `Vec<u8>` - Cache buffer to recycle.
    #[inline(always)]
    fn recycle_seq_cache(mut buf: Vec<u8>) {
        if buf.capacity() == 0 || buf.capacity() > MAX_POOLED_SEQ_CACHE_CAP {
            return;
        }
        buf.clear();
        SEQ_CACHE_POOL.with(|cell: &UnsafeCell<Vec<u8>>| {
            let slot: &mut Vec<u8> = unsafe { &mut *cell.get() };
            if slot.capacity() < buf.capacity() {
                *slot = buf;
            }
        });
    }

    /// Formats a chunk write I/O error with its file path.
    ///
    /// # Arguments
    ///
    /// - `&Path` - Chunk file path.
    /// - `Error` - Underlying I/O error.
    ///
    /// # Returns
    ///
    /// - `ChunkStrategyError` - Formatted `WriteChunk` error.
    #[cold]
    #[inline(never)]
    fn map_write_chunk_err(chunk_path: &Path, error: Error) -> ChunkStrategyError {
        ChunkStrategyError::WriteChunk(format!(
            "Failed to write chunk to {}: {error}",
            chunk_path.display()
        ))
    }

    /// Formats a chunk read I/O error with its file path.
    ///
    /// # Arguments
    ///
    /// - `&Path` - Chunk file path.
    /// - `Error` - Underlying I/O error.
    ///
    /// # Returns
    ///
    /// - `ChunkStrategyError` - Formatted `ReadChunk` error.
    #[cold]
    #[inline(never)]
    fn map_read_chunk_err(chunk_path: &Path, error: Error) -> ChunkStrategyError {
        ChunkStrategyError::ReadChunk(format!(
            "Failed to read chunk from {}: {error}",
            chunk_path.display()
        ))
    }

    /// Formats an output file creation I/O error.
    ///
    /// # Arguments
    ///
    /// - `Error` - Underlying I/O error.
    ///
    /// # Returns
    ///
    /// - `ChunkStrategyError` - Formatted `CreateOutputFile` error.
    #[cold]
    #[inline(never)]
    fn map_create_output_err(error: Error) -> ChunkStrategyError {
        ChunkStrategyError::CreateOutputFile(error.to_string())
    }

    /// Formats an output file write I/O error.
    ///
    /// # Arguments
    ///
    /// - `Error` - Underlying I/O error.
    ///
    /// # Returns
    ///
    /// - `ChunkStrategyError` - Formatted `WriteOutput` error.
    #[cold]
    #[inline(never)]
    fn map_write_output_err(error: Error) -> ChunkStrategyError {
        ChunkStrategyError::WriteOutput(error.to_string())
    }

    /// Writes chunk bytes to `chunk_path`, creating directories lazily only when missing, and returns the open `File`.
    ///
    /// # Arguments
    ///
    /// - `&Path` - Target chunk file path.
    /// - `&[u8]` - Chunk bytes to write.
    ///
    /// # Returns
    ///
    /// - `Result<File, ChunkStrategyError>` - Open file positioned at end of written chunk or error.
    fn write_chunk_file(
        &self,
        chunk_path: &Path,
        chunk_data: &[u8],
    ) -> Result<File, ChunkStrategyError> {
        let mut file: File = match File::create(chunk_path) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                let upload_dir: &Path = Path::new(self.get_upload_dir());
                create_dir_all(upload_dir)
                    .map_err(|err: Error| ChunkStrategyError::CreateDirectory(err.to_string()))?;
                let parent_dir: &Path = chunk_path.parent().unwrap_or(upload_dir);
                if parent_dir != upload_dir {
                    create_dir_all(parent_dir)
                        .map_err(|err: Error| Self::map_write_chunk_err(chunk_path, err))?;
                }
                File::create(chunk_path)
                    .map_err(|err: Error| Self::map_write_chunk_err(chunk_path, err))?
            }
            Err(error) => {
                return Err(Self::map_write_chunk_err(chunk_path, error));
            }
        };
        Write::write_all(&mut file, chunk_data)
            .map_err(|error: Error| Self::map_write_chunk_err(chunk_path, error))?;
        Ok(file)
    }

    /// Writes `data` to `output_file` and truncates trailing bytes when overwriting a larger existing file.
    ///
    /// # Arguments
    ///
    /// - `&mut File` - Open writable output file positioned at offset 0.
    /// - `&[u8]` - Complete output payload bytes.
    ///
    /// # Returns
    ///
    /// - `Result<(), Error>` - Write and optional truncation result.
    #[inline(always)]
    fn write_and_trim_output(output_file: &mut File, data: &[u8]) -> Result<(), Error> {
        output_file.write_all(data)?;
        let target_len: u64 = data.len() as u64;
        if output_file
            .metadata()
            .map(|meta: Metadata| meta.len())
            .unwrap_or(0)
            > target_len
        {
            return output_file.set_len(target_len);
        }
        Ok(())
    }

    /// Removes chunk files for indices `from_idx..total_chunks`, returning `ReadChunk` on the first failure.
    ///
    /// # Arguments
    ///
    /// - `&str` - Upload directory path.
    /// - `&'a str` - Unique file identifier.
    /// - `usize` - First chunk index to remove.
    /// - `usize` - Exclusive upper chunk index bound.
    /// - `&mut PathBuf` - Reusable scratch path buffer.
    ///
    /// # Returns
    ///
    /// - `Result<(), ChunkStrategyError>` - `Ok(())` when all chunk files were removed, or `ReadChunk` error.
    #[inline(always)]
    fn remove_chunk_range(
        &self,
        upload_dir: &str,
        file_id: &'a str,
        from_idx: usize,
        total_chunks: usize,
        chunk_path: &mut PathBuf,
    ) -> Result<(), ChunkStrategyError> {
        for idx in from_idx..total_chunks {
            chunk_path.clear();
            chunk_path.push(upload_dir);
            chunk_path.push(self.get_chunk_json_path(file_id, idx));
            if let Err(error) = remove_file(&chunk_path) {
                return Err(Self::map_read_chunk_err(chunk_path, error));
            }
        }
        Ok(())
    }

    /// Merges all uploaded chunks into the final file, reusing existing inodes on overwrite or renaming on Unix when sequential.
    ///
    /// # Arguments
    ///
    /// - `ChunkUploadState` - Completed upload state removed from `UPLOADING_FILES`.
    ///
    /// # Returns
    ///
    /// - `Result<(), ChunkStrategyError>` - Result of the merge I/O operation.
    fn merge_chunks_with_state(&self, state: ChunkUploadState) -> Result<(), ChunkStrategyError> {
        let upload_dir: &str = self.get_upload_dir();
        let file_id: &'a str = self.get_file_id();
        let start_idx: usize = self.get_start_chunk_index();
        let total_chunks: usize = self.get_total_chunks();
        let final_path: PathBuf = Path::new(upload_dir).join(self.get_file_name());
        let mut chunk_path: PathBuf = PathBuf::with_capacity(upload_dir.len() + file_id.len() + 32);
        let ChunkUploadState {
            seq_cache,
            seq_valid,
            first_chunk_file,
            first_chunk_len,
            ..
        } = state;
        if seq_valid {
            if cfg!(unix)
                && let Some(mut first_file) = first_chunk_file
            {
                match OpenOptions::new().write(true).open(&final_path) {
                    Ok(mut output_file) => {
                        drop(first_file);
                        if let Err(err) = self.remove_chunk_range(
                            upload_dir,
                            file_id,
                            start_idx,
                            total_chunks,
                            &mut chunk_path,
                        ) {
                            Self::recycle_seq_cache(seq_cache);
                            return Err(err);
                        }
                        let write_res: Result<(), Error> =
                            Self::write_and_trim_output(&mut output_file, &seq_cache);
                        Self::recycle_seq_cache(seq_cache);
                        return write_res.map_err(Self::map_write_output_err);
                    }
                    Err(error) if error.kind() == ErrorKind::NotFound => {
                        chunk_path.push(upload_dir);
                        chunk_path.push(self.get_chunk_json_path(file_id, start_idx));
                        let first_path: PathBuf = chunk_path.clone();
                        if let Err(err) = self.remove_chunk_range(
                            upload_dir,
                            file_id,
                            start_idx + 1,
                            total_chunks,
                            &mut chunk_path,
                        ) {
                            Self::recycle_seq_cache(seq_cache);
                            return Err(err);
                        }
                        if let Err(err) = rename(&first_path, &final_path) {
                            Self::recycle_seq_cache(seq_cache);
                            return Err(Self::map_read_chunk_err(&first_path, err));
                        }
                        let tail: &[u8] = &seq_cache[first_chunk_len..];
                        let write_res: Result<(), Error> = if tail.is_empty() {
                            Ok(())
                        } else {
                            first_file.write_all(tail)
                        };
                        Self::recycle_seq_cache(seq_cache);
                        return write_res.map_err(Self::map_write_output_err);
                    }
                    Err(error) => {
                        drop(first_file);
                        Self::recycle_seq_cache(seq_cache);
                        return Err(Self::map_create_output_err(error));
                    }
                }
            }
            let mut output_file: File =
                File::create(&final_path).map_err(Self::map_create_output_err)?;
            if let Err(err) = self.remove_chunk_range(
                upload_dir,
                file_id,
                start_idx,
                total_chunks,
                &mut chunk_path,
            ) {
                Self::recycle_seq_cache(seq_cache);
                return Err(err);
            }
            let write_res: Result<(), Error> = output_file.write_all(&seq_cache);
            Self::recycle_seq_cache(seq_cache);
            return write_res.map_err(Self::map_write_output_err);
        }
        drop(first_chunk_file);
        Self::recycle_seq_cache(seq_cache);
        let mut output_file: File =
            File::create(&final_path).map_err(Self::map_create_output_err)?;
        MERGE_SCRATCH_BUF.with(|cell: &RefCell<Vec<u8>>| {
            let mut buf: cell::RefMut<'_, Vec<u8>> = cell.borrow_mut();
            buf.clear();
            for idx in start_idx..total_chunks {
                chunk_path.clear();
                chunk_path.push(upload_dir);
                chunk_path.push(self.get_chunk_json_path(file_id, idx));
                let mut chunk_file: File = File::open(&chunk_path)
                    .map_err(|error: Error| Self::map_read_chunk_err(&chunk_path, error))?;
                loop {
                    let existing_len: usize = buf.len();
                    let cap: usize = buf.capacity();
                    if existing_len == cap {
                        output_file
                            .write_all(&buf)
                            .map_err(Self::map_write_output_err)?;
                        buf.clear();
                    }
                    let cur_len: usize = buf.len();
                    let avail: usize = (buf.capacity() - cur_len).min(MERGE_COPY_BUF_SIZE);
                    buf.resize(cur_len + avail, 0);
                    let bytes_read: usize = chunk_file
                        .read(&mut buf[cur_len..cur_len + avail])
                        .map_err(|error: Error| Self::map_read_chunk_err(&chunk_path, error))?;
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
                    .map_err(Self::map_write_output_err)?;
                buf.clear();
            }
            Ok(())
        })
    }

    /// Returns the number of distinct chunks currently uploaded for this strategy's file.
    ///
    /// # Returns
    ///
    /// - `usize` - Count of uploaded chunks, or `0` if no active upload matches.
    #[inline]
    pub fn uploaded_count(&self) -> usize {
        let file_id: &str = self.get_file_id();
        let total_chunks: usize = self.get_total_chunks();
        if let Some(state) = UPLOADING_FILES.get(file_id)
            && state.total_chunks == total_chunks
        {
            return state.uploaded_count;
        }
        0
    }

    /// Returns all chunk indices in `start_chunk_index..total_chunks` not yet uploaded.
    ///
    /// # Returns
    ///
    /// - `Vec<usize>` - Ascending list of missing chunk indices.
    #[inline]
    pub fn missing_chunks(&self) -> Vec<usize> {
        let file_id: &str = self.get_file_id();
        let start_idx: usize = self.get_start_chunk_index();
        let total_chunks: usize = self.get_total_chunks();
        if let Some(state) = UPLOADING_FILES.get(file_id)
            && state.total_chunks == total_chunks
        {
            let expected_missing: usize = total_chunks
                .saturating_sub(start_idx)
                .saturating_sub(state.uploaded_count);
            let mut missing: Vec<usize> = Vec::with_capacity(expected_missing);
            for idx in start_idx..total_chunks {
                if !state.is_uploaded(idx) {
                    missing.push(idx);
                }
            }
            return missing;
        }
        (start_idx..total_chunks).collect()
    }

    /// Cancels an in-progress upload, removing tracked state and deleting uploaded chunk files.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of chunk files removed from disk.
    pub fn cancel_upload(&self) -> usize {
        let file_id: &'a str = self.get_file_id();
        let Some((_, state)) = UPLOADING_FILES.remove(file_id) else {
            return 0;
        };
        let upload_dir: &str = self.get_upload_dir();
        let start_idx: usize = self.get_start_chunk_index();
        let total_chunks: usize = state.total_chunks;
        let ChunkUploadState {
            seq_cache,
            first_chunk_file,
            inline_mask,
            overflow,
            ..
        } = state;
        drop(first_chunk_file);
        Self::recycle_seq_cache(seq_cache);
        let check_state: ChunkUploadState = ChunkUploadState {
            total_chunks,
            inline_mask,
            overflow,
            uploaded_count: 0,
            seq_cache: Vec::new(),
            seq_valid: false,
            first_chunk_file: None,
            first_chunk_len: 0,
        };
        let mut chunk_path: PathBuf = PathBuf::with_capacity(upload_dir.len() + file_id.len() + 32);
        let mut removed: usize = 0;
        for idx in start_idx..total_chunks {
            if check_state.is_uploaded(idx) {
                chunk_path.clear();
                chunk_path.push(upload_dir);
                chunk_path.push(self.get_chunk_json_path(file_id, idx));
                if remove_file(&chunk_path).is_ok() {
                    removed += 1;
                }
            }
        }
        removed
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
        let start_idx: usize = self.get_start_chunk_index();
        if chunk_index >= total_chunks {
            return Err(ChunkStrategyError::IndexOutOfBounds(
                chunk_index,
                total_chunks,
            ));
        }
        let upload_dir: &str = self.get_upload_dir();
        let rel: String = self.get_chunk_json_path(file_id, chunk_index);
        let file: File = CHUNK_PATH_SCRATCH.with(|cell: &UnsafeCell<PathBuf>| {
            let path: &mut PathBuf = unsafe { &mut *cell.get() };
            path.clear();
            path.push(upload_dir);
            path.push(&rel);
            self.write_chunk_file(path, chunk_data)
        })?;
        let first_handle: Option<File> =
            if cfg!(unix) && chunk_index == start_idx && rel != *self.get_file_name() {
                Some(file)
            } else {
                drop(file);
                None
            };
        if chunk_index > start_idx
            && let Some(mut state) = UPLOADING_FILES.get_mut(file_id)
        {
            state.mark_uploaded(
                chunk_index,
                total_chunks,
                start_idx,
                chunk_data,
                first_handle,
            );
            return Ok(());
        }
        let mut entry: RefMut<'_, String, ChunkUploadState> = UPLOADING_FILES
            .entry(file_id.to_owned())
            .or_insert_with(|| ChunkUploadState::with_total(total_chunks));
        entry.mark_uploaded(
            chunk_index,
            total_chunks,
            start_idx,
            chunk_data,
            first_handle,
        );
        Ok(())
    }

    /// Merges all chunks into the final file.
    ///
    /// # Returns
    ///
    /// - `Result<(), ChunkStrategyError>` - Result of merge operation.
    async fn merge_chunks(&self) -> Result<(), ChunkStrategyError> {
        let file_id: &'a str = self.get_file_id();
        let total_chunks: usize = self.get_total_chunks();
        let required_chunks: usize = total_chunks.saturating_sub(self.get_start_chunk_index());
        let Some((_, state)) =
            UPLOADING_FILES.remove_if(file_id, |_: &String, state: &ChunkUploadState| {
                state.total_chunks == total_chunks && state.uploaded_count == required_chunks
            })
        else {
            return Err(ChunkStrategyError::Merge);
        };
        self.merge_chunks_with_state(state)
    }
}
