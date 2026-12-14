use super::*;

#[test]
fn cast_helpers_roundtrip() {
    let mut pair: [u32; 2] = [0x0102_0304, 0x0506_0708];
    let first: u32 = unsafe { read_cast::<[u32; 2], u32>(&pair) };
    assert_eq!(first, 0x0102_0304);
    let c_const: *const c_void = as_c_void_ptr(&pair);
    let c_mut: *mut c_void = as_c_void_mut_ptr(&mut pair);
    assert_eq!(c_const as usize, c_mut as usize);
    let typed_const: *const u8 = cast_const_ptr::<[u32; 2], u8>(&pair);
    let typed_mut: *mut u8 = cast_mut_ptr::<[u32; 2], u8>(&mut pair);
    assert_eq!(typed_const as usize, typed_mut as usize);
    let mut raw: [u8; 16] = [0u8; 16];
    unsafe {
        write_unaligned_at::<u64>(raw.as_mut_ptr(), 3, 0xAABB_CCDD_EEFF_0011);
        let read_back: u64 = read_unaligned_at::<u64>(raw.as_ptr(), 3);
        assert_eq!(read_back, 0xAABB_CCDD_EEFF_0011);
    }
}
