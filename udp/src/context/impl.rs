use super::*;

/// Provides a default implementation for ContextData.
impl Default for ContextData {
    /// Creates a default ContextData with empty values.
    ///
    /// # Returns
    ///
    /// - `Self` - A new instance with default values.
    #[inline(always)]
    fn default() -> Self {
        Self {
            aborted: false,
            socket: None,
            request: Vec::new(),
            response: Response::default(),
            client_addr: None,
            attributes: HashMap::new(),
        }
    }
}

/// Provides a default implementation for Context.
impl Default for Context {
    /// Creates a default Context wrapping default ContextData.
    ///
    /// # Returns
    ///
    /// - `Self` - A new instance with default values.
    #[inline(always)]
    fn default() -> Self {
        Self(Arc::new(sync::RwLock::new(ContextData::default())))
    }
}

/// Implementation of methods for ContextData.
impl ContextData {
    /// Creates a new ContextData with the given socket, request, and client address.
    ///
    /// # Arguments
    ///
    /// - `ArcRwLockUdpSocket` - The network socket.
    /// - `Vec<u8>` - The request data.
    /// - `SocketAddr` - The client's socket address.
    ///
    /// # Returns
    ///
    /// - `Self` - A new ContextData instance.
    pub fn new(socket: ArcRwLockUdpSocket, request: Vec<u8>, client_addr: SocketAddr) -> Self {
        Self {
            aborted: false,
            socket: Some(socket),
            request,
            response: Response::default(),
            client_addr: Some(client_addr),
            attributes: HashMap::new(),
        }
    }
}

/// Implementation of methods for Context.
impl Context {
    /// Creates a new Context with the given socket, request, and client address.
    ///
    /// # Arguments
    ///
    /// - `&ArcRwLockUdpSocket` - The network socket.
    /// - `&[u8]` - The request data.
    /// - `SocketAddr` - The client's socket address.
    ///
    /// # Returns
    ///
    /// - `Self` - A new Context instance.
    #[inline(always)]
    pub fn new(socket: &ArcRwLockUdpSocket, request: &[u8], client_addr: SocketAddr) -> Self {
        Self(Arc::new(sync::RwLock::new(ContextData::new(
            socket.clone(),
            request.to_vec(),
            client_addr,
        ))))
    }

    /// Creates a new Context taking ownership of `socket` and `request` without cloning the packet.
    ///
    /// # Arguments
    ///
    /// - `ArcRwLockUdpSocket` - The network socket.
    /// - `Vec<u8>` - Owned request data.
    /// - `SocketAddr` - The client's socket address.
    ///
    /// # Returns
    ///
    /// - `Self` - A new Context instance.
    #[inline(always)]
    pub(crate) fn from_owned(
        socket: ArcRwLockUdpSocket,
        request: Vec<u8>,
        client_addr: SocketAddr,
    ) -> Self {
        Self(Arc::new(sync::RwLock::new(ContextData::new(
            socket,
            request,
            client_addr,
        ))))
    }

    /// Resets an unshared `Context` in place for the next datagram, reusing its allocation and request buffer.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Incoming packet bytes to copy into the request buffer.
    /// - `SocketAddr` - The client's socket address.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if the `Context` was uniquely owned and reset in place, `false` otherwise.
    #[inline(always)]
    pub(crate) fn reset_if_unique(&mut self, data: &[u8], client_addr: SocketAddr) -> bool {
        let Self(arc_lock) = self;
        if let Some(rw_lock) = Arc::get_mut(arc_lock) {
            let inner: &mut ContextData = rw_lock.get_mut().unwrap_or_else(PoisonError::into_inner);
            inner.aborted = false;
            inner.request.clear();
            inner.request.extend_from_slice(data);
            inner.response.data.clear();
            inner.client_addr = Some(client_addr);
            if !inner.attributes.is_empty() {
                inner.attributes.clear();
            }
            return true;
        }
        false
    }

    /// Acquires a read lock on the inner context data.
    ///
    /// # Returns
    ///
    /// - `sync::RwLockReadGuard<'_, ContextData>` - The read guard for the inner context.
    #[inline(always)]
    fn read_sync(&self) -> sync::RwLockReadGuard<'_, ContextData> {
        self.0.read().unwrap_or_else(PoisonError::into_inner)
    }

    /// Acquires a write lock on the inner context data.
    ///
    /// # Returns
    ///
    /// - `sync::RwLockWriteGuard<'_, ContextData>` - The write guard for the inner context.
    #[inline(always)]
    fn write_sync(&self) -> sync::RwLockWriteGuard<'_, ContextData> {
        self.0.write().unwrap_or_else(PoisonError::into_inner)
    }

    /// Checks if the context has been marked as aborted.
    ///
    /// # Returns
    ///
    /// - `bool` - True if the context is aborted, otherwise false.
    #[inline(always)]
    pub async fn get_aborted(&self) -> bool {
        self.read_sync().get_aborted()
    }

    /// Sets the aborted flag for the context.
    ///
    /// # Arguments
    ///
    /// - `bool` - The aborted state to set.
    #[inline(always)]
    pub async fn set_aborted(&self, aborted: bool) {
        self.write_sync().set_aborted(aborted);
    }

    /// Marks the context as aborted.
    #[inline(always)]
    pub async fn aborted(&self) {
        self.write_sync().set_aborted(true);
    }

    /// Cancels the aborted state of the context.
    #[inline(always)]
    pub async fn cancel_aborted(&self) {
        self.write_sync().set_aborted(false);
    }

    /// Retrieves the underlying network socket, if available.
    ///
    /// # Returns
    ///
    /// - `Option<ArcRwLockUdpSocket>` - The thread-safe, shareable network socket if it exists.
    #[inline(always)]
    pub async fn try_get_socket(&self) -> Option<ArcRwLockUdpSocket> {
        self.read_sync().get_socket()
    }

    /// Retrieves the underlying network socket.
    ///
    /// # Returns
    ///
    /// - `ArcRwLockUdpSocket` - The thread-safe, shareable network socket.
    ///
    /// # Panics
    ///
    /// - If the network socket is not found.
    #[inline(always)]
    pub async fn get_socket(&self) -> ArcRwLockUdpSocket {
        self.try_get_socket().await.unwrap()
    }

    /// Retrieves the current request.
    ///
    /// # Returns
    ///
    /// - `Vec<u8>` - A clone of the current request.
    #[inline(always)]
    pub async fn get_request(&self) -> Vec<u8> {
        self.read_sync().get_request().clone()
    }

    /// Borrows the current UDP request byte slice under the read lock without cloning.
    ///
    /// # Arguments
    ///
    /// - `F` - Closure receiving the borrowed `&[u8]` request payload.
    ///
    /// # Returns
    ///
    /// - `R` - Value returned by `f`.
    #[inline(always)]
    pub fn with_request<F, R>(&self, f: F) -> R
    where
        F: FnOnce(&[u8]) -> R,
    {
        let guard: sync::RwLockReadGuard<'_, ContextData> = self.read_sync();
        f(guard.get_request())
    }

    /// Retrieves the current response.
    ///
    /// # Returns
    ///
    /// - `Response` - A clone of the current response.
    #[inline(always)]
    pub async fn get_response(&self) -> Response {
        self.read_sync().get_response().clone()
    }

    /// Retrieves the client address, if available.
    ///
    /// # Returns
    ///
    /// - `Option<SocketAddr>` - The client address if present.
    #[inline(always)]
    pub async fn try_get_client_addr(&self) -> Option<SocketAddr> {
        self.read_sync().get_client_addr()
    }

    /// Retrieves the client address.
    ///
    /// # Returns
    ///
    /// - `SocketAddr` - The client address.
    ///
    /// # Panics
    ///
    /// - If the client address is not found.
    pub async fn get_client_addr(&self) -> SocketAddr {
        self.try_get_client_addr().await.unwrap()
    }

    /// Retrieves the client address as a string.
    ///
    /// # Returns
    ///
    /// - `Option<String>` - The string representation of the client address if available.
    pub async fn try_get_client_addr_string(&self) -> Option<String> {
        self.try_get_client_addr()
            .await
            .map(|addr: SocketAddr| addr.to_string())
    }

    /// Retrieves the client host IP address.
    ///
    /// # Returns
    ///
    /// - `Option<IpAddr>` - The client IP address if available.
    pub async fn try_get_client_host(&self) -> Option<IpAddr> {
        self.try_get_client_addr()
            .await
            .map(|addr: SocketAddr| addr.ip())
    }

    /// Retrieves the client port number.
    ///
    /// # Returns
    ///
    /// - `Option<u16>` - The client port number if available.
    pub async fn try_get_client_port(&self) -> Option<u16> {
        self.try_get_client_addr()
            .await
            .map(|addr: SocketAddr| addr.port())
    }

    /// Sets an attribute in the context.
    ///
    /// # Arguments
    ///
    /// - `K` - The key of the attribute to set.
    /// - `V` - The value of the attribute.
    ///
    /// # Returns
    ///
    /// - `&Self` - A reference to the modified context.
    pub async fn set_attribute<K, V>(&self, key: K, value: V) -> &Self
    where
        K: AsRef<str>,
        V: AnySendSyncClone,
    {
        self.write_sync()
            .get_mut_attributes()
            .insert(key.as_ref().to_owned(), Arc::new(value));
        self
    }

    /// Attempts to retrieve a specific attribute by its key.
    ///
    /// # Arguments
    ///
    /// - `K` - The key of the attribute to retrieve.
    ///
    /// # Returns
    ///
    /// - `Option<V>` - The attribute value if it exists and can be cast to the specified type.
    pub async fn try_get_attribute<V, K>(&self, key: K) -> Option<V>
    where
        V: AnySendSyncClone,
        K: AsRef<str>,
    {
        self.read_sync()
            .get_attributes()
            .get(key.as_ref())
            .and_then(|arc: &Arc<dyn Any + Send + Sync>| arc.downcast_ref::<V>())
            .cloned()
    }

    /// Retrieves a specific attribute by its key.
    ///
    /// # Arguments
    ///
    /// - `K` - The key of the attribute to retrieve.
    ///
    /// # Returns
    ///
    /// - `V` - The attribute value.
    ///
    /// # Panics
    ///
    /// - If the attribute is not found.
    pub async fn get_attribute<V, K>(&self, key: K) -> V
    where
        V: AnySendSyncClone,
        K: AsRef<str>,
    {
        self.try_get_attribute(key).await.unwrap()
    }

    /// Removes an attribute from the context.
    ///
    /// # Arguments
    ///
    /// - `K` - The key of the attribute to remove.
    ///
    /// # Returns
    ///
    /// - `&Self` - A reference to the modified context.
    pub async fn remove_attribute<K>(&self, key: K) -> &Self
    where
        K: AsRef<str>,
    {
        self.write_sync().get_mut_attributes().remove(key.as_ref());
        self
    }

    /// Clears all attributes from the context.
    ///
    /// # Returns
    ///
    /// - `&Self` - A reference to the modified context.
    pub async fn clear_attributes(&self) -> &Self {
        self.write_sync().get_mut_attributes().clear();
        self
    }

    /// Sends raw response slice bytes directly to the client with zero heap allocation.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Borrowed response payload bytes.
    ///
    /// # Returns
    ///
    /// - `Result<(), ResponseError>` - Result of the send operation.
    pub async fn send_slice(&self, payload: &[u8]) -> Result<(), ResponseError> {
        let (socket_arc, addr): (Arc<UdpSocket>, SocketAddr) = {
            let ctx: sync::RwLockReadGuard<'_, ContextData> = self.read_sync();
            let (Some(sock_ref), Some(addr)) = (ctx.socket.as_ref(), ctx.client_addr) else {
                return Err(ResponseError::SocketNotAvailable);
            };
            if sock_ref.as_socket().try_send_to(payload, addr).is_ok() {
                return Ok(());
            }
            (sock_ref.clone_arc(), addr)
        };
        socket_arc
            .send_to(payload, addr)
            .await
            .map_err(|error: io::Error| ResponseError::SendError(error.to_string()))?;
        Ok(())
    }

    /// Sends a response to the client.
    ///
    /// # Arguments
    ///
    /// - `T` - The response data.
    ///
    /// # Returns
    ///
    /// - `Result<(), ResponseError>` - Result of the send operation.
    #[inline(always)]
    pub async fn send<T>(&self, data: T) -> Result<(), ResponseError>
    where
        T: Into<Vec<u8>>,
    {
        let payload: Vec<u8> = data.into();
        self.send_slice(&payload).await
    }
}
