use super::*;

/// A thread-safe wrapper around `TcpStream` using `Arc<RwLock<TcpStream>>`.
///
/// This structure provides safe concurrent access to a TCP stream,
/// allowing multiple tasks to read from and write to the stream.
#[derive(Clone, Debug)]
pub struct ArcRwLockStream(
    /// Shared asynchronous TCP stream protected by `RwLock`.
    pub(super) Arc<RwLock<TcpStream>>,
    /// Cached peer address captured at accept time to avoid `getpeername` syscalls.
    pub(super) Option<SocketAddr>,
);
