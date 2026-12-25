use super::*;

#[test]
fn test_tcp_request_roundtrip_small_and_large_payloads() {
    let listener: TcpListener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port: usize = listener.local_addr().unwrap().port() as usize;
    let server: JoinHandle<()> = spawn(move || {
        for idx in 0..5usize {
            let (mut stream, _): (TcpStream, _) = listener.accept().unwrap();
            let mut req: Vec<u8> = Vec::new();
            let mut buf: [u8; 2048] = [0u8; 2048];
            loop {
                let n: usize = stream.read(&mut buf).unwrap();
                if n == 0 {
                    break;
                }
                req.extend_from_slice(&buf[..n]);
                if req.ends_with(b"\r\n\r\n") {
                    break;
                }
            }
            let payload_len: usize = req.len().saturating_sub(4);
            let reply: String = if idx == 4 {
                format!("len={payload_len};{}", "z".repeat(80))
            } else {
                format!("len={payload_len};ok-extra-chunk-data")
            };
            let _: Result<(), _> = stream.write_all(reply.as_bytes());
            let _: Result<(), _> = stream.shutdown(Shutdown::Write);
        }
    });
    let mut small_req: BoxRequestTrait = RequestBuilder::new()
        .host("127.0.0.1")
        .port(port)
        .timeout(2000)
        .buffer(8)
        .build();
    let small_resp: BoxResponseTrait = small_req.send(b"hello").unwrap();
    assert_eq!(small_resp.text(), "len=5;ok-extra-chunk-data");
    assert_eq!(small_resp.binary(), b"len=5;ok-extra-chunk-data".to_vec());
    let mut smaller_buf_req: BoxRequestTrait = RequestBuilder::new()
        .host("localhost")
        .port(port)
        .buffer(4)
        .build();
    let host_resp: BoxResponseTrait = smaller_buf_req.send(b"hi").unwrap();
    assert_eq!(host_resp.text(), "len=2;ok-extra-chunk-data");
    let large_payload: Vec<u8> = vec![b'x'; 5000];
    let mut large_req: BoxRequestTrait = RequestBuilder::new()
        .host("127.0.0.1")
        .port(port)
        .buffer(4096)
        .build();
    let large_resp: BoxResponseTrait = large_req.send(&large_payload).unwrap();
    assert_eq!(large_resp.text(), "len=5000;ok-extra-chunk-data");
    let mut zero_buf_req: BoxRequestTrait = RequestBuilder::new()
        .host("127.0.0.1")
        .port(port)
        .buffer(0)
        .build();
    let zero_resp: BoxResponseTrait = zero_buf_req.send(b"zero").unwrap();
    assert!(zero_resp.binary().is_empty());
    let mut big_reply_req: BoxRequestTrait = RequestBuilder::new()
        .host("127.0.0.1")
        .port(port)
        .buffer(256)
        .build();
    let big_resp: BoxResponseTrait = big_reply_req.send(b"big").unwrap();
    let expected_big: String = format!("len=3;{}", "z".repeat(80));
    assert_eq!(big_resp.text(), expected_big);
    assert_eq!(big_resp.binary(), expected_big.as_bytes().to_vec());
    server.join().unwrap();
}

#[test]
fn test_tcp_request_edge_cases_and_errors() {
    let listener: TcpListener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port: usize = listener.local_addr().unwrap().port() as usize;
    let server: JoinHandle<()> = spawn(move || {
        let (stream_eof, _): (TcpStream, _) = listener.accept().unwrap();
        drop(stream_eof);
        let (mut stream_partial_timeout, _): (TcpStream, _) = listener.accept().unwrap();
        let _: Result<(), _> = stream_partial_timeout.write_all(b"part");
        sleep(Duration::from_millis(80));
        drop(stream_partial_timeout);
        let (mut stream_split, _): (TcpStream, _) = listener.accept().unwrap();
        let _: Result<(), _> = stream_split.write_all(b"hi");
        sleep(Duration::from_millis(15));
        let _: Result<(), _> = stream_split.write_all(b"-there");
        let _: Result<(), _> = stream_split.shutdown(Shutdown::Write);
        let (stream_zero_timeout, _): (TcpStream, _) = listener.accept().unwrap();
        drop(stream_zero_timeout);
        let (stream_drop_large, _): (TcpStream, _) = listener.accept().unwrap();
        drop(stream_drop_large);
    });
    let mut eof_req: BoxRequestTrait = RequestBuilder::new()
        .host("127.0.0.1")
        .port(port)
        .timeout(500)
        .buffer(64)
        .build();
    let eof_resp: BoxResponseTrait = eof_req.send(b"eof").unwrap();
    assert!(eof_resp.binary().is_empty());
    let mut timeout_req: BoxRequestTrait = RequestBuilder::new()
        .host("127.0.0.1")
        .port(port)
        .timeout(30)
        .buffer(4)
        .build();
    let partial_resp: BoxResponseTrait = timeout_req.send(b"slow").unwrap();
    assert_eq!(partial_resp.text(), "part");
    let mut split_req: BoxRequestTrait = RequestBuilder::new()
        .host("127.0.0.1")
        .port(port)
        .timeout(500)
        .buffer(64)
        .build();
    let split_resp: BoxResponseTrait = split_req.send(b"split").unwrap();
    assert_eq!(split_resp.text(), "hi-there");
    let mut bad_timeout_req: BoxRequestTrait = RequestBuilder::new()
        .host("127.0.0.1")
        .port(port)
        .timeout(0)
        .build();
    assert!(matches!(
        bad_timeout_req.send(b"bad").unwrap_err(),
        RequestError::TcpStreamConnectError
    ));
    let huge_payload: Vec<u8> = vec![b'a'; 8 * 1024 * 1024];
    let mut write_err_req: BoxRequestTrait = RequestBuilder::new()
        .host("127.0.0.1")
        .port(port)
        .timeout(500)
        .build();
    let write_res: Result<BoxResponseTrait, RequestError> = write_err_req.send(&huge_payload);
    assert!(matches!(write_res.unwrap_err(), RequestError::RequestError));
    let mut closed_req: BoxRequestTrait = RequestBuilder::new().host("127.0.0.1").port(1).build();
    assert!(matches!(
        closed_req.send(b"fail").unwrap_err(),
        RequestError::TcpStreamConnectError
    ));
    let mut bad_host_req: BoxRequestTrait = RequestBuilder::new().host("").port(port).build();
    assert!(matches!(
        bad_host_req.send(b"fail").unwrap_err(),
        RequestError::TcpStreamConnectError
    ));
    server.join().unwrap();
}

#[test]
fn test_tcp_response_traits_and_error_display() {
    let bin: Vec<u8> = <Vec<u8> as ResponseTrait>::from(b"binary-data");
    assert_eq!(bin.binary(), b"binary-data".to_vec());
    assert_eq!(bin.text(), "binary-data");
    let txt: String = <String as ResponseTrait>::from(b"text-data");
    assert_eq!(txt.text(), "text-data");
    assert_eq!(txt.binary(), b"text-data".to_vec());
    let errors: [RequestError; 7] = [
        RequestError::InvalidUrl,
        RequestError::TcpStreamConnectError,
        RequestError::RequestError,
        RequestError::ReadConnectionError,
        RequestError::SetReadTimeoutError,
        RequestError::SetWriteTimeoutError,
        RequestError::ReadResponseError,
    ];
    for err in errors {
        assert!(!err.to_string().is_empty());
    }
}

#[test]
fn test_thread_request() {
    let listener: TcpListener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port: usize = listener.local_addr().unwrap().port() as usize;
    let num_threads: usize = 4;
    let server: JoinHandle<()> = spawn(move || {
        for _ in 0..num_threads {
            let (mut stream, _): (TcpStream, _) = listener.accept().unwrap();
            let mut buf: [u8; 64] = [0u8; 64];
            let _: Result<usize, _> = stream.read(&mut buf);
            let _: Result<(), _> = stream.write_all(b"pong");
            let _: Result<(), _> = stream.shutdown(Shutdown::Write);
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
            let response: BoxResponseTrait = guard.send(b"tcp send").unwrap();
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

#[test]
fn test_write_vectored_all_partial_interrupted_zero_and_large_tcp_frame() {
    struct MockVectoredWriter {
        out: Vec<u8>,
        max_per_call: usize,
        interrupt_once: bool,
        fail_zero: bool,
        fail_broken_pipe: bool,
    }
    impl Write for MockVectoredWriter {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.write_vectored(&[IoSlice::new(buf)])
        }
        fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
            if self.interrupt_once {
                self.interrupt_once = false;
                return Err(io::Error::new(ErrorKind::Interrupted, "retry"));
            }
            if self.fail_broken_pipe {
                return Err(io::Error::new(ErrorKind::BrokenPipe, "broken"));
            }
            if self.fail_zero {
                return Ok(0);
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
            Ok(written)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    for step in [1usize, 2, 3, 5, 7, 16] {
        let mut mock: MockVectoredWriter = MockVectoredWriter {
            out: Vec::new(),
            max_per_call: step,
            interrupt_once: true,
            fail_zero: false,
            fail_broken_pipe: false,
        };
        let mut slices: [IoSlice<'_>; 4] = [
            IoSlice::new(b""),
            IoSlice::new(b"hello-"),
            IoSlice::new(b""),
            IoSlice::new(b"world\r\n\r\n"),
        ];
        RequestBuilder::write_vectored_all(&mut mock, &mut slices).unwrap();
        assert_eq!(mock.out, b"hello-world\r\n\r\n");
    }
    let mut mock_zero: MockVectoredWriter = MockVectoredWriter {
        out: Vec::new(),
        max_per_call: 4,
        interrupt_once: false,
        fail_zero: true,
        fail_broken_pipe: false,
    };
    let mut one_slice: [IoSlice<'_>; 1] = [IoSlice::new(b"abc")];
    assert_eq!(
        RequestBuilder::write_vectored_all(&mut mock_zero, &mut one_slice)
            .unwrap_err()
            .kind(),
        ErrorKind::WriteZero
    );
    let mut mock_err: MockVectoredWriter = MockVectoredWriter {
        out: Vec::new(),
        max_per_call: 4,
        interrupt_once: false,
        fail_zero: false,
        fail_broken_pipe: true,
    };
    let mut err_slice: [IoSlice<'_>; 1] = [IoSlice::new(b"abc")];
    assert_eq!(
        RequestBuilder::write_vectored_all(&mut mock_err, &mut err_slice)
            .unwrap_err()
            .kind(),
        ErrorKind::BrokenPipe
    );
    let mut mock_empty: MockVectoredWriter = MockVectoredWriter {
        out: Vec::new(),
        max_per_call: 4,
        interrupt_once: false,
        fail_zero: false,
        fail_broken_pipe: false,
    };
    let mut empty_slices: [IoSlice<'_>; 2] = [IoSlice::new(b""), IoSlice::new(b"")];
    RequestBuilder::write_vectored_all(&mut mock_empty, &mut empty_slices).unwrap();
    assert!(mock_empty.out.is_empty());
    let listener: TcpListener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port: usize = listener.local_addr().unwrap().port() as usize;
    let big_payload: Vec<u8> = vec![b'V'; 12_288];
    let expected_len: usize = big_payload.len() + 4;
    let server: JoinHandle<Vec<u8>> = spawn(move || {
        let (mut stream, _): (TcpStream, _) = listener.accept().unwrap();
        let mut received: Vec<u8> = Vec::with_capacity(expected_len);
        let mut chunk: [u8; 4096] = [0u8; 4096];
        while received.len() < expected_len {
            let n: usize = stream.read(&mut chunk).unwrap();
            if n == 0 {
                break;
            }
            received.extend_from_slice(&chunk[..n]);
        }
        let _: Result<(), _> = stream.write_all(b"vectored-ok");
        let _: Result<(), _> = stream.shutdown(Shutdown::Write);
        received
    });
    let mut client: BoxRequestTrait = RequestBuilder::new()
        .host("127.0.0.1")
        .port(port)
        .timeout(2_000)
        .buffer(1_024)
        .build();
    let resp: BoxResponseTrait = client.send(&big_payload).unwrap();
    assert_eq!(resp.text(), "vectored-ok");
    let got: Vec<u8> = server.join().unwrap();
    assert_eq!(got.len(), expected_len);
    assert!(got.ends_with(b"\r\n\r\n"));
}
