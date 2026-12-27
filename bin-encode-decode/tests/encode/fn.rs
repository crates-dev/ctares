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
    let encode_res: Result<String, EncodeError> = Encode::execute(&charset, "test");
    assert_eq!(encode_res.unwrap(), "aab0aabLaabZaab0");
}

#[test]
fn test_non64_ascii_encode_all_paths_r87() {
    let mut contig: String = (0x21u8..0x61u8).map(|b: u8| b as char).collect();
    contig.push_str("!!!!");
    let c2_only: String =
        "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz-_0123".to_string();
    let non_c2: String =
        "9876543210ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz-_9876".to_string();
    let c2_break_2: String =
        "0193456782ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz-_0193".to_string();
    let over_255_ascii: String = format!("{}{}", c2_only, "0".repeat(200));
    let invalid_non64: String = "0123456789abcdef0123456789abcdef".to_string();
    assert!(matches!(
        Encode::execute(&invalid_non64, "hello"),
        Err(EncodeError::CharsetError)
    ));
    let mut out: String = String::new();
    assert!(matches!(
        Encode::execute_into(&invalid_non64, "hello", &mut out),
        Err(EncodeError::CharsetError)
    ));
    let over_255_enc: String = Encode::execute(&over_255_ascii, "hello!").unwrap();
    assert_eq!(
        Decode::execute(&over_255_ascii, &over_255_enc).unwrap(),
        "hello!"
    );
    let inputs: [&str; 6] = [
        "",
        "ab",
        "hello!",
        "0123456789abcdef",
        "0123456789abcdefXYZ",
        "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_extra_tail",
    ];
    for charset in [&contig, &c2_only, &non_c2, &c2_break_2] {
        for &inp in &inputs {
            let owned: String = Encode::execute(charset, inp).unwrap();
            out.clear();
            Encode::execute_into(charset, inp, &mut out).unwrap();
            assert_eq!(owned, out);
            let mut fresh: String = String::new();
            Encode::execute_into(charset, inp, &mut fresh).unwrap();
            assert_eq!(owned, fresh);
            let decoded: String = Decode::execute(charset, &owned).unwrap();
            assert_eq!(decoded, inp);
        }
        let owned_hit: String = Encode::execute(charset, "0123456789abcdef").unwrap();
        assert_eq!(
            Decode::execute(charset, &owned_hit).unwrap(),
            "0123456789abcdef"
        );
    }
}
