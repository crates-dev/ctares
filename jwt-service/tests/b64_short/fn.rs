use super::*;

#[test]
fn b64url_encode_raw_handles_short_inputs_safely() {
    let sample_32: [u8; 32] = [0xABu8; 32];
    let mut out: [u8; 43] = [0u8; 43];
    unsafe {
        b64url_encode_raw(&sample_32, out.as_mut_ptr());
    }
    assert_eq!(out[0], b'q');
    assert_eq!(out[1], b'6');
    let mut out_short: [u8; 4] = [0u8; 4];
    unsafe {
        b64url_encode_raw(b"abc", out_short.as_mut_ptr());
    }
    assert_eq!(&out_short, b"YWJj");
}

#[test]
fn b64url_decode_raw_simd_exhaustive_alphabet_and_rejects() {
    let encoded_all: [u8; 64] = B64URL_ENCODE_TABLE;
    let mut decoded_all: [u8; 48] = [0u8; 48];
    let n: Option<usize> = unsafe { b64url_decode_raw(&encoded_all, decoded_all.as_mut_ptr()) };
    assert_eq!(n, Some(48));
    let mut reencoded: [u8; 64] = [0u8; 64];
    unsafe {
        b64url_encode_raw(&decoded_all, reencoded.as_mut_ptr());
    }
    assert_eq!(reencoded, encoded_all);
    for b in 0u8..=255u8 {
        let is_valid: bool = B64URL_DECODE_TABLE[b as usize] != B64URL_INVALID;
        let mut buf: [u8; 68] = [b'A'; 68];
        buf[0] = b;
        let mut out: [u8; 51] = [0u8; 51];
        let res: Option<usize> = unsafe { b64url_decode_raw(&buf, out.as_mut_ptr()) };
        assert_eq!(res.is_some(), is_valid, "byte {b:#04x}");
        if is_valid {
            assert_eq!(out[0] >> 2, B64URL_DECODE_TABLE[b as usize]);
        }
        buf[0] = b'A';
        buf[67] = b;
        let res_tail: Option<usize> = unsafe { b64url_decode_raw(&buf, out.as_mut_ptr()) };
        assert_eq!(res_tail.is_some(), is_valid, "tail byte {b:#04x}");
    }
    let mut out_over: [u8; 64] = [0u8; 64];
    let ok_70: [u8; 70] = [b'A'; 70];
    assert_eq!(
        unsafe { b64url_decode_raw(&ok_70, out_over.as_mut_ptr()) },
        Some(52)
    );
    let ok_71: [u8; 71] = [b'A'; 71];
    assert_eq!(
        unsafe { b64url_decode_raw(&ok_71, out_over.as_mut_ptr()) },
        Some(53)
    );
    let zero_claim: &[u8] = b"{\"sub\":\"u\",\"iss\":\"i\",\"exp\":0,\"iat\":0,\"z\":0}";
    let parsed_zero: Option<(&str, &str, usize, bool, Option<Value>)> =
        extract_extra_claim_fast::<false>(zero_claim, "z");
    assert_eq!(
        parsed_zero,
        Some(("u", "i", 0, false, Some(Value::from(0u64))))
    );
    let bad_zero: &[u8] = b"{\"sub\":\"u\",\"iss\":\"i\",\"exp\":1,\"iat\":1,\"z\":01}";
    assert!(extract_extra_claim_fast::<false>(bad_zero, "z").is_none());
    let big_u64: &[u8] =
        b"{\"sub\":\"u\",\"iss\":\"i\",\"exp\":1,\"iat\":1,\"z\":12345678901234567890}";
    let parsed_big: Option<(&str, &str, usize, bool, Option<Value>)> =
        extract_extra_claim_fast::<false>(big_u64, "z");
    assert_eq!(
        parsed_big,
        Some((
            "u",
            "i",
            1,
            false,
            Some(Value::from(12_345_678_901_234_567_890u64))
        ))
    );
    let big_bad_digit: &[u8] =
        b"{\"sub\":\"u\",\"iss\":\"i\",\"exp\":1,\"iat\":1,\"z\":123456789012345678x}";
    assert!(extract_extra_claim_fast::<false>(big_bad_digit, "z").is_none());
    let big_overflow: &[u8] =
        b"{\"sub\":\"u\",\"iss\":\"i\",\"exp\":1,\"iat\":1,\"z\":999999999999999999999}";
    assert!(extract_extra_claim_fast::<false>(big_overflow, "z").is_none());
    let big_comma: &[u8] =
        b"{\"sub\":\"u\",\"iss\":\"i\",\"exp\":1,\"iat\":1,\"z\":12345678901234567890,\"k\":1}";
    assert!(extract_extra_claim_fast::<false>(big_comma, "z").is_some());
    let big_unterm: &[u8] =
        b"{\"sub\":\"u\",\"iss\":\"i\",\"exp\":1,\"iat\":1,\"z\":1234567890123456789";
    assert!(extract_extra_claim_fast::<false>(big_unterm, "z").is_none());
    let svc: JwtService = JwtService::from(JwtConfig::new("secret-key-large", 3600, "iss"));
    let mut bad_large_tok: String = String::from(HS256_HEADER_PREFIX);
    for _ in 0..350usize {
        bad_large_tok.push('A');
    }
    bad_large_tok.push('!');
    bad_large_tok.push('A');
    let (inner, outer): ([u32; 8], [u32; 8]) = hmac_sha256_midstate(b"secret-key-large");
    let mut sig: [u8; HS256_SIGNATURE_B64_LEN] = [0u8; HS256_SIGNATURE_B64_LEN];
    unsafe {
        hmac_sha256_b64_into(&inner, &outer, bad_large_tok.as_bytes(), sig.as_mut_ptr());
    }
    bad_large_tok.push('.');
    bad_large_tok.push_str(from_utf8(&sig).unwrap());
    assert!(svc.get_from_token(&bad_large_tok, "z").is_err());
    assert!(
        svc.validate_token_with_extra_claims(&bad_large_tok)
            .is_err()
    );
    let flat_extra: &[u8] =
        b"{\"sub\":\"u\",\"iss\":\"i\",\"exp\":10,\"iat\":5,\"aud\":\"a\",\"s\":\"v\",\"n\":7,\"t\":true,\"f\":false,\"z\":null}";
    let parsed_flat: (&str, &str, usize, usize, bool, HashMap<String, Value>) =
        parse_extra_claims_fast::<false>(flat_extra).unwrap();
    assert_eq!(parsed_flat.0, "u");
    assert_eq!(parsed_flat.1, "i");
    assert_eq!(parsed_flat.2, 10);
    assert_eq!(parsed_flat.3, 5);
    assert!(parsed_flat.4);
    assert_eq!(
        parsed_flat.5.get("s"),
        Some(&Value::String("v".to_string()))
    );
    assert_eq!(parsed_flat.5.get("n"), Some(&Value::from(7u64)));
    assert_eq!(parsed_flat.5.get("t"), Some(&Value::Bool(true)));
    assert_eq!(parsed_flat.5.get("f"), Some(&Value::Bool(false)));
    assert_eq!(parsed_flat.5.get("z"), Some(&Value::Null));
    let invalid_extras: [&[u8]; 15] = [
        b"{}",
        b"[]",
        b"{x:1}",
        b"{\"sub\"1}",
        b"{\"sub\":1}",
        b"{\"sub\":\"a\",\"sub\":\"b\",\"iss\":\"i\",\"exp\":1,\"iat\":1}",
        b"{\"sub\":\"a\",\"iss\":1,\"exp\":1,\"iat\":1}",
        b"{\"sub\":\"a\",\"iss\":\"i\",\"iss\":\"j\",\"exp\":1,\"iat\":1}",
        b"{\"sub\":\"a\",\"iss\":\"i\",\"exp\":1,\"exp\":2,\"iat\":1}",
        b"{\"sub\":\"a\",\"iss\":\"i\",\"exp\":1,\"iat\":1,\"iat\":2}",
        b"{\"sub\":\"a\",\"iss\":\"i\",\"exp\":1,\"iat\":1,\"x\":[1]}",
        b"{\"sub\":\"a\",\"iss\":\"i\",\"exp\":1,\"iat\":1}x",
        b"{\"sub\":\"a\",\"iss\":\"i\",\"exp\":1,\"iat\":1\"k\":2}",
        b"{\"sub\":\"a\",\"iss\":\"i\",\"exp\":1}",
        b"{\"sub\":\"a\",\"iss\":\"i\",\"iat\":1}",
    ];
    for case in invalid_extras {
        assert!(parse_extra_claims_fast::<false>(case).is_none());
    }
    let mut big_extra: HashMap<String, Value> = HashMap::new();
    let _: Option<Value> = big_extra.insert("pad".to_string(), Value::String("x".repeat(320)));
    let big_tok: JwtToken = svc
        .generate_token_with_extra_claims("u", big_extra)
        .unwrap();
    let big_claims: ExtraJwtClaims = svc
        .validate_token_with_extra_claims(big_tok.get_token())
        .unwrap();
    assert_eq!(big_claims.get_sub(), "u");
    let mut aud_extra: HashMap<String, Value> = HashMap::new();
    let _: Option<Value> = aud_extra.insert("aud".to_string(), Value::String("other".to_string()));
    let aud_tok: JwtToken = svc
        .generate_token_with_extra_claims("u", aud_extra)
        .unwrap();
    assert!(
        svc.validate_token_with_extra_claims(aud_tok.get_token())
            .is_err()
    );
    let mut nested_extra: HashMap<String, Value> = HashMap::new();
    let _: Option<Value> = nested_extra.insert("obj".to_string(), serde_json::json!({"k": 1}));
    let nested_tok: JwtToken = svc
        .generate_token_with_extra_claims("u", nested_extra)
        .unwrap();
    assert_eq!(
        svc.validate_token_with_extra_claims(nested_tok.get_token())
            .unwrap()
            .get_sub(),
        "u"
    );
    let expired_svc: JwtService = JwtService::from(JwtConfig::new("secret-key-large", 0, "iss"));
    let exp_payload: &[u8] = b"{\"sub\":\"u\",\"iss\":\"iss\",\"exp\":1,\"iat\":1,\"k\":1}";
    let mut exp_b64: Vec<u8> = vec![0u8; JwtTlsScratch::b64url_encoded_len(exp_payload.len())];
    unsafe {
        b64url_encode_raw(exp_payload, exp_b64.as_mut_ptr());
    }
    let mut exp_tok: String = String::from(HS256_HEADER_PREFIX);
    exp_tok.push_str(from_utf8(&exp_b64).unwrap());
    unsafe {
        hmac_sha256_b64_into(&inner, &outer, exp_tok.as_bytes(), sig.as_mut_ptr());
    }
    exp_tok.push('.');
    exp_tok.push_str(from_utf8(&sig).unwrap());
    assert_eq!(
        expired_svc
            .validate_token_with_extra_claims(&exp_tok)
            .unwrap_err(),
        JwtValidationError::Expired
    );
    let exp_nested_payload: &[u8] =
        b"{\"sub\":\"u\",\"iss\":\"iss\",\"exp\":1,\"iat\":1,\"obj\":{\"k\":1}}";
    let mut exp_nested_b64: Vec<u8> =
        vec![0u8; JwtTlsScratch::b64url_encoded_len(exp_nested_payload.len())];
    unsafe {
        b64url_encode_raw(exp_nested_payload, exp_nested_b64.as_mut_ptr());
    }
    let mut exp_nested_tok: String = String::from(HS256_HEADER_PREFIX);
    exp_nested_tok.push_str(from_utf8(&exp_nested_b64).unwrap());
    unsafe {
        hmac_sha256_b64_into(&inner, &outer, exp_nested_tok.as_bytes(), sig.as_mut_ptr());
    }
    exp_nested_tok.push('.');
    exp_nested_tok.push_str(from_utf8(&sig).unwrap());
    assert_eq!(
        expired_svc
            .validate_token_with_extra_claims(&exp_nested_tok)
            .unwrap_err(),
        JwtValidationError::Expired
    );
    let mut plain_out: [u8; 96] = [0u8; 96];
    assert_eq!(
        unsafe { b64url_decode_raw_plain(b"A", plain_out.as_mut_ptr()) },
        None
    );
    assert_eq!(
        unsafe { b64url_decode_raw_plain(b"A!", plain_out.as_mut_ptr()) },
        None
    );
    assert_eq!(
        unsafe { b64url_decode_raw_plain(b"AB", plain_out.as_mut_ptr()) },
        None
    );
    assert_eq!(
        unsafe { b64url_decode_raw_plain(b"AA!", plain_out.as_mut_ptr()) },
        None
    );
    assert_eq!(
        unsafe { b64url_decode_raw_plain(b"AAB", plain_out.as_mut_ptr()) },
        None
    );
    assert_eq!(
        unsafe { b64url_decode_raw_plain(b"AAA!", plain_out.as_mut_ptr()) },
        None
    );
    for raw_in in [
        b"\\ab".as_slice(),
        b"a\\b".as_slice(),
        b"ab\\".as_slice(),
        b"a\x01b".as_slice(),
        b"ab\x01".as_slice(),
        b"\\".as_slice(),
        b"\x01".as_slice(),
        b"\\a".as_slice(),
        b"a\\".as_slice(),
        b"a\x01".as_slice(),
        b"abc".as_slice(),
        b"ab".as_slice(),
        b"a".as_slice(),
    ] {
        let mut enc: Vec<u8> = vec![0u8; JwtTlsScratch::b64url_encoded_len(raw_in.len())];
        unsafe {
            b64url_encode_raw(raw_in, enc.as_mut_ptr());
        }
        let dec: (usize, bool) =
            unsafe { b64url_decode_raw_plain(&enc, plain_out.as_mut_ptr()) }.unwrap();
        assert_eq!(dec.0, raw_in.len());
        assert_eq!(&plain_out[..dec.0], raw_in);
    }
    assert_eq!(scan_ascii_quote_swar(b"no_quote_here", 0), None);
    let short_msg: &[u8] = b"short_msg_under_64_bytes";
    let exact64_msg: [u8; 64] = [b'x'; 64];
    let mut s_short: [u8; HS256_SIGNATURE_B64_LEN] = [0u8; HS256_SIGNATURE_B64_LEN];
    let mut s_exact: [u8; HS256_SIGNATURE_B64_LEN] = [0u8; HS256_SIGNATURE_B64_LEN];
    unsafe {
        hmac_sha256_b64_into(&inner, &outer, short_msg, s_short.as_mut_ptr());
        hmac_sha256_b64_into(&inner, &outer, &exact64_msg, s_exact.as_mut_ptr());
    }
    assert_eq!(
        hmac_sha256_verify_b64_batch_4(
            &inner,
            &outer,
            [short_msg, short_msg, short_msg, short_msg],
            [&s_short, &s_short, &s_short, &s_short],
        ),
        [true, true, true, true]
    );
    assert_eq!(
        hmac_sha256_verify_b64_batch_4(
            &inner,
            &outer,
            [&exact64_msg, &exact64_msg, &exact64_msg, &exact64_msg],
            [&s_exact, &s_exact, &s_exact, &s_exact],
        ),
        [true, true, true, true]
    );
    assert!(
        extract_extra_claim_fast::<false>(br#"{"iss":"a\nb","exp":1,"iat":1,"sub":"u"}"#, "k")
            .is_none()
    );
    assert!(
        extract_extra_claim_fast::<false>(br#"{"iss":"a","sub":"u","exp":1,"iat":1,"k":"v"}"#, "k")
            .is_some()
    );
    assert!(
        extract_extra_claim_fast::<false>(br#"{"iss":"a","exp":"bad","iat":1,"sub":"u"}"#, "k")
            .is_none()
    );
    assert!(
        extract_extra_claim_fast::<false>(br#"{"iss":"a","exp":1,"sub":"u","iat":1,"k":"v"}"#, "k")
            .is_some()
    );
    assert!(
        extract_extra_claim_fast::<false>(br#"{"iss":"a","exp":1,"iat":"bad","sub":"u"}"#, "k")
            .is_none()
    );
    assert!(
        extract_extra_claim_fast::<false>(br#"{"iss":"a","exp":1,"iat":1,"sub":"a\nb"}"#, "k")
            .is_none()
    );
    assert!(
        extract_extra_claim_fast::<false>(br#"{"iss":"a","exp":1,"iat":1,"sub":"u"}}"#, "k")
            .is_none()
    );
    assert!(
        extract_extra_claim_fast::<false>(
            br#"{"sub":"u","iss":"a","exp":1,"iat":1,"k":"v"}}"#,
            "k"
        )
        .is_none()
    );
}
