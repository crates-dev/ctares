use super::*;

/// Default implementation for Response.
impl Default for Response {
    /// Creates a default empty response.
    ///
    /// # Returns
    ///
    /// - `Response` - New response with empty data.
    #[inline(always)]
    fn default() -> Self {
        Self { data: Vec::new() }
    }
}

/// Implementation of Response methods.
impl Response {
    /// Creates a Response from convertible data.
    ///
    /// # Arguments
    ///
    /// - `T` - Data convertible to ResponseData.
    ///
    /// # Returns
    ///
    /// - `Response` - New response containing the data.
    #[inline(always)]
    pub fn from<T>(data: T) -> Self
    where
        T: Into<ResponseData>,
    {
        Self { data: data.into() }
    }

    /// Sends the response through the specified socket.
    ///
    /// # Arguments
    ///
    /// - `&Option<ArcRwLockUdpSocket>` - Optional socket reference.
    /// - `&Option<SocketAddr>` - Optional target address.
    ///
    /// # Returns
    ///
    /// - `ResponseResult` - Result of the send operation.
    pub async fn send(
        &self,
        socket_opt: &Option<ArcRwLockUdpSocket>,
        addr_opt: &Option<SocketAddr>,
    ) -> ResponseResult {
        let Some(socket_lock) = socket_opt else {
            return Err(ResponseError::SocketNotAvailable);
        };
        let Some(addr) = addr_opt else {
            return Err(ResponseError::AddressNotAvailable);
        };
        let socket: RwLockReadGuard<'_, UdpSocket> = socket_lock.get_read_lock().await;
        socket
            .send_to(self.get_data(), addr)
            .await
            .map_err(|error: io::Error| ResponseError::SendError(error.to_string()))?;
        Ok(())
    }
}
