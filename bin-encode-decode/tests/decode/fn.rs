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
