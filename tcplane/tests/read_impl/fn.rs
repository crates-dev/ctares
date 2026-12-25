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
        let empty_many: [&[u8]; 18] = [b""; 18];
        stream.try_send_vectored(&empty_many).await.unwrap();
        let stack_slices: [&[u8]; 4] = [b"ab", b"", b"cd", b"ef"];
        stream.try_send_vectored(&stack_slices).await.unwrap();
        let heap_slices: [&[u8]; 18] = [
            b"0", b"1", b"2", b"3", b"4", b"5", b"6", b"7", b"8", b"9", b"a", b"b", b"c", b"d",
            b"e", b"f", b"", b"g",
        ];
        stream.try_send_vectored(&heap_slices).await.unwrap();
        stream.try_shutdown().await.unwrap();
        let mut received: Vec<u8> = Vec::new();
        let _: usize = server.read_to_end(&mut received).await.unwrap();
        assert_eq!(received, b"abcdef0123456789abcdefg");
    });
}
