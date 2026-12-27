use super::*;

#[test]
fn test_read_after_wouldblock_continues_a_full_first_chunk_until_eof() {
    let runtime: Runtime = Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {
        let listener: TcpListener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut client: TcpStream = TcpStream::connect(listener.local_addr().unwrap())
            .await
            .unwrap();
        let (mut server, _): (TcpStream, SocketAddr) = listener.accept().await.unwrap();
        let mut request: Pin<Box<dyn Future<Output = Result<Vec<u8>, ServerError>> + '_>> =
            Box::pin(Server::read_raw_stream(&mut server, 1));
        let mut context: task::Context<'_> = task::Context::from_waker(Waker::noop());
        assert!(request.as_mut().poll(&mut context).is_pending());
        client.write_all(b"xy").await.unwrap();
        client.shutdown().await.unwrap();
        let received: Vec<u8> = request.await.unwrap();
        assert_eq!(received, b"xy");
    });
}

#[test]
fn test_read_after_wouldblock_returns_short_first_chunk() {
    let runtime: Runtime = Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {
        let listener: TcpListener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr: SocketAddr = listener.local_addr().unwrap();
        let mut client: TcpStream = TcpStream::connect(addr).await.unwrap();
        let (server, _): (TcpStream, SocketAddr) = listener.accept().await.unwrap();
        let server_std: net::TcpStream = server.into_std().unwrap();
        let readiness_std: net::TcpStream = server_std.try_clone().unwrap();
        let mut server: TcpStream = TcpStream::from_std(server_std).unwrap();
        let readiness_stream: TcpStream = TcpStream::from_std(readiness_std).unwrap();
        let buffer_size: usize = 64;
        let mut read_future: Pin<Box<dyn Future<Output = Result<Vec<u8>, ServerError>> + '_>> =
            Box::pin(Server::read_raw_stream(&mut server, buffer_size));
        let waker: &'static Waker = Waker::noop();
        let mut context: task::Context<'_> = task::Context::from_waker(waker);
        let before_write: Poll<Result<Vec<u8>, ServerError>> =
            read_future.as_mut().poll(&mut context);
        assert!(before_write.is_pending());
        let _: () = client.write_all(b"x").await.unwrap();
        readiness_stream.readable().await.unwrap();
        let after_write: Poll<Result<Vec<u8>, ServerError>> =
            read_future.as_mut().poll(&mut context);
        match after_write {
            Poll::Ready(Ok(payload)) => assert_eq!(payload, b"x"),
            Poll::Ready(Err(error)) => panic!("unexpected read error: {error}"),
            Poll::Pending => panic!("short first chunk did not complete the read"),
        }
    });
}

#[test]
fn test_try_send_vectored_stack_and_heap_paths() {
    let runtime: Runtime = Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {
        let listener: TcpListener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr: SocketAddr = listener.local_addr().unwrap();
        let client: TcpStream = TcpStream::connect(addr).await.unwrap();
        let (mut server, _): (TcpStream, SocketAddr) = listener.accept().await.unwrap();
        let stream: ArcRwLockStream = ArcRwLockStream::from_stream(client);
        stream.try_send_vectored(&[b"", b""]).await.unwrap();
        let empty_many: [&[u8]; 18] = [b""; 18];
        stream.try_send_vectored(&empty_many).await.unwrap();
        let stack_slices: [&[u8]; 4] = [b"ab", b"", b"cd", b"ef"];
        stream.try_send_vectored(&stack_slices).await.unwrap();
        let hold_s: ArcRwLockStream = stream.clone();
        let holder: JoinHandle<()> = tokio::spawn(async move {
            let _r: RwLockReadGuard<'_, TcpStream> = hold_s.read().await;
            sleep(Duration::from_millis(15)).await;
        });
        sleep(Duration::from_millis(4)).await;
        let heap_slices: [&[u8]; 18] = [
            b"0", b"1", b"2", b"3", b"4", b"5", b"6", b"7", b"8", b"9", b"a", b"b", b"c", b"d",
            b"e", b"f", b"", b"g",
        ];
        stream.try_send_vectored(&heap_slices).await.unwrap();
        holder.await.unwrap();
        let big_x: Vec<u8> = vec![b'x'; 1024 * 1024];
        let big_y: Vec<u8> = vec![b'y'; 1024 * 1024];
        let reader: JoinHandle<Vec<u8>> = tokio::spawn(async move {
            sleep(Duration::from_millis(10)).await;
            let mut buf: Vec<u8> = Vec::new();
            let _: usize = server.read_to_end(&mut buf).await.unwrap();
            buf
        });
        stream
            .try_send_vectored(&[big_x.as_slice(), big_y.as_slice()])
            .await
            .unwrap();
        stream.try_shutdown().await.unwrap();
        let received: Vec<u8> = reader.await.unwrap();
        assert_eq!(received.len(), 23 + big_x.len() + big_y.len());
        assert!(received.starts_with(b"abcdef0123456789abcdefg"));
        let mut ctx_unique: Context = Context::new();
        ctx_unique.rebind_connection(stream.clone(), b"unique-req");
        assert_eq!(ctx_unique.get_request().await, b"unique-req");
        let _shared_ref: Context = ctx_unique.clone();
        ctx_unique.rebind_connection(stream, b"shared-req");
        assert_eq!(ctx_unique.get_request().await, b"shared-req");
    });
}

#[test]
fn test_simd_trailing_zeros_socket_addr_formats_and_contended_flush_r90() {
    let mut padded: Vec<u8> = vec![0u8; 200];
    padded[0] = 1;
    padded[9] = 9;
    assert_eq!(ListUtils::remove_trailing_zeros(&mut padded).len(), 10);
    let mut near_end: Vec<u8> = vec![0u8; 80];
    near_end[70] = 7;
    assert_eq!(ListUtils::remove_trailing_zeros(&mut near_end).len(), 71);
    let mut all_zero_128: Vec<u8> = vec![0u8; 128];
    assert!(ListUtils::remove_trailing_zeros(&mut all_zero_128).is_empty());
    let mut all_zero_32: Vec<u8> = vec![0u8; 32];
    assert!(ListUtils::remove_trailing_zeros(&mut all_zero_32).is_empty());
    assert_eq!(Server::get_bind_addr("127.0.0.1", 0), "127.0.0.1:0");
    assert_eq!(Server::get_bind_addr("127.0.0.1", 42), "127.0.0.1:42");
    assert_eq!(Server::get_bind_addr("127.0.0.1", 8080), "127.0.0.1:8080");
    assert_eq!(Server::get_bind_addr("127.0.0.1", 65535), "127.0.0.1:65535");
    let runtime: Runtime = Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {
        let listener: TcpListener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr: SocketAddr = listener.local_addr().unwrap();
        let client: TcpStream = TcpStream::connect(addr).await.unwrap();
        let (server, _): (TcpStream, SocketAddr) = listener.accept().await.unwrap();
        let v4_addr: SocketAddr = SocketAddr::from(([10u8, 20, 128, 1], 65000));
        let v4_stream: ArcRwLockStream = ArcRwLockStream::from_stream_with_addr(client, v4_addr);
        let ctx_v4: Context = Context::from(v4_stream.clone());
        assert_eq!(
            ctx_v4.try_get_socket_addr_string().await.as_deref(),
            Some("10.20.128.1:65000")
        );
        let v6_addr: SocketAddr = SocketAddr::from(([0u16, 0, 0, 0, 0, 0, 0, 1], 8080));
        let v6_stream: ArcRwLockStream = ArcRwLockStream::from_stream_with_addr(server, v6_addr);
        let ctx_v6: Context = Context::from(v6_stream);
        assert_eq!(
            ctx_v6.try_get_socket_addr_string().await.as_deref(),
            Some("[::1]:8080")
        );
        let hold_s: ArcRwLockStream = v4_stream.clone();
        let holder: JoinHandle<()> = tokio::spawn(async move {
            let held_w: RwLockWriteGuard<'_, TcpStream> = hold_s.write().await;
            sleep(Duration::from_millis(25)).await;
            drop(held_w);
        });
        sleep(Duration::from_millis(5)).await;
        ctx_v4.try_flush().await.unwrap();
        holder.await.unwrap();
    });
}

#[test]
fn test_ipv6_socket_addr_rfc5952_and_pair_lut_ascii_r93() {
    assert_eq!(Server::get_bind_addr("127.0.0.1", 0), "127.0.0.1:0");
    assert_eq!(Server::get_bind_addr("127.0.0.1", 9), "127.0.0.1:9");
    assert_eq!(Server::get_bind_addr("127.0.0.1", 42), "127.0.0.1:42");
    assert_eq!(Server::get_bind_addr("127.0.0.1", 443), "127.0.0.1:443");
    assert_eq!(Server::get_bind_addr("127.0.0.1", 8080), "127.0.0.1:8080");
    assert_eq!(Server::get_bind_addr("127.0.0.1", 65535), "127.0.0.1:65535");
    let runtime: Runtime = Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {
        let listener: TcpListener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr: SocketAddr = listener.local_addr().unwrap();
        let client: TcpStream = TcpStream::connect(addr).await.unwrap();
        let (_server, _): (TcpStream, SocketAddr) = listener.accept().await.unwrap();
        let cases: [SocketAddr; 11] = [
            SocketAddr::V6(net::SocketAddrV6::new(
                Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 0),
                80,
                0,
                0,
            )),
            SocketAddr::V6(net::SocketAddrV6::new(
                Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 1),
                8080,
                0,
                0,
            )),
            SocketAddr::V6(net::SocketAddrV6::new(
                Ipv6Addr::new(0, 0, 0, 0, 0, 0xFFFF, 0xC0A8, 0x0105),
                443,
                0,
                0,
            )),
            SocketAddr::V6(net::SocketAddrV6::new(
                Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0xC000, 0x0201),
                80,
                0,
                0,
            )),
            SocketAddr::V6(net::SocketAddrV6::new(
                Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 2),
                80,
                0,
                0,
            )),
            SocketAddr::V6(net::SocketAddrV6::new(
                Ipv6Addr::new(0x2001, 0x0db8, 0, 0, 0, 0xff00, 0x0042, 0x8329),
                44321,
                0,
                0,
            )),
            SocketAddr::V6(net::SocketAddrV6::new(
                Ipv6Addr::new(0x2001, 0x0db8, 0, 1, 2, 3, 4, 5),
                80,
                0,
                0,
            )),
            SocketAddr::V6(net::SocketAddrV6::new(
                Ipv6Addr::new(0x2001, 0x0db8, 0, 0, 1, 0, 0, 0),
                80,
                0,
                0,
            )),
            SocketAddr::V6(net::SocketAddrV6::new(
                Ipv6Addr::new(1, 2, 3, 4, 5, 6, 0, 0),
                80,
                0,
                0,
            )),
            SocketAddr::V6(net::SocketAddrV6::new(
                Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 1),
                80,
                0,
                7,
            )),
            SocketAddr::from(([1u8, 12, 123, 255], 5)),
        ];
        let base_std: net::TcpStream = client.into_std().unwrap();
        for case in cases {
            let cloned_std: net::TcpStream = base_std.try_clone().unwrap();
            let tokio_s: TcpStream = TcpStream::from_std(cloned_std).unwrap();
            let stream: ArcRwLockStream = ArcRwLockStream::from_stream_with_addr(tokio_s, case);
            let ctx: Context = Context::from(stream);
            assert_eq!(ctx.get_socket_addr_string().await, case.to_string());
        }
    });
}
