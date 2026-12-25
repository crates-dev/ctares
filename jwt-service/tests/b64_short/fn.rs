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
        extract_extra_claim_fast(zero_claim, "z");
    assert_eq!(
        parsed_zero,
        Some(("u", "i", 0, false, Some(Value::from(0u64))))
    );
    let bad_zero: &[u8] = b"{\"sub\":\"u\",\"iss\":\"i\",\"exp\":1,\"iat\":1,\"z\":01}";
    assert!(extract_extra_claim_fast(bad_zero, "z").is_none());
    let big_u64: &[u8] =
        b"{\"sub\":\"u\",\"iss\":\"i\",\"exp\":1,\"iat\":1,\"z\":12345678901234567890}";
    let parsed_big: Option<(&str, &str, usize, bool, Option<Value>)> =
        extract_extra_claim_fast(big_u64, "z");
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
    assert!(extract_extra_claim_fast(big_bad_digit, "z").is_none());
    let big_overflow: &[u8] =
        b"{\"sub\":\"u\",\"iss\":\"i\",\"exp\":1,\"iat\":1,\"z\":999999999999999999999}";
    assert!(extract_extra_claim_fast(big_overflow, "z").is_none());
    let big_comma: &[u8] =
        b"{\"sub\":\"u\",\"iss\":\"i\",\"exp\":1,\"iat\":1,\"z\":12345678901234567890,\"k\":1}";
    assert!(extract_extra_claim_fast(big_comma, "z").is_some());
    let big_unterm: &[u8] =
        b"{\"sub\":\"u\",\"iss\":\"i\",\"exp\":1,\"iat\":1,\"z\":1234567890123456789";
    assert!(extract_extra_claim_fast(big_unterm, "z").is_none());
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
}
