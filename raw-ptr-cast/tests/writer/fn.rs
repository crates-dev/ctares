use super::*;

#[test]
fn vec_spare_writer_checked_and_unchecked() {
    let mut out: Vec<u8> = b"pre:".to_vec();
    {
        let mut writer: VecSpareWriter<'_> = VecSpareWriter::with_reserved(&mut out, 6);
        assert!(writer.try_write_bytes(&[]));
        assert!(writer.try_write_bytes(b"hi"));
        assert!(writer.try_write_byte(b'!'));
        assert!(!writer.try_write_bytes(b"toolong"));
        assert!(writer.try_write_bytes(b"123"));
        assert!(!writer.try_write_byte(b'x'));
        assert_eq!(writer.written(), 6);
        assert_eq!(writer.finish(), 6);
    }
    assert_eq!(out, b"pre:hi!123");
    let mut out2: Vec<u8> = Vec::with_capacity(16);
    {
        let mut writer: VecSpareWriter<'_> = VecSpareWriter::with_reserved(&mut out2, 5);
        unsafe {
            writer.write_bytes_unchecked(&[]);
            writer.write_bytes_unchecked(b"abcd");
            writer.write_byte_unchecked(b'e');
        }
        assert_eq!(writer.written(), 5);
    }
    assert_eq!(out2, b"abcde");
}

#[test]
fn vec_spare_writer_str_and_remaining() {
    let mut out: Vec<u8> = Vec::new();
    {
        let mut writer: VecSpareWriter<'_> = VecSpareWriter::with_reserved(&mut out, 8);
        assert_eq!(writer.remaining(), 8);
        assert!(writer.try_write_str("hello"));
        assert_eq!(writer.remaining(), 3);
        assert!(!writer.try_write_str("world"));
        unsafe {
            writer.write_str_unchecked("!!!");
        }
        assert_eq!(writer.remaining(), 0);
    }
    assert_eq!(out, b"hello!!!");
}
