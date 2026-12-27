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
            let cap_need: usize = if start_idx == 0 {
                total_chunks.saturating_sub(state.uploaded_count)
            } else {
                total_chunks.saturating_sub(start_idx)
            };
            let mut missing: Vec<usize> = Vec::with_capacity(cap_need);
            let mut written: usize = 0;
            let dst: *mut usize = missing.as_mut_ptr();
            if start_idx < 64 {
                let inline_end: usize = total_chunks.min(64);
                let count_bits: usize = inline_end - start_idx;
                let range_mask: u64 = if count_bits == 64 {
                    u64::MAX
                } else {
                    ((1u64 << count_bits) - 1) << start_idx
                };
                let mut rem_mask: u64 = (!state.inline_mask) & range_mask;
                while rem_mask != 0 {
                    unsafe {
                        dst.add(written).write(rem_mask.trailing_zeros() as usize);
                    }
                    written += 1;
                    rem_mask &= rem_mask - 1;
                }
            }
            if total_chunks > 64 {
                let ov_start: usize = start_idx.max(64) - 64;
                let ov_end: usize = total_chunks - 64;
                let first_byte: usize = ov_start >> 3;
                let last_byte: usize = (ov_end - 1) >> 3;
                let ov_ptr: *const u8 = state.overflow.as_ptr();
                let mut byte_idx: usize = first_byte;
                if (ov_start & 7) != 0 {
                    let lo_bit: usize = ov_start & 7;
                    let hi_bit: usize = if byte_idx == last_byte {
                        ((ov_end - 1) & 7) + 1
                    } else {
                        8
                    };
                    let valid_mask: u8 = (((1u16 << (hi_bit - lo_bit)) - 1) << lo_bit) as u8;
                    let mut rem: u8 = (!state.overflow[byte_idx]) & valid_mask;
                    let base: usize = 64 + (byte_idx << 3);
                    while rem != 0 {
                        unsafe {
                            dst.add(written)
                                .write(base + (rem.trailing_zeros() as usize));
                        }
                        written += 1;
                        rem &= rem - 1;
                    }
                    byte_idx += 1;
                }
                let full_byte_end: usize = ov_end >> 3;
                while byte_idx + 8 <= full_byte_end {
                    let word: u64 =
                        u64::from_le(unsafe { read_unaligned(ov_ptr.add(byte_idx).cast::<u64>()) });
                    let mut rem: u64 = !word;
                    let base: usize = 64 + (byte_idx << 3);
                    while rem != 0 {
                        unsafe {
                            dst.add(written)
                                .write(base + (rem.trailing_zeros() as usize));
                        }
                        written += 1;
                        rem &= rem - 1;
                    }
                    byte_idx += 8;
                }
                while byte_idx <= last_byte {
                    let hi_bit: usize = if byte_idx == last_byte {
                        ((ov_end - 1) & 7) + 1
                    } else {
                        8
                    };
                    let valid_mask: u8 = ((1u16 << hi_bit) - 1) as u8;
                    let mut rem: u8 = (!state.overflow[byte_idx]) & valid_mask;
                    let base: usize = 64 + (byte_idx << 3);
                    while rem != 0 {
                        unsafe {
                            dst.add(written)
                                .write(base + (rem.trailing_zeros() as usize));
                        }
                        written += 1;
                        rem &= rem - 1;
                    }
                    byte_idx += 1;
                }
            }
            unsafe {
                missing.set_len(written);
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

/// SIMD-accelerated UTF-8 character counting, boundary alignment, and chunk splitting methods.
impl Utf8Chunker {
    /// Counts Unicode scalar values (`char`s) in `input` using 16-byte NEON/SSE2 continuation-byte filtering.
    ///
    /// # Arguments
    ///
    /// - `&str` - Valid UTF-8 string slice.
    ///
    /// # Returns
    ///
    /// - `usize` - Exact count of Unicode scalar values in `input`.
    #[inline]
    pub fn count_chars(input: &str) -> usize {
        let bytes: &[u8] = input.as_bytes();
        let len: usize = bytes.len();
        let mut idx: usize = 0;
        let mut count: usize = 0;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        if len >= 16 {
            let ptr: *const i8 = bytes.as_ptr().cast::<i8>();
            // SAFETY: NEON is baseline on aarch64 and every load stays within `bytes`.
            unsafe {
                let v_thresh: int8x16_t = vdupq_n_s8(UTF8_CONT_THRESHOLD);
                let v_zero: uint8x16_t = vdupq_n_u8(0);
                while idx + 64 <= len {
                    let batch_end: usize = (idx + UTF8_NEON_ACC_BATCH).min(len - 63);
                    let mut a0: uint8x16_t = v_zero;
                    let mut a1: uint8x16_t = v_zero;
                    let mut a2: uint8x16_t = v_zero;
                    let mut a3: uint8x16_t = v_zero;
                    while idx < batch_end {
                        a0 = vsubq_u8(a0, vcgtq_s8(vld1q_s8(ptr.add(idx)), v_thresh));
                        a1 = vsubq_u8(a1, vcgtq_s8(vld1q_s8(ptr.add(idx + 16)), v_thresh));
                        a2 = vsubq_u8(a2, vcgtq_s8(vld1q_s8(ptr.add(idx + 32)), v_thresh));
                        a3 = vsubq_u8(a3, vcgtq_s8(vld1q_s8(ptr.add(idx + 48)), v_thresh));
                        idx += 64;
                    }
                    count += usize::from(vaddlvq_u8(a0))
                        + usize::from(vaddlvq_u8(a1))
                        + usize::from(vaddlvq_u8(a2))
                        + usize::from(vaddlvq_u8(a3));
                }
                let mut acc: uint8x16_t = v_zero;
                while idx + 16 <= len {
                    acc = vsubq_u8(acc, vcgtq_s8(vld1q_s8(ptr.add(idx)), v_thresh));
                    idx += 16;
                }
                count += usize::from(vaddlvq_u8(acc));
            }
        }
        #[cfg(target_arch = "x86_64")]
        if len >= 16 {
            let ptr: *const u8 = bytes.as_ptr();
            // SAFETY: SSE2 is baseline on x86_64 and every load stays within `bytes`.
            unsafe {
                let v_thresh: __m128i = _mm_set1_epi8(UTF8_CONT_THRESHOLD);
                let v_zero: __m128i = _mm_setzero_si128();
                while idx + 64 <= len {
                    let batch_end: usize = (idx + 255 * 64).min(len - 63);
                    let mut a0: __m128i = v_zero;
                    let mut a1: __m128i = v_zero;
                    let mut a2: __m128i = v_zero;
                    let mut a3: __m128i = v_zero;
                    while idx < batch_end {
                        a0 = _mm_sub_epi8(
                            a0,
                            _mm_cmpgt_epi8(
                                _mm_loadu_si128(ptr.add(idx).cast::<__m128i>()),
                                v_thresh,
                            ),
                        );
                        a1 = _mm_sub_epi8(
                            a1,
                            _mm_cmpgt_epi8(
                                _mm_loadu_si128(ptr.add(idx + 16).cast::<__m128i>()),
                                v_thresh,
                            ),
                        );
                        a2 = _mm_sub_epi8(
                            a2,
                            _mm_cmpgt_epi8(
                                _mm_loadu_si128(ptr.add(idx + 32).cast::<__m128i>()),
                                v_thresh,
                            ),
                        );
                        a3 = _mm_sub_epi8(
                            a3,
                            _mm_cmpgt_epi8(
                                _mm_loadu_si128(ptr.add(idx + 48).cast::<__m128i>()),
                                v_thresh,
                            ),
                        );
                        idx += 64;
                    }
                    let s0: __m128i = _mm_sad_epu8(a0, v_zero);
                    let s1: __m128i = _mm_sad_epu8(a1, v_zero);
                    let s2: __m128i = _mm_sad_epu8(a2, v_zero);
                    let s3: __m128i = _mm_sad_epu8(a3, v_zero);
                    let sum01: usize = (_mm_cvtsi128_si64(s0) as usize)
                        + (_mm_cvtsi128_si64(_mm_srli_si128::<8>(s0)) as usize)
                        + (_mm_cvtsi128_si64(s1) as usize)
                        + (_mm_cvtsi128_si64(_mm_srli_si128::<8>(s1)) as usize);
                    let sum23: usize = (_mm_cvtsi128_si64(s2) as usize)
                        + (_mm_cvtsi128_si64(_mm_srli_si128::<8>(s2)) as usize)
                        + (_mm_cvtsi128_si64(s3) as usize)
                        + (_mm_cvtsi128_si64(_mm_srli_si128::<8>(s3)) as usize);
                    count += sum01 + sum23;
                }
                while idx + 16 <= len {
                    let v: __m128i = _mm_loadu_si128(ptr.add(idx).cast::<__m128i>());
                    let mask: i32 = _mm_movemask_epi8(_mm_cmpgt_epi8(v, v_thresh));
                    count += (mask as u32).count_ones() as usize;
                    idx += 16;
                }
            }
        }
        while idx < len {
            count += usize::from((bytes[idx] as i8) >= UTF8_LEAD_MIN_I8);
            idx += 1;
        }
        count
    }

    /// Returns the largest valid UTF-8 character boundary byte index `<= index`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Valid UTF-8 string slice.
    /// - `usize` - Candidate byte offset.
    ///
    /// # Returns
    ///
    /// - `usize` - Largest valid UTF-8 boundary offset `<= index.min(input.len())`.
    #[inline(always)]
    pub fn floor_char_boundary(input: &str, index: usize) -> usize {
        let bytes: &[u8] = input.as_bytes();
        let len: usize = bytes.len();
        if index >= len {
            return len;
        }
        let mut pos: usize = index;
        while (bytes[pos] as i8) < UTF8_LEAD_MIN_I8 {
            pos -= 1;
        }
        pos
    }

    /// Checks whether all bytes in `slice` are 7-bit ASCII (`< 0x80`) via 64-byte SIMD OR reduction.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Input byte slice to inspect.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` iff every byte is strictly less than `0x80`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn is_all_ascii_simd(slice: &[u8]) -> bool {
        let len: usize = slice.len();
        let ptr: *const u8 = slice.as_ptr();
        let mut i: usize = 0;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        unsafe {
            while i + 256 <= len {
                let p: *const u8 = ptr.add(i);
                let o0: uint8x16_t = vorrq_u8(
                    vorrq_u8(vld1q_u8(p), vld1q_u8(p.add(16))),
                    vorrq_u8(vld1q_u8(p.add(32)), vld1q_u8(p.add(48))),
                );
                let o1: uint8x16_t = vorrq_u8(
                    vorrq_u8(vld1q_u8(p.add(64)), vld1q_u8(p.add(80))),
                    vorrq_u8(vld1q_u8(p.add(96)), vld1q_u8(p.add(112))),
                );
                let o2: uint8x16_t = vorrq_u8(
                    vorrq_u8(vld1q_u8(p.add(128)), vld1q_u8(p.add(144))),
                    vorrq_u8(vld1q_u8(p.add(160)), vld1q_u8(p.add(176))),
                );
                let o3: uint8x16_t = vorrq_u8(
                    vorrq_u8(vld1q_u8(p.add(192)), vld1q_u8(p.add(208))),
                    vorrq_u8(vld1q_u8(p.add(224)), vld1q_u8(p.add(240))),
                );
                if vmaxvq_u8(vorrq_u8(vorrq_u8(o0, o1), vorrq_u8(o2, o3))) >= 0x80 {
                    return false;
                }
                i += 256;
            }
            while i + 64 <= len {
                let v0: uint8x16_t = vld1q_u8(ptr.add(i));
                let v1: uint8x16_t = vld1q_u8(ptr.add(i + 16));
                let v2: uint8x16_t = vld1q_u8(ptr.add(i + 32));
                let v3: uint8x16_t = vld1q_u8(ptr.add(i + 48));
                let or_all: uint8x16_t = vorrq_u8(vorrq_u8(v0, v1), vorrq_u8(v2, v3));
                if vmaxvq_u8(or_all) >= 0x80 {
                    return false;
                }
                i += 64;
            }
            while i + 16 <= len {
                if vmaxvq_u8(vld1q_u8(ptr.add(i))) >= 0x80 {
                    return false;
                }
                i += 16;
            }
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            while i + 64 <= len {
                let v0: __m128i = _mm_loadu_si128(ptr.add(i).cast::<__m128i>());
                let v1: __m128i = _mm_loadu_si128(ptr.add(i + 16).cast::<__m128i>());
                let v2: __m128i = _mm_loadu_si128(ptr.add(i + 32).cast::<__m128i>());
                let v3: __m128i = _mm_loadu_si128(ptr.add(i + 48).cast::<__m128i>());
                let or_all: __m128i = _mm_or_si128(_mm_or_si128(v0, v1), _mm_or_si128(v2, v3));
                if _mm_movemask_epi8(or_all) != 0 {
                    return false;
                }
                i += 64;
            }
            while i + 16 <= len {
                if _mm_movemask_epi8(_mm_loadu_si128(ptr.add(i).cast::<__m128i>())) != 0 {
                    return false;
                }
                i += 16;
            }
        }
        while i + 8 <= len {
            let w: u64 = unsafe { read_unaligned(ptr.add(i).cast::<u64>()) };
            if (w & 0x8080_8080_8080_8080) != 0 {
                return false;
            }
            i += 8;
        }
        while i < len {
            if unsafe { *ptr.add(i) } >= 0x80 {
                return false;
            }
            i += 1;
        }
        true
    }

    /// Advances `count` Unicode scalar values from UTF-8 boundary `start` using 16-byte SIMD scanning.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Valid UTF-8 bytes.
    /// - `usize` - Starting UTF-8 character boundary offset (`< bytes.len()`).
    /// - `usize` - Positive number of characters to advance.
    ///
    /// # Returns
    ///
    /// - `usize` - Ending UTF-8 character boundary offset (`<= bytes.len()`).
    #[inline]
    fn advance_chars(bytes: &[u8], start: usize, count: usize) -> usize {
        let len: usize = bytes.len();
        if count >= len - start {
            return len;
        }
        let mut target: usize = count + 1;
        let mut pos: usize = start;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        if pos + 16 <= len {
            let ptr: *const i8 = bytes.as_ptr().cast::<i8>();
            // SAFETY: NEON is baseline on aarch64 and every load stays within `bytes`.
            unsafe {
                let v_thresh: int8x16_t = vdupq_n_s8(UTF8_CONT_THRESHOLD);
                let v_weights: uint8x16_t = vld1q_u8(NEON_LANE_BIT_WEIGHTS.as_ptr());
                while target > 256 && pos + 256 <= len {
                    let mut a0: int8x16_t = vdupq_n_s8(0);
                    let mut a1: int8x16_t = vdupq_n_s8(0);
                    let mut a2: int8x16_t = vdupq_n_s8(0);
                    let mut a3: int8x16_t = vdupq_n_s8(0);
                    let mut step: usize = 0;
                    while step < 4 {
                        let base: usize = pos + step * 64;
                        a0 = vaddq_s8(
                            a0,
                            vreinterpretq_s8_u8(vcgtq_s8(vld1q_s8(ptr.add(base)), v_thresh)),
                        );
                        a1 = vaddq_s8(
                            a1,
                            vreinterpretq_s8_u8(vcgtq_s8(vld1q_s8(ptr.add(base + 16)), v_thresh)),
                        );
                        a2 = vaddq_s8(
                            a2,
                            vreinterpretq_s8_u8(vcgtq_s8(vld1q_s8(ptr.add(base + 32)), v_thresh)),
                        );
                        a3 = vaddq_s8(
                            a3,
                            vreinterpretq_s8_u8(vcgtq_s8(vld1q_s8(ptr.add(base + 48)), v_thresh)),
                        );
                        step += 1;
                    }
                    let sum256: int8x16_t = vaddq_s8(vaddq_s8(a0, a1), vaddq_s8(a2, a3));
                    target -= (-vaddlvq_s8(sum256)) as usize;
                    pos += 256;
                }
                while target > 64 && pos + 64 <= len {
                    let a0: int8x16_t =
                        vreinterpretq_s8_u8(vcgtq_s8(vld1q_s8(ptr.add(pos)), v_thresh));
                    let a1: int8x16_t =
                        vreinterpretq_s8_u8(vcgtq_s8(vld1q_s8(ptr.add(pos + 16)), v_thresh));
                    let a2: int8x16_t =
                        vreinterpretq_s8_u8(vcgtq_s8(vld1q_s8(ptr.add(pos + 32)), v_thresh));
                    let a3: int8x16_t =
                        vreinterpretq_s8_u8(vcgtq_s8(vld1q_s8(ptr.add(pos + 48)), v_thresh));
                    let sum64: int8x16_t = vaddq_s8(vaddq_s8(a0, a1), vaddq_s8(a2, a3));
                    target -= (-vaddlvq_s8(sum64)) as usize;
                    pos += 64;
                }
                while target > 32 && pos + 32 <= len {
                    let a0: int8x16_t =
                        vreinterpretq_s8_u8(vcgtq_s8(vld1q_s8(ptr.add(pos)), v_thresh));
                    let a1: int8x16_t =
                        vreinterpretq_s8_u8(vcgtq_s8(vld1q_s8(ptr.add(pos + 16)), v_thresh));
                    let sum32: int8x16_t = vaddq_s8(a0, a1);
                    target -= (-vaddlvq_s8(sum32)) as usize;
                    pos += 32;
                }
                while pos + 16 <= len {
                    let v: int8x16_t = vld1q_s8(ptr.add(pos));
                    let lead: uint8x16_t = vcgtq_s8(v, v_thresh);
                    let chunk_chars: usize = (-vaddlvq_s8(vreinterpretq_s8_u8(lead))) as usize;
                    if chunk_chars < target {
                        target -= chunk_chars;
                        pos += 16;
                        continue;
                    }
                    if chunk_chars == 16 {
                        return pos + target - 1;
                    }
                    let weighted: uint8x16_t = vandq_u8(lead, v_weights);
                    let lo: u32 = u32::from(vaddv_u8(vget_low_u8(weighted)));
                    let hi: u32 = u32::from(vaddv_u8(vget_high_u8(weighted)));
                    let mut mask: u32 = lo | (hi << 8);
                    let mut skip: usize = target - 1;
                    while skip > 0 {
                        mask &= mask - 1;
                        skip -= 1;
                    }
                    return pos + (mask.trailing_zeros() as usize);
                }
            }
        }
        #[cfg(target_arch = "x86_64")]
        if pos + 16 <= len {
            let ptr: *const u8 = bytes.as_ptr();
            // SAFETY: SSE2 is baseline on x86_64 and every load stays within `bytes`.
            unsafe {
                let v_thresh: __m128i = _mm_set1_epi8(UTF8_CONT_THRESHOLD);
                let v_zero: __m128i = _mm_setzero_si128();
                while target > 64 && pos + 64 <= len {
                    let a0: __m128i = _mm_sub_epi8(
                        v_zero,
                        _mm_cmpgt_epi8(_mm_loadu_si128(ptr.add(pos).cast::<__m128i>()), v_thresh),
                    );
                    let a1: __m128i = _mm_sub_epi8(
                        v_zero,
                        _mm_cmpgt_epi8(
                            _mm_loadu_si128(ptr.add(pos + 16).cast::<__m128i>()),
                            v_thresh,
                        ),
                    );
                    let a2: __m128i = _mm_sub_epi8(
                        v_zero,
                        _mm_cmpgt_epi8(
                            _mm_loadu_si128(ptr.add(pos + 32).cast::<__m128i>()),
                            v_thresh,
                        ),
                    );
                    let a3: __m128i = _mm_sub_epi8(
                        v_zero,
                        _mm_cmpgt_epi8(
                            _mm_loadu_si128(ptr.add(pos + 48).cast::<__m128i>()),
                            v_thresh,
                        ),
                    );
                    let sum: __m128i = _mm_sad_epu8(
                        _mm_add_epi8(_mm_add_epi8(a0, a1), _mm_add_epi8(a2, a3)),
                        v_zero,
                    );
                    let chars64: usize = (_mm_cvtsi128_si64(sum) as usize)
                        + (_mm_cvtsi128_si64(_mm_srli_si128::<8>(sum)) as usize);
                    target -= chars64;
                    pos += 64;
                }
                while pos + 16 <= len {
                    let v: __m128i = _mm_loadu_si128(ptr.add(pos).cast::<__m128i>());
                    let mut mask: u32 = _mm_movemask_epi8(_mm_cmpgt_epi8(v, v_thresh)) as u32;
                    let chunk_chars: usize = mask.count_ones() as usize;
                    if chunk_chars < target {
                        target -= chunk_chars;
                        pos += 16;
                        continue;
                    }
                    if chunk_chars == 16 {
                        return pos + target - 1;
                    }
                    let mut skip: usize = target - 1;
                    while skip > 0 {
                        mask &= mask - 1;
                        skip -= 1;
                    }
                    return pos + (mask.trailing_zeros() as usize);
                }
            }
        }
        while pos < len {
            if (bytes[pos] as i8) >= UTF8_LEAD_MIN_I8 {
                target -= 1;
                if target == 0 {
                    return pos;
                }
            }
            pos += 1;
        }
        len
    }

    /// Computes a 64-bit bitmask marking every UTF-8 leading byte (`(b as i8) > -65`) in `ptr[0..64]`.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to at least 64 readable bytes of valid UTF-8.
    ///
    /// # Returns
    ///
    /// - `u64` - Bitmask with bit `k` set iff byte `k` begins a Unicode scalar value.
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    #[cfg(target_endian = "little")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn utf8_lead_mask_64(ptr: *const u8) -> u64 {
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        unsafe {
            let p: *const i8 = ptr.cast::<i8>();
            let v_thresh: int8x16_t = vdupq_n_s8(UTF8_CONT_THRESHOLD);
            let bm: uint8x16_t = vld1q_u8(NEON_LANE_BIT_WEIGHTS.as_ptr());
            let m0: uint8x16_t = vandq_u8(vcgtq_s8(vld1q_s8(p), v_thresh), bm);
            let m1: uint8x16_t = vandq_u8(vcgtq_s8(vld1q_s8(p.add(16)), v_thresh), bm);
            let m2: uint8x16_t = vandq_u8(vcgtq_s8(vld1q_s8(p.add(32)), v_thresh), bm);
            let m3: uint8x16_t = vandq_u8(vcgtq_s8(vld1q_s8(p.add(48)), v_thresh), bm);
            let p0: uint8x16_t = vpaddq_u8(m0, m1);
            let p1: uint8x16_t = vpaddq_u8(m2, m3);
            let q0: uint8x16_t = vpaddq_u8(p0, p1);
            let q1: uint8x16_t = vpaddq_u8(q0, q0);
            vgetq_lane_u64::<0>(vreinterpretq_u64_u8(q1))
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            let v_thresh: __m128i = _mm_set1_epi8(UTF8_CONT_THRESHOLD);
            let mut mask: u64 = _mm_movemask_epi8(_mm_cmpgt_epi8(
                _mm_loadu_si128(ptr.cast::<__m128i>()),
                v_thresh,
            )) as u32 as u64;
            mask |= (_mm_movemask_epi8(_mm_cmpgt_epi8(
                _mm_loadu_si128(ptr.add(16).cast::<__m128i>()),
                v_thresh,
            )) as u32 as u64)
                << 16;
            mask |= (_mm_movemask_epi8(_mm_cmpgt_epi8(
                _mm_loadu_si128(ptr.add(32).cast::<__m128i>()),
                v_thresh,
            )) as u32 as u64)
                << 32;
            mask |= (_mm_movemask_epi8(_mm_cmpgt_epi8(
                _mm_loadu_si128(ptr.add(48).cast::<__m128i>()),
                v_thresh,
            )) as u32 as u64)
                << 48;
            mask
        }
    }

    /// Computes the 8-byte cumulative popcount prefix sum of `mask` in general-purpose registers.
    ///
    /// # Arguments
    ///
    /// - `u64` - 64-bit bitmask.
    ///
    /// # Returns
    ///
    /// - `u64` - Packed 8-byte inclusive cumulative popcount prefix word.
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    #[cfg(target_endian = "little")]
    #[inline(always)]
    fn swar_popcount_prefix(mask: u64) -> u64 {
        let mut s: u64 = mask - ((mask >> 1) & 0x5555_5555_5555_5555);
        s = (s & 0x3333_3333_3333_3333) + ((s >> 2) & 0x3333_3333_3333_3333);
        s = (s + (s >> 4)) & 0x0F0F_0F0F_0F0F_0F0F;
        s.wrapping_mul(0x0101_0101_0101_0101)
    }

    /// Selects the 0-based bit position of the `k`-th set bit in `mask` using a hoisted SWAR `prefix` word.
    ///
    /// # Arguments
    ///
    /// - `u64` - Non-zero 64-bit bitmask containing at least `k + 1` set bits.
    /// - `u64` - Precomputed cumulative popcount prefix word from [`Self::swar_popcount_prefix`].
    /// - `usize` - Zero-based rank of the target set bit (`0..mask.count_ones()`).
    ///
    /// # Returns
    ///
    /// - `usize` - Bit index in `0..64` of the `k`-th set bit.
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    #[cfg(target_endian = "little")]
    #[inline(always)]
    fn select_with_prefix(mask: u64, prefix: u64, k: usize) -> usize {
        let k_broad: u64 = (k as u64).wrapping_mul(0x0101_0101_0101_0101);
        let lt: u64 =
            (k_broad | 0x8080_8080_8080_8080).wrapping_sub(prefix) & 0x8080_8080_8080_8080;
        let byte_shift: usize = ((!lt & 0x8080_8080_8080_8080).trailing_zeros() as usize) & !7;
        let prev_cnt: usize = (((prefix << 8) >> byte_shift) & 0xFF) as usize;
        let target_byte: usize = ((mask >> byte_shift) & 0xFF) as usize;
        let in_byte: usize = unsafe {
            usize::from(
                *SELECT_BYTE_BIT_LUT
                    .get_unchecked(target_byte)
                    .get_unchecked(k - prev_cnt),
            )
        };
        byte_shift + in_byte
    }

    /// Counts UTF-8 leading bytes in a 64-byte SIMD block without constructing a bitmask.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to at least 64 readable bytes.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of UTF-8 lead bytes in `ptr[0..64]`.
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    #[cfg(target_endian = "little")]
    #[inline(always)]
    unsafe fn count_utf8_leads_64(ptr: *const u8) -> usize {
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        unsafe {
            let p: *const i8 = ptr.cast::<i8>();
            let v_thresh: int8x16_t = vdupq_n_s8(UTF8_CONT_THRESHOLD);
            let mut acc: uint8x16_t = vsubq_u8(vdupq_n_u8(0), vcgtq_s8(vld1q_s8(p), v_thresh));
            acc = vsubq_u8(acc, vcgtq_s8(vld1q_s8(p.add(16)), v_thresh));
            acc = vsubq_u8(acc, vcgtq_s8(vld1q_s8(p.add(32)), v_thresh));
            acc = vsubq_u8(acc, vcgtq_s8(vld1q_s8(p.add(48)), v_thresh));
            usize::from(vaddlvq_u8(acc))
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            let v_thresh: __m128i = _mm_set1_epi8(UTF8_CONT_THRESHOLD);
            let v_zero: __m128i = _mm_setzero_si128();
            let mut acc: __m128i = _mm_sub_epi8(
                v_zero,
                _mm_cmpgt_epi8(_mm_loadu_si128(ptr.cast::<__m128i>()), v_thresh),
            );
            acc = _mm_sub_epi8(
                acc,
                _mm_cmpgt_epi8(_mm_loadu_si128(ptr.add(16).cast::<__m128i>()), v_thresh),
            );
            acc = _mm_sub_epi8(
                acc,
                _mm_cmpgt_epi8(_mm_loadu_si128(ptr.add(32).cast::<__m128i>()), v_thresh),
            );
            acc = _mm_sub_epi8(
                acc,
                _mm_cmpgt_epi8(_mm_loadu_si128(ptr.add(48).cast::<__m128i>()), v_thresh),
            );
            let sad: __m128i = _mm_sad_epu8(acc, v_zero);
            (_mm_cvtsi128_si64(sad) as usize)
                + (_mm_cvtsi128_si64(_mm_srli_si128::<8>(sad)) as usize)
        }
    }

    /// Streams UTF-8 character-count chunks from `pos` onward via 64-byte SIMD lead-byte bitmasks directly into `dst`.
    ///
    /// # Arguments
    ///
    /// - `&'a str` - Valid UTF-8 input slice.
    /// - `usize` - Starting UTF-8 character boundary offset (`< input.len()`).
    /// - `usize` - Positive maximum character count per chunk.
    /// - `*mut &'a str` - Destination pointer with capacity `>= written + (input.len() - pos).div_ceil(max_chars)`.
    /// - `usize` - Current initialized prefix length at `dst`.
    ///
    /// # Returns
    ///
    /// - `usize` - Total number of written slices in `dst`.
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    #[cfg(target_endian = "little")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn split_chars_stream_64<'a>(
        input: &'a str,
        start_pos: usize,
        max_chars: usize,
        dst: *mut &'a str,
        mut written: usize,
    ) -> usize {
        let bytes: &[u8] = input.as_bytes();
        let len: usize = bytes.len();
        let ptr: *const u8 = bytes.as_ptr();
        let mut chunk_start: usize = start_pos;
        let mut blk: usize = start_pos;
        let mut rem_chars: usize = max_chars;
        let mut first_block: bool = true;
        unsafe {
            while blk + 64 <= len {
                if rem_chars > 64 {
                    if !first_block && rem_chars > 256 && blk + 256 <= len {
                        let c256: usize = Self::count_utf8_leads_64(ptr.add(blk))
                            + Self::count_utf8_leads_64(ptr.add(blk + 64))
                            + Self::count_utf8_leads_64(ptr.add(blk + 128))
                            + Self::count_utf8_leads_64(ptr.add(blk + 192));
                        rem_chars -= c256;
                        blk += 256;
                        continue;
                    }
                    let c64: usize =
                        Self::count_utf8_leads_64(ptr.add(blk)) - usize::from(first_block);
                    first_block = false;
                    rem_chars -= c64;
                    blk += 64;
                    continue;
                }
                let raw_mask: u64 = Self::utf8_lead_mask_64(ptr.add(blk));
                let periodic: Option<(usize, usize, usize)> = match raw_mask {
                    u64::MAX => Some((1, 0, 64)),
                    UTF8_MASK_2B_P0 => Some((2, 0, 32)),
                    UTF8_MASK_2B_P1 => Some((2, 1, 32)),
                    UTF8_MASK_3B_P0 => Some((3, 0, 22)),
                    UTF8_MASK_3B_P1 => Some((3, 1, 21)),
                    UTF8_MASK_3B_P2 => Some((3, 2, 21)),
                    UTF8_MASK_4B_P0 => Some((4, 0, 16)),
                    UTF8_MASK_4B_P1 => Some((4, 1, 16)),
                    UTF8_MASK_4B_P2 => Some((4, 2, 16)),
                    UTF8_MASK_4B_P3 => Some((4, 3, 16)),
                    _ => None,
                };
                if let Some((step, mut first_off, mut avail)) = periodic {
                    if first_block {
                        first_block = false;
                        first_off += step;
                        avail -= 1;
                    }
                    if avail < rem_chars {
                        rem_chars -= avail;
                        blk += 64;
                        continue;
                    }
                    let stride: usize = max_chars * step;
                    let mut off: usize = blk + first_off + (rem_chars - 1) * step;
                    let mut rem_a: usize = avail - rem_chars;
                    dst.add(written)
                        .write(input.get_unchecked(chunk_start..off));
                    written += 1;
                    chunk_start = off;
                    let max4: usize = max_chars.saturating_mul(4);
                    while rem_a >= max4 {
                        let o1: usize = off + stride;
                        let o2: usize = o1 + stride;
                        let o3: usize = o2 + stride;
                        let o4: usize = o3 + stride;
                        dst.add(written).write(input.get_unchecked(chunk_start..o1));
                        dst.add(written + 1).write(input.get_unchecked(o1..o2));
                        dst.add(written + 2).write(input.get_unchecked(o2..o3));
                        dst.add(written + 3).write(input.get_unchecked(o3..o4));
                        written += 4;
                        off = o4;
                        chunk_start = o4;
                        rem_a -= max4;
                    }
                    while rem_a >= max_chars {
                        off += stride;
                        dst.add(written)
                            .write(input.get_unchecked(chunk_start..off));
                        written += 1;
                        chunk_start = off;
                        rem_a -= max_chars;
                    }
                    rem_chars = max_chars - rem_a;
                    blk += 64;
                    continue;
                }
                let mut mask: u64 = if first_block {
                    first_block = false;
                    raw_mask & !1u64
                } else {
                    raw_mask
                };
                let avail: usize = mask.count_ones() as usize;
                if avail >= rem_chars {
                    if max_chars == 1 {
                        let mut rem_n: usize = avail;
                        while rem_n >= 4 {
                            let e0: usize = blk + (mask.trailing_zeros() as usize);
                            mask &= mask - 1;
                            let e1: usize = blk + (mask.trailing_zeros() as usize);
                            mask &= mask - 1;
                            let e2: usize = blk + (mask.trailing_zeros() as usize);
                            mask &= mask - 1;
                            let e3: usize = blk + (mask.trailing_zeros() as usize);
                            mask &= mask - 1;
                            dst.add(written).write(input.get_unchecked(chunk_start..e0));
                            dst.add(written + 1).write(input.get_unchecked(e0..e1));
                            dst.add(written + 2).write(input.get_unchecked(e1..e2));
                            dst.add(written + 3).write(input.get_unchecked(e2..e3));
                            written += 4;
                            chunk_start = e3;
                            rem_n -= 4;
                        }
                        while mask != 0 {
                            let end: usize = blk + (mask.trailing_zeros() as usize);
                            mask &= mask - 1;
                            dst.add(written)
                                .write(input.get_unchecked(chunk_start..end));
                            written += 1;
                            chunk_start = end;
                        }
                        rem_chars = 1;
                    } else {
                        let prefix: u64 = Self::swar_popcount_prefix(mask);
                        let mut rank: usize = rem_chars - 1;
                        while rank < avail {
                            let bit_pos: usize = Self::select_with_prefix(mask, prefix, rank);
                            let end: usize = blk + bit_pos;
                            dst.add(written)
                                .write(input.get_unchecked(chunk_start..end));
                            written += 1;
                            chunk_start = end;
                            rank += max_chars;
                        }
                        rem_chars = rank + 1 - avail;
                    }
                } else {
                    rem_chars -= avail;
                }
                blk += 64;
            }
            let mut pos: usize = blk;
            while pos < len {
                if (*ptr.add(pos) as i8) >= UTF8_LEAD_MIN_I8 {
                    rem_chars -= 1;
                    if rem_chars == 0 {
                        dst.add(written)
                            .write(input.get_unchecked(chunk_start..pos));
                        written += 1;
                        chunk_start = pos;
                        rem_chars = max_chars;
                    }
                }
                pos += 1;
            }
            dst.add(written)
                .write(input.get_unchecked(chunk_start..len));
            written += 1;
        }
        written
    }

    /// Splits `input` into UTF-8 safe slices each at most `max_bytes` bytes (or one multi-byte char if wider), writing into `out`.
    ///
    /// # Arguments
    ///
    /// - `&'a str` - Valid UTF-8 input slice.
    /// - `usize` - Target maximum byte size per chunk.
    /// - `&mut Vec<&'a str>` - Reusable destination vector cleared before writing.
    #[inline]
    pub fn split_by_bytes_into<'a>(input: &'a str, max_bytes: usize, out: &mut Vec<&'a str>) {
        out.clear();
        let bytes: &[u8] = input.as_bytes();
        let len: usize = bytes.len();
        if len == 0 || max_bytes == 0 {
            return;
        }
        let est: usize = len.div_ceil(max_bytes);
        out.reserve(est);
        let mut pos: usize = 0;
        let stride4: usize = max_bytes.saturating_mul(4);
        if max_bytes <= 32 && len >= 64 && Self::is_all_ascii_simd(bytes) {
            let dst: *mut &'a str = out.as_mut_ptr();
            let mut written: usize = 0;
            let step2: usize = max_bytes * 2;
            let step3: usize = max_bytes * 3;
            while pos + stride4 <= len {
                unsafe {
                    dst.add(written)
                        .write(input.get_unchecked(pos..pos + max_bytes));
                    dst.add(written + 1)
                        .write(input.get_unchecked(pos + max_bytes..pos + step2));
                    dst.add(written + 2)
                        .write(input.get_unchecked(pos + step2..pos + step3));
                    dst.add(written + 3)
                        .write(input.get_unchecked(pos + step3..pos + stride4));
                }
                written += 4;
                pos += stride4;
            }
            while pos < len {
                let end: usize = (pos + max_bytes).min(len);
                unsafe {
                    dst.add(written).write(input.get_unchecked(pos..end));
                }
                written += 1;
                pos = end;
            }
            unsafe {
                out.set_len(written);
            }
            return;
        }
        if max_bytes >= 4 && stride4 < len {
            let ptr: *const u8 = bytes.as_ptr();
            let step2: usize = max_bytes * 2;
            let step3: usize = max_bytes * 3;
            let mut dst: *mut &'a str = out.as_mut_ptr();
            let mut written: usize = 0;
            let mut cap: usize = out.capacity();
            while pos + stride4 < len {
                let b1: u8 = unsafe { *ptr.add(pos + max_bytes) };
                let b2: u8 = unsafe { *ptr.add(pos + step2) };
                let b3: u8 = unsafe { *ptr.add(pos + step3) };
                let b4: u8 = unsafe { *ptr.add(pos + stride4) };
                let is_b1: bool = (b1 as i8) >= UTF8_LEAD_MIN_I8;
                let is_b2: bool = (b2 as i8) >= UTF8_LEAD_MIN_I8;
                let is_b3: bool = (b3 as i8) >= UTF8_LEAD_MIN_I8;
                let is_b4: bool = (b4 as i8) >= UTF8_LEAD_MIN_I8;
                if (is_b1 & is_b2) & (is_b3 & is_b4) {
                    if written + 4 > cap {
                        unsafe {
                            out.set_len(written);
                        }
                        out.reserve(written.max(4));
                        dst = out.as_mut_ptr();
                        cap = out.capacity();
                    }
                    unsafe {
                        dst.add(written)
                            .write(input.get_unchecked(pos..pos + max_bytes));
                        dst.add(written + 1)
                            .write(input.get_unchecked(pos + max_bytes..pos + step2));
                        dst.add(written + 2)
                            .write(input.get_unchecked(pos + step2..pos + step3));
                        dst.add(written + 3)
                            .write(input.get_unchecked(pos + step3..pos + stride4));
                    }
                    written += 4;
                    pos += stride4;
                    continue;
                }
                let mut end: usize = pos + max_bytes;
                while (unsafe { *ptr.add(end) } as i8) < UTF8_LEAD_MIN_I8 {
                    end -= 1;
                }
                let step: usize = end - pos;
                let back: usize = max_bytes - step;
                if back > 0 {
                    let min_lead: u8 = match back {
                        1 => 0xC0,
                        2 => 0xE0,
                        _ => 0xF0,
                    };
                    let s2: usize = step * 2;
                    let s3: usize = step * 3;
                    let s4: usize = step * 4;
                    if (unsafe { *ptr.add(pos + s2) } >= min_lead)
                        & (unsafe { *ptr.add(pos + s3) } >= min_lead)
                        & (unsafe { *ptr.add(pos + s4) } >= min_lead)
                    {
                        if written + 4 > cap {
                            unsafe {
                                out.set_len(written);
                            }
                            out.reserve(written.max(4));
                            dst = out.as_mut_ptr();
                            cap = out.capacity();
                        }
                        unsafe {
                            dst.add(written).write(input.get_unchecked(pos..pos + step));
                            dst.add(written + 1)
                                .write(input.get_unchecked(pos + step..pos + s2));
                            dst.add(written + 2)
                                .write(input.get_unchecked(pos + s2..pos + s3));
                            dst.add(written + 3)
                                .write(input.get_unchecked(pos + s3..pos + s4));
                        }
                        written += 4;
                        pos += s4;
                        continue;
                    }
                }
                if written == cap {
                    unsafe {
                        out.set_len(written);
                    }
                    out.reserve(written.max(4));
                    dst = out.as_mut_ptr();
                    cap = out.capacity();
                }
                unsafe {
                    dst.add(written).write(input.get_unchecked(pos..end));
                }
                written += 1;
                pos = end;
            }
            unsafe {
                out.set_len(written);
            }
        }
        while pos < len {
            let limit: usize = pos.saturating_add(max_bytes);
            if limit >= len {
                out.push(unsafe { input.get_unchecked(pos..len) });
                break;
            }
            let mut end: usize = limit;
            while (unsafe { *bytes.get_unchecked(end) } as i8) < UTF8_LEAD_MIN_I8 {
                end -= 1;
            }
            if end == pos {
                end = pos + 1;
                while end < len && (unsafe { *bytes.get_unchecked(end) } as i8) < UTF8_LEAD_MIN_I8 {
                    end += 1;
                }
            }
            out.push(unsafe { input.get_unchecked(pos..end) });
            pos = end;
        }
    }

    /// Splits `input` into UTF-8 safe slices each at most `max_bytes` bytes (or one multi-byte char if wider).
    ///
    /// # Arguments
    ///
    /// - `&'a str` - Valid UTF-8 input slice.
    /// - `usize` - Target maximum byte size per chunk.
    ///
    /// # Returns
    ///
    /// - `Vec<&'a str>` - Non-empty UTF-8 chunk slices whose concatenation equals `input`.
    #[inline]
    pub fn split_by_bytes<'a>(input: &'a str, max_bytes: usize) -> Vec<&'a str> {
        let mut out: Vec<&'a str> = Vec::new();
        Self::split_by_bytes_into(input, max_bytes, &mut out);
        out
    }

    /// Splits `input` into UTF-8 slices of at most `max_chars` Unicode scalar values into reusable `out`.
    ///
    /// # Arguments
    ///
    /// - `&'a str` - Valid UTF-8 input slice.
    /// - `usize` - Maximum number of characters per chunk.
    /// - `&mut Vec<&'a str>` - Reusable destination vector cleared before writing.
    #[inline]
    pub fn split_by_chars_into<'a>(input: &'a str, max_chars: usize, out: &mut Vec<&'a str>) {
        out.clear();
        let bytes: &[u8] = input.as_bytes();
        let len: usize = bytes.len();
        if len == 0 || max_chars == 0 {
            return;
        }
        let max_chunks: usize = len.div_ceil(max_chars);
        if out.capacity() < max_chunks {
            out.reserve(max_chunks);
        }
        let dst: *mut &'a str = out.as_mut_ptr();
        let mut written: usize = 0;
        let mut pos: usize = 0;
        let stride4: usize = max_chars.saturating_mul(4);
        if len >= 64 && Self::is_all_ascii_simd(bytes) {
            let step2: usize = max_chars * 2;
            let step3: usize = max_chars * 3;
            while pos + stride4 <= len {
                unsafe {
                    dst.add(written)
                        .write(input.get_unchecked(pos..pos + max_chars));
                    dst.add(written + 1)
                        .write(input.get_unchecked(pos + max_chars..pos + step2));
                    dst.add(written + 2)
                        .write(input.get_unchecked(pos + step2..pos + step3));
                    dst.add(written + 3)
                        .write(input.get_unchecked(pos + step3..pos + stride4));
                }
                written += 4;
                pos += stride4;
            }
            while pos < len {
                let end: usize = (pos + max_chars).min(len);
                unsafe {
                    dst.add(written).write(input.get_unchecked(pos..end));
                }
                written += 1;
                pos = end;
            }
            unsafe {
                out.set_len(written);
            }
            return;
        }
        #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
        #[cfg(target_endian = "little")]
        if len - pos >= 64 {
            written = unsafe { Self::split_chars_stream_64(input, pos, max_chars, dst, written) };
            unsafe {
                out.set_len(written);
            }
            return;
        }
        while pos < len {
            let end: usize = Self::advance_chars(bytes, pos, max_chars);
            unsafe {
                dst.add(written).write(input.get_unchecked(pos..end));
            }
            written += 1;
            pos = end;
        }
        unsafe {
            out.set_len(written);
        }
    }

    /// Splits `input` into UTF-8 slices of at most `max_chars` Unicode scalar values.
    ///
    /// # Arguments
    ///
    /// - `&'a str` - Valid UTF-8 input slice.
    /// - `usize` - Maximum number of characters per chunk.
    ///
    /// # Returns
    ///
    /// - `Vec<&'a str>` - Non-empty UTF-8 chunk slices whose concatenation equals `input`.
    #[inline]
    pub fn split_by_chars<'a>(input: &'a str, max_chars: usize) -> Vec<&'a str> {
        let mut chunks: Vec<&'a str> = Vec::new();
        Self::split_by_chars_into(input, max_chars, &mut chunks);
        chunks
    }
}

/// Default configuration for [`GearChunker`] (2 KiB min / 8 KiB avg / 32 KiB max).
impl Default for GearChunker {
    /// Creates a [`GearChunker`] with default 2 KiB / 8 KiB / 32 KiB FastCDC parameters.
    ///
    /// # Returns
    ///
    /// - `Self` - Default configured content-defined chunker.
    #[inline(always)]
    fn default() -> Self {
        Self::new(
            DEFAULT_GEAR_MIN_SIZE,
            DEFAULT_GEAR_AVG_SIZE,
            DEFAULT_GEAR_MAX_SIZE,
        )
    }
}

/// FastCDC normalized content-defined chunking and SIMD multi-block fingerprinting methods for [`GearChunker`].
impl GearChunker {
    /// Creates a [`GearChunker`] with normalized FastCDC `(min_size, avg_size, max_size)` bounds.
    ///
    /// Clamps `min_size >= 1`, `avg_size >= min_size`, and `max_size >= avg_size`, and derives
    /// strict (`mask_s`) and relaxed (`mask_l`) upper-bit masks from `avg_size`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Minimum chunk size in bytes.
    /// - `usize` - Target average chunk size in bytes.
    /// - `usize` - Maximum chunk size in bytes.
    ///
    /// # Returns
    ///
    /// - `Self` - Configured [`GearChunker`] instance.
    #[inline]
    pub fn new(min_size: usize, avg_size: usize, max_size: usize) -> Self {
        let min_clamped: usize = min_size.max(1);
        let avg_clamped: usize = avg_size.max(min_clamped);
        let max_clamped: usize = max_size.max(avg_clamped);
        let bits: u32 = avg_clamped
            .next_power_of_two()
            .trailing_zeros()
            .clamp(2, 30);
        let s_bits: u32 = (bits + 1).min(31);
        let l_bits: u32 = (bits - 1).max(1);
        let mask_s: u64 = u64::MAX.wrapping_shl(64 - s_bits);
        let mask_l: u64 = u64::MAX.wrapping_shl(64 - l_bits);
        Self {
            min_size: min_clamped,
            avg_size: avg_clamped,
            max_size: max_clamped,
            mask_s,
            mask_l,
        }
    }

    /// Scans `ptr[start..limit]` with 8-byte word-loaded algebraic oct-sum Gear-hash and tree-min threshold detection.
    ///
    /// Loads 8 input bytes per `u64`, computes `oct = (q03 << 4) + q47` off the `fp` critical path, and
    /// tests `min(fp1..=fp8) < (!mask) + 1` in a single branchless reduction tree.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Base pointer to readable chunk data.
    /// - `usize` - Starting byte offset.
    /// - `usize` - Exclusive upper scan offset.
    /// - `u64` - Cut-point bitmask (`u64::MAX << (64 - bits)` with `1 <= bits <= 31`).
    /// - `&mut u64` - Rolling 64-bit Gear fingerprint updated in place.
    ///
    /// # Returns
    ///
    /// - `Option<usize>` - Exclusive end offset (`pos + 1`) of the first cut-point, or `None`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn scan_window_unrolled(
        ptr: *const u8,
        start: usize,
        limit: usize,
        mask: u64,
        fp_ref: &mut u64,
    ) -> Option<usize> {
        let mut fp: u64 = *fp_ref;
        let mut pos: usize = start;
        let t0: *const u64 = GEAR_TABLE.as_ptr();
        let threshold: u64 = (!mask).wrapping_add(1);
        unsafe {
            while pos + 8 <= limit {
                let w: u64 = u64::from_le(read_unaligned(ptr.add(pos).cast::<u64>()));
                let g0: u64 = *t0.add((w & 0xFF) as usize);
                let g1: u64 = *t0.add(((w >> 8) & 0xFF) as usize);
                let g2: u64 = *t0.add(((w >> 16) & 0xFF) as usize);
                let g3: u64 = *t0.add(((w >> 24) & 0xFF) as usize);
                let g4: u64 = *t0.add(((w >> 32) & 0xFF) as usize);
                let g5: u64 = *t0.add(((w >> 40) & 0xFF) as usize);
                let g6: u64 = *t0.add(((w >> 48) & 0xFF) as usize);
                let g7: u64 = *t0.add((w >> 56) as usize);
                let p01: u64 = (g0 << 1).wrapping_add(g1);
                let p23: u64 = (g2 << 1).wrapping_add(g3);
                let q03: u64 = (p01 << 2).wrapping_add(p23);
                let p45: u64 = (g4 << 1).wrapping_add(g5);
                let p67: u64 = (g6 << 1).wrapping_add(g7);
                let q47: u64 = (p45 << 2).wrapping_add(p67);
                let oct: u64 = (q03 << 4).wrapping_add(q47);
                let fp1: u64 = (fp << 1).wrapping_add(g0);
                let fp2: u64 = (fp << 2).wrapping_add(p01);
                let fp3: u64 = (fp2 << 1).wrapping_add(g2);
                let fp4: u64 = (fp << 4).wrapping_add(q03);
                let fp5: u64 = (fp4 << 1).wrapping_add(g4);
                let fp6: u64 = (fp4 << 2).wrapping_add(p45);
                let fp7: u64 = (fp6 << 1).wrapping_add(g6);
                let fp8: u64 = (fp << 8).wrapping_add(oct);
                let h12: bool = (fp1 < threshold) | (fp2 < threshold);
                let h34: bool = (fp3 < threshold) | (fp4 < threshold);
                let h56: bool = (fp5 < threshold) | (fp6 < threshold);
                let h78: bool = (fp7 < threshold) | (fp8 < threshold);
                let hit_lo: bool = h12 | h34;
                let hit_hi: bool = h56 | h78;
                if hit_lo | hit_hi {
                    if fp1 < threshold {
                        *fp_ref = fp1;
                        return Some(pos + 1);
                    }
                    if fp2 < threshold {
                        *fp_ref = fp2;
                        return Some(pos + 2);
                    }
                    if fp3 < threshold {
                        *fp_ref = fp3;
                        return Some(pos + 3);
                    }
                    if fp4 < threshold {
                        *fp_ref = fp4;
                        return Some(pos + 4);
                    }
                    if fp5 < threshold {
                        *fp_ref = fp5;
                        return Some(pos + 5);
                    }
                    if fp6 < threshold {
                        *fp_ref = fp6;
                        return Some(pos + 6);
                    }
                    if fp7 < threshold {
                        *fp_ref = fp7;
                        return Some(pos + 7);
                    }
                    *fp_ref = fp8;
                    return Some(pos + 8);
                }
                fp = fp8;
                pos += 8;
            }
            while pos < limit {
                let b: usize = usize::from(*ptr.add(pos));
                fp = (fp << 1).wrapping_add(*t0.add(b));
                if fp < threshold {
                    *fp_ref = fp;
                    return Some(pos + 1);
                }
                pos += 1;
            }
        }
        *fp_ref = fp;
        None
    }

    /// Computes the byte length of the next content-defined chunk starting at `data[0]`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Remaining input byte slice.
    ///
    /// # Returns
    ///
    /// - `usize` - Length of the next chunk (`0` only when `data` is empty).
    #[inline]
    pub fn next_chunk_len(&self, data: &[u8]) -> usize {
        let len: usize = data.len();
        let min_size: usize = self.get_min_size();
        if len <= min_size {
            return len;
        }
        let end_limit: usize = len.min(self.get_max_size());
        let normal_limit: usize = end_limit.min(self.get_avg_size());
        let ptr: *const u8 = data.as_ptr();
        let mut fp: u64 = 0;
        if let Some(cut) = unsafe {
            Self::scan_window_unrolled(ptr, min_size, normal_limit, self.get_mask_s(), &mut fp)
        } {
            return cut;
        }
        if let Some(cut) = unsafe {
            Self::scan_window_unrolled(ptr, normal_limit, end_limit, self.get_mask_l(), &mut fp)
        } {
            return cut;
        }
        end_limit
    }

    /// Writes all ascending content-defined chunk end offsets of `data` into reusable `out`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Input byte slice to partition.
    /// - `&mut Vec<usize>` - Reusable destination vector cleared before writing.
    #[inline]
    pub fn chunk_boundaries_into(&self, data: &[u8], out: &mut Vec<usize>) {
        out.clear();
        let len: usize = data.len();
        if len == 0 {
            return;
        }
        let est: usize = len / self.get_avg_size().max(1) + 2;
        if out.capacity() < est {
            out.reserve(est);
        }
        let mut pos: usize = 0;
        while pos < len {
            let chunk_len: usize = self.next_chunk_len(&data[pos..]);
            pos += chunk_len;
            out.push(pos);
        }
    }

    /// Splits `data` into content-defined borrowed byte slices directly into reusable `out`.
    ///
    /// # Arguments
    ///
    /// - `&'a [u8]` - Input byte slice to split.
    /// - `&mut Vec<&'a [u8]>` - Reusable destination vector cleared before writing.
    #[inline]
    pub fn split_into<'a>(&self, data: &'a [u8], out: &mut Vec<&'a [u8]>) {
        out.clear();
        let len: usize = data.len();
        if len == 0 {
            return;
        }
        let est: usize = len / self.get_avg_size().max(1) + 2;
        if out.capacity() < est {
            out.reserve(est);
        }
        let mut pos: usize = 0;
        while pos < len {
            let chunk_len: usize = self.next_chunk_len(&data[pos..]);
            let next: usize = pos + chunk_len;
            out.push(&data[pos..next]);
            pos = next;
        }
    }

    /// Computes the 8-byte algebraic Gear oct-sum for little-endian word `w`.
    ///
    /// # Arguments
    ///
    /// - `*const u64` - Pointer to `GEAR_TABLE`.
    /// - `u64` - Little-endian packed 8 input bytes.
    ///
    /// # Returns
    ///
    /// - `u64` - Algebraic oct-sum `sum_{k=0..8} (GEAR_TABLE[b_k] << (7 - k))`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn gear_oct_sum(t0: *const u64, w: u64) -> u64 {
        unsafe {
            let p01: u64 = (*t0.add((w & 0xFF) as usize) << 1)
                .wrapping_add(*t0.add(((w >> 8) & 0xFF) as usize));
            let p23: u64 = (*t0.add(((w >> 16) & 0xFF) as usize) << 1)
                .wrapping_add(*t0.add(((w >> 24) & 0xFF) as usize));
            let p45: u64 = (*t0.add(((w >> 32) & 0xFF) as usize) << 1)
                .wrapping_add(*t0.add(((w >> 40) & 0xFF) as usize));
            let p67: u64 = (*t0.add(((w >> 48) & 0xFF) as usize) << 1)
                .wrapping_add(*t0.add((w >> 56) as usize));
            let q03: u64 = (p01 << 2).wrapping_add(p23);
            let q47: u64 = (p45 << 2).wrapping_add(p67);
            (q03 << 4).wrapping_add(q47)
        }
    }

    /// Computes the exact 64-bit Gear fingerprint of a 64-byte suffix using a depth-3 reduction tree.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to 64 readable trailing bytes.
    ///
    /// # Returns
    ///
    /// - `u64` - Exact 64-bit Gear fingerprint.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn fingerprint_64(ptr: *const u8) -> u64 {
        let t0: *const u64 = GEAR_TABLE.as_ptr();
        unsafe {
            let o0: u64 = Self::gear_oct_sum(t0, u64::from_le(read_unaligned(ptr.cast::<u64>())));
            let o1: u64 =
                Self::gear_oct_sum(t0, u64::from_le(read_unaligned(ptr.add(8).cast::<u64>())));
            let o2: u64 =
                Self::gear_oct_sum(t0, u64::from_le(read_unaligned(ptr.add(16).cast::<u64>())));
            let o3: u64 =
                Self::gear_oct_sum(t0, u64::from_le(read_unaligned(ptr.add(24).cast::<u64>())));
            let o4: u64 =
                Self::gear_oct_sum(t0, u64::from_le(read_unaligned(ptr.add(32).cast::<u64>())));
            let o5: u64 =
                Self::gear_oct_sum(t0, u64::from_le(read_unaligned(ptr.add(40).cast::<u64>())));
            let o6: u64 =
                Self::gear_oct_sum(t0, u64::from_le(read_unaligned(ptr.add(48).cast::<u64>())));
            let o7: u64 =
                Self::gear_oct_sum(t0, u64::from_le(read_unaligned(ptr.add(56).cast::<u64>())));
            let q01: u64 = (o0 << 8).wrapping_add(o1);
            let q23: u64 = (o2 << 8).wrapping_add(o3);
            let q45: u64 = (o4 << 8).wrapping_add(o5);
            let q67: u64 = (o6 << 8).wrapping_add(o7);
            let h03: u64 = (q01 << 16).wrapping_add(q23);
            let h47: u64 = (q45 << 16).wrapping_add(q67);
            (h03 << 32).wrapping_add(h47)
        }
    }

    /// Continues a 64-bit Gear-hash fingerprint over `data` using 8-byte word-loaded algebraic oct sums.
    ///
    /// # Arguments
    ///
    /// - `u64` - Initial rolling Gear fingerprint.
    /// - `&[u8]` - Input byte slice to absorb.
    ///
    /// # Returns
    ///
    /// - `u64` - Updated 64-bit Gear fingerprint.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn fingerprint_from(mut fp: u64, data: &[u8]) -> u64 {
        let len: usize = data.len();
        let ptr: *const u8 = data.as_ptr();
        let t0: *const u64 = GEAR_TABLE.as_ptr();
        let mut pos: usize = 0;
        unsafe {
            while pos + 8 <= len {
                let w: u64 = u64::from_le(read_unaligned(ptr.add(pos).cast::<u64>()));
                fp = (fp << 8).wrapping_add(Self::gear_oct_sum(t0, w));
                pos += 8;
            }
            while pos < len {
                let b: usize = usize::from(*ptr.add(pos));
                fp = (fp << 1).wrapping_add(*t0.add(b));
                pos += 1;
            }
        }
        fp
    }

    /// Returns the suffix of `block` (`<= 64` bytes) that algebraically determines its 64-bit Gear fingerprint.
    ///
    /// Because each byte shifts the 64-bit fingerprint left by one bit, bytes more than 64 positions
    /// from the end are shifted by `>= 64` bits and contribute zero modulo `2^64`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Input byte slice of arbitrary length.
    ///
    /// # Returns
    ///
    /// - `&[u8]` - Suffix slice of length `block.len().min(64)`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn gear_tail(block: &[u8]) -> &[u8] {
        let len: usize = block.len();
        if len > 64 {
            unsafe { block.get_unchecked(len - 64..) }
        } else {
            block
        }
    }

    /// Computes the 64-bit Gear-hash fingerprint of `data`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Input byte slice.
    ///
    /// # Returns
    ///
    /// - `u64` - 64-bit Gear fingerprint.
    #[inline]
    pub fn fingerprint(data: &[u8]) -> u64 {
        let len: usize = data.len();
        if len >= 64 {
            unsafe { Self::fingerprint_64(data.as_ptr().add(len - 64)) }
        } else {
            Self::fingerprint_from(0, data)
        }
    }

    /// Computes Gear-hash fingerprints for eight blocks simultaneously via 8-way 8-byte oct-sum ILP.
    ///
    /// Loads 8 bytes per `u64` per stream across 8 independent accumulators, cutting input loads per byte
    /// in half while saturating wide L1 load ports and integer ALUs.
    ///
    /// # Arguments
    ///
    /// - `[&[u8]; 8]` - Eight independent input byte slices.
    ///
    /// # Returns
    ///
    /// - `[u64; 8]` - Exact 64-bit Gear fingerprints for all eight blocks.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn fingerprint_oct_ilp(blocks: [&[u8]; 8]) -> [u64; 8] {
        let c03: usize = blocks[0]
            .len()
            .min(blocks[1].len())
            .min(blocks[2].len())
            .min(blocks[3].len());
        let c47: usize = blocks[4]
            .len()
            .min(blocks[5].len())
            .min(blocks[6].len())
            .min(blocks[7].len());
        let common: usize = c03.min(c47);
        let p0: *const u8 = blocks[0].as_ptr();
        let p1: *const u8 = blocks[1].as_ptr();
        let p2: *const u8 = blocks[2].as_ptr();
        let p3: *const u8 = blocks[3].as_ptr();
        let p4: *const u8 = blocks[4].as_ptr();
        let p5: *const u8 = blocks[5].as_ptr();
        let p6: *const u8 = blocks[6].as_ptr();
        let p7: *const u8 = blocks[7].as_ptr();
        let t0: *const u64 = GEAR_TABLE.as_ptr();
        let mut f0: u64 = 0;
        let mut f1: u64 = 0;
        let mut f2: u64 = 0;
        let mut f3: u64 = 0;
        let mut f4: u64 = 0;
        let mut f5: u64 = 0;
        let mut f6: u64 = 0;
        let mut f7: u64 = 0;
        let mut pos: usize = 0;
        unsafe {
            while pos + 8 <= common {
                let w0: u64 = u64::from_le(read_unaligned(p0.add(pos).cast::<u64>()));
                let w1: u64 = u64::from_le(read_unaligned(p1.add(pos).cast::<u64>()));
                let w2: u64 = u64::from_le(read_unaligned(p2.add(pos).cast::<u64>()));
                let w3: u64 = u64::from_le(read_unaligned(p3.add(pos).cast::<u64>()));
                let w4: u64 = u64::from_le(read_unaligned(p4.add(pos).cast::<u64>()));
                let w5: u64 = u64::from_le(read_unaligned(p5.add(pos).cast::<u64>()));
                let w6: u64 = u64::from_le(read_unaligned(p6.add(pos).cast::<u64>()));
                let w7: u64 = u64::from_le(read_unaligned(p7.add(pos).cast::<u64>()));
                let lo0: u64 = (((*t0.add((w0 & 0xFF) as usize) << 1)
                    .wrapping_add(*t0.add(((w0 >> 8) & 0xFF) as usize)))
                    << 2)
                    .wrapping_add(
                        (*t0.add(((w0 >> 16) & 0xFF) as usize) << 1)
                            .wrapping_add(*t0.add(((w0 >> 24) & 0xFF) as usize)),
                    );
                let hi0: u64 = (((*t0.add(((w0 >> 32) & 0xFF) as usize) << 1)
                    .wrapping_add(*t0.add(((w0 >> 40) & 0xFF) as usize)))
                    << 2)
                    .wrapping_add(
                        (*t0.add(((w0 >> 48) & 0xFF) as usize) << 1)
                            .wrapping_add(*t0.add((w0 >> 56) as usize)),
                    );
                let lo1: u64 = (((*t0.add((w1 & 0xFF) as usize) << 1)
                    .wrapping_add(*t0.add(((w1 >> 8) & 0xFF) as usize)))
                    << 2)
                    .wrapping_add(
                        (*t0.add(((w1 >> 16) & 0xFF) as usize) << 1)
                            .wrapping_add(*t0.add(((w1 >> 24) & 0xFF) as usize)),
                    );
                let hi1: u64 = (((*t0.add(((w1 >> 32) & 0xFF) as usize) << 1)
                    .wrapping_add(*t0.add(((w1 >> 40) & 0xFF) as usize)))
                    << 2)
                    .wrapping_add(
                        (*t0.add(((w1 >> 48) & 0xFF) as usize) << 1)
                            .wrapping_add(*t0.add((w1 >> 56) as usize)),
                    );
                let lo2: u64 = (((*t0.add((w2 & 0xFF) as usize) << 1)
                    .wrapping_add(*t0.add(((w2 >> 8) & 0xFF) as usize)))
                    << 2)
                    .wrapping_add(
                        (*t0.add(((w2 >> 16) & 0xFF) as usize) << 1)
                            .wrapping_add(*t0.add(((w2 >> 24) & 0xFF) as usize)),
                    );
                let hi2: u64 = (((*t0.add(((w2 >> 32) & 0xFF) as usize) << 1)
                    .wrapping_add(*t0.add(((w2 >> 40) & 0xFF) as usize)))
                    << 2)
                    .wrapping_add(
                        (*t0.add(((w2 >> 48) & 0xFF) as usize) << 1)
                            .wrapping_add(*t0.add((w2 >> 56) as usize)),
                    );
                let lo3: u64 = (((*t0.add((w3 & 0xFF) as usize) << 1)
                    .wrapping_add(*t0.add(((w3 >> 8) & 0xFF) as usize)))
                    << 2)
                    .wrapping_add(
                        (*t0.add(((w3 >> 16) & 0xFF) as usize) << 1)
                            .wrapping_add(*t0.add(((w3 >> 24) & 0xFF) as usize)),
                    );
                let hi3: u64 = (((*t0.add(((w3 >> 32) & 0xFF) as usize) << 1)
                    .wrapping_add(*t0.add(((w3 >> 40) & 0xFF) as usize)))
                    << 2)
                    .wrapping_add(
                        (*t0.add(((w3 >> 48) & 0xFF) as usize) << 1)
                            .wrapping_add(*t0.add((w3 >> 56) as usize)),
                    );
                let lo4: u64 = (((*t0.add((w4 & 0xFF) as usize) << 1)
                    .wrapping_add(*t0.add(((w4 >> 8) & 0xFF) as usize)))
                    << 2)
                    .wrapping_add(
                        (*t0.add(((w4 >> 16) & 0xFF) as usize) << 1)
                            .wrapping_add(*t0.add(((w4 >> 24) & 0xFF) as usize)),
                    );
                let hi4: u64 = (((*t0.add(((w4 >> 32) & 0xFF) as usize) << 1)
                    .wrapping_add(*t0.add(((w4 >> 40) & 0xFF) as usize)))
                    << 2)
                    .wrapping_add(
                        (*t0.add(((w4 >> 48) & 0xFF) as usize) << 1)
                            .wrapping_add(*t0.add((w4 >> 56) as usize)),
                    );
                let lo5: u64 = (((*t0.add((w5 & 0xFF) as usize) << 1)
                    .wrapping_add(*t0.add(((w5 >> 8) & 0xFF) as usize)))
                    << 2)
                    .wrapping_add(
                        (*t0.add(((w5 >> 16) & 0xFF) as usize) << 1)
                            .wrapping_add(*t0.add(((w5 >> 24) & 0xFF) as usize)),
                    );
                let hi5: u64 = (((*t0.add(((w5 >> 32) & 0xFF) as usize) << 1)
                    .wrapping_add(*t0.add(((w5 >> 40) & 0xFF) as usize)))
                    << 2)
                    .wrapping_add(
                        (*t0.add(((w5 >> 48) & 0xFF) as usize) << 1)
                            .wrapping_add(*t0.add((w5 >> 56) as usize)),
                    );
                let lo6: u64 = (((*t0.add((w6 & 0xFF) as usize) << 1)
                    .wrapping_add(*t0.add(((w6 >> 8) & 0xFF) as usize)))
                    << 2)
                    .wrapping_add(
                        (*t0.add(((w6 >> 16) & 0xFF) as usize) << 1)
                            .wrapping_add(*t0.add(((w6 >> 24) & 0xFF) as usize)),
                    );
                let hi6: u64 = (((*t0.add(((w6 >> 32) & 0xFF) as usize) << 1)
                    .wrapping_add(*t0.add(((w6 >> 40) & 0xFF) as usize)))
                    << 2)
                    .wrapping_add(
                        (*t0.add(((w6 >> 48) & 0xFF) as usize) << 1)
                            .wrapping_add(*t0.add((w6 >> 56) as usize)),
                    );
                let lo7: u64 = (((*t0.add((w7 & 0xFF) as usize) << 1)
                    .wrapping_add(*t0.add(((w7 >> 8) & 0xFF) as usize)))
                    << 2)
                    .wrapping_add(
                        (*t0.add(((w7 >> 16) & 0xFF) as usize) << 1)
                            .wrapping_add(*t0.add(((w7 >> 24) & 0xFF) as usize)),
                    );
                let hi7: u64 = (((*t0.add(((w7 >> 32) & 0xFF) as usize) << 1)
                    .wrapping_add(*t0.add(((w7 >> 40) & 0xFF) as usize)))
                    << 2)
                    .wrapping_add(
                        (*t0.add(((w7 >> 48) & 0xFF) as usize) << 1)
                            .wrapping_add(*t0.add((w7 >> 56) as usize)),
                    );
                f0 = (f0 << 8).wrapping_add((lo0 << 4).wrapping_add(hi0));
                f1 = (f1 << 8).wrapping_add((lo1 << 4).wrapping_add(hi1));
                f2 = (f2 << 8).wrapping_add((lo2 << 4).wrapping_add(hi2));
                f3 = (f3 << 8).wrapping_add((lo3 << 4).wrapping_add(hi3));
                f4 = (f4 << 8).wrapping_add((lo4 << 4).wrapping_add(hi4));
                f5 = (f5 << 8).wrapping_add((lo5 << 4).wrapping_add(hi5));
                f6 = (f6 << 8).wrapping_add((lo6 << 4).wrapping_add(hi6));
                f7 = (f7 << 8).wrapping_add((lo7 << 4).wrapping_add(hi7));
                pos += 8;
            }
        }
        [
            Self::fingerprint_from(f0, &blocks[0][pos..]),
            Self::fingerprint_from(f1, &blocks[1][pos..]),
            Self::fingerprint_from(f2, &blocks[2][pos..]),
            Self::fingerprint_from(f3, &blocks[3][pos..]),
            Self::fingerprint_from(f4, &blocks[4][pos..]),
            Self::fingerprint_from(f5, &blocks[5][pos..]),
            Self::fingerprint_from(f6, &blocks[6][pos..]),
            Self::fingerprint_from(f7, &blocks[7][pos..]),
        ]
    }

    /// Computes Gear-hash fingerprints for four blocks simultaneously via 4-way 8-byte oct-sum ILP.
    ///
    /// Loads 8 bytes per `u64` per stream and indexes only the 2 KiB `GEAR_TABLE`.
    ///
    /// # Arguments
    ///
    /// - `[&[u8]; 4]` - Four independent input byte slices.
    ///
    /// # Returns
    ///
    /// - `[u64; 4]` - Exact 64-bit Gear fingerprints for all four blocks.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn fingerprint_quad_ilp(blocks: [&[u8]; 4]) -> [u64; 4] {
        let common: usize = blocks[0]
            .len()
            .min(blocks[1].len())
            .min(blocks[2].len())
            .min(blocks[3].len());
        let p0: *const u8 = blocks[0].as_ptr();
        let p1: *const u8 = blocks[1].as_ptr();
        let p2: *const u8 = blocks[2].as_ptr();
        let p3: *const u8 = blocks[3].as_ptr();
        let t0: *const u64 = GEAR_TABLE.as_ptr();
        let mut f0: u64 = 0;
        let mut f1: u64 = 0;
        let mut f2: u64 = 0;
        let mut f3: u64 = 0;
        let mut pos: usize = 0;
        unsafe {
            while pos + 8 <= common {
                let w0: u64 = u64::from_le(read_unaligned(p0.add(pos).cast::<u64>()));
                let w1: u64 = u64::from_le(read_unaligned(p1.add(pos).cast::<u64>()));
                let w2: u64 = u64::from_le(read_unaligned(p2.add(pos).cast::<u64>()));
                let w3: u64 = u64::from_le(read_unaligned(p3.add(pos).cast::<u64>()));
                let a0: u64 = (((*t0.add((w0 & 0xFF) as usize) << 1)
                    .wrapping_add(*t0.add(((w0 >> 8) & 0xFF) as usize)))
                    << 2)
                    .wrapping_add(
                        (*t0.add(((w0 >> 16) & 0xFF) as usize) << 1)
                            .wrapping_add(*t0.add(((w0 >> 24) & 0xFF) as usize)),
                    );
                let b0: u64 = (((*t0.add(((w0 >> 32) & 0xFF) as usize) << 1)
                    .wrapping_add(*t0.add(((w0 >> 40) & 0xFF) as usize)))
                    << 2)
                    .wrapping_add(
                        (*t0.add(((w0 >> 48) & 0xFF) as usize) << 1)
                            .wrapping_add(*t0.add((w0 >> 56) as usize)),
                    );
                let a1: u64 = (((*t0.add((w1 & 0xFF) as usize) << 1)
                    .wrapping_add(*t0.add(((w1 >> 8) & 0xFF) as usize)))
                    << 2)
                    .wrapping_add(
                        (*t0.add(((w1 >> 16) & 0xFF) as usize) << 1)
                            .wrapping_add(*t0.add(((w1 >> 24) & 0xFF) as usize)),
                    );
                let b1: u64 = (((*t0.add(((w1 >> 32) & 0xFF) as usize) << 1)
                    .wrapping_add(*t0.add(((w1 >> 40) & 0xFF) as usize)))
                    << 2)
                    .wrapping_add(
                        (*t0.add(((w1 >> 48) & 0xFF) as usize) << 1)
                            .wrapping_add(*t0.add((w1 >> 56) as usize)),
                    );
                let a2: u64 = (((*t0.add((w2 & 0xFF) as usize) << 1)
                    .wrapping_add(*t0.add(((w2 >> 8) & 0xFF) as usize)))
                    << 2)
                    .wrapping_add(
                        (*t0.add(((w2 >> 16) & 0xFF) as usize) << 1)
                            .wrapping_add(*t0.add(((w2 >> 24) & 0xFF) as usize)),
                    );
                let b2: u64 = (((*t0.add(((w2 >> 32) & 0xFF) as usize) << 1)
                    .wrapping_add(*t0.add(((w2 >> 40) & 0xFF) as usize)))
                    << 2)
                    .wrapping_add(
                        (*t0.add(((w2 >> 48) & 0xFF) as usize) << 1)
                            .wrapping_add(*t0.add((w2 >> 56) as usize)),
                    );
                let a3: u64 = (((*t0.add((w3 & 0xFF) as usize) << 1)
                    .wrapping_add(*t0.add(((w3 >> 8) & 0xFF) as usize)))
                    << 2)
                    .wrapping_add(
                        (*t0.add(((w3 >> 16) & 0xFF) as usize) << 1)
                            .wrapping_add(*t0.add(((w3 >> 24) & 0xFF) as usize)),
                    );
                let b3: u64 = (((*t0.add(((w3 >> 32) & 0xFF) as usize) << 1)
                    .wrapping_add(*t0.add(((w3 >> 40) & 0xFF) as usize)))
                    << 2)
                    .wrapping_add(
                        (*t0.add(((w3 >> 48) & 0xFF) as usize) << 1)
                            .wrapping_add(*t0.add((w3 >> 56) as usize)),
                    );
                f0 = (f0 << 8).wrapping_add((a0 << 4).wrapping_add(b0));
                f1 = (f1 << 8).wrapping_add((a1 << 4).wrapping_add(b1));
                f2 = (f2 << 8).wrapping_add((a2 << 4).wrapping_add(b2));
                f3 = (f3 << 8).wrapping_add((a3 << 4).wrapping_add(b3));
                pos += 8;
            }
        }
        [
            Self::fingerprint_from(f0, &blocks[0][pos..]),
            Self::fingerprint_from(f1, &blocks[1][pos..]),
            Self::fingerprint_from(f2, &blocks[2][pos..]),
            Self::fingerprint_from(f3, &blocks[3][pos..]),
        ]
    }

    /// Computes 64-bit Gear-hash fingerprints for a batch of blocks into reusable `out`.
    ///
    /// Processes eight blocks in parallel with 4-byte quad-sum ILP, then four-block oct-sum tails,
    /// matching [`GearChunker::fingerprint`] bit for bit.
    ///
    /// # Arguments
    ///
    /// - `&[&[u8]]` - Batch of byte blocks to fingerprint.
    /// - `&mut Vec<u64>` - Reusable destination vector cleared before writing.
    #[inline]
    pub fn fingerprint_blocks_into(blocks: &[&[u8]], out: &mut Vec<u64>) {
        out.clear();
        let len: usize = blocks.len();
        if len == 0 {
            return;
        }
        if out.capacity() < len {
            out.reserve(len);
        }
        let dst: *mut u64 = out.as_mut_ptr();
        let mut i: usize = 0;
        while i + 8 <= len {
            let oct: [u64; 8] = unsafe {
                Self::fingerprint_oct_ilp([
                    Self::gear_tail(blocks.get_unchecked(i)),
                    Self::gear_tail(blocks.get_unchecked(i + 1)),
                    Self::gear_tail(blocks.get_unchecked(i + 2)),
                    Self::gear_tail(blocks.get_unchecked(i + 3)),
                    Self::gear_tail(blocks.get_unchecked(i + 4)),
                    Self::gear_tail(blocks.get_unchecked(i + 5)),
                    Self::gear_tail(blocks.get_unchecked(i + 6)),
                    Self::gear_tail(blocks.get_unchecked(i + 7)),
                ])
            };
            unsafe {
                dst.add(i).write(oct[0]);
                dst.add(i + 1).write(oct[1]);
                dst.add(i + 2).write(oct[2]);
                dst.add(i + 3).write(oct[3]);
                dst.add(i + 4).write(oct[4]);
                dst.add(i + 5).write(oct[5]);
                dst.add(i + 6).write(oct[6]);
                dst.add(i + 7).write(oct[7]);
            }
            i += 8;
        }
        while i + 4 <= len {
            let quad: [u64; 4] = unsafe {
                Self::fingerprint_quad_ilp([
                    Self::gear_tail(blocks.get_unchecked(i)),
                    Self::gear_tail(blocks.get_unchecked(i + 1)),
                    Self::gear_tail(blocks.get_unchecked(i + 2)),
                    Self::gear_tail(blocks.get_unchecked(i + 3)),
                ])
            };
            unsafe {
                dst.add(i).write(quad[0]);
                dst.add(i + 1).write(quad[1]);
                dst.add(i + 2).write(quad[2]);
                dst.add(i + 3).write(quad[3]);
            }
            i += 4;
        }
        while i < len {
            let fp: u64 = Self::fingerprint(unsafe { blocks.get_unchecked(i) });
            unsafe {
                dst.add(i).write(fp);
            }
            i += 1;
        }
        unsafe {
            out.set_len(len);
        }
    }
}
