use super::*;

/// Blanket implementation for any function matching FileLoggerFuncTrait signature.
///
/// This allows any compatible closure or function to be used as a log formatter.
impl<F, T> FileLoggerFuncTrait<T> for F
where
    F: Fn(T) -> String + Send + Sync,
    T: AsRef<str>,
{
}

/// Flushes any staged bytes in [`ThreadLogRingBuffer`] to disk on thread exit.
impl Drop for ThreadLogRingBuffer {
    /// Drains remaining staged bytes before dropping thread-local storage.
    fn drop(&mut self) {
        let Self {
            buf,
            len,
            base_path,
            dir,
            limit_file_size,
        } = self;
        if *len > 0 {
            let flush_len: usize = *len;
            *len = 0;
            write_log_bytes(dir, base_path, *limit_file_size, &buf[..flush_len]);
        }
    }
}

/// Default implementation for FileLogger configuration.
impl Default for FileLogger {
    /// Creates default FileLogger configuration.
    ///
    /// # Returns
    ///
    /// - `Self` - Default FileLogger instance with default path and file size limit.
    #[inline(always)]
    fn default() -> Self {
        Self {
            path: DEFAULT_LOG_DIR.to_owned(),
            limit_file_size: DEFAULT_LOG_FILE_SIZE,
            trace_dir: TRACE_DIR.to_owned(),
            debug_dir: DEBUG_DIR.to_owned(),
            info_dir: INFO_DIR.to_owned(),
            warn_dir: WARN_DIR.to_owned(),
            error_dir: ERROR_DIR.to_owned(),
        }
    }
}

/// Inherent implementation of [`FileLogger`].
impl FileLogger {
    /// Non-generic core constructor for `FileLogger`.
    ///
    /// # Arguments
    ///
    /// - `&str` - The path slice for storing log files.
    /// - `usize` - The maximum file size limit in bytes.
    ///
    /// # Returns
    ///
    /// - `Self` - A new FileLogger instance with specified configuration.
    fn new_str(path: &str, limit_file_size: usize) -> Self {
        Self {
            path: path.to_owned(),
            limit_file_size,
            trace_dir: TRACE_DIR.to_owned(),
            debug_dir: DEBUG_DIR.to_owned(),
            info_dir: INFO_DIR.to_owned(),
            warn_dir: WARN_DIR.to_owned(),
            error_dir: ERROR_DIR.to_owned(),
        }
    }

    /// Creates new FileLogger configuration with specified parameters.
    ///
    /// # Arguments
    ///
    /// - `P` - The path for storing log files, which will be converted to string slice.
    /// - `usize` - The maximum file size limit in bytes.
    ///
    /// # Returns
    ///
    /// - `Self` - A new FileLogger instance with specified configuration.
    #[inline(always)]
    pub fn new<P>(path: P, limit_file_size: usize) -> Self
    where
        P: AsRef<str>,
    {
        Self::new_str(path.as_ref(), limit_file_size)
    }

    /// Checks if logging is enabled.
    ///
    /// # Returns
    ///
    /// - `bool` - True if logging is enabled.
    #[inline(always)]
    pub fn is_enable(&self) -> bool {
        self.get_limit_file_size() != DISABLE_LOG_FILE_SIZE
    }

    /// Checks if logging is disabled.
    ///
    /// # Returns
    ///
    /// - `bool` - True if logging is disabled.
    #[inline(always)]
    pub fn is_disable(&self) -> bool {
        !self.is_enable()
    }

    /// Writes log data synchronously to the specified directory when logging is enabled.
    ///
    /// # Arguments
    ///
    /// - `T` - The data to be logged, which will be converted to string slice.
    /// - `L` - The log formatting function.
    /// - `&str` - The subdirectory for log file.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self for method chaining.
    #[inline(always)]
    fn write_sync<T, L>(&self, data: T, func: L, dir: &str) -> &Self
    where
        T: AsRef<str>,
        L: FileLoggerFuncTrait<T>,
    {
        if self.is_disable() {
            return self;
        }
        let out: String = func(data);
        write_log_bytes(
            dir,
            self.get_path(),
            self.get_limit_file_size(),
            out.as_bytes(),
        );
        self
    }

    /// Dispatches pre-formatted log bytes to a blocking writer task asynchronously.
    ///
    /// # Arguments
    ///
    /// - `&str` - The subdirectory for log file.
    /// - `String` - Pre-formatted log text to write.
    async fn write_async_owned(&self, dir: &str, out: String) {
        let dir_owned: String = dir.to_owned();
        let base_owned: String = self.get_path().clone();
        let limit_file_size: usize = self.get_limit_file_size();
        let _: Result<(), JoinError> = spawn_blocking(move || {
            write_log_bytes(&dir_owned, &base_owned, limit_file_size, out.as_bytes());
        })
        .await;
    }

    /// Writes log data asynchronously to specified directory.
    ///
    /// # Arguments
    ///
    /// - `T` - The data to be logged, which will be converted to string slice.
    /// - `L` - The log formatting function.
    /// - `&str` - The subdirectory for log file.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self for method chaining.
    async fn write_async<T, L>(&self, data: T, func: L, dir: &str) -> &Self
    where
        T: AsRef<str>,
        L: FileLoggerFuncTrait<T>,
    {
        if self.is_disable() {
            return self;
        }
        let out: String = func(data);
        self.write_async_owned(dir, out).await;
        self
    }

    /// Logs trace message synchronously.
    ///
    /// # Arguments
    ///
    /// - `T` - Trace data to be logged, which will be converted to string slice.
    /// - `L` - FileLogger formatting function.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self.
    #[inline(always)]
    pub fn trace<T, L>(&self, data: T, func: L) -> &Self
    where
        T: AsRef<str>,
        L: FileLoggerFuncTrait<T>,
    {
        self.write_sync(data, func, self.get_trace_dir())
    }

    /// Logs trace message asynchronously.
    ///
    /// # Arguments
    ///
    /// - `T` - Trace data to be logged, which will be converted to string slice.
    /// - `L` - FileLogger formatting function.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self.
    pub async fn async_trace<T, L>(&self, data: T, func: L) -> &Self
    where
        T: AsRef<str>,
        L: FileLoggerFuncTrait<T>,
    {
        self.write_async(data, func, self.get_trace_dir()).await
    }

    /// Logs debug message synchronously.
    ///
    /// # Arguments
    ///
    /// - `T` - Debug data to be logged, which will be converted to string slice.
    /// - `L` - FileLogger formatting function.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self.
    #[inline(always)]
    pub fn debug<T, L>(&self, data: T, func: L) -> &Self
    where
        T: AsRef<str>,
        L: FileLoggerFuncTrait<T>,
    {
        self.write_sync(data, func, self.get_debug_dir())
    }

    /// Logs debug message asynchronously.
    ///
    /// # Arguments
    ///
    /// - `T` - Debug data to be logged, which will be converted to string slice.
    /// - `L` - FileLogger formatting function.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self.
    pub async fn async_debug<T, L>(&self, data: T, func: L) -> &Self
    where
        T: AsRef<str>,
        L: FileLoggerFuncTrait<T>,
    {
        self.write_async(data, func, self.get_debug_dir()).await
    }

    /// Logs info message synchronously.
    ///
    /// # Arguments
    ///
    /// - `T` - Info data to be logged, which will be converted to string slice.
    /// - `L` - FileLogger formatting function.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self.
    #[inline(always)]
    pub fn info<T, L>(&self, data: T, func: L) -> &Self
    where
        T: AsRef<str>,
        L: FileLoggerFuncTrait<T>,
    {
        self.write_sync(data, func, self.get_info_dir())
    }

    /// Logs info message asynchronously.
    ///
    /// # Arguments
    ///
    /// - `T` - Info data to be logged, which will be converted to string slice.
    /// - `L` - FileLogger formatting function.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self.
    pub async fn async_info<T, L>(&self, data: T, func: L) -> &Self
    where
        T: AsRef<str>,
        L: FileLoggerFuncTrait<T>,
    {
        self.write_async(data, func, self.get_info_dir()).await
    }

    /// Logs warn message synchronously.
    ///
    /// # Arguments
    ///
    /// - `T` - Warn data to be logged, which will be converted to string slice.
    /// - `L` - FileLogger formatting function.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self.
    #[inline(always)]
    pub fn warn<T, L>(&self, data: T, func: L) -> &Self
    where
        T: AsRef<str>,
        L: FileLoggerFuncTrait<T>,
    {
        self.write_sync(data, func, self.get_warn_dir())
    }

    /// Logs warn message asynchronously.
    ///
    /// # Arguments
    ///
    /// - `T` - Warn data to be logged, which will be converted to string slice.
    /// - `L` - FileLogger formatting function.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self.
    pub async fn async_warn<T, L>(&self, data: T, func: L) -> &Self
    where
        T: AsRef<str>,
        L: FileLoggerFuncTrait<T>,
    {
        self.write_async(data, func, self.get_warn_dir()).await
    }

    /// Logs error message synchronously.
    ///
    /// # Arguments
    ///
    /// - `T` - Error data to be logged, which will be converted to string slice.
    /// - `L` - FileLogger formatting function.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self.
    #[inline(always)]
    pub fn error<T, L>(&self, data: T, func: L) -> &Self
    where
        T: AsRef<str>,
        L: FileLoggerFuncTrait<T>,
    {
        self.write_sync(data, func, self.get_error_dir())
    }

    /// Logs error message asynchronously.
    ///
    /// # Arguments
    ///
    /// - `T` - Error data to be logged, which will be converted to string slice.
    /// - `L` - FileLogger formatting function.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self.
    pub async fn async_error<T, L>(&self, data: T, func: L) -> &Self
    where
        T: AsRef<str>,
        L: FileLoggerFuncTrait<T>,
    {
        self.write_async(data, func, self.get_error_dir()).await
    }

    /// Formats pre-split log records with timestamps directly into a reusable output buffer.
    ///
    /// Eliminates newline scanning and mid-loop reallocations by pre-summing exact output length
    /// and emitting each record directly via register-resident timestamp stores.
    ///
    /// # Arguments
    ///
    /// - `&[&str]` - Pre-split log records to format.
    /// - `&mut String` - Reusable destination buffer cleared before writing.
    #[inline(always)]
    pub fn common_log_lines_into(lines: &[&str], out: &mut String) {
        common_log_lines_into_slice(lines, out);
    }

    /// Formats uniform-width pre-split log records with timestamps directly into a reusable output buffer.
    ///
    /// Exploits constant output stride to eliminate upfront length summation and unroll four records
    /// per iteration using fused 16-byte SIMD timestamp-body stores; falls back automatically to
    /// [`FileLogger::common_log_lines_into`] when any record has a different length or trailing `\r`.
    ///
    /// # Arguments
    ///
    /// - `&[&str]` - Pre-split log records to format.
    /// - `&mut String` - Reusable destination buffer cleared before writing.
    #[inline(always)]
    pub fn common_log_lines_fixed_width_into(lines: &[&str], out: &mut String) {
        common_log_lines_fixed_width_into_slice(lines, out);
    }

    /// Stages pre-formatted log bytes into the page-aligned thread-local ring buffer, flushing automatically when full or switching targets.
    ///
    /// Amortizes sharded mutex acquisition and kernel write syscalls across high-rate multi-record bursts.
    ///
    /// # Arguments
    ///
    /// - `&str` - Subdirectory for the target log level (e.g. `self.get_info_dir()`).
    /// - `&[u8]` - Pre-formatted log bytes to stage.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self for method chaining.
    #[inline(always)]
    pub fn write_buffered(&self, dir: &str, data: &[u8]) -> &Self {
        if self.is_disable() || data.is_empty() {
            return self;
        }
        write_log_buffered(dir, self.get_path(), self.get_limit_file_size(), data);
        self
    }

    /// Flushes all bytes currently staged in the calling thread's page-aligned log ring buffer to disk.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self for method chaining.
    #[inline(always)]
    pub fn flush_buffered(&self) -> &Self {
        flush_thread_log_ring();
        self
    }

    /// Writes multiple pre-formatted byte slices synchronously to `dir` using `IoSlice` vectored I/O.
    ///
    /// Acquires the sharded file handle once and flushes up to 64 slices per `writev` syscall
    /// without concatenating records into an intermediate heap buffer.
    ///
    /// # Arguments
    ///
    /// - `&str` - Subdirectory for the target log level (e.g. `self.get_info_dir()`).
    /// - `&[&[u8]]` - Pre-formatted byte slices to flush in order.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self for method chaining.
    #[inline(always)]
    pub fn write_vectored(&self, dir: &str, chunks: &[&[u8]]) -> &Self {
        if self.is_disable() {
            return self;
        }
        write_log_vectored(dir, self.get_path(), self.get_limit_file_size(), chunks);
        self
    }

    /// Formats log data with timestamp for each line directly into a reusable output buffer.
    ///
    /// Clears `out` and reuses its heap capacity to eliminate per-call allocations.
    ///
    /// # Arguments
    ///
    /// - `T` - The data to be logged, which will be converted to string slice.
    /// - `&mut String` - Reusable destination buffer cleared before writing.
    #[inline(always)]
    pub fn common_log_into<T>(data: T, out: &mut String)
    where
        T: AsRef<str>,
    {
        common_log_into_str(data.as_ref(), out);
    }

    /// Formats log data with timestamp for each line.
    ///
    /// # Arguments
    ///
    /// - `T` - The data to be logged, which will be converted to string slice.
    ///
    /// # Returns
    ///
    /// - `String` - The formatted log string with timestamps.
    #[inline(always)]
    pub fn common_log<T>(data: T) -> String
    where
        T: AsRef<str>,
    {
        common_log_str(data.as_ref())
    }

    /// Handles log data formatting by delegating to `FileLogger::common_log`.
    ///
    /// # Arguments
    ///
    /// - `T` - The data to be logged, which will be converted to string slice.
    ///
    /// # Returns
    ///
    /// - `String` - The formatted log string.
    #[inline(always)]
    pub fn log_handler<T>(log_data: T) -> String
    where
        T: AsRef<str>,
    {
        Self::common_log(log_data)
    }
}
