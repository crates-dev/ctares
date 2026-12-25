/// Empty string constant.
pub const EMPTY_STR: &str = "";

/// Default web port number.
pub const DEFAULT_WEB_PORT: usize = 80;

/// Request split marker string.
pub const SPLIT_REQUEST: &str = "\r\n\r\n";

/// Request split marker bytes.
pub const SPLIT_REQUEST_BYTES: &[u8] = SPLIT_REQUEST.as_bytes();

/// Default buffer size for requests.
pub const DEFAULT_BUFFER_SIZE: usize = 512_000;

/// Default timeout value (maximum possible u64 value).
pub const DEFAULT_TIMEOUT: u64 = u64::MAX;

/// Upper bound on the reusable TCP read scratch buffer size per `read()` call.
pub(crate) const TCP_READ_CHUNK_CAP: usize = 65_536;

/// Maximum response payload bytes stored inline inside `InlineResponse` without a second heap allocation.
pub(crate) const INLINE_RESPONSE_CAP: usize = 56;

/// Maximum stack buffer size used to coalesce small TCP writes into one syscall.
pub(crate) const TCP_WRITE_STACK_BUF_SIZE: usize = 4096;

/// Error message returned when a vectored write returns zero bytes before completion.
pub(crate) const WRITE_ZERO_ERR_MSG: &str = "failed to write whole vectored buffer";
