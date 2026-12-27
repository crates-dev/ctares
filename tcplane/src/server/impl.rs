use super::*;

/// Construction helper for `CatchUnwindFuture`.
impl<F> CatchUnwindFuture<F> {
    /// Wraps a future so polls and drops are guarded by `catch_unwind`.
    ///
    /// # Arguments
    ///
    /// - `F` - The future to wrap.
    ///
    /// # Returns
    ///
    /// - `Self` - The wrapped panic-catching future.
    #[inline(always)]
    pub(super) fn new(future: F) -> Self {
        Self(ManuallyDrop::new(future), false)
    }
}

/// Future implementation polling the inner future inside a panic boundary.
impl<F> Future for CatchUnwindFuture<F>
where
    F: Future,
{
    type Output = Result<F::Output, Box<dyn Any + Send>>;

    /// Polls the inner future while catching any unwinding panic.
    ///
    /// # Arguments
    ///
    /// - `Pin<&mut Self>` - Pinned mutable reference to this wrapper.
    /// - `&mut task::Context<'_>` - Asynchronous task context.
    ///
    /// # Returns
    ///
    /// - `Poll<Self::Output>` - Pending, Ready(Ok(output)), or Ready(Err(panic_payload)).
    #[inline(always)]
    fn poll(self: Pin<&mut Self>, cx: &mut task::Context<'_>) -> Poll<Self::Output> {
        let this: &mut Self = unsafe { self.get_unchecked_mut() };
        let res: Result<Poll<F::Output>, Box<dyn Any + Send>> =
            catch_unwind(AssertUnwindSafe(|| {
                let inner: Pin<&mut F> = unsafe { Pin::new_unchecked(&mut *this.0) };
                let polled: Poll<F::Output> = inner.poll(cx);
                if polled.is_ready() {
                    this.1 = true;
                    unsafe {
                        ManuallyDrop::drop(&mut this.0);
                    }
                }
                polled
            }));
        match res {
            Ok(Poll::Pending) => Poll::Pending,
            Ok(Poll::Ready(output)) => Poll::Ready(Ok(output)),
            Err(payload) => Poll::Ready(Err(payload)),
        }
    }
}

/// Ensures cancelled futures are dropped in place without propagating drop panics.
impl<F> Drop for CatchUnwindFuture<F> {
    /// Drops the inner future if it was not already dropped upon completion.
    fn drop(&mut self) {
        if !self.1 {
            self.1 = true;
            let _: Result<(), Box<dyn Any + Send>> = catch_unwind(AssertUnwindSafe(|| unsafe {
                ManuallyDrop::drop(&mut self.0);
            }));
        }
    }
}

/// Provides a default implementation for ServerData.
impl Default for ServerData {
    /// Creates a new ServerData instance with empty collections.
    ///
    /// # Returns
    ///
    /// - `Self` - A new instance with default values.
    #[inline(always)]
    fn default() -> Self {
        Self {
            server_config: ServerConfigData::default(),
            hook: vec![],
            task_panic: vec![],
            read_error: vec![],
        }
    }
}

/// Provides a default implementation for ServerControlHook.
impl Default for ServerControlHook {
    /// Creates no-op wait and shutdown hooks.
    ///
    /// # Returns
    ///
    /// - `Self` - A new instance with inert control hooks.
    #[inline(always)]
    fn default() -> Self {
        Self {
            wait_hook: Arc::new(|| Box::pin(async {})),
            shutdown_hook: Arc::new(|| Box::pin(async {})),
        }
    }
}

/// Provides a default implementation for Server.
impl Default for Server {
    /// Creates a new Server instance with default settings.
    ///
    /// # Returns
    ///
    /// - `Self` - A new Server instance.
    #[inline(always)]
    fn default() -> Self {
        Self(
            Arc::new(RwLock::new(ServerData::default())),
            Arc::new(AtomicU64::new(0)),
        )
    }
}

/// Implementation of methods for the Server structure.
impl Server {
    /// Creates a new Server instance with default settings.
    ///
    /// # Returns
    ///
    /// - `Self` - A new Server instance.
    #[inline(always)]
    pub fn new() -> Self {
        Self::default()
    }

    /// Acquires a read lock on the inner server data.
    ///
    /// # Returns
    ///
    /// - `RwLockReadGuard<'_, ServerData>` - The read guard.
    #[inline(always)]
    pub async fn read(&self) -> RwLockReadGuard<'_, ServerData> {
        self.0.read().await
    }

    /// Acquires a write lock on the inner server data.
    ///
    /// # Returns
    ///
    /// - `RwLockWriteGuard<'_, ServerData>` - The write guard.
    #[inline(always)]
    pub(crate) async fn write(&self) -> RwLockWriteGuard<'_, ServerData> {
        self.0.write().await
    }

    /// Sets the server configuration.
    ///
    /// # Arguments
    ///
    /// - `ServerConfig` - The server configuration.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self for method chaining.
    pub async fn server_config(&self, config: ServerConfig) -> &Self {
        *self.write().await.get_mut_server_config() = config.get_data_sync();
        self.1.fetch_add(1, Ordering::Release);
        self
    }

    /// Constructs a bind address string from host and port.
    ///
    /// # Arguments
    ///
    /// - `H` - Type that can be referenced as a string slice.
    /// - `u16` - The port number.
    ///
    /// # Returns
    ///
    /// - `String` - The formatted bind address.
    #[inline(always)]
    pub fn get_bind_addr<H>(host: H, port: u16) -> String
    where
        H: AsRef<str>,
    {
        let host_bytes: &[u8] = host.as_ref().as_bytes();
        let host_len: usize = host_bytes.len();
        let mut out: Vec<u8> = Vec::with_capacity(host_len + 6);
        let dst: *mut u8 = out.as_mut_ptr();
        unsafe {
            copy_nonoverlapping(host_bytes.as_ptr(), dst, host_len);
            *dst.add(host_len) = COLON_BYTE;
            let digits: usize = Context::write_u16_ascii(port, dst.add(host_len + 1));
            out.set_len(host_len + 1 + digits);
            String::from_utf8_unchecked(out)
        }
    }

    /// Adds a typed hook to the server's hook list.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self for method chaining.
    pub async fn hook<H>(&self) -> &Self
    where
        H: ServerHook,
    {
        self.write()
            .await
            .get_mut_hook()
            .push(HandlerFactory::server_hook_factory::<H>());
        self.1.fetch_add(1, Ordering::Release);
        self
    }

    /// Adds a panic handler to the server's task panic handler list.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self for method chaining.
    pub async fn task_panic<H>(&self) -> &Self
    where
        H: ServerHook,
    {
        self.write()
            .await
            .get_mut_task_panic()
            .push(HandlerFactory::server_hook_factory::<H>());
        self.1.fetch_add(1, Ordering::Release);
        self
    }

    /// Adds an error handler to the server's error handler list.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self for method chaining.
    pub async fn read_error<H>(&self) -> &Self
    where
        H: ServerHook,
    {
        self.write()
            .await
            .get_mut_read_error()
            .push(HandlerFactory::server_hook_factory::<H>());
        self.1.fetch_add(1, Ordering::Release);
        self
    }

    /// Captures the current hooks and read buffer limit into a shared immutable snapshot.
    ///
    /// # Returns
    ///
    /// - `(u64, Arc<ServerRuntimeSnapshot>)` - Snapshot epoch version and shared runtime state.
    async fn capture_runtime_snapshot(&self) -> (u64, Arc<ServerRuntimeSnapshot>) {
        let version: u64 = self.1.load(Ordering::Acquire);
        let guard: RwLockReadGuard<'_, ServerData> = self.read().await;
        let snapshot: ServerRuntimeSnapshot = ServerRuntimeSnapshot(
            guard.get_hook().clone(),
            guard.get_task_panic().clone(),
            guard.get_server_config().buffer_size,
            guard.get_read_error().clone(),
        );
        (version, Arc::new(snapshot))
    }

    /// Creates a TCP listener bound to the configured address.
    ///
    /// # Returns
    ///
    /// - `Result<TcpListener, ServerError>` - The listener on success, or an error on failure.
    async fn create_tcp_listener(&self) -> Result<TcpListener, ServerError> {
        let config: ServerConfigData = self.read().await.get_server_config().clone();
        let host: String = config.host;
        let port: u16 = config.port;
        if let Ok(ip) = host.parse::<IpAddr>() {
            return TcpListener::bind(SocketAddr::new(ip, port))
                .await
                .map_err(|error: io::Error| ServerError::TcpBind(error.to_string()));
        }
        let addr: String = Self::get_bind_addr(&host, port);
        TcpListener::bind(&addr)
            .await
            .map_err(|error: io::Error| ServerError::TcpBind(error.to_string()))
    }

    /// Runs the snapshotted hook pipeline for an accepted connection and completed request payload.
    ///
    /// # Arguments
    ///
    /// - `TcpStream` - The accepted TCP stream.
    /// - `SocketAddr` - The accepted peer socket address.
    /// - `Vec<u8>` - Complete incoming request payload.
    /// - `Arc<ServerRuntimeSnapshot>` - Shared snapshot of hooks and panic handlers.
    async fn run_connection_hooks(
        stream: TcpStream,
        peer_addr: SocketAddr,
        request: Vec<u8>,
        snapshot: Arc<ServerRuntimeSnapshot>,
    ) {
        let conn_stream: ArcRwLockStream =
            ArcRwLockStream::from_stream_with_addr(stream, peer_addr);
        let ctx: Context = Self::create_context(conn_stream, request);
        let hooks: &[ServerHookHandler] = &snapshot.0;
        let panic_handlers: &[ServerHookHandler] = &snapshot.1;
        if hooks.len() == 1 && panic_handlers.is_empty() {
            let fut: ServerControlFuture = hooks[0](ctx);
            let _: Result<(), Box<dyn Any + Send>> = CatchUnwindFuture::new(fut).await;
            return;
        }
        for h in hooks.iter() {
            let fut: ServerControlFuture = h(ctx.clone());
            if CatchUnwindFuture::new(fut).await.is_err() {
                for panic_handler in panic_handlers.iter() {
                    panic_handler(ctx.clone()).await;
                }
                break;
            }
        }
    }

    /// Handles an incoming connection by processing it through the hook chain.
    ///
    /// # Arguments
    ///
    /// - `TcpStream` - The accepted TCP stream.
    /// - `SocketAddr` - The accepted peer socket address.
    /// - `Arc<ServerRuntimeSnapshot>` - Shared snapshot of hooks, panic handlers, and buffer limit.
    async fn handle_connection(
        mut stream: TcpStream,
        peer_addr: SocketAddr,
        snapshot: Arc<ServerRuntimeSnapshot>,
    ) {
        let request: Vec<u8> = match Self::read_raw_stream(&mut stream, snapshot.2).await {
            Ok(data) => data,
            Err(e) => {
                Self::run_read_error_handlers(&snapshot.3, e.to_string()).await;
                return;
            }
        };
        Self::run_connection_hooks(stream, peer_addr, request, snapshot).await;
    }

    /// Reads the initial chunk asynchronously after a non-blocking read returned `WouldBlock`.
    ///
    /// # Arguments
    ///
    /// - `&mut TcpStream` - The raw TCP stream to read from.
    /// - `usize` - Configured read buffer size.
    /// - `usize` - Maximum byte count for the first read.
    ///
    /// # Returns
    ///
    /// - `Result<Vec<u8>, ServerError>` - Complete request payload or read error.
    async fn read_after_wouldblock(
        stream: &mut TcpStream,
        buffer_size: usize,
        first_cap: usize,
    ) -> Result<Vec<u8>, ServerError> {
        let mut buffer: Vec<u8> = Vec::with_capacity(first_cap);
        let n: usize = stream
            .read_buf(&mut buffer)
            .await
            .map_err(|err: io::Error| ServerError::TcpRead(err.to_string()))?;
        if n == 0 {
            return Ok(buffer);
        }
        if buffer.ends_with(SPLIT_REQUEST_BYTES) {
            let end_pos: usize = buffer.len().saturating_sub(SPLIT_REQUEST_BYTES.len());
            buffer.truncate(end_pos);
            return Ok(buffer);
        }
        if n < first_cap {
            return Ok(buffer);
        }
        Self::finish_reading_stream(stream, buffer, buffer_size).await
    }

    /// Handles an incoming connection whose first chunk filled `DEFAULT_BUFFER_SIZE` without terminator.
    ///
    /// # Arguments
    ///
    /// - `TcpStream` - The accepted TCP stream.
    /// - `SocketAddr` - The accepted peer socket address.
    /// - `Vec<u8>` - Initial request bytes already read from the stream.
    /// - `Arc<ServerRuntimeSnapshot>` - Shared snapshot of hooks, panic handlers, and buffer limit.
    async fn handle_connection_from_initial(
        mut stream: TcpStream,
        peer_addr: SocketAddr,
        initial: Vec<u8>,
        snapshot: Arc<ServerRuntimeSnapshot>,
    ) {
        let request: Vec<u8> =
            match Self::finish_reading_stream(&mut stream, initial, snapshot.2).await {
                Ok(data) => data,
                Err(e) => {
                    Self::run_read_error_handlers(&snapshot.3, e.to_string()).await;
                    return;
                }
            };
        Self::run_connection_hooks(stream, peer_addr, request, snapshot).await;
    }

    /// Synchronously attempts the initial non-blocking read into a caller-supplied scratch slice.
    ///
    /// # Arguments
    ///
    /// - `&TcpStream` - Ready TCP stream.
    /// - `&mut [u8]` - Reusable scratch buffer of at least `first_cap` bytes.
    /// - `usize` - Maximum byte count for the first read.
    ///
    /// # Returns
    ///
    /// - `io::Result<(usize, bool)>` - Payload byte length in `scratch` and whether the request is complete.
    #[inline]
    fn try_read_initial_chunk_into(
        stream: &TcpStream,
        scratch: &mut [u8],
        first_cap: usize,
    ) -> io::Result<(usize, bool)> {
        let n: usize = stream.try_read(&mut scratch[..first_cap])?;
        let filled: &[u8] = &scratch[..n];
        if filled.ends_with(SPLIT_REQUEST_BYTES) {
            let end_pos: usize = n.saturating_sub(SPLIT_REQUEST_BYTES.len());
            return Ok((end_pos, true));
        }
        Ok((n, n < first_cap))
    }

    /// Synchronously attempts the initial non-blocking read into a TLS buffer that does not cross `.await`.
    ///
    /// # Arguments
    ///
    /// - `&TcpStream` - Ready TCP stream.
    /// - `usize` - Maximum byte count for the first read.
    ///
    /// # Returns
    ///
    /// - `io::Result<(Vec<u8>, bool)>` - Initial bytes and whether the request is complete (`true`) or needs further reads (`false`).
    #[inline]
    fn try_read_initial_chunk(stream: &TcpStream, first_cap: usize) -> io::Result<(Vec<u8>, bool)> {
        TCP_INITIAL_READ_BUF.with(|cell: &UnsafeCell<[u8; DEFAULT_BUFFER_SIZE]>| {
            let scratch: &mut [u8; DEFAULT_BUFFER_SIZE] = unsafe { &mut *cell.get() };
            let (len, done): (usize, bool) =
                Self::try_read_initial_chunk_into(stream, scratch, first_cap)?;
            Ok((scratch[..len].to_vec(), done))
        })
    }

    /// Reads remaining request chunks into `buffer` until `SPLIT_REQUEST_BYTES` or short read/EOF.
    ///
    /// # Arguments
    ///
    /// - `&mut TcpStream` - The raw TCP stream to read from.
    /// - `Vec<u8>` - Buffer holding the already-read initial bytes.
    /// - `usize` - Configured read buffer size.
    ///
    /// # Returns
    ///
    /// - `Result<Vec<u8>, ServerError>` - Complete request payload or read error.
    async fn finish_reading_stream(
        stream: &mut TcpStream,
        mut buffer: Vec<u8>,
        buffer_size: usize,
    ) -> Result<Vec<u8>, ServerError> {
        let growth_step: usize = buffer_size.min(TCP_MAX_READ_CHUNK);
        buffer.reserve(growth_step);
        loop {
            if buffer.capacity() == buffer.len() {
                buffer.reserve(growth_step);
            }
            let spare: usize = buffer.capacity() - buffer.len();
            match stream.read_buf(&mut buffer).await {
                Ok(0) => break,
                Ok(n) => {
                    if buffer.ends_with(SPLIT_REQUEST_BYTES) {
                        let end_pos: usize = buffer.len().saturating_sub(SPLIT_REQUEST_BYTES.len());
                        buffer.truncate(end_pos);
                        break;
                    }
                    if n < spare {
                        break;
                    }
                }
                Err(e) => {
                    return Err(ServerError::TcpRead(e.to_string()));
                }
            }
        }
        Ok(buffer)
    }

    /// Reads data directly from an owned `TcpStream`, attempting an immediate non-blocking read before awaiting readiness.
    ///
    /// # Arguments
    ///
    /// - `&mut TcpStream` - The raw TCP stream to read from.
    /// - `usize` - The buffer size for reading.
    ///
    /// # Returns
    ///
    /// - `Result<Vec<u8>, ServerError>` - The request data on success, or an error on failure.
    async fn read_raw_stream(
        stream: &mut TcpStream,
        buffer_size: usize,
    ) -> Result<Vec<u8>, ServerError> {
        if buffer_size == 0 {
            return Ok(Vec::new());
        }
        let first_cap: usize = buffer_size.min(DEFAULT_BUFFER_SIZE);
        let buffer: Vec<u8> = match Self::try_read_initial_chunk(stream, first_cap) {
            Ok((data, true)) => return Ok(data),
            Ok((data, false)) => data,
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                return Self::read_after_wouldblock(stream, buffer_size, first_cap).await;
            }
            Err(e) => return Err(ServerError::TcpRead(e.to_string())),
        };
        Self::finish_reading_stream(stream, buffer, buffer_size).await
    }

    /// Creates a context for processing a request.
    ///
    /// # Arguments
    ///
    /// - `ArcRwLockStream` - The stream for the connection.
    /// - `Vec<u8>` - The request data.
    ///
    /// # Returns
    ///
    /// - `Context` - The created context.
    #[inline(always)]
    fn create_context(stream: ArcRwLockStream, request: Vec<u8>) -> Context {
        let mut data: ContextData = ContextData::new();
        data.stream = Some(stream);
        data.request = request;
        Context::from(data)
    }

    /// Handles a read error by invoking the snapshotted error handlers without locking the server.
    ///
    /// # Arguments
    ///
    /// - `&[ServerHookHandler]` - Read error handlers captured in the runtime snapshot.
    /// - `String` - The error message.
    #[cold]
    async fn run_read_error_handlers(error_handlers: &[ServerHookHandler], error: String) {
        if error_handlers.is_empty() {
            return;
        }
        let ctx: Context = Context::new();
        ctx.set_data(CONTEXT_ERROR_KEY, error).await;
        for handler in error_handlers.iter() {
            handler(ctx.clone()).await;
        }
    }

    /// Starts the server and begins accepting connections.
    ///
    /// # Returns
    ///
    /// - `Result<ServerControlHook, ServerError>` - The control hook on success, or an error on failure.
    pub async fn run(&self) -> Result<ServerControlHook, ServerError> {
        let tcp_listener: TcpListener = self.create_tcp_listener().await?;
        let server: Server = self.clone();
        let (wait_sender, wait_receiver) = channel(());
        let (shutdown_sender, mut shutdown_receiver) = channel(());
        let shutdown_flag: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
        let loop_shutdown_flag: Arc<AtomicBool> = Arc::clone(&shutdown_flag);
        let (mut cached_version, mut snapshot): (u64, Arc<ServerRuntimeSnapshot>) =
            self.capture_runtime_snapshot().await;
        let _: JoinHandle<()> = spawn(async move {
            let mut read_buf: Vec<u8> = vec![0u8; DEFAULT_BUFFER_SIZE];
            let mut cached_ctx: Option<Context> = None;
            let mut pending_conn: Option<(TcpStream, SocketAddr)> = None;
            let mut shutdown_fut: Pin<Box<dyn Future<Output = ()> + Send>> = Box::pin(async move {
                let _: Result<(), RecvError> = shutdown_receiver.changed().await;
            });
            let _: io::Result<()> = async {
                loop {
                    if loop_shutdown_flag.load(Ordering::Relaxed) {
                        break;
                    }
                    let (stream, peer_addr): (TcpStream, SocketAddr) =
                        if let Some((p_stream, p_addr)) = pending_conn.take() {
                            tokio::select! {
                                biased;
                                _ = p_stream.readable() => (p_stream, p_addr),
                                result = tcp_listener.accept() => {
                                    let conn_snapshot: Arc<ServerRuntimeSnapshot> =
                                        Arc::clone(&snapshot);
                                    spawn(Self::handle_connection(p_stream, p_addr, conn_snapshot));
                                    let (next_stream, next_addr): (TcpStream, SocketAddr) = result?;
                                    let _: io::Result<()> = next_stream.set_nodelay(true);
                                    (next_stream, next_addr)
                                }
                                _ = &mut shutdown_fut => break,
                            }
                        } else {
                            tokio::select! {
                                biased;
                                result = tcp_listener.accept() => {
                                    let (next_stream, next_addr): (TcpStream, SocketAddr) = result?;
                                    let _: io::Result<()> = next_stream.set_nodelay(true);
                                    (next_stream, next_addr)
                                }
                                _ = &mut shutdown_fut => break,
                            }
                        };
                    let current_version: u64 = server.1.load(Ordering::Acquire);
                    if current_version != cached_version {
                        let refreshed: (u64, Arc<ServerRuntimeSnapshot>) =
                            server.capture_runtime_snapshot().await;
                        cached_version = refreshed.0;
                        snapshot = refreshed.1;
                    }
                    if snapshot.2 > 0 && snapshot.0.len() == 1 && snapshot.1.is_empty() {
                        let first_cap: usize = snapshot.2.min(DEFAULT_BUFFER_SIZE);
                        match Self::try_read_initial_chunk_into(&stream, &mut read_buf, first_cap) {
                            Ok((len, true)) => {
                                let conn_stream: ArcRwLockStream =
                                    ArcRwLockStream::from_stream_with_addr(stream, peer_addr);
                                let mut ctx: Context = match cached_ctx.take() {
                                    Some(mut prev) => {
                                        prev.rebind_connection(conn_stream, &read_buf[..len]);
                                        prev
                                    }
                                    None => {
                                        Self::create_context(conn_stream, read_buf[..len].to_vec())
                                    }
                                };
                                let fut: ServerControlFuture = snapshot.0[0](ctx.clone());
                                let mut unwind_fut: CatchUnwindFuture<ServerControlFuture> =
                                    CatchUnwindFuture::new(fut);
                                let mut poll_cx: task::Context<'_> =
                                    task::Context::from_waker(Waker::noop());
                                if Pin::new(&mut unwind_fut).poll(&mut poll_cx).is_pending() {
                                    drop(ctx);
                                    spawn(async move {
                                        let _: Result<(), Box<dyn Any + Send>> = unwind_fut.await;
                                    });
                                } else {
                                    drop(unwind_fut);
                                    if ctx.reset_for_reuse() {
                                        cached_ctx = Some(ctx);
                                    }
                                }
                                continue;
                            }
                            Ok((len, false)) => {
                                let initial: Vec<u8> = read_buf[..len].to_vec();
                                let conn_snapshot: Arc<ServerRuntimeSnapshot> =
                                    Arc::clone(&snapshot);
                                spawn(Self::handle_connection_from_initial(
                                    stream,
                                    peer_addr,
                                    initial,
                                    conn_snapshot,
                                ));
                                continue;
                            }
                            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                                pending_conn = Some((stream, peer_addr));
                                continue;
                            }
                            Err(e) => {
                                if !snapshot.3.is_empty() {
                                    let conn_snapshot: Arc<ServerRuntimeSnapshot> =
                                        Arc::clone(&snapshot);
                                    let err_msg: String = e.to_string();
                                    spawn(async move {
                                        Self::run_read_error_handlers(&conn_snapshot.3, err_msg)
                                            .await;
                                    });
                                }
                                continue;
                            }
                        }
                    }
                    let conn_snapshot: Arc<ServerRuntimeSnapshot> = Arc::clone(&snapshot);
                    spawn(Self::handle_connection(stream, peer_addr, conn_snapshot));
                }
                Ok(())
            }
            .await;
            let _: Result<(), SendError<()>> = wait_sender.send(());
        });
        let wait_hook: ServerControlHookFn = Arc::new(move || {
            let mut wait_receiver_clone: Receiver<()> = wait_receiver.clone();
            Box::pin(async move {
                let _: Result<(), RecvError> = wait_receiver_clone.changed().await;
            }) as ServerControlFuture
        });
        let shutdown_hook: ServerControlHookFn = Arc::new(move || {
            let shutdown_sender_clone: Sender<()> = shutdown_sender.clone();
            let shutdown_flag_clone: Arc<AtomicBool> = Arc::clone(&shutdown_flag);
            Box::pin(async move {
                shutdown_flag_clone.store(true, Ordering::Release);
                let _: Result<(), SendError<()>> = shutdown_sender_clone.send(());
            }) as ServerControlFuture
        });
        Ok(ServerControlHook {
            wait_hook,
            shutdown_hook,
        })
    }
}

/// Implementation of methods for the ServerControlHook structure.
impl ServerControlHook {
    /// Waits for the server to finish.
    pub async fn wait(&self) {
        (self.get_wait_hook())().await;
    }

    /// Initiates a graceful shutdown of the server.
    pub async fn shutdown(&self) {
        (self.get_shutdown_hook())().await;
    }
}

#[cfg(test)]
#[path = "../../tests/read_impl/mod.rs"]
mod tests;
