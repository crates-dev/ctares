use super::*;

/// An empty string slice.
///
/// Used as a default value for various string fields.
pub const EMPTY_STR: &str = "";

/// The default port for web connections.
///
/// This is the standard port for HTTP.
pub const DEFAULT_WEB_PORT: usize = 80;

/// The default buffer size for I/O operations.
///
/// Set to 512 KB.
pub const DEFAULT_BUFFER_SIZE: usize = 512_000;

/// The default timeout value for network operations.
///
/// Set to the maximum value of `u64`.
pub const DEFAULT_TIMEOUT: u64 = u64::MAX;

/// The wildcard address every UDP socket binds to before connecting.
pub(crate) const UDP_BIND_ADDR: SocketAddr =
    SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0));

/// Maximum response payload bytes stored inline inside `InlineResponse` without a second heap allocation.
pub(crate) const INLINE_RESPONSE_CAP: usize = 56;

/// Upper bound matching the maximum possible IPv4/IPv6 standard UDP datagram payload size.
pub(crate) const UDP_MAX_DATAGRAM_SIZE: usize = 65_536;
