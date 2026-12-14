use super::*;

#[test]
fn raw_ptr_roundtrip_and_traits() {
    let mut value: u64 = 42;
    let ptr: RawPtr<u64> = RawPtr::from_mut(&mut value);
    assert!(!ptr.is_null());
    assert!(ptr.is_aligned());
    assert_eq!(ptr, ptr.clone());
    assert_eq!(ptr, RawPtr::from_ref(&value));
    assert_eq!(ptr, RawPtr::from_addr(ptr.addr()));
    assert_eq!(ptr.as_ptr() as usize, ptr.as_mut_ptr() as usize);
    let mut hasher_a: DefaultHasher = DefaultHasher::new();
    let mut hasher_b: DefaultHasher = DefaultHasher::new();
    ptr.hash(&mut hasher_a);
    ptr.addr().hash(&mut hasher_b);
    assert_eq!(hasher_a.finish(), hasher_b.finish());
    let debug_str: String = format!("{ptr:?}");
    assert!(!debug_str.is_empty());
    let read_ref: &u64 = unsafe { ptr.as_ref() };
    assert_eq!(*read_ref, 42);
    let try_ref: Option<&u64> = unsafe { ptr.try_as_ref() };
    assert_eq!(try_ref.copied(), Some(42));
    unsafe {
        *ptr.as_mut() = 77;
    }
    assert_eq!(value, 77);
    if let Some(slot) = unsafe { ptr.try_as_mut() } {
        *slot = 88;
    }
    assert_eq!(value, 88);
    let null_ptr: RawPtr<u64> = RawPtr::null();
    assert!(null_ptr.is_null());
    assert!(!null_ptr.is_aligned());
    assert!(unsafe { null_ptr.try_as_ref() }.is_none());
    assert!(unsafe { null_ptr.try_as_mut() }.is_none());
    let unaligned_ptr: RawPtr<u64> = RawPtr::from_addr(3);
    assert!(!unaligned_ptr.is_aligned());
    assert!(unsafe { unaligned_ptr.try_as_ref() }.is_none());
    assert!(unsafe { unaligned_ptr.try_as_mut() }.is_none());
}

#[test]
fn raw_ptr_cast_unaligned_and_drop() {
    let mut bytes: [u8; 16] = [0u8; 16];
    let byte_ptr: RawPtr<u8> = RawPtr::from_ptr(unsafe { bytes.as_mut_ptr().add(1) });
    let u32_ptr: RawPtr<u32> = byte_ptr.cast::<u32>();
    unsafe {
        u32_ptr.write_unaligned(0x1122_3344);
        assert_eq!(u32_ptr.read_unaligned(), 0x1122_3344);
    }
    let drop_counter: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let mut slot: mem::MaybeUninit<Arc<AtomicUsize>> = mem::MaybeUninit::uninit();
    let slot_ptr: RawPtr<Arc<AtomicUsize>> = RawPtr::from_ptr(slot.as_mut_ptr());
    unsafe {
        slot_ptr.write(Arc::clone(&drop_counter));
        assert_eq!(Arc::strong_count(&drop_counter), 2);
        slot_ptr.drop_in_place();
    }
    assert_eq!(Arc::strong_count(&drop_counter), 1);
}
