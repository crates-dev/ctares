use super::*;

#[test]
fn test_snowflake_monotonic_and_roundtrip() {
    let generator: SnowflakeGenerator = SnowflakeGenerator::new(42).unwrap();
    let mut prev: SnowflakeId = generator.next_id_at(DEFAULT_SNOWFLAKE_EPOCH_MS + 1000);
    assert_eq!(prev.node_id(), 42);
    assert_eq!(prev.timestamp_offset_ms(), 1000);
    assert_eq!(prev.sequence(), 0);
    for expected_seq in 1..=5000u32 {
        let next: SnowflakeId = generator.next_id_at(DEFAULT_SNOWFLAKE_EPOCH_MS + 1000);
        assert!(next > prev);
        assert_eq!(next.node_id(), 42);
        if expected_seq <= u32::from(MAX_SEQUENCE) {
            assert_eq!(next.sequence(), expected_seq as u16);
        }
        prev = next;
    }
    let rollback: SnowflakeId = generator.next_id_at(DEFAULT_SNOWFLAKE_EPOCH_MS + 500);
    assert!(rollback > prev);
    let b62: String = rollback.to_base62();
    assert_eq!(SnowflakeId::from_base62(&b62).unwrap(), rollback);
    let dec: String = rollback.to_string();
    assert_eq!(SnowflakeId::from_str(&dec).unwrap(), rollback);
    assert_eq!(
        SnowflakeGenerator::new(MAX_NODE_ID + 1).unwrap_err(),
        IdError::NodeIdOutOfRange
    );
}

#[test]
fn test_snowflake_multithreaded_uniqueness() {
    let generator: Arc<SnowflakeGenerator> = Arc::new(SnowflakeGenerator::new(7).unwrap());
    let mut handles: Vec<thread::JoinHandle<Vec<u64>>> = Vec::new();
    for _ in 0..4usize {
        let g: Arc<SnowflakeGenerator> = Arc::clone(&generator);
        handles.push(thread::spawn(move || {
            let mut ids: Vec<u64> = Vec::with_capacity(2000);
            for _ in 0..2000usize {
                ids.push(g.next_id().as_u64());
            }
            ids
        }));
    }
    let mut seen: HashSet<u64> = HashSet::with_capacity(8000);
    for handle in handles {
        let batch: Vec<u64> = handle.join().unwrap();
        for id in batch {
            assert!(seen.insert(id));
        }
    }
    assert_eq!(seen.len(), 8000);
}

#[test]
fn test_ulid_monotonic_and_crockford_codec() {
    let generator: UlidGenerator = UlidGenerator::with_seed(12345);
    let u1: Ulid = generator.next_ulid_at(1_700_000_000_000);
    let u2: Ulid = generator.next_ulid_at(1_700_000_000_000);
    let u3: Ulid = generator.next_ulid_at(1_700_000_000_001);
    assert!(u2 > u1);
    assert!(u3 > u2);
    assert_eq!(u1.timestamp_ms(), 1_700_000_000_000);
    assert_eq!(u3.timestamp_ms(), 1_700_000_000_001);
    let text: String = u2.to_string();
    assert_eq!(text.len(), ULID_STR_LEN);
    assert_eq!(Ulid::parse(&text).unwrap(), u2);
    assert_eq!(Ulid::parse(&text.to_ascii_lowercase()).unwrap(), u2);
    assert_eq!(Ulid::from_bytes(u2.to_bytes()), u2);
    assert_eq!(
        Ulid::parse("short").unwrap_err(),
        IdError::InvalidUlidLength
    );
    assert_eq!(
        Ulid::parse("80000000000000000000000000").unwrap_err(),
        IdError::UlidOverflow
    );
}

#[test]
fn test_uuidv7_rfc9562_and_codec() {
    let generator: UuidV7Generator = UuidV7Generator::with_seed(99);
    let id1: UuidV7 = generator.next_uuid_at(1_700_000_000_000);
    let id2: UuidV7 = generator.next_uuid_at(1_700_000_000_000);
    assert!(id2 > id1);
    assert_eq!(id1.version(), 7);
    assert_eq!(id1.timestamp_ms(), 1_700_000_000_000);
    assert_eq!(id1.sequence(), 0);
    assert_eq!(id2.sequence(), 1);
    let bytes: [u8; 16] = id2.to_bytes();
    assert_eq!(bytes[8] >> 6, 0b10);
    let text: String = id2.to_string();
    assert_eq!(text.len(), UUID_STR_LEN);
    assert_eq!(UuidV7::parse(&text).unwrap(), id2);
    let compact: String = text.replace('-', "");
    assert_eq!(UuidV7::parse(&compact).unwrap(), id2);
    assert_eq!(
        UuidV7::parse("not-a-uuid").unwrap_err(),
        IdError::InvalidUuidFormat
    );
}
