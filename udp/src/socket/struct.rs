use super::*;

/// Thread-safe lock-free wrapper for an immutable shared `Arc<UdpSocket>`.
///
/// `tokio::net::UdpSocket` performs all receive and send I/O through `&self`, so sharing
/// an immutable `Arc<UdpSocket>` eliminates per-packet `tokio::sync::RwLock` acquisition.
#[derive(Clone, Debug, Getter)]
pub struct ArcRwLockUdpSocket {
    /// Underlying lock-free shared UDP socket.
    #[get(pub(crate))]
    pub(super) socket: Arc<UdpSocket>,
}
