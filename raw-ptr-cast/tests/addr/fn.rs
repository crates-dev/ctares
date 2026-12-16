use super::*;

#[test]
fn raw_addr_ref_mut_arc_and_free_functions() {
    let mut value: u64 = 123;
    let addr_ref: RawAddr = RawAddr::from_ref(&value);
    assert!(!addr_ref.is_null());
    assert!(addr_ref.is_aligned_for::<u64>());
    assert_eq!(addr_ref.as_usize(), RawAddr::addr_from_ref(&value));
    let from_usize: RawAddr = RawAddr::from(addr_ref.as_usize());
    let back_usize: usize = usize::from(from_usize);
    assert_eq!(back_usize, addr_ref.as_usize());
    let read_val: &u64 = unsafe { addr_ref.as_ref::<u64>() };
    assert_eq!(*read_val, 123);
    let cloned_val: u64 = unsafe { RawAddr::clone_from_addr::<u64>(addr_ref.as_usize()) };
    assert_eq!(cloned_val, 123);
    let try_ref: Option<&u64> = unsafe { RawAddr::try_ref_from_addr::<u64>(addr_ref.as_usize()) };
    assert_eq!(try_ref.copied(), Some(123));
    let addr_mut: usize = RawAddr::addr_from_mut(&mut value);
    assert_eq!(addr_mut, RawAddr::from_mut(&mut value).as_usize());
    let mut_ref: &mut u64 = unsafe { RawAddr::mut_from_addr::<u64>(addr_mut) };
    *mut_ref = 456;
    assert_eq!(value, 456);
    let try_mut: Option<&mut u64> = unsafe { RawAddr::try_mut_from_addr::<u64>(addr_mut) };
    if let Some(slot) = try_mut {
        *slot = 789;
    }
    assert_eq!(value, 789);
    let ptr_addr: RawAddr = RawAddr::from_ptr(&value as *const u64);
    let mut_ptr_addr: RawAddr = RawAddr::from_mut_ptr(&mut value as *mut u64);
    assert_eq!(ptr_addr, mut_ptr_addr);
    let raw_const: *const u64 = ptr_addr.as_const_ptr::<u64>();
    let raw_mut: *mut u64 = ptr_addr.as_mut_ptr::<u64>();
    assert_eq!(raw_const as usize, raw_mut as usize);
    let shared: Arc<u64> = Arc::new(99);
    let arc_addr: usize = RawAddr::addr_from_arc(&shared);
    assert_eq!(arc_addr, RawAddr::from_arc(&shared).as_usize());
    assert_ne!(arc_addr, 0);
}

#[test]
fn raw_addr_null_and_misaligned_checks() {
    let null_addr: RawAddr = RawAddr::default();
    assert!(null_addr.is_null());
    assert!(!null_addr.is_aligned_for::<u64>());
    assert!(unsafe { null_addr.try_as_ref::<u64>() }.is_none());
    assert!(unsafe { null_addr.try_as_mut::<u64>() }.is_none());
    let misaligned: RawAddr = RawAddr::new(1);
    assert!(!misaligned.is_null());
    assert!(!misaligned.is_aligned_for::<u64>());
    assert!(unsafe { misaligned.try_as_ref::<u64>() }.is_none());
    assert!(unsafe { misaligned.try_as_mut::<u64>() }.is_none());
}

#[test]
fn lifetime_extension_helpers() {
    let mut value: u64 = 10;
    let shared: &u64 = unsafe { RawAddr::extend_lifetime(&value) };
    assert_eq!(*shared, 10);
    let via_ref_mut: &mut u64 = unsafe { RawAddr::extend_lifetime_mut_from_ref(&value) };
    *via_ref_mut = 20;
    let exclusive: &mut u64 = unsafe { RawAddr::extend_lifetime_mut(&mut value) };
    *exclusive = 30;
    assert_eq!(value, 30);
    let via_free_ref: &u64 =
        unsafe { RawAddr::ref_from_addr::<u64>(RawAddr::addr_from_ref(&value)) };
    assert_eq!(*via_free_ref, 30);
}
