use super::*;

/// Implementation of ArcRwLockUdpSocket methods.
impl ArcRwLockUdpSocket {
    /// Creates a new instance from existing `Arc<RwLock<UdpSocket>>`.
    ///
    /// # Arguments
    ///
    /// - `Arc<RwLock<UdpSocket>>` - Existing socket with read-write lock.
    ///
    /// # Returns
    ///
    /// - `ArcRwLockUdpSocket` - New wrapper instance.
    pub fn from(socket: Arc<RwLock<UdpSocket>>) -> Self {
        Self { socket }
    }

    /// Creates a new instance from raw UdpSocket.
    ///
    /// # Arguments
    ///
    /// - `UdpSocket` - Raw UDP socket.
    ///
    /// # Returns
    ///
    /// - `ArcRwLockUdpSocket` - New wrapper instance.
    pub fn from_socket(socket: UdpSocket) -> Self {
        Self {
            socket: LockUtils::arc_rwlock(socket),
        }
    }

    /// Acquires a read lock on the socket.
    ///
    /// # Returns
    ///
    /// - `RwLockReadGuard<'_, UdpSocket>` - Read guard for the socket.
    pub async fn get_read_lock(&self) -> RwLockReadGuard<'_, UdpSocket> {
        self.get_socket().read().await
    }

    /// Acquires a write lock on the socket.
    ///
    /// # Returns
    ///
    /// - `RwLockWriteGuard<'_, UdpSocket>` - Write guard for the socket.
    pub async fn get_write_lock(&self) -> RwLockWriteGuard<'_, UdpSocket> {
        self.get_socket().write().await
    }
}
