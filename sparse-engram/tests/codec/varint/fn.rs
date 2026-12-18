use super::*;

#[test]
fn varint_and_zigzag_round_trip_edge_values() {
    let u64_values: [u64; 9] = [
        0,
        1,
        127,
        128,
        255,
        16_383,
        16_384,
        u32::MAX as u64,
        u64::MAX,
    ];
    let i16_values: [i16; 6] = [0, -1, 1, -128, i16::MIN, i16::MAX];
    let i64_values: [i64; 6] = [0, -1, 1, -10_000, i64::MIN, i64::MAX];
    let mut writer: CodecWriter = CodecWriter::empty();
    for val in u64_values {
        writer.write_u64_varint(val);
    }
    for val in i16_values {
        writer.write_i16_zigzag(val);
    }
    for val in i64_values {
        writer.write_i64_zigzag(val);
    }
    writer.write_bool(false);
    writer.write_bool(true);
    writer.write_i8(-42);
    writer.write_u16_le(0x1234);
    writer.write_u32_le(0xDEAD_BEEF);
    writer.write_u64_le(0x0102_0304_0506_0708);
    writer.write_str("engram");
    writer.write_delta_u16(&[0, 5, 19, 65_535], 65_536).unwrap();
    writer.write_delta_u32(&[0, 1, 100, u32::MAX]).unwrap();
    let bytes: Vec<u8> = writer.into_bytes();
    let mut reader: CodecReader<'_> = CodecReader::from_slice(&bytes);
    for expected in u64_values {
        assert_eq!(reader.read_u64_varint(), Ok(expected));
    }
    for expected in i16_values {
        assert_eq!(reader.read_i16_zigzag(), Ok(expected));
    }
    for expected in i64_values {
        assert_eq!(reader.read_i64_zigzag(), Ok(expected));
    }
    assert_eq!(reader.read_bool(), Ok(false));
    assert_eq!(reader.read_bool(), Ok(true));
    assert_eq!(reader.read_i8(), Ok(-42));
    assert_eq!(reader.read_u16_le(), Ok(0x1234));
    assert_eq!(reader.read_u32_le(), Ok(0xDEAD_BEEF));
    assert_eq!(reader.read_u64_le(), Ok(0x0102_0304_0506_0708));
    assert_eq!(reader.read_str(64), Ok("engram".to_string()));
    assert_eq!(
        reader.read_delta_u16(16, 65_536),
        Ok(vec![0, 5, 19, 65_535])
    );
    assert_eq!(reader.read_delta_u32(16), Ok(vec![0, 1, 100, u32::MAX]));
    assert!(reader.is_eof());
    assert_eq!(reader.finish(), Ok(()));
}

#[test]
fn varint_reader_rejects_truncation_overflow_overlong_and_bounds() {
    let mut empty: CodecReader<'_> = CodecReader::from_slice(&[]);
    assert_eq!(empty.read_u64_varint(), Err(EngramError::UnexpectedEof));
    let mut truncated: CodecReader<'_> = CodecReader::from_slice(&[0x80, 0x80]);
    assert_eq!(truncated.read_u64_varint(), Err(EngramError::UnexpectedEof));
    let overflow_bytes: [u8; 10] = [0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x02];
    let mut overflow: CodecReader<'_> = CodecReader::from_slice(&overflow_bytes);
    assert!(matches!(
        overflow.read_u64_varint(),
        Err(EngramError::CorruptData(_))
    ));
    let overlong_bytes: [u8; 2] = [0x80, 0x00];
    let mut overlong: CodecReader<'_> = CodecReader::from_slice(&overlong_bytes);
    assert!(matches!(
        overlong.read_u64_varint(),
        Err(EngramError::CorruptData(_))
    ));
    let mut bad_bool: CodecReader<'_> = CodecReader::from_slice(&[2]);
    assert!(matches!(
        bad_bool.read_bool(),
        Err(EngramError::CorruptData(_))
    ));
    let mut bad_utf8: CodecReader<'_> = CodecReader::from_slice(&[2, 0xFF, 0xFE]);
    assert_eq!(bad_utf8.read_str(8), Err(EngramError::InvalidUtf8));
    let mut trailing: CodecReader<'_> = CodecReader::from_slice(&[1, 2]);
    assert_eq!(trailing.read_u8(), Ok(1));
    assert_eq!(trailing.finish(), Err(EngramError::TrailingBytes(1)));
    let mut dup_delta: CodecReader<'_> = CodecReader::from_slice(&[2, 5, 0]);
    assert_eq!(
        dup_delta.read_delta_u16(8, 64),
        Err(EngramError::UnsortedOrDuplicateBits)
    );
    let mut writer: CodecWriter = CodecWriter::empty();
    assert_eq!(
        writer.write_delta_u16(&[5, 5], 64),
        Err(EngramError::UnsortedOrDuplicateBits)
    );
    assert!(matches!(
        writer.write_delta_u16(&[64], 64),
        Err(EngramError::CorruptData(_))
    ));
    let large_u16: Vec<u16> = (0..5_000_u16).collect();
    let large_u32: Vec<u32> = (0..5_000_u32).collect();
    let mut big_writer: CodecWriter = CodecWriter::empty();
    big_writer.write_delta_u16(&large_u16, 10_000).unwrap();
    big_writer.write_delta_u32(&large_u32).unwrap();
    let big_bytes: Vec<u8> = big_writer.into_bytes();
    let mut big_reader: CodecReader<'_> = CodecReader::from_slice(&big_bytes);
    assert_eq!(big_reader.read_delta_u16(5_000, 10_000), Ok(large_u16));
    assert_eq!(big_reader.read_delta_u32(5_000), Ok(large_u32));
    assert!(big_reader.is_eof());
    let mut short_writer: CodecWriter = CodecWriter::empty();
    short_writer.write_usize_varint(5_000);
    short_writer.write_bytes(&vec![0_u8; 4_999]);
    let short_bytes: Vec<u8> = short_writer.into_bytes();
    let mut short_u16: CodecReader<'_> = CodecReader::from_slice(&short_bytes);
    assert_eq!(
        short_u16.read_delta_u16(10_000, 10_000),
        Err(EngramError::UnexpectedEof)
    );
    let mut short_u32: CodecReader<'_> = CodecReader::from_slice(&short_bytes);
    assert_eq!(
        short_u32.read_delta_u32(10_000),
        Err(EngramError::UnexpectedEof)
    );
}

#[test]
fn varint_writer_len_and_delta_error_edges() {
    let mut writer: CodecWriter = CodecWriter::empty();
    assert!(writer.is_empty());
    assert_eq!(writer.len(), 0);
    writer.write_u8(7);
    assert!(!writer.is_empty());
    assert_eq!(writer.len(), 1);
    assert!(matches!(
        writer.write_delta_u32(&[5, 5]),
        Err(EngramError::CorruptData(_))
    ));
    let cont_overflow: [u8; 10] = [0xFF; 10];
    let mut cont_reader: CodecReader<'_> = CodecReader::from_slice(&cont_overflow);
    assert!(matches!(
        cont_reader.read_u64_varint(),
        Err(EngramError::CorruptData(_))
    ));
    let mut u16_ov_w: CodecWriter = CodecWriter::empty();
    u16_ov_w.write_usize_varint(2);
    u16_ov_w.write_u16_varint(u16::MAX);
    u16_ov_w.write_u16_varint(1);
    let mut u16_ov_r: CodecReader<'_> = CodecReader::from_slice(u16_ov_w.get_buffer());
    assert!(matches!(
        u16_ov_r.read_delta_u16(4, 65_536),
        Err(EngramError::CorruptData(_))
    ));
    let mut u16_rng_w: CodecWriter = CodecWriter::empty();
    u16_rng_w.write_usize_varint(1);
    u16_rng_w.write_u16_varint(64);
    let mut u16_rng_r: CodecReader<'_> = CodecReader::from_slice(u16_rng_w.get_buffer());
    assert!(matches!(
        u16_rng_r.read_delta_u16(4, 64),
        Err(EngramError::CorruptData(_))
    ));
    let mut u32_dup_w: CodecWriter = CodecWriter::empty();
    u32_dup_w.write_usize_varint(2);
    u32_dup_w.write_u32_varint(5);
    u32_dup_w.write_u32_varint(0);
    let mut u32_dup_r: CodecReader<'_> = CodecReader::from_slice(u32_dup_w.get_buffer());
    assert!(matches!(
        u32_dup_r.read_delta_u32(4),
        Err(EngramError::CorruptData(_))
    ));
    let mut u32_ov_w: CodecWriter = CodecWriter::empty();
    u32_ov_w.write_usize_varint(2);
    u32_ov_w.write_u32_varint(u32::MAX);
    u32_ov_w.write_u32_varint(1);
    let mut u32_ov_r: CodecReader<'_> = CodecReader::from_slice(u32_ov_w.get_buffer());
    assert!(matches!(
        u32_ov_r.read_delta_u32(4),
        Err(EngramError::CorruptData(_))
    ));
}
