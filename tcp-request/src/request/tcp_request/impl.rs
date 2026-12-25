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
            scratch: Vec::new(),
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
        let res: io::Result<()> = if total_len <= TCP_WRITE_STACK_BUF_SIZE {
            let mut stack_buf: MaybeUninit<[u8; TCP_WRITE_STACK_BUF_SIZE]> = MaybeUninit::uninit();
            let dst: *mut u8 = stack_buf.as_mut_ptr().cast::<u8>();
            let filled: &[u8] = unsafe {
                ptr::copy_nonoverlapping(data.as_ptr(), dst, data.len());
                ptr::copy_nonoverlapping(
                    SPLIT_REQUEST_BYTES.as_ptr(),
                    dst.add(data.len()),
                    SPLIT_REQUEST_BYTES.len(),
                );
                slice::from_raw_parts(dst.cast_const(), total_len)
            };
            stream.write_all(filled)
        } else {
            let _: io::Result<()> = stream.set_nodelay(true);
            stream
                .write_all(data)
                .and_then(|(): ()| stream.write_all(SPLIT_REQUEST_BYTES))
        };
        res.map_err(|_: io::Error| RequestError::RequestError)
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

    /// Reads response from the TCP connection using the request's reusable scratch buffer.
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
        let Self {
            config, scratch, ..
        } = self;
        let cfg_buffer_size: usize = config.buffer_size;
        if cfg_buffer_size == 0 {
            return Ok(Box::new(<InlineResponse as ResponseTrait>::from(&[])));
        }
        let chunk_size: usize = cfg_buffer_size.min(TCP_READ_CHUNK_CAP);
        if scratch.len() < chunk_size {
            scratch.resize(chunk_size, 0u8);
        }
        let buf: &mut [u8] = &mut scratch[..chunk_size];
        let mut filled: usize = match stream.read(buf) {
            Ok(0) | Err(_) => return Ok(Box::new(<InlineResponse as ResponseTrait>::from(&[]))),
            Ok(n) => n,
        };
        while filled < chunk_size {
            match stream.read(&mut buf[filled..]) {
                Ok(0) | Err(_) => {
                    return Ok(Box::new(<InlineResponse as ResponseTrait>::from(
                        &buf[..filled],
                    )));
                }
                Ok(n) => filled += n,
            }
        }
        let mut out: Vec<u8> = buf.to_vec();
        while let Ok(n) = stream.read(buf) {
            if n == 0 {
                break;
            }
            out.extend_from_slice(&buf[..n]);
        }
        Ok(Box::new(InlineResponse::from_vec(out)))
    }

    /// Establishes a TCP connection to the configured host and port.
    ///
    /// # Returns
    ///
    /// - `io::Result<TcpStream>` - The TCP stream or I/O error.
    #[inline]
    fn get_connection_stream(&self) -> io::Result<TcpStream> {
        let Self {
            config,
            resolved_addr,
            ..
        } = self;
        let tcp_stream: TcpStream = if let Some(addr) = *resolved_addr {
            TcpStream::connect(addr)?
        } else {
            let port: u16 = config.port as u16;
            TcpStream::connect((config.host.as_str(), port))?
        };
        let _: io::Result<()> = tcp_stream.set_nodelay(true);
        if config.timeout != DEFAULT_TIMEOUT {
            let timeout: Duration = Duration::from_millis(config.timeout);
            tcp_stream.set_read_timeout(Some(timeout))?;
            tcp_stream.set_write_timeout(Some(timeout))?;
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
            .map_err(|_: io::Error| RequestError::TcpStreamConnectError)?;
        self.send_request(&mut stream, data)
    }
}
