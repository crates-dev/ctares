use super::*;

/// Implementation of lock-free [`ArcRwLockUdpSocket`] methods.
impl ArcRwLockUdpSocket {
    /// Creates a new instance from an existing `Arc<UdpSocket>`.
    ///
    /// # Arguments
    ///
    /// - `Arc<UdpSocket>` - Existing shared UDP socket.
    ///
    /// # Returns
    ///
    /// - `ArcRwLockUdpSocket` - New wrapper instance.
    #[inline(always)]
    pub fn from(socket: Arc<UdpSocket>) -> Self {
        Self { socket }
    }

    /// Creates a new instance from a raw `UdpSocket`.
    ///
    /// # Arguments
    ///
    /// - `UdpSocket` - Raw UDP socket.
    ///
    /// # Returns
    ///
    /// - `ArcRwLockUdpSocket` - New wrapper instance.
    #[inline(always)]
    pub fn from_socket(socket: UdpSocket) -> Self {
        Self {
            socket: Arc::new(socket),
        }
    }

    /// Returns a direct lock-free reference to the underlying `UdpSocket`.
    ///
    /// # Returns
    ///
    /// - `&UdpSocket` - Borrowed reference to the shared UDP socket.
    #[inline(always)]
    pub fn as_socket(&self) -> &UdpSocket {
        self.get_socket()
    }

    /// Clones and returns the underlying `Arc<UdpSocket>`.
    ///
    /// # Returns
    ///
    /// - `Arc<UdpSocket>` - Shared handle to the UDP socket.
    #[inline(always)]
    pub fn clone_arc(&self) -> Arc<UdpSocket> {
        Arc::clone(self.get_socket())
    }
}
