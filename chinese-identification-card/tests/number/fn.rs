use super::*;

#[test]
fn test_is_valid_id_number() {
    let valid: bool = ChineseIdCard::is_valid_id_number("110101202311012176");
    assert!(valid);
    let un_valid: bool = ChineseIdCard::is_invalid_id_number("110101202311012171");
    assert!(un_valid);
}

#[test]
fn test_id_edge_cases_and_utf8_safety() {
    assert!(ChineseIdCard::is_valid_id_number("11010519491231002X"));
    assert!(!ChineseIdCard::is_valid_id_number("11010519491231002x"));
    assert!(ChineseIdCard::is_valid_id_number(String::from(
        "11010519491231002X"
    )));
    assert!(!ChineseIdCard::is_valid_id_number("11010120231101217"));
    assert!(!ChineseIdCard::is_valid_id_number("1101012023110121760"));
    assert!(!ChineseIdCard::is_valid_id_number("11010a202311012176"));
    let utf8_18_bytes: &str = "你好你好你好";
    assert_eq!(utf8_18_bytes.len(), 18);
    assert!(!ChineseIdCard::is_valid_id_number(utf8_18_bytes));
    assert!(ChineseIdCard::is_invalid_id_number(utf8_18_bytes));
}

#[test]
fn test_all_input_types_and_digit_positions() {
    struct WrapStr<'a>(&'a str);
    impl fmt::Display for WrapStr<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(self.0)
        }
    }
    struct WrapStringRef<'a>(&'a String);
    impl fmt::Display for WrapStringRef<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(self.0)
        }
    }
    struct WrapCow<'a>(Cow<'a, str>);
    impl fmt::Display for WrapCow<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(&self.0)
        }
    }
    assert!(!ChineseIdCard::is_valid_id_number("11010120a311012176"));
    assert!(!ChineseIdCard::is_valid_id_number("1101012023110121a6"));
    let owned: String = String::from("110101202311012176");
    assert!(ChineseIdCard::is_valid_id_number(&owned));
    assert!(ChineseIdCard::is_valid_id_number(Cow::Borrowed(
        "110101202311012176"
    )));
    let cow_owned: Cow<'_, str> = Cow::Owned(String::from("11010519491231002X"));
    assert!(ChineseIdCard::is_valid_id_number(cow_owned));
    assert!(ChineseIdCard::is_valid_id_number(WrapStr(
        "110101202311012176"
    )));
    assert!(ChineseIdCard::is_valid_id_number(WrapStringRef(&owned)));
    assert!(ChineseIdCard::is_valid_id_number(WrapCow(Cow::Borrowed(
        "110101202311012176"
    ))));
    assert!(ChineseIdCard::is_valid_id_number(110101202311012176u64));
    assert!(ChineseIdCard::is_valid_id_number(110101202311012176u128));
}
