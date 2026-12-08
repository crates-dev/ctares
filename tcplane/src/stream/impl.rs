use super::*;

/// Inherent implementation of [`ArcRwLockStream`].
impl ArcRwLockStream {
    /// Creates a new `ArcRwLockStream` from an existing `Arc<RwLock<TcpStream>>`.
    ///
    /// # Arguments
    ///
    /// - `Arc<RwLock<TcpStream>>` - The Arc-wrapped RwLock containing the TCP stream.
    ///
    /// # Returns
    ///
    /// - `Self` - A new ArcRwLockStream instance.
    #[inline(always)]
    pub fn from(arc_rw_lock_stream: Arc<RwLock<TcpStream>>) -> Self {
        Self(arc_rw_lock_stream, None)
    }

    /// Creates a new `ArcRwLockStream` from a raw `TcpStream`.
    ///
    /// # Arguments
    ///
    /// - `TcpStream` - The TCP stream to wrap.
    ///
    /// # Returns
    ///
    /// - `Self` - A new ArcRwLockStream instance.
    #[inline(always)]
    pub fn from_stream(stream: TcpStream) -> Self {
        let peer_addr: Option<SocketAddr> = stream.peer_addr().ok();
        Self(Arc::new(RwLock::new(stream)), peer_addr)
    }

    /// Creates a new `ArcRwLockStream` with a pre-captured accept peer address.
    ///
    /// # Arguments
    ///
    /// - `TcpStream` - The TCP stream to wrap.
    /// - `SocketAddr` - Peer socket address returned by `TcpListener::accept`.
    ///
    /// # Returns
    ///
    /// - `Self` - A new ArcRwLockStream instance with cached peer address.
    #[inline(always)]
    pub(crate) fn from_stream_with_addr(stream: TcpStream, peer_addr: SocketAddr) -> Self {
        Self(Arc::new(RwLock::new(stream)), Some(peer_addr))
    }

    /// Returns the cached peer address if already captured.
    ///
    /// # Returns
    ///
    /// - `Option<SocketAddr>` - Cached peer address if available.
    #[inline(always)]
    pub(crate) fn cached_peer_addr(&self) -> Option<SocketAddr> {
        self.1
    }

    /// Acquires a read lock on the inner TCP stream.
    ///
    /// # Returns
    ///
    /// - `RwLockReadGuard<'_, TcpStream>` - A read guard for the TCP stream.
    pub async fn read(&self) -> RwLockReadGuard<'_, TcpStream> {
        self.0.read().await
    }

    /// Acquires a write lock on the inner TCP stream.
    ///
    /// # Returns
    ///
    /// - `RwLockWriteGuard<'_, TcpStream>` - A write guard for the TCP stream.
    pub async fn write(&self) -> RwLockWriteGuard<'_, TcpStream> {
        self.0.write().await
    }

    /// Converts a stream I/O error into a `ResponseError::WriteError`.
    ///
    /// # Arguments
    ///
    /// - `io::Error` - The underlying stream I/O error.
    ///
    /// # Returns
    ///
    /// - `ResponseError` - The mapped write error.
    fn map_write_error(error: io::Error) -> ResponseError {
        ResponseError::WriteError(error.to_string())
    }

    /// Attempts a synchronous non-blocking full write if the stream lock is uncontended.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Payload bytes to send.
    ///
    /// # Returns
    ///
    /// - `Option<usize>` - Number of bytes written immediately, if lock and socket were ready.
    #[inline(always)]
    pub(crate) fn try_write_immediate(&self, bytes: &[u8]) -> Option<usize> {
        if let Ok(guard) = self.0.try_write()
            && let Ok(n) = guard.try_write(bytes)
        {
            return Some(n);
        }
        None
    }

    /// Attempts to send raw bytes through the stream without generic monomorphization duplication.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Byte slice to send.
    ///
    /// # Returns
    ///
    /// - `Result<(), ResponseError>` - Ok(()) on success, or an error on failure.
    pub(crate) async fn try_send_bytes(&self, bytes: &[u8]) -> Result<(), ResponseError> {
        if bytes.is_empty() {
            return Ok(());
        }
        let offset: usize = match self.try_write_immediate(bytes) {
            Some(written) if written >= bytes.len() => return Ok(()),
            Some(written) => written,
            None => 0,
        };
        let mut stream: RwLockWriteGuard<'_, TcpStream> = self.write().await;
        stream
            .write_all(&bytes[offset..])
            .await
            .map_err(Self::map_write_error)?;
        Ok(())
    }

    /// Attempts to send data through the stream.
    ///
    /// # Arguments
    ///
    /// - `D` - Data that can be converted to a byte slice.
    ///
    /// # Returns
    ///
    /// - `Result<(), ResponseError>` - Ok(()) on success, or an error on failure.
    #[inline(always)]
    pub async fn try_send<D>(&self, data: D) -> Result<(), ResponseError>
    where
        D: AsRef<[u8]>,
    {
        self.try_send_bytes(data.as_ref()).await
    }

    /// Sends data through the stream.
    ///
    /// # Arguments
    ///
    /// - `D` - Data that can be converted to a byte slice.
    ///
    /// # Panics
    ///
    /// Panics if the write operation fails.
    pub async fn send<D>(&self, data: D)
    where
        D: AsRef<[u8]>,
    {
        self.try_send(data).await.unwrap();
    }

    /// Attempts to flush the stream.
    ///
    /// # Returns
    ///
    /// - `Result<(), ResponseError>` - Ok(()) on success, or an error on failure.
    pub async fn try_flush(&self) -> Result<(), ResponseError> {
        if self.0.try_write().is_ok() {
            return Ok(());
        }
        let mut stream: RwLockWriteGuard<'_, TcpStream> = self.write().await;
        let _: io::Result<()> = stream.flush().await;
        Ok(())
    }

    /// Flushes the stream.
    ///
    /// # Panics
    ///
    /// Panics if the flush operation fails.
    pub async fn flush(&self) {
        self.try_flush().await.unwrap();
    }

    /// Attempts to get the peer address.
    ///
    /// # Returns
    ///
    /// - `Option<SocketAddr>` - The peer address if available.
    #[inline(always)]
    pub async fn try_get_peer_addr(&self) -> Option<SocketAddr> {
        if let Some(addr) = self.1 {
            return Some(addr);
        }
        let stream: RwLockReadGuard<'_, TcpStream> = self.read().await;
        stream.peer_addr().ok()
    }

    /// Gets the peer address.
    ///
    /// # Returns
    ///
    /// - `SocketAddr` - The peer address.
    ///
    /// # Panics
    ///
    /// Panics if the peer address is not available.
    pub async fn get_peer_addr(&self) -> SocketAddr {
        self.try_get_peer_addr().await.unwrap()
    }

    /// Attempts to shut down the stream.
    ///
    /// # Returns
    ///
    /// - `Result<(), ResponseError>` - Ok(()) on success, or an error on failure.
    pub async fn try_shutdown(&self) -> Result<(), ResponseError> {
        let mut stream: RwLockWriteGuard<'_, TcpStream> = self.write().await;
        stream.shutdown().await.map_err(Self::map_write_error)?;
        Ok(())
    }

    /// Shuts down the stream.
    ///
    /// # Panics
    ///
    /// Panics if the shutdown operation fails.
    pub async fn shutdown(&self) {
        self.try_shutdown().await.unwrap();
    }
}

/// Implementation of `From<TcpStream>` for `ArcRwLockStream`.
impl From<TcpStream> for ArcRwLockStream {
    /// Converts a `TcpStream` into an `ArcRwLockStream`.
    ///
    /// # Arguments
    ///
    /// - `TcpStream` - The TCP stream to convert.
    ///
    /// # Returns
    ///
    /// - `Self` - A new ArcRwLockStream instance.
    fn from(stream: TcpStream) -> Self {
        Self::from_stream(stream)
    }
}
