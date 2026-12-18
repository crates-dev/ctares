use super::*;

#[test]
fn crc32_matches_ieee_standard_vector_and_pair_split() {
    assert_eq!(Crc32::checksum(b""), 0x0000_0000);
    assert_eq!(Crc32::checksum(b"123456789"), 0xCBF4_3926);
    assert_eq!(Crc32::checksum_pair(b"1234", b"56789"), 0xCBF4_3926);
    assert_eq!(Crc32::checksum_pair(b"", b"123456789"), 0xCBF4_3926);
    assert_eq!(Crc32::checksum_pair(b"123456789", b""), 0xCBF4_3926);
    assert_eq!(ENGRAM_MAGIC, *b"ENGR");
    assert_eq!(ENGRAM_VERSION, 1);
    assert_eq!(ENGRAM_FLAGS, 0);
    assert_eq!(ENGRAM_HEADER_LEN, 16);
    assert_eq!(MAX_PAYLOAD_LEN, 64 * 1024 * 1024);
    let header: CodecHeader = CodecHeader::new(1, 0, 42, 0xCBF4_3926);
    assert_eq!(header.get_payload_len(), 42);
    let mut breakdown: CodecBreakdown = CodecBreakdown::default();
    breakdown.set_header_bytes(16).set_total_bytes(58);
    assert_eq!(breakdown.get_total_bytes(), 58);
}
