use super::*;

/// Implements the `Default` trait for `UdpRequest`.
impl Default for UdpRequest {
    /// Creates a default `UdpRequest` instance.
    ///
    /// # Returns
    ///
    /// - `Self` - A new `UdpRequest` with default configuration.
    #[inline(always)]
    fn default() -> Self {
        Self {
            config: Config::default(),
            socket: None,
            resolved_addr: None,
        }
    }
}

/// Implements `Clone` for `UdpRequest`, cloning configuration with a fresh unconnected socket slot.
impl Clone for UdpRequest {
    /// Clones the request configuration without sharing the cached OS socket descriptor.
    ///
    /// # Returns
    ///
    /// - `Self` - A cloned `UdpRequest` instance.
    #[inline(always)]
    fn clone(&self) -> Self {
        let Self {
            config,
            resolved_addr,
            ..
        } = self;
        Self {
            config: config.clone(),
            socket: None,
            resolved_addr: *resolved_addr,
        }
    }
}

/// Implementation of `UdpRequest`.
impl UdpRequest {
    /// Reads the response from the UDP socket using a reusable thread-local scratch buffer.
    ///
    /// # Arguments
    ///
    /// - `&UdpSocket` - The UDP socket to read the response from.
    /// - `usize` - Configured maximum buffer size.
    ///
    /// # Returns
    ///
    /// - `(Vec<u8>, bool)` - Response bytes and whether `recv` succeeded cleanly.
    #[inline]
    fn read_response_bytes(socket: &UdpSocket, cfg_buffer_size: usize) -> (Vec<u8>, bool) {
        if cfg_buffer_size == 0 {
            return (Vec::new(), true);
        }
        let read_len: usize = cfg_buffer_size.min(UDP_MAX_DATAGRAM_SIZE);
        UDP_READ_SCRATCH.with(|cell: &RefCell<Vec<u8>>| {
            let mut scratch: RefMut<'_, Vec<u8>> = cell.borrow_mut();
            if scratch.len() < read_len {
                scratch.resize(read_len, 0u8);
            }
            match socket.recv(&mut scratch[..read_len]) {
                Ok(n) => (scratch[..n].to_vec(), true),
                Err(_) => (Vec::new(), false),
            }
        })
    }

    /// Creates and configures a UDP socket for the connection.
    ///
    /// # Arguments
    ///
    /// - `&Config` - Request configuration specifying host, port, and timeout.
    /// - `Option<SocketAddr>` - Optional pre-parsed target socket address.
    ///
    /// # Returns
    ///
    /// - `Result<UdpSocket, RequestError>` - A `Result` containing the configured `UdpSocket` or a `RequestError`.
    #[inline]
    fn create_connection_socket(
        config: &Config,
        resolved_addr: Option<SocketAddr>,
    ) -> Result<UdpSocket, RequestError> {
        let socket: UdpSocket = UdpSocket::bind(UDP_BIND_ADDR)
            .map_err(|_: io::Error| RequestError::UdpSocketCreateError)?;
        if let Some(addr) = resolved_addr {
            socket.connect(addr)
        } else {
            let port: u16 = config.port as u16;
            if let Ok(ip) = config.host.parse::<IpAddr>() {
                socket.connect(SocketAddr::new(ip, port))
            } else {
                socket.connect((config.host.as_str(), port))
            }
        }
        .map_err(|_: io::Error| RequestError::UdpSocketConnectError)?;
        if config.timeout != DEFAULT_TIMEOUT {
            let timeout: Duration = Duration::from_millis(config.timeout);
            socket
                .set_read_timeout(Some(timeout))
                .map_err(|_: io::Error| RequestError::SetReadTimeoutError)?;
            socket
                .set_write_timeout(Some(timeout))
                .map_err(|_: io::Error| RequestError::SetWriteTimeoutError)?;
        }
        Ok(socket)
    }
}

/// Implements the `RequestTrait` for `UdpRequest`.
impl RequestTrait for UdpRequest {
    type RequestResult = Result<BoxResponseTrait, RequestError>;

    /// Sends a UDP request with the given data.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - The data to send in the request.
    ///
    /// # Returns
    ///
    /// - `Self::RequestResult` - The result of the request, containing either the response or an error.
    #[inline]
    fn send(&mut self, data: &[u8]) -> Self::RequestResult {
        let Self {
            config,
            socket: socket_slot,
            resolved_addr,
        } = self;
        let cfg_buffer_size: usize = config.buffer_size;
        let socket: &UdpSocket = match socket_slot.as_ref() {
            Some(existing) => existing,
            None => {
                let new_socket: UdpSocket = Self::create_connection_socket(config, *resolved_addr)?;
                socket_slot.insert(new_socket)
            }
        };
        if let Err(err) = socket.send(data) {
            *socket_slot = None;
            return Err(RequestError::SendResponseError(err.to_string()));
        }
        let (response_bytes, recv_ok): (Vec<u8>, bool) =
            Self::read_response_bytes(socket, cfg_buffer_size);
        if !recv_ok {
            *socket_slot = None;
        }
        Ok(Box::new(response_bytes))
    }
}
