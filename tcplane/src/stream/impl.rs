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

    /// Attempts a synchronous non-blocking vectored write if the stream lock is uncontended.
    ///
    /// # Arguments
    ///
    /// - `&[IoSlice<'_>]` - Non-empty vectored payload slices.
    ///
    /// # Returns
    ///
    /// - `Option<usize>` - Number of bytes written immediately, if lock and socket were ready.
    #[inline(always)]
    pub(crate) fn try_write_vectored_immediate(&self, slices: &[IoSlice<'_>]) -> Option<usize> {
        if let Ok(guard) = self.0.try_write()
            && let Ok(written) = guard.try_write_vectored(slices)
        {
            return Some(written);
        }
        None
    }

    /// Advances `slices` starting at `*idx` by `written` bytes across partial vectored writes.
    ///
    /// # Arguments
    ///
    /// - `&mut [IoSlice<'_>]` - Vectored slice list being transmitted.
    /// - `&mut usize` - Index of the first non-empty remaining slice.
    /// - `usize` - Number of bytes written by the preceding `write_vectored` call.
    #[inline(always)]
    pub(crate) fn advance_io_slices(
        slices: &mut [IoSlice<'_>],
        idx: &mut usize,
        mut written: usize,
    ) {
        while *idx < slices.len() && written > 0 {
            let slice_len: usize = slices[*idx].len();
            if written < slice_len {
                let rest: &[u8] = &slices[*idx][written..];
                slices[*idx] =
                    IoSlice::new(unsafe { slice::from_raw_parts(rest.as_ptr(), rest.len()) });
                break;
            }
            written -= slice_len;
            *idx += 1;
        }
    }

    /// Writes all remaining slices in `slices[idx..]` to an async writer using `write_vectored`.
    ///
    /// # Arguments
    ///
    /// - `&mut W` - Target async writer supporting vectored I/O.
    /// - `&mut [IoSlice<'_>]` - Ordered non-empty slices to transmit completely.
    /// - `usize` - Starting slice index.
    ///
    /// # Returns
    ///
    /// - `io::Result<()>` - `Ok(())` once all bytes are written, or the underlying I/O error.
    pub async fn write_vectored_all<W>(
        writer: &mut W,
        slices: &mut [IoSlice<'_>],
        mut idx: usize,
    ) -> io::Result<()>
    where
        W: AsyncWrite + Unpin,
    {
        while idx < slices.len() {
            let written: usize = writer.write_vectored(&slices[idx..]).await?;
            if written == 0 {
                return Err(io::Error::new(
                    ErrorKind::WriteZero,
                    VECTORED_WRITE_ZERO_MSG,
                ));
            }
            Self::advance_io_slices(slices, &mut idx, written);
        }
        Ok(())
    }

    /// Finishes writing `slices[start_idx..]` asynchronously over the TCP stream.
    ///
    /// # Arguments
    ///
    /// - `&mut [IoSlice<'_>]` - Non-empty vectored slices to transmit completely.
    /// - `usize` - Starting slice index after any immediate partial write.
    ///
    /// # Returns
    ///
    /// - `Result<(), ResponseError>` - `Ok(())` on full write, or `ResponseError::WriteError`.
    pub(crate) async fn send_io_slices_from(
        &self,
        slices: &mut [IoSlice<'_>],
        start_idx: usize,
    ) -> Result<(), ResponseError> {
        let mut stream: RwLockWriteGuard<'_, TcpStream> = self.write().await;
        Self::write_vectored_all(&mut *stream, slices, start_idx)
            .await
            .map_err(Self::map_write_error)
    }

    /// Drives an already-constructed slice of non-empty `IoSlice` buffers over the TCP stream.
    ///
    /// # Arguments
    ///
    /// - `&mut [IoSlice<'_>]` - Non-empty vectored slices to transmit completely.
    ///
    /// # Returns
    ///
    /// - `Result<(), ResponseError>` - `Ok(())` on full write, or `ResponseError::WriteError`.
    async fn send_io_slices(&self, slices: &mut [IoSlice<'_>]) -> Result<(), ResponseError> {
        let mut idx: usize = 0;
        if let Some(written) = self.try_write_vectored_immediate(slices) {
            Self::advance_io_slices(slices, &mut idx, written);
            if idx >= slices.len() {
                return Ok(());
            }
        }
        self.send_io_slices_from(slices, idx).await
    }

    /// Attempts to send multiple disjoint byte slices using vectored I/O (`writev`).
    ///
    /// Uses a zero-allocation stack `IoSlice` buffer for `<= 16` slices and performs a zero-copy
    /// non-blocking `try_write_vectored` fast path before falling back to async `write_vectored`.
    ///
    /// # Arguments
    ///
    /// - `&[&[u8]]` - Ordered payload slices to write atomically via `writev`.
    ///
    /// # Returns
    ///
    /// - `Result<(), ResponseError>` - `Ok(())` on full write, or `ResponseError::WriteError`.
    pub async fn try_send_vectored(&self, bufs: &[&[u8]]) -> Result<(), ResponseError> {
        if bufs.len() <= VECTORED_STACK_CAP {
            let mut stack: [MaybeUninit<IoSlice<'_>>; VECTORED_STACK_CAP] =
                [const { MaybeUninit::uninit() }; VECTORED_STACK_CAP];
            let mut count: usize = 0;
            for &buf in bufs {
                if !buf.is_empty() {
                    stack[count].write(IoSlice::new(buf));
                    count += 1;
                }
            }
            if count == 0 {
                return Ok(());
            }
            let slices: &mut [IoSlice<'_>] = unsafe {
                slice::from_raw_parts_mut(stack.as_mut_ptr().cast::<IoSlice<'_>>(), count)
            };
            return self.send_io_slices(slices).await;
        }
        let mut slices: Vec<IoSlice<'_>> = Vec::with_capacity(bufs.len());
        for &buf in bufs {
            if !buf.is_empty() {
                slices.push(IoSlice::new(buf));
            }
        }
        if slices.is_empty() {
            return Ok(());
        }
        self.send_io_slices(&mut slices).await
    }

    /// Sends caller-constructed `IoSlice` buffers directly via zero-copy vectored I/O (`writev`).
    ///
    /// # Arguments
    ///
    /// - `&mut [IoSlice<'_>]` - Ordered caller-owned vectored slices to write completely.
    ///
    /// # Returns
    ///
    /// - `Result<(), ResponseError>` - `Ok(())` on full write, or `ResponseError::WriteError`.
    #[inline]
    pub async fn try_send_io_slices(
        &self,
        slices: &mut [IoSlice<'_>],
    ) -> Result<(), ResponseError> {
        if slices.is_empty() {
            return Ok(());
        }
        self.send_io_slices(slices).await
    }

    /// Performs a zero-copy scatter read directly into caller-owned mutable byte slices.
    ///
    /// Attempts an immediate uncontended non-blocking `try_read` into the first non-empty buffer
    /// before falling back to an async read lock, avoiding any intermediate heap buffer copy.
    ///
    /// # Arguments
    ///
    /// - `&mut [&mut [u8]]` - Target mutable byte slices filled in order.
    ///
    /// # Returns
    ///
    /// - `Result<usize, ResponseError>` - Total bytes read across `bufs` (`0` on clean EOF or all-empty slices).
    pub async fn try_read_vectored(&self, bufs: &mut [&mut [u8]]) -> Result<usize, ResponseError> {
        let mut total: usize = 0;
        let mut idx: usize = 0;
        while idx < bufs.len() && bufs[idx].is_empty() {
            idx += 1;
        }
        if idx >= bufs.len() {
            return Ok(0);
        }
        if let Ok(guard) = self.0.try_read()
            && let Ok(n) = guard.try_read(bufs[idx])
        {
            total += n;
            if n == 0 || n < bufs[idx].len() {
                return Ok(total);
            }
            idx += 1;
            while idx < bufs.len() {
                if bufs[idx].is_empty() {
                    idx += 1;
                    continue;
                }
                match guard.try_read(bufs[idx]) {
                    Ok(m) if m > 0 => {
                        total += m;
                        if m < bufs[idx].len() {
                            return Ok(total);
                        }
                    }
                    _ => return Ok(total),
                }
                idx += 1;
            }
            return Ok(total);
        }
        let mut stream: RwLockWriteGuard<'_, TcpStream> = self.write().await;
        let n: usize = stream
            .read(bufs[idx])
            .await
            .map_err(Self::map_write_error)?;
        Ok(n)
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

    /// Returns `true` when the stream write lock is uncontended, satisfying TCP flush without cloning or awaiting.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the non-blocking flush fast path succeeded.
    #[inline(always)]
    pub(crate) fn try_flush_immediate(&self) -> bool {
        self.0.try_write().is_ok()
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
