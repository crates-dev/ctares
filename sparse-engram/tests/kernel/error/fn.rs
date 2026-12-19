use super::*;

#[test]
fn error_implements_display_debug_and_std_error() {
    let err: EngramError = EngramError::BitOutOfRange { bit: 64, width: 64 };
    let display_text: String = format!("{err}");
    let debug_text: String = format!("{err:?}");
    let trait_obj: &dyn Error = &err;
    assert!(!display_text.is_empty());
    assert!(!debug_text.is_empty());
    assert!(trait_obj.source().is_none());
}

#[test]
fn error_converts_from_io_error_and_supports_all_variants() {
    let io_err: io::Error = io::Error::new(io::ErrorKind::NotFound, "missing file");
    let converted: EngramError = EngramError::from(io_err);
    let ok_val: Result<u32, EngramError> = Ok(7);
    let variants: Vec<EngramError> = vec![
        EngramError::InvalidConfig("bad".to_string()),
        EngramError::DimensionMismatch {
            expected: 64,
            actual: 32,
        },
        EngramError::BitOutOfRange { bit: 10, width: 8 },
        EngramError::UnsortedOrDuplicateBits,
        EngramError::CellOutOfRange {
            cell: 100,
            total: 64,
        },
        EngramError::UnknownSymbol(1),
        EngramError::UnknownEpisode(2),
        EngramError::UnknownConcept(3),
        EngramError::UnknownMotif(4),
        EngramError::InvalidMagic,
        EngramError::UnsupportedVersion(2),
        EngramError::UnsupportedFlags(1),
        EngramError::ChecksumMismatch {
            expected: 1,
            actual: 2,
        },
        EngramError::UnexpectedEof,
        EngramError::TrailingBytes(5),
        EngramError::PayloadTooLarge(99),
        EngramError::InvalidUtf8,
        EngramError::CorruptData("corrupt".to_string()),
        converted,
    ];
    assert_eq!(ok_val, Ok(7));
    assert_eq!(variants.len(), 19);
    assert_eq!(variants[18], EngramError::Io("missing file".to_string()));
    let expected_displays: [&str; 19] = [
        "invalid configuration: bad",
        "SDR width mismatch: expected 64, got 32",
        "SDR bit index 10 is out of range for width 8",
        "SDR bit indices must be strictly ascending and unique",
        "cortical cell index 100 is out of range for total 64",
        "unknown lexicon symbol id 1",
        "unknown episode id 2",
        "unknown concept id 3",
        "unknown codec motif id 4",
        "invalid snapshot magic header",
        "unsupported snapshot version 2",
        "unsupported snapshot flags 0x0001",
        "snapshot checksum mismatch: expected 0x00000001, got 0x00000002",
        "unexpected end of input",
        "unexpected 5 trailing byte(s) after snapshot payload",
        "payload length 99 bytes exceeds maximum",
        "invalid UTF-8 string",
        "corrupt data: corrupt",
        "I/O error: missing file",
    ];
    for (variant, expected_msg) in variants.iter().zip(expected_displays) {
        let cloned: EngramError = variant.clone();
        assert_eq!(&cloned, variant);
        assert_eq!(format!("{cloned}"), expected_msg);
        assert!(!format!("{cloned:?}").is_empty());
    }
    assert_ne!(variants[0], variants[1]);
}
