use super::*;

#[test]
fn scale_constants_match_specification() {
    assert_eq!(BPS_SCALE, 10_000);
    assert_eq!(BPS_HALF, 5_000);
    assert_eq!(ANOMALY_THRESHOLD_BPS, 5_000);
    assert_eq!(MAX_SDR_WIDTH, 16_384);
    assert_eq!(MAX_CELLS, 65_535);
    assert_eq!(DEFAULT_SDR_WIDTH, 2_048);
    assert_eq!(DEFAULT_SDR_ACTIVE, 32);
    assert_eq!(DEFAULT_BLOCK_SIZE, 64);
    assert_eq!(DEFAULT_SEED, 0x454E_4752_414D_0001);
}
