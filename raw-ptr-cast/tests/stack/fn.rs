use super::*;

#[test]
fn stack_buf_push_extend_slice_and_drop() {
    let mut bytes: StackBuf<u8, 8> = StackBuf::default();
    assert!(bytes.is_empty());
    assert_eq!(bytes.len(), 0);
    assert_eq!(bytes.capacity(), 8);
    assert!(bytes.try_extend_from_slice(&[]));
    assert!(bytes.try_extend_from_slice(b"abc"));
    assert_eq!(bytes.as_slice(), b"abc");
    bytes.as_mut_slice()[0] = b'A';
    assert_eq!(bytes.as_slice(), b"Abc");
    assert!(!bytes.try_extend_from_slice(b"123456"));
    assert!(bytes.try_extend_from_slice(b"12345"));
    assert_eq!(bytes.len(), 8);
    assert_eq!(bytes.try_push(b'z'), Err(b'z'));
    bytes.clear();
    assert!(bytes.is_empty());
    let drops: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    struct DropToken(Arc<AtomicUsize>);
    impl Drop for DropToken {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
    {
        let mut tokens: StackBuf<DropToken, 2> = StackBuf::new();
        assert!(tokens.try_push(DropToken(Arc::clone(&drops))).is_ok());
        assert!(tokens.try_push(DropToken(Arc::clone(&drops))).is_ok());
        assert!(tokens.try_push(DropToken(Arc::clone(&drops))).is_err());
        assert_eq!(drops.load(Ordering::SeqCst), 1);
    }
    assert_eq!(drops.load(Ordering::SeqCst), 3);
}
