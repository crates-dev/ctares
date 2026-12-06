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

#[test]
fn test_glob_error_display_and_pattern_metadata() {
    let errors: [GlobError; 6] = [
        GlobError::UnclosedClass,
        GlobError::UnclosedBrace,
        GlobError::UnmatchedCloseBrace,
        GlobError::TrailingEscape,
        GlobError::InvalidRange,
        GlobError::ExpansionLimitExceeded,
    ];
    for err in errors {
        assert!(!err.to_string().is_empty());
    }
    assert_eq!(
        GlobPattern::compile("abc\\").unwrap_err(),
        GlobError::TrailingEscape
    );
    assert_eq!(
        GlobPattern::compile("[]").unwrap_err(),
        GlobError::UnclosedClass
    );
    assert_eq!(
        GlobPattern::compile("{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}{a,b}").unwrap_err(),
        GlobError::ExpansionLimitExceeded
    );
    let aware: GlobPattern = GlobPattern::compile("src/*.rs").unwrap();
    assert!(aware.is_path_aware());
    assert_eq!(aware.to_string(), "src/*.rs");
    let flat: GlobPattern = GlobPattern::compile_flat("src/*.rs").unwrap();
    assert!(!flat.is_path_aware());
}

#[test]
fn test_glob_braces_classes_fast_paths_and_tokens() {
    let nested: GlobPattern = GlobPattern::compile("{a,{b,c},[d,e],f\\,g}").unwrap();
    assert!(nested.is_match("a"));
    assert!(nested.is_match("b"));
    assert!(nested.is_match("c"));
    assert!(nested.is_match(","));
    assert!(nested.is_match("f,g"));
    assert!(!nested.is_match("z"));
    let escaped_class: GlobPattern = GlobPattern::compile(r"[\a-\z][a-][z-é][α-ω]").unwrap();
    assert!(escaped_class.is_match("m-éβ"));
    assert!(escaped_class.is_match("aazα"));
    assert!(!escaped_class.is_match("0-éβ"));
    let suffix_dstar: GlobPattern = GlobPattern::compile("**foo").unwrap();
    assert!(suffix_dstar.is_match("a/b/foo"));
    assert!(!suffix_dstar.is_match("a/b/bar"));
    let star_prefix: GlobPattern = GlobPattern::compile("dir/*").unwrap();
    assert!(star_prefix.is_match("dir/file"));
    assert!(!star_prefix.is_match("dir/sub/file"));
    assert!(!star_prefix.is_match("other/file"));
    let contains: GlobPattern = GlobPattern::compile("**mid**").unwrap();
    assert!(contains.is_match("xx/mid/yy"));
    assert!(!contains.is_match("xx/other/yy"));
    let dstar_slash_nested: GlobPattern = GlobPattern::compile("**/*a/b").unwrap();
    assert!(dstar_slash_nested.is_match("x/ya/b"));
    assert!(!dstar_slash_nested.is_match("ya/b"));
    let dstar_non_slash: GlobPattern = GlobPattern::compile("**a*b").unwrap();
    assert!(dstar_non_slash.is_match("x/ayb"));
    let dstar_slash_non_star: GlobPattern = GlobPattern::compile("**/a?b").unwrap();
    assert!(dstar_slash_non_star.is_match("x/axb"));
    let dstar_slash_star_q: GlobPattern = GlobPattern::compile("**/*a?b").unwrap();
    assert!(dstar_slash_star_q.is_match("x/ya_b"));
    let dstar_q_dstar: GlobPattern = GlobPattern::compile("**a?b**").unwrap();
    assert!(dstar_q_dstar.is_match("xx/axb/yy"));
    let p_star_s: GlobPattern = GlobPattern::compile("ab*cd").unwrap();
    assert!(!p_star_s.is_match("abc"));
    assert!(!p_star_s.is_match("xbcd"));
    assert!(!p_star_s.is_match("abce"));
    let p_dstar_s: GlobPattern = GlobPattern::compile("ab**cd").unwrap();
    assert!(!p_dstar_s.is_match("abc"));
    assert!(!p_dstar_s.is_match("xbcd"));
    assert!(!p_dstar_s.is_match("abce"));
    let single_q: GlobPattern = GlobPattern::compile("?").unwrap();
    assert!(single_q.is_match("x"));
    assert!(!single_q.is_match("/"));
    assert!(!single_q.is_match(""));
    let flat_q: GlobPattern = GlobPattern::compile_flat("?[a-z/]").unwrap();
    assert!(flat_q.is_match("//"));
    assert!(!flat_q.is_match("/0"));
    let tok_guard: GlobPattern = GlobPattern::compile("pre?mid*end").unwrap();
    assert!(!tok_guard.is_match("short"));
    assert!(!tok_guard.is_match("xxxXmidYend"));
    assert!(!tok_guard.is_match("preXmidYxxx"));
    assert!(tok_guard.is_match("preXmidZZend"));
    assert!(!tok_guard.is_match("preXmidZ/Zend"));
    let tok_ascii_bt: GlobPattern = GlobPattern::compile("a**b*c?d*").unwrap();
    assert!(tok_ascii_bt.is_match("a/x/b1c2d"));
    assert!(tok_ascii_bt.is_match("ab1b2c3d4"));
    assert!(!tok_ascii_bt.is_match("ab1/c2d"));
    assert!(!tok_ascii_bt.is_match("ab1c/d"));
    assert!(!tok_ascii_bt.is_match("a/b/c"));
    let tok_ascii_cls: GlobPattern = GlobPattern::compile("[a-z/]?").unwrap();
    assert!(tok_ascii_cls.is_match("ax"));
    assert!(!tok_ascii_cls.is_match("/x"));
    assert!(!tok_ascii_cls.is_match("axextra"));
    let tok_ascii_trail: GlobPattern = GlobPattern::compile("?x*").unwrap();
    assert!(tok_ascii_trail.is_match("ax"));
    assert!(!tok_ascii_trail.is_match("a"));
    let tok_utf8_aware: GlobPattern = GlobPattern::compile("é**b*[α-ωa-z]?*").unwrap();
    assert!(tok_utf8_aware.is_match("é中/xb中αy"));
    assert!(tok_utf8_aware.is_match("éb中ax"));
    assert!(!tok_utf8_aware.is_match("éb中/αx"));
    assert!(!tok_utf8_aware.is_match("ébα/"));
    assert!(!tok_utf8_aware.is_match("éb/α"));
    let tok_utf8_neg: GlobPattern = GlobPattern::compile("[!α-ω/]?").unwrap();
    assert!(tok_utf8_neg.is_match("中x"));
    assert!(tok_utf8_neg.is_match("éx"));
    assert!(!tok_utf8_neg.is_match("βx"));
    assert!(!tok_utf8_neg.is_match("/中"));
    assert!(!tok_utf8_neg.is_match("中xy"));
    let tok_utf8_flat: GlobPattern = GlobPattern::compile_flat("?[a-z/]").unwrap();
    assert!(tok_utf8_flat.is_match("é/"));
    assert!(tok_utf8_flat.is_match("/a"));
    assert!(!tok_utf8_flat.is_match("é0"));
    let tok_utf8_dstar_fail: GlobPattern = GlobPattern::compile("é?z").unwrap();
    assert!(!tok_utf8_dstar_fail.is_match("é中x"));
    assert!(tok_utf8_dstar_fail.is_match("é中z"));
    let tok_utf8_star_trail: GlobPattern = GlobPattern::compile("é?a*").unwrap();
    assert!(tok_utf8_star_trail.is_match("é中a"));
    assert!(!tok_utf8_star_trail.is_match("é中"));
}

#[test]
fn test_glob_set_all_branches_and_overflow_64() {
    let empty_set: GlobSet = GlobSet::default();
    assert!(empty_set.is_empty());
    assert!(!empty_set.is_match("anything"));
    let mut exact_only: GlobSet = GlobSet::new();
    exact_only.add_pattern(GlobPattern::compile("").unwrap());
    exact_only.add_pattern(GlobPattern::compile("ab").unwrap());
    exact_only.add_pattern(GlobPattern::compile("abcd").unwrap());
    exact_only.add_pattern(GlobPattern::compile("0123456789").unwrap());
    exact_only.add_pattern(GlobPattern::compile("/api/v1/very-long-exact-path-12345").unwrap());
    assert!(exact_only.is_match(""));
    assert!(exact_only.is_match("ab"));
    assert!(exact_only.is_match("abcd"));
    assert!(exact_only.is_match("/api/v1/very-long-exact-path-12345"));
    assert!(!exact_only.is_match("nope"));
    assert!(!exact_only.is_match("/api/v1/very-long-exact-path-12345-longer"));
    let mut ranged_exact: GlobSet = GlobSet::new();
    ranged_exact.add_pattern(GlobPattern::compile("abcd").unwrap());
    assert!(!ranged_exact.is_match("a"));
    assert!(!ranged_exact.is_match("abcdef"));
    assert!(!ranged_exact.is_match("wxyz"));
    let mut wildcard_set: GlobSet = GlobSet::new();
    wildcard_set.add_pattern(GlobPattern::compile("{foo,bar}").unwrap());
    wildcard_set.add_pattern(GlobPattern::compile("a*b").unwrap());
    wildcard_set.add_pattern(GlobPattern::compile("a**b").unwrap());
    wildcard_set.add_pattern(GlobPattern::compile("**sub**").unwrap());
    wildcard_set.add_pattern(GlobPattern::compile("x?y").unwrap());
    wildcard_set.add_pattern(GlobPattern::compile("**").unwrap());
    assert!(wildcard_set.is_match(""));
    assert!(wildcard_set.is_match("foo"));
    assert!(wildcard_set.is_match("zzsubzz"));
    assert!(wildcard_set.is_match("x1y"));
    let mut many_set: GlobSet = GlobSet::new();
    for i in 0..70usize {
        let pat: String = format!("p{i:03}*");
        many_set.add_pattern(GlobPattern::compile(&pat).unwrap());
    }
    assert!(many_set.is_match("p068_value"));
    assert!(!many_set.is_match("z_unmatched"));
    assert!(!many_set.is_match(""));
}
