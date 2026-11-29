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
        Self {
            config: self.get_config().clone(),
            socket: None,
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
    /// - `(UdpResponseBinary, bool)` - Response bytes and whether `recv` succeeded cleanly.
    #[inline]
    fn read_response_bytes(
        socket: &UdpSocket,
        cfg_buffer_size: usize,
    ) -> (UdpResponseBinary, bool) {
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
    ///
    /// # Returns
    ///
    /// - `Result<UdpSocket, RequestError>` - A `Result` containing the configured `UdpSocket` or a `RequestError`.
    #[inline]
    fn create_connection_socket(config: &Config) -> Result<UdpSocket, RequestError> {
        let port: u16 = config.port as u16;
        let timeout: Duration = Duration::from_millis(config.timeout);
        let socket: UdpSocket = UdpSocket::bind(UDP_BIND_ADDR)
            .map_err(|_: io::Error| RequestError::UdpSocketCreateError)?;
        if let Ok(ip) = config.host.parse::<IpAddr>() {
            socket.connect(SocketAddr::new(ip, port))
        } else {
            socket.connect((config.host.as_str(), port))
        }
        .map_err(|_: io::Error| RequestError::UdpSocketConnectError)?;
        socket
            .set_read_timeout(Some(timeout))
            .map_err(|_: io::Error| RequestError::SetReadTimeoutError)?;
        socket
            .set_write_timeout(Some(timeout))
            .map_err(|_: io::Error| RequestError::SetWriteTimeoutError)?;
        Ok(socket)
    }
}

/// Implements the `RequestTrait` for `UdpRequest`.
impl RequestTrait for UdpRequest {
    type RequestResult = RequestResult;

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
        let cfg_buffer_size: usize = self.get_config().buffer_size;
        if self.get_mut_socket().is_none() {
            let new_socket: UdpSocket = Self::create_connection_socket(self.get_config())?;
            let _: &mut Self = self.set_socket(Some(new_socket));
        }
        let send_res: io::Result<usize> = match self.get_mut_socket().as_ref() {
            Some(socket) => socket.send(data),
            None => return Err(RequestError::UdpSocketCreateError),
        };
        if let Err(err) = send_res {
            let _: &mut Self = self.set_socket(None);
            return Err(RequestError::SendResponseError(err.to_string()));
        }
        let (response_bytes, recv_ok): (UdpResponseBinary, bool) =
            match self.get_mut_socket().as_ref() {
                Some(socket) => Self::read_response_bytes(socket, cfg_buffer_size),
                None => (Vec::new(), false),
            };
        if !recv_ok {
            let _: &mut Self = self.set_socket(None);
        }
        Ok(Box::new(response_bytes))
    }
}
