use super::*;

#[test]
fn encoding_mode_default_is_symbol() {
    assert_eq!(EncodingMode::default(), EncodingMode::Symbol);
}
