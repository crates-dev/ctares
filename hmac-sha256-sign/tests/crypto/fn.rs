use super::*;

#[test]
fn test_sha256_and_rfc4231_hmac_standard_vectors() {
    assert_eq!(
        Sha256::hex_encode(&Sha256::digest(b"abc")),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let key1: [u8; 20] = [0x0b; 20];
    assert_eq!(
        Sha256::hex_encode(&HmacSha256Key::hmac_sha256(&key1, b"Hi There")),
        "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
    );
    assert_eq!(
        Sha256::hex_encode(&HmacSha256Key::hmac_sha256(
            b"Jefe",
            b"what do ya want for nothing?"
        )),
        "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
    );
    let key6: [u8; 131] = [0xaa; 131];
    assert_eq!(
        Sha256::hex_encode(&HmacSha256Key::hmac_sha256(
            &key6,
            b"Test Using Larger Than Block-Size Key - Hash Key First"
        )),
        "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
    );
    assert!(Sha256::constant_time_eq(b"secret", b"secret"));
    assert!(!Sha256::constant_time_eq(b"secret", b"secreT"));
    assert!(!Sha256::constant_time_eq(b"secret", b"short"));
}

#[test]
fn test_rfc5869_hkdf_sha256_vector_1() {
    let ikm: [u8; 22] = [0x0b; 22];
    let salt: Vec<u8> = Sha256::hex_decode("000102030405060708090a0b0c").unwrap();
    let info: Vec<u8> = Sha256::hex_decode("f0f1f2f3f4f5f6f7f8f9").unwrap();
    let mut okm: [u8; 42] = [0u8; 42];
    assert!(HkdfSha256::derive(&salt, &ikm, &info, &mut okm));
    assert_eq!(
        Sha256::hex_encode(&okm),
        "3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf34007208d5b887185865"
    );
}

#[test]
fn test_rfc6238_totp_sha256_and_signed_tokens() {
    let secret: &[u8] = b"12345678901234567890123456789012";
    assert_eq!(TotpSha256::totp_sha256(secret, 59, 30, 8), 46_119_246);
    assert_eq!(
        TotpSha256::totp_sha256(secret, 1_111_111_109, 30, 8),
        68_084_774
    );
    assert!(TotpSha256::verify_totp_sha256(
        secret, 46_119_246, 89, 30, 8, 1
    ));
    assert!(!TotpSha256::verify_totp_sha256(
        secret, 46_119_246, 150, 30, 8, 1
    ));
    let codec: SignedTokenCodec = SignedTokenCodec::new(b"signing-key");
    let token: String = codec.sign(b"user:42", 2_000);
    assert_eq!(codec.verify_utf8(&token, 1_500).as_deref(), Some("user:42"));
    assert_eq!(codec.verify(&token, 2_001), None);
    let mut tampered: String = token.clone();
    tampered.push('x');
    assert_eq!(codec.verify(&tampered, 1_500), None);
    let b64: String = Base64Url::encode(b"hello world!");
    assert_eq!(
        Base64Url::decode(&b64).as_deref(),
        Some(b"hello world!".as_slice())
    );
}

#[test]
fn test_sha256_streaming_all_block_boundaries_and_hex_errors() {
    assert_eq!(
        Sha256::hex_encode(&Sha256::digest(b"")),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    for exact_len in [16usize, 32usize] {
        let exact_data: Vec<u8> = (0..exact_len)
            .map(|i: usize| (i as u8).wrapping_mul(11))
            .collect();
        let mut h_exact: Sha256 = Sha256::new();
        h_exact.update(&exact_data);
        assert_eq!(Sha256::digest(&exact_data), h_exact.finalize());
    }
    let lengths: [usize; 12] = [0, 1, 55, 56, 63, 64, 65, 119, 120, 128, 192, 257];
    for len in lengths {
        let mut data: Vec<u8> = Vec::with_capacity(len);
        let mut i: usize = 0;
        while i < len {
            data.push((i as u8).wrapping_mul(31).wrapping_add(7));
            i += 1;
        }
        let oneshot: [u8; 32] = Sha256::digest(&data);
        let mut hasher_default: Sha256 = Sha256::default();
        hasher_default.update(&data);
        assert_eq!(hasher_default.finalize(), oneshot);
        let mut hasher_chunked: Sha256 = Sha256::new();
        let split1: usize = len.min(10);
        let split2: usize = len.min(20);
        hasher_chunked.update(&data[..split1]);
        hasher_chunked.update(&data[split1..split2]);
        hasher_chunked.update(&data[split2..]);
        assert_eq!(hasher_chunked.finalize(), oneshot);
    }
    let mut exact_block_hasher: Sha256 = Sha256::new();
    let block64: [u8; 64] = [0x5a; 64];
    exact_block_hasher.update(&block64[..10]);
    exact_block_hasher.update(&block64[10..]);
    exact_block_hasher.update(&block64);
    let combined128: [u8; 128] = [0x5a; 128];
    assert_eq!(exact_block_hasher.finalize(), Sha256::digest(&combined128));
    assert_eq!(Sha256::hex_encode(b""), "");
    assert_eq!(Sha256::hex_decode(""), Some(Vec::new()));
    assert_eq!(
        Sha256::hex_decode("DEADBEEF"),
        Some(vec![0xde, 0xad, 0xbe, 0xef])
    );
    let full_digest_hex: String = Sha256::hex_encode(&Sha256::digest(b"abc"));
    assert_eq!(
        Sha256::hex_decode(&full_digest_hex).as_deref(),
        Some(Sha256::digest(b"abc").as_slice())
    );
    let mut bad_hex_64: String = full_digest_hex.clone();
    bad_hex_64.replace_range(10..11, "g");
    assert_eq!(Sha256::hex_decode(&bad_hex_64), None);
    let mut bad_hex_64_lo: String = full_digest_hex;
    bad_hex_64_lo.replace_range(11..12, "!");
    assert_eq!(Sha256::hex_decode(&bad_hex_64_lo), None);
    assert_eq!(Sha256::hex_decode("abc"), None);
    assert_eq!(Sha256::hex_decode("zz"), None);
    assert_eq!(Sha256::hex_decode("0g"), None);
    let a32: [u8; 32] = [0x11; 32];
    let mut b32: [u8; 32] = [0x11; 32];
    assert!(Sha256::constant_time_eq(&a32, &b32));
    b32[0] = 0x12;
    assert!(!Sha256::constant_time_eq(&a32, &b32));
    assert!(Sha256::constant_time_eq(b"", b""));
}

#[test]
fn test_hmac_key_variants_and_hkdf_edge_cases() {
    let short_key: HmacSha256Key = HmacSha256Key::new(b"short-key");
    let key32: HmacSha256Key = HmacSha256Key::new(&[0x33; 32]);
    let key64: HmacSha256Key = HmacSha256Key::new(&[0x44; 64]);
    let key131: HmacSha256Key = HmacSha256Key::new(&[0xaa; 131]);
    let msg: &[u8] = b"Test Using Larger Than Block-Size Key - Hash Key First";
    assert_eq!(
        key131.sign(msg),
        HmacSha256Key::hmac_sha256(&[0xaa; 131], msg)
    );
    assert!(key131.verify(msg, &HmacSha256Key::hmac_sha256(&[0xaa; 131], msg)));
    assert!(!key131.verify(msg, &[0u8; 32]));
    assert!(!key131.verify(msg, &[0u8; 16]));
    assert_eq!(
        short_key.sign_parts(&[b"hello ", b"world"]),
        short_key.sign(b"hello world")
    );
    assert_eq!(
        key32.sign(b""),
        HmacSha256Key::hmac_sha256(&[0x33; 32], b"")
    );
    assert_eq!(
        key64.sign(&[0x77; 128]),
        HmacSha256Key::hmac_sha256(&[0x44; 64], &[0x77; 128])
    );
    let ikm: [u8; 22] = [0x0b; 22];
    let mut okm: [u8; 42] = [0u8; 42];
    assert!(HkdfSha256::derive(b"", &ikm, b"", &mut okm));
    assert_eq!(
        Sha256::hex_encode(&okm),
        "8da4e775a563c18f715f802a063c5a31b8a11f5c5ee1879ec3454e5f3c738d2d9d201395faa4b61a96c8"
    );
    let mut empty_out: [u8; 0] = [];
    assert!(HkdfSha256::derive(b"salt", &ikm, b"info", &mut empty_out));
    let mut oversize: Vec<u8> = vec![0u8; 255 * 32 + 1];
    assert!(!HkdfSha256::derive(b"salt", &ikm, b"info", &mut oversize));
}

#[test]
fn test_base64url_simd_scalar_padding_and_malformed_inputs() {
    let lengths: [usize; 14] = [0, 1, 2, 3, 12, 15, 47, 48, 49, 50, 51, 52, 53, 100];
    for len in lengths {
        let mut raw: Vec<u8> = Vec::with_capacity(len);
        let mut i: usize = 0;
        while i < len {
            raw.push((i as u8).wrapping_mul(17).wrapping_add(3));
            i += 1;
        }
        let encoded: String = Base64Url::encode(&raw);
        assert_eq!(Base64Url::decode(&encoded).as_deref(), Some(raw.as_slice()));
        assert_eq!(
            Base64Url::decode_bytes(encoded.as_bytes()).as_deref(),
            Some(raw.as_slice())
        );
    }
    assert_eq!(Base64Url::decode("YQ==").as_deref(), Some(b"a".as_slice()));
    assert_eq!(Base64Url::decode("YWI=").as_deref(), Some(b"ab".as_slice()));
    assert_eq!(Base64Url::decode("YWI").as_deref(), Some(b"ab".as_slice()));
    assert_eq!(
        Base64Url::decode("YWJj=").as_deref(),
        Some(b"abc".as_slice())
    );
    assert_eq!(Base64Url::decode("A"), None);
    assert_eq!(Base64Url::decode("!!!!"), None);
    assert_eq!(Base64Url::decode("Y!"), None);
    assert_eq!(Base64Url::decode("YW!"), None);
    let mut bad_long: String = "A".repeat(68);
    bad_long.replace_range(5..6, "!");
    assert_eq!(Base64Url::decode(&bad_long), None);
    let mut bad_long_tail: String = "A".repeat(68);
    bad_long_tail.replace_range(66..67, "!");
    assert_eq!(Base64Url::decode(&bad_long_tail), None);
}

#[test]
fn test_signed_token_edge_cases_and_totp_clamping() {
    let secret: &[u8] = b"signing-key";
    let codec: SignedTokenCodec = SignedTokenCodec::new(secret);
    let tok_single: String = codec.sign(b"a", 5);
    assert_eq!(codec.verify_utf8(&tok_single, 5).as_deref(), Some("a"));
    let tok_two: String = codec.sign(b"ab", 42);
    assert_eq!(codec.verify_utf8(&tok_two, 42).as_deref(), Some("ab"));
    let tok_padded: String = format!("{tok_single}=");
    assert_eq!(codec.verify_utf8(&tok_padded, 5).as_deref(), Some("a"));
    let tok_bin: String = codec.sign(&[0xff, 0xfe], 2_000);
    assert_eq!(codec.verify(&tok_bin, 1_000), Some(vec![0xff, 0xfe]));
    assert_eq!(codec.verify_utf8(&tok_bin, 1_000), None);
    assert_eq!(codec.verify("nodot", 0), None);
    assert_eq!(codec.verify("one.dot", 0), None);
    assert_eq!(
        codec.verify("YQ.1.2.AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA", 0),
        None
    );
    let bad_b64_sig: String = format!("YQ.100.{}!", "A".repeat(42));
    assert_eq!(codec.verify(&bad_b64_sig, 0), None);
    let wrong_sig: String = format!("YQ.100.{}", "A".repeat(43));
    assert_eq!(codec.verify(&wrong_sig, 0), None);
    let empty_exp_signed: &str = "YQ.";
    let empty_exp_sig: String = Base64Url::encode(&HmacSha256Key::hmac_sha256(
        secret,
        empty_exp_signed.as_bytes(),
    ));
    assert_eq!(
        codec.verify(&format!("{empty_exp_signed}.{empty_exp_sig}"), 0),
        None
    );
    let alpha_exp_signed: &str = "YQ.abc";
    let alpha_exp_sig: String = Base64Url::encode(&HmacSha256Key::hmac_sha256(
        secret,
        alpha_exp_signed.as_bytes(),
    ));
    assert_eq!(
        codec.verify(&format!("{alpha_exp_signed}.{alpha_exp_sig}"), 0),
        None
    );
    let overflow_exp_signed: &str = "YQ.999999999999999999999999";
    let overflow_exp_sig: String = Base64Url::encode(&HmacSha256Key::hmac_sha256(
        secret,
        overflow_exp_signed.as_bytes(),
    ));
    assert_eq!(
        codec.verify(&format!("{overflow_exp_signed}.{overflow_exp_sig}"), 0),
        None
    );
    let code6: u32 = TotpSha256::hotp_sha256(secret, 1, 3);
    assert_eq!(code6, TotpSha256::hotp_sha256(secret, 1, 6));
    let code9: u32 = TotpSha256::hotp_sha256(secret, 1, 12);
    assert_eq!(code9, TotpSha256::hotp_sha256(secret, 1, 9));
    let code_zero_period: u32 = TotpSha256::totp_sha256(secret, 10, 0, 6);
    assert!(TotpSha256::verify_totp_sha256(
        secret,
        code_zero_period,
        10,
        0,
        6,
        0
    ));
    assert!(TotpSha256::verify_totp_sha256(
        secret,
        code_zero_period,
        10,
        0,
        6,
        u64::MAX
    ));
    assert_eq!(Base64Url::decode("YR"), None);
    assert_eq!(Base64Url::decode("YWJ"), None);
    let valid_tok: String = codec.sign(b"payload", 999);
    let mut non_canon_bytes: Vec<u8> = valid_tok.into_bytes();
    let last_idx: usize = non_canon_bytes.len() - 1;
    let last_ch: u8 = non_canon_bytes[last_idx];
    non_canon_bytes[last_idx] = if last_ch == b'A' { b'B' } else { last_ch ^ 1 };
    let non_canon_tok: String = String::from_utf8(non_canon_bytes).unwrap();
    assert_eq!(codec.verify(&non_canon_tok, 0), None);
}

#[test]
fn test_streaming_hmac_base64url_into_and_key_rotation() {
    let key: HmacSha256Key = HmacSha256Key::new(b"stream-key");
    let mut stream: HmacSha256 = HmacSha256::new(b"stream-key");
    stream.update(b"hello ");
    stream.update(b"streaming ");
    stream.update(b"world");
    let expected: [u8; 32] = key.sign(b"hello streaming world");
    assert_eq!(stream.finalize(), expected);
    let mut from_key: HmacSha256 = HmacSha256::from_key(&key);
    from_key.update(b"hello streaming world");
    assert!(from_key.verify(&expected));
    let mut wrong: HmacSha256 = HmacSha256::from_key(&key);
    wrong.update(b"tampered");
    assert!(!wrong.verify(&expected));
    let mut encoded: String = String::from("pre:");
    Base64Url::encode_into(b"hello world", &mut encoded);
    assert_eq!(
        encoded,
        format!("pre:{}", Base64Url::encode(b"hello world"))
    );
    let mut decoded: Vec<u8> = b"keep:".to_vec();
    assert!(Base64Url::decode_into(
        Base64Url::encode(b"hello world").as_bytes(),
        &mut decoded
    ));
    assert_eq!(decoded, b"keep:hello world");
    assert!(!Base64Url::decode_into(b"!!!invalid", &mut decoded));
    assert_eq!(decoded, b"keep:hello world");
    let old_codec: SignedTokenCodec = SignedTokenCodec::new(b"old-secret");
    let new_codec: SignedTokenCodec = SignedTokenCodec::new(b"new-secret");
    let keys: [HmacSha256Key; 2] = [
        HmacSha256Key::new(b"new-secret"),
        HmacSha256Key::new(b"old-secret"),
    ];
    let t_old: String = old_codec.sign(b"session-1", 2_000);
    let t_new: String = new_codec.sign(b"session-2", 2_000);
    assert_eq!(
        SignedTokenCodec::verify_any(&keys, &t_old, 1_500),
        Some(b"session-1".to_vec())
    );
    assert_eq!(
        SignedTokenCodec::verify_any(&keys, &t_new, 1_500),
        Some(b"session-2".to_vec())
    );
    assert_eq!(SignedTokenCodec::verify_any(&keys, &t_old, 2_500), None);
    assert_eq!(SignedTokenCodec::verify_any(&[], &t_old, 1_500), None);
    assert_eq!(SignedTokenCodec::verify_any(&keys, "bad", 1_500), None);
}

#[test]
fn test_base64url_all_lengths_simd_and_invalid_lanes() {
    for len in 0..=160usize {
        let mut raw: Vec<u8> = Vec::with_capacity(len);
        for i in 0..len {
            raw.push(((i * 37 + 13) & 0xff) as u8);
        }
        let enc: String = Base64Url::encode(&raw);
        let dec: Vec<u8> = Base64Url::decode(&enc).unwrap();
        assert_eq!(dec, raw);
        let mut buf: Vec<u8> = Vec::new();
        assert!(Base64Url::decode_into(enc.as_bytes(), &mut buf));
        assert_eq!(buf, raw);
    }
    let raw_150: Vec<u8> = (0u8..150).collect();
    let valid_200: String = Base64Url::encode(&raw_150);
    for bad_pos in [0usize, 1, 7, 15, 31, 32, 39, 63, 64, 127, 128, 199] {
        let mut corrupt: Vec<u8> = valid_200.as_bytes().to_vec();
        corrupt[bad_pos] = b'!';
        assert_eq!(Base64Url::decode_bytes(&corrupt), None);
    }
    let raw_32: Vec<u8> = (0u8..32).collect();
    let valid_43: String = Base64Url::encode(&raw_32);
    assert_eq!(valid_43.len(), 43);
    for bad_pos in [0usize, 10, 20, 31, 35, 39, 42] {
        let mut corrupt: Vec<u8> = valid_43.as_bytes().to_vec();
        corrupt[bad_pos] = b'+';
        assert_eq!(Base64Url::decode_bytes(&corrupt), None);
    }
    let hmac_key: HmacSha256Key = HmacSha256Key::new(b"parts-secret-key-0123456789abcde");
    assert_eq!(
        hmac_key.sign_parts(&[b"single-slice-payload"]),
        hmac_key.sign(b"single-slice-payload")
    );
    assert_eq!(
        hmac_key.sign_parts(&[b"part-a-", b"part-b-", b"part-c"]),
        hmac_key.sign(b"part-a-part-b-part-c")
    );
    let big_a: [u8; 200] = [b'A'; 200];
    let big_b: [u8; 200] = [b'B'; 200];
    let mut big_combined: Vec<u8> = Vec::with_capacity(400);
    big_combined.extend_from_slice(&big_a);
    big_combined.extend_from_slice(&big_b);
    assert_eq!(
        hmac_key.sign_parts(&[&big_a, &big_b]),
        hmac_key.sign(&big_combined)
    );
}

#[test]
fn test_hmac_sign_batch_2_parity_all_boundaries() {
    let key: HmacSha256Key = HmacSha256Key::new(b"batch2-secret-key-for-dual-sha256-testing!!");
    let lengths: [usize; 14] = [0, 1, 7, 32, 55, 56, 63, 64, 65, 119, 120, 128, 160, 200];
    let payloads: Vec<Vec<u8>> = lengths
        .iter()
        .enumerate()
        .map(|(i, &len): (usize, &usize)| {
            (0..len)
                .map(|j: usize| ((i * 29 + j * 17 + 5) & 0xFF) as u8)
                .collect::<Vec<u8>>()
        })
        .collect();
    for (ia, a) in payloads.iter().enumerate() {
        for (ib, b) in payloads.iter().enumerate() {
            if ia == ib || ia % 3 == 0 || ib % 3 == 0 {
                let got: [[u8; SHA256_DIGEST_LEN]; 2] =
                    key.sign_batch_2([a.as_slice(), b.as_slice()]);
                assert_eq!(got[0], key.sign(a));
                assert_eq!(got[1], key.sign(b));
            }
        }
    }
    let slice_refs: Vec<&[u8]> = payloads.iter().map(Vec::as_slice).collect();
    let mut out: Vec<[u8; SHA256_DIGEST_LEN]> = Vec::new();
    for &n in &[0usize, 1, 2, 3, 4, 5, 6, 7, 8, 9, 13, 14] {
        key.sign_batch_into(&slice_refs[..n], &mut out);
        assert_eq!(out.len(), n);
        for (idx, msg) in slice_refs[..n].iter().enumerate() {
            assert_eq!(out[idx], key.sign(msg));
        }
    }
    let quad_same: [[u8; SHA256_DIGEST_LEN]; 4] =
        key.sign_batch_4([b"short-a", b"short-b", b"short-c", b"short-d"]);
    assert_eq!(quad_same[0], key.sign(b"short-a"));
    assert_eq!(quad_same[1], key.sign(b"short-b"));
    assert_eq!(quad_same[2], key.sign(b"short-c"));
    assert_eq!(quad_same[3], key.sign(b"short-d"));
    let quad_multi: [[u8; SHA256_DIGEST_LEN]; 4] =
        key.sign_batch_4([&payloads[13], &payloads[12], &payloads[11], &payloads[10]]);
    assert_eq!(quad_multi[0], key.sign(&payloads[13]));
    assert_eq!(quad_multi[1], key.sign(&payloads[12]));
    assert_eq!(quad_multi[2], key.sign(&payloads[11]));
    assert_eq!(quad_multi[3], key.sign(&payloads[10]));
    let quad_empty: [[u8; SHA256_DIGEST_LEN]; 4] = key.sign_batch_4([b"", b"", b"", b""]);
    assert_eq!(quad_empty[0], key.sign(b""));
    assert_eq!(quad_empty[3], key.sign(b""));
    let p_150: Vec<u8> = vec![0x5Au8; 150];
    let p_130: Vec<u8> = vec![0x3Cu8; 130];
    let p_60: Vec<u8> = vec![0x77u8; 60];
    let p_10: Vec<u8> = vec![0x11u8; 10];
    let quad_cases: [[&[u8]; 4]; 9] = [
        [&p_150, &p_150, &p_150, &p_150],
        [&p_130, &p_10, &p_10, &p_10],
        [&p_10, &p_130, &p_10, &p_10],
        [&p_10, &p_10, &p_130, &p_10],
        [&p_10, &p_10, &p_10, &p_130],
        [&p_60, &p_10, &p_10, &p_10],
        [&p_10, &p_60, &p_10, &p_10],
        [&p_10, &p_10, &p_60, &p_10],
        [&p_10, &p_10, &p_10, &p_60],
    ];
    for case in quad_cases {
        let got: [[u8; SHA256_DIGEST_LEN]; 4] = key.sign_batch_4(case);
        for lane in 0..4usize {
            assert_eq!(got[lane], key.sign(case[lane]));
        }
    }
}

#[test]
fn test_hmac_verify_batch_into_and_ct_eq_32() {
    let key: HmacSha256Key = HmacSha256Key::new(b"verify-batch-secret-key-for-simd-testing!");
    let lengths: [usize; 14] = [0, 1, 7, 16, 32, 40, 55, 56, 63, 64, 65, 119, 128, 200];
    let payloads: Vec<Vec<u8>> = lengths
        .iter()
        .enumerate()
        .map(|(i, &len): (usize, &usize)| {
            (0..len)
                .map(|j: usize| ((i * 19 + j * 13 + 3) & 0xFF) as u8)
                .collect::<Vec<u8>>()
        })
        .collect();
    let valid_tags: Vec<[u8; SHA256_DIGEST_LEN]> =
        payloads.iter().map(|p: &Vec<u8>| key.sign(p)).collect();
    let mut bad_first: [u8; SHA256_DIGEST_LEN] = valid_tags[1];
    bad_first[0] ^= 1;
    let mut bad_mid: [u8; SHA256_DIGEST_LEN] = valid_tags[5];
    bad_mid[16] ^= 0x80;
    let mut bad_last: [u8; SHA256_DIGEST_LEN] = valid_tags[9];
    bad_last[31] ^= 1;
    let short_tag: [u8; 31] = [0u8; 31];
    let long_tag: [u8; 33] = [0u8; 33];
    assert!(Sha256::constant_time_eq(&valid_tags[1], &valid_tags[1]));
    assert!(!Sha256::constant_time_eq(&valid_tags[1], &bad_first));
    assert!(!Sha256::constant_time_eq(&valid_tags[5], &bad_mid));
    assert!(!Sha256::constant_time_eq(&valid_tags[9], &bad_last));
    assert!(Sha256::constant_time_eq(&[0xABu8; 20], &[0xABu8; 20]));
    assert!(!Sha256::constant_time_eq(&[0xABu8; 20], &[0xACu8; 20]));
    let mut items: Vec<(&[u8], &[u8])> = Vec::with_capacity(14);
    let mut expected: Vec<bool> = Vec::with_capacity(14);
    for idx in 0..14usize {
        let (tag_ref, ok): (&[u8], bool) = match idx {
            1 => (&bad_first[..], false),
            3 => (&short_tag[..], false),
            5 => (&bad_mid[..], false),
            7 => (&long_tag[..], false),
            9 => (&bad_last[..], false),
            12 => (&[][..], false),
            _ => (&valid_tags[idx][..], true),
        };
        items.push((payloads[idx].as_slice(), tag_ref));
        expected.push(ok);
    }
    let mut results: Vec<bool> = vec![true, false, true];
    for &n in &[0usize, 1, 2, 3, 4, 5, 6, 7, 8, 9, 13, 14] {
        key.verify_batch_into(&items[..n], &mut results);
        assert_eq!(results, expected[..n]);
    }
    let short_quad_tags: [[u8; SHA256_DIGEST_LEN]; 4] = [
        key.sign(b"a"),
        key.sign(b"bb"),
        key.sign(b"ccc"),
        key.sign(b"dddd"),
    ];
    let mut flipped_q2: [u8; SHA256_DIGEST_LEN] = short_quad_tags[2];
    flipped_q2[15] ^= 0x04;
    let short_quad_items: [(&[u8], &[u8]); 4] = [
        (b"a", &short_quad_tags[0]),
        (b"bb", &short_quad_tags[1]),
        (b"ccc", &flipped_q2),
        (b"dddd", &short_quad_tags[3]),
    ];
    key.verify_batch_into(&short_quad_items, &mut results);
    assert_eq!(results, vec![true, true, false, true]);
}

#[test]
fn test_zero_alloc_hex_base64_token_into_and_aligned_quad_batches() {
    let key: HmacSha256Key = HmacSha256Key::new(b"zero-alloc-digest-formatting-key!");
    let msg_64: [u8; 64] = [0x42u8; 64];
    let msg_128: [u8; 128] = [0x5Au8; 128];
    let quad_64: [[u8; SHA256_DIGEST_LEN]; 4] =
        key.sign_batch_4([&msg_64, &msg_64, &msg_64, &msg_64]);
    let expected_64: [u8; SHA256_DIGEST_LEN] = key.sign(&msg_64);
    for tag in quad_64 {
        assert_eq!(tag, expected_64);
    }
    let quad_128: [[u8; SHA256_DIGEST_LEN]; 4] =
        key.sign_batch_4([&msg_128, &msg_128, &msg_128, &msg_128]);
    let expected_128: [u8; SHA256_DIGEST_LEN] = key.sign(&msg_128);
    for tag in quad_128 {
        assert_eq!(tag, expected_128);
    }
    let mut hex_buf: String = String::from("stale");
    key.sign_hex_into(b"hello-world", &mut hex_buf);
    let expected_tag: [u8; SHA256_DIGEST_LEN] = key.sign(b"hello-world");
    assert_eq!(hex_buf, Sha256::hex_encode(&expected_tag));
    key.sign_hex_into(b"second-message", &mut hex_buf);
    assert_eq!(hex_buf, Sha256::hex_encode(&key.sign(b"second-message")));
    let mut b64_buf: String = String::from("stale");
    key.sign_base64url_into(b"hello-world", &mut b64_buf);
    assert_eq!(b64_buf, Base64Url::encode(&expected_tag));
    let mut raw_buf: Vec<u8> = vec![1, 2, 3];
    assert!(Sha256::hex_decode_into(
        &Sha256::hex_encode(&expected_tag),
        &mut raw_buf
    ));
    assert_eq!(raw_buf.as_slice(), expected_tag.as_slice());
    assert!(Sha256::hex_decode_into(
        &Sha256::hex_encode(&expected_tag).to_ascii_uppercase(),
        &mut raw_buf
    ));
    assert_eq!(raw_buf.as_slice(), expected_tag.as_slice());
    let mut bad_64: String = Sha256::hex_encode(&expected_tag);
    bad_64.replace_range(60..61, "g");
    assert!(!Sha256::hex_decode_into(&bad_64, &mut raw_buf));
    assert!(raw_buf.is_empty());
    let mut long_hex: String = String::new();
    let long_raw: [u8; 40] = [0xABu8; 40];
    Sha256::hex_encode_into(&long_raw, &mut long_hex);
    assert_eq!(long_hex, Sha256::hex_encode(&long_raw));
    assert!(Sha256::hex_decode_into(&long_hex, &mut raw_buf));
    assert_eq!(raw_buf.as_slice(), long_raw.as_slice());
    let mut bad_long_hex: String = long_hex.clone();
    bad_long_hex.replace_range(5..6, "z");
    assert!(!Sha256::hex_decode_into(&bad_long_hex, &mut raw_buf));
    assert!(!Sha256::hex_decode_into("abc", &mut raw_buf));
    assert!(!Sha256::hex_decode_into("zz", &mut raw_buf));
    let codec: SignedTokenCodec = SignedTokenCodec::new(b"zero-alloc-digest-formatting-key!");
    let mut tok_buf: String = String::from("old-token");
    codec.sign_into(b"payload-data", 1_900_000_000, &mut tok_buf);
    assert_eq!(tok_buf, codec.sign(b"payload-data", 1_900_000_000));
    codec.sign_into(b"payload-2", 1_900_000_123, &mut tok_buf);
    assert_eq!(tok_buf, codec.sign(b"payload-2", 1_900_000_123));
    let m8: [[u8; 8]; 4] = [[1; 8], [2; 8], [3; 8], [4; 8]];
    let m16: [[u8; 16]; 4] = [[11; 16], [12; 16], [13; 16], [14; 16]];
    let m32: [[u8; 32]; 4] = [[21; 32], [22; 32], [23; 32], [24; 32]];
    let q8: [[u8; SHA256_DIGEST_LEN]; 4] = key.sign_batch_4([&m8[0], &m8[1], &m8[2], &m8[3]]);
    let q16: [[u8; SHA256_DIGEST_LEN]; 4] = key.sign_batch_4([&m16[0], &m16[1], &m16[2], &m16[3]]);
    let q32: [[u8; SHA256_DIGEST_LEN]; 4] = key.sign_batch_4([&m32[0], &m32[1], &m32[2], &m32[3]]);
    for lane in 0..4usize {
        assert_eq!(q8[lane], key.sign(&m8[lane]));
        assert_eq!(q16[lane], key.sign(&m16[lane]));
        assert_eq!(q32[lane], key.sign(&m32[lane]));
    }
    let totp_secret: &[u8] = b"totp-batched-skew-secret-key!";
    let base_ts: u64 = 1_700_000_100;
    let period: u64 = 30;
    for skew in 0..=4u64 {
        let low_ts: u64 = base_ts - skew * period;
        let mid_ts: u64 = base_ts;
        let high_ts: u64 = base_ts + skew * period;
        let c_low: u32 = TotpSha256::totp_sha256(totp_secret, low_ts, period, 6);
        let c_mid: u32 = TotpSha256::totp_sha256(totp_secret, mid_ts, period, 6);
        let c_high: u32 = TotpSha256::totp_sha256(totp_secret, high_ts, period, 6);
        assert!(TotpSha256::verify_totp_sha256(
            totp_secret,
            c_low,
            base_ts,
            period,
            6,
            skew
        ));
        assert!(TotpSha256::verify_totp_sha256(
            totp_secret,
            c_mid,
            base_ts,
            period,
            6,
            skew
        ));
        assert!(TotpSha256::verify_totp_sha256(
            totp_secret,
            c_high,
            base_ts,
            period,
            6,
            skew
        ));
        assert!(!TotpSha256::verify_totp_sha256(
            totp_secret,
            999_999_999,
            base_ts,
            period,
            6,
            skew
        ));
    }
    let max_code: u32 = TotpSha256::totp_sha256(totp_secret, u64::MAX, 1, 6);
    assert!(TotpSha256::verify_totp_sha256(
        totp_secret,
        max_code,
        u64::MAX,
        1,
        6,
        1
    ));
    assert!(!TotpSha256::verify_totp_sha256(
        totp_secret,
        999_999_999,
        u64::MAX,
        1,
        6,
        1
    ));
    let exact4_code: u32 = TotpSha256::totp_sha256(totp_secret, 30, 30, 6);
    assert!(TotpSha256::verify_totp_sha256(
        totp_secret,
        exact4_code,
        30,
        30,
        6,
        2
    ));
}

#[test]
fn test_hmac_batch_all_tail_buckets_and_shared_padding() {
    let key: &[u8] = b"wave11-hmac-tail-test-secret-key";
    let signer: HmacSha256Key = HmacSha256Key::new(key);
    let mut tags: Vec<[u8; SHA256_DIGEST_LEN]> = Vec::new();
    let mut verified: Vec<bool> = Vec::new();
    for msg_len in [5usize, 20, 48, 64, 69, 85, 100, 116, 128] {
        let owned: Vec<Vec<u8>> = (0..4usize)
            .map(|k: usize| {
                let mut v: Vec<u8> = vec![b'a' + k as u8; msg_len];
                if !v.is_empty() {
                    v[0] = b'0' + k as u8;
                }
                v
            })
            .collect();
        let slices: Vec<&[u8]> = owned.iter().map(|v: &Vec<u8>| v.as_slice()).collect();
        signer.sign_batch_into(&slices, &mut tags);
        assert_eq!(tags.len(), 4);
        let items: Vec<(&[u8], &[u8])> = slices
            .iter()
            .zip(tags.iter())
            .map(|(m, t): (&&[u8], &[u8; SHA256_DIGEST_LEN])| (*m, t.as_slice()))
            .collect();
        signer.verify_batch_into(&items, &mut verified);
        assert_eq!(verified, vec![true, true, true, true]);
        for (idx, m) in slices.iter().enumerate() {
            assert_eq!(tags[idx], signer.sign(m));
        }
    }
}

#[test]
fn test_hkdf_expand_all_info_and_output_buckets() {
    let prk: [u8; SHA256_DIGEST_LEN] = HkdfSha256::extract(b"salt-bucket", b"ikm-bucket-data");
    let key: HmacSha256Key = HmacSha256Key::new(&prk);
    for info_len in [0usize, 13, 22, 23, 31, 32, 54, 55, 64, 100] {
        let info: Vec<u8> = (0..info_len)
            .map(|i: usize| (i as u8).wrapping_mul(7))
            .collect();
        for out_len in [16usize, 32, 48, 64, 110] {
            let mut got: Vec<u8> = vec![0u8; out_len];
            assert!(HkdfSha256::expand(&prk, &info, &mut got));
            let mut expected: Vec<u8> = Vec::with_capacity(out_len);
            let mut prev: [u8; SHA256_DIGEST_LEN] = [0u8; SHA256_DIGEST_LEN];
            let mut has_prev: bool = false;
            let mut ctr: u8 = 1;
            while expected.len() < out_len {
                let c: [u8; 1] = [ctr];
                let blk: [u8; SHA256_DIGEST_LEN] = if has_prev {
                    key.sign_parts(&[&prev, &info, &c])
                } else {
                    key.sign_parts(&[&info, &c])
                };
                let take: usize = (out_len - expected.len()).min(SHA256_DIGEST_LEN);
                expected.extend_from_slice(&blk[..take]);
                prev = blk;
                has_prev = true;
                ctr = ctr.wrapping_add(1);
            }
            assert_eq!(got, expected);
        }
    }
}

#[test]
fn test_signed_token_verify_dots_and_u64_lengths_r56() {
    let codec: SignedTokenCodec = SignedTokenCodec::new(b"r56-token-secret");
    let tok_max: String = codec.sign(b"max-exp", u64::MAX);
    assert_eq!(codec.verify(&tok_max, u64::MAX), Some(b"max-exp".to_vec()));
    let tok_empty: String = codec.sign(b"", 1_900_000_000);
    assert_eq!(codec.verify(&tok_empty, 1_800_000_000), Some(Vec::new()));
    let tok_padded: String = format!("{tok_empty}=");
    assert_eq!(codec.verify(&tok_padded, 1_800_000_000), Some(Vec::new()));
    assert_eq!(codec.verify("nodotatall", 0), None);
    assert_eq!(codec.verify("short.sig", 0), None);
    let key: HmacSha256Key = HmacSha256Key::new(b"r56-token-secret");
    let no_first_dot_sig: String = Base64Url::encode(&key.sign(b"onlyonepart"));
    assert_eq!(
        codec.verify(&format!("onlyonepart.{no_first_dot_sig}"), 0),
        None
    );
    let bad_short_exp_sig: String = Base64Url::encode(&key.sign(b"abc.12x34"));
    assert_eq!(
        codec.verify(&format!("abc.12x34.{bad_short_exp_sig}"), 0),
        None
    );
    let bad_long_exp_sig: String = Base64Url::encode(&key.sign(b"abc.1844674407370955161a"));
    assert_eq!(
        codec.verify(&format!("abc.1844674407370955161a.{bad_long_exp_sig}"), 0),
        None
    );
    let overflow_exp_sig: String = Base64Url::encode(&key.sign(b"abc.18446744073709551616"));
    assert_eq!(
        codec.verify(&format!("abc.18446744073709551616.{overflow_exp_sig}"), 0),
        None
    );
    let overflow21_sig: String = Base64Url::encode(&key.sign(b"abc.999999999999999999999"));
    assert_eq!(
        codec.verify(&format!("abc.999999999999999999999.{overflow21_sig}"), 0),
        None
    );
}

#[test]
fn test_sha256_hex_decode_64_and_large_simd_paths_r59() {
    let raw_96: Vec<u8> = (0..96u8).collect();
    let hex_192: String = Sha256::hex_encode(&raw_96);
    assert_eq!(
        Sha256::hex_decode(&hex_192).as_deref(),
        Some(raw_96.as_slice())
    );
    let mut upper_192: String = hex_192.to_ascii_uppercase();
    assert_eq!(
        Sha256::hex_decode(&upper_192).as_deref(),
        Some(raw_96.as_slice())
    );
    upper_192.replace_range(10..11, "G");
    assert_eq!(Sha256::hex_decode(&upper_192), None);
    let raw_50: Vec<u8> = (0..50u8).collect();
    let hex_100: String = Sha256::hex_encode(&raw_50);
    assert_eq!(
        Sha256::hex_decode(&hex_100).as_deref(),
        Some(raw_50.as_slice())
    );
    let raw_32: [u8; 32] = Sha256::digest(b"exact-32-byte-digest");
    let mut hex_buf: String = String::new();
    Sha256::hex_encode_into(&raw_32, &mut hex_buf);
    assert_eq!(
        Sha256::hex_decode(&hex_buf).as_deref(),
        Some(raw_32.as_slice())
    );
    let mut bad_64: String = hex_buf.clone();
    bad_64.replace_range(5..6, "!");
    assert_eq!(Sha256::hex_decode(&bad_64), None);
    let mut bad_64_hi: String = hex_buf;
    bad_64_hi.replace_range(60..61, "z");
    assert_eq!(Sha256::hex_decode(&bad_64_hi), None);
}

#[test]
fn test_hkdf_expand_bounds_and_totp_window_lanes_r61() {
    let prk: [u8; SHA256_DIGEST_LEN] = HkdfSha256::extract(b"salt", b"ikm");
    let mut empty_out: [u8; 0] = [];
    assert!(HkdfSha256::expand(&prk, b"info", &mut empty_out));
    assert!(HkdfSha256::derive(b"salt", b"ikm", b"info", &mut empty_out));
    let mut too_big: Vec<u8> = vec![0u8; 255 * SHA256_DIGEST_LEN + 1];
    assert!(!HkdfSha256::expand(&prk, b"info", &mut too_big));
    assert!(!HkdfSha256::derive(b"salt", b"ikm", b"info", &mut too_big));
    let secret: &[u8] = b"r61-totp-secret-key-0123456789";
    let step: u64 = 30;
    let digits: u32 = 6;
    let c0: u32 = TotpSha256::totp_sha256(secret, 0, step, digits);
    let c1: u32 = TotpSha256::totp_sha256(secret, 30, step, digits);
    let c2: u32 = TotpSha256::totp_sha256(secret, 60, step, digits);
    let c3: u32 = TotpSha256::totp_sha256(secret, 90, step, digits);
    assert!(TotpSha256::verify_totp_sha256(
        secret, c0, 0, step, digits, 0
    ));
    assert!(!TotpSha256::verify_totp_sha256(
        secret,
        c0 ^ 1,
        0,
        step,
        digits,
        0
    ));
    assert!(TotpSha256::verify_totp_sha256(
        secret, c0, 0, step, digits, 1
    ));
    assert!(TotpSha256::verify_totp_sha256(
        secret, c1, 0, step, digits, 1
    ));
    assert!(!TotpSha256::verify_totp_sha256(
        secret, 999_999, 0, step, digits, 1
    ));
    assert!(TotpSha256::verify_totp_sha256(
        secret, c0, 30, step, digits, 1
    ));
    assert!(TotpSha256::verify_totp_sha256(
        secret, c1, 30, step, digits, 1
    ));
    assert!(TotpSha256::verify_totp_sha256(
        secret, c2, 30, step, digits, 1
    ));
    assert!(!TotpSha256::verify_totp_sha256(
        secret, 999_999, 30, step, digits, 1
    ));
    assert!(TotpSha256::verify_totp_sha256(
        secret, c0, 30, step, digits, 2
    ));
    assert!(TotpSha256::verify_totp_sha256(
        secret, c1, 30, step, digits, 2
    ));
    assert!(TotpSha256::verify_totp_sha256(
        secret, c2, 30, step, digits, 2
    ));
    assert!(TotpSha256::verify_totp_sha256(
        secret, c3, 30, step, digits, 2
    ));
    assert!(!TotpSha256::verify_totp_sha256(
        secret, 999_999, 30, step, digits, 2
    ));
    let c_max: u32 = TotpSha256::totp_sha256(secret, u64::MAX, 1, digits);
    assert!(TotpSha256::verify_totp_sha256(
        secret,
        c_max,
        u64::MAX,
        1,
        digits,
        1
    ));
    assert!(TotpSha256::verify_totp_sha256(
        secret,
        c_max,
        u64::MAX,
        1,
        digits,
        2
    ));
}

#[test]
fn test_hkdf_zero_salt_midstate_and_fused_derive_r66() {
    let zeros: [u8; SHA256_DIGEST_LEN] = [0u8; SHA256_DIGEST_LEN];
    let long_ikm: Vec<u8> = (0u8..120u8).collect();
    for ikm in [&b""[..], &b"short-ikm"[..], &long_ikm[..]] {
        assert_eq!(
            HkdfSha256::extract(&[], ikm),
            HkdfSha256::extract(&zeros, ikm)
        );
    }
    let long_info: Vec<u8> = (0u8..96u8).collect();
    for salt in [&b""[..], &b"explicit-salt-value"[..]] {
        for info in [&b""[..], &b"short-info"[..], &long_info[..]] {
            for out_len in [16usize, 32, 48, 64, 96] {
                let mut via_derive: Vec<u8> = vec![0u8; out_len];
                let mut via_split: Vec<u8> = vec![0u8; out_len];
                assert!(HkdfSha256::derive(salt, &long_ikm, info, &mut via_derive));
                let prk: [u8; SHA256_DIGEST_LEN] = HkdfSha256::extract(salt, &long_ikm);
                assert!(HkdfSha256::expand(&prk, info, &mut via_split));
                assert_eq!(via_derive, via_split);
            }
        }
    }
}

#[test]
fn test_verify_any_keys_2way_and_tail_r67() {
    let s0: &[u8] = b"key-zero-secret-0";
    let s1: &[u8] = b"key-one-secret-01";
    let s2: &[u8] = b"key-two-secret-02";
    let s3: &[u8] = b"key-three-secret-3";
    let s_bad: &[u8] = b"key-unknown-secret";
    let c0: SignedTokenCodec = SignedTokenCodec::new(s0);
    let c1: SignedTokenCodec = SignedTokenCodec::new(s1);
    let c2: SignedTokenCodec = SignedTokenCodec::new(s2);
    let c3: SignedTokenCodec = SignedTokenCodec::new(s3);
    let c_bad: SignedTokenCodec = SignedTokenCodec::new(s_bad);
    let keys0: [HmacSha256Key; 0] = [];
    let keys1: [HmacSha256Key; 1] = [HmacSha256Key::new(s0)];
    let keys2: [HmacSha256Key; 2] = [HmacSha256Key::new(s0), HmacSha256Key::new(s1)];
    let keys3: [HmacSha256Key; 3] = [
        HmacSha256Key::new(s0),
        HmacSha256Key::new(s1),
        HmacSha256Key::new(s2),
    ];
    let keys4: [HmacSha256Key; 4] = [
        HmacSha256Key::new(s0),
        HmacSha256Key::new(s1),
        HmacSha256Key::new(s2),
        HmacSha256Key::new(s3),
    ];
    let p_short: Vec<u8> = b"shortmsg".to_vec();
    let p_tail2: Vec<u8> = vec![b'a'; 38];
    let p_multi: Vec<u8> = vec![b'b'; 85];
    for payload in [&p_short, &p_tail2, &p_multi] {
        let t0: String = c0.sign(payload, 2_000);
        let t1: String = c1.sign(payload, 2_000);
        let t2: String = c2.sign(payload, 2_000);
        let t3: String = c3.sign(payload, 2_000);
        let t_bad: String = c_bad.sign(payload, 2_000);
        assert_eq!(SignedTokenCodec::verify_any(&keys0, &t0, 1_500), None);
        assert_eq!(
            SignedTokenCodec::verify_any(&keys1, &t0, 1_500),
            Some(payload.clone())
        );
        assert_eq!(SignedTokenCodec::verify_any(&keys1, &t_bad, 1_500), None);
        assert_eq!(
            SignedTokenCodec::verify_any(&keys2, &t0, 1_500),
            Some(payload.clone())
        );
        assert_eq!(
            SignedTokenCodec::verify_any(&keys2, &t1, 1_500),
            Some(payload.clone())
        );
        assert_eq!(SignedTokenCodec::verify_any(&keys2, &t_bad, 1_500), None);
        assert_eq!(
            SignedTokenCodec::verify_any(&keys3, &t0, 1_500),
            Some(payload.clone())
        );
        assert_eq!(
            SignedTokenCodec::verify_any(&keys3, &t2, 1_500),
            Some(payload.clone())
        );
        assert_eq!(SignedTokenCodec::verify_any(&keys3, &t_bad, 1_500), None);
        assert_eq!(
            SignedTokenCodec::verify_any(&keys4, &t3, 1_500),
            Some(payload.clone())
        );
        assert_eq!(SignedTokenCodec::verify_any(&keys4, &t_bad, 1_500), None);
    }
}

#[test]
fn test_hetero_batch_scheduler_and_sign_parts_r69() {
    let key: HmacSha256Key = HmacSha256Key::new(b"wave20-scheduler-test-secret");
    let p_a: [u8; 10] = [b'a'; 10];
    let p_b: [u8; 10] = [b'b'; 10];
    let p_c: [u8; 200] = [b'c'; 200];
    let p_d: [u8; 100] = [b'd'; 100];
    let mut concat1: Vec<u8> = Vec::new();
    concat1.extend_from_slice(&p_a);
    concat1.extend_from_slice(&p_b);
    concat1.extend_from_slice(&p_c);
    concat1.extend_from_slice(&p_d);
    assert_eq!(
        key.sign_parts(&[&p_a[..], &p_b[..], &p_c[..], &p_d[..]]),
        key.sign(&concat1)
    );
    let q_a: [u8; 128] = [b'x'; 128];
    let q_b: [u8; 192] = [b'y'; 192];
    let mut concat2: Vec<u8> = Vec::new();
    concat2.extend_from_slice(&q_a);
    concat2.extend_from_slice(&q_b);
    assert_eq!(key.sign_parts(&[&q_a[..], &q_b[..]]), key.sign(&concat2));
    let u0: [u8; 60] = [1u8; 60];
    let u1: [u8; 60] = [2u8; 60];
    let u2: [u8; 60] = [3u8; 60];
    let u3: [u8; 60] = [4u8; 60];
    let uniform_rem56: [&[u8]; 4] = [&u0[..], &u1[..], &u2[..], &u3[..]];
    let mut tags: Vec<[u8; SHA256_DIGEST_LEN]> = Vec::new();
    key.sign_batch_into(&uniform_rem56, &mut tags);
    for (idx, &m) in uniform_rem56.iter().enumerate() {
        assert_eq!(tags[idx], key.sign(m));
    }
    let u_verify: Vec<(&[u8], &[u8])> = uniform_rem56
        .iter()
        .zip(tags.iter())
        .map(|(&m, t): (&&[u8], &[u8; SHA256_DIGEST_LEN])| (m, t.as_slice()))
        .collect();
    let mut vok: Vec<bool> = Vec::new();
    key.verify_batch_into(&u_verify, &mut vok);
    assert_eq!(vok, vec![true, true, true, true]);
    let m0: Vec<u8> = Vec::new();
    let m1: Vec<u8> = vec![b'1'; 5];
    let m2: Vec<u8> = vec![b'2'; 64];
    let m3: Vec<u8> = vec![b'3'; 60];
    let m4: Vec<u8> = vec![b'4'; 120];
    let m5: Vec<u8> = vec![b'5'; 512];
    let hetero: [&[u8]; 6] = [&m0, &m1, &m2, &m3, &m4, &m5];
    key.sign_batch_into(&hetero, &mut tags);
    for (idx, &m) in hetero.iter().enumerate() {
        assert_eq!(tags[idx], key.sign(m));
    }
    let mut bad_tag: [u8; SHA256_DIGEST_LEN] = tags[1];
    bad_tag[0] ^= 0xFF;
    let short_tag: [u8; 4] = [0u8; 4];
    let h_verify: [(&[u8], &[u8]); 6] = [
        (hetero[0], &tags[0]),
        (hetero[1], &bad_tag),
        (hetero[2], &short_tag),
        (hetero[3], &tags[3]),
        (hetero[4], &tags[4]),
        (hetero[5], &tags[5]),
    ];
    key.verify_batch_into(&h_verify, &mut vok);
    assert_eq!(vok, vec![true, false, false, true, true, true]);
}

#[test]
fn test_fused_hmac_hex_b64_and_token_dot1_edges_r80() {
    let key: HmacSha256Key = HmacSha256Key::new(b"wave-23-fused-hmac-secret-key");
    let msg: &[u8] = b"payload-for-fused-register-resident-encoding";
    let expected_tag: [u8; SHA256_DIGEST_LEN] = key.sign(msg);
    let mut hex_fresh: String = String::new();
    key.sign_hex_into(msg, &mut hex_fresh);
    assert_eq!(hex_fresh, Sha256::hex_encode(&expected_tag));
    key.sign_hex_into(b"second", &mut hex_fresh);
    assert_eq!(hex_fresh, Sha256::hex_encode(&key.sign(b"second")));
    let mut b64_fresh: String = String::new();
    key.sign_base64url_into(msg, &mut b64_fresh);
    assert_eq!(b64_fresh, Base64Url::encode(&expected_tag));
    key.sign_base64url_into(b"second", &mut b64_fresh);
    assert_eq!(b64_fresh, Base64Url::encode(&key.sign(b"second")));
    let codec: SignedTokenCodec = SignedTokenCodec::new(b"wave-23-token-secret-key");
    let mut tok_buf: String = String::new();
    codec.sign_into(msg, 1_750_000_000, &mut tok_buf);
    assert_eq!(codec.verify(&tok_buf, 1_700_000_000), Some(msg.to_vec()));
    codec.sign_into(b"short", 1_750_000_000, &mut tok_buf);
    assert_eq!(
        codec.verify(&tok_buf, 1_700_000_000),
        Some(b"short".to_vec())
    );
    let short_exp_tok: String = codec.sign(msg, 12345);
    assert_eq!(codec.verify(&short_exp_tok, 100), Some(msg.to_vec()));
    let long_exp_tok: String = codec.sign(msg, 10_000_000_000);
    assert_eq!(
        codec.verify(&long_exp_tok, 1_700_000_000),
        Some(msg.to_vec())
    );
    let fake_sig: String = Base64Url::encode(&[0u8; 32]);
    let no_dot1: String = format!("nodotpayload.{fake_sig}");
    assert_eq!(codec.verify(&no_dot1, 0), None);
}

#[test]
fn test_b64url_12_to_31_neon_and_decode32_r84() {
    let mut enc: String = String::new();
    let mut dec: Vec<u8> = Vec::new();
    for len in 12usize..=24 {
        let raw: Vec<u8> = (0..len)
            .map(|i: usize| ((i * 37 + len * 13) & 255) as u8)
            .collect();
        enc.clear();
        Base64Url::encode_into(&raw, &mut enc);
        assert_eq!(enc, Base64Url::encode(&raw));
        dec.clear();
        assert!(Base64Url::decode_into(enc.as_bytes(), &mut dec));
        assert_eq!(dec, raw);
        let b: &[u8] = enc.as_bytes();
        for pos in [0usize, 15, b.len() - 1] {
            let mut bad: Vec<u8> = b.to_vec();
            bad[pos] = b'!';
            dec.clear();
            assert!(!Base64Url::decode_into(&bad, &mut dec));
        }
    }
    let codec: SignedTokenCodec = SignedTokenCodec::new(b"wave-25-b64url-neon-key");
    let tok: String = codec.sign(b"0123456789abcdef", 1_900_000_000);
    assert_eq!(
        codec.verify(&tok, 1_800_000_000),
        Some(b"0123456789abcdef".to_vec())
    );
    let sig_start: usize = tok.rfind('.').unwrap() + 1;
    for off in [0usize, 16, 32, 42] {
        let mut bad_tok: Vec<u8> = tok.as_bytes().to_vec();
        bad_tok[sig_start + off] = b'!';
        let bad_str: String = String::from_utf8(bad_tok).unwrap();
        assert_eq!(codec.verify(&bad_str, 1_800_000_000), None);
    }
}

#[test]
fn test_hex_decode_neon_arith_and_swar_exp_r87() {
    let hex64: &str = "0123456789abcdefABCDEF0123456789deadbeefcafe1234567890abcdef0123";
    let mut out: Vec<u8> = Vec::new();
    assert!(Sha256::hex_decode_into(hex64, &mut out));
    assert_eq!(out.len(), 32);
    let mut bad64: Vec<u8> = hex64.as_bytes().to_vec();
    bad64[63] = b'g';
    let bad64_str: String = String::from_utf8(bad64).unwrap();
    assert!(!Sha256::hex_decode_into(&bad64_str, &mut out));
    let hex96: String = format!("{hex64}0123456789ABCDEFabcdef0123456789");
    assert!(Sha256::hex_decode_into(&hex96, &mut out));
    assert_eq!(out.len(), 48);
    let mut bad96_hi: Vec<u8> = hex96.as_bytes().to_vec();
    bad96_hi[10] = b'Z';
    let bad96_hi_str: String = String::from_utf8(bad96_hi).unwrap();
    assert!(!Sha256::hex_decode_into(&bad96_hi_str, &mut out));
    let mut bad96_tail: Vec<u8> = hex96.as_bytes().to_vec();
    bad96_tail[80] = b':';
    let bad96_tail_str: String = String::from_utf8(bad96_tail).unwrap();
    assert!(!Sha256::hex_decode_into(&bad96_tail_str, &mut out));
    let key: HmacSha256Key = HmacSha256Key::new(b"wave26-swar-exp-key");
    let keys: [HmacSha256Key; 1] = [key];
    for bad_exp in ["190000000a", "19000000a0", "190a000000"] {
        let payload_b64: String = Base64Url::encode(b"payload");
        let signed: String = format!("{payload_b64}.{bad_exp}");
        let mut sig_b64: String = String::new();
        keys[0].sign_base64url_into(signed.as_bytes(), &mut sig_b64);
        let tok: String = format!("{signed}.{sig_b64}");
        assert_eq!(
            SignedTokenCodec::verify_any(&keys, &tok, 1_700_000_000),
            None
        );
    }
}

#[test]
fn test_base64url_decode_bytes_and_into_capacity_r93() {
    assert_eq!(Base64Url::decode_bytes(b"a"), None);
    assert_eq!(Base64Url::decode_bytes(b"a="), None);
    assert_eq!(Base64Url::decode_bytes(b"!!!!"), None);
    assert_eq!(Base64Url::decode_bytes(b"YQ=="), Some(b"a".to_vec()));
    assert_eq!(Base64Url::decode_bytes(b"YWI="), Some(b"ab".to_vec()));
    assert_eq!(Base64Url::decode_bytes(b"YWJj"), Some(b"abc".to_vec()));
    let mut reused: Vec<u8> = Vec::with_capacity(64);
    assert!(Base64Url::decode_into(b"YWJj===", &mut reused));
    assert_eq!(reused, b"abc");
    assert!(!Base64Url::decode_into(b"a", &mut reused));
}

#[test]
fn test_constant_time_eq_64b_and_hex_decode_neon_r96() {
    let a64: [u8; 64] = *b"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    let mut b64: [u8; 64] = a64;
    assert!(Sha256::constant_time_eq(&a64, &b64));
    b64[0] ^= 1;
    assert!(!Sha256::constant_time_eq(&a64, &b64));
    b64[0] ^= 1;
    b64[63] ^= 1;
    assert!(!Sha256::constant_time_eq(&a64, &b64));
    let mut out: Vec<u8> = Vec::new();
    let hex64: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    assert!(Sha256::hex_decode_into(hex64, &mut out));
    assert_eq!(out.len(), 32);
    let hex64_bad: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b85g";
    assert!(!Sha256::hex_decode_into(hex64_bad, &mut out));
    let hex96: String = format!("{hex64}0123456789ABCDEF0123456789abcdef");
    assert!(Sha256::hex_decode_into(&hex96, &mut out));
    assert_eq!(out.len(), 48);
    let hex96_bad: String = format!("{hex64}0123456789ABCDEF0123456789abcde:");
    assert!(!Sha256::hex_decode_into(&hex96_bad, &mut out));
}
