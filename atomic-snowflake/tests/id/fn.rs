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

#[test]
fn test_error_display_and_snowflake_edge_codecs() {
    let errors: [IdError; 6] = [
        IdError::NodeIdOutOfRange,
        IdError::InvalidUlidLength,
        IdError::InvalidUlidCharacter,
        IdError::UlidOverflow,
        IdError::InvalidUuidFormat,
        IdError::InvalidSnowflakeString,
    ];
    for err in errors {
        assert!(!err.to_string().is_empty());
    }
    let composed: SnowflakeId = SnowflakeId::from_parts(123, 7, 45);
    assert_eq!(composed.timestamp_offset_ms(), 123);
    assert_eq!(
        composed.timestamp_ms(DEFAULT_SNOWFLAKE_EPOCH_MS),
        DEFAULT_SNOWFLAKE_EPOCH_MS + 123
    );
    assert_eq!(composed.node_id(), 7);
    assert_eq!(composed.sequence(), 45);
    let raw_u64: u64 = u64::from(composed);
    assert_eq!(SnowflakeId::from(raw_u64), composed);
    assert_eq!(SnowflakeId::from_u64(0).to_base62(), "0");
    assert_eq!(SnowflakeId::from_u64(5).to_base62(), "5");
    let two_digit: String = SnowflakeId::from_u64(100).to_base62();
    assert_eq!(SnowflakeId::from_base62(&two_digit).unwrap().as_u64(), 100);
    let mid_b62: String = SnowflakeId::from_u64(10_000).to_base62();
    assert_eq!(SnowflakeId::from_base62(&mid_b62).unwrap().as_u64(), 10_000);
    let five_digit_val: u64 = 15_000_000;
    let five_b62: String = SnowflakeId::from_u64(five_digit_val).to_base62();
    assert_eq!(five_b62.len(), 5);
    assert_eq!(
        SnowflakeId::from_base62(&five_b62).unwrap().as_u64(),
        five_digit_val
    );
    let six_digit_val: u64 = 1_000_000_000;
    let six_b62: String = SnowflakeId::from_u64(six_digit_val).to_base62();
    assert_eq!(six_b62.len(), 6);
    assert_eq!(
        SnowflakeId::from_base62(&six_b62).unwrap().as_u64(),
        six_digit_val
    );
    assert_eq!(
        SnowflakeId::from_base62("abc$ef").unwrap_err(),
        IdError::InvalidSnowflakeString
    );
    let eight_digit_val: u64 = 3_521_614_606_213;
    let eight_b62: String = SnowflakeId::from_u64(eight_digit_val).to_base62();
    assert_eq!(eight_b62.len(), 8);
    assert_eq!(
        SnowflakeId::from_base62(&eight_b62).unwrap().as_u64(),
        eight_digit_val
    );
    assert_eq!(SnowflakeId::from_base62("5").unwrap().as_u64(), 5);
    assert_eq!(
        Ulid::parse("00000000000000000000000OIL").unwrap().as_u128(),
        33
    );
    assert_eq!(
        Ulid::parse("00000000000000000000000oil").unwrap().as_u128(),
        33
    );
    assert_eq!(
        Ulid::parse("0000000000000000000000000U").unwrap_err(),
        IdError::InvalidUlidCharacter
    );
    assert_eq!(
        Ulid::parse("0000000000000000000000000u").unwrap_err(),
        IdError::InvalidUlidCharacter
    );
    let max_b62: String = SnowflakeId::from_u64(u64::MAX).to_base62();
    assert_eq!(max_b62.len(), 11);
    assert_eq!(
        SnowflakeId::from_base62(&max_b62).unwrap().as_u64(),
        u64::MAX
    );
    assert_eq!(
        SnowflakeId::from_base62("").unwrap_err(),
        IdError::InvalidSnowflakeString
    );
    assert_eq!(
        SnowflakeId::from_base62("123456789012").unwrap_err(),
        IdError::InvalidSnowflakeString
    );
    assert_eq!(
        SnowflakeId::from_base62("abc$def").unwrap_err(),
        IdError::InvalidSnowflakeString
    );
    assert_eq!(
        SnowflakeId::from_base62("lYGhA16ahy$").unwrap_err(),
        IdError::InvalidSnowflakeString
    );
    assert_eq!(
        SnowflakeId::from_base62("zzzzzzzzzzz").unwrap_err(),
        IdError::InvalidSnowflakeString
    );
    assert_eq!(
        SnowflakeId::from_str("not-a-number").unwrap_err(),
        IdError::InvalidSnowflakeString
    );
    let generator: SnowflakeGenerator = SnowflakeGenerator::with_epoch(11, 5_000).unwrap();
    assert_eq!(generator.get_epoch_ms(), 5_000);
    assert_eq!(generator.get_node_id(), 11);
    let mut prev: SnowflakeId = generator.next_id_at(5_000);
    for _ in 0..4_096usize {
        let next: SnowflakeId = generator.next_id_at(5_000);
        assert!(next > prev);
        prev = next;
    }
    let near_max_ts: u64 = 5_000 + ((1u64 << 41) - 1) - 10;
    let hi_id: SnowflakeId = generator.next_id_at(near_max_ts);
    assert_eq!(hi_id.timestamp_ms(5_000), near_max_ts);
    let mut hi_prev: SnowflakeId = hi_id;
    for _ in 0..4_096usize {
        let hi_next: SnowflakeId = generator.next_id_at(near_max_ts);
        assert!(hi_next > hi_prev);
        hi_prev = hi_next;
    }
    let slow_gen: Arc<SnowflakeGenerator> = Arc::new(SnowflakeGenerator::new(19).unwrap());
    let sf_ts: Arc<AtomicU64> = Arc::new(AtomicU64::new(DEFAULT_SNOWFLAKE_EPOCH_MS + 10_000));
    let bar_sf: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut sf_handles: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    for _ in 0..8usize {
        let g_ref: Arc<SnowflakeGenerator> = Arc::clone(&slow_gen);
        let ts_ref: Arc<AtomicU64> = Arc::clone(&sf_ts);
        let b_ref: Arc<Barrier> = Arc::clone(&bar_sf);
        sf_handles.push(thread::spawn(move || {
            b_ref.wait();
            for _ in 0..4_000usize {
                let ts_val: u64 = ts_ref.fetch_add(1, Ordering::Relaxed);
                let _: SnowflakeId = g_ref.next_id_at(ts_val);
            }
        }));
    }
    for handle in sf_handles {
        handle.join().unwrap();
    }
}

#[test]
fn test_ulid_edge_codecs_rollover_and_multithreaded() {
    let composed: Ulid = Ulid::from_parts(1_700_000_000_123, 0x1234_5678);
    assert_eq!(composed.timestamp_ms(), 1_700_000_000_123);
    assert_eq!(composed.random(), 0x1234_5678);
    let stack_bytes: [u8; ULID_STR_LEN] = composed.encode_stack();
    let text: String = composed.to_string();
    assert_eq!(text.as_bytes(), &stack_bytes);
    assert_eq!(Ulid::from_str(&text).unwrap(), composed);
    assert_eq!(
        Ulid::parse("$0000000000000000000000000").unwrap_err(),
        IdError::InvalidUlidCharacter
    );
    assert_eq!(
        Ulid::parse("0000000000000000000000000$").unwrap_err(),
        IdError::InvalidUlidCharacter
    );
    let default_gen: UlidGenerator = UlidGenerator::default();
    let live_u1: Ulid = default_gen.next_ulid();
    let live_u2: Ulid = default_gen.next_ulid();
    assert!(live_u2 > live_u1);
    let ts: u64 = 1_700_000_000_000;
    let owner_gen: UlidGenerator = UlidGenerator::with_seed(17);
    let o1: Ulid = owner_gen.next_ulid_at(ts);
    let o2: Ulid = owner_gen.next_ulid_at(ts);
    assert!(o2 > o1);
    assert_eq!(o1.timestamp_ms(), ts);
    assert_eq!(o2.timestamp_ms(), ts);
    for _ in 0..24usize {
        let race_gen: Arc<UlidGenerator> = Arc::new(UlidGenerator::with_seed(7));
        let bar: Arc<Barrier> = Arc::new(Barrier::new(4));
        let mut handles: Vec<JoinHandle<Ulid>> = Vec::with_capacity(4);
        for _ in 0..4usize {
            let g_ref: Arc<UlidGenerator> = Arc::clone(&race_gen);
            let b_ref: Arc<Barrier> = Arc::clone(&bar);
            handles.push(thread::spawn(move || {
                b_ref.wait();
                g_ref.next_ulid_at(ts)
            }));
        }
        let mut seen_race: HashSet<u128> = HashSet::with_capacity(4);
        for handle in handles {
            assert!(seen_race.insert(handle.join().unwrap().as_u128()));
        }
    }
    let shared_gen: Arc<UlidGenerator> = Arc::new(UlidGenerator::with_seed(29));
    let _: Ulid = shared_gen.next_ulid_at(1);
    let sg_ref: Arc<UlidGenerator> = Arc::clone(&shared_gen);
    let h_roll: JoinHandle<()> = thread::spawn(move || {
        let s1: Ulid = sg_ref.next_ulid_at(ts);
        let s2: Ulid = sg_ref.next_ulid_at(ts);
        let s3: Ulid = sg_ref.next_ulid_at(ts);
        assert!(s2 > s1);
        assert!(s3 > s2);
    });
    h_roll.join().unwrap();
    let contend_ulid: Arc<UlidGenerator> = Arc::new(UlidGenerator::with_seed(99));
    let _: Ulid = contend_ulid.next_ulid_at(1);
    let ulid_ts: Arc<AtomicU64> = Arc::new(AtomicU64::new(10_000));
    let bar_ulid: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut ulid_handles: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    for _ in 0..8usize {
        let g_ref: Arc<UlidGenerator> = Arc::clone(&contend_ulid);
        let ts_ref: Arc<AtomicU64> = Arc::clone(&ulid_ts);
        let b_ref: Arc<Barrier> = Arc::clone(&bar_ulid);
        ulid_handles.push(thread::spawn(move || {
            b_ref.wait();
            for _ in 0..4_000usize {
                let ts_val: u64 = ts_ref.fetch_add(1, Ordering::Relaxed);
                let _: Ulid = g_ref.next_ulid_at(ts_val);
            }
        }));
    }
    for handle in ulid_handles {
        handle.join().unwrap();
    }
}

#[test]
fn test_uuidv7_edge_codecs_and_multithreaded() {
    let default_gen: UuidV7Generator = UuidV7Generator::default();
    let u1: UuidV7 = default_gen.next_uuid();
    let u2: UuidV7 = default_gen.next_uuid();
    assert!(u2 > u1);
    let stack_bytes: [u8; UUID_STR_LEN] = u2.encode_stack();
    let text: String = u2.to_string();
    assert_eq!(text.as_bytes(), &stack_bytes);
    assert_eq!(UuidV7::from_str(&text).unwrap(), u2);
    assert_eq!(
        UuidV7::parse("01234567_89ab-7cde-8f01-23456789abcd").unwrap_err(),
        IdError::InvalidUuidFormat
    );
    assert_eq!(
        UuidV7::parse("01234567-89ab-7cde-8f01-23456789abcg").unwrap_err(),
        IdError::InvalidUuidFormat
    );
    assert_eq!(
        UuidV7::parse("0123456789ab7cde8f0123456789abcg").unwrap_err(),
        IdError::InvalidUuidFormat
    );
    for _ in 0..24usize {
        let race_gen: Arc<UuidV7Generator> = Arc::new(UuidV7Generator::with_seed(13));
        let bar: Arc<Barrier> = Arc::new(Barrier::new(4));
        let mut handles: Vec<JoinHandle<UuidV7>> = Vec::with_capacity(4);
        for _ in 0..4usize {
            let g_ref: Arc<UuidV7Generator> = Arc::clone(&race_gen);
            let b_ref: Arc<Barrier> = Arc::clone(&bar);
            handles.push(thread::spawn(move || {
                b_ref.wait();
                g_ref.next_uuid_at(1_700_000_000_000)
            }));
        }
        for handle in handles {
            let _: UuidV7 = handle.join().unwrap();
        }
    }
    let shared_gen: Arc<UuidV7Generator> = Arc::new(UuidV7Generator::with_seed(42));
    let _: UuidV7 = shared_gen.next_uuid_at(1);
    let sg_ref: Arc<UuidV7Generator> = Arc::clone(&shared_gen);
    thread::spawn(move || {
        let a: UuidV7 = sg_ref.next_uuid_at(1_000);
        let b: UuidV7 = sg_ref.next_uuid_at(1_000);
        assert!(b > a);
        let max_ts48: u64 = (1u64 << 48) - 1;
        let first_max: UuidV7 = sg_ref.next_uuid_at(max_ts48);
        assert_eq!(first_max.timestamp_ms(), max_ts48);
        for _ in 0..4_097usize {
            let _: UuidV7 = sg_ref.next_uuid_at(max_ts48);
        }
    })
    .join()
    .unwrap();
    let contend_gen: Arc<UuidV7Generator> = Arc::new(UuidV7Generator::with_seed(77));
    let _: UuidV7 = contend_gen.next_uuid_at(1);
    let uuid_ts: Arc<AtomicU64> = Arc::new(AtomicU64::new(10_000));
    let bar: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut handles: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    for _ in 0..8usize {
        let g_ref: Arc<UuidV7Generator> = Arc::clone(&contend_gen);
        let ts_ref: Arc<AtomicU64> = Arc::clone(&uuid_ts);
        let b_ref: Arc<Barrier> = Arc::clone(&bar);
        handles.push(thread::spawn(move || {
            b_ref.wait();
            for _ in 0..4_000usize {
                let ts_val: u64 = ts_ref.fetch_add(1, Ordering::Relaxed);
                let _: UuidV7 = g_ref.next_uuid_at(ts_val);
            }
        }));
    }
    for handle in handles {
        handle.join().unwrap();
    }
}

#[test]
fn test_snowflake_batch_stack_base62_and_uuidv7_compact() {
    let generator: SnowflakeGenerator = SnowflakeGenerator::new(7).unwrap();
    assert!(generator.next_batch(0).is_empty());
    let batch: Vec<SnowflakeId> = generator.next_batch(16);
    assert_eq!(batch.len(), 16);
    for pair in batch.windows(2) {
        assert!(pair[1] > pair[0]);
    }
    let at_batch: Vec<SnowflakeId> = generator.next_batch_at(8, DEFAULT_SNOWFLAKE_EPOCH_MS + 500);
    assert_eq!(at_batch.len(), 8);
    let owned_gen: SnowflakeGenerator = SnowflakeGenerator::new(8).unwrap();
    let seed_id: SnowflakeId = owned_gen.next_id_at(DEFAULT_SNOWFLAKE_EPOCH_MS + 100);
    let fast_batch: Vec<SnowflakeId> = owned_gen.next_batch_at(8, DEFAULT_SNOWFLAKE_EPOCH_MS + 100);
    assert!(fast_batch[0] > seed_id);
    let big_batch: Vec<SnowflakeId> =
        owned_gen.next_batch_at(4_096, DEFAULT_SNOWFLAKE_EPOCH_MS + 100);
    assert!(big_batch[0] > *fast_batch.last().unwrap());
    let after_big: SnowflakeId = owned_gen.next_id_at(DEFAULT_SNOWFLAKE_EPOCH_MS + 100);
    assert!(after_big > *big_batch.last().unwrap());
    let wrap_gen: SnowflakeGenerator = SnowflakeGenerator::new(9).unwrap();
    let wrap_first: Vec<SnowflakeId> =
        wrap_gen.next_batch_at(4_096, DEFAULT_SNOWFLAKE_EPOCH_MS + 200);
    assert_eq!(wrap_first.last().unwrap().sequence(), MAX_SEQUENCE);
    let uuid_wrap_gen: UuidV7Generator = UuidV7Generator::with_seed(99);
    let mut uuid_wrap_out: Vec<UuidV7> = Vec::with_capacity(4_096);
    uuid_wrap_gen.next_batch_at_into(4_096, 1_700_000_555_000, &mut uuid_wrap_out);
    assert_eq!(uuid_wrap_out.len(), 4_096);
    let mut uuid_tail_out: Vec<UuidV7> = Vec::with_capacity(5);
    uuid_wrap_gen.next_batch_at_into(5, 1_700_000_555_000, &mut uuid_tail_out);
    assert_eq!(uuid_tail_out.len(), 5);
    assert!(uuid_tail_out[0] > *uuid_wrap_out.last().unwrap());
    let mut uuid_tail_out2: Vec<UuidV7> = Vec::with_capacity(5);
    uuid_wrap_gen.next_batch_at_into(5, 1_700_000_555_000, &mut uuid_tail_out2);
    assert_eq!(uuid_tail_out2.len(), 5);
    assert!(uuid_tail_out2[0] > *uuid_tail_out.last().unwrap());
    let wrap_next: Vec<SnowflakeId> = wrap_gen.next_batch_at(4, DEFAULT_SNOWFLAKE_EPOCH_MS + 200);
    assert_eq!(wrap_next[0].sequence(), 0);
    assert!(wrap_next[0] > *wrap_first.last().unwrap());
    let jump_batch: Vec<SnowflakeId> =
        owned_gen.next_batch_at(4, DEFAULT_SNOWFLAKE_EPOCH_MS + 90_000);
    assert!(jump_batch[0] > after_big);
    let mut reuse_buf: Vec<SnowflakeId> = Vec::with_capacity(64);
    generator.next_batch_into(0, &mut reuse_buf);
    assert!(reuse_buf.is_empty());
    generator.next_batch_into(32, &mut reuse_buf);
    assert_eq!(reuse_buf.len(), 32);
    for pair in reuse_buf.windows(2) {
        assert!(pair[1] > pair[0]);
    }
    owned_gen.next_batch_at_into(5_000, DEFAULT_SNOWFLAKE_EPOCH_MS + 100_000, &mut reuse_buf);
    assert_eq!(reuse_buf.len(), 5_000);
    for pair in reuse_buf.windows(2) {
        assert!(pair[1] > pair[0]);
    }
    for sample in [0u64, 1, 61, 62, 3844, 14_776_336, u64::MAX] {
        let id: SnowflakeId = SnowflakeId::from_u64(sample);
        let (buf, len): ([u8; 11], usize) = id.encode_base62_stack();
        assert_eq!(&buf[..len], id.to_base62().as_bytes());
    }
    let uuid: UuidV7 = UuidV7::from_u128(0x018f_1234_5678_7abc_8def_0123_4567_89ab);
    let compact: [u8; 32] = uuid.encode_compact_stack();
    assert_eq!(&compact, b"018f123456787abc8def0123456789ab");
    let ulid_gen: Arc<UlidGenerator> = Arc::new(UlidGenerator::with_seed(99));
    let _: Ulid = ulid_gen.next_ulid_at(100);
    let bar: Arc<Barrier> = Arc::new(Barrier::new(4));
    let mut uhandles: Vec<JoinHandle<Vec<Ulid>>> = Vec::with_capacity(4);
    for t in 0..4u64 {
        let g: Arc<UlidGenerator> = Arc::clone(&ulid_gen);
        let b: Arc<Barrier> = Arc::clone(&bar);
        uhandles.push(thread::spawn(move || {
            b.wait();
            let mut out: Vec<Ulid> = Vec::with_capacity(512);
            for i in 0..512u64 {
                out.push(g.next_ulid_at(1_000 + (i / 4) + (t & 1)));
            }
            out
        }));
    }
    let mut all_ulids: HashSet<u128> = HashSet::with_capacity(2048);
    for h in uhandles {
        for u in h.join().unwrap() {
            assert!(all_ulids.insert(u.as_u128()));
        }
    }
}

#[test]
fn test_ulid_and_uuidv7_simd_encode_exact_parity_and_benchmark() {
    let mut state: u128 = 0x0123_4567_89ab_cdef_fedc_ba98_7654_3210;
    for bit in 0..128u32 {
        let v: u128 = 1u128 << bit;
        let ulid: Ulid = Ulid::from_u128(v);
        assert_eq!(ulid.to_string().as_bytes(), &ulid.encode_stack());
        assert_eq!(Ulid::parse(&ulid.to_string()).unwrap(), ulid);
        let uuid: UuidV7 = UuidV7::from_u128(v);
        assert_eq!(uuid.to_string().as_bytes(), &uuid.encode_stack());
        assert_eq!(UuidV7::parse(&uuid.to_string()).unwrap(), uuid);
    }
    for extra in [0u128, u128::MAX] {
        let ulid: Ulid = Ulid::from_u128(extra);
        assert_eq!(ulid.to_string().as_bytes(), &ulid.encode_stack());
        let uuid: UuidV7 = UuidV7::from_u128(extra);
        assert_eq!(uuid.to_string().as_bytes(), &uuid.encode_stack());
    }
    for _ in 0..256usize {
        state = state
            .wrapping_mul(0x9e37_79b9_7f4a_7c15_6c62_272e_07bb_0142)
            .wrapping_add(0x517c_c1b7_2722_0a95);
        let ulid: Ulid = Ulid::from_u128(state);
        assert_eq!(ulid.to_string().as_bytes(), &ulid.encode_stack());
        let uuid: UuidV7 = UuidV7::from_u128(state);
        assert_eq!(uuid.to_string().as_bytes(), &uuid.encode_stack());
    }
    let sample_ulid: Ulid = Ulid::from_u128(0x018f_1234_5678_7abc_8def_0123_4567_89ab);
    let sample_uuid: UuidV7 = UuidV7::from_u128(0x018f_1234_5678_7abc_8def_0123_4567_89ab);
    let iters: usize = 500_000;
    let mut buf: String = String::with_capacity(64);
    let start_u: Instant = Instant::now();
    let mut acc: usize = 0;
    for i in 0..iters {
        buf.clear();
        let u: Ulid = Ulid::from_u128(black_box(sample_ulid.as_u128().wrapping_add(i as u128)));
        Write::write_fmt(&mut buf, format_args!("{u}")).unwrap();
        acc = acc.wrapping_add(buf.as_bytes()[0] as usize);
    }
    let ulid_ns: f64 = start_u.elapsed().as_nanos() as f64 / iters as f64;
    let start_v: Instant = Instant::now();
    for i in 0..iters {
        buf.clear();
        let v: UuidV7 = UuidV7::from_u128(black_box(sample_uuid.as_u128().wrapping_add(i as u128)));
        Write::write_fmt(&mut buf, format_args!("{v}")).unwrap();
        acc = acc.wrapping_add(buf.as_bytes()[0] as usize);
    }
    let uuid_ns: f64 = start_v.elapsed().as_nanos() as f64 / iters as f64;
    let sf_gen: SnowflakeGenerator = SnowflakeGenerator::new(1).unwrap();
    let _: SnowflakeId = sf_gen.next_id_at(DEFAULT_SNOWFLAKE_EPOCH_MS + 1000);
    let mut sf_buf: Vec<SnowflakeId> = Vec::with_capacity(256);
    let sf_rounds: usize = 20_000;
    let start_sf: Instant = Instant::now();
    for _ in 0..sf_rounds {
        sf_gen.next_batch_at_into(256, DEFAULT_SNOWFLAKE_EPOCH_MS + 1000, &mut sf_buf);
        acc = acc.wrapping_add(sf_buf[255].as_u64() as usize);
    }
    let sf_batch_ns: f64 = start_sf.elapsed().as_nanos() as f64 / (sf_rounds * 256) as f64;
    let mt_sf: Arc<SnowflakeGenerator> = Arc::new(SnowflakeGenerator::new(2).unwrap());
    let mt_bar: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut mt_handles: Vec<JoinHandle<u64>> = Vec::with_capacity(8);
    let mt_per_thread: usize = 200_000;
    let start_sf_mt: Instant = Instant::now();
    for _ in 0..8usize {
        let g: Arc<SnowflakeGenerator> = Arc::clone(&mt_sf);
        let b: Arc<Barrier> = Arc::clone(&mt_bar);
        mt_handles.push(thread::spawn(move || {
            b.wait();
            let mut sum: u64 = 0;
            for _ in 0..mt_per_thread {
                sum = sum.wrapping_add(g.next_id().as_u64());
            }
            sum
        }));
    }
    for h in mt_handles {
        acc = acc.wrapping_add(h.join().unwrap() as usize);
    }
    let sf_8t_mops: f64 =
        (8 * mt_per_thread) as f64 * 1_000.0 / start_sf_mt.elapsed().as_nanos() as f64;
    let mt_uv: Arc<UuidV7Generator> = Arc::new(UuidV7Generator::with_seed(123));
    let uv_bar: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut uv_handles: Vec<JoinHandle<u64>> = Vec::with_capacity(8);
    let start_uv_mt: Instant = Instant::now();
    for _ in 0..8usize {
        let g: Arc<UuidV7Generator> = Arc::clone(&mt_uv);
        let b: Arc<Barrier> = Arc::clone(&uv_bar);
        uv_handles.push(thread::spawn(move || {
            b.wait();
            let mut sum: u64 = 0;
            for _ in 0..mt_per_thread {
                sum = sum.wrapping_add(g.next_uuid().as_u128() as u64);
            }
            sum
        }));
    }
    for h in uv_handles {
        acc = acc.wrapping_add(h.join().unwrap() as usize);
    }
    let uv_8t_mops: f64 =
        (8 * mt_per_thread) as f64 * 1_000.0 / start_uv_mt.elapsed().as_nanos() as f64;
    let mt_ulid: Arc<UlidGenerator> = Arc::new(UlidGenerator::with_seed(456));
    let ulid_bar: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut ulid_handles: Vec<JoinHandle<u64>> = Vec::with_capacity(8);
    let start_ulid_mt: Instant = Instant::now();
    for _ in 0..8usize {
        let g: Arc<UlidGenerator> = Arc::clone(&mt_ulid);
        let b: Arc<Barrier> = Arc::clone(&ulid_bar);
        ulid_handles.push(thread::spawn(move || {
            b.wait();
            let mut sum: u64 = 0;
            for _ in 0..mt_per_thread {
                sum = sum.wrapping_add(g.next_ulid().as_u128() as u64);
            }
            sum
        }));
    }
    for h in ulid_handles {
        acc = acc.wrapping_add(h.join().unwrap() as usize);
    }
    let ulid_8t_mops: f64 =
        (8 * mt_per_thread) as f64 * 1_000.0 / start_ulid_mt.elapsed().as_nanos() as f64;
    let sample_ulids: Vec<Ulid> = (0..64u128)
        .map(|i: u128| Ulid::from_u128(sample_ulid.as_u128().wrapping_add(i)))
        .collect();
    let sample_uuids: Vec<UuidV7> = (0..64u128)
        .map(|i: u128| UuidV7::from_u128(sample_uuid.as_u128().wrapping_add(i)))
        .collect();
    let sample_ulid_strs: Vec<String> = sample_ulids.iter().map(Ulid::to_string).collect();
    let sample_uuid_strs: Vec<String> = sample_uuids.iter().map(UuidV7::to_string).collect();
    let mut enc_buf: Vec<u8> = Vec::with_capacity(64 * 36);
    let mut parsed_u: Vec<Ulid> = Vec::with_capacity(64);
    let mut parsed_v: Vec<UuidV7> = Vec::with_capacity(64);
    let batch_rounds: usize = 10_000;
    let start_up: Instant = Instant::now();
    for _ in 0..batch_rounds {
        Ulid::parse_batch_into(black_box(&sample_ulid_strs), &mut parsed_u).unwrap();
        acc = acc.wrapping_add(parsed_u[63].as_u128() as usize);
    }
    let ulid_parse_ns: f64 = start_up.elapsed().as_nanos() as f64 / (batch_rounds * 64) as f64;
    let start_u1: Instant = Instant::now();
    for _ in 0..batch_rounds {
        for s in &sample_ulid_strs {
            acc = acc.wrapping_add(Ulid::parse(black_box(s.as_str())).unwrap().as_u128() as usize);
        }
    }
    let ulid_parse1_ns: f64 = start_u1.elapsed().as_nanos() as f64 / (batch_rounds * 64) as f64;
    let sample_sf_strs: Vec<String> = (0..64u64)
        .map(|i: u64| SnowflakeId::from_u64(1_844_674_407_370_955_000u64 + i).to_string())
        .collect();
    let mut parsed_sf: Vec<SnowflakeId> = Vec::with_capacity(64);
    let start_sfp: Instant = Instant::now();
    for _ in 0..batch_rounds {
        SnowflakeId::parse_batch_into(black_box(&sample_sf_strs), &mut parsed_sf).unwrap();
        acc = acc.wrapping_add(parsed_sf[63].as_u64() as usize);
    }
    let sf_parse_ns: f64 = start_sfp.elapsed().as_nanos() as f64 / (batch_rounds * 64) as f64;
    let start_vp: Instant = Instant::now();
    for _ in 0..batch_rounds {
        UuidV7::parse_batch_into(black_box(&sample_uuid_strs), &mut parsed_v).unwrap();
        acc = acc.wrapping_add(parsed_v[63].as_u128() as usize);
    }
    let uuid_parse_ns: f64 = start_vp.elapsed().as_nanos() as f64 / (batch_rounds * 64) as f64;
    let start_ue: Instant = Instant::now();
    for _ in 0..batch_rounds {
        Ulid::encode_batch_into(black_box(&sample_ulids), &mut enc_buf);
        acc = acc.wrapping_add(enc_buf[0] as usize);
    }
    let ulid_enc_batch_ns: f64 = start_ue.elapsed().as_nanos() as f64 / (batch_rounds * 64) as f64;
    let start_ve: Instant = Instant::now();
    for _ in 0..batch_rounds {
        UuidV7::encode_batch_into(black_box(&sample_uuids), &mut enc_buf);
        acc = acc.wrapping_add(enc_buf[0] as usize);
    }
    let uuid_enc_batch_ns: f64 = start_ve.elapsed().as_nanos() as f64 / (batch_rounds * 64) as f64;
    let sample_sfs: Vec<SnowflakeId> = (0..64u64)
        .map(|i: u64| SnowflakeId::from_u64(1_844_674_407_370_955_000u64 + i))
        .collect();
    let mut sf_enc_buf: Vec<u8> = Vec::with_capacity(64 * 21);
    let start_sfe: Instant = Instant::now();
    for _ in 0..batch_rounds {
        SnowflakeId::format_batch_into(black_box(&sample_sfs), &mut sf_enc_buf);
        acc = acc.wrapping_add(sf_enc_buf[0] as usize);
    }
    let sf_fmt_batch_ns: f64 = start_sfe.elapsed().as_nanos() as f64 / (batch_rounds * 64) as f64;
    let edge_sfs: [SnowflakeId; 12] = [
        SnowflakeId::from_u64(0),
        SnowflakeId::from_u64(7),
        SnowflakeId::from_u64(10),
        SnowflakeId::from_u64(99),
        SnowflakeId::from_u64(100),
        SnowflakeId::from_u64(999_999_999),
        SnowflakeId::from_u64(9_999_999_999_999_999),
        SnowflakeId::from_u64(10_000_000_000_000_000),
        SnowflakeId::from_u64(123_456_789_012_345_678),
        SnowflakeId::from_u64(1_844_674_407_370_955_161),
        SnowflakeId::from_u64(9_223_372_036_854_775_807),
        SnowflakeId::from_u64(u64::MAX),
    ];
    let mut stack_buf: [u8; 20] = [0u8; 20];
    let mut expected_lines: String = String::new();
    for &id in &edge_sfs {
        let len: usize = id.format_into(&mut stack_buf);
        let formatted: &str = from_utf8(&stack_buf[..len]).unwrap();
        let expected: String = id.to_string();
        assert_eq!(formatted, expected);
        expected_lines.push_str(&expected);
        expected_lines.push('\n');
    }
    SnowflakeId::format_batch_into(&[], &mut sf_enc_buf);
    assert!(sf_enc_buf.is_empty());
    SnowflakeId::format_batch_into(&edge_sfs, &mut sf_enc_buf);
    assert_eq!(sf_enc_buf.as_slice(), expected_lines.as_bytes());
    SnowflakeId::format_batch_into(&edge_sfs[..1], &mut sf_enc_buf);
    assert_eq!(sf_enc_buf.as_slice(), b"0\n");
    black_box(acc);
    println!(
        "[bench atomic-snowflake] ulid_fmt={ulid_ns:.2}ns/op uuidv7_fmt={uuid_ns:.2}ns/op ulid_enc_b={ulid_enc_batch_ns:.2}ns/op uuidv7_enc_b={uuid_enc_batch_ns:.2}ns/op sf_fmt_b={sf_fmt_batch_ns:.2}ns/op ulid_parse={ulid_parse1_ns:.2}ns/op ulid_parse_b={ulid_parse_ns:.2}ns/op uuidv7_parse_b={uuid_parse_ns:.2}ns/op sf_parse_b={sf_parse_ns:.2}ns/op batch_256={sf_batch_ns:.2}ns/id sf_8t={sf_8t_mops:.1}M/s uuidv7_8t={uv_8t_mops:.1}M/s ulid_8t={ulid_8t_mops:.1}M/s"
    );
}

#[test]
fn test_snowflake_and_uuidv7_tls_lease_slots_and_batch() {
    let sf_a: SnowflakeGenerator = SnowflakeGenerator::new(11).unwrap();
    let sf_b: SnowflakeGenerator = SnowflakeGenerator::new(12).unwrap();
    let sf_c: SnowflakeGenerator = SnowflakeGenerator::new(13).unwrap();
    let ts: u64 = DEFAULT_SNOWFLAKE_EPOCH_MS + 5_000;
    let a0: SnowflakeId = sf_a.next_id_at(ts);
    let b0: SnowflakeId = sf_b.next_id_at(ts);
    let a1: SnowflakeId = sf_a.next_id_at(ts);
    assert!(a1 > a0);
    let _: SnowflakeId = sf_b.next_id_at(ts);
    let a2: SnowflakeId = sf_a.next_id_at(ts + 50);
    assert!(a2 > a1);
    let mut sf_out: Vec<SnowflakeId> = Vec::with_capacity(32);
    sf_a.next_batch_at_into(4_096, ts + 50, &mut sf_out);
    let _: SnowflakeId = sf_b.next_id_at(ts);
    let a3: SnowflakeId = sf_a.next_id_at(ts + 50);
    assert!(a3 > *sf_out.last().unwrap());
    sf_b.next_batch_at_into(8, ts, &mut sf_out);
    assert_eq!(sf_out.len(), 8);
    assert!(sf_out[0] > b0);
    sf_c.next_batch_at_into(4, ts, &mut sf_out);
    assert_eq!(sf_out.len(), 4);
    let max_sf_ts: u64 = DEFAULT_SNOWFLAKE_EPOCH_MS + ((1u64 << 41) - 10);
    let near_max_0: SnowflakeId = sf_c.next_id_at(max_sf_ts);
    let near_max_1: SnowflakeId = sf_c.next_id_at(max_sf_ts);
    assert!(near_max_1 > near_max_0);
    let sf_wrap: SnowflakeGenerator = SnowflakeGenerator::new(14).unwrap();
    let _: Vec<SnowflakeId> = sf_wrap.next_batch_at(4_096, ts);
    let wrapped: SnowflakeId = sf_wrap.next_id_at(ts);
    assert_eq!(wrapped.sequence(), 0);
    let uv_live_gen: UuidV7Generator = UuidV7Generator::with_seed(100);
    assert!(uv_live_gen.next_batch(0).is_empty());
    let uv_live: Vec<UuidV7> = uv_live_gen.next_batch(8);
    assert_eq!(uv_live.len(), 8);
    for pair in uv_live.windows(2) {
        assert!(pair[1] > pair[0]);
    }
    let uv_a: UuidV7Generator = UuidV7Generator::with_seed(101);
    let uv_b: UuidV7Generator = UuidV7Generator::with_seed(102);
    let uv_c: UuidV7Generator = UuidV7Generator::with_seed(103);
    let u_a0: UuidV7 = uv_a.next_uuid_at(10_000);
    let u_b0: UuidV7 = uv_b.next_uuid_at(10_000);
    let u_a1: UuidV7 = uv_a.next_uuid_at(10_000);
    assert!(u_a1 > u_a0);
    let mut uv_out: Vec<UuidV7> = Vec::with_capacity(128);
    uv_a.next_batch_at_into(8, 10_000, &mut uv_out);
    assert_eq!(uv_out.len(), 8);
    assert!(uv_out[0] > u_a1);
    uv_a.next_batch_at_into(4, 15_000, &mut uv_out);
    assert_eq!(uv_out.len(), 4);
    let _: UuidV7 = uv_a.next_uuid_at(15_000);
    let _: UuidV7 = uv_b.next_uuid_at(10_000);
    let u_a2: UuidV7 = uv_a.next_uuid_at(16_000);
    assert!(u_a2 > *uv_out.last().unwrap());
    uv_a.next_batch_at_into(4_200, 16_000, &mut uv_out);
    assert_eq!(uv_out.len(), 4_200);
    let _: UuidV7 = uv_b.next_uuid_at(10_000);
    let u_a3: UuidV7 = uv_a.next_uuid_at(16_000);
    assert!(u_a3 > *uv_out.last().unwrap());
    uv_b.next_batch_at_into(8, 10_000, &mut uv_out);
    assert_eq!(uv_out.len(), 8);
    assert!(uv_out[0] > u_b0);
    uv_c.next_batch_into(16, &mut uv_out);
    assert_eq!(uv_out.len(), 16);
    let uv_wrap: UuidV7Generator = UuidV7Generator::with_seed(104);
    uv_wrap.next_batch_at_into(4_096, 20_000, &mut uv_out);
    assert_eq!(uv_out.last().unwrap().sequence(), 4_095);
    uv_wrap.next_batch_at_into(4, 20_000, &mut uv_out);
    assert_eq!(uv_out[0].sequence(), 0);
    let uv_after: UuidV7 = uv_wrap.next_uuid_at(20_000);
    assert_eq!(uv_after.sequence(), 4);
}

#[test]
fn test_ulid_tls_lease_slots_batch_and_hi_rollover() {
    let ul_live: UlidGenerator = UlidGenerator::with_seed(200);
    assert!(ul_live.next_batch(0).is_empty());
    let live_batch: Vec<Ulid> = ul_live.next_batch(8);
    assert_eq!(live_batch.len(), 8);
    for pair in live_batch.windows(2) {
        assert!(pair[1] > pair[0]);
    }
    let ul_a: UlidGenerator = UlidGenerator::with_seed(201);
    let ul_b: UlidGenerator = UlidGenerator::with_seed(202);
    let ul_c: UlidGenerator = UlidGenerator::with_seed(203);
    let a0: Ulid = ul_a.next_ulid_at(30_000);
    let b0: Ulid = ul_b.next_ulid_at(30_000);
    let a1: Ulid = ul_a.next_ulid_at(30_000);
    assert!(a1 > a0);
    let mut out: Vec<Ulid> = Vec::with_capacity(512);
    ul_a.next_batch_at_into(8, 30_000, &mut out);
    assert_eq!(out.len(), 8);
    assert!(out[0] > a1);
    ul_a.next_batch_at_into(4, 35_000, &mut out);
    assert_eq!(out.len(), 4);
    let _: Ulid = ul_a.next_ulid_at(35_000);
    let _: Ulid = ul_b.next_ulid_at(30_000);
    let a2: Ulid = ul_a.next_ulid_at(36_000);
    assert!(a2 > *out.last().unwrap());
    ul_a.next_batch_at_into(512, 36_000, &mut out);
    assert_eq!(out.len(), 512);
    for pair in out.windows(2) {
        assert!(pair[1] > pair[0]);
    }
    let _: Ulid = ul_b.next_ulid_at(30_000);
    ul_a.next_batch_at_into(2, 36_000, &mut out);
    assert_eq!(out.len(), 2);
    let a3: Ulid = ul_a.next_ulid_at(36_000);
    assert!(a3 > *out.last().unwrap());
    ul_b.next_batch_at_into(8, 30_000, &mut out);
    assert_eq!(out.len(), 8);
    assert!(out[0] > b0);
    ul_c.next_batch_into(16, &mut out);
    assert_eq!(out.len(), 16);
    let ul_wrap: UlidGenerator = UlidGenerator::with_seed(204);
    let ul_evict: UlidGenerator = UlidGenerator::with_seed(205);
    let base_ts: u64 = 40_000;
    let first_wrap: Ulid = ul_wrap.next_ulid_at(base_ts);
    let mut prev: Ulid = first_wrap;
    let mut carried: bool = false;
    for _ in 0..65_537usize {
        let _: Ulid = ul_evict.next_ulid_at(base_ts);
        ul_wrap.next_batch_at_into(1, base_ts, &mut out);
        let cur: Ulid = out[0];
        assert!(cur > prev);
        if cur.timestamp_ms() == base_ts + 1 {
            carried = true;
            break;
        }
        prev = cur;
    }
    assert!(carried);
}

#[test]
fn test_ulid_and_uuidv7_encode_into_and_batch_formatting() {
    let ulid_ids: [Ulid; 3] = [
        Ulid::from_u128(0),
        Ulid::from_u128(0x018f_1234_5678_7abc_8def_0123_4567_89ab),
        Ulid::from_u128(u128::MAX),
    ];
    let mut u_arr: [u8; ULID_STR_LEN] = [0u8; ULID_STR_LEN];
    for id in ulid_ids {
        id.encode_into(&mut u_arr);
        assert_eq!(u_arr, id.encode_stack());
    }
    let mut u_batch: Vec<u8> = Vec::new();
    Ulid::encode_batch_into(&[], &mut u_batch);
    assert!(u_batch.is_empty());
    Ulid::encode_batch_into(&ulid_ids, &mut u_batch);
    assert_eq!(u_batch.len(), ulid_ids.len() * ULID_STR_LEN);
    for (idx, id) in ulid_ids.iter().enumerate() {
        let slice: &[u8] = &u_batch[idx * ULID_STR_LEN..(idx + 1) * ULID_STR_LEN];
        assert_eq!(slice, &id.encode_stack());
    }
    let uuid_ids: [UuidV7; 3] = [
        UuidV7::from_u128(0),
        UuidV7::from_u128(0x018f_1234_5678_7abc_8def_0123_4567_89ab),
        UuidV7::from_u128(u128::MAX),
    ];
    let mut v_arr: [u8; UUID_STR_LEN] = [0u8; UUID_STR_LEN];
    for id in uuid_ids {
        id.encode_into(&mut v_arr);
        assert_eq!(v_arr, id.encode_stack());
    }
    let mut v_batch: Vec<u8> = Vec::new();
    UuidV7::encode_batch_into(&[], &mut v_batch);
    assert!(v_batch.is_empty());
    UuidV7::encode_batch_into(&uuid_ids, &mut v_batch);
    assert_eq!(v_batch.len(), uuid_ids.len() * UUID_STR_LEN);
    for (idx, id) in uuid_ids.iter().enumerate() {
        let slice: &[u8] = &v_batch[idx * UUID_STR_LEN..(idx + 1) * UUID_STR_LEN];
        assert_eq!(slice, &id.encode_stack());
    }
    let odd_ulids: Vec<Ulid> = ulid_ids[..3].to_vec();
    Ulid::encode_batch_into(&odd_ulids, &mut u_batch);
    assert_eq!(u_batch.len(), 3 * ULID_STR_LEN);
    for (idx, id) in odd_ulids.iter().enumerate() {
        assert_eq!(
            &u_batch[idx * ULID_STR_LEN..(idx + 1) * ULID_STR_LEN],
            &id.encode_stack()
        );
    }
    let odd_uuids: Vec<UuidV7> = uuid_ids[..3].to_vec();
    UuidV7::encode_batch_into(&odd_uuids, &mut v_batch);
    assert_eq!(v_batch.len(), 3 * UUID_STR_LEN);
    for (idx, id) in odd_uuids.iter().enumerate() {
        assert_eq!(
            &v_batch[idx * UUID_STR_LEN..(idx + 1) * UUID_STR_LEN],
            &id.encode_stack()
        );
    }
    for sample in [
        0u64,
        5,
        9,
        10,
        42,
        99,
        100,
        999,
        12_345_678,
        123_456_789_012_345_678,
        u64::MAX,
    ] {
        let id: SnowflakeId = SnowflakeId::from_u64(sample);
        let text: String = id.to_string();
        assert_eq!(text, sample.to_string());
        assert_eq!(SnowflakeId::parse(&text).unwrap(), id);
        assert_eq!(SnowflakeId::from_str(&text).unwrap(), id);
    }
    for bad in [
        "",
        "123456789012345678901",
        "18446744073709551616",
        "99999999999999999999",
        "1234a678",
        "1234567890123456789a",
        "1234/678",
        "1234:678",
        "123x",
    ] {
        assert_eq!(
            SnowflakeId::parse(bad).unwrap_err(),
            IdError::InvalidSnowflakeString
        );
    }
    let ulid_strs: Vec<String> = ulid_ids.iter().map(|u: &Ulid| u.to_string()).collect();
    let mut parsed_ulids: Vec<Ulid> = Vec::new();
    assert!(Ulid::parse_batch_into(&Vec::<String>::new(), &mut parsed_ulids).is_ok());
    assert!(parsed_ulids.is_empty());
    assert!(Ulid::parse_batch_into(&ulid_strs, &mut parsed_ulids).is_ok());
    assert_eq!(parsed_ulids, ulid_ids);
    assert_eq!(
        Ulid::parse_batch_into(&["short"], &mut parsed_ulids).unwrap_err(),
        IdError::InvalidUlidLength
    );
    assert_eq!(
        Ulid::parse_batch_into(&["80000000000000000000000000"], &mut parsed_ulids).unwrap_err(),
        IdError::UlidOverflow
    );
    assert_eq!(
        Ulid::parse_batch_into(&["!0000000000000000000000000"], &mut parsed_ulids).unwrap_err(),
        IdError::InvalidUlidCharacter
    );
    assert_eq!(
        Ulid::parse_batch_into(&["0000000000000000000000000!"], &mut parsed_ulids).unwrap_err(),
        IdError::InvalidUlidCharacter
    );
    assert_eq!(
        Ulid::parse_batch_into(&["short", ulid_strs[0].as_str()], &mut parsed_ulids).unwrap_err(),
        IdError::InvalidUlidLength
    );
    assert_eq!(
        Ulid::parse_batch_into(&[ulid_strs[0].as_str(), "short"], &mut parsed_ulids).unwrap_err(),
        IdError::InvalidUlidLength
    );
    assert_eq!(
        Ulid::parse_batch_into(
            &[ulid_strs[0].as_str(), "80000000000000000000000000"],
            &mut parsed_ulids
        )
        .unwrap_err(),
        IdError::UlidOverflow
    );
    assert_eq!(
        Ulid::parse_batch_into(
            &["!0000000000000000000000000", ulid_strs[0].as_str()],
            &mut parsed_ulids
        )
        .unwrap_err(),
        IdError::InvalidUlidCharacter
    );
    assert!(Ulid::parse_batch_into(&ulid_strs[..2], &mut parsed_ulids).is_ok());
    assert_eq!(parsed_ulids, ulid_ids[..2]);
    let uuid_strs: Vec<String> = uuid_ids.iter().map(|u: &UuidV7| u.to_string()).collect();
    let mut parsed_uuids: Vec<UuidV7> = Vec::new();
    assert!(UuidV7::parse_batch_into(&Vec::<String>::new(), &mut parsed_uuids).is_ok());
    assert!(parsed_uuids.is_empty());
    assert!(UuidV7::parse_batch_into(&uuid_strs, &mut parsed_uuids).is_ok());
    assert_eq!(parsed_uuids, uuid_ids);
    let compact_uuid_str0: String =
        String::from_utf8(uuid_ids[0].encode_compact_stack().to_vec()).unwrap();
    let compact_uuid_str: String =
        String::from_utf8(uuid_ids[1].encode_compact_stack().to_vec()).unwrap();
    assert!(UuidV7::parse_batch_into(&[compact_uuid_str.as_str()], &mut parsed_uuids).is_ok());
    assert_eq!(parsed_uuids, vec![uuid_ids[1]]);
    assert!(
        UuidV7::parse_batch_into(
            &[compact_uuid_str0.as_str(), compact_uuid_str.as_str()],
            &mut parsed_uuids
        )
        .is_ok()
    );
    assert_eq!(parsed_uuids, uuid_ids[..2]);
    assert!(
        UuidV7::parse_batch_into(
            &[uuid_strs[0].as_str(), compact_uuid_str.as_str()],
            &mut parsed_uuids
        )
        .is_ok()
    );
    assert_eq!(parsed_uuids, uuid_ids[..2]);
    assert_eq!(
        UuidV7::parse_batch_into(&["not-a-uuid"], &mut parsed_uuids).unwrap_err(),
        IdError::InvalidUuidFormat
    );
    assert_eq!(
        UuidV7::parse_batch_into(&["not-a-uuid", uuid_strs[0].as_str()], &mut parsed_uuids)
            .unwrap_err(),
        IdError::InvalidUuidFormat
    );
    assert_eq!(
        UuidV7::parse_batch_into(&[uuid_strs[0].as_str(), "not-a-uuid"], &mut parsed_uuids)
            .unwrap_err(),
        IdError::InvalidUuidFormat
    );
    assert_eq!(
        UuidV7::parse_batch_into(
            &[
                uuid_strs[0].as_str(),
                "018f1234x5678-7abc-8def-0123456789ab"
            ],
            &mut parsed_uuids
        )
        .unwrap_err(),
        IdError::InvalidUuidFormat
    );
    assert_eq!(
        UuidV7::parse_batch_into(
            &[
                uuid_strs[0].as_str(),
                "018f1234-5678-7abc-8def-0123456789ag"
            ],
            &mut parsed_uuids
        )
        .unwrap_err(),
        IdError::InvalidUuidFormat
    );
    assert_eq!(
        UuidV7::parse_batch_into(&["018f1234x5678-7abc-8def-0123456789ab"], &mut parsed_uuids)
            .unwrap_err(),
        IdError::InvalidUuidFormat
    );
    assert_eq!(
        UuidV7::parse_batch_into(&["018f1234-5678-7abc-8def-0123456789ag"], &mut parsed_uuids)
            .unwrap_err(),
        IdError::InvalidUuidFormat
    );
    let mut even_enc: Vec<u8> = Vec::new();
    Ulid::encode_batch_into(&ulid_ids[..2], &mut even_enc);
    assert_eq!(even_enc.len(), ULID_STR_LEN * 2);
    UuidV7::encode_batch_into(&uuid_ids[..2], &mut even_enc);
    assert_eq!(even_enc.len(), UUID_STR_LEN * 2);
    let sf_strs: [&str; 4] = [
        "0",
        "1234567890123456",
        "1234567890123456789",
        "18446744073709551615",
    ];
    let mut parsed_sf: Vec<SnowflakeId> = Vec::new();
    assert!(SnowflakeId::parse_batch_into(&Vec::<&str>::new(), &mut parsed_sf).is_ok());
    assert!(parsed_sf.is_empty());
    assert!(SnowflakeId::parse_batch_into(&sf_strs, &mut parsed_sf).is_ok());
    assert_eq!(
        parsed_sf,
        vec![
            SnowflakeId::from_u64(0),
            SnowflakeId::from_u64(1_234_567_890_123_456),
            SnowflakeId::from_u64(1_234_567_890_123_456_789),
            SnowflakeId::from_u64(u64::MAX),
        ]
    );
    assert!(SnowflakeId::parse_batch_into(&sf_strs[..3], &mut parsed_sf).is_ok());
    assert_eq!(parsed_sf.len(), 3);
    assert_eq!(
        SnowflakeId::parse_batch_into(&["1234a678"], &mut parsed_sf).unwrap_err(),
        IdError::InvalidSnowflakeString
    );
    assert_eq!(
        SnowflakeId::parse_batch_into(&["1234567890123456a8"], &mut parsed_sf).unwrap_err(),
        IdError::InvalidSnowflakeString
    );
    assert_eq!(
        SnowflakeId::parse_batch_into(&["12345678a012345678"], &mut parsed_sf).unwrap_err(),
        IdError::InvalidSnowflakeString
    );
    assert_eq!(
        SnowflakeId::parse_batch_into(&["1234a6789012345678"], &mut parsed_sf).unwrap_err(),
        IdError::InvalidSnowflakeString
    );
    assert_eq!(
        SnowflakeId::parse_batch_into(&["0", "1234a678"], &mut parsed_sf).unwrap_err(),
        IdError::InvalidSnowflakeString
    );
    assert_eq!(
        SnowflakeId::parse_batch_into(&["1234a678", "0"], &mut parsed_sf).unwrap_err(),
        IdError::InvalidSnowflakeString
    );
    let valid_u: String = ulid_ids[1].to_string();
    assert_eq!(
        Ulid::parse_batch_into(
            &[
                valid_u.as_str(),
                valid_u.as_str(),
                valid_u.as_str(),
                "SHORT"
            ],
            &mut parsed_ulids
        )
        .unwrap_err(),
        IdError::InvalidUlidLength
    );
    assert_eq!(
        Ulid::parse_batch_into(
            &[
                valid_u.as_str(),
                valid_u.as_str(),
                valid_u.as_str(),
                "80000000000000000000000000"
            ],
            &mut parsed_ulids
        )
        .unwrap_err(),
        IdError::UlidOverflow
    );
    let valid_v: String = uuid_ids[1].to_string();
    let compact_v: String = String::from_utf8(uuid_ids[1].encode_compact_stack().to_vec()).unwrap();
    assert!(
        UuidV7::parse_batch_into(
            &[
                valid_v.as_str(),
                valid_v.as_str(),
                valid_v.as_str(),
                compact_v.as_str()
            ],
            &mut parsed_uuids
        )
        .is_ok()
    );
    assert_eq!(parsed_uuids.len(), 4);
    assert_eq!(
        UuidV7::parse_batch_into(
            &[
                valid_v.as_str(),
                valid_v.as_str(),
                valid_v.as_str(),
                "018f1234x5678-7abc-8def-0123456789ab"
            ],
            &mut parsed_uuids
        )
        .unwrap_err(),
        IdError::InvalidUuidFormat
    );
    assert_eq!(
        UuidV7::parse_batch_into(
            &[
                valid_v.as_str(),
                valid_v.as_str(),
                valid_v.as_str(),
                "018f1234-5678-7abc-8def-0123456789ag"
            ],
            &mut parsed_uuids
        )
        .unwrap_err(),
        IdError::InvalidUuidFormat
    );
    let lower_u: String = valid_u.to_lowercase();
    assert_eq!(Ulid::parse(&lower_u).unwrap().to_string(), valid_u);
    assert!(
        Ulid::parse_batch_into(
            &[
                valid_u.as_str(),
                lower_u.as_str(),
                valid_u.as_str(),
                valid_u.as_str()
            ],
            &mut parsed_ulids
        )
        .is_ok()
    );
    assert_eq!(parsed_ulids.len(), 4);
    let mut parsed_sf: Vec<SnowflakeId> = Vec::new();
    let sf_mix: [&str; 5] = [
        "1234567890123456",
        "12345678901234567",
        "123456789012345678",
        "1234567890123456789",
        "42",
    ];
    SnowflakeId::parse_batch_into(&sf_mix, &mut parsed_sf).unwrap();
    assert_eq!(parsed_sf.len(), 5);
    assert_eq!(parsed_sf[0].as_u64(), 1_234_567_890_123_456);
    assert_eq!(parsed_sf[3].as_u64(), 1_234_567_890_123_456_789);
    assert_eq!(parsed_sf[4].as_u64(), 42);
    assert_eq!(
        SnowflakeId::parse_batch_into(
            &[
                "1234567890123456789",
                "1234567890123456789",
                "1234567890123456789",
                "123456789012345x789"
            ],
            &mut parsed_sf
        )
        .unwrap_err(),
        IdError::InvalidSnowflakeString
    );
    assert_eq!(
        SnowflakeId::parse_batch_into(
            &[
                "1234567890123456789",
                "1234567890123456789",
                "1234567890123456789",
                "123456789012345678x"
            ],
            &mut parsed_sf
        )
        .unwrap_err(),
        IdError::InvalidSnowflakeString
    );
    assert_eq!(
        SnowflakeId::parse_batch_into(
            &[
                "1234567890123456789",
                "1234567890123456789",
                "1234567890123456789",
                "18446744073709551615"
            ],
            &mut parsed_sf
        ),
        Ok(())
    );
    assert_eq!(parsed_sf[3].as_u64(), u64::MAX);
    let sample_uuid: UuidV7 = UuidV7::from_u128(0x018f_1234_5678_7abc_8def_0123_4567_89ab);
    assert_eq!(UuidV7::from_bytes(sample_uuid.to_bytes()), sample_uuid);
    let sf_edge_ids: Vec<SnowflakeId> = vec![
        SnowflakeId::from_u64(10_000_000_000_000_000),
        SnowflakeId::from_u64(99_999_999_999_999_999),
        SnowflakeId::from_u64(100_000_000_000_000_000),
        SnowflakeId::from_u64(999_999_999_999_999_999),
        SnowflakeId::from_u64(1_000_000_000_000_000_000),
        SnowflakeId::from_u64(9_999_999_999_999_999_999),
        SnowflakeId::from_u64(10_000_000_000_000_000_000),
        SnowflakeId::from_u64(u64::MAX),
        SnowflakeId::from_u64(0),
        SnowflakeId::from_u64(1_234_567_890_123_456_789),
        SnowflakeId::from_u64(9_999_999_999_999_999),
    ];
    let mut sf_edge_out: Vec<u8> = Vec::new();
    SnowflakeId::format_batch_into(&sf_edge_ids, &mut sf_edge_out);
    let mut sf_edge_expected: String = String::new();
    for id in &sf_edge_ids {
        sf_edge_expected.push_str(&id.to_string());
        sf_edge_expected.push('\n');
    }
    assert_eq!(sf_edge_out, sf_edge_expected.as_bytes());
    let mut sf_even_out: Vec<u8> = Vec::new();
    SnowflakeId::format_batch_into(&sf_edge_ids[..8], &mut sf_even_out);
    let mut sf_even_expected: String = String::new();
    for id in &sf_edge_ids[..8] {
        sf_even_expected.push_str(&id.to_string());
        sf_even_expected.push('\n');
    }
    assert_eq!(sf_even_out, sf_even_expected.as_bytes());
    let mut uv_batch: Vec<UuidV7> = Vec::new();
    for i in 0..9u128 {
        uv_batch.push(UuidV7::from_u128(
            sample_uuid.as_u128().wrapping_add(i * 0x1000_0001),
        ));
    }
    let mut uv_out: Vec<u8> = Vec::new();
    for n in 0..=9usize {
        UuidV7::encode_batch_into(&uv_batch[..n], &mut uv_out);
        let mut expected: Vec<u8> = Vec::new();
        for u in &uv_batch[..n] {
            expected.extend_from_slice(u.to_string().as_bytes());
        }
        assert_eq!(uv_out, expected);
    }
}

#[test]
fn test_tls_batch_tail_and_epoch_overflow_coverage() {
    let sf: SnowflakeGenerator = SnowflakeGenerator::new(5).unwrap();
    let ts: u64 = DEFAULT_SNOWFLAKE_EPOCH_MS + 10_000;
    let first_sf: SnowflakeId = sf.next_id_at(ts);
    let mut sf_tail: Vec<SnowflakeId> = Vec::new();
    sf.next_batch_at_into(13, ts, &mut sf_tail);
    assert_eq!(sf_tail.len(), 13);
    assert!(sf_tail[0] > first_sf);
    for pair in sf_tail.windows(2) {
        assert!(pair[1] > pair[0]);
    }
    let sf_ov: SnowflakeGenerator = SnowflakeGenerator::with_epoch(3, u64::MAX).unwrap();
    let mut prev_ov: SnowflakeId = sf_ov.next_id_at(u64::MAX);
    for _ in 0..4_100usize {
        let cur: SnowflakeId = sf_ov.next_id_at(u64::MAX);
        assert!(cur > prev_ov);
        prev_ov = cur;
    }
    let uv: UuidV7Generator = UuidV7Generator::with_seed(77);
    let first_uv: UuidV7 = uv.next_uuid_at(1_700_000_050_000);
    let mut uv_tail: Vec<UuidV7> = Vec::new();
    uv.next_batch_at_into(7, 1_700_000_050_000, &mut uv_tail);
    assert_eq!(uv_tail.len(), 7);
    assert!(uv_tail[0] > first_uv);
    for pair in uv_tail.windows(2) {
        assert!(pair[1] > pair[0]);
    }
}

#[test]
fn test_snowflake_base62_all_lengths_and_ten_char_decode() {
    let samples: [(u64, usize); 14] = [
        (0, 1),
        (61, 1),
        (62, 2),
        (3_843, 2),
        (3_844, 3),
        (238_327, 3),
        (238_328, 4),
        (14_776_335, 4),
        (14_776_336, 5),
        (56_800_235_583, 6),
        (56_800_235_584, 7),
        (56_800_235_584 * 62 + 123, 8),
        (56_800_235_584 * 3_844 + 456, 9),
        (56_800_235_584 * 238_328 + 789, 10),
    ];
    for (raw, expected_len) in samples {
        let id: SnowflakeId = SnowflakeId::from_u64(raw);
        let (buf, len): ([u8; 11], usize) = id.encode_base62_stack();
        let s: String = id.to_base62();
        assert_eq!(len, expected_len);
        assert_eq!(s.as_bytes(), &buf[..len]);
        assert_eq!(SnowflakeId::from_base62(&s), Ok(id));
    }
    for raw in [
        56_800_235_584u64 * 14_776_336,
        9_223_372_036_854_775_807u64,
        u64::MAX,
    ] {
        let id: SnowflakeId = SnowflakeId::from_u64(raw);
        let (buf, len): ([u8; 11], usize) = id.encode_base62_stack();
        let s: String = id.to_base62();
        assert_eq!(len, 11);
        assert_eq!(s.as_bytes(), &buf[..len]);
        assert_eq!(SnowflakeId::from_base62(&s), Ok(id));
    }
    assert_eq!(
        SnowflakeId::from_base62("123456789!"),
        Err(IdError::InvalidSnowflakeString)
    );
    assert_eq!(
        SnowflakeId::from_base62("1234567890!"),
        Err(IdError::InvalidSnowflakeString)
    );
    assert_eq!(
        SnowflakeId::from_base62("zzzzzzzzzzz"),
        Err(IdError::InvalidSnowflakeString)
    );
}

#[test]
fn test_wave25_parse_swar_and_compact_uuidv7_batch_coverage() {
    for (text, expected) in [
        ("0", 0u64),
        ("9", 9u64),
        ("42", 42u64),
        ("999", 999u64),
        ("1234", 1_234u64),
        ("12345", 12_345u64),
        ("123456", 123_456u64),
        ("1234567", 1_234_567u64),
        ("12345678", 12_345_678u64),
        ("123456789", 123_456_789u64),
        ("123456789012345", 123_456_789_012_345u64),
        ("10000000000000000000", 10_000_000_000_000_000_000u64),
        ("18446744073709551615", u64::MAX),
    ] {
        assert_eq!(
            SnowflakeId::parse(text),
            Ok(SnowflakeId::from_u64(expected))
        );
    }
    for bad in [
        "a",
        "1a",
        "12a",
        "12a4",
        "1234a",
        "12345a",
        "123456a",
        "1234567a",
        "1234567890a2345",
        "18446744073709551616",
        "18450000000000000000",
        "1844674407370955161a",
    ] {
        assert_eq!(
            SnowflakeId::parse(bad),
            Err(IdError::InvalidSnowflakeString)
        );
    }
    let gen_v7: UuidV7Generator = UuidV7Generator::new();
    let ids: Vec<UuidV7> = (0..5usize).map(|_: usize| gen_v7.next_uuid()).collect();
    let compact: Vec<String> = ids
        .iter()
        .map(|id: &UuidV7| {
            let mut s: String = String::with_capacity(32);
            for byte in id.to_bytes() {
                assert!(write!(s, "{byte:02x}").is_ok());
            }
            s
        })
        .collect();
    let compact_refs: Vec<&str> = compact.iter().map(String::as_str).collect();
    let mut parsed: Vec<UuidV7> = Vec::new();
    assert!(UuidV7::parse_batch_into(&compact_refs, &mut parsed).is_ok());
    assert_eq!(parsed, ids);
    let bad_compact: [&str; 4] = [
        compact_refs[0],
        compact_refs[1],
        compact_refs[2],
        "018f4b7e1c2d7a3b8c9d0e1f2a3b4c5z",
    ];
    assert_eq!(
        UuidV7::parse_batch_into(&bad_compact, &mut parsed),
        Err(IdError::InvalidUuidFormat)
    );
    let hyphen: String = ids[3].to_string();
    let mixed: [&str; 4] = [compact_refs[0], compact_refs[1], compact_refs[2], &hyphen];
    assert!(UuidV7::parse_batch_into(&mixed, &mut parsed).is_ok());
    assert_eq!(parsed.as_slice(), &ids[..4]);
}

#[test]
fn test_wave26_base62_lengths_and_uuidv7_hyphen_coverage() {
    let samples: [u64; 11] = [
        0,
        62,
        3_844,
        238_328,
        14_776_336,
        916_132_832,
        56_800_235_584,
        3_521_614_606_208,
        218_340_105_584_896,
        13_537_086_546_263_552,
        u64::MAX,
    ];
    for val in samples {
        let id: SnowflakeId = SnowflakeId::from_u64(val);
        let s: String = id.to_base62();
        let (buf, len): ([u8; 11], usize) = id.encode_base62_stack();
        assert_eq!(&buf[..len], s.as_bytes());
        assert_eq!(SnowflakeId::from_base62(&s), Ok(id));
    }
    for bad in [
        "",
        "!",
        "a!",
        "ab!",
        "abc!",
        "abcd!",
        "abcde!",
        "abcdef!",
        "abcdefg!",
        "abcdefgh!",
        "abcdefghi!",
        "abcdefghij!",
        "abcdefghijkl",
    ] {
        assert_eq!(
            SnowflakeId::from_base62(bad),
            Err(IdError::InvalidSnowflakeString)
        );
    }
    let valid: &str = "018f4b7e-1c2d-7a3b-8c9d-0e1f2a3b4c5d";
    assert!(UuidV7::parse(valid).is_ok());
    for bad_uuid in [
        "018f4b7eX1c2d-7a3b-8c9d-0e1f2a3b4c5d",
        "018f4b7e-1c2dX7a3b-8c9d-0e1f2a3b4c5d",
        "018f4b7e-1c2d-7a3bX8c9d-0e1f2a3b4c5d",
        "018f4b7e-1c2d-7a3b-8c9dX0e1f2a3b4c5d",
        "018f4b7e-1c2d-7a3b-8c9d-0e1f2a3b4c5z",
    ] {
        assert_eq!(UuidV7::parse(bad_uuid), Err(IdError::InvalidUuidFormat));
    }
}

#[test]
fn test_wave27_snowflake_uuidv7_batch_lease_and_overflow_coverage() {
    let sf: SnowflakeGenerator = SnowflakeGenerator::with_epoch(3, 1_000).unwrap();
    let sf_other: SnowflakeGenerator = SnowflakeGenerator::with_epoch(4, 1_000).unwrap();
    let mut sf_buf: Vec<SnowflakeId> = Vec::new();
    sf.next_batch_at_into(8_146, 2_000, &mut sf_buf);
    assert_eq!(sf_buf.len(), 8_146);
    sf.next_batch_at_into(100, 2_001, &mut sf_buf);
    assert_eq!(sf_buf.len(), 100);
    sf_other.next_batch_at_into(16, 2_500, &mut sf_buf);
    assert_eq!(sf_buf.len(), 16);
    sf.next_batch_at_into(16, 3_000, &mut sf_buf);
    assert_eq!(sf_buf.len(), 16);
    sf.next_batch_at_into(16, 3_001, &mut sf_buf);
    assert_eq!(sf_buf.len(), 16);
    let sf_near_max: SnowflakeGenerator = SnowflakeGenerator::with_epoch(5, 0).unwrap();
    let max_ts_41: u64 = (1u64 << 41) - 1;
    sf_near_max.next_batch_at_into(8, max_ts_41 - 10, &mut sf_buf);
    assert_eq!(sf_buf.len(), 8);
    let sf_ov: SnowflakeGenerator = SnowflakeGenerator::with_epoch(6, u64::MAX - 5).unwrap();
    sf_ov.next_batch_at_into(4_096, u64::MAX, &mut sf_buf);
    assert_eq!(sf_buf.len(), 4_096);
    sf_ov.next_batch_at_into(16, u64::MAX, &mut sf_buf);
    assert_eq!(sf_buf.len(), 16);

    let uv: UuidV7Generator = UuidV7Generator::with_seed(123);
    let mut uv_buf: Vec<UuidV7> = Vec::new();
    uv.next_batch_at_into(8_146, 5_000, &mut uv_buf);
    assert_eq!(uv_buf.len(), 8_146);
    uv.next_batch_at_into(100, 5_001, &mut uv_buf);
    assert_eq!(uv_buf.len(), 100);
    let uv_near_max: UuidV7Generator = UuidV7Generator::with_seed(456);
    let max_ts_48: u64 = (1u64 << 48) - 1;
    uv_near_max.next_batch_at_into(8, max_ts_48 - 10, &mut uv_buf);
    assert_eq!(uv_buf.len(), 8);
}

#[test]
fn test_wave28_ulid_batch_full_lease_and_format_mid_coverage() {
    let ul: UlidGenerator = UlidGenerator::with_seed(901);
    let mut ul_buf: Vec<Ulid> = Vec::new();
    ul.next_batch_at_into(4_096, 50_000, &mut ul_buf);
    assert_eq!(ul_buf.len(), 4_096);
    ul.next_batch_at_into(8, 50_000, &mut ul_buf);
    assert_eq!(ul_buf.len(), 8);
    ul.next_batch_at_into(8, 50_001, &mut ul_buf);
    assert_eq!(ul_buf.len(), 8);
    let mut dec_buf: [u8; 20] = [0u8; 20];
    for val in [
        0u64,
        7,
        42,
        512,
        9_999,
        10_000,
        123_456,
        99_999_999,
        100_000_000,
        123_456_789_012,
        9_999_999_999_999_999,
        10_000_000_000_000_000,
        u64::MAX,
    ] {
        let len: usize = SnowflakeId::from_u64(val).format_into(&mut dec_buf);
        assert_eq!(from_utf8(&dec_buf[..len]).unwrap(), val.to_string());
    }
}

#[test]
fn test_wave29_base62_overflow_boundary_coverage() {
    assert_eq!(
        SnowflakeId::from_base62("LygHa16AHYF").unwrap().as_u64(),
        u64::MAX
    );
    assert_eq!(
        SnowflakeId::from_base62("LygHa16AHYG").unwrap_err(),
        IdError::InvalidSnowflakeString
    );
    assert_eq!(
        SnowflakeId::from_base62("LygHa16AHZ0").unwrap_err(),
        IdError::InvalidSnowflakeString
    );
    assert_eq!(SnowflakeId::from_base62("0000000000").unwrap().as_u64(), 0);
    assert_eq!(
        SnowflakeId::from_base62("zzzzzzzzz!").unwrap_err(),
        IdError::InvalidSnowflakeString
    );
}

#[test]
fn test_wave30_uuidv7_write_uuid_run_parity_and_short_batch_coverage() {
    let batch_gen: UuidV7Generator = UuidV7Generator::with_seed(0x5eed_cafe_1234_5678);
    let single_gen: UuidV7Generator = UuidV7Generator::with_seed(0x5eed_cafe_1234_5678);
    let mut batch: Vec<UuidV7> = Vec::new();
    batch_gen.next_batch_at_into(3, 77_000, &mut batch);
    assert_eq!(batch.len(), 3);
    for id in &batch {
        assert_eq!(*id, single_gen.next_uuid_at(77_000));
    }
    batch_gen.next_batch_at_into(7, 77_001, &mut batch);
    assert_eq!(batch.len(), 7);
    for id in &batch {
        assert_eq!(*id, single_gen.next_uuid_at(77_001));
    }
    for pair in batch.windows(2) {
        assert!(pair[1] > pair[0]);
    }
}

#[test]
fn test_wave31_live_batch_fused_tls_all_paths_coverage() {
    let sf_gen: SnowflakeGenerator = SnowflakeGenerator::new(11).unwrap();
    let mut sf_out: Vec<SnowflakeId> = Vec::with_capacity(64);
    sf_gen.next_batch_into(0, &mut sf_out);
    assert!(sf_out.is_empty());
    sf_gen.next_batch_into(8, &mut sf_out);
    assert_eq!(sf_out.len(), 8);
    let first_last: SnowflakeId = *sf_out.last().unwrap();
    sf_gen.next_batch_into(8, &mut sf_out);
    assert_eq!(sf_out.len(), 8);
    assert!(sf_out[0] > first_last);
    let sf_vec: Vec<SnowflakeId> = sf_gen.next_batch(8);
    assert_eq!(sf_vec.len(), 8);
    assert!(sf_vec[0] > *sf_out.last().unwrap());
    sf_gen.next_batch_into(5_000, &mut sf_out);
    assert_eq!(sf_out.len(), 5_000);
    sf_gen.next_batch_into(4, &mut sf_out);
    assert_eq!(sf_out.len(), 4);
    thread::sleep(Duration::from_millis(10));
    sf_gen.next_batch_into(4, &mut sf_out);
    assert_eq!(sf_out.len(), 4);

    let uv_gen: UuidV7Generator = UuidV7Generator::with_seed(0x1122_3344_5566_7788);
    let mut uv_out: Vec<UuidV7> = Vec::with_capacity(64);
    uv_gen.next_batch_into(0, &mut uv_out);
    assert!(uv_out.is_empty());
    uv_gen.next_batch_into(8, &mut uv_out);
    assert_eq!(uv_out.len(), 8);
    let uv_last: UuidV7 = *uv_out.last().unwrap();
    uv_gen.next_batch_into(8, &mut uv_out);
    assert_eq!(uv_out.len(), 8);
    assert!(uv_out[0] > uv_last);
    let uv_vec: Vec<UuidV7> = uv_gen.next_batch(8);
    assert_eq!(uv_vec.len(), 8);
    assert!(uv_vec[0] > *uv_out.last().unwrap());
    uv_gen.next_batch_into(5_000, &mut uv_out);
    assert_eq!(uv_out.len(), 5_000);
    uv_gen.next_batch_into(4, &mut uv_out);
    assert_eq!(uv_out.len(), 4);
    thread::sleep(Duration::from_millis(10));
    uv_gen.next_batch_into(4, &mut uv_out);
    assert_eq!(uv_out.len(), 4);
}
