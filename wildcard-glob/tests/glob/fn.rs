use super::*;

#[test]
fn test_glob_wildcards_and_path_awareness() {
    let p1: GlobPattern = GlobPattern::compile("/api/*/users").unwrap();
    assert!(p1.is_match("/api/v1/users"));
    assert!(!p1.is_match("/api/v1/sub/users"));
    let p2: GlobPattern = GlobPattern::compile("/api/**/users").unwrap();
    assert!(p2.is_match("/api/v1/sub/users"));
    assert!(p2.is_match("/api//users"));
    let p3: GlobPattern = GlobPattern::compile("*.{rs,toml,md}").unwrap();
    assert!(p3.is_match("lib.rs"));
    assert!(p3.is_match("Cargo.toml"));
    assert!(!p3.is_match("src/lib.rs"));
    let p4: GlobPattern = GlobPattern::compile("**/*.{js,ts}").unwrap();
    assert!(p4.is_match("a/b/c/app.ts"));
    assert!(!p4.is_match("a/b/c/app.rs"));
    let p5: GlobPattern = GlobPattern::compile_flat("api/*/item").unwrap();
    assert!(p5.is_match("api/v1/v2/item"));
}

#[test]
fn test_glob_char_classes_and_escapes() {
    let cls: GlobPattern = GlobPattern::compile("item-[a-z][0-9].txt").unwrap();
    assert!(cls.is_match("item-a5.txt"));
    assert!(!cls.is_match("item-A5.txt"));
    let neg: GlobPattern = GlobPattern::compile("[!0-9]?.log").unwrap();
    assert!(neg.is_match("a1.log"));
    assert!(!neg.is_match("51.log"));
    let esc: GlobPattern = GlobPattern::compile(r"a\*b\?c").unwrap();
    assert!(esc.is_match("a*b?c"));
    assert!(!esc.is_match("axbyc"));
    assert_eq!(
        GlobPattern::compile("[abc").unwrap_err(),
        GlobError::UnclosedClass
    );
    assert_eq!(
        GlobPattern::compile("{a,b").unwrap_err(),
        GlobError::UnclosedBrace
    );
    assert_eq!(
        GlobPattern::compile("a}").unwrap_err(),
        GlobError::UnmatchedCloseBrace
    );
    assert_eq!(
        GlobPattern::compile("[z-a]").unwrap_err(),
        GlobError::InvalidRange
    );
    assert_eq!(
        GlobPattern::from_str("/healthz").unwrap().as_str(),
        "/healthz"
    );
}

#[test]
fn test_glob_set_exact_and_wildcard() {
    let set: GlobSet =
        GlobSet::compile(["/healthz", "/metrics", "/api/v1/**", "*.static"]).unwrap();
    assert_eq!(set.len(), 4);
    assert!(!set.is_empty());
    assert!(set.is_match("/healthz"));
    assert!(set.is_match("/api/v1/orders/42"));
    assert!(set.is_match("logo.static"));
    assert!(!set.is_match("/api/v2/orders"));
}
