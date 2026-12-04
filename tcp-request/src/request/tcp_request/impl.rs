use super::*;

/// Default implementation for TcpRequest.
impl Default for TcpRequest {
    /// Creates a default TcpRequest instance.
    ///
    /// # Returns
    ///
    /// - `TcpRequest` - A new TcpRequest instance with default configuration.
    #[inline(always)]
    fn default() -> Self {
        Self {
            config: Config::default(),
            resolved_addr: None,
        }
    }
}

/// Implementation of TCP request operations.
impl TcpRequest {
    /// Writes `data` followed by `SPLIT_REQUEST_BYTES` without heap allocation.
    ///
    /// # Arguments
    ///
    /// - `&mut TcpStream` - The TCP stream to write to.
    /// - `&[u8]` - The payload bytes.
    ///
    /// # Returns
    ///
    /// - `Result<(), RequestError>` - Ok on full write or `RequestError::RequestError`.
    #[inline]
    fn write_payload(stream: &mut TcpStream, data: &[u8]) -> Result<(), RequestError> {
        let total_len: usize = data.len() + SPLIT_REQUEST_BYTES.len();
        if total_len <= TCP_WRITE_STACK_BUF_SIZE {
            let mut stack_buf: [MaybeUninit<u8>; TCP_WRITE_STACK_BUF_SIZE] =
                [MaybeUninit::uninit(); TCP_WRITE_STACK_BUF_SIZE];
            let dst: *mut u8 = stack_buf.as_mut_ptr().cast::<u8>();
            // SAFETY: `total_len <= TCP_WRITE_STACK_BUF_SIZE`, both sources are non-overlapping
            // with `stack_buf`, and only the initialized prefix `..total_len` is borrowed.
            let filled: &[u8] = unsafe {
                ptr::copy_nonoverlapping(data.as_ptr(), dst, data.len());
                ptr::copy_nonoverlapping(
                    SPLIT_REQUEST_BYTES.as_ptr(),
                    dst.add(data.len()),
                    SPLIT_REQUEST_BYTES.len(),
                );
                slice::from_raw_parts(dst.cast_const(), total_len)
            };
            return stream
                .write_all(filled)
                .map_err(|_: io::Error| RequestError::RequestError);
        }
        let mut written: usize = 0;
        while written < total_len {
            let write_res: io::Result<usize> = if written < data.len() {
                let slices: [IoSlice<'_>; 2] = [
                    IoSlice::new(&data[written..]),
                    IoSlice::new(SPLIT_REQUEST_BYTES),
                ];
                stream.write_vectored(&slices)
            } else {
                let tail_off: usize = written - data.len();
                stream.write(&SPLIT_REQUEST_BYTES[tail_off..])
            };
            match write_res {
                Ok(0) => return Err(RequestError::RequestError),
                Ok(n) => written += n,
                Err(err) if err.kind() == ErrorKind::Interrupted => continue,
                Err(_) => return Err(RequestError::RequestError),
            }
        }
        Ok(())
    }

    /// Sends data through the TCP connection.
    ///
    /// # Arguments
    ///
    /// - `&mut TcpStream` - The TCP stream to send data through.
    /// - `&[u8]` - The data to be sent.
    ///
    /// # Returns
    ///
    /// - `Result<BoxResponseTrait, RequestError>` - The response or error.
    #[inline]
    fn send_request(
        &mut self,
        stream: &mut TcpStream,
        data: &[u8],
    ) -> Result<BoxResponseTrait, RequestError> {
        Self::write_payload(stream, data)?;
        self.read_response(stream)
    }

    /// Reads response from the TCP connection using a reusable thread-local scratch buffer.
    ///
    /// # Arguments
    ///
    /// - `&mut TcpStream` - The TCP stream to read from.
    ///
    /// # Returns
    ///
    /// - `Result<BoxResponseTrait, RequestError>` - The response or error.
    #[inline]
    fn read_response(&mut self, stream: &mut TcpStream) -> Result<BoxResponseTrait, RequestError> {
        let cfg_buffer_size: usize = self.get_config().buffer_size;
        if cfg_buffer_size == 0 {
            return Ok(Box::new(Vec::<u8>::new()));
        }
        let chunk_size: usize = cfg_buffer_size.min(TCP_READ_CHUNK_CAP);
        let response_bytes: Vec<u8> = TCP_READ_SCRATCH.with(|cell: &RefCell<Vec<u8>>| {
            let mut scratch: RefMut<'_, Vec<u8>> = cell.borrow_mut();
            if scratch.len() < chunk_size {
                scratch.resize(chunk_size, 0u8);
            }
            let buf: &mut [u8] = &mut scratch[..chunk_size];
            let mut out: Vec<u8> = Vec::new();
            while let Ok(n) = stream.read(buf) {
                if n == 0 {
                    break;
                }
                out.extend_from_slice(&buf[..n]);
            }
            out
        });
        Ok(Box::new(response_bytes))
    }

    /// Establishes a TCP connection to the configured host and port.
    ///
    /// # Returns
    ///
    /// - `Result<TcpStream, RequestError>` - The TCP stream or error.
    #[inline]
    fn get_connection_stream(&self) -> Result<TcpStream, RequestError> {
        let config: &Config = self.get_config();
        let tcp_stream: TcpStream = if let Some(addr) = self.resolved_addr {
            TcpStream::connect(addr)
        } else {
            let port: u16 = config.port as u16;
            if let Ok(ip) = config.host.parse::<IpAddr>() {
                TcpStream::connect(SocketAddr::new(ip, port))
            } else {
                TcpStream::connect((config.host.as_str(), port))
            }
        }
        .map_err(|_: io::Error| RequestError::TcpStreamConnectError)?;
        let _: io::Result<()> = tcp_stream.set_nodelay(true);
        if config.timeout != DEFAULT_TIMEOUT {
            let timeout: Duration = Duration::from_millis(config.timeout);
            tcp_stream
                .set_read_timeout(Some(timeout))
                .map_err(|_: io::Error| RequestError::SetReadTimeoutError)?;
            tcp_stream
                .set_write_timeout(Some(timeout))
                .map_err(|_: io::Error| RequestError::SetWriteTimeoutError)?;
        }
        Ok(tcp_stream)
    }
}

/// RequestTrait implementation for TcpRequest.
impl RequestTrait for TcpRequest {
    type RequestResult = Result<BoxResponseTrait, RequestError>;

    /// Sends data through the TCP request.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - The data to be sent.
    ///
    /// # Returns
    ///
    /// - `Self::RequestResult` - The result of the send operation.
    #[inline]
    fn send(&mut self, data: &[u8]) -> Self::RequestResult {
        let mut stream: TcpStream = self
            .get_connection_stream()
            .map_err(|_: RequestError| RequestError::TcpStreamConnectError)?;
        self.send_request(&mut stream, data)
    }
}
