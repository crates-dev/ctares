use super::*;

#[test]
fn test_sha256_and_rfc4231_hmac_standard_vectors() {
    assert_eq!(
        hex_encode(&sha256(b"abc")),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let key1: [u8; 20] = [0x0b; 20];
    assert_eq!(
        hex_encode(&hmac_sha256(&key1, b"Hi There")),
        "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
    );
    assert_eq!(
        hex_encode(&hmac_sha256(b"Jefe", b"what do ya want for nothing?")),
        "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
    );
    let key6: [u8; 131] = [0xaa; 131];
    assert_eq!(
        hex_encode(&hmac_sha256(
            &key6,
            b"Test Using Larger Than Block-Size Key - Hash Key First"
        )),
        "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
    );
    assert!(constant_time_eq(b"secret", b"secret"));
    assert!(!constant_time_eq(b"secret", b"secreT"));
    assert!(!constant_time_eq(b"secret", b"short"));
}

#[test]
fn test_rfc5869_hkdf_sha256_vector_1() {
    let ikm: [u8; 22] = [0x0b; 22];
    let salt: Vec<u8> = hex_decode("000102030405060708090a0b0c").unwrap();
    let info: Vec<u8> = hex_decode("f0f1f2f3f4f5f6f7f8f9").unwrap();
    let mut okm: [u8; 42] = [0u8; 42];
    assert!(hkdf_sha256(&salt, &ikm, &info, &mut okm));
    assert_eq!(
        hex_encode(&okm),
        "3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf34007208d5b887185865"
    );
}

#[test]
fn test_rfc6238_totp_sha256_and_signed_tokens() {
    let secret: &[u8] = b"12345678901234567890123456789012";
    assert_eq!(totp_sha256(secret, 59, 30, 8), 46_119_246);
    assert_eq!(totp_sha256(secret, 1_111_111_109, 30, 8), 68_084_774);
    assert!(verify_totp_sha256(secret, 46_119_246, 89, 30, 8, 1));
    assert!(!verify_totp_sha256(secret, 46_119_246, 150, 30, 8, 1));
    let codec: SignedTokenCodec = SignedTokenCodec::new(b"signing-key");
    let token: String = codec.sign(b"user:42", 2_000);
    assert_eq!(codec.verify_utf8(&token, 1_500).as_deref(), Some("user:42"));
    assert_eq!(codec.verify(&token, 2_001), None);
    let mut tampered: String = token.clone();
    tampered.push('x');
    assert_eq!(codec.verify(&tampered, 1_500), None);
    let b64: String = base64url_encode(b"hello world!");
    assert_eq!(
        base64url_decode(&b64).as_deref(),
        Some(b"hello world!".as_slice())
    );
}
