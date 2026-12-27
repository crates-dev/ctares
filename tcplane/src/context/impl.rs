use super::*;

/// Provides a default implementation for ContextData.
impl Default for ContextData {
    /// Creates a new ContextData instance with default values.
    ///
    /// # Returns
    ///
    /// - `Self` - A new instance with default configuration.
    #[inline(always)]
    fn default() -> Self {
        Self {
            aborted: false,
            closed: false,
            stream: None,
            request: Vec::new(),
            response: Response::default(),
            attributes: HashMap::new(),
        }
    }
}

/// Inherent implementation of [`ContextData`].
impl ContextData {
    /// Creates a new ContextData instance with default values.
    ///
    /// # Returns
    ///
    /// - `Self` - A new instance with default configuration.
    #[inline(always)]
    pub fn new() -> Self {
        Self::default()
    }
}

/// Provides a default implementation for Context.
impl Default for Context {
    /// Creates a new Context instance with default values.
    ///
    /// # Returns
    ///
    /// - `Self` - A new Context wrapping default ContextData.
    #[inline(always)]
    fn default() -> Self {
        Self(Arc::new(sync::RwLock::new(ContextData::default())))
    }
}

/// Implementation of `From<ContextData>` for `Context`.
impl From<ContextData> for Context {
    /// Converts a `ContextData` into a `Context`.
    ///
    /// # Arguments
    ///
    /// - `ContextData` - The context data to wrap.
    ///
    /// # Returns
    ///
    /// - `Context` - A new Context instance.
    #[inline(always)]
    fn from(data: ContextData) -> Self {
        Self(Arc::new(sync::RwLock::new(data)))
    }
}

/// Implementation of `From<ArcRwLockStream>` for `Context`.
impl From<ArcRwLockStream> for Context {
    /// Converts an `ArcRwLockStream` into a `Context`.
    ///
    /// # Arguments
    ///
    /// - `ArcRwLockStream` - The stream to set in the context.
    ///
    /// # Returns
    ///
    /// - `Context` - A new Context instance with the stream set.
    #[inline(always)]
    fn from(stream: ArcRwLockStream) -> Self {
        let data: ContextData = ContextData {
            stream: Some(stream),
            ..Default::default()
        };
        Self::from(data)
    }
}

/// Implementation of methods for the Context structure.
impl Context {
    /// Creates a new Context with default values.
    ///
    /// # Returns
    ///
    /// - `Self` - A new Context instance.
    #[inline(always)]
    pub fn new() -> Self {
        Self::default()
    }

    /// Acquires a read lock on the inner context data.
    ///
    /// # Returns
    ///
    /// - `sync::RwLockReadGuard<'_, ContextData>` - The read guard.
    #[inline(always)]
    pub(crate) fn read_sync(&self) -> sync::RwLockReadGuard<'_, ContextData> {
        self.0.read().unwrap_or_else(PoisonError::into_inner)
    }

    /// Acquires a write lock on the inner context data.
    ///
    /// # Returns
    ///
    /// - `sync::RwLockWriteGuard<'_, ContextData>` - The write guard.
    #[inline(always)]
    pub(crate) fn write_sync(&self) -> sync::RwLockWriteGuard<'_, ContextData> {
        self.0.write().unwrap_or_else(PoisonError::into_inner)
    }

    /// Resets a uniquely owned `Context` for reuse on the next connection, closing its stream immediately.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if uniquely owned and reset, `false` if cloned elsewhere.
    #[inline(always)]
    pub(crate) fn reset_for_reuse(&mut self) -> bool {
        let Self(arc_lock) = self;
        if let Some(rw_lock) = Arc::get_mut(arc_lock) {
            let inner: &mut ContextData = rw_lock.get_mut().unwrap_or_else(PoisonError::into_inner);
            inner.aborted = false;
            inner.closed = false;
            inner.stream = None;
            inner.response.clear();
            if !inner.attributes.is_empty() {
                inner.attributes.clear();
            }
            return true;
        }
        false
    }

    /// Rebinds a reused `Context` to a new accepted stream and request payload without locking when uniquely owned.
    ///
    /// # Arguments
    ///
    /// - `ArcRwLockStream` - The accepted connection stream.
    /// - `&[u8]` - Incoming request payload bytes.
    #[inline(always)]
    pub(crate) fn rebind_connection(&mut self, stream: ArcRwLockStream, request_bytes: &[u8]) {
        let Self(arc_lock) = self;
        if let Some(rw_lock) = Arc::get_mut(arc_lock) {
            let inner: &mut ContextData = rw_lock.get_mut().unwrap_or_else(PoisonError::into_inner);
            inner.stream = Some(stream);
            inner.request.clear();
            inner.request.extend_from_slice(request_bytes);
            return;
        }
        let mut inner: sync::RwLockWriteGuard<'_, ContextData> = self.write_sync();
        inner.stream = Some(stream);
        inner.request.clear();
        inner.request.extend_from_slice(request_bytes);
    }

    /// Checks if the context has been marked as aborted.
    ///
    /// # Returns
    ///
    /// - `bool` - True if the context is aborted, otherwise false.
    #[inline(always)]
    pub async fn is_aborted(&self) -> bool {
        self.read_sync().aborted
    }

    /// Sets the aborted flag for the context.
    ///
    /// # Arguments
    ///
    /// - `bool` - The aborted state to set.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self for method chaining.
    #[inline(always)]
    pub async fn set_aborted(&self, aborted: bool) -> &Self {
        self.write_sync().aborted = aborted;
        self
    }

    /// Marks the context as aborted.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to the modified context.
    #[inline(always)]
    pub async fn abort(&self) -> &Self {
        self.write_sync().aborted = true;
        self
    }

    /// Cancels the aborted state of the context.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to the modified context.
    #[inline(always)]
    pub async fn cancel_abort(&self) -> &Self {
        self.write_sync().aborted = false;
        self
    }

    /// Checks if the connection has been closed.
    ///
    /// # Returns
    ///
    /// - `bool` - True if the connection is closed, otherwise false.
    #[inline(always)]
    pub async fn is_closed(&self) -> bool {
        self.read_sync().closed
    }

    /// Sets the closed flag for the connection.
    ///
    /// # Arguments
    ///
    /// - `bool` - The closed state to set.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self for method chaining.
    #[inline(always)]
    pub async fn set_closed(&self, closed: bool) -> &Self {
        self.write_sync().closed = closed;
        self
    }

    /// Marks the connection as closed.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to the modified context.
    #[inline(always)]
    pub async fn close(&self) -> &Self {
        self.write_sync().closed = true;
        self
    }

    /// Opens the connection (clears the closed flag).
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to the modified context.
    #[inline(always)]
    pub async fn open(&self) -> &Self {
        self.write_sync().closed = false;
        self
    }

    /// Checks if the connection has been terminated (aborted or closed).
    ///
    /// # Returns
    ///
    /// - `bool` - True if the connection is either aborted or closed, otherwise false.
    #[inline(always)]
    pub async fn is_terminated(&self) -> bool {
        let data: sync::RwLockReadGuard<'_, ContextData> = self.read_sync();
        data.aborted || data.closed
    }

    /// Gets the stream from the context.
    ///
    /// # Returns
    ///
    /// - `Option<ArcRwLockStream>` - The stream if available.
    #[inline(always)]
    pub async fn try_get_stream(&self) -> Option<ArcRwLockStream> {
        self.read_sync().stream.clone()
    }

    /// Gets the stream from the context.
    ///
    /// # Returns
    ///
    /// - `ArcRwLockStream` - The stream.
    ///
    /// # Panics
    ///
    /// Panics if the stream is not set.
    #[inline(always)]
    pub async fn get_stream(&self) -> ArcRwLockStream {
        self.try_get_stream().await.unwrap()
    }

    /// Sets the stream in the context.
    ///
    /// # Arguments
    ///
    /// - `ArcRwLockStream` - The stream to set.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self for method chaining.
    #[inline(always)]
    pub async fn set_stream(&self, stream: ArcRwLockStream) -> &Self {
        self.write_sync().stream = Some(stream);
        self
    }

    /// Gets the request from the context.
    ///
    /// # Returns
    ///
    /// - `Vec<u8>` - A clone of the request.
    #[inline(always)]
    pub async fn get_request(&self) -> Vec<u8> {
        self.read_sync().request.clone()
    }

    /// Borrows the current request byte slice under the read lock without cloning.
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
        f(&guard.request)
    }

    /// Sets the request in the context.
    ///
    /// # Arguments
    ///
    /// - `Vec<u8>` - The request to set.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self for method chaining.
    #[inline(always)]
    pub async fn set_request(&self, request: Vec<u8>) -> &Self {
        self.write_sync().request = request;
        self
    }

    /// Gets the response from the context.
    ///
    /// # Returns
    ///
    /// - `Response` - A clone of the response.
    #[inline(always)]
    pub async fn get_response(&self) -> Response {
        self.read_sync().response.clone()
    }

    /// Sets the response in the context.
    ///
    /// # Arguments
    ///
    /// - `Response` - The response to set.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self for method chaining.
    #[inline(always)]
    pub async fn set_response(&self, response: Response) -> &Self {
        self.write_sync().response = response;
        self
    }

    /// Attempts to get the socket address from the stream.
    ///
    /// # Returns
    ///
    /// - `Option<SocketAddr>` - The socket address if available.
    #[inline(always)]
    pub async fn try_get_socket_addr(&self) -> Option<SocketAddr> {
        let fallback_stream: ArcRwLockStream = {
            let guard: sync::RwLockReadGuard<'_, ContextData> = self.read_sync();
            match guard.stream.as_ref() {
                Some(stream) => {
                    if let Some(cached) = stream.cached_peer_addr() {
                        return Some(cached);
                    }
                    stream.clone()
                }
                None => return None,
            }
        };
        fallback_stream.try_get_peer_addr().await
    }

    /// Gets the socket address.
    ///
    /// # Returns
    ///
    /// - `SocketAddr` - The socket address.
    ///
    /// # Panics
    ///
    /// Panics if the socket address is not available.
    pub async fn get_socket_addr(&self) -> SocketAddr {
        self.try_get_socket_addr().await.unwrap()
    }

    /// Formats a `u16` in base-10 ASCII directly into `dst` via a two-digit lookup table.
    ///
    /// # Arguments
    ///
    /// - `u16` - Unsigned 16-bit integer to format (`0..=65535`).
    /// - `*mut u8` - Destination pointer with at least 5 writable bytes.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of ASCII digit bytes written (`1..=5`).
    #[inline(always)]
    pub(crate) unsafe fn write_u16_ascii(value: u16, dst: *mut u8) -> usize {
        let pairs: *const u8 = DIGIT_PAIRS.as_ptr();
        unsafe {
            if value >= 10_000 {
                let d0: u16 = value / 10_000;
                let rem4: u16 = value - d0 * 10_000;
                let hi: usize = ((rem4 / 100) as usize) * 2;
                let lo: usize = ((rem4 % 100) as usize) * 2;
                *dst = b'0' + (d0 as u8);
                *dst.add(1) = *pairs.add(hi);
                *dst.add(2) = *pairs.add(hi + 1);
                *dst.add(3) = *pairs.add(lo);
                *dst.add(4) = *pairs.add(lo + 1);
                5
            } else if value >= 1_000 {
                let hi: usize = ((value / 100) as usize) * 2;
                let lo: usize = ((value % 100) as usize) * 2;
                *dst = *pairs.add(hi);
                *dst.add(1) = *pairs.add(hi + 1);
                *dst.add(2) = *pairs.add(lo);
                *dst.add(3) = *pairs.add(lo + 1);
                4
            } else if value >= 100 {
                let h: u16 = value / 100;
                let lo: usize = ((value - h * 100) as usize) * 2;
                *dst = b'0' + (h as u8);
                *dst.add(1) = *pairs.add(lo);
                *dst.add(2) = *pairs.add(lo + 1);
                3
            } else if value >= 10 {
                let idx: usize = (value as usize) * 2;
                *dst = *pairs.add(idx);
                *dst.add(1) = *pairs.add(idx + 1);
                2
            } else {
                *dst = b'0' + (value as u8);
                1
            }
        }
    }

    /// Formats a `u8` in base-10 ASCII directly into `dst` via a two-digit lookup table.
    ///
    /// # Arguments
    ///
    /// - `u8` - Unsigned 8-bit octet (`0..=255`).
    /// - `*mut u8` - Destination pointer with at least 3 writable bytes.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of ASCII digit bytes written (`1..=3`).
    #[inline(always)]
    unsafe fn write_u8_ascii(value: u8, dst: *mut u8) -> usize {
        let pairs: *const u8 = DIGIT_PAIRS.as_ptr();
        unsafe {
            if value >= 100 {
                let h: u8 = value / 100;
                let rem: usize = ((value - h * 100) as usize) * 2;
                *dst = b'0' + h;
                *dst.add(1) = *pairs.add(rem);
                *dst.add(2) = *pairs.add(rem + 1);
                3
            } else if value >= 10 {
                let idx: usize = (value as usize) * 2;
                *dst = *pairs.add(idx);
                *dst.add(1) = *pairs.add(idx + 1);
                2
            } else {
                *dst = b'0' + value;
                1
            }
        }
    }

    /// Formats a 16-bit IPv6 hextet in lowercase hexadecimal without leading zeros directly into `dst`.
    ///
    /// # Arguments
    ///
    /// - `u16` - 16-bit IPv6 segment value.
    /// - `*mut u8` - Destination pointer with at least 4 writable bytes.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of lowercase ASCII hex digits written (`1..=4`).
    #[inline(always)]
    unsafe fn write_u16_hex(value: u16, dst: *mut u8) -> usize {
        let hex: *const u8 = HEX_LOWER.as_ptr();
        unsafe {
            if value >= 0x1000 {
                *dst = *hex.add(((value >> 12) & 0xF) as usize);
                *dst.add(1) = *hex.add(((value >> 8) & 0xF) as usize);
                *dst.add(2) = *hex.add(((value >> 4) & 0xF) as usize);
                *dst.add(3) = *hex.add((value & 0xF) as usize);
                4
            } else if value >= 0x0100 {
                *dst = *hex.add(((value >> 8) & 0xF) as usize);
                *dst.add(1) = *hex.add(((value >> 4) & 0xF) as usize);
                *dst.add(2) = *hex.add((value & 0xF) as usize);
                3
            } else if value >= 0x0010 {
                *dst = *hex.add(((value >> 4) & 0xF) as usize);
                *dst.add(1) = *hex.add((value & 0xF) as usize);
                2
            } else {
                *dst = *hex.add((value & 0xF) as usize);
                1
            }
        }
    }

    /// Formats an RFC 5952 IPv6 socket address (`[ip]:port`) into an exact-sized `String` without `fmt::Display`.
    ///
    /// # Arguments
    ///
    /// - `Ipv6Addr` - IPv6 address to format.
    /// - `u16` - TCP port number.
    ///
    /// # Returns
    ///
    /// - `String` - Canonical `[ipv6]:port` string.
    #[inline]
    fn format_socket_addr_v6(ip: Ipv6Addr, port: u16) -> String {
        let segs: [u16; 8] = ip.segments();
        let mut stack: [MaybeUninit<u8>; 48] = [MaybeUninit::uninit(); 48];
        let base: *mut u8 = stack.as_mut_ptr().cast::<u8>();
        let zero_head: bool = ((segs[0] | segs[1]) | (segs[2] | segs[3])) == 0 && segs[4] == 0;
        let mut pos: usize = 1;
        unsafe {
            *base = b'[';
            if zero_head && segs[5] == 0xFFFF {
                let prefix: &[u8; 7] = b"::ffff:";
                copy_nonoverlapping(prefix.as_ptr(), base.add(pos), 7);
                pos += 7;
                pos += Self::write_u8_ascii((segs[6] >> 8) as u8, base.add(pos));
                *base.add(pos) = b'.';
                pos += 1;
                pos += Self::write_u8_ascii((segs[6] & 0xFF) as u8, base.add(pos));
                *base.add(pos) = b'.';
                pos += 1;
                pos += Self::write_u8_ascii((segs[7] >> 8) as u8, base.add(pos));
                *base.add(pos) = b'.';
                pos += 1;
                pos += Self::write_u8_ascii((segs[7] & 0xFF) as u8, base.add(pos));
            } else {
                let mut best_start: usize = 0;
                let mut best_len: usize = 0;
                let mut cur_start: usize = 0;
                let mut cur_len: usize = 0;
                let mut idx: usize = 0;
                while idx < 8 {
                    if segs[idx] == 0 {
                        if cur_len == 0 {
                            cur_start = idx;
                        }
                        cur_len += 1;
                        if cur_len > best_len {
                            best_start = cur_start;
                            best_len = cur_len;
                        }
                    } else {
                        cur_len = 0;
                    }
                    idx += 1;
                }
                if best_len < 2 {
                    best_len = 0;
                }
                let mut i: usize = 0;
                while i < 8 {
                    if best_len > 0 && i == best_start {
                        *base.add(pos) = COLON_BYTE;
                        *base.add(pos + 1) = COLON_BYTE;
                        pos += 2;
                        i += best_len;
                        continue;
                    }
                    if i > 0 && !(best_len > 0 && i == best_start + best_len) {
                        *base.add(pos) = COLON_BYTE;
                        pos += 1;
                    }
                    pos += Self::write_u16_hex(segs[i], base.add(pos));
                    i += 1;
                }
            }
            *base.add(pos) = b']';
            *base.add(pos + 1) = COLON_BYTE;
            pos += 2;
            pos += Self::write_u16_ascii(port, base.add(pos));
            let mut out: Vec<u8> = Vec::with_capacity(pos);
            copy_nonoverlapping(base, out.as_mut_ptr(), pos);
            out.set_len(pos);
            String::from_utf8_unchecked(out)
        }
    }

    /// Formats a [`SocketAddr`] to an owned `String`, bypassing `fmt::Display` for IPv4 and unscoped IPv6 addresses.
    ///
    /// # Arguments
    ///
    /// - `SocketAddr` - Socket address to format.
    ///
    /// # Returns
    ///
    /// - `String` - Formatted `host:port` string.
    #[inline]
    fn format_socket_addr(addr: SocketAddr) -> String {
        match addr {
            SocketAddr::V4(v4) => {
                let octs: [u8; 4] = v4.ip().octets();
                let mut out: Vec<u8> = Vec::with_capacity(21);
                let dst: *mut u8 = out.as_mut_ptr();
                unsafe {
                    let mut pos: usize = Self::write_u8_ascii(octs[0], dst);
                    *dst.add(pos) = b'.';
                    pos += 1;
                    pos += Self::write_u8_ascii(octs[1], dst.add(pos));
                    *dst.add(pos) = b'.';
                    pos += 1;
                    pos += Self::write_u8_ascii(octs[2], dst.add(pos));
                    *dst.add(pos) = b'.';
                    pos += 1;
                    pos += Self::write_u8_ascii(octs[3], dst.add(pos));
                    *dst.add(pos) = COLON_BYTE;
                    pos += 1;
                    pos += Self::write_u16_ascii(v4.port(), dst.add(pos));
                    out.set_len(pos);
                    String::from_utf8_unchecked(out)
                }
            }
            SocketAddr::V6(v6) if v6.scope_id() == 0 => {
                Self::format_socket_addr_v6(*v6.ip(), v6.port())
            }
            SocketAddr::V6(_) => addr.to_string(),
        }
    }

    /// Gets the socket address as a string.
    ///
    /// # Returns
    ///
    /// - `Option<String>` - The socket address as a string if available.
    pub async fn try_get_socket_addr_string(&self) -> Option<String> {
        self.try_get_socket_addr()
            .await
            .map(Self::format_socket_addr)
    }

    /// Gets the socket address as a string.
    ///
    /// # Returns
    ///
    /// - `String` - The socket address as a string.
    ///
    /// # Panics
    ///
    /// Panics if the socket address is not available.
    pub async fn get_socket_addr_string(&self) -> String {
        Self::format_socket_addr(self.get_socket_addr().await)
    }

    /// Attempts to get the socket host (IP address).
    ///
    /// # Returns
    ///
    /// - `Option<IpAddr>` - The socket host if available.
    pub async fn try_get_socket_host(&self) -> Option<IpAddr> {
        self.try_get_socket_addr()
            .await
            .map(|addr: SocketAddr| addr.ip())
    }

    /// Gets the socket host.
    ///
    /// # Returns
    ///
    /// - `IpAddr` - The socket host.
    ///
    /// # Panics
    ///
    /// Panics if the socket host is not available.
    pub async fn get_socket_host(&self) -> IpAddr {
        self.try_get_socket_host().await.unwrap()
    }

    /// Attempts to get the socket port.
    ///
    /// # Returns
    ///
    /// - `Option<u16>` - The socket port if available.
    pub async fn try_get_socket_port(&self) -> Option<u16> {
        self.try_get_socket_addr()
            .await
            .map(|addr: SocketAddr| addr.port())
    }

    /// Gets the socket port.
    ///
    /// # Returns
    ///
    /// - `u16` - The socket port.
    ///
    /// # Panics
    ///
    /// Panics if the socket port is not available.
    pub async fn get_socket_port(&self) -> u16 {
        self.try_get_socket_port().await.unwrap()
    }

    /// Sets a data value in the context's data map.
    ///
    /// # Arguments
    ///
    /// - `K` - The key for the data.
    /// - `V` - The value to set, which must be cloneable and thread-safe.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self for method chaining.
    pub async fn set_data<K, V>(&self, key: K, value: V) -> &Self
    where
        K: Into<String>,
        V: Any + Send + Sync + Clone,
    {
        self.write_sync()
            .attributes
            .insert(key.into(), Arc::new(value));
        self
    }

    /// Gets a data value from the context's data map.
    ///
    /// # Arguments
    ///
    /// - `K` - The key for the data.
    ///
    /// # Returns
    ///
    /// - `Option<V>` - The data value if found and successfully downcasted, otherwise `None`.
    pub async fn try_get_data<V, K>(&self, key: K) -> Option<V>
    where
        V: Any + Send + Sync + Clone,
        K: AsRef<str>,
    {
        self.read_sync()
            .attributes
            .get(key.as_ref())
            .and_then(|arc: &Arc<dyn Any + Send + Sync>| arc.downcast_ref::<V>())
            .cloned()
    }

    /// Gets a data value from the context's data map.
    ///
    /// # Arguments
    ///
    /// - `K` - The key for the data.
    ///
    /// # Returns
    ///
    /// - `V` - The data value.
    ///
    /// # Panics
    ///
    /// Panics if the data is not found or cannot be downcasted.
    pub async fn get_data_value<V, K>(&self, key: K) -> V
    where
        V: Any + Send + Sync + Clone,
        K: AsRef<str>,
    {
        self.try_get_data(key).await.unwrap()
    }

    /// Removes a data value from the context's data map.
    ///
    /// # Arguments
    ///
    /// - `K` - The key of the data to remove.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self for method chaining.
    pub async fn remove_data<K>(&self, key: K) -> &Self
    where
        K: AsRef<str>,
    {
        self.write_sync().attributes.remove(key.as_ref());
        self
    }

    /// Clears all data from the context's data map.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self for method chaining.
    pub async fn clear_data(&self) -> &Self {
        self.write_sync().attributes.clear();
        self
    }

    /// Attempts to send raw bytes through the stream without generic monomorphization duplication.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Byte slice to send.
    ///
    /// # Returns
    ///
    /// - `Result<(), ResponseError>` - Ok(()) on success, or an error on failure.
    async fn try_send_bytes(&self, bytes: &[u8]) -> Result<(), ResponseError> {
        let (stream, offset): (ArcRwLockStream, usize) = {
            let ctx: sync::RwLockReadGuard<'_, ContextData> = self.read_sync();
            if ctx.aborted || ctx.closed {
                return Err(ResponseError::Terminated);
            }
            let Some(s) = ctx.stream.as_ref() else {
                return Err(ResponseError::NotFoundStream);
            };
            if bytes.is_empty() {
                return Ok(());
            }
            match s.try_write_immediate(bytes) {
                Some(written) if written >= bytes.len() => return Ok(()),
                Some(written) => (s.clone(), written),
                None => (s.clone(), 0),
            }
        };
        stream.try_send_bytes(&bytes[offset..]).await
    }

    /// Attempts to send multiple disjoint byte slices through the stream via vectored I/O.
    ///
    /// Avoids cloning `ArcRwLockStream` when a stack-allocated `<= 16`-slice batch completes
    /// immediately via non-blocking `try_write_vectored`.
    ///
    /// # Arguments
    ///
    /// - `&[&[u8]]` - Ordered payload slices to send.
    ///
    /// # Returns
    ///
    /// - `Result<(), ResponseError>` - `Ok(())` on success, or an error on failure.
    #[inline(always)]
    pub async fn try_send_vectored(&self, bufs: &[&[u8]]) -> Result<(), ResponseError> {
        if bufs.len() <= VECTORED_STACK_CAP {
            let mut stack: [MaybeUninit<IoSlice<'_>>; VECTORED_STACK_CAP] =
                [const { MaybeUninit::uninit() }; VECTORED_STACK_CAP];
            let mut count: usize = 0;
            for &buf in bufs {
                if !buf.is_empty() {
                    stack[count].write(IoSlice::new(buf));
                    count += 1;
                }
            }
            let (stream, start_idx): (ArcRwLockStream, usize) = {
                let ctx: sync::RwLockReadGuard<'_, ContextData> = self.read_sync();
                if ctx.aborted || ctx.closed {
                    return Err(ResponseError::Terminated);
                }
                let Some(s) = ctx.stream.as_ref() else {
                    return Err(ResponseError::NotFoundStream);
                };
                if count == 0 {
                    return Ok(());
                }
                let slices: &mut [IoSlice<'_>] = unsafe {
                    slice::from_raw_parts_mut(stack.as_mut_ptr().cast::<IoSlice<'_>>(), count)
                };
                let mut idx: usize = 0;
                if let Some(written) = s.try_write_vectored_immediate(slices) {
                    ArcRwLockStream::advance_io_slices(slices, &mut idx, written);
                    if idx >= count {
                        return Ok(());
                    }
                }
                (s.clone(), idx)
            };
            let slices: &mut [IoSlice<'_>] = unsafe {
                slice::from_raw_parts_mut(stack.as_mut_ptr().cast::<IoSlice<'_>>(), count)
            };
            return stream.send_io_slices_from(slices, start_idx).await;
        }
        let stream: ArcRwLockStream = {
            let ctx: sync::RwLockReadGuard<'_, ContextData> = self.read_sync();
            if ctx.aborted || ctx.closed {
                return Err(ResponseError::Terminated);
            }
            match ctx.stream.as_ref() {
                Some(s) => s.clone(),
                None => return Err(ResponseError::NotFoundStream),
            }
        };
        stream.try_send_vectored(bufs).await
    }

    /// Attempts to send data through the stream.
    ///
    /// # Arguments
    ///
    /// - `D` - Data that can be converted to a byte slice.
    ///
    /// # Returns
    ///
    /// - `Result<(), ResponseError>` - Ok(()) on success, or an error on failure.
    #[inline(always)]
    pub async fn try_send<D>(&self, data: D) -> Result<(), ResponseError>
    where
        D: AsRef<[u8]>,
    {
        self.try_send_bytes(data.as_ref()).await
    }

    /// Sends data through the stream.
    ///
    /// # Arguments
    ///
    /// - `D` - Data that can be converted to a byte slice.
    ///
    /// # Panics
    ///
    /// Panics if the send operation fails.
    pub async fn send<D>(&self, data: D)
    where
        D: AsRef<[u8]>,
    {
        self.try_send(data).await.unwrap();
    }

    /// Attempts to flush the stream.
    ///
    /// # Returns
    ///
    /// - `Result<(), ResponseError>` - Ok(()) on success, or an error on failure.
    pub async fn try_flush(&self) -> Result<(), ResponseError> {
        let stream: ArcRwLockStream = {
            let ctx: sync::RwLockReadGuard<'_, ContextData> = self.read_sync();
            if ctx.aborted || ctx.closed {
                return Err(ResponseError::Terminated);
            }
            match ctx.stream.as_ref() {
                Some(s) => {
                    if s.try_flush_immediate() {
                        return Ok(());
                    }
                    s.clone()
                }
                None => return Err(ResponseError::NotFoundStream),
            }
        };
        stream.try_flush().await
    }

    /// Flushes the stream.
    ///
    /// # Panics
    ///
    /// Panics if the flush operation fails.
    pub async fn flush(&self) {
        self.try_flush().await.unwrap();
    }

    /// Attempts to shut down the stream.
    ///
    /// # Returns
    ///
    /// - `Result<(), ResponseError>` - Ok(()) on success, or an error on failure.
    pub async fn try_shutdown(&self) -> Result<(), ResponseError> {
        let stream: ArcRwLockStream = {
            let ctx: sync::RwLockReadGuard<'_, ContextData> = self.read_sync();
            let Some(ref s) = ctx.stream else {
                return Err(ResponseError::NotFoundStream);
            };
            s.clone()
        };
        let result: Result<(), ResponseError> = stream.try_shutdown().await;
        self.close().await;
        result
    }

    /// Shuts down the stream.
    ///
    /// # Panics
    ///
    /// Panics if the shutdown operation fails.
    pub async fn shutdown(&self) {
        self.try_shutdown().await.unwrap();
    }
}
