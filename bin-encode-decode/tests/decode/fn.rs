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
