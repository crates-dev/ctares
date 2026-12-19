use super::*;

#[test]
fn seeded_rng_is_deterministic_and_exposes_state() {
    let mut first: SeededRng = SeededRng::new(DEFAULT_SEED);
    let mut second: SeededRng = SeededRng::new(DEFAULT_SEED);
    let mut other: SeededRng = SeededRng::new(DEFAULT_SEED + 1);
    let v1: u64 = first.next_u64();
    let v2: u64 = second.next_u64();
    let v3: u64 = other.next_u64();
    let saved_state: u64 = first.get_state();
    let next_a: u64 = first.next_u64();
    first.set_state(saved_state);
    let next_b: u64 = first.next_u64();
    assert_eq!(v1, v2);
    assert_ne!(v1, v3);
    assert_eq!(next_a, next_b);
    let _: u32 = first.next_u32();
}

#[test]
fn seeded_rng_matches_splitmix64_zero_seed_and_range_bounds() {
    let mut rng: SeededRng = SeededRng::new(0);
    let first_zero: u64 = rng.next_u64();
    assert_eq!(first_zero, 0xE220_A839_7B1D_CDAF);
    const MIXED_ZERO: u64 = SeededRng::mix64(0);
    assert_eq!(MIXED_ZERO, 0);
    assert_eq!(
        SeededRng::mix64(0x9E37_79B9_7F4A_7C15),
        0xE220_A839_7B1D_CDAF
    );
    assert_eq!(rng.next_range(0), 0);
    assert_eq!(rng.next_range(1), 0);
    for _ in 0..256 {
        let sample: u64 = rng.next_range(13);
        assert!(sample < 13);
    }
}

#[test]
fn seeded_rng_hashes_bytes_and_strings_deterministically() {
    let h_str: u64 = SeededRng::hash_str(42, "engram");
    let h_bytes: u64 = SeededRng::hash_bytes(42, b"engram");
    let h_seed: u64 = SeededRng::hash_str(43, "engram");
    let h_empty: u64 = SeededRng::hash_bytes(42, b"");
    let h_other: u64 = SeededRng::hash_str(42, "cortex");
    assert_eq!(h_str, h_bytes);
    assert_ne!(h_str, h_seed);
    assert_ne!(h_str, h_empty);
    assert_ne!(h_str, h_other);
}

#[test]
fn seeded_rng_default_and_next_range_rejection_sampling() {
    let default_rng: SeededRng = SeededRng::default();
    let seeded_rng: SeededRng = SeededRng::new(DEFAULT_SEED);
    assert_eq!(default_rng, seeded_rng);
    let mut rng: SeededRng = SeededRng::new(1);
    let bound: u64 = (1_u64 << 63) + 1;
    for _ in 0..64 {
        let value: u64 = rng.next_range(bound);
        assert!(value < bound);
    }
}
