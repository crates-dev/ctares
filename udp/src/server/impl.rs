use super::*;

/// Provides a default implementation for ServerData.
impl Default for ServerData {
    /// Creates a new ServerData instance with default values.
    ///
    /// # Returns
    ///
    /// - `Self` - A new instance with default configuration.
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
            Arc::new(sync::RwLock::new(ServerData::default())),
            Arc::new(AtomicU64::new(0)),
        )
    }
}

/// Implements the `PartialEq` trait for `ServerData`.
///
/// This allows for comparing two `ServerData` instances for equality.
impl PartialEq for ServerData {
    /// Checks if two `ServerData` instances are equal.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The other `ServerData` instance to compare against.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if the instances are equal, `false` otherwise.
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        self.get_server_config() == other.get_server_config()
            && self.get_hook().len() == other.get_hook().len()
            && self.get_task_panic().len() == other.get_task_panic().len()
            && self.get_read_error().len() == other.get_read_error().len()
    }
}

/// Implements the `Eq` trait for `ServerData`.
///
/// This indicates that `ServerData` has a total equality relation.
impl Eq for ServerData {}

/// Implements the `PartialEq` trait for `Server`.
///
/// This allows for comparing two `Server` instances for equality.
impl PartialEq for Server {
    /// Checks if two `Server` instances are equal.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The other `Server` instance to compare against.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if the instances are equal, `false` otherwise.
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        if Arc::ptr_eq(&self.0, &other.0) {
            return true;
        }
        *self.read_sync() == *other.read_sync()
    }
}

/// Implements the `Eq` trait for `Server`.
///
/// This indicates that `Server` has a total equality relation.
impl Eq for Server {}

/// Represents the server, providing methods to configure and run it.
///
/// This struct wraps the `ServerData` configuration and handler logic,
/// offering a high-level API for setting up the UDP server.
impl Server {
    /// Creates a new Server instance with default settings.
    ///
    /// # Returns
    ///
    /// - `Self` - A new Server instance.
    #[inline(always)]
    pub async fn new() -> Self {
        Self::default()
    }

    /// Acquires a read lock on the inner server data.
    ///
    /// # Returns
    ///
    /// - `sync::RwLockReadGuard<'_, ServerData>` - The read guard for ServerData.
    #[inline(always)]
    fn read_sync(&self) -> sync::RwLockReadGuard<'_, ServerData> {
        self.0.read().unwrap_or_else(PoisonError::into_inner)
    }

    /// Acquires a write lock on the inner server data.
    ///
    /// # Returns
    ///
    /// - `sync::RwLockWriteGuard<'_, ServerData>` - The write guard for ServerData.
    #[inline(always)]
    fn write_sync(&self) -> sync::RwLockWriteGuard<'_, ServerData> {
        self.0.write().unwrap_or_else(PoisonError::into_inner)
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
        *self.write_sync().get_mut_server_config() = config.get_data().await;
        self.1.fetch_add(1, Ordering::Release);
        self
    }

    /// Registers a hook using the `ServerHook` trait.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self for method chaining.
    pub async fn hook<H>(&self) -> &Self
    where
        H: ServerHook,
    {
        self.write_sync()
            .get_mut_hook()
            .push(HookFactory::server_hook_factory::<H>());
        self.1.fetch_add(1, Ordering::Release);
        self
    }

    /// Registers a task panic handler using the `ServerHook` trait.
    ///
    /// # Returns
    ///
    /// - `&Self` - Reference to self for method chaining.
    pub async fn task_panic<H>(&self) -> &Self
    where
        H: ServerHook,
    {
        self.write_sync()
            .get_mut_task_panic()
            .push(HookFactory::server_hook_factory::<H>());
        self.1.fetch_add(1, Ordering::Release);
        self
    }

    /// Captures the current request hook list into an immutable `Arc` snapshot.
    ///
    /// # Returns
    ///
    /// - `(u64, Arc<Vec<ServerHookHandler>>)` - Epoch version and shared hook list snapshot.
    #[inline(always)]
    fn capture_hook_snapshot(&self) -> (u64, Arc<Vec<ServerHookHandler>>) {
        let version: u64 = self.1.load(Ordering::Acquire);
        let hooks: Vec<ServerHookHandler> = self.read_sync().get_hook().clone();
        (version, Arc::new(hooks))
    }

    /// Creates and binds a UDP socket based on the server's configuration.
    ///
    /// # Returns
    ///
    /// - `Result<UdpSocket, ServerError>` - A `Result` containing the bound `UdpSocket` on success,
    ///   or a `ServerError` on failure.
    async fn create_udp_socket(&self) -> Result<UdpSocket, ServerError> {
        let config: ServerConfigData = self.read_sync().get_server_config().clone();
        let host: &String = config.get_host();
        let port: u16 = config.get_port();
        let socket: UdpSocket = if let Ok(ip) = host.parse::<IpAddr>() {
            UdpSocket::bind(SocketAddr::new(ip, port))
                .await
                .map_err(|error: io::Error| ServerError::UdpBind(error.to_string()))?
        } else {
            let addr: String = format!("{host}:{port}");
            UdpSocket::bind(&addr)
                .await
                .map_err(|error: io::Error| ServerError::UdpBind(error.to_string()))?
        };
        if let Some(ttl) = config.get_ttl() {
            let _: io::Result<()> = socket.set_ttl(ttl);
        }
        Ok(socket)
    }

    /// Executes the request hook pipeline using owned packet data and a lock-free hook snapshot.
    ///
    /// # Arguments
    ///
    /// - `ArcRwLockUdpSocket` - The server UDP socket wrapper.
    /// - `Vec<u8>` - Owned incoming packet bytes.
    /// - `SocketAddr` - The client's socket address.
    /// - `Arc<Vec<ServerHookHandler>>` - Shared snapshot of request hooks.
    async fn handle_request_with_hooks(
        socket: ArcRwLockUdpSocket,
        data: Vec<u8>,
        client_addr: SocketAddr,
        hooks: Arc<Vec<ServerHookHandler>>,
    ) {
        let ctx: Context = Context::from_owned(socket, data, client_addr);
        let hook_count: usize = hooks.len();
        for (idx, hook) in hooks.iter().enumerate() {
            hook(&ctx).await;
            if idx + 1 < hook_count && ctx.get_aborted().await {
                return;
            }
        }
    }

    /// Starts the server, binds to the configured address, and begins listening for requests.
    ///
    /// This is the main entry point to launch the server. It will create a UDP socket,
    /// bind to the configured address, and then enter the request acceptance loop.
    ///
    /// # Returns
    ///
    /// Returns a `Result` containing a `ServerControlHook` on success.
    /// Returns an error if the server fails to start.
    pub async fn run(&self) -> Result<ServerControlHook, ServerError> {
        let socket: UdpSocket = self.create_udp_socket().await?;
        let socket: ArcRwLockUdpSocket = ArcRwLockUdpSocket::from_socket(socket);
        let server: Server = self.clone();
        let (wait_sender, wait_receiver) = channel(());
        let (shutdown_sender, mut shutdown_receiver) = channel(());
        let shutdown_flag: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
        let loop_shutdown_flag: Arc<AtomicBool> = Arc::clone(&shutdown_flag);
        let buffer_size: usize = self
            .read_sync()
            .get_server_config()
            .get_buffer_size()
            .min(UDP_MAX_DATAGRAM_BYTES);
        let (mut cached_version, mut hooks): (u64, Arc<Vec<ServerHookHandler>>) =
            self.capture_hook_snapshot();
        let _: JoinHandle<()> = spawn(async move {
            let mut buf: Vec<u8> = vec![0u8; buffer_size];
            let mut cached_ctx: Option<Context> = None;
            let mut shutdown_fut: Pin<Box<dyn Future<Output = ()> + Send>> = Box::pin(async move {
                let _: Result<(), RecvError> = shutdown_receiver.changed().await;
            });
            loop {
                if loop_shutdown_flag.load(Ordering::Relaxed) {
                    break;
                }
                let raw_sock: &UdpSocket = socket.as_socket();
                let recv_res: io::Result<(usize, SocketAddr)> =
                    match raw_sock.try_recv_from(&mut buf) {
                        Ok(res) => Ok(res),
                        Err(_) => {
                            tokio::select! {
                                biased;
                                res = raw_sock.recv_from(&mut buf) => res,
                                _ = &mut shutdown_fut => break,
                            }
                        }
                    };
                match recv_res {
                    Ok((data_len, client_addr)) => {
                        let current_version: u64 = server.1.load(Ordering::Acquire);
                        if current_version != cached_version {
                            let refreshed: (u64, Arc<Vec<ServerHookHandler>>) =
                                server.capture_hook_snapshot();
                            cached_version = refreshed.0;
                            hooks = refreshed.1;
                        }
                        if hooks.is_empty() {
                            continue;
                        }
                        if hooks.len() == 1 {
                            let ctx: Context = if let Some(mut prev) = cached_ctx.take()
                                && prev.reset_if_unique(&buf[..data_len], client_addr)
                            {
                                prev
                            } else {
                                Context::from_owned(
                                    socket.clone(),
                                    buf[..data_len].to_vec(),
                                    client_addr,
                                )
                            };
                            let mut fut: SendableAsyncTask<()> = hooks[0](&ctx);
                            let mut poll_cx: task::Context<'_> =
                                task::Context::from_waker(Waker::noop());
                            if fut.as_mut().poll(&mut poll_cx).is_pending() {
                                drop(ctx);
                                spawn(fut);
                            } else {
                                drop(fut);
                                cached_ctx = Some(ctx);
                            }
                            continue;
                        }
                        let data: Vec<u8> = buf[..data_len].to_vec();
                        let task_socket: ArcRwLockUdpSocket = socket.clone();
                        let task_hooks: Arc<Vec<ServerHookHandler>> = Arc::clone(&hooks);
                        spawn(async move {
                            Self::handle_request_with_hooks(
                                task_socket,
                                data,
                                client_addr,
                                task_hooks,
                            )
                            .await;
                        });
                    }
                    Err(e) => {
                        eprintln!("UDP receive error: {e}");
                    }
                }
            }
            let _: Result<(), SendError<()>> = wait_sender.send(());
        });
        let wait_hook: SharedAsyncTaskFactory<()> = Arc::new(move || {
            let mut wait_receiver_clone: Receiver<()> = wait_receiver.clone();
            Box::pin(async move {
                let _: Result<(), RecvError> = wait_receiver_clone.changed().await;
            })
        });
        let shutdown_hook: SharedAsyncTaskFactory<()> = Arc::new(move || {
            let shutdown_sender_clone: Sender<()> = shutdown_sender.clone();
            let shutdown_flag_clone: Arc<AtomicBool> = Arc::clone(&shutdown_flag);
            Box::pin(async move {
                shutdown_flag_clone.store(true, Ordering::Release);
                let _: Result<(), SendError<()>> = shutdown_sender_clone.send(());
            })
        });
        Ok(ServerControlHook {
            wait_hook,
            shutdown_hook,
        })
    }
}
