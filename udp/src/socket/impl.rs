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

    /// Converts a UDP socket I/O error into [`ResponseError::SendError`].
    ///
    /// # Arguments
    ///
    /// - `io::Error` - Underlying UDP socket I/O error.
    ///
    /// # Returns
    ///
    /// - `ResponseError` - Mapped send error.
    fn map_send_error(error: io::Error) -> ResponseError {
        ResponseError::SendError(error.to_string())
    }

    /// Gathers multiple disjoint slices into one atomic UDP datagram sent to `addr`.
    ///
    /// Uses a zero-allocation 1500-byte stack assembly buffer (MTU-sized) with an immediate
    /// non-blocking `try_send_to` fast path before falling back to async `send_to`.
    ///
    /// # Arguments
    ///
    /// - `&[&[u8]]` - Ordered payload fragments forming a single datagram.
    /// - `SocketAddr` - Destination socket address.
    ///
    /// # Returns
    ///
    /// - `Result<usize, ResponseError>` - Number of bytes transmitted, or `ResponseError::SendError`.
    pub async fn try_send_vectored_to(
        &self,
        bufs: &[&[u8]],
        addr: SocketAddr,
    ) -> Result<usize, ResponseError> {
        let mut total: usize = 0;
        for &part in bufs {
            total += part.len();
        }
        if total == 0 {
            return Ok(0);
        }
        let sock: &UdpSocket = self.get_socket();
        if total <= 1500 {
            let mut stack: [u8; 1500] = [0u8; 1500];
            let mut off: usize = 0;
            for &part in bufs {
                let n: usize = part.len();
                stack[off..off + n].copy_from_slice(part);
                off += n;
            }
            let payload: &[u8] = &stack[..total];
            if let Ok(sent) = sock.try_send_to(payload, addr) {
                return Ok(sent);
            }
            return sock
                .send_to(payload, addr)
                .await
                .map_err(Self::map_send_error);
        }
        let mut heap: Vec<u8> = Vec::with_capacity(total);
        for &part in bufs {
            heap.extend_from_slice(part);
        }
        sock.send_to(&heap, addr)
            .await
            .map_err(Self::map_send_error)
    }

    /// Receives one UDP datagram and scatters its bytes directly across caller-owned mutable slices.
    ///
    /// Uses a zero-copy single-slice fast path when `bufs.len() == 1` and a zero-allocation
    /// 1500-byte stack staging buffer with non-blocking `try_recv_from` fast path for multi-slice scatter.
    ///
    /// # Arguments
    ///
    /// - `&mut [&mut [u8]]` - Destination slices filled sequentially from the received datagram.
    ///
    /// # Returns
    ///
    /// - `Result<(usize, SocketAddr), ResponseError>` - `(total_bytes_copied, peer_addr)` or `ResponseError::SendError`.
    pub async fn try_recv_scatter_from(
        &self,
        bufs: &mut [&mut [u8]],
    ) -> Result<(usize, SocketAddr), ResponseError> {
        let sock: &UdpSocket = self.get_socket();
        if bufs.len() == 1 {
            if let Ok(res) = sock.try_recv_from(bufs[0]) {
                return Ok(res);
            }
            return sock.recv_from(bufs[0]).await.map_err(Self::map_send_error);
        }
        let mut total_cap: usize = 0;
        for part in bufs.iter() {
            total_cap += part.len();
        }
        if total_cap <= 1500 {
            let mut stack: [u8; 1500] = [0u8; 1500];
            let (n, peer): (usize, SocketAddr) = match sock.try_recv_from(&mut stack[..total_cap]) {
                Ok(res) => res,
                Err(_) => sock
                    .recv_from(&mut stack[..total_cap])
                    .await
                    .map_err(Self::map_send_error)?,
            };
            let mut off: usize = 0;
            for part in bufs.iter_mut() {
                if off >= n {
                    break;
                }
                let take: usize = part.len().min(n - off);
                part[..take].copy_from_slice(&stack[off..off + take]);
                off += take;
            }
            return Ok((off, peer));
        }
        let mut heap: Vec<u8> = vec![0u8; total_cap];
        let (n, peer): (usize, SocketAddr) = sock
            .recv_from(&mut heap)
            .await
            .map_err(Self::map_send_error)?;
        let mut off: usize = 0;
        for part in bufs.iter_mut() {
            if off >= n {
                break;
            }
            let take: usize = part.len().min(n - off);
            part[..take].copy_from_slice(&heap[off..off + take]);
            off += take;
        }
        Ok((off, peer))
    }
}
