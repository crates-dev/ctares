use super::*;

#[cfg(unix)]
fn reset_tcp(stream: TcpStream) {
    unsafe extern "C" {
        fn setsockopt(
            socket: i32,
            level: i32,
            option_name: i32,
            option_value: *const c_void,
            option_len: u32,
        ) -> i32;
    }
    #[cfg(target_os = "macos")]
    let (level, opt): (i32, i32) = (0xffff, 0x0080);
    #[cfg(not(target_os = "macos"))]
    let (level, opt): (i32, i32) = (1, 13);
    let linger: LingerOpt = LingerOpt {
        l_onoff: 1,
        l_linger: 0,
    };
    let fd: i32 = stream.as_raw_fd();
    let _: i32 = unsafe {
        setsockopt(
            fd,
            level,
            opt,
            (&raw const linger).cast::<c_void>(),
            size_of::<LingerOpt>() as u32,
        )
    };
    drop(stream);
}

async fn pick_free_tcp_port() -> u16 {
    let probe: TcpListener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port: u16 = probe.local_addr().unwrap().port();
    drop(probe);
    port
}

async fn make_tcp_pair() -> (TcpStream, TcpStream) {
    let listener: TcpListener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr: SocketAddr = listener.local_addr().unwrap();
    let accept_task: JoinHandle<TcpStream> =
        tokio::spawn(async move { listener.accept().await.unwrap().0 });
    let client: TcpStream = TcpStream::connect(addr).await.unwrap();
    let server: TcpStream = accept_task.await.unwrap();
    (client, server)
}

#[tokio::test]
async fn test_config_errors_response_handler_and_utils() {
    let config: ServerConfig = ServerConfig::new();
    config.host("127.0.0.1").await;
    config.port(8080).await;
    config.buffer_size(4096).await;
    assert_eq!(config.get_host().await, "127.0.0.1");
    assert_eq!(config.get_port().await, 8080);
    assert_eq!(config.get_buffer_size().await, 4096);
    assert_eq!(Server::get_bind_addr("127.0.0.1", 8080), "127.0.0.1:8080");
    let server_errors: [ServerError; 5] = [
        ServerError::TcpBind("a".to_owned()),
        ServerError::TcpRead("b".to_owned()),
        ServerError::TcpWrite("c".to_owned()),
        ServerError::ConnectionClosed,
        ServerError::Unknown("d".to_owned()),
    ];
    for err in server_errors {
        assert!(!err.to_string().is_empty());
    }
    let response_errors: [ResponseError; 4] = [
        ResponseError::NotFoundStream,
        ResponseError::Terminated,
        ResponseError::WriteError("e".to_owned()),
        ResponseError::FlushError("f".to_owned()),
    ];
    for err in response_errors {
        assert!(!err.to_string().is_empty());
    }
    let mut resp: Response = Response::from(b"init".to_vec());
    assert_eq!(resp.get_data(), b"init");
    resp.get_mut_data().push(b'!');
    assert_eq!(resp.len(), 5);
    assert!(!resp.is_empty());
    resp.set_data("next");
    assert_eq!(resp.get_data(), b"next");
    resp.clear();
    assert!(resp.is_empty());
    let r_vec: Response = <Response as From<Vec<u8>>>::from(vec![1, 2]);
    let r_slice: Response = <Response as From<&[u8]>>::from(&[3, 4][..]);
    let r_string: Response = <Response as From<String>>::from("abc".to_owned());
    let r_str: Response = <Response as From<&str>>::from("xyz");
    assert_eq!(r_vec.len(), 2);
    assert_eq!(r_slice.len(), 2);
    assert_eq!(r_string.len(), 3);
    assert_eq!(r_str.len(), 3);
    let (client, server): (TcpStream, TcpStream) = make_tcp_pair().await;
    let arc_stream: ArcRwLockStream = ArcRwLockStream::from_stream(server);
    r_str.send(&arc_stream).await;
    r_str.flush(&arc_stream).await;
    r_str.close(&arc_stream).await;
    let mut client_mut: TcpStream = client;
    let mut out: Vec<u8> = Vec::new();
    let _: usize = client_mut.read_to_end(&mut out).await.unwrap();
    assert_eq!(out, b"xyz");
    let fn_handler: HandlerFunc = HandlerFactory::handler_fn(|ctx: Context| async move {
        let _: &Context = ctx.set_data("ran", true).await;
    });
    let fn_ctx: Context = Context::new();
    fn_handler(fn_ctx.clone()).await;
    assert!(fn_ctx.get_data_value::<bool, _>("ran").await);
    let default_factory: ServerHookHandler = HandlerFactory::server_hook_factory::<DefaultHook>();
    default_factory(fn_ctx).await;
    let default_ctrl: ServerControlHook = ServerControlHook::default();
    default_ctrl.wait().await;
    default_ctrl.shutdown().await;
    let mut all_zeros: Vec<u8> = vec![0u8; 20];
    assert!(ListUtils::remove_trailing_zeros(&mut all_zeros).is_empty());
    let mut mixed: Vec<u8> = vec![9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 0, 0, 0, 0, 0, 0, 0];
    assert_eq!(
        ListUtils::remove_trailing_zeros(&mut mixed),
        vec![9, 8, 7, 6, 5, 4, 3, 2, 1]
    );
    let mut short_mixed: Vec<u8> = vec![9, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    assert_eq!(
        ListUtils::remove_trailing_zeros(&mut short_mixed),
        vec![9, 8]
    );
    let mut empty_vec: Vec<u8> = Vec::new();
    assert!(ListUtils::remove_trailing_zeros(&mut empty_vec).is_empty());
    assert!(ThreadUtils::get_thread_count() >= 1);
}

#[tokio::test]
async fn test_context_and_stream_all_paths() {
    let ctx: Context = Context::new();
    assert!(!ctx.is_aborted().await);
    assert!(!ctx.is_closed().await);
    assert!(!ctx.is_terminated().await);
    assert!(ctx.try_get_stream().await.is_none());
    assert!(ctx.try_get_socket_addr().await.is_none());
    assert!(ctx.try_get_socket_addr_string().await.is_none());
    assert!(ctx.try_get_socket_host().await.is_none());
    assert!(ctx.try_get_socket_port().await.is_none());
    assert!(matches!(
        ctx.try_send(b"x").await.unwrap_err(),
        ResponseError::NotFoundStream
    ));
    assert!(matches!(
        ctx.try_flush().await.unwrap_err(),
        ResponseError::NotFoundStream
    ));
    assert!(matches!(
        ctx.try_shutdown().await.unwrap_err(),
        ResponseError::NotFoundStream
    ));
    ctx.set_aborted(true).await;
    assert!(ctx.is_aborted().await);
    assert!(ctx.is_terminated().await);
    assert!(matches!(
        ctx.try_send(b"x").await.unwrap_err(),
        ResponseError::Terminated
    ));
    assert!(matches!(
        ctx.try_flush().await.unwrap_err(),
        ResponseError::Terminated
    ));
    ctx.cancel_abort().await;
    ctx.set_closed(true).await;
    assert!(ctx.is_closed().await);
    assert!(ctx.is_terminated().await);
    assert!(matches!(
        ctx.try_send(b"x").await.unwrap_err(),
        ResponseError::Terminated
    ));
    assert!(matches!(
        ctx.try_flush().await.unwrap_err(),
        ResponseError::Terminated
    ));
    ctx.open().await;
    ctx.abort().await;
    assert!(ctx.is_aborted().await);
    ctx.cancel_abort().await;
    ctx.set_request(b"req".to_vec()).await;
    assert_eq!(ctx.get_request().await, b"req");
    ctx.set_response(Response::from("resp")).await;
    assert_eq!(ctx.get_response().await.get_data(), b"resp");
    ctx.set_data("k", 7u32).await;
    assert_eq!(ctx.try_get_data::<u32, _>("k").await, Some(7));
    assert_eq!(ctx.get_data_value::<u32, _>("k").await, 7);
    ctx.remove_data("k").await;
    assert!(ctx.try_get_data::<u32, _>("k").await.is_none());
    ctx.set_data("k2", "v".to_owned()).await;
    ctx.clear_data().await;
    assert!(ctx.try_get_data::<String, _>("k2").await.is_none());
    let (mut client1, server1): (TcpStream, TcpStream) = make_tcp_pair().await;
    let uncached: ArcRwLockStream = ArcRwLockStream::from(Arc::new(RwLock::new(server1)));
    let ctx_uncached: Context = Context::from(uncached.clone());
    let peer_addr: SocketAddr = ctx_uncached.get_socket_addr().await;
    assert_eq!(
        ctx_uncached.get_socket_addr_string().await,
        peer_addr.to_string()
    );
    assert_eq!(
        ctx_uncached.try_get_socket_addr_string().await,
        Some(peer_addr.to_string())
    );
    assert_eq!(
        ctx_uncached.get_socket_host().await,
        IpAddr::from([127, 0, 0, 1])
    );
    assert_eq!(ctx_uncached.get_socket_port().await, peer_addr.port());
    assert_eq!(uncached.get_peer_addr().await, peer_addr);
    ctx_uncached.try_send(b"").await.unwrap();
    ctx_uncached.send(b"hello").await;
    ctx_uncached.flush().await;
    uncached.try_send(b"").await.unwrap();
    uncached.send(b"world").await;
    uncached.flush().await;
    let hold_stream: ArcRwLockStream = uncached.clone();
    let holder: JoinHandle<()> = tokio::spawn(async move {
        let _r: RwLockReadGuard<'_, TcpStream> = hold_stream.read().await;
        sleep(Duration::from_millis(20)).await;
    });
    sleep(Duration::from_millis(5)).await;
    ctx_uncached.try_send(b"!").await.unwrap();
    holder.await.unwrap();
    let hold_stream2: ArcRwLockStream = uncached.clone();
    let holder2: JoinHandle<()> = tokio::spawn(async move {
        let _r: RwLockReadGuard<'_, TcpStream> = hold_stream2.read().await;
        sleep(Duration::from_millis(20)).await;
    });
    sleep(Duration::from_millis(5)).await;
    uncached.try_flush().await.unwrap();
    holder2.await.unwrap();
    ctx_uncached.shutdown().await;
    let mut got: Vec<u8> = Vec::new();
    let _: usize = client1.read_to_end(&mut got).await.unwrap();
    assert_eq!(got, b"helloworld!");
    let (mut client2, server2): (TcpStream, TcpStream) = make_tcp_pair().await;
    let cached: ArcRwLockStream = <ArcRwLockStream as From<TcpStream>>::from(server2);
    let ctx_cached: Context = Context::new();
    ctx_cached.set_stream(cached.clone()).await;
    let _: ArcRwLockStream = ctx_cached.get_stream().await;
    assert!(ctx_cached.try_get_socket_addr().await.is_some());
    assert!(cached.try_get_peer_addr().await.is_some());
    let big_len: usize = 4 * 1024 * 1024;
    let big_payload: Vec<u8> = vec![b'A'; big_len];
    let reader2: JoinHandle<usize> = tokio::spawn(async move {
        sleep(Duration::from_millis(20)).await;
        let mut total: usize = 0;
        let mut buf: [u8; 65536] = [0u8; 65536];
        loop {
            let n: usize = client2.read(&mut buf).await.unwrap();
            if n == 0 {
                break;
            }
            total += n;
        }
        total
    });
    ctx_cached.try_send(&big_payload).await.unwrap();
    cached.try_send(&big_payload).await.unwrap();
    cached.shutdown().await;
    assert_eq!(reader2.await.unwrap(), big_len * 2);
    let (client3, server3): (TcpStream, TcpStream) = make_tcp_pair().await;
    let err_stream: ArcRwLockStream = ArcRwLockStream::from_stream(server3);
    reset_tcp(client3);
    sleep(Duration::from_millis(20)).await;
    let big_err: Vec<u8> = vec![b'Z'; 256 * 1024];
    let mut saw_write_err: bool = false;
    for _ in 0..8 {
        if matches!(
            err_stream.try_send(&big_err).await,
            Err(ResponseError::WriteError(_))
        ) {
            saw_write_err = true;
            break;
        }
    }
    assert!(saw_write_err);
    let shutdown_res: Result<(), ResponseError> = err_stream.try_shutdown().await;
    if shutdown_res.is_ok() {
        let _: Result<(), ResponseError> = err_stream.try_shutdown().await;
    }
}

#[tokio::test]
async fn test_server_run_all_paths() {
    let busy_listener: TcpListener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let busy_port: u16 = busy_listener.local_addr().unwrap().port();
    let bad_ip_cfg: ServerConfig = ServerConfig::new();
    bad_ip_cfg.host("127.0.0.1").await;
    bad_ip_cfg.port(busy_port).await;
    let bad_ip_srv: Server = Server::new();
    bad_ip_srv.server_config(bad_ip_cfg).await;
    assert!(matches!(
        bad_ip_srv.run().await,
        Err(ServerError::TcpBind(_))
    ));
    drop(busy_listener);
    let bad_host_cfg: ServerConfig = ServerConfig::new();
    bad_host_cfg.host("").await;
    bad_host_cfg.port(0).await;
    let bad_host_srv: Server = Server::new();
    bad_host_srv.server_config(bad_host_cfg).await;
    assert!(matches!(
        bad_host_srv.run().await,
        Err(ServerError::TcpBind(_))
    ));
    let lh_cfg: ServerConfig = ServerConfig::new();
    lh_cfg.host("localhost").await;
    lh_cfg.port(0).await;
    let lh_srv: Server = Server::new();
    lh_srv.server_config(lh_cfg).await;
    let lh_ctrl: ServerControlHook = lh_srv.run().await.unwrap();
    lh_ctrl.shutdown().await;
    lh_ctrl.wait().await;
    let port1: u16 = pick_free_tcp_port().await;
    let cfg1: ServerConfig = ServerConfig::new();
    cfg1.host("127.0.0.1").await;
    cfg1.port(port1).await;
    cfg1.buffer_size(16).await;
    let srv1: Server = Server::new();
    srv1.server_config(cfg1).await;
    srv1.hook::<InlineEchoHandler>().await;
    srv1.read_error::<ReadErrCounterHook>().await;
    let ctrl1: ServerControlHook = srv1.run().await.unwrap();
    let addr1: SocketAddr = SocketAddr::from(([127, 0, 0, 1], port1));
    let mut c_term: TcpStream = TcpStream::connect(addr1).await.unwrap();
    c_term.write_all(b"hi\r\n\r\n").await.unwrap();
    let mut r_term: Vec<u8> = Vec::new();
    let _: usize = timeout(Duration::from_secs(2), c_term.read_to_end(&mut r_term))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(r_term, b"ok:hi");
    for payload in [
        b"attr\r\n\r\n".as_slice(),
        b"retain\r\n\r\n",
        b"release\r\n\r\n",
    ] {
        let mut c_reuse: TcpStream = TcpStream::connect(addr1).await.unwrap();
        c_reuse.write_all(payload).await.unwrap();
        let mut r_reuse: Vec<u8> = Vec::new();
        let _: usize = timeout(Duration::from_secs(2), c_reuse.read_to_end(&mut r_reuse))
            .await
            .unwrap()
            .unwrap();
        let expected_prefix: &[u8] = &payload[..payload.len() - 4];
        let mut expected: Vec<u8> = b"ok:".to_vec();
        expected.extend_from_slice(expected_prefix);
        assert_eq!(r_reuse, expected);
    }
    let mut c_short: TcpStream = TcpStream::connect(addr1).await.unwrap();
    c_short.write_all(b"abc").await.unwrap();
    c_short.shutdown().await.unwrap();
    let mut r_short: Vec<u8> = Vec::new();
    let _: usize = timeout(Duration::from_secs(2), c_short.read_to_end(&mut r_short))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(r_short, b"ok:abc");
    let mut c_eof: TcpStream = TcpStream::connect(addr1).await.unwrap();
    c_eof.shutdown().await.unwrap();
    let mut r_eof: Vec<u8> = Vec::new();
    let _: usize = timeout(Duration::from_secs(2), c_eof.read_to_end(&mut r_eof))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(r_eof, b"ok:");
    let mut c_long_term: TcpStream = TcpStream::connect(addr1).await.unwrap();
    c_long_term
        .write_all(b"0123456789abcdef0123456789abcdef\r\n\r\n")
        .await
        .unwrap();
    let mut r_long_term: Vec<u8> = Vec::new();
    let _: usize = timeout(
        Duration::from_secs(2),
        c_long_term.read_to_end(&mut r_long_term),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(r_long_term, b"ok:0123456789abcdef0123456789abcdef");
    let mut c_long_eof: TcpStream = TcpStream::connect(addr1).await.unwrap();
    c_long_eof.write_all(b"0123456789abcdef").await.unwrap();
    sleep(Duration::from_millis(15)).await;
    c_long_eof.shutdown().await.unwrap();
    let mut r_long_eof: Vec<u8> = Vec::new();
    let _: usize = timeout(
        Duration::from_secs(2),
        c_long_eof.read_to_end(&mut r_long_eof),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(r_long_eof, b"ok:0123456789abcdef");
    let mut c_long_short: TcpStream = TcpStream::connect(addr1).await.unwrap();
    c_long_short.write_all(b"0123456789abcdef").await.unwrap();
    sleep(Duration::from_millis(15)).await;
    c_long_short.write_all(b"xy").await.unwrap();
    let mut r_long_short: Vec<u8> = Vec::new();
    let _: usize = timeout(
        Duration::from_secs(2),
        c_long_short.read_to_end(&mut r_long_short),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(r_long_short, b"ok:0123456789abcdefxy");
    let mut c_init_rst: TcpStream = TcpStream::connect(addr1).await.unwrap();
    c_init_rst.write_all(b"0123456789abcdef").await.unwrap();
    sleep(Duration::from_millis(15)).await;
    reset_tcp(c_init_rst);
    sleep(Duration::from_millis(20)).await;
    let mut c_wb_eof: TcpStream = TcpStream::connect(addr1).await.unwrap();
    sleep(Duration::from_millis(15)).await;
    c_wb_eof.shutdown().await.unwrap();
    let mut r_wb_eof: Vec<u8> = Vec::new();
    let _: usize = timeout(Duration::from_secs(2), c_wb_eof.read_to_end(&mut r_wb_eof))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(r_wb_eof, b"ok:");
    let mut c_wb_term: TcpStream = TcpStream::connect(addr1).await.unwrap();
    sleep(Duration::from_millis(15)).await;
    c_wb_term.write_all(b"wb\r\n\r\n").await.unwrap();
    let mut r_wb_term: Vec<u8> = Vec::new();
    let _: usize = timeout(
        Duration::from_secs(2),
        c_wb_term.read_to_end(&mut r_wb_term),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(r_wb_term, b"ok:wb");
    let mut c_wb_short: TcpStream = TcpStream::connect(addr1).await.unwrap();
    sleep(Duration::from_millis(15)).await;
    c_wb_short.write_all(b"ws").await.unwrap();
    let mut r_wb_short: Vec<u8> = Vec::new();
    let _: usize = timeout(
        Duration::from_secs(2),
        c_wb_short.read_to_end(&mut r_wb_short),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(r_wb_short, b"ok:ws");
    let mut c_wb_long: TcpStream = TcpStream::connect(addr1).await.unwrap();
    sleep(Duration::from_millis(15)).await;
    c_wb_long
        .write_all(b"0123456789abcdef1234\r\n\r\n")
        .await
        .unwrap();
    let mut r_wb_long: Vec<u8> = Vec::new();
    let _: usize = timeout(
        Duration::from_secs(2),
        c_wb_long.read_to_end(&mut r_wb_long),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(r_wb_long, b"ok:0123456789abcdef1234");
    let c_wb_rst: TcpStream = TcpStream::connect(addr1).await.unwrap();
    sleep(Duration::from_millis(15)).await;
    reset_tcp(c_wb_rst);
    sleep(Duration::from_millis(20)).await;
    let mut c_pending_eof: TcpStream = TcpStream::connect(addr1).await.unwrap();
    sleep(Duration::from_millis(15)).await;
    let mut c_pending_short: TcpStream = TcpStream::connect(addr1).await.unwrap();
    sleep(Duration::from_millis(15)).await;
    let mut c_pending_go: TcpStream = TcpStream::connect(addr1).await.unwrap();
    c_pending_go.write_all(b"go\r\n\r\n").await.unwrap();
    let mut r_pending_go: Vec<u8> = Vec::new();
    let _: usize = timeout(
        Duration::from_secs(2),
        c_pending_go.read_to_end(&mut r_pending_go),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(r_pending_go, b"ok:go");
    c_pending_eof.shutdown().await.unwrap();
    let mut r_pending_eof: Vec<u8> = Vec::new();
    let _: usize = timeout(
        Duration::from_secs(2),
        c_pending_eof.read_to_end(&mut r_pending_eof),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(r_pending_eof, b"ok:");
    c_pending_short.write_all(b"ps").await.unwrap();
    let mut r_pending_short: Vec<u8> = Vec::new();
    let _: usize = timeout(
        Duration::from_secs(2),
        c_pending_short.read_to_end(&mut r_pending_short),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(r_pending_short, b"ok:ps");
    ctrl1.shutdown().await;
    ctrl1.wait().await;
    let port_rst: u16 = pick_free_tcp_port().await;
    let cfg_rst: ServerConfig = ServerConfig::new();
    cfg_rst.host("127.0.0.1").await;
    cfg_rst.port(port_rst).await;
    cfg_rst.buffer_size(64).await;
    let srv_rst: Server = Server::new();
    srv_rst.server_config(cfg_rst).await;
    srv_rst.hook::<BlockingInlineHook>().await;
    let ctrl_rst: ServerControlHook = srv_rst.run().await.unwrap();
    let addr_rst: SocketAddr = SocketAddr::from(([127, 0, 0, 1], port_rst));
    let mut c_hold1: TcpStream = TcpStream::connect(addr_rst).await.unwrap();
    c_hold1.write_all(b"hold\r\n\r\n").await.unwrap();
    sleep(Duration::from_millis(10)).await;
    let c_rst1: TcpStream = TcpStream::connect(addr_rst).await.unwrap();
    reset_tcp(c_rst1);
    let mut r_hold1: Vec<u8> = Vec::new();
    let _: usize = timeout(Duration::from_secs(2), c_hold1.read_to_end(&mut r_hold1))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(r_hold1, b"done");
    sleep(Duration::from_millis(30)).await;
    srv_rst.read_error::<ReadErrCounterHook>().await;
    let mut c_hold2: TcpStream = TcpStream::connect(addr_rst).await.unwrap();
    c_hold2.write_all(b"hold\r\n\r\n").await.unwrap();
    sleep(Duration::from_millis(10)).await;
    let c_rst2: TcpStream = TcpStream::connect(addr_rst).await.unwrap();
    reset_tcp(c_rst2);
    let mut c_eof_queued: TcpStream = TcpStream::connect(addr_rst).await.unwrap();
    c_eof_queued.shutdown().await.unwrap();
    let mut r_hold2: Vec<u8> = Vec::new();
    let _: usize = timeout(Duration::from_secs(2), c_hold2.read_to_end(&mut r_hold2))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(r_hold2, b"done");
    let mut r_eof_queued: Vec<u8> = Vec::new();
    let _: usize = timeout(
        Duration::from_secs(2),
        c_eof_queued.read_to_end(&mut r_eof_queued),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(r_eof_queued, b"done");
    sleep(Duration::from_millis(20)).await;
    ctrl_rst.shutdown().await;
    ctrl_rst.wait().await;
    let port_pend: u16 = pick_free_tcp_port().await;
    let cfg_pend: ServerConfig = ServerConfig::new();
    cfg_pend.host("127.0.0.1").await;
    cfg_pend.port(port_pend).await;
    let srv_pend: Server = Server::new();
    srv_pend.server_config(cfg_pend).await;
    srv_pend.hook::<PendingEchoHandler>().await;
    let ctrl_pend: ServerControlHook = srv_pend.run().await.unwrap();
    let addr_pend: SocketAddr = SocketAddr::from(([127, 0, 0, 1], port_pend));
    let mut c_pend: TcpStream = TcpStream::connect(addr_pend).await.unwrap();
    c_pend.write_all(b"pend\r\n\r\n").await.unwrap();
    let mut r_pend: Vec<u8> = Vec::new();
    let _: usize = timeout(Duration::from_secs(2), c_pend.read_to_end(&mut r_pend))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(r_pend, b"pend");
    ctrl_pend.shutdown().await;
    ctrl_pend.wait().await;
    let port_zero: u16 = pick_free_tcp_port().await;
    let cfg_zero: ServerConfig = ServerConfig::new();
    cfg_zero.host("127.0.0.1").await;
    cfg_zero.port(port_zero).await;
    cfg_zero.buffer_size(0).await;
    let srv_zero: Server = Server::new();
    srv_zero.server_config(cfg_zero).await;
    srv_zero.hook::<InlineEchoHandler>().await;
    let ctrl_zero: ServerControlHook = srv_zero.run().await.unwrap();
    let addr_zero: SocketAddr = SocketAddr::from(([127, 0, 0, 1], port_zero));
    let mut c_zero: TcpStream = TcpStream::connect(addr_zero).await.unwrap();
    let mut r_zero: Vec<u8> = Vec::new();
    let _: usize = timeout(Duration::from_secs(2), c_zero.read_to_end(&mut r_zero))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(r_zero, b"ok:");
    ctrl_zero.shutdown().await;
    ctrl_zero.wait().await;
    let port_multi: u16 = pick_free_tcp_port().await;
    let cfg_multi: ServerConfig = ServerConfig::new();
    cfg_multi.host("127.0.0.1").await;
    cfg_multi.port(port_multi).await;
    cfg_multi.buffer_size(16).await;
    let srv_multi: Server = Server::new();
    srv_multi.server_config(cfg_multi).await;
    srv_multi.hook::<DefaultHook>().await;
    srv_multi.hook::<SecondHook>().await;
    let ctrl_multi: ServerControlHook = srv_multi.run().await.unwrap();
    let addr_multi: SocketAddr = SocketAddr::from(([127, 0, 0, 1], port_multi));
    let mut c_m1: TcpStream = TcpStream::connect(addr_multi).await.unwrap();
    c_m1.write_all(b"m1\r\n\r\n").await.unwrap();
    let mut r_m1: Vec<u8> = Vec::new();
    let _: usize = timeout(Duration::from_secs(2), c_m1.read_to_end(&mut r_m1))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(r_m1, b"second");
    let mut long_clients: Vec<TcpStream> = Vec::with_capacity(12);
    for _ in 0..12usize {
        let mut c_m_long: TcpStream = TcpStream::connect(addr_multi).await.unwrap();
        c_m_long
            .write_all(b"0123456789abcdef1234\r\n\r\n")
            .await
            .unwrap();
        long_clients.push(c_m_long);
    }
    for mut c_m_long in long_clients {
        let mut r_m_long: Vec<u8> = Vec::new();
        let _: usize = timeout(Duration::from_secs(2), c_m_long.read_to_end(&mut r_m_long))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(r_m_long, b"second");
    }
    let mut c_m_wb: TcpStream = TcpStream::connect(addr_multi).await.unwrap();
    sleep(Duration::from_millis(15)).await;
    c_m_wb.write_all(b"wb\r\n\r\n").await.unwrap();
    let mut r_m_wb: Vec<u8> = Vec::new();
    let _: usize = timeout(Duration::from_secs(2), c_m_wb.read_to_end(&mut r_m_wb))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(r_m_wb, b"second");
    let c_m_rst_no_err: TcpStream = TcpStream::connect(addr_multi).await.unwrap();
    sleep(Duration::from_millis(15)).await;
    reset_tcp(c_m_rst_no_err);
    sleep(Duration::from_millis(20)).await;
    srv_multi.read_error::<ErrorHandler>().await;
    let c_m_rst_err: TcpStream = TcpStream::connect(addr_multi).await.unwrap();
    sleep(Duration::from_millis(15)).await;
    reset_tcp(c_m_rst_err);
    for _ in 0..4 {
        let c_m_rst_imm: TcpStream = TcpStream::connect(addr_multi).await.unwrap();
        reset_tcp(c_m_rst_imm);
    }
    sleep(Duration::from_millis(30)).await;
    ctrl_multi.shutdown().await;
    ctrl_multi.wait().await;
    let port_panic: u16 = pick_free_tcp_port().await;
    let cfg_panic: ServerConfig = ServerConfig::new();
    cfg_panic.host("127.0.0.1").await;
    cfg_panic.port(port_panic).await;
    let srv_panic: Server = Server::new();
    srv_panic.server_config(cfg_panic).await;
    srv_panic.hook::<PanickingHook>().await;
    srv_panic.task_panic::<PanicCounterHook>().await;
    let ctrl_panic: ServerControlHook = srv_panic.run().await.unwrap();
    let addr_panic: SocketAddr = SocketAddr::from(([127, 0, 0, 1], port_panic));
    let before_panics: usize = PANIC_HANDLER_HITS.load(Ordering::Relaxed);
    let mut c_pan: TcpStream = TcpStream::connect(addr_panic).await.unwrap();
    c_pan.write_all(b"boom\r\n\r\n").await.unwrap();
    let mut r_pan: Vec<u8> = Vec::new();
    let _: usize = timeout(Duration::from_secs(2), c_pan.read_to_end(&mut r_pan))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(r_pan, b"recovered");
    assert_eq!(
        PANIC_HANDLER_HITS.load(Ordering::Relaxed),
        before_panics + 1
    );
    ctrl_panic.shutdown().await;
    ctrl_panic.wait().await;
    let port_self: u16 = pick_free_tcp_port().await;
    let cfg_self: ServerConfig = ServerConfig::new();
    cfg_self.host("127.0.0.1").await;
    cfg_self.port(port_self).await;
    let srv_self: Server = Server::new();
    srv_self.server_config(cfg_self).await;
    srv_self.hook::<SelfShutdownHook>().await;
    let ctrl_self: ServerControlHook = srv_self.run().await.unwrap();
    *SHUTDOWN_CONTROL.lock().unwrap() = Some(ctrl_self.clone());
    let addr_self: SocketAddr = SocketAddr::from(([127, 0, 0, 1], port_self));
    let mut c_self: TcpStream = TcpStream::connect(addr_self).await.unwrap();
    c_self.write_all(b"stop\r\n\r\n").await.unwrap();
    let mut r_self: Vec<u8> = Vec::new();
    let _: usize = timeout(Duration::from_secs(2), c_self.read_to_end(&mut r_self))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(r_self, b"bye");
    ctrl_self.wait().await;
    let port_single_panic: u16 = pick_free_tcp_port().await;
    let cfg_sp: ServerConfig = ServerConfig::new();
    cfg_sp.host("127.0.0.1").await;
    cfg_sp.port(port_single_panic).await;
    let srv_sp: Server = Server::new();
    srv_sp.server_config(cfg_sp).await;
    srv_sp.hook::<PanickingHook>().await;
    let ctrl_sp: ServerControlHook = srv_sp.run().await.unwrap();
    let addr_sp: SocketAddr = SocketAddr::from(([127, 0, 0, 1], port_single_panic));
    let mut c_sp: TcpStream = TcpStream::connect(addr_sp).await.unwrap();
    c_sp.write_all(b"boom\r\n\r\n").await.unwrap();
    let mut r_sp: Vec<u8> = Vec::new();
    let _: io::Result<usize> = timeout(Duration::from_secs(2), c_sp.read_to_end(&mut r_sp))
        .await
        .unwrap();
    ctrl_sp.shutdown().await;
    ctrl_sp.wait().await;
}

#[test]
fn test_catch_unwind_drop_on_cancelled_pending_future() {
    let rt: Runtime = Builder::new_current_thread().enable_all().build().unwrap();
    rt.block_on(async {
        let port: u16 = pick_free_tcp_port().await;
        let cfg: ServerConfig = ServerConfig::new();
        cfg.host("127.0.0.1").await;
        cfg.port(port).await;
        let srv: Server = Server::new();
        srv.server_config(cfg).await;
        srv.hook::<ForeverPendingHook>().await;
        let ctrl: ServerControlHook = srv.run().await.unwrap();
        let addr: SocketAddr = SocketAddr::from(([127, 0, 0, 1], port));
        let mut client: TcpStream = TcpStream::connect(addr).await.unwrap();
        client.write_all(b"hang\r\n\r\n").await.unwrap();
        sleep(Duration::from_millis(20)).await;
        ctrl.shutdown().await;
        ctrl.wait().await;
    });
    rt.shutdown_timeout(Duration::from_millis(20));
}

#[tokio::test]
async fn test_server_basic_usage() {
    let server_config: ServerConfig = ServerConfig::new();
    server_config.host("127.0.0.1").await;
    server_config.port(0).await;
    server_config.buffer_size(100_024_000).await;
    let server: Server = Server::new();
    server.server_config(server_config).await;
    server.task_panic::<PanicHandler>().await;
    server.hook::<GreetingHandler>().await;
    server.hook::<EchoHandler>().await;
    server.hook::<DefaultHook>().await;
    server.read_error::<ErrorHandler>().await;
    let server_control_hook_1: ServerControlHook = server.run().await.unwrap_or_default();
    let server_control_hook_2: ServerControlHook = server_control_hook_1.clone();
    tokio::spawn(async move {
        sleep(Duration::from_millis(20)).await;
        server_control_hook_2.shutdown().await;
    });
    server_control_hook_1.wait().await;
}

#[tokio::test]
async fn test_vectored_send_fast_partial_contended_and_errors() {
    struct MockAsyncVectoredWriter {
        out: Vec<u8>,
        max_per_call: usize,
        fail_zero: bool,
    }
    impl AsyncWrite for MockAsyncVectoredWriter {
        fn poll_write(
            self: Pin<&mut Self>,
            _cx: &mut task::Context<'_>,
            buf: &[u8],
        ) -> Poll<io::Result<usize>> {
            Poll::Ready(Ok(buf.len()))
        }
        fn poll_write_vectored(
            mut self: Pin<&mut Self>,
            _cx: &mut task::Context<'_>,
            bufs: &[IoSlice<'_>],
        ) -> Poll<io::Result<usize>> {
            if self.fail_zero {
                return Poll::Ready(Ok(0));
            }
            let mut rem: usize = self.max_per_call;
            let mut written: usize = 0;
            for b in bufs {
                if rem == 0 {
                    break;
                }
                let take: usize = b.len().min(rem);
                self.out.extend_from_slice(&b[..take]);
                written += take;
                rem -= take;
            }
            Poll::Ready(Ok(written))
        }
        fn is_write_vectored(&self) -> bool {
            true
        }
        fn poll_flush(self: Pin<&mut Self>, _cx: &mut task::Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }
        fn poll_shutdown(
            self: Pin<&mut Self>,
            _cx: &mut task::Context<'_>,
        ) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }
    }
    let mut mock_ok: MockAsyncVectoredWriter = MockAsyncVectoredWriter {
        out: Vec::new(),
        max_per_call: 3,
        fail_zero: false,
    };
    let mut mock_slices: [IoSlice<'_>; 2] = [IoSlice::new(b"hello-"), IoSlice::new(b"world")];
    ArcRwLockStream::write_vectored_all(&mut mock_ok, &mut mock_slices, 0)
        .await
        .unwrap();
    assert_eq!(mock_ok.out, b"hello-world");
    let mut mock_zero: MockAsyncVectoredWriter = MockAsyncVectoredWriter {
        out: Vec::new(),
        max_per_call: 3,
        fail_zero: true,
    };
    let mut zero_slices: [IoSlice<'_>; 1] = [IoSlice::new(b"x")];
    assert_eq!(
        ArcRwLockStream::write_vectored_all(&mut mock_zero, &mut zero_slices, 0)
            .await
            .unwrap_err()
            .kind(),
        ErrorKind::WriteZero
    );
    let empty_ctx: Context = Context::new();
    let many_slices: [&[u8]; 18] = [b"x"; 18];
    assert!(matches!(
        empty_ctx.try_send_vectored(&[b"a"]).await.unwrap_err(),
        ResponseError::NotFoundStream
    ));
    assert!(matches!(
        empty_ctx.try_send_vectored(&many_slices).await.unwrap_err(),
        ResponseError::NotFoundStream
    ));
    empty_ctx.abort().await;
    assert!(matches!(
        empty_ctx.try_send_vectored(&[b"a"]).await.unwrap_err(),
        ResponseError::Terminated
    ));
    assert!(matches!(
        empty_ctx.try_send_vectored(&many_slices).await.unwrap_err(),
        ResponseError::Terminated
    ));
    empty_ctx.cancel_abort().await;
    empty_ctx.set_closed(true).await;
    assert!(matches!(
        empty_ctx.try_send_vectored(&[b"a"]).await.unwrap_err(),
        ResponseError::Terminated
    ));
    assert!(matches!(
        empty_ctx.try_send_vectored(&many_slices).await.unwrap_err(),
        ResponseError::Terminated
    ));
    let (mut client, server): (TcpStream, TcpStream) = make_tcp_pair().await;
    let stream: ArcRwLockStream = ArcRwLockStream::from_stream(server);
    let ctx: Context = Context::from(stream.clone());
    ctx.try_send_vectored(&[b"", b""]).await.unwrap();
    let many_empty: [&[u8]; 18] = [b""; 18];
    ctx.try_send_vectored(&many_empty).await.unwrap();
    ctx.try_send_vectored(&[b"head:", b"", b"body"])
        .await
        .unwrap();
    let many_nonempty: [&[u8]; 18] = [
        b"0", b"1", b"2", b"3", b"4", b"5", b"6", b"7", b"8", b"9", b"a", b"b", b"c", b"d", b"e",
        b"f", b"", b"g",
    ];
    ctx.try_send_vectored(&many_nonempty).await.unwrap();
    let hold: ArcRwLockStream = stream.clone();
    let holder: JoinHandle<()> = tokio::spawn(async move {
        let _r: RwLockReadGuard<'_, TcpStream> = hold.read().await;
        sleep(Duration::from_millis(15)).await;
    });
    sleep(Duration::from_millis(4)).await;
    ctx.try_send_vectored(&[b":tail"]).await.unwrap();
    holder.await.unwrap();
    let mut prefill_len: usize = 0;
    let fill_chunk: Vec<u8> = vec![b'Z'; 64 * 1024];
    {
        let raw_s: RwLockReadGuard<'_, TcpStream> = stream.read().await;
        loop {
            match raw_s.try_write(&fill_chunk) {
                Ok(n) if n > 0 => prefill_len += n,
                _ => break,
            }
        }
    }
    let big_a: Vec<u8> = vec![b'X'; 2 * 1024 * 1024];
    let big_b: Vec<u8> = vec![b'Y'; 2 * 1024 * 1024];
    let reader: JoinHandle<Vec<u8>> = tokio::spawn(async move {
        sleep(Duration::from_millis(10)).await;
        let mut all: Vec<u8> = Vec::new();
        let _: usize = client.read_to_end(&mut all).await.unwrap();
        all
    });
    ctx.try_send_vectored(&[big_a.as_slice(), big_b.as_slice()])
        .await
        .unwrap();
    ctx.shutdown().await;
    let got: Vec<u8> = reader.await.unwrap();
    assert_eq!(got.len(), 31 + prefill_len + big_a.len() + big_b.len());
    assert!(got.starts_with(b"head:body0123456789abcdefg:tail"));
    let (mut client2, server2): (TcpStream, TcpStream) = make_tcp_pair().await;
    let ctx2: Context = Context::from(ArcRwLockStream::from_stream(server2));
    let reader2: JoinHandle<Vec<u8>> = tokio::spawn(async move {
        sleep(Duration::from_millis(10)).await;
        let mut all: Vec<u8> = Vec::new();
        let _: usize = client2.read_to_end(&mut all).await.unwrap();
        all
    });
    ctx2.try_send_vectored(&[big_a.as_slice(), big_b.as_slice()])
        .await
        .unwrap();
    ctx2.shutdown().await;
    let got2: Vec<u8> = reader2.await.unwrap();
    assert_eq!(got2.len(), big_a.len() + big_b.len());
    ctx2.set_request(b"zero_copy_tcp_frame".to_vec()).await;
    let frame_len: usize = ctx2.with_request(|req: &[u8]| req.len());
    assert_eq!(frame_len, 19);
    assert!(ctx2.with_request(|req: &[u8]| req == b"zero_copy_tcp_frame"));
    let (mut c_sc, s_sc): (TcpStream, TcpStream) = make_tcp_pair().await;
    let stream_sc: ArcRwLockStream = ArcRwLockStream::from_stream(s_sc);
    stream_sc.try_send_io_slices(&mut []).await.unwrap();
    let mut io_s: [IoSlice<'_>; 2] = [IoSlice::new(b"io_"), IoSlice::new(b"vec")];
    stream_sc.try_send_io_slices(&mut io_s).await.unwrap();
    let mut recv_io: [u8; 6] = [0u8; 6];
    c_sc.read_exact(&mut recv_io).await.unwrap();
    assert_eq!(&recv_io, b"io_vec");
    let mut empty_dst: [&mut [u8]; 1] = [&mut []];
    assert_eq!(
        stream_sc.try_read_vectored(&mut empty_dst).await.unwrap(),
        0
    );
    c_sc.write_all(b"abcdef").await.unwrap();
    sleep(Duration::from_millis(10)).await;
    let mut p0: [u8; 2] = [0u8; 2];
    let mut p1: [u8; 4] = [0u8; 4];
    let mut p2: [u8; 4] = [0u8; 4];
    let mut sc_bufs: [&mut [u8]; 4] = [&mut [], &mut p0, &mut [], &mut p1];
    let n_imm: usize = stream_sc.try_read_vectored(&mut sc_bufs).await.unwrap();
    assert_eq!(n_imm, 6);
    assert_eq!(&p0, b"ab");
    assert_eq!(&p1, b"cdef");
    c_sc.write_all(b"xy").await.unwrap();
    sleep(Duration::from_millis(10)).await;
    let mut partial_bufs: [&mut [u8]; 2] = [&mut p2, &mut p0];
    let n_part: usize = stream_sc
        .try_read_vectored(&mut partial_bufs)
        .await
        .unwrap();
    assert_eq!(n_part, 2);
    assert_eq!(&p2[..2], b"xy");
    c_sc.write_all(b"1234").await.unwrap();
    sleep(Duration::from_millis(10)).await;
    let mut p_a: [u8; 2] = [0u8; 2];
    let mut p_b: [u8; 4] = [0u8; 4];
    let mut two_bufs: [&mut [u8]; 2] = [&mut p_a, &mut p_b];
    let n_two: usize = stream_sc.try_read_vectored(&mut two_bufs).await.unwrap();
    assert_eq!(n_two, 4);
    assert_eq!(&p_a, b"12");
    assert_eq!(&p_b[..2], b"34");
    c_sc.write_all(b"99").await.unwrap();
    sleep(Duration::from_millis(10)).await;
    let mut p_full: [u8; 2] = [0u8; 2];
    let mut p_wait: [u8; 2] = [0u8; 2];
    let mut wouldblock_bufs: [&mut [u8]; 2] = [&mut p_full, &mut p_wait];
    let n_wb: usize = stream_sc
        .try_read_vectored(&mut wouldblock_bufs)
        .await
        .unwrap();
    assert_eq!(n_wb, 2);
    assert_eq!(&p_full, b"99");
    let writer_async: JoinHandle<()> = tokio::spawn(async move {
        sleep(Duration::from_millis(10)).await;
        c_sc.write_all(b"async!").await.unwrap();
    });
    let mut async_buf: [u8; 6] = [0u8; 6];
    let mut async_dst: [&mut [u8]; 1] = [&mut async_buf];
    let n_async: usize = stream_sc.try_read_vectored(&mut async_dst).await.unwrap();
    writer_async.await.unwrap();
    assert_eq!(n_async, 6);
    assert_eq!(&async_buf, b"async!");
    let (mut c_eof, s_eof): (TcpStream, TcpStream) = make_tcp_pair().await;
    let stream_eof: ArcRwLockStream = ArcRwLockStream::from_stream(s_eof);
    c_eof.write_all(b"zz").await.unwrap();
    c_eof.shutdown().await.unwrap();
    sleep(Duration::from_millis(10)).await;
    let mut e0: [u8; 2] = [0u8; 2];
    let mut e1: [u8; 2] = [0u8; 2];
    let n_e1: usize = stream_eof
        .try_read_vectored(&mut [&mut e0, &mut e1])
        .await
        .unwrap();
    assert_eq!(n_e1, 2);
    assert_eq!(&e0, b"zz");
    let n_e0: usize = stream_eof.try_read_vectored(&mut [&mut e0]).await.unwrap();
    assert_eq!(n_e0, 0);
    let (mut c_lock, s_lock): (TcpStream, TcpStream) = make_tcp_pair().await;
    let stream_lock: ArcRwLockStream = ArcRwLockStream::from_stream(s_lock);
    c_lock.write_all(b"ok").await.unwrap();
    let stream_lock_2: ArcRwLockStream = stream_lock.clone();
    let releaser: JoinHandle<()> = tokio::spawn(async move {
        let held_w: RwLockWriteGuard<'_, TcpStream> = stream_lock_2.write().await;
        sleep(Duration::from_millis(25)).await;
        drop(held_w);
    });
    sleep(Duration::from_millis(5)).await;
    let mut l_buf: [u8; 2] = [0u8; 2];
    let n_lock: usize = stream_lock
        .try_read_vectored(&mut [&mut l_buf])
        .await
        .unwrap();
    releaser.await.unwrap();
    assert_eq!(n_lock, 2);
    assert_eq!(&l_buf, b"ok");
}

#[tokio::test]
async fn test_remove_trailing_zeros_128b_and_ipv6_addr_r99() {
    let mut b_all_zero: Vec<u8> = vec![0u8; 300];
    assert!(ListUtils::remove_trailing_zeros(&mut b_all_zero).is_empty());
    let mut b_256: Vec<u8> = vec![0u8; 300];
    b_256[40] = 7;
    assert_eq!(ListUtils::remove_trailing_zeros(&mut b_256).len(), 41);
    let mut b_128_hi: Vec<u8> = vec![0u8; 200];
    b_128_hi[150] = 9;
    assert_eq!(ListUtils::remove_trailing_zeros(&mut b_128_hi).len(), 151);
    let mut b_64_tail: Vec<u8> = vec![0u8; 90];
    b_64_tail[3] = 5;
    assert_eq!(ListUtils::remove_trailing_zeros(&mut b_64_tail).len(), 4);
    let mut b_small_8: Vec<u8> = vec![0u8; 12];
    b_small_8[1] = 2;
    assert_eq!(ListUtils::remove_trailing_zeros(&mut b_small_8).len(), 2);
    let mut b_small_zero: Vec<u8> = vec![0u8; 12];
    assert!(ListUtils::remove_trailing_zeros(&mut b_small_zero).is_empty());
    let listener: TcpListener = TcpListener::bind("[::1]:0").await.unwrap();
    let addr: SocketAddr = listener.local_addr().unwrap();
    let (c_res, s_res): (io::Result<TcpStream>, io::Result<(TcpStream, SocketAddr)>) =
        tokio::join!(TcpStream::connect(addr), listener.accept());
    let client: TcpStream = c_res.unwrap();
    let (_server, _): (TcpStream, SocketAddr) = s_res.unwrap();
    let ctx: Context = Context::from(ArcRwLockStream::from_stream(client));
    let addr_str: String = ctx.get_socket_addr_string().await;
    assert_eq!(addr_str, addr.to_string());
    assert!(addr_str.starts_with("[::1]:"));
}
