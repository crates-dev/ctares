use super::*;

#[test]
fn test() {
    let combined_path: String = join_paths!("/home/", "/user/", "/documents", "file.txt");
    assert_eq!(combined_path, "/home/user/documents/file.txt");
    let another_path: String = join_paths!("C:/", "/Program Files", "App");
    assert_eq!(another_path, "C:/Program Files/App");
    let win_path: String = join_paths!("C:\\Users\\", "\\docs\\", "file.txt");
    assert_eq!(win_path, "C:/Users/docs/file.txt");
    let root_path: String = join_paths!("/", "/etc/", "hosts");
    assert_eq!(root_path, "etc/hosts");
    let owned_base: String = String::from("/var/log/");
    let owned_sub: String = String::from("/app/");
    let from_owned: String = join_paths!(owned_base, owned_sub, "out.log");
    assert_eq!(from_owned, "/var/log/app/out.log");
    assert_eq!(owned_base, "/var/log/");
}
