use super::*;

/// Default host address for the server.
pub const DEFAULT_HOST: &str = "0.0.0.0";

/// Default listening port for the server.
pub const DEFAULT_PORT: u16 = 8080;

/// Default buffer size for network operations (4KB).
pub const DEFAULT_BUFFER_SIZE: usize = 4096;

/// Default socket address.
pub const DEFAULT_SOCKET_ADDR: SocketAddr =
    SocketAddr::new(IpAddr::V4(Ipv4Addr::new(0, 0, 0, 0)), 0);

/// Request separator bytes for detecting end of request.
pub const SPLIT_REQUEST_BYTES: &[u8] = b"\r\n\r\n";

/// Colon byte used in address formatting.
pub(crate) const COLON_BYTE: u8 = b':';

/// Colon with space for display formatting.
pub(crate) const COLON_SPACE: &str = ": ";

/// Context attribute key holding the error message passed to read-error handlers.
pub(crate) const CONTEXT_ERROR_KEY: &str = "error";

/// Maximum growth step when progressively reading a TCP request buffer.
pub(crate) const TCP_MAX_READ_CHUNK: usize = 65_536;

/// Error message emitted when a vectored socket write returns zero bytes before finishing.
pub(crate) const VECTORED_WRITE_ZERO_MSG: &str = "failed to write whole vectored buffer";

/// Maximum number of non-empty `IoSlice` buffers kept on the stack in `try_send_vectored`.
pub(crate) const VECTORED_STACK_CAP: usize = 16;

/// Precomputed two-digit ASCII decimal pairs for `00..=99`.
pub(crate) const DIGIT_PAIRS: &[u8; 200] = b"\
0001020304050607080910111213141516171819\
2021222324252627282930313233343536373839\
4041424344454647484950515253545556575859\
6061626364656667686970717273747576777879\
8081828384858687888990919293949596979899";

/// Lowercase ASCII hexadecimal digit table for IPv6 hextet formatting.
pub(crate) const HEX_LOWER: &[u8; 16] = b"0123456789abcdef";
