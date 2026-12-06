use super::*;

#[test]
fn test() {
    let two_short: String = join_paths!("/home/", "/user");
    assert_eq!(two_short, "/home/user");
    let two_win: String = join_paths!("C:\\dir\\", "\\sub\\file.txt");
    assert_eq!(two_win, "C:/dir/sub/file.txt");
    let two_empty_base: String = join_paths!("///", "\\\\\\leaf");
    assert_eq!(two_empty_base, "leaf");
    let long_a: String = "a\\".repeat(70);
    let long_b: String = "\\b".repeat(70);
    let two_long: String = join_paths!(long_a, long_b);
    assert!(two_long.len() > 128);
    assert!(!two_long.contains('\\'));
    let two_long_empty_base: String = join_paths!("/", "x".repeat(140));
    assert_eq!(two_long_empty_base.len(), 140);
    let combined_path: String = join_paths!("/home/", "/user/", "/documents", "file.txt");
    assert_eq!(combined_path, "/home/user/documents/file.txt");
    let another_path: String = join_paths!("C:/", "/Program Files", "App");
    assert_eq!(another_path, "C:/Program Files/App");
    let win_path: String = join_paths!("C:\\Users\\", "\\docs\\", "file.txt");
    assert_eq!(win_path, "C:/Users/docs/file.txt");
    let root_path: String = join_paths!("/", "/etc/", "hosts");
    assert_eq!(root_path, "etc/hosts");
    let three_long: String = join_paths!(long_a, "\\mid\\seg", long_b);
    assert!(three_long.len() > 128);
    assert!(!three_long.contains('\\'));
    let three_long_empty: String = join_paths!("", "p".repeat(80), "q".repeat(80));
    assert_eq!(three_long_empty.len(), 161);
    let four_win: String = join_paths!("a\\b\\", "\\c\\d", "/e\\f", "\\g");
    assert_eq!(four_win, "a/b/c/d/e/f/g");
    let four_empty_base: String = join_paths!("/", "/a", "/b", "/c");
    assert_eq!(four_empty_base, "a/b/c");
    let four_long: String = join_paths!(long_a, "\\x", "y\\z", long_b);
    assert!(four_long.len() > 128);
    assert!(!four_long.contains('\\'));
    let four_long_empty: String = join_paths!("/", "m".repeat(50), "n".repeat(50), "o".repeat(50));
    assert_eq!(four_long_empty.len(), 152);
    let five_path: String = join_paths!("root\\a\\", "\\b\\c", "/d", "\\e\\f", "g.txt");
    assert_eq!(five_path, "root/a/b/c/d/e/f/g.txt");
    let five_empty_base: String = join_paths!("///", "\\a", "/b", "c", "d");
    assert_eq!(five_empty_base, "a/b/c/d");
    let owned_base: String = String::from("/var/log/");
    let owned_sub: String = String::from("/app/");
    let from_owned: String = join_paths!(owned_base, owned_sub, "out.log");
    assert_eq!(from_owned, "/var/log/app/out.log");
    assert_eq!(owned_base, "/var/log/");
}
