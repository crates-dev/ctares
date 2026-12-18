use super::*;

#[test]
fn encoding_mode_tag_round_trip_and_invalid_tag() {
    let modes: [EncodingMode; 4] = [
        EncodingMode::Symbol,
        EncodingMode::Text,
        EncodingMode::Category,
        EncodingMode::ScalarChannel,
    ];
    for (idx, mode) in modes.into_iter().enumerate() {
        let tag: u8 = mode.to_tag();
        assert_eq!(tag, idx as u8);
        assert_eq!(EncodingMode::from_tag(tag), Ok(mode));
    }
    assert!(matches!(
        EncodingMode::from_tag(4),
        Err(EngramError::CorruptData(_))
    ));
    assert_eq!(EncodingMode::default(), EncodingMode::Symbol);
}
