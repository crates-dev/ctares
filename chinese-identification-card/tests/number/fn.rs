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
