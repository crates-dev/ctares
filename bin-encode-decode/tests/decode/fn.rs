use super::*;

#[test]
fn test_decode() {
    let mut charset: String = String::new();
    for i in 0..26 {
        let ch: char = (b'a' + i) as char;
        charset.push(ch);
    }
    for i in 0..26 {
        let ch: char = (b'A' + i) as char;
        charset.push(ch);
    }
    for i in 0..10 {
        let ch: char = (b'0' + i) as char;
        charset.push(ch);
    }
    charset.push_str("_=");
    let encode_res: Result<String, DecodeError> = Decode::execute(&charset, "aab0aabLaabZaab0");
    assert_eq!(encode_res.unwrap(), "test");
    let payloads: [&str; 4] = [
        "0123456789abcdef",
        "0123456789abcdef0123456789abcdef",
        "0123456789abcdef0123456789abcdef0123456789abcdefX",
        "hello-world-unicode-payload-你好世界-0123456789abcdef0123456789abcdef",
    ];
    for payload in payloads {
        let encoded: String = Encode::execute(&charset, payload).unwrap();
        let decoded: String = Decode::execute(&charset, &encoded).unwrap();
        assert_eq!(decoded, payload);
    }
    let mut bad_tail: String = Encode::execute(&charset, "0123456789abcdef0123456789").unwrap();
    bad_tail.replace_range(bad_tail.len() - 4..bad_tail.len() - 3, "!");
    let _: String = Decode::execute(&charset, &bad_tail).unwrap();
}

#[test]
fn test_encode_decode_simd_all_lengths_and_error_breaks() {
    let charset: &str = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ+/";
    for len in 0..=260usize {
        let mut text: String = String::with_capacity(len);
        for i in 0..len {
            text.push((b'A' + ((i % 26) as u8)) as char);
        }
        let enc: String = Encode::execute(charset, &text).unwrap();
        let dec: String = Decode::execute(charset, &enc).unwrap();
        assert_eq!(dec, text);
    }
    let long_text: String = "0123456789abcdefghijklmnopqrstuvwxyz".repeat(5);
    let mut bad_128: String = Encode::execute(charset, &long_text).unwrap();
    bad_128.replace_range(4..5, "!");
    let _: String = Decode::execute(charset, &bad_128).unwrap();
}

#[test]
fn test_execute_into_zero_alloc_and_edge_cases() {
    let charset: &str = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ+/";
    let mut cs: Charset<'_> = Charset::new();
    cs.charset(charset);
    let mut enc_buf: String = String::from("stale-prefix");
    let mut dec_buf: String = String::from("stale-decoded");
    for len in 0..=260usize {
        let mut text: String = String::with_capacity(len);
        for i in 0..len {
            text.push((b'!' + ((i % 90) as u8)) as char);
        }
        cs.encode_into(&text, &mut enc_buf).unwrap();
        assert_eq!(enc_buf, Encode::execute(charset, &text).unwrap());
        cs.decode_into(&enc_buf, &mut dec_buf).unwrap();
        assert_eq!(dec_buf, text);
    }
    let med_text: &str = "0123456789ab";
    Encode::execute_into(charset, med_text, &mut enc_buf).unwrap();
    let mut bad_c2_med: String = enc_buf.clone();
    bad_c2_med.replace_range(2..3, "Z");
    Decode::execute_into(charset, &bad_c2_med, &mut dec_buf).unwrap();
    assert_eq!(dec_buf, Decode::execute(charset, &bad_c2_med).unwrap());
    let mut bad_c3_med: String = enc_buf.clone();
    bad_c3_med.replace_range(3..4, "!");
    Decode::execute_into(charset, &bad_c3_med, &mut dec_buf).unwrap();
    assert_eq!(dec_buf, Decode::execute(charset, &bad_c3_med).unwrap());
    let mut bad_tail_med: String = enc_buf.clone();
    bad_tail_med.replace_range(bad_tail_med.len() - 2..bad_tail_med.len() - 1, "Z");
    Decode::execute_into(charset, &bad_tail_med, &mut dec_buf).unwrap();
    assert_eq!(dec_buf, Decode::execute(charset, &bad_tail_med).unwrap());
    let wide_charset: String = format!("{charset}00");
    let mut fresh_dec: String = String::new();
    Encode::execute_into(&wide_charset, "hello-wide-ascii", &mut enc_buf).unwrap();
    Decode::execute_into(&wide_charset, &enc_buf, &mut fresh_dec).unwrap();
    assert_eq!(fresh_dec, "hello-wide-ascii");
    Decode::execute_into(&wide_charset, &enc_buf, &mut fresh_dec).unwrap();
    assert_eq!(fresh_dec, "hello-wide-ascii");
    let mut uni_charset: String = String::new();
    for i in 0..64u32 {
        uni_charset.push(char::from_u32(0x4E00 + i).unwrap());
    }
    let mut fresh_uni_dec: String = String::new();
    Encode::execute_into(&uni_charset, "hello-unicode", &mut enc_buf).unwrap();
    Decode::execute_into(&uni_charset, &enc_buf, &mut fresh_uni_dec).unwrap();
    assert_eq!(fresh_uni_dec, "hello-unicode");
    Decode::execute_into(&uni_charset, &enc_buf, &mut fresh_uni_dec).unwrap();
    assert_eq!(fresh_uni_dec, "hello-unicode");
    let mut non_ascii_64b: String = String::new();
    for i in 0..32u32 {
        non_ascii_64b.push(char::from_u32(0x00C0 + i).unwrap());
    }
    assert_eq!(non_ascii_64b.len(), 64);
    assert!(Encode::execute_into(&non_ascii_64b, "ab", &mut enc_buf).is_err());
    assert!(Decode::execute_into(&non_ascii_64b, "ab", &mut dec_buf).is_err());
    let unaligned_33: String = format!("{}!", Encode::execute(charset, "01234567").unwrap());
    assert_eq!(unaligned_33.len(), 33);
    Decode::execute_into(charset, &unaligned_33, &mut dec_buf).unwrap();
    assert_eq!(dec_buf, "01234567");
    let invalid_utf8_wide: String = format!(
        "{}{}{}{}",
        &wide_charset[0..1],
        &wide_charset[0..1],
        &wide_charset[3..4],
        &wide_charset[63..64]
    );
    Decode::execute_into(&wide_charset, &invalid_utf8_wide, &mut fresh_dec).unwrap();
    assert!(fresh_dec.is_empty());
    let uni_chars: Vec<char> = uni_charset.chars().collect();
    let invalid_utf8_uni: String = format!(
        "{}{}{}{}",
        uni_chars[0], uni_chars[0], uni_chars[3], uni_chars[63]
    );
    Decode::execute_into(&uni_charset, &invalid_utf8_uni, &mut fresh_uni_dec).unwrap();
    assert!(fresh_uni_dec.is_empty());
    let dup_ascii_64: String = "A".repeat(64);
    assert!(Encode::execute_into(&dup_ascii_64, "ab", &mut enc_buf).is_err());
    assert!(Decode::execute_into(&dup_ascii_64, "AAAA", &mut dec_buf).is_err());
    let invalid_utf8_enc: String = format!(
        "{}{}{}{}",
        &charset[0..1],
        &charset[0..1],
        &charset[3..4],
        &charset[63..64]
    );
    Decode::execute_into(charset, &invalid_utf8_enc, &mut dec_buf).unwrap();
    assert!(dec_buf.is_empty());
    assert!(Encode::execute_into("short", "abc", &mut enc_buf).is_err());
    assert!(Decode::execute_into("short", "abcd", &mut dec_buf).is_err());
}
