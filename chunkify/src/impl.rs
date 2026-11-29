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
        Self {
            uploaded: vec![false; total_chunks],
            uploaded_count: 0,
        }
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
        if self.get_uploaded().len() != total_chunks {
            self.set_uploaded(vec![false; total_chunks]);
            self.set_uploaded_count(0);
        }
        if chunk_index >= self.get_uploaded().len() {
            return Err(ChunkStrategyError::IndexOutOfBounds(
                chunk_index,
                total_chunks,
            ));
        }
        if !self.get_uploaded()[chunk_index] {
            self.get_mut_uploaded()[chunk_index] = true;
            let next_count: usize = self.get_uploaded_count() + 1;
            self.set_uploaded_count(next_count);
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

    /// Streams all uploaded chunk files into the final merged file using a stack buffer.
    ///
    /// # Returns
    ///
    /// - `Result<(), ChunkStrategyError>` - Result of the merge I/O operation.
    fn merge_chunks_sync(&self) -> Result<(), ChunkStrategyError> {
        let final_path: PathBuf = Path::new(self.get_upload_dir()).join(self.get_file_name());
        let output_file: File = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&final_path)
            .map_err(|error: Error| ChunkStrategyError::CreateOutputFile(error.to_string()))?;
        let mut writer: BufWriter<File> =
            BufWriter::with_capacity(MERGE_WRITER_CAPACITY, output_file);
        let mut copy_buf: [u8; MERGE_COPY_BUF_SIZE] = [0u8; MERGE_COPY_BUF_SIZE];
        let file_id: &'a str = self.get_file_id();
        let start_idx: usize = self.get_start_chunk_index();
        let total_chunks: usize = self.get_total_chunks();
        for idx in start_idx..total_chunks {
            let chunk_path: PathBuf = self.get_chunk_path_buf(file_id, idx);
            let mut chunk_file: File = File::open(&chunk_path).map_err(|error: Error| {
                ChunkStrategyError::ReadChunk(format!(
                    "Failed to read chunk from {}: {error}",
                    chunk_path.display()
                ))
            })?;
            loop {
                let bytes_read: usize =
                    chunk_file.read(&mut copy_buf).map_err(|error: Error| {
                        ChunkStrategyError::ReadChunk(format!(
                            "Failed to read chunk from {}: {error}",
                            chunk_path.display()
                        ))
                    })?;
                if bytes_read == 0 {
                    break;
                }
                writer
                    .write_all(&copy_buf[..bytes_read])
                    .map_err(|error: Error| ChunkStrategyError::WriteOutput(error.to_string()))?;
            }
            drop(chunk_file);
            let _: Result<(), Error> = remove_file(&chunk_path);
        }
        writer
            .flush()
            .map_err(|error: Error| ChunkStrategyError::WriteOutput(error.to_string()))?;
        Ok(())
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
        let removed: Option<(String, ChunkUploadState)> =
            UPLOADING_FILES.remove_if(file_id, |_: &String, state: &ChunkUploadState| {
                state.get_uploaded().len() == total_chunks
                    && state.get_uploaded_count() == total_chunks
            });
        if removed.is_none() {
            return Err(ChunkStrategyError::Merge);
        }
        self.merge_chunks_sync()
    }
}
