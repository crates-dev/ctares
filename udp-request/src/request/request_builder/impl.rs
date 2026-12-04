use super::*;

/// Implements the `Default` trait for `RequestBuilder`.
impl Default for RequestBuilder {
    /// Creates a default `RequestBuilder` instance.
    ///
    /// # Returns
    ///
    /// - `Self` - A new `RequestBuilder` with default values.
    #[inline(always)]
    fn default() -> Self {
        Self {
            udp_request: UdpRequest::default(),
        }
    }
}

/// Implementation of `RequestBuilder`.
impl RequestBuilder {
    /// Creates a new `RequestBuilder`.
    ///
    /// # Returns
    ///
    /// - `Self` - A new `RequestBuilder` instance.
    #[inline(always)]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the host for the UDP request.
    ///
    /// # Arguments
    ///
    /// - `T` - The host address, which can be any type that implements `Into<String>`.
    ///
    /// # Returns
    ///
    /// - `&mut Self` - A mutable reference to the `RequestBuilder` for method chaining.
    #[inline(always)]
    pub fn host<T>(&mut self, host: T) -> &mut Self
    where
        T: Into<String>,
    {
        self.get_mut_udp_request().get_mut_config().host = host.into();
        self
    }

    /// Sets the port for the UDP request.
    ///
    /// # Arguments
    ///
    /// - `usize` - The port number.
    ///
    /// # Returns
    ///
    /// - `&mut Self` - A mutable reference to the `RequestBuilder` for method chaining.
    #[inline(always)]
    pub fn port(&mut self, port: usize) -> &mut Self {
        self.get_mut_udp_request().get_mut_config().port = port;
        self
    }

    /// Sets the buffer size for the UDP request.
    ///
    /// # Arguments
    ///
    /// - `usize` - The buffer size in bytes.
    ///
    /// # Returns
    ///
    /// - `&mut Self` - A mutable reference to the `RequestBuilder` for method chaining.
    #[inline(always)]
    pub fn buffer(&mut self, buffer_size: usize) -> &mut Self {
        self.get_mut_udp_request().get_mut_config().buffer_size = buffer_size;
        self
    }

    /// Sets the timeout for the UDP request.
    ///
    /// # Arguments
    ///
    /// - `u64` - The timeout in milliseconds.
    ///
    /// # Returns
    ///
    /// - `&mut Self` - A mutable reference to the `RequestBuilder` for method chaining.
    #[inline(always)]
    pub fn timeout(&mut self, timeout: u64) -> &mut Self {
        self.get_mut_udp_request().get_mut_config().timeout = timeout;
        self
    }

    /// Builds the `UdpRequest` and returns a boxed trait object.
    ///
    /// # Returns
    ///
    /// - `BoxRequestTrait` - A boxed `RequestTrait` object that can be used to send the request.
    #[inline(always)]
    pub fn build(&mut self) -> BoxRequestTrait {
        let mut udp_request: UdpRequest = take(self.get_mut_udp_request());
        let port: u16 = udp_request.config.port as u16;
        udp_request.resolved_addr = udp_request
            .config
            .host
            .parse::<IpAddr>()
            .ok()
            .map(|ip: IpAddr| SocketAddr::new(ip, port));
        Box::new(udp_request)
    }
}
