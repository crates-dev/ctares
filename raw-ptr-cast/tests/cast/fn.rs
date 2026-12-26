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

#[test]
fn cast_endian_read_write_helpers_roundtrip() {
    let mut buf: [u8; 24] = [0u8; 24];
    unsafe {
        RawCast::write_le_u32_unaligned(buf.as_mut_ptr(), 1, 0x1122_3344);
        assert_eq!(RawCast::read_le_u32_unaligned(buf.as_ptr(), 1), 0x1122_3344);
        RawCast::write_le_u64_unaligned(buf.as_mut_ptr(), 5, 0x0102_0304_0506_0708);
        assert_eq!(
            RawCast::read_le_u64_unaligned(buf.as_ptr(), 5),
            0x0102_0304_0506_0708
        );
        RawCast::write_be_u32_unaligned(buf.as_mut_ptr(), 1, 0xAABB_CCDD);
        assert_eq!(RawCast::read_be_u32_unaligned(buf.as_ptr(), 1), 0xAABB_CCDD);
        assert_eq!(RawCast::read_be_u16_unaligned(buf.as_ptr(), 1), 0xAABB);
        RawCast::write_be_u64_unaligned(buf.as_mut_ptr(), 7, 0x1020_3040_5060_7080);
        assert_eq!(
            RawCast::read_be_u64_unaligned(buf.as_ptr(), 7),
            0x1020_3040_5060_7080
        );
        RawCast::write_le_u16_unaligned(buf.as_mut_ptr(), 15, 0xCAFE);
        assert_eq!(RawCast::read_le_u16_unaligned(buf.as_ptr(), 15), 0xCAFE);
        RawCast::write_be_u16_unaligned(buf.as_mut_ptr(), 17, 0xBEEF);
        assert_eq!(RawCast::read_be_u16_unaligned(buf.as_ptr(), 17), 0xBEEF);
        let src: [u8; 6] = [10, 20, 30, 40, 50, 60];
        RawCast::copy_nonoverlapping_bytes(src.as_ptr(), buf.as_mut_ptr(), src.len());
        assert_eq!(&buf[..6], &src);
        RawCast::zero_bytes(buf.as_mut_ptr(), 4);
        assert_eq!(&buf[..6], &[0, 0, 0, 0, 50, 60]);
        RawCast::write_le_u128_unaligned(
            buf.as_mut_ptr(),
            3,
            0x0102_0304_0506_0708_090a_0b0c_0d0e_0f10,
        );
        assert_eq!(
            RawCast::read_le_u128_unaligned(buf.as_ptr(), 3),
            0x0102_0304_0506_0708_090a_0b0c_0d0e_0f10
        );
        RawCast::write_be_u128_unaligned(
            buf.as_mut_ptr(),
            5,
            0xfedc_ba98_7654_3210_0123_4567_89ab_cdef,
        );
        assert_eq!(
            RawCast::read_be_u128_unaligned(buf.as_ptr(), 5),
            0xfedc_ba98_7654_3210_0123_4567_89ab_cdef
        );
        let aligned_val: u64 = 0;
        let ptr_u64: *const u64 = &aligned_val;
        assert!(RawCast::is_aligned_to(ptr_u64, 8));
        assert!(!RawCast::is_aligned_to((ptr_u64 as *const u8).add(1), 8));
        assert_eq!(RawCast::align_up_addr(0, 16), 0);
        assert_eq!(RawCast::align_up_addr(13, 16), 16);
        assert_eq!(RawCast::align_up_addr(16, 16), 16);
        let src_u32: [u32; 4] = [11, 22, 33, 44];
        let mut dst_u32: [MaybeUninit<u32>; 4] = [const { MaybeUninit::uninit() }; 4];
        RawCast::copy_slice_nonoverlapping(&src_u32, &mut dst_u32);
        assert_eq!(RawCast::uninit_slice_assume_init(&dst_u32, 4), &src_u32);
    }
}
