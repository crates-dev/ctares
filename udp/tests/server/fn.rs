use super::*;

async fn pick_free_udp_port() -> u16 {
    let probe: UdpSocket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let port: u16 = probe.local_addr().unwrap().port();
    drop(probe);
    port
}

#[tokio::test]
async fn test_server_with_struct_handler() {
    let server_config: ServerConfig = ServerConfig::new().await;
    server_config.host("127.0.0.1").await;
    server_config.port(0).await;
    server_config.buffer_size(65535).await;
    let server: Server = Server::new().await;
    server.server_config(server_config).await;
    server.hook::<EchoHandler>().await;
    server.task_panic::<PanicHandler>().await;
}

#[tokio::test]
async fn test_server_config_and_equality() {
    let config: ServerConfig = ServerConfig::new().await;
    config.host("127.0.0.1").await;
    config.port(8080).await;
    config.buffer_size(1024).await;
    config.nodelay(true).await;
    config.disable_nodelay().await;
    config.enable_nodelay().await;
    config.ttl(64).await;
    let data: ServerConfigData = config.get_data().await;
    assert_eq!(data.get_host(), "127.0.0.1");
    assert_eq!(data.get_port(), 8080);
    assert_eq!(data.get_buffer_size(), 1024);
    assert_eq!(data.get_nodelay(), Some(true));
    assert_eq!(data.get_ttl(), Some(64));
    let cloned_ref: ServerConfig = config.clone();
    assert_eq!(config, cloned_ref);
    let from_data: ServerConfig = ServerConfig::from(data);
    assert_eq!(config, from_data);
    let other_cfg: ServerConfig = ServerConfig::new().await;
    other_cfg.port(9090).await;
    assert_ne!(config, other_cfg);
    let s1: Server = Server::new().await;
    let s1_clone: Server = s1.clone();
    assert!(s1 == s1_clone);
    let s2: Server = Server::new().await;
    assert!(s1 == s2);
    s2.server_config(other_cfg).await;
    assert!(s1 != s2);
    let s3: Server = Server::new().await;
    s3.hook::<EchoHandler>().await;
    assert!(s1 != s3);
    let s4: Server = Server::new().await;
    s4.task_panic::<PanicHandler>().await;
    assert!(s1 != s4);
}

#[tokio::test]
async fn test_context_socket_response_panic_errors_and_utils() {
    let raw_socket: UdpSocket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let wrapped_from_arc: ArcRwLockUdpSocket = ArcRwLockUdpSocket::from(Arc::new(raw_socket));
    assert!(wrapped_from_arc.as_socket().local_addr().is_ok());
    let cloned_arc: Arc<UdpSocket> = wrapped_from_arc.clone_arc();
    assert!(cloned_arc.local_addr().is_ok());
    let locked_num: Arc<RwLock<u32>> = LockUtils::arc_rwlock(7u32);
    assert_eq!(*locked_num.read().await, 7u32);
    let default_ctx: Context = Context::default();
    assert!(!default_ctx.get_aborted().await);
    assert!(default_ctx.try_get_socket().await.is_none());
    assert!(default_ctx.try_get_client_addr().await.is_none());
    assert!(default_ctx.try_get_client_addr_string().await.is_none());
    assert!(default_ctx.try_get_client_host().await.is_none());
    assert!(default_ctx.try_get_client_port().await.is_none());
    assert!(matches!(
        default_ctx.send(b"no-sock").await.unwrap_err(),
        ResponseError::SocketNotAvailable
    ));
    let receiver: UdpSocket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let receiver_addr: SocketAddr = receiver.local_addr().unwrap();
    let socket: UdpSocket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let arc_socket: ArcRwLockUdpSocket = ArcRwLockUdpSocket::from_socket(socket);
    let request: Vec<u8> = vec![1, 2, 3, 4];
    let ctx: Context = Context::new(&arc_socket, &request, receiver_addr);
    assert_eq!(ctx.get_request().await, request);
    assert_eq!(ctx.get_client_addr().await, receiver_addr);
    assert_eq!(
        ctx.try_get_client_addr_string().await,
        Some(receiver_addr.to_string())
    );
    assert_eq!(
        ctx.try_get_client_host().await,
        Some(IpAddr::from([127, 0, 0, 1]))
    );
    assert_eq!(ctx.try_get_client_port().await, Some(receiver_addr.port()));
    let _: ArcRwLockUdpSocket = ctx.get_socket().await;
    let _: Response = ctx.get_response().await;
    ctx.set_aborted(true).await;
    assert!(ctx.get_aborted().await);
    ctx.cancel_aborted().await;
    assert!(!ctx.get_aborted().await);
    ctx.aborted().await;
    assert!(ctx.get_aborted().await);
    ctx.set_attribute("k1", 42u32).await;
    assert_eq!(ctx.try_get_attribute::<u32, _>("k1").await, Some(42));
    assert_eq!(ctx.get_attribute::<u32, _>("k1").await, 42);
    ctx.remove_attribute("k1").await;
    assert!(ctx.try_get_attribute::<u32, _>("k1").await.is_none());
    ctx.set_attribute("k2", "val".to_owned()).await;
    ctx.clear_attributes().await;
    assert!(ctx.try_get_attribute::<String, _>("k2").await.is_none());
    ctx.send(b"fast-path").await.unwrap();
    let mut recv_buf: [u8; 64] = [0u8; 64];
    let (n, _): (usize, SocketAddr) = receiver.recv_from(&mut recv_buf).await.unwrap();
    assert_eq!(&recv_buf[..n], b"fast-path");
    ctx.send_slice(b"zero-copy-slice").await.unwrap();
    let (ns, _): (usize, SocketAddr) = receiver.recv_from(&mut recv_buf).await.unwrap();
    assert_eq!(&recv_buf[..ns], b"zero-copy-slice");
    assert!(matches!(
        default_ctx.send_slice(b"no-sock").await.unwrap_err(),
        ResponseError::SocketNotAvailable
    ));
    let oversize: Vec<u8> = vec![0u8; 70_000];
    assert!(matches!(
        ctx.send(oversize.clone()).await.unwrap_err(),
        ResponseError::SendError(_)
    ));
    assert!(matches!(
        ctx.send_slice(&oversize).await.unwrap_err(),
        ResponseError::SendError(_)
    ));
    let resp_default: Response = Response::default();
    assert!(matches!(
        resp_default.send(&None, &None).await.unwrap_err(),
        ResponseError::SocketNotAvailable
    ));
    assert!(matches!(
        resp_default
            .send(&Some(arc_socket.clone()), &None)
            .await
            .unwrap_err(),
        ResponseError::AddressNotAvailable
    ));
    let resp_ok: Response = Response::from(b"direct-resp");
    resp_ok
        .send(&Some(arc_socket.clone()), &Some(receiver_addr))
        .await
        .unwrap();
    let (n3, _): (usize, SocketAddr) = receiver.recv_from(&mut recv_buf).await.unwrap();
    assert_eq!(&recv_buf[..n3], b"direct-resp");
    let resp_big: Response = Response::from(oversize);
    assert!(matches!(
        resp_big
            .send(&Some(arc_socket), &Some(receiver_addr))
            .await
            .unwrap_err(),
        ResponseError::SendError(_)
    ));
    let panic_default: PanicData = PanicData::default();
    assert_eq!(panic_default.to_string(), "Panic: ");
    let mut panic_msg: PanicData = PanicData::from_message("boom");
    assert_eq!(panic_msg.to_string(), "Panic: boom");
    panic_msg.set_location(Some("mod.rs:1".to_owned()));
    assert_eq!(panic_msg.to_string(), "Panic: boom at mod.rs:1");
    let join_err: JoinError = tokio::spawn(async {
        panic!("join-boom");
    })
    .await
    .unwrap_err();
    let panic_from_join: PanicData = PanicData::from_join_error(join_err);
    assert!(panic_from_join.to_string().contains("Panic:"));
    let server_errors: [ServerError; 4] = [
        ServerError::UdpBind("a".to_owned()),
        ServerError::Unknown("b".to_owned()),
        ServerError::UdpRead("c".to_owned()),
        ServerError::Other("d".to_owned()),
    ];
    for err in server_errors {
        assert!(!err.to_string().is_empty());
    }
    let response_errors: [ResponseError; 4] = [
        ResponseError::SendError("a".to_owned()),
        ResponseError::SocketNotAvailable,
        ResponseError::AddressNotAvailable,
        ResponseError::Unknown,
    ];
    for err in response_errors {
        assert!(!err.to_string().is_empty());
    }
    let request_errors: [RequestError; 3] = [
        RequestError::ReadError("a".to_owned()),
        RequestError::BufferTooSmall,
        RequestError::Unknown,
    ];
    for err in request_errors {
        assert!(!err.to_string().is_empty());
    }
    let default_control: ServerControlHook = ServerControlHook::default();
    default_control.wait().await;
    default_control.shutdown().await;
    let mut all_zeros: Vec<u8> = vec![0u8; 20];
    assert!(ListUtils::remove_trailing_zeros(&mut all_zeros).is_empty());
    let mut chunk_break: Vec<u8> = vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 0, 0, 0, 0, 0, 0, 0, 0];
    assert_eq!(
        ListUtils::remove_trailing_zeros(&mut chunk_break),
        vec![1, 2, 3, 4, 5, 6, 7, 8, 9]
    );
    let mut mixed: Vec<u8> = vec![1, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    assert_eq!(ListUtils::remove_trailing_zeros(&mut mixed), vec![1, 2]);
    let mut empty_vec: Vec<u8> = Vec::new();
    assert!(ListUtils::remove_trailing_zeros(&mut empty_vec).is_empty());
}

#[tokio::test]
async fn test_server_run_all_paths() {
    let bad_ip_cfg: ServerConfig = ServerConfig::new().await;
    bad_ip_cfg.host("203.0.113.1").await;
    bad_ip_cfg.port(0).await;
    let bad_ip_srv: Server = Server::new().await;
    bad_ip_srv.server_config(bad_ip_cfg).await;
    assert!(matches!(
        bad_ip_srv.run().await,
        Err(ServerError::UdpBind(_))
    ));
    let bad_host_cfg: ServerConfig = ServerConfig::new().await;
    bad_host_cfg.host("").await;
    bad_host_cfg.port(0).await;
    let bad_host_srv: Server = Server::new().await;
    bad_host_srv.server_config(bad_host_cfg).await;
    assert!(matches!(
        bad_host_srv.run().await,
        Err(ServerError::UdpBind(_))
    ));
    let localhost_cfg: ServerConfig = ServerConfig::new().await;
    localhost_cfg.host("localhost").await;
    localhost_cfg.port(0).await;
    let localhost_srv: Server = Server::new().await;
    localhost_srv.server_config(localhost_cfg).await;
    let lh_ctrl: ServerControlHook = localhost_srv.run().await.unwrap();
    lh_ctrl.shutdown().await;
    lh_ctrl.wait().await;
    let port: u16 = pick_free_udp_port().await;
    let cfg: ServerConfig = ServerConfig::new().await;
    cfg.host("127.0.0.1").await;
    cfg.port(port).await;
    cfg.buffer_size(65535).await;
    cfg.ttl(64).await;
    let srv: Server = Server::new().await;
    srv.server_config(cfg).await;
    let ctrl: ServerControlHook = srv.run().await.unwrap();
    let client: UdpSocket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let srv_addr: SocketAddr = SocketAddr::from(([127, 0, 0, 1], port));
    client.send_to(b"ignored-empty", srv_addr).await.unwrap();
    sleep(Duration::from_millis(15)).await;
    srv.hook::<AttrEchoHandler>().await;
    let mut buf: [u8; 64] = [0u8; 64];
    client.send_to(b"first", srv_addr).await.unwrap();
    let (n1, _): (usize, SocketAddr) = timeout(Duration::from_secs(2), client.recv_from(&mut buf))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(&buf[..n1], b"first");
    client.send_to(b"with_attr", srv_addr).await.unwrap();
    let (n2, _): (usize, SocketAddr) = timeout(Duration::from_secs(2), client.recv_from(&mut buf))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(&buf[..n2], b"with_attr");
    client.send_to(b"after_attr", srv_addr).await.unwrap();
    let (n3, _): (usize, SocketAddr) = timeout(Duration::from_secs(2), client.recv_from(&mut buf))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(&buf[..n3], b"after_attr");
    for _ in 0..4 {
        client.send_to(b"burst", srv_addr).await.unwrap();
    }
    for _ in 0..4 {
        let (nb, _): (usize, SocketAddr) =
            timeout(Duration::from_secs(2), client.recv_from(&mut buf))
                .await
                .unwrap()
                .unwrap();
        assert_eq!(&buf[..nb], b"burst");
    }
    ctrl.shutdown().await;
    ctrl.wait().await;
    let port_retain: u16 = pick_free_udp_port().await;
    let cfg_retain: ServerConfig = ServerConfig::new().await;
    cfg_retain.host("127.0.0.1").await;
    cfg_retain.port(port_retain).await;
    let srv_retain: Server = Server::new().await;
    srv_retain.server_config(cfg_retain).await;
    srv_retain.hook::<CloneRetainHandler>().await;
    let ctrl_retain: ServerControlHook = srv_retain.run().await.unwrap();
    let addr_retain: SocketAddr = SocketAddr::from(([127, 0, 0, 1], port_retain));
    client.send_to(b"retain", addr_retain).await.unwrap();
    let (nr1, _): (usize, SocketAddr) = timeout(Duration::from_secs(2), client.recv_from(&mut buf))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(&buf[..nr1], b"retain");
    client.send_to(b"release", addr_retain).await.unwrap();
    let (nr2, _): (usize, SocketAddr) = timeout(Duration::from_secs(2), client.recv_from(&mut buf))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(&buf[..nr2], b"release");
    ctrl_retain.shutdown().await;
    ctrl_retain.wait().await;
    let port_pend: u16 = pick_free_udp_port().await;
    let cfg_pend: ServerConfig = ServerConfig::new().await;
    cfg_pend.host("127.0.0.1").await;
    cfg_pend.port(port_pend).await;
    let srv_pend: Server = Server::new().await;
    srv_pend.server_config(cfg_pend).await;
    srv_pend.hook::<PendingEchoHandler>().await;
    let ctrl_pend: ServerControlHook = srv_pend.run().await.unwrap();
    let addr_pend: SocketAddr = SocketAddr::from(([127, 0, 0, 1], port_pend));
    client.send_to(b"pending", addr_pend).await.unwrap();
    let (np, _): (usize, SocketAddr) = timeout(Duration::from_secs(2), client.recv_from(&mut buf))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(&buf[..np], b"pending");
    ctrl_pend.shutdown().await;
    ctrl_pend.wait().await;
    let port_multi: u16 = pick_free_udp_port().await;
    let cfg_multi: ServerConfig = ServerConfig::new().await;
    cfg_multi.host("127.0.0.1").await;
    cfg_multi.port(port_multi).await;
    let srv_multi: Server = Server::new().await;
    srv_multi.server_config(cfg_multi).await;
    srv_multi.hook::<DefaultServerHook>().await;
    srv_multi.hook::<AbortingHandler>().await;
    srv_multi.hook::<SecondStageHandler>().await;
    let ctrl_multi: ServerControlHook = srv_multi.run().await.unwrap();
    let addr_multi: SocketAddr = SocketAddr::from(([127, 0, 0, 1], port_multi));
    let before_hits: usize = SECOND_STAGE_HITS.load(Ordering::Relaxed);
    client.send_to(b"pass", addr_multi).await.unwrap();
    let (nm1, _): (usize, SocketAddr) = timeout(Duration::from_secs(2), client.recv_from(&mut buf))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(&buf[..nm1], b"stage2");
    assert_eq!(SECOND_STAGE_HITS.load(Ordering::Relaxed), before_hits + 1);
    client.send_to(b"abort", addr_multi).await.unwrap();
    let (nm2, _): (usize, SocketAddr) = timeout(Duration::from_secs(2), client.recv_from(&mut buf))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(&buf[..nm2], b"aborted");
    assert_eq!(SECOND_STAGE_HITS.load(Ordering::Relaxed), before_hits + 1);
    ctrl_multi.shutdown().await;
    ctrl_multi.wait().await;
    let port_self_stop: u16 = pick_free_udp_port().await;
    let cfg_self_stop: ServerConfig = ServerConfig::new().await;
    cfg_self_stop.host("127.0.0.1").await;
    cfg_self_stop.port(port_self_stop).await;
    let srv_self_stop: Server = Server::new().await;
    srv_self_stop.server_config(cfg_self_stop).await;
    srv_self_stop.hook::<SelfShutdownHandler>().await;
    let ctrl_self_stop: ServerControlHook = srv_self_stop.run().await.unwrap();
    *SHUTDOWN_CONTROL.lock().unwrap() = Some(ctrl_self_stop.clone());
    let addr_self_stop: SocketAddr = SocketAddr::from(([127, 0, 0, 1], port_self_stop));
    client.send_to(b"stop", addr_self_stop).await.unwrap();
    let (ns, _): (usize, SocketAddr) = timeout(Duration::from_secs(2), client.recv_from(&mut buf))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(&buf[..ns], b"bye");
    ctrl_self_stop.wait().await;
    let notify: Arc<Notify> = RECV_ERR_DONE
        .get_or_init(|| Arc::new(Notify::new()))
        .clone();
    let port_err: u16 = pick_free_udp_port().await;
    let cfg_err: ServerConfig = ServerConfig::new().await;
    cfg_err.host("127.0.0.1").await;
    cfg_err.port(port_err).await;
    let srv_err: Server = Server::new().await;
    srv_err.server_config(cfg_err).await;
    srv_err.hook::<ConnectErrTriggerHandler>().await;
    let ctrl_err: ServerControlHook = srv_err.run().await.unwrap();
    let addr_err: SocketAddr = SocketAddr::from(([127, 0, 0, 1], port_err));
    client.send_to(b"trigger", addr_err).await.unwrap();
    notify.notified().await;
    sleep(Duration::from_millis(25)).await;
    ctrl_err.shutdown().await;
    ctrl_err.wait().await;
    let raw_sock: UdpSocket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let addr_local: SocketAddr = raw_sock.local_addr().unwrap();
    let wrapped_sock: ArcRwLockUdpSocket = ArcRwLockUdpSocket::from_socket(raw_sock);
    let ctx_zc: Context = Context::new(&wrapped_sock, b"zero_copy_udp_packet", addr_local);
    assert_eq!(ctx_zc.with_request(|req: &[u8]| req.len()), 20);
    assert!(ctx_zc.with_request(|req: &[u8]| req == b"zero_copy_udp_packet"));
    let peer_raw: UdpSocket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let peer_addr: SocketAddr = peer_raw.local_addr().unwrap();
    let peer_sock: ArcRwLockUdpSocket = ArcRwLockUdpSocket::from_socket(peer_raw);
    assert_eq!(
        wrapped_sock
            .try_send_vectored_to(&[], peer_addr)
            .await
            .unwrap(),
        0
    );
    let sent_small: usize = wrapped_sock
        .try_send_vectored_to(&[b"hdr:", b"payload"], peer_addr)
        .await
        .unwrap();
    assert_eq!(sent_small, 11);
    sleep(Duration::from_millis(10)).await;
    let mut h_buf: [u8; 4] = [0u8; 4];
    let mut b_buf: [u8; 16] = [0u8; 16];
    let mut extra_buf: [u8; 4] = [0u8; 4];
    let (n_sc, from_addr): (usize, SocketAddr) = peer_sock
        .try_recv_scatter_from(&mut [&mut h_buf, &mut b_buf, &mut extra_buf])
        .await
        .unwrap();
    assert_eq!(n_sc, 11);
    assert_eq!(from_addr, addr_local);
    assert_eq!(&h_buf, b"hdr:");
    assert_eq!(&b_buf[..7], b"payload");
    let big_part_a: Vec<u8> = vec![b'A'; 900];
    let big_part_b: Vec<u8> = vec![b'B'; 900];
    let sent_big: usize = wrapped_sock
        .try_send_vectored_to(&[big_part_a.as_slice(), big_part_b.as_slice()], peer_addr)
        .await
        .unwrap();
    assert_eq!(sent_big, 1800);
    let mut big_r0: Vec<u8> = vec![0u8; 1000];
    let mut big_r1: Vec<u8> = vec![0u8; 1000];
    let mut big_r2: Vec<u8> = vec![0u8; 100];
    let (n_big, _): (usize, SocketAddr) = peer_sock
        .try_recv_scatter_from(&mut [&mut big_r0, &mut big_r1, &mut big_r2])
        .await
        .unwrap();
    assert_eq!(n_big, 1800);
    assert!(big_r0[..900].iter().all(|&b: &u8| b == b'A'));
    assert!(big_r0[900..1000].iter().all(|&b: &u8| b == b'B'));
    assert!(big_r1[..800].iter().all(|&b: &u8| b == b'B'));
    wrapped_sock
        .try_send_vectored_to(&[b"single_fast"], peer_addr)
        .await
        .unwrap();
    sleep(Duration::from_millis(10)).await;
    let mut s_buf: [u8; 16] = [0u8; 16];
    let (n_s1, _): (usize, SocketAddr) = peer_sock
        .try_recv_scatter_from(&mut [&mut s_buf])
        .await
        .unwrap();
    assert_eq!(&s_buf[..n_s1], b"single_fast");
    let sender_async: ArcRwLockUdpSocket = wrapped_sock.clone();
    let async_task: JoinHandle<()> = tokio::spawn(async move {
        sleep(Duration::from_millis(10)).await;
        let _: usize = sender_async
            .try_send_vectored_to(&[b"a_", b"b"], peer_addr)
            .await
            .unwrap();
        sleep(Duration::from_millis(10)).await;
        let _: usize = sender_async
            .try_send_vectored_to(&[b"s_wait"], peer_addr)
            .await
            .unwrap();
    });
    let mut a0: [u8; 2] = [0u8; 2];
    let mut a1: [u8; 4] = [0u8; 4];
    let (n_a, _): (usize, SocketAddr) = peer_sock
        .try_recv_scatter_from(&mut [&mut a0, &mut a1])
        .await
        .unwrap();
    assert_eq!(n_a, 3);
    assert_eq!(&a0, b"a_");
    assert_eq!(&a1[..1], b"b");
    let mut sw: [u8; 16] = [0u8; 16];
    let (n_sw, _): (usize, SocketAddr) = peer_sock
        .try_recv_scatter_from(&mut [&mut sw])
        .await
        .unwrap();
    assert_eq!(&sw[..n_sw], b"s_wait");
    async_task.await.unwrap();
    let bad_ipv6_dest: SocketAddr = "[::1]:9".parse().unwrap();
    assert!(
        wrapped_sock
            .try_send_vectored_to(&[b"fail"], bad_ipv6_dest)
            .await
            .is_err()
    );
}
