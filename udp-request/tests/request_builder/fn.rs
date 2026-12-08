use super::*;

#[test]
fn test_udp_request_roundtrip_reuse_and_hostname() {
    let server_socket: UdpSocket = UdpSocket::bind("127.0.0.1:0").unwrap();
    let port: usize = server_socket.local_addr().unwrap().port() as usize;
    let server: JoinHandle<()> = spawn(move || {
        let mut buf: [u8; 1024] = [0u8; 1024];
        for _ in 0..5 {
            let (n, peer): (usize, SocketAddr) = server_socket.recv_from(&mut buf).unwrap();
            let mut reply: Vec<u8> = b"echo:".to_vec();
            reply.extend_from_slice(&buf[..n]);
            let _: Result<usize, _> = server_socket.send_to(&reply, peer);
        }
    });
    let mut req: BoxRequestTrait = RequestBuilder::new()
        .host("127.0.0.1")
        .port(port)
        .timeout(500)
        .buffer(128)
        .build();
    let first: BoxResponseTrait = req.send(b"one").unwrap();
    assert_eq!(first.text(), "echo:one");
    assert_eq!(first.binary(), b"echo:one".to_vec());
    let second: BoxResponseTrait = req.send(b"two").unwrap();
    assert_eq!(second.text(), "echo:two");
    let mut host_req: BoxRequestTrait = RequestBuilder::new()
        .host("localhost")
        .port(port)
        .buffer(64)
        .build();
    let third: BoxResponseTrait = host_req.send(b"three").unwrap();
    assert_eq!(third.text(), "echo:three");
    let mut zero_buf_req: BoxRequestTrait = RequestBuilder::new()
        .host("127.0.0.1")
        .port(port)
        .buffer(0)
        .build();
    let fourth: BoxResponseTrait = zero_buf_req.send(b"four").unwrap();
    assert!(fourth.binary().is_empty());
    let long_payload: Vec<u8> = vec![b'a'; 80];
    let fifth: BoxResponseTrait = req.send(&long_payload).unwrap();
    let expected_fifth: String = format!("echo:{}", "a".repeat(80));
    assert_eq!(fifth.text(), expected_fifth);
    assert_eq!(fifth.binary(), expected_fifth.as_bytes().to_vec());
    server.join().unwrap();
}

#[test]
fn test_udp_request_errors_clone_and_timeout() {
    let silent_socket: UdpSocket = UdpSocket::bind("127.0.0.1:0").unwrap();
    let port: usize = silent_socket.local_addr().unwrap().port() as usize;
    let mut timeout_req: BoxRequestTrait = RequestBuilder::new()
        .host("127.0.0.1")
        .port(port)
        .timeout(25)
        .buffer(64)
        .build();
    let timed_out: BoxResponseTrait = timeout_req.send(b"quiet").unwrap();
    assert!(timed_out.binary().is_empty());
    let mut bad_timeout_req: BoxRequestTrait = RequestBuilder::new()
        .host("127.0.0.1")
        .port(port)
        .timeout(0)
        .build();
    assert!(matches!(
        bad_timeout_req.send(b"zero").unwrap_err(),
        RequestError::SetReadTimeoutError
    ));
    let mut bad_host_req: BoxRequestTrait = RequestBuilder::new().host("").port(port).build();
    assert!(matches!(
        bad_host_req.send(b"fail").unwrap_err(),
        RequestError::UdpSocketConnectError
    ));
    let mut oversize_req: BoxRequestTrait = RequestBuilder::new()
        .host("127.0.0.1")
        .port(port)
        .timeout(100)
        .build();
    let huge: Vec<u8> = vec![0u8; 70_000];
    let send_err: RequestError = oversize_req.send(&huge).unwrap_err();
    assert!(matches!(send_err, RequestError::SendResponseError(_)));
    let cloned_builder: RequestBuilder = RequestBuilder::new().clone();
    assert!(format!("{cloned_builder:?}").contains("RequestBuilder"));
    drop(silent_socket);
}

#[test]
fn test_udp_response_traits_and_error_display() {
    let bin: Vec<u8> = <Vec<u8> as ResponseTrait>::from(b"udp-bin");
    assert_eq!(bin.binary(), b"udp-bin".to_vec());
    assert_eq!(bin.text(), "udp-bin");
    let txt: String = <String as ResponseTrait>::from(b"udp-txt");
    assert_eq!(txt.text(), "udp-txt");
    assert_eq!(txt.binary(), b"udp-txt".to_vec());
    let errors: [RequestError; 9] = [
        RequestError::InvalidUrl,
        RequestError::UdpSocketCreateError,
        RequestError::UdpSocketConnectError,
        RequestError::RequestError,
        RequestError::ReadConnectionError,
        RequestError::SetReadTimeoutError,
        RequestError::SetWriteTimeoutError,
        RequestError::ReadResponseError,
        RequestError::SendResponseError("boom".to_owned()),
    ];
    for err in errors {
        assert!(!err.to_string().is_empty());
    }
}

#[test]
fn test_thread_request() {
    let server_socket: UdpSocket = UdpSocket::bind("127.0.0.1:0").unwrap();
    let port: usize = server_socket.local_addr().unwrap().port() as usize;
    let num_threads: usize = 4;
    let server: JoinHandle<()> = spawn(move || {
        let mut buf: [u8; 64] = [0u8; 64];
        for _ in 0..num_threads {
            let (_, peer): (usize, SocketAddr) = server_socket.recv_from(&mut buf).unwrap();
            let _: Result<usize, _> = server_socket.send_to(b"pong", peer);
        }
    });
    let mut handles: Vec<JoinHandle<()>> = Vec::new();
    let request_builder: Arc<Mutex<BoxRequestTrait>> = Arc::new(Mutex::new(
        RequestBuilder::new()
            .host("127.0.0.1")
            .port(port)
            .timeout(500)
            .buffer(1_024)
            .build(),
    ));
    for _ in 0..num_threads {
        let request_builder: Arc<Mutex<BoxRequestTrait>> = Arc::clone(&request_builder);
        let handle: JoinHandle<()> = spawn(move || {
            let mut guard: MutexGuard<'_, BoxRequestTrait> = request_builder.lock().unwrap();
            let start_time: Instant = Instant::now();
            let response: BoxResponseTrait = guard.send(b"test").unwrap();
            let _: Duration = start_time.elapsed();
            assert_eq!(response.text(), "pong");
        });
        handles.push(handle);
    }
    for handle in handles {
        handle.join().unwrap();
    }
    server.join().unwrap();
}
