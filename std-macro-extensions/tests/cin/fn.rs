use super::*;

#[test]
fn test_cin_parse() {
    let input: &str = "1 2 3";
    let numbers: Vec<i32> = cin_parse!(input, Vec<i32>);
    assert_eq!(numbers, vec![1, 2, 3]);
    let single_input: &str = "12";
    let number: i32 = cin_parse!(single_input, i32);
    assert_eq!(number, 12);
    let empty_vec: Vec<i32> = cin_parse!("", Vec<i32>);
    assert!(empty_vec.is_empty());
    let mixed_vec: Vec<i32> = cin_parse!("10 bad 20 -5 oops", Vec<i32>);
    assert_eq!(mixed_vec, vec![10, 20, -5]);
    let unicode_ws: Vec<i32> = cin_parse!("7\u{3000}8\u{00A0}9", Vec<i32>);
    assert_eq!(unicode_ws, vec![7, 8, 9]);
    let invalid_scalar: i32 = cin_parse!("not_a_num", i32);
    assert_eq!(invalid_scalar, 0);
}
