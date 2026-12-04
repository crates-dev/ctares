use super::*;

/// Provides a default implementation for ServerConfigData.
impl Default for ServerConfigData {
    /// Creates a new ServerConfigData instance with default values.
    ///
    /// # Returns
    ///
    /// - `Self` - A new instance with default configuration.
    #[inline(always)]
    fn default() -> Self {
        Self {
            host: DEFAULT_HOST.to_owned(),
            port: DEFAULT_PORT,
            buffer_size: DEFAULT_BUFFER_SIZE,
        }
    }
}

/// Provides a default implementation for ServerConfig.
impl Default for ServerConfig {
    /// Creates a new ServerConfig instance with default values.
    ///
    /// # Returns
    ///
    /// - `Self` - A new instance wrapping default ServerConfigData.
    #[inline(always)]
    fn default() -> Self {
        Self(Arc::new(sync::RwLock::new(ServerConfigData::default())))
    }
}

/// Inherent implementation of [`ServerConfig`].
impl ServerConfig {
    /// Creates a new ServerConfig instance with default settings.
    ///
    /// # Returns
    ///
    /// - `Self` - A new ServerConfig instance.
    #[inline(always)]
    pub fn new() -> Self {
        Self::default()
    }

    /// Acquires a read lock on the inner configuration data.
    ///
    /// # Returns
    ///
    /// - `sync::RwLockReadGuard<'_, ServerConfigData>` - The read guard.
    #[inline(always)]
    pub(crate) fn read_sync(&self) -> sync::RwLockReadGuard<'_, ServerConfigData> {
        self.0.read().unwrap_or_else(
            |err: PoisonError<sync::RwLockReadGuard<'_, ServerConfigData>>| err.into_inner(),
        )
    }

    /// Acquires a write lock on the inner configuration data.
    ///
    /// # Returns
    ///
    /// - `sync::RwLockWriteGuard<'_, ServerConfigData>` - The write guard.
    #[inline(always)]
    pub(crate) fn write_sync(&self) -> sync::RwLockWriteGuard<'_, ServerConfigData> {
        self.0.write().unwrap_or_else(
            |err: PoisonError<sync::RwLockWriteGuard<'_, ServerConfigData>>| err.into_inner(),
        )
    }

    /// Gets a clone of the inner configuration data.
    ///
    /// # Returns
    ///
    /// - `ServerConfigData` - A clone of the configuration data.
    #[inline(always)]
    pub(crate) fn get_data_sync(&self) -> ServerConfigData {
        self.read_sync().clone()
    }

    /// Gets the host address.
    ///
    /// # Returns
    ///
    /// - `String` - The host address.
    pub async fn get_host(&self) -> String {
        self.read_sync().host.clone()
    }

    /// Gets the port number.
    ///
    /// # Returns
    ///
    /// - `u16` - The port number.
    pub async fn get_port(&self) -> u16 {
        self.read_sync().port
    }

    /// Gets the buffer size.
    ///
    /// # Returns
    ///
    /// - `usize` - The buffer size in bytes.
    pub async fn get_buffer_size(&self) -> usize {
        self.read_sync().buffer_size
    }

    /// Sets the host address.
    ///
    /// # Arguments
    ///
    /// - `H` - Type that can be converted into String.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self for method chaining.
    pub async fn host<H>(&self, host: H) -> &Self
    where
        H: Into<String>,
    {
        self.write_sync().host = host.into();
        self
    }

    /// Sets the port number.
    ///
    /// # Arguments
    ///
    /// - `u16` - The port number.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self for method chaining.
    pub async fn port(&self, port: u16) -> &Self {
        self.write_sync().port = port;
        self
    }

    /// Sets the buffer size.
    ///
    /// # Arguments
    ///
    /// - `usize` - The buffer size in bytes.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self for method chaining.
    pub async fn buffer_size(&self, buffer_size: usize) -> &Self {
        self.write_sync().buffer_size = buffer_size;
        self
    }
}
