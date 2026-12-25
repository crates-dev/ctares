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
    let uninit_all: &mut [MaybeUninit<u8>] = bytes.as_uninit_slice_mut();
    uninit_all[0].write(b'x');
    uninit_all[1].write(b'y');
    unsafe {
        bytes.set_len(2);
    }
    assert_eq!(bytes.as_slice(), b"xy");
    let spare: &mut [MaybeUninit<u8>] = bytes.spare_capacity_mut();
    assert_eq!(spare.len(), 6);
    spare[0].write(b'z');
    unsafe {
        bytes.set_len(3);
    }
    assert_eq!(bytes.as_slice(), b"xyz");
    bytes.truncate(10);
    assert_eq!(bytes.len(), 3);
    bytes.truncate(1);
    assert_eq!(bytes.as_slice(), b"x");
    let drops: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    struct DropToken(Arc<AtomicUsize>);
    impl Drop for DropToken {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
    {
        let mut tokens: StackBuf<DropToken, 3> = StackBuf::new();
        assert!(tokens.try_push(DropToken(Arc::clone(&drops))).is_ok());
        assert!(tokens.try_push(DropToken(Arc::clone(&drops))).is_ok());
        assert!(tokens.try_push(DropToken(Arc::clone(&drops))).is_ok());
        assert!(tokens.try_push(DropToken(Arc::clone(&drops))).is_err());
        assert_eq!(drops.load(Ordering::SeqCst), 1);
        tokens.truncate(1);
        assert_eq!(drops.load(Ordering::SeqCst), 3);
    }
    assert_eq!(drops.load(Ordering::SeqCst), 4);
}

#[test]
fn stack_buf_pop_and_remaining() {
    let mut buf: StackBuf<u32, 4> = StackBuf::new();
    assert_eq!(buf.remaining(), 4);
    assert_eq!(buf.pop(), None);
    assert!(buf.try_push(10).is_ok());
    assert!(buf.try_push(20).is_ok());
    assert_eq!(buf.remaining(), 2);
    assert_eq!(buf.pop(), Some(20));
    assert_eq!(buf.remaining(), 3);
    assert_eq!(buf.pop(), Some(10));
    assert_eq!(buf.pop(), None);
}
