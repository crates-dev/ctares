use super::*;

#[test]
fn cast_helpers_roundtrip() {
    let mut pair: [u32; 2] = [0x0102_0304, 0x0506_0708];
    let first: u32 = unsafe { RawCast::read_cast::<[u32; 2], u32>(&pair) };
    assert_eq!(first, 0x0102_0304);
    let c_const: *const c_void = RawCast::as_c_void_ptr(&pair);
    let c_mut: *mut c_void = RawCast::as_c_void_mut_ptr(&mut pair);
    assert_eq!(c_const as usize, c_mut as usize);
    let typed_const: *const u8 = RawCast::cast_const_ptr::<[u32; 2], u8>(&pair);
    let typed_mut: *mut u8 = RawCast::cast_mut_ptr::<[u32; 2], u8>(&mut pair);
    assert_eq!(typed_const as usize, typed_mut as usize);
    let mut raw: [u8; 16] = [0u8; 16];
    unsafe {
        RawCast::write_unaligned_at::<u64>(raw.as_mut_ptr(), 3, 0xAABB_CCDD_EEFF_0011);
        let read_back: u64 = RawCast::read_unaligned_at::<u64>(raw.as_ptr(), 3);
        assert_eq!(read_back, 0xAABB_CCDD_EEFF_0011);
    }
    let le_bytes: [u8; 12] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
    unsafe {
        assert_eq!(
            RawCast::read_le_u32_unaligned(le_bytes.as_ptr(), 1),
            u32::from_le_bytes([2, 3, 4, 5])
        );
        assert_eq!(
            RawCast::read_le_u64_unaligned(le_bytes.as_ptr(), 2),
            u64::from_le_bytes([3, 4, 5, 6, 7, 8, 9, 10])
        );
    }
    assert_eq!(RawCast::ptr_byte_offset(le_bytes.as_ptr(), &le_bytes[5]), 5);
    let mut uninit_arr: [MaybeUninit<u16>; 4] = [const { MaybeUninit::uninit() }; 4];
    uninit_arr[0].write(10);
    uninit_arr[1].write(20);
    unsafe {
        assert_eq!(RawCast::uninit_slice_assume_init(&uninit_arr, 2), &[10, 20]);
        let mut_view: &mut [u16] = RawCast::uninit_slice_assume_init_mut(&mut uninit_arr, 2);
        mut_view[1] = 30;
        assert_eq!(RawCast::uninit_slice_assume_init(&uninit_arr, 2), &[10, 30]);
    }
    let mut init_bytes: [u8; 4] = [1, 2, 3, 4];
    unsafe {
        let as_uninit: &mut [MaybeUninit<u8>] = RawCast::slice_as_uninit_mut(&mut init_bytes);
        as_uninit[2].write(99);
    }
    assert_eq!(init_bytes, [1, 2, 99, 4]);
}
