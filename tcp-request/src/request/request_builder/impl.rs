use super::*;

/// Default implementation for RequestBuilder.
impl Default for RequestBuilder {
    /// Creates a default RequestBuilder instance.
    ///
    /// # Returns
    ///
    /// - `RequestBuilder` - A new RequestBuilder with default configuration.
    #[inline(always)]
    fn default() -> Self {
        Self {
            tcp_request: TcpRequest::default(),
        }
    }
}

/// Implementation for RequestBuilder methods.
impl RequestBuilder {
    /// Writes all slices in `bufs` using `write_vectored`, handling partial writes and `Interrupted`.
    ///
    /// # Arguments
    ///
    /// - `&mut W` - Target writer supporting vectored I/O.
    /// - `&mut [IoSlice<'_>]` - Ordered buffer slices to transmit completely.
    ///
    /// # Returns
    ///
    /// - `io::Result<()>` - `Ok(())` once all bytes are written, or the underlying I/O error.
    #[inline]
    pub fn write_vectored_all<W>(writer: &mut W, bufs: &mut [IoSlice<'_>]) -> io::Result<()>
    where
        W: Write,
    {
        let mut idx: usize = 0;
        while idx < bufs.len() && bufs[idx].is_empty() {
            idx += 1;
        }
        while idx < bufs.len() {
            match writer.write_vectored(&bufs[idx..]) {
                Ok(0) => {
                    return Err(io::Error::new(ErrorKind::WriteZero, WRITE_ZERO_ERR_MSG));
                }
                Ok(mut written) => {
                    while written > 0 {
                        let slice_len: usize = bufs[idx].len();
                        if written < slice_len {
                            let rest: &[u8] = &bufs[idx][written..];
                            bufs[idx] = IoSlice::new(unsafe {
                                slice::from_raw_parts(rest.as_ptr(), rest.len())
                            });
                            break;
                        }
                        written -= slice_len;
                        idx += 1;
                        while idx < bufs.len() && bufs[idx].is_empty() {
                            idx += 1;
                        }
                    }
                }
                Err(err) if err.kind() == ErrorKind::Interrupted => {}
                Err(err) => return Err(err),
            }
        }
        Ok(())
    }
    /// Creates a new RequestBuilder instance.
    ///
    /// # Returns
    ///
    /// - `RequestBuilder` - A new RequestBuilder with default configuration.
    #[inline(always)]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the target host for the request.
    ///
    /// # Arguments
    ///
    /// - `T` - The host address (any type that implements Into<String>).
    ///
    /// # Returns
    ///
    /// - `&mut Self` - The builder for method chaining.
    #[inline(always)]
    pub fn host<T>(&mut self, host: T) -> &mut Self
    where
        T: Into<String>,
    {
        self.get_mut_tcp_request().get_mut_config().host = host.into();
        self
    }

    /// Sets the target port for the request.
    ///
    /// # Arguments
    ///
    /// - `usize` - The port number.
    ///
    /// # Returns
    ///
    /// - `&mut Self` - The builder for method chaining.
    #[inline(always)]
    pub fn port(&mut self, port: usize) -> &mut Self {
        self.get_mut_tcp_request().get_mut_config().port = port;
        self
    }

    /// Sets the buffer size for the request.
    ///
    /// # Arguments
    ///
    /// - `usize` - The buffer size in bytes.
    ///
    /// # Returns
    ///
    /// - `&mut Self` - The builder for method chaining.
    #[inline(always)]
    pub fn buffer(&mut self, buffer_size: usize) -> &mut Self {
        self.get_mut_tcp_request().get_mut_config().buffer_size = buffer_size;
        self
    }

    /// Sets the timeout for the request in milliseconds.
    ///
    /// # Arguments
    ///
    /// - `u64` - The timeout duration in milliseconds.
    ///
    /// # Returns
    ///
    /// - `&mut Self` - The builder for method chaining.
    #[inline(always)]
    pub fn timeout(&mut self, timeout: u64) -> &mut Self {
        self.get_mut_tcp_request().get_mut_config().timeout = timeout;
        self
    }

    /// Builds and returns the configured request.
    ///
    /// # Returns
    ///
    /// - `BoxRequestTrait` - A boxed request trait object ready for use.
    #[inline(always)]
    pub fn build(&mut self) -> BoxRequestTrait {
        let mut tcp_request: TcpRequest = take(self.get_mut_tcp_request());
        let port: u16 = tcp_request.config.port as u16;
        tcp_request.resolved_addr = tcp_request
            .config
            .host
            .parse::<IpAddr>()
            .ok()
            .map(|ip: IpAddr| SocketAddr::new(ip, port));
        Box::new(tcp_request)
    }
}
