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
