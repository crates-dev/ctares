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

#[test]
fn test_glob_specialized_wild_segments_and_swar_paths() {
    let p_dstar_mid: GlobPattern = GlobPattern::compile("**/src/**/*.{rs,toml,md}").unwrap();
    assert!(p_dstar_mid.is_match("workspace/crate/src/deep/nested/mod.rs"));
    assert!(p_dstar_mid.is_match("a/src/d/b.rs"));
    assert!(!p_dstar_mid.is_match("a/srx/src_nope/b.rs"));
    assert!(!p_dstar_mid.is_match("workspace/crate/src/mod.rs"));
    assert!(!p_dstar_mid.is_match("workspace/crate/lib/deep/mod.rs"));
    assert!(!p_dstar_mid.is_match("workspace/crate/src/deep/mod.txt"));
    assert!(!p_dstar_mid.is_match("short.rs"));
    assert!(!p_dstar_mid.is_match("a/b/c.rs"));
    assert!(!p_dstar_mid.is_match("a/s/b/c.rs"));
    assert!(!p_dstar_mid.is_match("a/src/b/mod.rs_no"));
    let p_dstar_mid_short: GlobPattern = GlobPattern::compile("**/ab/**/*.1").unwrap();
    assert!(p_dstar_mid_short.is_match("x/ab/y/z.1"));
    assert!(!p_dstar_mid_short.is_match("x/ac/y.1"));
    assert!(!p_dstar_mid_short.is_match("x/abx/y.1"));
    assert!(!p_dstar_mid_short.is_match("x/ab/y.2"));
    assert!(!p_dstar_mid_short.is_match("x/ab/y.é"));
    assert!(!p_dstar_mid_short.is_match(""));
    let p_non_ascii_end: GlobPattern = GlobPattern::compile("*é").unwrap();
    assert!(p_non_ascii_end.is_match("abé"));
    let p_same_last_star: GlobPattern = GlobPattern::compile("ab*cd").unwrap();
    assert!(!p_same_last_star.is_match("abd"));
    assert!(!p_same_last_star.is_match("abxd"));
    let p_same_last_dstar: GlobPattern = GlobPattern::compile("ab**cd").unwrap();
    assert!(!p_same_last_dstar.is_match("abd"));
    let p_pre_dstar_slash_star: GlobPattern = GlobPattern::compile("/static/**/*.js").unwrap();
    assert!(p_pre_dstar_slash_star.is_match("/static/assets/js/bundle.min.js"));
    assert!(p_pre_dstar_slash_star.is_match("/static//a.js"));
    assert!(!p_pre_dstar_slash_star.is_match("/static/a.js"));
    assert!(!p_pre_dstar_slash_star.is_match("/static/abcdefghijkl.js"));
    assert!(!p_pre_dstar_slash_star.is_match("/static/.js"));
    assert!(!p_pre_dstar_slash_star.is_match("/other/a/b.js"));
    assert!(!p_pre_dstar_slash_star.is_match("/static/a/b.cs"));
    assert!(!p_pre_dstar_slash_star.is_match("/st.js"));
    let p_star_mid_star: GlobPattern = GlobPattern::compile("a*xy/z*cd").unwrap();
    assert!(p_star_mid_star.is_match("a12xy/z34cd"));
    assert!(!p_star_mid_star.is_match("a/cd"));
    assert!(!p_star_mid_star.is_match("a1234567890cd"));
    assert!(!p_star_mid_star.is_match("ax/z34cd"));
    assert!(!p_star_mid_star.is_match("a12xy/cd"));
    assert!(!p_star_mid_star.is_match("a12xz/z34cd"));
    assert!(!p_star_mid_star.is_match("a12xy/z3/4cd"));
    assert!(!p_star_mid_star.is_match("x12xy/z34cd"));
    assert!(!p_star_mid_star.is_match("a12xy/z34xd"));
    let p_tok_same_last: GlobPattern = GlobPattern::compile("pre?mid*end").unwrap();
    assert!(!p_tok_same_last.is_match("preXmidYxxd"));
    let p_star_no_slash: GlobPattern = GlobPattern::compile("a*mid*b").unwrap();
    assert!(p_star_no_slash.is_match("a1mid2b"));
    assert!(!p_star_no_slash.is_match("a1/mid2b"));
    let p_trail_dstar: GlobPattern = GlobPattern::compile("?a**").unwrap();
    assert!(p_trail_dstar.is_match("xa/b/c"));
    assert!(!p_trail_dstar.is_match("xb/c"));
    let p_near_miss_1: GlobPattern = GlobPattern::compile("pre**x*suf").unwrap();
    assert!(!p_near_miss_1.is_match("pre/a/xb/suf"));
    assert!(p_near_miss_1.is_match("pre/a/xbsuf"));
    let p_near_miss_2: GlobPattern = GlobPattern::compile("pre**/a**/*suf").unwrap();
    assert!(p_near_miss_2.is_match("pre/a/b/csuf"));
    let p_near_miss_3: GlobPattern = GlobPattern::compile("**/a?b/**/*suf").unwrap();
    assert!(p_near_miss_3.is_match("x/axb/y/zsuf"));
    let p_near_miss_4: GlobPattern = GlobPattern::compile("a*x?y*b").unwrap();
    assert!(p_near_miss_4.is_match("a1x_y2b"));
    let p_near_miss_5: GlobPattern = GlobPattern::compile("**/a**/b*suf").unwrap();
    assert!(p_near_miss_5.is_match("x/a/y/b1suf"));
    let p_near_miss_6: GlobPattern = GlobPattern::compile("**/a*/*suf").unwrap();
    assert!(p_near_miss_6.is_match("x/a1/2suf"));
    assert_eq!(
        GlobPattern::compile("abc[").unwrap_err(),
        GlobError::UnclosedClass
    );
    let p_near_miss_7: GlobPattern = GlobPattern::compile("**/a**/?suf").unwrap();
    assert!(p_near_miss_7.is_match("x/a/y/zsuf"));
    let p_near_miss_8: GlobPattern = GlobPattern::compile("pre**/?suf").unwrap();
    assert!(p_near_miss_8.is_match("pre/a/xsuf"));
    let p_near_miss_9: GlobPattern = GlobPattern::compile("**/a**/*s/t").unwrap();
    assert!(p_near_miss_9.is_match("x/a/y/zs/t"));
    let p_near_miss_10: GlobPattern = GlobPattern::compile("?a**/*suf").unwrap();
    assert!(p_near_miss_10.is_match("xa/b/csuf"));
    let p_near_miss_11: GlobPattern = GlobPattern::compile("**/a**b*suf").unwrap();
    assert!(p_near_miss_11.is_match("x/a/y/bzsuf"));
    let p_near_miss_12: GlobPattern = GlobPattern::compile("*a?b").unwrap();
    assert!(p_near_miss_12.is_match("1axb"));
    let set: GlobSet = GlobSet::compile([
        "/api/v*/users/*/profile",
        "/static/**/*.{js,css,png,svg}",
        "**/src/**/*.{rs,toml}",
        "/healthz",
    ])
    .unwrap();
    assert!(set.is_match("/api/v2/users/9912/profile"));
    assert!(set.is_match("/static/assets/js/bundle.min.js"));
    assert!(set.is_match("workspace/crate/src/deep/mod.rs"));
    assert!(set.is_match("/healthz"));
    assert!(!set.is_match("/other/nope.txt"));
}

#[test]
fn test_glob_case_insensitive_bytes_and_multiword_set_matches() {
    let ci: GlobPattern = GlobPattern::compile_case_insensitive("SRC/**/*.RS").unwrap();
    assert!(ci.is_case_insensitive());
    assert_eq!(ci.as_str(), "SRC/**/*.RS");
    assert!(ci.is_match("src/lib/mod.rs"));
    assert!(ci.is_match("SRC/LIB/MOD.RS"));
    assert!(ci.is_match_bytes(b"Src/App/Main.Rs"));
    assert!(!ci.is_match_bytes(&[0xff, 0xfe]));
    let long_upper: String = format!("SRC/{}/FILE.RS", "A".repeat(300));
    assert!(ci.is_match(&long_upper));
    assert!(!ci.is_match("src/lib/mod.toml"));
    let cs: GlobPattern = GlobPattern::compile("src/*.rs").unwrap();
    assert!(!cs.is_case_insensitive());
    assert!(cs.is_match_bytes(b"src/lib.rs"));
    assert!(!cs.is_match_bytes(b"SRC/lib.rs"));
    let mut set: GlobSet = GlobSet::new();
    assert!(set.add_str("*.rs").is_ok());
    assert!(set.add_str("lib.rs").is_ok());
    assert!(set.add_str("lib.*").is_ok());
    assert!(set.add_str("[bad").is_err());
    assert_eq!(set.first_match("lib.rs"), Some(0));
    assert_eq!(set.matches("lib.rs"), vec![0, 1, 2]);
    assert_eq!(set.first_match("main.toml"), None);
    assert!(set.matches("main.toml").is_empty());
    let mut exact_first: GlobSet = GlobSet::new();
    assert!(exact_first.add_str("exact.txt").is_ok());
    assert!(exact_first.add_str("*.txt").is_ok());
    assert_eq!(exact_first.first_match("exact.txt"), Some(0));
    assert_eq!(exact_first.matches("exact.txt"), vec![0, 1]);
    let mut ci_set: GlobSet = GlobSet::new();
    ci_set.add_pattern(GlobPattern::compile_case_insensitive("API/*.JSON").unwrap());
    ci_set.add_pattern(GlobPattern::compile_case_insensitive("123*456").unwrap());
    assert!(ci_set.is_match("api/users.json"));
    assert!(ci_set.is_match("API/USERS.JSON"));
    assert!(ci_set.is_match("123ABC456"));
    assert_eq!(ci_set.first_match("Api/Orders.Json"), Some(0));
    assert_eq!(ci_set.matches("Api/Orders.Json"), vec![0]);
    let mut exact_only: GlobSet = GlobSet::new();
    assert!(exact_only.add_str("alpha").is_ok());
    assert_eq!(exact_only.first_match("alpha"), Some(0));
    assert_eq!(exact_only.first_match("gamma"), None);
    assert_eq!(exact_only.matches("alpha"), vec![0]);
    assert!(exact_only.matches("gamma").is_empty());
    let mut big: GlobSet = GlobSet::new();
    for i in 0..140usize {
        let pat: String = format!("r{i:03}*_end");
        assert!(big.add_str(&pat).is_ok());
    }
    assert!(big.add_str("**").is_ok());
    assert!(big.is_match("r135_mid_end"));
    assert_eq!(big.first_match("r135_mid_end"), Some(135));
    assert_eq!(big.matches("r135_mid_end"), vec![135, 140]);
    assert_eq!(big.first_match(""), Some(140));
    assert_eq!(big.matches(""), vec![140]);
    let mut ci_multi: GlobSet = GlobSet::new();
    ci_multi.add_pattern(GlobPattern::compile_case_insensitive("LONG_NOPE_*_END").unwrap());
    ci_multi.add_pattern(GlobPattern::compile_case_insensitive("LONG_*_END").unwrap());
    let long_upper: String = format!("LONG_{}_END", "A".repeat(260));
    assert!(ci_multi.is_match(&long_upper));
    assert_eq!(ci_multi.first_match(&long_upper), Some(1));
    assert_eq!(ci_multi.matches(&long_upper), vec![1]);
    assert_eq!(ci_multi.first_match("long_lower_end"), Some(1));
    let mut brace_dup: GlobSet = GlobSet::new();
    assert!(brace_dup.add_str("{a*,*z}").is_ok());
    assert_eq!(brace_dup.matches("az"), vec![0]);
    let mut big_brace: GlobSet = GlobSet::new();
    assert!(big_brace.add_str("early_exact").is_ok());
    for i in 0..70usize {
        let pat: String = format!("p{i:03}*");
        assert!(big_brace.add_str(&pat).is_ok());
    }
    assert!(big_brace.add_str("{early_*,*_exact}").is_ok());
    assert_eq!(big_brace.first_match("early_exact"), Some(0));
    assert_eq!(big_brace.matches("early_exact"), vec![0, 71]);
}

#[test]
fn test_glob_simd_anchor_jumps_and_throughput() {
    let deep_pat: GlobPattern =
        GlobPattern::compile("src/**/components/*button*primary*.tsx").unwrap();
    let long_match: &str =
        "src/packages/design-system/v2/modules/ui/components/icon_button_outline_primary_lg.tsx";
    let long_miss_slash: &str =
        "src/packages/design-system/v2/modules/ui/components/icon_button/outline_primary_lg.tsx";
    let long_miss_end: &str =
        "src/packages/design-system/v2/modules/ui/components/icon_badge_outline_secondary_lg.tsx";
    assert!(deep_pat.is_match(long_match));
    assert!(!deep_pat.is_match(long_miss_slash));
    assert!(!deep_pat.is_match(long_miss_end));
    let mid_pat: GlobPattern = GlobPattern::compile("**/modules/ui/**/*.tsx").unwrap();
    assert!(mid_pat.is_match(long_match));
    assert!(!mid_pat.is_match("src/packages/design-system/v2/other/path/file.tsx"));
    let multi_star: GlobPattern = GlobPattern::compile("*alpha*beta*gamma*").unwrap();
    assert!(
        multi_star
            .is_match("0123456789abcdef_alpha_0123456789abcdef_beta_0123456789abcdef_gamma_end")
    );
    assert!(
        !multi_star
            .is_match("0123456789abcdef_alpha_0123456789abcdef_beta_0123456789abcdef_delta_end")
    );
    assert!(!multi_star.is_match("0123456789abcdef_alpha_0123456789/beta_gamma_end"));
    let dstar_lit: GlobPattern = GlobPattern::compile("a**zzz*end").unwrap();
    assert!(dstar_lit.is_match("a/01234567890123456789/zzz_mid_end"));
    assert!(!dstar_lit.is_match("a/01234567890123456789/xxx_mid_end"));
    assert!(!dstar_lit.is_match("a/01234567890123456789/zzz/mid_end"));
    let utf8_anchor: GlobPattern = GlobPattern::compile("a**b*c").unwrap();
    assert!(utf8_anchor.is_match("a/αβγδεζηθικλμνξοπ/b_στφ_c"));
    let non_ascii_after_wild: GlobPattern = GlobPattern::compile("a**é*ê?").unwrap();
    assert!(!non_ascii_after_wild.is_match("a/0123456789abcdef/xyz"));
    let non_ascii_star_bt: GlobPattern = GlobPattern::compile("a*é*z").unwrap();
    assert!(!non_ascii_star_bt.is_match("a_0123456789abcdef_z"));
    let star_bt_retry: GlobPattern = GlobPattern::compile("a*button*z").unwrap();
    assert!(star_bt_retry.is_match("a_badge_0123456789abcdef_button_end_z"));
    assert!(!star_bt_retry.is_match("a_badge_0123456789abcdef_box_end_z"));
    assert!(!star_bt_retry.is_match("a_badge_0123456789abcdef/button_z"));
    let dstar_star_bt: GlobPattern = GlobPattern::compile("a**/x*button*z").unwrap();
    assert!(dstar_star_bt.is_match("a/x_bad/0123456789abcdef/x_box_button_z"));
    assert!(!dstar_star_bt.is_match("a/x_bad/0123456789abcdef/x_box_nope_z"));
    let contains_simd: GlobPattern = GlobPattern::compile("**abXYcd**").unwrap();
    assert!(contains_simd.is_match("0123456789_abZZcd_0123456789_abXYcd_tail"));
    assert!(!contains_simd.is_match("0123456789_abZZcd_0123456789_abWWcd_tail"));
    assert!(!contains_simd.is_match("short"));
    let dstar_any: GlobPattern = GlobPattern::compile("a**?z").unwrap();
    assert!(dstar_any.is_match("a/xx/yy_1z"));
    assert!(!dstar_any.is_match("a/xx/yy_1w"));
    let star_any: GlobPattern = GlobPattern::compile("a*?z").unwrap();
    assert!(star_any.is_match("a_xx_1z"));
    assert!(!star_any.is_match("a_xx_1w"));
    let iterations: usize = 300_000;
    let start: Instant = Instant::now();
    let mut hits: usize = 0;
    let mut i: usize = 0;
    while i < iterations {
        if deep_pat.is_match(black_box(long_match)) {
            hits += 1;
        }
        if deep_pat.is_match(black_box(long_miss_end)) {
            hits += 1;
        }
        if mid_pat.is_match(black_box(long_match)) {
            hits += 1;
        }
        i += 1;
    }
    let ns_per_op: f64 = start.elapsed().as_nanos() as f64 / (iterations * 3) as f64;
    assert_eq!(hits, iterations * 2);
    println!("[bench wildcard-glob] simd_path_glob={ns_per_op:.2}ns/op");
}

#[test]
fn test_first_byte_min_len_prefilter_and_multibyte_anchor_jumps() {
    let low_first: GlobPattern = GlobPattern::compile("0/abc/**/def_ghi/*/xyz.rs").unwrap();
    assert!(!low_first.is_match("short"));
    assert!(!low_first.is_match("9/abc/1/def_ghi/2/xyz.rs"));
    assert!(!low_first.is_match("0/abc/1/def_ghi/2/xyz.ts"));
    assert!(low_first.is_match("0/abc/x/def_ghi/seg/xyz.rs"));
    let star_multi: GlobPattern = GlobPattern::compile("a*needle_long*tail_end?").unwrap();
    assert!(star_multi.is_match("a_xxx_needle_long_yyy_tail_end1"));
    assert!(!star_multi.is_match("a_xxx/needle_long_yyy_tail_end1"));
    assert!(!star_multi.is_match("a_x/tail_end1"));
    let dstar_multi_bt: GlobPattern = GlobPattern::compile("p**mid_tok*end_tok?").unwrap();
    assert!(dstar_multi_bt.is_match("p/mid_tok/bad/mid_tok_ok_end_tok9"));
    assert!(!dstar_multi_bt.is_match("p/mid_tok/bad/end_tok9"));
    assert!(!dstar_multi_bt.is_match("p/short"));
    let dstar_short_tail: GlobPattern = GlobPattern::compile("p**abcdef*z").unwrap();
    assert!(!dstar_short_tail.is_match("p/abcde_z"));
    let multi_bt_seg: GlobPattern = GlobPattern::compile("p*xy_z*ok?").unwrap();
    assert!(multi_bt_seg.is_match("p_xy_z_bad_xy_z_ok1"));
    assert!(!multi_bt_seg.is_match("p_xy_z_bad/xy_z_ok1"));
    let star_single_lit: GlobPattern = GlobPattern::compile("a*b*c?").unwrap();
    assert!(star_single_lit.is_match("axxbxxbxxc1"));
    assert!(!star_single_lit.is_match("axx/bxxc1"));
    let dstar_single_lit: GlobPattern = GlobPattern::compile("a**b?c").unwrap();
    assert!(dstar_single_lit.is_match("a/b/x/b1c"));
    assert!(!dstar_single_lit.is_match("a/x/y/z"));
    let non_ascii_first: GlobPattern = GlobPattern::compile("α*/β").unwrap();
    assert!(non_ascii_first.is_match("α_1/β"));
    assert!(!non_ascii_first.is_match("a_1/β"));
    let star_non_ascii_anchor: GlobPattern = GlobPattern::compile("a*β*c").unwrap();
    assert!(star_non_ascii_anchor.is_match("a_1_β_2_c"));
    let long_lit_anchor: GlobPattern =
        GlobPattern::compile("a**012345678901234567890123456789012345*z").unwrap();
    assert!(long_lit_anchor.is_match("a/xx/012345678901234567890123456789012345_ok_z"));
    let non_ascii_cand: GlobPattern = GlobPattern::compile("a*z").unwrap();
    assert!(!non_ascii_cand.is_match("αz"));
    assert!(GlobPattern::compile("*").unwrap().is_match(""));
    assert!(GlobPattern::compile("**").unwrap().is_match(""));
    let long_single: GlobPattern = GlobPattern::compile("a*b?").unwrap();
    assert!(long_single.is_match("a_0123456789abcdef_x_0123456789abcdef_b1"));
    assert!(!long_single.is_match("a_0123456789abcdef_x_0123456789abcdef/b1"));
    assert!(!long_single.is_match("a_0123456789abcdef_x_0123456789abcdef_none"));
    let dstar_bt_short: GlobPattern = GlobPattern::compile("p*x**abcdefg?").unwrap();
    assert!(!dstar_bt_short.is_match("p_012345_x_ab"));
    for pat in [
        "{long_pre*a,a}",
        "{long_pre**a,a}",
        "{**long_mid**,a}",
        "{long_pre/**/a,a}",
        "{**/long_mid/**/a,a}",
        "{long_pre*m/n*a,a}",
        "{long_pre*mid?a,a}",
    ] {
        let compiled: GlobPattern = GlobPattern::compile(pat).unwrap();
        assert!(!compiled.is_match("aa"), "pattern {pat}");
        assert!(!compiled.is_match("long_pre_x"), "pattern {pat}");
    }
    assert!(
        !GlobPattern::compile("{foo**bar,f}")
            .unwrap()
            .is_match("fxxxxxxbar")
    );
    assert!(
        !GlobPattern::compile("{foo/**/*bar,f}")
            .unwrap()
            .is_match("fxx/xxbar")
    );
    assert!(
        !GlobPattern::compile("{foo/**/*bar,f}")
            .unwrap()
            .is_match("foobr")
    );
    assert!(
        !GlobPattern::compile("{foo*/bar*baz,f}")
            .unwrap()
            .is_match("fxx/barxxbaz")
    );
    assert!(
        !GlobPattern::compile("{abc?def,a}")
            .unwrap()
            .is_match("axxxdef")
    );
    let exact_16_star: GlobPattern = GlobPattern::compile("p*s").unwrap();
    assert!(exact_16_star.is_match("p0123456789abcdef_s"));
    assert!(exact_16_star.is_match("p0123456789abcde_s"));
    assert!(!exact_16_star.is_match("p0123456789abcdef/s"));
    let tail_hit_contains: GlobPattern = GlobPattern::compile("**xy**").unwrap();
    assert!(tail_hit_contains.is_match("0123456789abcdef0123xy"));
    assert!(!tail_hit_contains.is_match("0123456789abcdef0123zz"));
    assert!(!tail_hit_contains.is_match("0123456789abcdefz"));
    let flat_wild: GlobPattern = GlobPattern::compile_flat("a*b*c*d").unwrap();
    assert!(flat_wild.is_match("a/b/c/d"));
    let deep_split: GlobPattern =
        GlobPattern::compile("{src/**/components/*button*primary*.tsx,s}").unwrap();
    assert!(!deep_split.is_match("s_short"));
    assert!(!deep_split.is_match("sxx/components/button_primary.tsx"));
    assert!(!deep_split.is_match("src/components_button_primary.tsx"));
    assert!(!deep_split.is_match("src/components/x.tsx"));
    assert!(!deep_split.is_match("src/components/0123456789_button.tsx"));
    assert!(!deep_split.is_match("src/a/button_0123456789_primary.tsx"));
    assert!(!deep_split.is_match("src/other_long_dir/button_primary.tsx"));
    let deep_multi_split: GlobPattern =
        GlobPattern::compile("src/**/foo/**/components/*button*primary*.tsx").unwrap();
    assert!(deep_multi_split.is_match("src/a/foo/b/components/button-primary.tsx"));
    assert!(!deep_multi_split.is_match("src/a/bar/b/components/button-primary.tsx"));
    let non_end_slash: GlobPattern = GlobPattern::compile("a**b/c*d*e").unwrap();
    assert!(non_end_slash.is_match("a/x/b/c_d_e"));
    assert!(!non_end_slash.is_match("a/x/b/c_d/e"));
    let star_slash_mid: GlobPattern = GlobPattern::compile("a*bb/ccccc*d*e").unwrap();
    assert!(star_slash_mid.is_match("a_xx_bb/ccccc_d_e"));
    assert!(!star_slash_mid.is_match("a_no_slash_bb_ccccc_d_e"));
    assert!(!star_slash_mid.is_match("a/ccccc_d_e"));
    assert!(!star_slash_mid.is_match("a_xx_bb/ddddd_d_e"));
    assert!(!star_slash_mid.is_match("a_0123456789_bb/ce"));
    let dstar_short_wild: GlobPattern = GlobPattern::compile("p**alpha**0123456789*z").unwrap();
    assert!(!dstar_short_wild.is_match("p/0123456789_alpha/01234_z"));
    let dstar_dstar_wild: GlobPattern = GlobPattern::compile("p**alpha**beta*z").unwrap();
    assert!(dstar_dstar_wild.is_match("p/alpha/x/beta_z"));
    let long_tok_q: GlobPattern =
        GlobPattern::compile("a**012345678901234567890123456789012345*?").unwrap();
    assert!(long_tok_q.is_match("a/xx/012345678901234567890123456789012345_ok"));
    let non_ascii_tok_q: GlobPattern = GlobPattern::compile("a*β*c?").unwrap();
    assert!(non_ascii_tok_q.is_match("a_1_β_2_c9"));
    let star_slash_tok_q: GlobPattern = GlobPattern::compile("a*/b?").unwrap();
    assert!(star_slash_tok_q.is_match("a_123/b9"));
}

#[test]
fn test_glob_set_prefilter_and_multi_block_slash() {
    let mut set: GlobSet = GlobSet::compile([
        "*.rs",
        "*.ts",
        "*.js",
        "src/*.rs",
        "src/**/*.toml",
        "a*mid/b*.txt",
        "**/sub/**/leaf*.json",
        "p*alpha*beta*.yaml",
        "x*?",
        "*needle*",
        "a",
        "ab*",
        "*z",
    ])
    .unwrap();
    set.add_pattern(GlobPattern::compile_case_insensitive("Case/Path*.RS").unwrap());
    assert!(set.is_match("foo.rs"));
    assert!(set.is_match("src/lib.rs"));
    assert!(set.is_match("src/a/b/Cargo.toml"));
    assert!(set.is_match("a123mid/b456.txt"));
    assert!(set.is_match("long_path_without_any_slash_exceeding_sixteen_bytes.rs"));
    assert!(!set.is_match("long_path_without_any_slash_exceeding_sixteen_bytes.go"));
    assert!(set.is_match("long_prefix_with_16b_plus_segment/sub/nested/leaf_item.json"));
    assert!(set.is_match("p_123_alpha_456_beta_789.yaml"));
    assert!(set.is_match("x1"));
    assert!(set.is_match("a"));
    assert!(!set.is_match("q"));
    assert!(!set.is_match(""));
    assert!(set.is_match("case/path_test.rs"));
    assert_eq!(set.first_match("foo.ts"), Some(1));
    assert_eq!(set.first_match("missing_extension_long_string.bin"), None);
    assert_eq!(set.matches("src/lib.rs"), vec![3]);
    let mut big_set: GlobSet = GlobSet::new();
    for i in 0..70usize {
        big_set.add_str(&format!("dir_{i:02}/*.ext{i:02}")).unwrap();
    }
    big_set.add_str("**/mid/seg/**/*.rs").unwrap();
    big_set.add_str("**/mid/**/*.rs").unwrap();
    big_set.add_str("a/b*c*d").unwrap();
    big_set.add_str("a/b?[0-9]/c").unwrap();
    big_set.add_str("a?[0-9]/b?[0-9]").unwrap();
    big_set.add_str("dir_00/prefix*/*.txt").unwrap();
    big_set.add_str("dir_00/extra*/*.md").unwrap();
    assert!(big_set.is_match("dir_68/long_filename_here.ext68"));
    assert!(big_set.is_match("dir_00/prefix_long_tail_01234567/x.txt"));
    assert!(!big_set.is_match("dir_00_no_slash_long_filename_exceeding_16_bytes.txt"));
    assert!(!big_set.is_match("dir_00_no_slash"));
    assert!(big_set.is_match("0123456789abcdef/mid/seg/sub/file.rs"));
    assert!(big_set.is_match("a/b_1_c_2_d"));
    assert!(big_set.is_match("a/bx7/c"));
    assert!(big_set.is_match("ax1/by2"));
    assert_eq!(big_set.first_match("dir_68/file.ext68"), Some(68));
    assert_eq!(big_set.matches("dir_68/file.ext68"), vec![68]);
    let mut multi_blk_slash: GlobSet = GlobSet::new();
    for i in 0..68usize {
        multi_blk_slash.add_str(&format!("p{i:02}/x*")).unwrap();
    }
    multi_blk_slash.add_str("common_prefix_*/tail").unwrap();
    multi_blk_slash.add_str("p00/extra*/tail").unwrap();
    assert!(!multi_blk_slash.is_match("p00_no_slash_at_all_1234567890"));
    assert!(multi_blk_slash.is_match("common_prefix_1234567890/tail"));
    assert!(multi_blk_slash.is_match("p00/extra_1234567890/tail"));
    assert!(multi_blk_slash.is_match("p00/x1"));
    assert!(!multi_blk_slash.is_match("p00_short"));
    assert!(!multi_blk_slash.is_match("p00_aaaaaaaaaaaaaaaaaaaaaaaaaaaa"));
    assert!(!multi_blk_slash.is_match("p00_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"));
    assert!(!multi_blk_slash.is_match("p00_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"));
    assert!(!multi_blk_slash.is_match("p00_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"));
    assert!(!multi_blk_slash.is_match("p00_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/bbbbbbbbbbbbbbbb"));
    assert!(!multi_blk_slash.is_match("p00_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/x"));
    let long_no_slash: GlobPattern = GlobPattern::compile("*.rs").unwrap();
    assert!(long_no_slash.is_match("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.rs"));
    assert!(!long_no_slash.is_match("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/bbbbbbbbbbbbbbbb.rs"));
    assert!(!long_no_slash.is_match("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/x.rs"));
}

#[test]
fn test_glob_set_matches_batch_into_parity_and_benchmark() {
    let mut wild_only: GlobSet =
        GlobSet::compile(["*.rs", "*.toml", "src/**/*.ts", "docs/*.md", "a?"]).unwrap();
    wild_only.add_pattern(GlobPattern::compile_case_insensitive("Case/*.LOG").unwrap());
    let mut wild_star: GlobSet = GlobSet::compile(["*", "a?"]).unwrap();
    wild_star.add_pattern(GlobPattern::compile_case_insensitive("Case/*.LOG").unwrap());
    let exact_only: GlobSet = GlobSet::compile(["exact.txt", "other.md"]).unwrap();
    let cands: Vec<&str> = vec![
        "zzz.bin",
        "yyy.bin",
        "xxx.bin",
        "www.bin",
        "src/lib.rs",
        "Cargo.toml",
        "src/a/b/app.ts",
        "docs/readme.md",
        "ab",
        "",
        "case/server.log",
        "src_no_slash.ts",
        "nope",
        "src/main.rs",
        "k",
        "docs/nested/no.md",
        "tail.rs",
    ];
    let mut out: Vec<bool> = vec![true; 3];
    wild_only.matches_batch_into(&[] as &[&str], &mut out);
    assert!(out.is_empty());
    for &n in &[1usize, 3, 4, 8, 9, cands.len()] {
        wild_only.matches_batch_into(&cands[..n], &mut out);
        assert_eq!(out.len(), n);
        for (idx, &c) in cands[..n].iter().enumerate() {
            assert_eq!(
                out[idx],
                wild_only.is_match(c),
                "wild_only mismatch at {idx}: {c}"
            );
        }
        wild_star.matches_batch_into(&cands[..n], &mut out);
        assert_eq!(out.len(), n);
        for (idx, &c) in cands[..n].iter().enumerate() {
            assert_eq!(
                out[idx],
                wild_star.is_match(c),
                "wild_star mismatch at {idx}: {c}"
            );
        }
    }
    exact_only.matches_batch_into(
        &["exact.txt", "miss.txt", "other.md", "x", "exact.txt"],
        &mut out,
    );
    assert_eq!(out, vec![true, false, true, false, true]);
    let mut no_exact_extra: GlobSet = GlobSet::new();
    for i in 0..68usize {
        no_exact_extra.add_str(&format!("d{i:02}/*.log")).unwrap();
    }
    no_exact_extra.matches_batch_into(&["d67/a.log", "miss.bin"], &mut out);
    assert_eq!(out, vec![true, false]);
    let empty_glob_set: GlobSet = GlobSet::new();
    empty_glob_set.matches_batch_into(&["a", "b"], &mut out);
    assert_eq!(out, vec![false, false]);
    wild_only.matches_batch_into(&["lib.rs", "zzz.bin", "yyy.bin", "xxx.bin"], &mut out);
    assert_eq!(out, vec![true, false, false, false]);
    let mut mixed_set: GlobSet = GlobSet::compile(["exact.txt", "*.rs", "src/**/*.json"]).unwrap();
    for i in 0..68usize {
        mixed_set.add_str(&format!("b{i:02}/*.dat")).unwrap();
    }
    let mixed_cands: Vec<&str> = vec![
        "exact.txt",
        "b67/item.dat",
        "miss.bin",
        "src/a/c.json",
        "a.rs",
        "b00/x.dat",
        "other",
        "nope",
        "b12/z.dat",
    ];
    for &n in &[0usize, 1, 4, 8, mixed_cands.len()] {
        mixed_set.matches_batch_into(&mixed_cands[..n], &mut out);
        assert_eq!(out.len(), n);
        for (idx, &c) in mixed_cands[..n].iter().enumerate() {
            assert_eq!(
                out[idx],
                mixed_set.is_match(c),
                "mixed mismatch at {idx}: {c}"
            );
        }
    }
    let bench_cands: Vec<String> = (0..1024usize)
        .map(|i: usize| {
            if i.is_multiple_of(8) {
                format!("src/module_{i}/component_{i}.ts")
            } else {
                format!("assets/blob_{i}/payload_{i}.bin")
            }
        })
        .collect();
    let bench_refs: Vec<&str> = bench_cands.iter().map(|s: &String| s.as_str()).collect();
    let mut bench_out: Vec<bool> = Vec::with_capacity(bench_refs.len());
    let start_b: Instant = Instant::now();
    let mut hits: usize = 0;
    for _ in 0..256usize {
        wild_only.matches_batch_into(black_box(&bench_refs), &mut bench_out);
        if bench_out[0] {
            hits += 1;
        }
    }
    let batch_ns: f64 = start_b.elapsed().as_nanos() as f64 / (256 * bench_refs.len()) as f64;
    let start_s: Instant = Instant::now();
    for _ in 0..256usize {
        for &c in black_box(&bench_refs) {
            if wild_only.is_match(c) {
                hits += 1;
            }
        }
    }
    let single_ns: f64 = start_s.elapsed().as_nanos() as f64 / (256 * bench_refs.len()) as f64;
    black_box(hits);
    println!(
        "[bench wildcard-glob] globset_single={single_ns:.2}ns/op globset_batch={batch_ns:.2}ns/op"
    );
}

#[test]
fn test_glob_set_teddy_contains_prefilter_and_mixed_batch_lanes() {
    let teddy_set: GlobSet = GlobSet::compile([
        "**/target/**",
        "**/node_modules/**",
        "**//**",
        "**/a/**",
        "**/p01/**",
        "**/p02/**",
        "**/p03/**",
        "**/p04/**",
        "**/p05/**",
        "**/p06/**",
        "exact_a.txt",
        "exact_b.txt",
        "exact_c.txt",
        "exact_d.txt",
    ])
    .unwrap();
    assert!(!teddy_set.is_match(""));
    assert!(!teddy_set.is_match("x"));
    assert!(!teddy_set.is_match("short_miss"));
    assert!(teddy_set.is_match("a/target/b"));
    assert!(teddy_set.is_match("0123456789abcdef/target/x"));
    assert!(teddy_set.is_match("0123456789abcdef_exact_17_len_tail/node_modules/pkg"));
    assert!(teddy_set.is_match("0123456789abcdef/p06/z"));
    assert!(teddy_set.is_match("foo//bar"));
    assert!(teddy_set.is_match("foo/a/bar"));
    assert!(!teddy_set.is_match("0123456789abcdef_no_match_here_0123456789"));
    assert!(!teddy_set.is_match("0123456789abcdef0"));
    assert_eq!(teddy_set.first_match("0123456789abcdef/p05/z"), Some(8));
    assert_eq!(teddy_set.first_match("x"), None);
    assert_eq!(teddy_set.matches("a/target/b"), vec![0]);
    let mut out: Vec<bool> = Vec::new();
    let batch: [&str; 11] = [
        "exact_a.txt",
        "miss_lane_1",
        "exact_b.txt",
        "miss_lane_3",
        "miss_lane_4",
        "exact_c.txt",
        "miss_lane_6",
        "exact_d.txt",
        "0123456789abcdef/target/file",
        "exact_a.txt",
        "miss_tail",
    ];
    teddy_set.matches_batch_into(&batch, &mut out);
    assert_eq!(
        out,
        vec![
            true, false, true, false, false, true, false, true, true, true, false
        ]
    );
    let slash_pair_set: GlobSet = GlobSet::compile(["**/x/y/**", "**///z**"]).unwrap();
    assert!(slash_pair_set.is_match("prefix_0123456789/x/y/tail"));
    assert!(slash_pair_set.is_match("prefix///z_tail"));
    assert!(!slash_pair_set.is_match("prefix_0123456789_no_match"));
    let small_exact_plus_wild: GlobSet =
        GlobSet::compile(["k1", "k2", "*.rs", "**/target/**"]).unwrap();
    small_exact_plus_wild.matches_batch_into(
        &[
            "k1",
            "k2",
            "a.rs",
            "miss",
            "x",
            "k1",
            "src/target/b",
            "k2",
            "miss2",
            "k1",
        ],
        &mut out,
    );
    assert_eq!(
        out,
        vec![
            true, true, true, false, false, true, true, true, false, true
        ]
    );
    let exact_with_extra: GlobSet = {
        let mut s: GlobSet = GlobSet::compile(["exact_hit"]).unwrap();
        for i in 0..66usize {
            s.add_str(&format!("m{i:02}/*.txt")).unwrap();
        }
        s
    };
    exact_with_extra.matches_batch_into(
        &["exact_hit", "m65/a.txt", "miss", "m00/b.txt", "exact_hit"],
        &mut out,
    );
    assert_eq!(out, vec![true, true, false, true, true]);
    let edge_teddy: GlobSet =
        GlobSet::compile(["k", "exact_hit", "**x**", "**//ab/**", "*.rs"]).unwrap();
    assert!(edge_teddy.is_match("foo//ab/bar"));
    assert!(edge_teddy.is_match("abcxdef"));
    edge_teddy.matches_batch_into(
        &[
            "very_long_candidate_lane_0_above_limit_len",
            "very_long_candidate_lane_1_above_limit_len",
            "very_long_candidate_lane_2_above_limit_len",
            "very_long_candidate_lane_3_above_limit_len",
            "very_long_candidate_tail_above_limit_len",
        ],
        &mut out,
    );
    assert_eq!(out, vec![false, false, false, false, false]);
    let min_ex_set: GlobSet = GlobSet::compile(["exact_hit", "*.rs"]).unwrap();
    min_ex_set.matches_batch_into(&["a", "b", "c", "d", "e"], &mut out);
    assert_eq!(out, vec![false, false, false, false, false]);
    min_ex_set.matches_batch_into(&["a", "b", "c", "d", "exact_bad"], &mut out);
    assert_eq!(out, vec![false, false, false, false, false]);
}

#[test]
fn test_glob_set_large_256_patterns_benchmark() {
    let mut big: GlobSet = GlobSet::new();
    let mut i: usize = 0;
    while i < 200 {
        let pat: String = format!("svc_{i:03}/api/v1/*.json");
        big.add_str(&pat).unwrap();
        i += 1;
    }
    let mut j: usize = 0;
    while j < 56 {
        let pat: String = format!("**/mod_{j:02}_tok/**");
        big.add_str(&pat).unwrap();
        j += 1;
    }
    let cands: Vec<String> = (0..512usize)
        .map(|k: usize| {
            if k.is_multiple_of(16) {
                let idx: usize = (k * 7) % 200;
                format!("svc_{idx:03}/api/v1/item_{k}.json")
            } else if k % 16 == 8 {
                let idx: usize = k % 56;
                format!("workspace/pkg/mod_{idx:02}_tok/file_{k}.rs")
            } else {
                format!("unmatched/dir_{k}/payload_data_item_{k}.bin")
            }
        })
        .collect();
    let refs: Vec<&str> = cands.iter().map(|s: &String| s.as_str()).collect();
    let mut out: Vec<bool> = Vec::with_capacity(refs.len());
    let rounds: usize = 128;
    let t0: Instant = Instant::now();
    let mut matched: usize = 0;
    let mut r: usize = 0;
    while r < rounds {
        big.matches_batch_into(black_box(&refs), &mut out);
        for &m in &out {
            if m {
                matched += 1;
            }
        }
        r += 1;
    }
    let batch_ns: f64 = t0.elapsed().as_nanos() as f64 / (rounds * refs.len()) as f64;
    let t1: Instant = Instant::now();
    let mut single_matched: usize = 0;
    let mut s_r: usize = 0;
    while s_r < rounds {
        for &c in black_box(&refs) {
            if big.is_match(c) {
                single_matched += 1;
            }
        }
        s_r += 1;
    }
    let single_ns: f64 = t1.elapsed().as_nanos() as f64 / (rounds * refs.len()) as f64;
    assert_eq!(matched, single_matched);
    println!(
        "[bench wildcard-glob] large256_single={single_ns:.2}ns/op large256_batch={batch_ns:.2}ns/op"
    );
}

#[test]
fn test_glob_set_teddy_16_bucket_overflow_and_extra_summaries() {
    let mut set: GlobSet = GlobSet::new();
    set.add_str("exact_anchor.txt").unwrap();
    set.add_str("**/a/xyz/**").unwrap();
    set.add_str("**/a/b/c/**").unwrap();
    set.add_str("**xxab/c**").unwrap();
    let mut i: usize = 0;
    while i < 65 {
        let pat: String = format!("**/tok_{i:02}_end/**");
        set.add_str(&pat).unwrap();
        i += 1;
    }
    set.add_str("p_*").unwrap();
    set.add_str("?").unwrap();
    assert!(!set.is_match(""));
    assert!(set.is_match("x"));
    assert!(!set.is_match("ab"));
    assert!(set.is_match("exact_anchor.txt"));
    assert!(set.is_match("dir/a/xyz/tail"));
    assert!(set.is_match("dir/a/b/c/tail"));
    assert!(set.is_match("dir/tok_00_end/f"));
    assert!(set.is_match("dir/tok_64_end/f"));
    assert!(set.is_match("0123456789abcdef/tok_64_end/0123456789abcdef"));
    assert!(!set.is_match("0123456789abcdef_unmatched_0123456789abcdef"));
    assert_eq!(set.first_match(""), None);
    assert_eq!(set.first_match("x"), Some(70));
    assert_eq!(set.first_match("ab"), None);
    assert_eq!(set.first_match("exact_anchor.txt"), Some(0));
    assert_eq!(set.first_match("dir/tok_64_end/f"), Some(68));
    assert_eq!(
        set.first_match("0123456789abcdef_unmatched_0123456789abcdef"),
        None
    );
    assert!(set.matches("").is_empty());
    assert_eq!(set.matches("x"), vec![70]);
    assert!(set.matches("ab").is_empty());
    assert_eq!(set.matches("exact_anchor.txt"), vec![0]);
    assert_eq!(set.matches("dir/tok_64_end/f"), vec![68]);
    assert_eq!(set.matches("dir/tok_00_end/tok_64_end/f"), vec![4, 68]);
    let mut small_teddy_overflow: GlobSet = GlobSet::new();
    let mut j: usize = 0;
    while j < 64 {
        small_teddy_overflow
            .add_str(&format!("pfx_{j:02}/*.rs"))
            .unwrap();
        j += 1;
    }
    small_teddy_overflow.add_str("**/late_needle/**").unwrap();
    small_teddy_overflow.add_str("**").unwrap();
    assert!(small_teddy_overflow.is_match(""));
    assert!(small_teddy_overflow.is_match("a"));
    assert!(small_teddy_overflow.is_match("x/late_needle/y"));
    assert_eq!(small_teddy_overflow.first_match(""), Some(65));
    assert_eq!(small_teddy_overflow.first_match("a"), Some(65));
    assert_eq!(
        small_teddy_overflow.first_match("x/late_needle/y"),
        Some(64)
    );
    assert_eq!(small_teddy_overflow.matches(""), vec![65]);
    assert_eq!(small_teddy_overflow.matches("a"), vec![65]);
    assert_eq!(
        small_teddy_overflow.matches("x/late_needle/y"),
        vec![64, 65]
    );
    let mut batch_out: Vec<bool> = Vec::new();
    let cands: [&str; 9] = [
        "",
        "x",
        "ab",
        "exact_anchor.txt",
        "0123456789abcdef/tok_64_end/0123456789abcdef",
        "0123456789abcdef_unmatched_0123456789abcdef",
        "dir/tok_00_end/f",
        "p_tail",
        "miss_tail",
    ];
    set.matches_batch_into(&cands, &mut batch_out);
    assert_eq!(
        batch_out,
        vec![false, true, false, true, true, false, true, true, false]
    );
}

#[test]
fn test_glob_set_dir_prefix_table_chaining_lengths_and_first_matches() {
    let mut fixed_len: GlobSet = GlobSet::new();
    fixed_len.add_str("ab/*.rs").unwrap();
    fixed_len.add_str("ab/*.toml").unwrap();
    fixed_len.add_str("cd/*.md").unwrap();
    assert!(!fixed_len.is_match("a"));
    assert!(!fixed_len.is_match("zz/file.rs"));
    assert!(!fixed_len.is_match("ab_no_slash.rs"));
    assert!(!fixed_len.is_match("ae/file.rs"));
    assert!(fixed_len.is_match("ab/lib.rs"));
    assert!(fixed_len.is_match("ab/Cargo.toml"));
    assert!(fixed_len.is_match("cd/readme.md"));
    assert_eq!(fixed_len.first_match("ab/Cargo.toml"), Some(1));
    assert_eq!(fixed_len.first_match("ab/miss.txt"), None);
    assert_eq!(fixed_len.matches("ab/lib.rs"), vec![0]);
    let mut var_len: GlobSet = GlobSet::new();
    var_len.add_str("exact/hit.rs").unwrap();
    var_len.add_str("longprefix/*.rs").unwrap();
    var_len.add_str("longprefix/*.txt").unwrap();
    var_len.add_str("mid1/*.rs").unwrap();
    var_len.add_str("exact/*.rs").unwrap();
    var_len.add_str("s/*.rs").unwrap();
    var_len.add_str("a/*.log").unwrap();
    let mut k: usize = 0;
    while k < 30 {
        var_len.add_str(&format!("seg_{k:02}/*.dat")).unwrap();
        k += 1;
    }
    var_len.add_str("**/*.rs").unwrap();
    var_len.add_str("**/t16_01/**").unwrap();
    var_len.add_str("**/t16_02/**").unwrap();
    var_len.add_str("**/t16_03/**").unwrap();
    var_len.add_str("**/t16_04/**").unwrap();
    var_len.add_str("**/t16_05/**").unwrap();
    var_len.add_str("**/t16_06/**").unwrap();
    var_len.add_str("**/t16_07/**").unwrap();
    var_len.add_str("**/t16_08/**").unwrap();
    var_len.add_str("**/t16_09/**").unwrap();
    var_len.add_str("**/t16_10/**").unwrap();
    assert!(!var_len.is_match("l/short.txt"));
    assert!(!var_len.is_match("longprefix_noslash"));
    assert!(!var_len.is_match("longprefix/nope.bin"));
    assert!(var_len.is_match("exact/hit.rs"));
    assert_eq!(var_len.first_match("exact/hit.rs"), Some(0));
    assert_eq!(var_len.matches("exact/hit.rs"), vec![0, 4, 37]);
    assert_eq!(var_len.first_match("longprefix/a.rs"), Some(1));
    assert_eq!(var_len.matches("longprefix/a.rs"), vec![1, 37]);
    assert_eq!(var_len.first_match("longprefix/a.txt"), Some(2));
    assert_eq!(var_len.first_match("s/x.rs"), Some(5));
    assert_eq!(var_len.first_match("a/x.log"), Some(6));
    assert_eq!(var_len.first_match("seg_29/f.dat"), Some(36));
    assert!(var_len.is_match("x/t16_10/y"));
    assert!(var_len.is_match("0123456789abcdef/t16_10/0123456789abcdef"));
    assert!(!var_len.is_match("0123456789abcdef_no_match_0123456789abcdef"));
    assert!(!var_len.is_match("tiny"));
    let mut out: Vec<bool> = Vec::new();
    let batch: [&str; 6] = [
        "exact/hit.rs",
        "longprefix/a.txt",
        "s/x.rs",
        "seg_12/item.dat",
        "0123456789abcdef/t16_09/tail",
        "unmatched/none.bin",
    ];
    var_len.matches_batch_into(&batch, &mut out);
    assert_eq!(out, vec![true, true, true, true, true, false]);
    let mut only_min_4: GlobSet = GlobSet::new();
    only_min_4.add_str("abcd/*.rs").unwrap();
    only_min_4.add_str("abcdefgh/*.rs").unwrap();
    assert!(!only_min_4.is_match("a/short.rs"));
    assert!(only_min_4.is_match("abcd/ok.rs"));
    assert!(only_min_4.is_match("abcdefgh/ok.rs"));
    let mut brace_dir: GlobSet = GlobSet::new();
    brace_dir.add_str("dup/{*.rs,a*.rs}").unwrap();
    brace_dir.add_pattern(GlobPattern::compile_case_insensitive("A/B*C*D").unwrap());
    brace_dir.add_pattern(GlobPattern::compile_case_insensitive("A/B?[0-9]/C").unwrap());
    assert_eq!(brace_dir.matches("dup/abc.rs"), vec![0]);
    assert!(brace_dir.is_match("a/b1c2d"));
    assert!(brace_dir.is_match("a/bx7/c"));
    let small_t8: GlobSet = GlobSet::compile(["**/needle/**"]).unwrap();
    assert!(small_t8.is_match("1234/needle/567890"));
    assert!(!small_t8.is_match("0123456789abcdef01"));
}

#[test]
fn test_glob_set_dir2_and_hoisted_teddy_coverage() {
    let mut set: GlobSet = GlobSet::new();
    set.add_str("ab/cd/exact.rs").unwrap();
    set.add_str("ab/cd/*.rs").unwrap();
    set.add_str("ab/cd/*.toml").unwrap();
    set.add_str("abcdef/ghijkl/*.rs").unwrap();
    set.add_str("ab/*.rs").unwrap();
    set.add_str("a//b/*.rs").unwrap();
    assert_eq!(set.first_match("ab/cd/exact.rs"), Some(0));
    assert_eq!(set.first_match("ab/cd/lib.rs"), Some(1));
    assert_eq!(set.first_match("ab/cd/Cargo.toml"), Some(2));
    assert_eq!(set.first_match("ab/cd/miss.txt"), None);
    assert_eq!(set.first_match("ab/top.rs"), Some(4));
    assert_eq!(set.first_match("a//b/item.rs"), Some(5));
    assert_eq!(set.matches("ab/cd/exact.rs"), vec![0, 1]);
    assert_eq!(set.matches("ab/cd/lib.rs"), vec![1]);
    assert!(set.matches("no_match_at_all").is_empty());
    assert!(!set.is_match("ab/noslash"));
    assert!(!set.is_match("ab//empty_seg.rs"));
    assert!(!set.is_match("a/b/too_short.rs"));
    assert!(!set.is_match("abcdefghijklm/no_second_slash"));
    let mut overlap_dir: GlobSet = GlobSet::new();
    overlap_dir.add_str("ab/cd/*.rs").unwrap();
    overlap_dir.add_str("ab/**").unwrap();
    assert_eq!(overlap_dir.matches("ab/cd/lib.rs"), vec![0, 1]);
    let mut brace_dir2: GlobSet = GlobSet::new();
    brace_dir2.add_str("ab/cd/{*.rs,a*.rs}").unwrap();
    assert_eq!(brace_dir2.matches("ab/cd/abc.rs"), vec![0]);
    let mut t8_only: GlobSet = GlobSet::new();
    t8_only.add_str("ab/cd/*.rs").unwrap();
    t8_only.add_str("ab/*.toml").unwrap();
    t8_only.add_str("exact.txt").unwrap();
    t8_only.add_str("**/xyz/**").unwrap();
    t8_only.add_str("**/foo/bar/**").unwrap();
    let mut batch_out: Vec<bool> = Vec::new();
    let t8_cands: [&str; 9] = [
        "ab",
        "exact.txt",
        "ab/cd/a.rs",
        "ab/c.toml",
        "0123456789abcd/xyz/012345678901",
        "0123456789abc/xyz/0123456789012",
        "0123456789abcdef_foo_0123456789",
        "0123456789abcdef/foo/bar/012345",
        "0123456789abcdef_no_hit_0123456",
    ];
    t8_only.matches_batch_into(&t8_cands, &mut batch_out);
    assert_eq!(
        batch_out,
        vec![false, true, true, true, true, true, false, true, false]
    );
    let mut t16_fp: GlobSet = GlobSet::new();
    t16_fp.add_str("**/AAA/**").unwrap();
    t16_fp.add_str("**/B1B/**").unwrap();
    t16_fp.add_str("**/B2B/**").unwrap();
    t16_fp.add_str("**/B3B/**").unwrap();
    t16_fp.add_str("**/B4B/**").unwrap();
    t16_fp.add_str("**/B5B/**").unwrap();
    t16_fp.add_str("**/B6B/**").unwrap();
    t16_fp.add_str("**/B7B/**").unwrap();
    t16_fp.add_str("**/CCZ/**").unwrap();
    let fp_cands: [&str; 3] = [
        "0123456789abcdefAAZ0123456789ab",
        "0123456789abcdef/AAA/0123456789",
        "0123456789abcdef/CCZ/0123456789",
    ];
    t16_fp.matches_batch_into(&fp_cands, &mut batch_out);
    assert_eq!(batch_out, vec![false, true, true]);
    let mut mixed: GlobSet = GlobSet::new();
    mixed.add_str("*.rs").unwrap();
    mixed.add_str("?").unwrap();
    mixed.add_str("**/needle/**").unwrap();
    let mixed_cands: [&str; 6] = [
        "",
        "a",
        "foo.rs",
        "bar.txt",
        "0123456789abcdef/needle/tail",
        "0123456789abcdef_needle_miss",
    ];
    mixed.matches_batch_into(&mixed_cands, &mut batch_out);
    assert_eq!(batch_out, vec![false, true, true, false, true, false]);
    let mut dir2_no_teddy: GlobSet = GlobSet::new();
    dir2_no_teddy.add_str("exact.bin").unwrap();
    dir2_no_teddy.add_str("p1/p2/*.rs").unwrap();
    dir2_no_teddy.add_str("*.txt").unwrap();
    let no_teddy_cands: [&str; 21] = [
        "a",
        "a",
        "a",
        "a",
        "very_long_miss_0.bin",
        "very_long_miss_1.bin",
        "very_long_miss_2.bin",
        "very_long_miss_3.bin",
        "miss_len9",
        "miss_len9",
        "miss_len9",
        "miss_len9",
        "exact.bin",
        "p1/p2/a.rs",
        "x.txt",
        "exact.bin",
        "p1/p2/a.rs",
        "exact.bin",
        "exact.bin",
        "p1/p2/b.rs",
        "p1/p2/d.rs",
    ];
    dir2_no_teddy.matches_batch_into(&no_teddy_cands, &mut batch_out);
    assert_eq!(
        batch_out,
        vec![
            false, false, false, false, false, false, false, false, false, false, false, false,
            true, true, true, true, true, true, true, true, true
        ]
    );
    let mut no_slash_teddy: GlobSet = GlobSet::new();
    no_slash_teddy.add_str("**plain_tok**").unwrap();
    no_slash_teddy.matches_batch_into(
        &[
            "0123456789abcdef_plain_tok_0123",
            "0123456789abcdef_other_01234567",
        ],
        &mut batch_out,
    );
    assert_eq!(batch_out, vec![true, false]);
}

#[test]
fn test_glob_pattern_match_batch_into_and_benchmark() {
    let p_single: GlobPattern = GlobPattern::compile("**/src/*.rs").unwrap();
    let mut out: Vec<bool> = vec![true];
    p_single.match_batch_into::<&str>(&[], &mut out);
    assert!(out.is_empty());
    let cands: [&str; 6] = [
        "a/src/lib.rs",
        "src/main.rs",
        "a/src/sub/lib.rs",
        "a/src/lib.toml",
        "short",
        "x/src/mod.rs",
    ];
    p_single.match_batch_into(&cands, &mut out);
    let expected: Vec<bool> = cands.iter().map(|s: &&str| p_single.is_match(s)).collect();
    assert_eq!(out, expected);
    let p_multi: GlobPattern = GlobPattern::compile("*.{rs,toml}").unwrap();
    let multi_cands: [&str; 5] = ["lib.rs", "Cargo.toml", "a/lib.rs", "x.md", ""];
    p_multi.match_batch_into(&multi_cands, &mut out);
    let expected_multi: Vec<bool> = multi_cands
        .iter()
        .map(|s: &&str| p_multi.is_match(s))
        .collect();
    assert_eq!(out, expected_multi);
    let p_ci: GlobPattern = GlobPattern::compile_case_insensitive("src/*.RS").unwrap();
    let long_ci: String = format!("SRC/{}.rs", "A".repeat(260));
    let ci_cands: Vec<&str> = vec!["", "s", "SRC/Lib.Rs", "src/a.txt", "a/b/c.rs", &long_ci];
    p_ci.match_batch_into(&ci_cands, &mut out);
    let expected_ci: Vec<bool> = ci_cands.iter().map(|s: &&str| p_ci.is_match(s)).collect();
    assert_eq!(out, expected_ci);
    let p_star: GlobPattern = GlobPattern::compile("*").unwrap();
    p_star.match_batch_into(&["", "abc", "é"], &mut out);
    assert_eq!(out, vec![true, true, true]);
    let p_non_ascii: GlobPattern = GlobPattern::compile("é*").unwrap();
    p_non_ascii.match_batch_into(&["é1", "éé", "a1", ""], &mut out);
    assert_eq!(out, vec![true, true, false, false]);
    let p_hi_ascii: GlobPattern = GlobPattern::compile("z*z").unwrap();
    p_hi_ascii.match_batch_into(&["z123z", "a123z", "z123a", "z1230", "0123z"], &mut out);
    assert_eq!(out, vec![true, false, false, false, false]);
    let bench_cands: Vec<String> = (0..128usize)
        .map(|i: usize| {
            if (i & 1) == 0 {
                format!("crates/mod_{i:03}/src/impl.rs")
            } else {
                format!("crates/mod_{i:03}/tests/unit.txt")
            }
        })
        .collect();
    let mut b_out: Vec<bool> = Vec::with_capacity(128);
    let iters: usize = 5_000;
    let t0: Instant = Instant::now();
    let mut hits: usize = 0;
    let mut k: usize = 0;
    while k < iters {
        b_out.clear();
        for c in black_box(&bench_cands) {
            b_out.push(p_single.is_match(c));
        }
        hits += usize::from(b_out[0]);
        k += 1;
    }
    let single_ns: f64 = t0.elapsed().as_nanos() as f64 / (iters * 128) as f64;
    let t1: Instant = Instant::now();
    let mut m: usize = 0;
    while m < iters {
        p_single.match_batch_into(black_box(&bench_cands), &mut b_out);
        hits += usize::from(b_out[0]);
        m += 1;
    }
    let batch_ns: f64 = t1.elapsed().as_nanos() as f64 / (iters * 128) as f64;
    assert!(hits > 0);
    println!(
        "[bench wildcard-glob] pattern_single={single_ns:.2}ns/item pattern_batch={batch_ns:.2}ns/item"
    );
}

#[test]
fn test_glob_set_matches_any_batch_into_teddy_and_anchor_paths() {
    let mut set: GlobSet = GlobSet::new();
    for pat in [
        "*.rs",
        "*.toml",
        "**foo**",
        "a?z",
        "exact.lock",
        "src/**/*.json",
        "assets/*.svg",
    ] {
        set.add_pattern(GlobPattern::compile(pat).unwrap());
    }
    let cands: [&str; 17] = [
        "wrong_len0",
        "wrong_len1",
        "tmp/c.bin",
        "none.md",
        "exact.lock",
        "assets/logo.svg",
        "src/sub/data.json",
        "a1z",
        "src/sub/data.json",
        "exact.lock",
        "x_foo_y",
        "a_nomatch_z",
        "s",
        "s",
        "s",
        "s",
        "tail.rs",
    ];
    let mut out: Vec<bool> = Vec::new();
    set.matches_any_batch_into(&cands, &mut out);
    let expected: Vec<bool> = cands.iter().map(|s: &&str| set.is_match(s)).collect();
    assert_eq!(out, expected);
    let mut tail_set: GlobSet = GlobSet::new();
    tail_set.add_pattern(GlobPattern::compile("**foo**").unwrap());
    tail_set.add_pattern(GlobPattern::compile("a*").unwrap());
    tail_set.add_pattern(GlobPattern::compile("assets/*.svg").unwrap());
    let tail_cands: [&str; 3] = ["assets/a.svg", "z", "a"];
    tail_set.matches_any_batch_into(&tail_cands, &mut out);
    let expected_tail: Vec<bool> = tail_cands
        .iter()
        .map(|s: &&str| tail_set.is_match(s))
        .collect();
    assert_eq!(out, expected_tail);
}

#[test]
fn test_glob_wave11_dir_slot_masks_bytes_eq_and_dir_only_batch() {
    let p_pre: GlobPattern =
        GlobPattern::compile("prefix_0123456789abcdef_0123456789abcdef*").unwrap();
    assert!(!p_pre.is_match("short"));
    assert!(p_pre.is_match("prefix_0123456789abcdef_0123456789abcdef_ok"));
    assert!(!p_pre.is_match("prefix_0123456789abcdef_0123456789abcdeX_bad"));
    assert!(!p_pre.is_match("Xrefix_0123456789abcdef_0123456789abcdef_bad"));
    assert!(!p_pre.is_match("pXefix_0123456789abcdef_0123456789abcdef_bad"));
    let p_suf: GlobPattern = GlobPattern::compile("*_suffix_0123456789abcdef").unwrap();
    assert!(!p_suf.is_match("hi"));
    assert!(p_suf.is_match("abc_suffix_0123456789abcdef"));
    assert!(!p_suf.is_match("abc_suffix_0123456789abcdeX"));
    let dir_slot_set: GlobSet = GlobSet::compile([
        "exact.txt",
        "a/b/*.rs",
        "longdir/sub/*.rs",
        "src/*.rs",
        "assets/*.json",
    ])
    .unwrap();
    assert!(!dir_slot_set.is_match("longdir0123/x.rs"));
    assert!(!dir_slot_set.is_match("sr/foo.rs"));
    let batch9: [&str; 9] = [
        "exact.txt",
        "x",
        "way_too_long_exact_candidate_name.bin",
        "a/b/main.rs",
        "longdir/",
        "a/foo.rs",
        "src/foo.json",
        "assets/data.json",
        "src/lib.rs",
    ];
    let mut out: Vec<bool> = Vec::new();
    dir_slot_set.matches_batch_into(&batch9, &mut out);
    let expected9: Vec<bool> = batch9
        .iter()
        .map(|s: &&str| dir_slot_set.is_match(s))
        .collect();
    assert_eq!(out, expected9);
    assert_eq!(
        out,
        vec![true, false, false, true, false, false, false, true, true]
    );
    let dir1_only: GlobSet = GlobSet::compile(["src/*.rs", "assets/*.json"]).unwrap();
    dir1_only.matches_batch_into(&batch9, &mut out);
    assert_eq!(
        out,
        vec![false, false, false, false, false, false, false, true, true]
    );
    let exact_beats_dir: GlobSet = GlobSet::compile(["a/b/c.rs", "a/b/*.rs", "a/**/*.rs"]).unwrap();
    assert_eq!(exact_beats_dir.first_match("a/b/c.rs"), Some(0));
    let teddy_dir_tail: GlobSet = GlobSet::compile(["**/target/**", "src/*.rs"]).unwrap();
    let five: [&str; 5] = [
        "miss0.txt",
        "miss1.txt",
        "miss2.txt",
        "miss3.txt",
        "src/tail.rs",
    ];
    teddy_dir_tail.matches_batch_into(&five, &mut out);
    assert_eq!(out, vec![false, false, false, false, true]);
    let short_pre_suf: GlobSet =
        GlobSet::compile(["verylongprefix_01234*", "*verylongsuffix_01234"]).unwrap();
    assert!(!short_pre_suf.is_match("v4"));
    assert!(!short_pre_suf.is_match("ve34"));
    let fast_variants: GlobSet = GlobSet::compile([
        "p1/**",
        "p2/sub/deep/**",
        "s1/*",
        "s2/sub/deep/*",
        "d1/**.rs",
        "d2/**.verylongsuffix",
        "d2/x/y/**.rs",
        "d3/*.verylongsuffix",
        "d4/**/*.verylongsuffix",
        "d4/x/y/**/*.rs",
        "very_long_directory_prefix/*.rs",
        "short/*.rs",
        "multi/*.rs",
        "multi/*.ts",
        "a/b/*.rs",
        "a/b/**/*.ts",
    ])
    .unwrap();
    assert!(fast_variants.is_match("p1/x/y"));
    assert!(fast_variants.is_match("p2/sub/deep/x"));
    assert!(fast_variants.is_match("s1/file"));
    assert!(!fast_variants.is_match("s1/dir/file"));
    assert!(fast_variants.is_match("s2/sub/deep/file"));
    assert!(fast_variants.is_match("d1/foo.rs"));
    assert!(fast_variants.is_match("d1/x/y/foo.rs"));
    assert!(!fast_variants.is_match("d1/foo.ts"));
    assert!(fast_variants.is_match("d2/foo.verylongsuffix"));
    assert!(fast_variants.is_match("d3/foo.verylongsuffix"));
    assert!(fast_variants.is_match("d4/sub/foo.verylongsuffix"));
    assert!(fast_variants.is_match("very_long_directory_prefix/main.rs"));
    assert!(!fast_variants.is_match("very_long_directory_prefix/sub/main.rs"));
    assert!(!fast_variants.is_match("short/rs"));
    assert!(fast_variants.is_match("short/x.rs"));
    assert!(!fast_variants.is_match("multi/foo.verylongsuffix"));
    assert!(fast_variants.is_match("multi/foo.ts"));
    assert!(fast_variants.is_match("a/b/c.rs"));
    assert!(fast_variants.is_match("a/b/sub/c.ts"));
    let all_dir_miss: GlobSet = GlobSet::compile(["svc/*.rs"]).unwrap();
    let miss4: [&str; 4] = ["svc/a.txt", "svc/b.txt", "svc/c.txt", "svc/d.txt"];
    all_dir_miss.matches_batch_into(&miss4, &mut out);
    assert_eq!(out, vec![false, false, false, false]);
    let open_dir_set: GlobSet = GlobSet::compile(["a/**"]).unwrap();
    let short_cands: [&str; 4] = ["a", "b", "a/x", "a/y/z"];
    open_dir_set.matches_batch_into(&short_cands, &mut out);
    assert_eq!(out, vec![false, false, true, true]);
    let dir_first_short: GlobSet = GlobSet::compile(["a/b/*.rs", "a/*.rs"]).unwrap();
    assert_eq!(dir_first_short.first_match("a"), None);
    let exact_tail: GlobSet = GlobSet::compile(["**/needle/**", "exact.ok"]).unwrap();
    let tail5: [&str; 5] = ["x0", "x1", "x2", "x3", "exact.ok"];
    exact_tail.matches_batch_into(&tail5, &mut out);
    assert_eq!(out, vec![false, false, false, false, true]);
    let tail5_short: [&str; 5] = ["x0", "x1", "x2", "x3", "s"];
    exact_tail.matches_batch_into(&tail5_short, &mut out);
    assert_eq!(out, vec![false, false, false, false, false]);
    let tail5_same_len_miss: [&str; 5] = ["x0", "x1", "x2", "x3", "wrong.ok"];
    exact_tail.matches_batch_into(&tail5_same_len_miss, &mut out);
    assert_eq!(out, vec![false, false, false, false, false]);
    let dir_first_prio: GlobSet = GlobSet::compile([
        "a/b/exact.rs",
        "a/b/*.rs",
        "a/b/*.rs",
        "a/**/*.rs",
        "a/*.rs",
    ])
    .unwrap();
    assert_eq!(dir_first_prio.first_match("a/b/exact.rs"), Some(0));
    assert_eq!(dir_first_prio.first_match("a/b/x.rs"), Some(1));
    assert_eq!(dir_first_prio.first_match("a/x.rs"), Some(4));
    let dir1_before_dir2: GlobSet = GlobSet::compile(["a/**/*.rs", "a/b/*.rs"]).unwrap();
    assert_eq!(dir1_before_dir2.first_match("a/b/x.rs"), Some(0));
    let dir2_chain_miss: GlobSet = GlobSet::compile(["a/b/*.rs", "a/b/*.ts"]).unwrap();
    assert_eq!(dir2_chain_miss.first_match("a/b/x.ts"), Some(1));
    assert_eq!(dir2_chain_miss.first_match("a/b/sub/x.rs"), None);
    let dir1_chain_miss: GlobSet = GlobSet::compile(["a/*.rs", "a/*.ts"]).unwrap();
    assert_eq!(dir1_chain_miss.first_match("a/x.ts"), Some(1));
    assert_eq!(dir1_chain_miss.first_match("a/sub/x.rs"), None);
}

#[test]
fn test_glob_pattern_ci_anchor_prefilter_all_branches_r56() {
    let mut out: Vec<bool> = Vec::new();
    let ci_single: GlobPattern = GlobPattern::compile_case_insensitive("0*Z").unwrap();
    let long_match: String = format!("0{}z", "A".repeat(260));
    let long_miss: String = format!("0{}x", "A".repeat(260));
    let cands_single: Vec<&str> = vec![
        "",
        "0",
        "0az",
        "0AZ",
        "1az",
        "Aaz",
        "éaz",
        "0a9",
        "0aA",
        "0aé",
        &long_match,
        &long_miss,
    ];
    ci_single.match_batch_into(&cands_single, &mut out);
    for (idx, &cand) in cands_single.iter().enumerate() {
        assert_eq!(out[idx], ci_single.is_match(cand));
    }
    let ci_multi: GlobPattern = GlobPattern::compile_case_insensitive("{0*z,a*9}").unwrap();
    let long_multi: String = format!("A{}9", "B".repeat(260));
    let cands_multi: Vec<&str> = vec![
        "",
        "0",
        "0XZ",
        "aX9",
        "AX9",
        "zX9",
        "0Xa",
        "éX9",
        "aXé",
        &long_multi,
    ];
    ci_multi.match_batch_into(&cands_multi, &mut out);
    for (idx, &cand) in cands_multi.iter().enumerate() {
        assert_eq!(out[idx], ci_multi.is_match(cand));
    }
    let ci_star: GlobPattern = GlobPattern::compile_case_insensitive("*").unwrap();
    ci_star.match_batch_into(&["", "A", "é"], &mut out);
    assert_eq!(out, vec![true, true, true]);
    assert!(ci_star.is_match(""));
    assert!(ci_star.is_match("A"));
    assert!(ci_star.is_match("é"));
}

#[test]
fn test_glob_set_dir_fast_first_match_teddy_and_extra_hoist_r61() {
    let dir2_zero: GlobSet = GlobSet::compile(["a/b/*.rs", "a/*.rs"]).unwrap();
    assert_eq!(dir2_zero.first_match("a/b/main.rs"), Some(0));
    assert_eq!(dir2_zero.first_match("a/b/sub/main.rs"), None);
    assert_eq!(dir2_zero.matches("a/b/sub/main.rs"), Vec::<usize>::new());
    assert_eq!(dir2_zero.matches("other/dir/main.rs"), Vec::<usize>::new());
    assert_eq!(dir2_zero.matches("a/b/miss.ts"), Vec::<usize>::new());
    let dir1_zero: GlobSet = GlobSet::compile(["a/**/*.rs", "a/b/*.rs"]).unwrap();
    assert_eq!(dir1_zero.first_match("a/sub/x.rs"), Some(0));
    let dir_dup_fast: GlobSet = GlobSet::compile(["{a/b/*.rs,a/**/*.rs}"]).unwrap();
    assert_eq!(dir_dup_fast.matches("a/b/foo.rs"), vec![0]);
    let short_allow: GlobSet = GlobSet::compile(["x", "a/b/*.rs"]).unwrap();
    assert_eq!(short_allow.first_match("y"), None);
    assert_eq!(short_allow.matches("y"), Vec::<usize>::new());
    let exact_beats_fast: GlobSet = GlobSet::compile([
        "other.txt",
        "a/b/hit.rs",
        "a/b/*.rs",
        "a/**/*.rs",
        "a/c/*.rs",
        "a/c/*.ts",
    ])
    .unwrap();
    assert_eq!(exact_beats_fast.first_match("a/b/hit.rs"), Some(1));
    assert_eq!(exact_beats_fast.matches("a/c/item.rs"), vec![3, 4]);
    let dir_chain_dup: GlobSet = GlobSet::compile(["a/b/{*.rs,*foo.rs}"]).unwrap();
    assert_eq!(dir_chain_dup.matches("a/b/foo.rs"), vec![0]);
    assert_eq!(dir_chain_dup.matches("a/b/sub/foo.rs"), Vec::<usize>::new());
    let dir_beats_extra: GlobSet = {
        let mut s: GlobSet = GlobSet::new();
        s.add_str("skip.txt").unwrap();
        s.add_str("a/b/**/*.rs").unwrap();
        let mut k: usize = 0;
        while k < 66 {
            s.add_str(&format!("**/tok_{k:02}/**/*.txt")).unwrap();
            k += 1;
        }
        s.add_str("**/hit_extra/**/*.rs").unwrap();
        s
    };
    assert_eq!(dir_beats_extra.first_match("a/b/hit_extra/x.rs"), Some(1));
    let brace_dup: GlobSet = GlobSet::compile(["{*.rs,*lib.rs}"]).unwrap();
    assert_eq!(brace_dup.matches("my_lib.rs"), vec![0]);
    let teddy_kinds: GlobSet = GlobSet::compile([
        "**/needle/**/*.rs",
        "**x/**/*.rs",
        "app*/midlit*end.rs",
        "app*/x*end.rs",
        "p*ab*longstep*q",
        "p*longstep*ab*q",
        "p*a*b*q",
    ])
    .unwrap();
    assert!(teddy_kinds.is_match("x/needle/y/lib.rs"));
    assert!(teddy_kinds.is_match("ax/y/lib.rs"));
    assert!(teddy_kinds.is_match("app1/midlit_end.rs"));
    assert!(teddy_kinds.is_match("app1/x_end.rs"));
    assert!(teddy_kinds.is_match("p1ab2longstep3q"));
    assert!(teddy_kinds.is_match("p1a2b3q"));
    let mut big_teddy: GlobSet = GlobSet::new();
    let mut i: usize = 0;
    while i < 72 {
        big_teddy
            .add_str(&format!("**/mod_{i:02}/**/*.rs"))
            .unwrap();
        i += 1;
    }
    let mut out: Vec<bool> = Vec::new();
    let big_cands: [&str; 6] = [
        "x/mod_00/y/a.rs",
        "x/mod_70/y/b.rs",
        "x/none/y/c.rs",
        "x/mod_05/y/d.ts",
        "0123456789abcdef/mod_65/sub/e.rs",
        "0123456789abcdef/no_hit/sub/f.rs",
    ];
    big_teddy.matches_batch_into(&big_cands, &mut out);
    assert_eq!(out, vec![true, true, false, false, true, false]);
    let mut big_no_teddy: GlobSet = GlobSet::new();
    let mut j: usize = 0;
    while j < 72 {
        big_no_teddy.add_str(&format!("*{j:02}")).unwrap();
        j += 1;
    }
    big_no_teddy.matches_batch_into(&["abc00", "abc70", "abc99", "z"], &mut out);
    assert_eq!(out, vec![true, true, false, false]);
}

#[test]
fn test_glob_simple_fast_compiler_and_brace_fallback_r63() {
    let patterns: [(&str, bool, &str, bool); 16] = [
        ("**foo*", true, "x/y/fooz", true),
        ("a**b**", true, "a/x/b/y", true),
        ("**/*a/b", true, "x/ya/b", true),
        ("**a*b", true, "x/ayb", true),
        ("*abc*", true, "xabcy", true),
        ("a**/b/**/*.rs", true, "a/x/b/y/z.rs", true),
        ("*a/**/*.rs", true, "xa/y/z.rs", true),
        ("**a*b*c", true, "x/aybzc", true),
        ("**/a/**/b/c*d", true, "x/a/y/b/czd", true),
        ("**/a/**x*d", true, "p/a/q/xyd", true),
        ("**/a/**/*b/c", true, "p/a/q/xb/c", true),
        ("**/a/**/*.rs", true, "p/a/q/file.rs", true),
        ("{a*,b**}", true, "b/c/d", true),
        ("{*a,**b}", true, "x/y/b", true),
        ("a*b/c*d", true, "axb/cyd", true),
        ("src/**/*.rs", false, "src/a/b.rs", true),
    ];
    for (pat, path_aware, cand, expected) in patterns {
        let compiled: GlobPattern = GlobPattern::compile_with_mode(pat, path_aware).unwrap();
        assert_eq!(compiled.is_match(cand), expected);
    }
    let ci: GlobPattern = GlobPattern::compile_case_insensitive("src/**/*.rs").unwrap();
    assert!(ci.is_match("SRC/SUBDIR/FILE17.RS"));
    assert!(!ci.is_match("SRC/SUBDIR/FILE17.TS"));
    assert!(ci.is_match("SRC/SUB/FILE1.RS"));
    assert!(GlobPattern::compile("a*b**c").unwrap().is_match("axby/zc"));
    assert!(
        GlobPattern::compile("**/a/**/b/**")
            .unwrap()
            .is_match("x/a/y/b/z")
    );
    let set: GlobSet = GlobSet::compile([
        "exact_file.toml",
        "src/**/*.rs",
        "crates/core/*.rs",
        "**/tests/**/*.rs",
        "{alpha*,beta**}",
        "a*b/c*d",
        "*.json",
    ])
    .unwrap();
    assert!(set.is_match("exact_file.toml"));
    assert!(set.is_match("src/a/b.rs"));
    assert!(set.is_match("crates/core/lib.rs"));
    assert!(set.is_match("pkg/tests/unit/mod.rs"));
    assert!(set.is_match("beta/nested/path"));
    assert!(set.is_match("axb/cyd"));
    assert!(set.is_match("config.json"));
    assert!(!set.is_match("unrelated.bin"));
}

#[test]
fn test_glob_ci_swar_long_paths_and_stack_compile_r66() {
    let long_pat: String = format!("SRC/{}*.RS", "SUBDIR/".repeat(40));
    assert!(long_pat.len() > 256);
    let long_ci: GlobPattern = GlobPattern::compile_case_insensitive(&long_pat).unwrap();
    let long_hit: String = format!("src/{}file.rs", "subdir/".repeat(40));
    assert!(long_ci.is_match(&long_hit));
    assert!(!long_ci.is_match("src/short.rs"));
    let pad: String = "Nested_Segment_0123456789/".repeat(12);
    let pad_flat: String = "Flat_Segment_0123456789_".repeat(12);
    let long_cases: [(&str, String, String); 13] = [
        (
            &format!("EXACT_PREFIX_{pad_flat}END"),
            format!("exact_prefix_{pad_flat}end"),
            format!("exact_prefix_{pad_flat}enx"),
        ),
        (
            "SRC/**",
            format!("src/{pad}item.rs"),
            format!("srcX/{pad}item.rs"),
        ),
        (
            "**.RS",
            format!("a/{pad}item.rs"),
            format!("a/{pad}item.ts"),
        ),
        (
            "PRE_*",
            format!("pre_{pad_flat}ok"),
            format!("pre_{pad}slash"),
        ),
        (
            "*_SUF",
            format!("{pad_flat}item_suf"),
            format!("{pad}item_suf"),
        ),
        (
            "PRE_*_SUF",
            format!("pre_{pad_flat}mid_suf"),
            format!("pre_{pad}mid_suf"),
        ),
        (
            "PRE_**_SUF",
            format!("pre_{pad}mid_suf"),
            format!("pre_{pad}mid_sux"),
        ),
        (
            "**/*.RS",
            format!("{pad}file.rs"),
            format!("{pad_flat}file.rs"),
        ),
        (
            "SRC/**/*.RS",
            format!("SRC/{pad}File.RS"),
            format!("SRC/{pad_flat}.RS"),
        ),
        (
            "PREFIX_0123456789_LONG/**/*.EXTENSION_LONG_NAME",
            format!("prefix_0123456789_long/{pad}x.extension_long_name"),
            format!("prefix_0123456789_lonx/{pad}x.extension_long_name"),
        ),
        (
            "PRE_8LEN/**/*.SUF_8LEN",
            format!("pre_8len/{pad}x.suf_8len"),
            format!("pre_8le@/{pad}x.suf_8len"),
        ),
        (
            "AB/**/*.CD",
            format!("ab/{pad}x.cd"),
            format!("a@/{pad}x.cd"),
        ),
        ("A/**/*.Z", format!("a/{pad}x.z"), format!("a/{pad}x.@")),
    ];
    for (pat, hit, miss) in &long_cases {
        let compiled: GlobPattern = GlobPattern::compile_case_insensitive(pat).unwrap();
        assert!(compiled.is_match(hit));
        assert!(!compiled.is_match(miss));
        let mut batch_out: Vec<bool> = Vec::new();
        compiled.match_batch_into(&[hit.as_str(), miss.as_str()], &mut batch_out);
        assert_eq!(batch_out, vec![true, false]);
    }
    let long_prefix_20: GlobPattern =
        GlobPattern::compile_case_insensitive("ABCDEFGHIJKLMNOPQRST/**/*.RS").unwrap();
    let p20_hit: String = format!("abcdefghijklmnopqrst/{pad}a.rs");
    let p20_miss_head: String = format!("aXcdefghijklmnopqrst/{pad}a.rs");
    let p20_miss_tail: String = format!("abcdefghijklmnopqrsx/{pad}a.rs");
    assert!(long_prefix_20.is_match(&p20_hit));
    assert!(!long_prefix_20.is_match(&p20_miss_head));
    assert!(!long_prefix_20.is_match(&p20_miss_tail));
    let upper_single_char: GlobPattern = GlobPattern::compile_case_insensitive("a**").unwrap();
    assert!(upper_single_char.is_match(&format!("A/{pad}x.Z")));
    let exact_long_pat: String = format!("EXACT_PREFIX_{pad_flat}END");
    let exact_long_ci: GlobPattern =
        GlobPattern::compile_case_insensitive(&exact_long_pat).unwrap();
    assert!(!exact_long_ci.is_match(&format!("exact_prefix_{pad_flat}endd")));
    let interior_miss_cases: [(&str, String); 6] = [
        ("PRE_*", format!("pXe_{pad_flat}ok")),
        ("*_SUF", format!("{pad_flat}item_sXf")),
        ("PRE_*_SUF", format!("pre_{pad_flat}mid_sXf")),
        ("PRE_**_SUF", format!("pXe_{pad}mid_suf")),
        ("**/*.RS", format!("{pad}file.Xs")),
        ("SRC/**/*.RS", format!("SRC/{pad}File.Xs")),
    ];
    for (pat, miss) in &interior_miss_cases {
        let compiled: GlobPattern = GlobPattern::compile_case_insensitive(pat).unwrap();
        assert!(!compiled.is_match(miss));
    }
    let long_lit_280: String = "L".repeat(280);
    let long_lit_140: String = "L".repeat(140);
    let mut short_cand_set: GlobSet = GlobSet::new();
    for pat in [
        format!("{long_lit_280}**"),
        format!("**{long_lit_280}"),
        format!("{long_lit_280}*"),
        format!("*{long_lit_280}"),
        format!("{long_lit_140}*{long_lit_140}"),
        format!("{long_lit_140}**{long_lit_140}"),
        format!("**/*{long_lit_280}"),
        format!("{long_lit_140}/**/*{long_lit_140}"),
    ] {
        short_cand_set.add_pattern(GlobPattern::compile_case_insensitive(&pat).unwrap());
    }
    let cand_260: String = "l".repeat(260);
    assert!(!short_cand_set.is_match(&cand_260));
    let cand_260_dir: String = format!("{}/{}", "l".repeat(140), "l".repeat(119));
    assert!(!short_cand_set.is_match(&cand_260_dir));
    let exact_swar_cases: [(&str, String, String, String); 4] = [
        (
            "a1234567/**/*.rs",
            format!("a1234567/{pad}x.rs"),
            format!("A1234567/{pad}x.rs"),
            format!("a123456`/{pad}x.rs"),
        ),
        (
            "a123/**/*.rs",
            format!("a123/{pad}x.rs"),
            format!("A123/{pad}x.rs"),
            format!("a12@/{pad}x.rs"),
        ),
        (
            "a1/**/*.rs",
            format!("a1/{pad}x.rs"),
            format!("A1/{pad}x.rs"),
            format!("a@/{pad}x.rs"),
        ),
        (
            "9/**/*.rs",
            format!("9/{pad}x.rs"),
            format!("9/{pad}x.RS"),
            format!("8/{pad}x.rs"),
        ),
    ];
    for (pat, same, upper, bad) in &exact_swar_cases {
        let compiled: GlobPattern = GlobPattern::compile_case_insensitive(pat).unwrap();
        assert!(compiled.is_match(same));
        assert!(compiled.is_match(upper));
        assert!(!compiled.is_match(bad));
    }
    let sym_8: GlobPattern = GlobPattern::compile_case_insensitive("a123456`/**/*.rs").unwrap();
    assert!(!sym_8.is_match(&format!("a123456@/{pad}x.rs")));
    let sym_4: GlobPattern = GlobPattern::compile_case_insensitive("a12`/**/*.rs").unwrap();
    assert!(!sym_4.is_match(&format!("a12@/{pad}x.rs")));
    let sym_2: GlobPattern = GlobPattern::compile_case_insensitive("a`/**/*.rs").unwrap();
    assert!(!sym_2.is_match(&format!("a@/{pad}x.rs")));
    let sym_1: GlobPattern = GlobPattern::compile_case_insensitive("`/**/*.rs").unwrap();
    assert!(sym_1.is_match(&format!("`/{pad}x.rs")));
    assert!(!sym_1.is_match(&format!("@/{pad}x.rs")));
    let contains_ci: GlobPattern = GlobPattern::compile_case_insensitive("**NEEDLE**").unwrap();
    let long_needle: String = format!("{pad}needle{pad}");
    assert!(contains_ci.is_match(&long_needle));
    let mut batch_out: Vec<bool> = Vec::new();
    contains_ci.match_batch_into(&[long_needle.as_str(), "nope"], &mut batch_out);
    assert_eq!(batch_out, vec![true, false]);
    let brace_ci: GlobPattern = GlobPattern::compile_case_insensitive("{SRC,LIB}/**/*.RS").unwrap();
    let long_brace_hit: String = format!("LIB/{pad}mod.rs");
    assert!(brace_ci.is_match(&long_brace_hit));
    brace_ci.match_batch_into(&[long_brace_hit.as_str(), "DOCS/a.md"], &mut batch_out);
    assert_eq!(batch_out, vec![true, false]);
    let mut set: GlobSet = GlobSet::new();
    set.add_pattern(GlobPattern::compile_case_insensitive("SRC/**/*.RS").unwrap());
    set.add_pattern(GlobPattern::compile_case_insensitive("**NEEDLE**").unwrap());
    assert!(set.is_match(&format!("SRC/{pad}main.rs")));
    assert!(set.is_match(&long_needle));
    assert!(!set.is_match(&format!("DOCS/{pad}plain.txt")));
}

#[test]
fn test_match_batch_ci_masked_exact_and_long_suffix_r67() {
    let mut out: Vec<bool> = Vec::new();
    let empty_pat: GlobPattern = GlobPattern::compile_case_insensitive("").unwrap();
    empty_pat.match_batch_into(&["", "a"], &mut out);
    assert_eq!(out, vec![true, false]);

    let one_pat: GlobPattern = GlobPattern::compile_case_insensitive("A").unwrap();
    one_pat.match_batch_into(&["a", "A", "b", "aa", ""], &mut out);
    assert_eq!(out, vec![true, true, false, false, false]);

    let two_pat: GlobPattern = GlobPattern::compile_case_insensitive("Ab").unwrap();
    two_pat.match_batch_into(&["ab", "AB", "ac", "a"], &mut out);
    assert_eq!(out, vec![true, true, false, false]);

    let four_pat: GlobPattern = GlobPattern::compile_case_insensitive("AbCd").unwrap();
    four_pat.match_batch_into(&["abcd", "ABCD", "abce", "abc"], &mut out);
    assert_eq!(out, vec![true, true, false, false]);

    let eight_pat: GlobPattern = GlobPattern::compile_case_insensitive("AbCdEfGh").unwrap();
    eight_pat.match_batch_into(&["abcdefgh", "ABCDEFGH", "abcdefgx"], &mut out);
    assert_eq!(out, vec![true, true, false]);

    let long_exact: GlobPattern =
        GlobPattern::compile_case_insensitive("0123456789AbCdEfGh").unwrap();
    long_exact.match_batch_into(
        &[
            "0123456789abcdefgh",
            "0123456789ABCDEFGH",
            "0123456789abcdefgx",
        ],
        &mut out,
    );
    assert_eq!(out, vec![true, true, false]);

    let long_suf: GlobPattern =
        GlobPattern::compile_case_insensitive("src/*.abcdefghijklmnopqrstuvwxyz0123456789")
            .unwrap();
    long_suf.match_batch_into(
        &["SRC/a.ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789", "SRC/a.other"],
        &mut out,
    );
    assert_eq!(out, vec![true, false]);
}

#[test]
fn test_simple_branch_simd_16b_scanner_r73() {
    let plain: GlobPattern =
        GlobPattern::compile("alpha_beta_gamma_delta_epsilon_zeta_0123").unwrap();
    assert!(plain.is_match("alpha_beta_gamma_delta_epsilon_zeta_0123"));
    assert!(!plain.is_match("alpha_beta_gamma_delta_epsilon_zeta_0124"));
    let star1: GlobPattern =
        GlobPattern::compile("src/components/navigation/header/*.typescript.tsx").unwrap();
    assert!(star1.is_match("src/components/navigation/header/app.typescript.tsx"));
    assert!(!star1.is_match("src/components/navigation/header/a/b.typescript.tsx"));
    let star2: GlobPattern =
        GlobPattern::compile("packages/frontend/modules/**/index.bundle.js").unwrap();
    assert!(star2.is_match("packages/frontend/modules/a/b/index.bundle.js"));
    let star3: GlobPattern = GlobPattern::compile("long_directory_prefix_0123/***suffix").unwrap();
    assert!(star3.is_match("long_directory_prefix_0123/a/b/xsuffix"));
    let brace_pat: GlobPattern = GlobPattern::compile("long_prefix_0123456{a,b}").unwrap();
    assert!(brace_pat.is_match("long_prefix_0123456a"));
    let cls_pat: GlobPattern = GlobPattern::compile("long_prefix_0123456[a-z]").unwrap();
    assert!(cls_pat.is_match("long_prefix_0123456k"));
    let esc_pat: GlobPattern = GlobPattern::compile("long_prefix_0123456\\*").unwrap();
    assert!(esc_pat.is_match("long_prefix_0123456*"));
    let q_pat: GlobPattern = GlobPattern::compile("long_prefix_0123456?").unwrap();
    assert!(q_pat.is_match("long_prefix_0123456z"));
    assert!(GlobPattern::compile("long_prefix_0123456}").is_err());
}

#[test]
fn test_match_batch_cs_fast_all_structural_variants_r75() {
    let mut out: Vec<bool> = Vec::new();
    let cases: [(&str, [&str; 6], [bool; 6]); 16] = [
        (
            "",
            ["", "a", "ab", "/", "src/a", ""],
            [true, false, false, false, false, true],
        ),
        (
            "alpha/beta.rs",
            [
                "alpha/beta.rs",
                "alpha/beta.r",
                "xlpha/beta.rs",
                "alpha/beta.rx",
                "alpha/zeta.rs",
                "",
            ],
            [true, false, false, false, false, false],
        ),
        (
            "**",
            ["", "a", "a/b", "src/main.rs", "x", "y/z"],
            [true, true, true, true, true, true],
        ),
        (
            "src/core/**",
            [
                "src/core/lib.rs",
                "src/core/",
                "src/cor",
                "xrc/core/lib.rs",
                "src/xxxx/lib.rs",
                "",
            ],
            [true, true, false, false, false, false],
        ),
        (
            "**.rs",
            ["src/main.rs", ".rs", "rs", "src/main.rx", "src/main.xs", ""],
            [true, true, false, false, false, false],
        ),
        (
            "*",
            ["", "main.rs", "a/b", "hello", "x/y/z", "z"],
            [true, true, false, true, false, true],
        ),
        (
            "src/core/*",
            [
                "src/core/lib.rs",
                "src/core/a/b.rs",
                "src/cor",
                "xrc/core/lib.rs",
                "src/xxxx/lib.rs",
                "src/core/",
            ],
            [true, false, false, false, false, true],
        ),
        (
            "*.rs",
            ["main.rs", "src/main.rs", "rs", "main.rx", "main.xs", ".rs"],
            [true, false, false, false, false, true],
        ),
        (
            "**/*",
            ["", "main.rs", "a/b", "/a", "a/", "x/y/z"],
            [false, false, true, true, true, true],
        ),
        (
            "**/*.rs",
            [
                "src/main.rs",
                "main.rs",
                ".rs",
                "src/main.rx",
                "src/main.xs",
                "/.rs",
            ],
            [true, false, false, false, false, true],
        ),
        (
            "src/core/*.rs",
            [
                "src/core/mod.rs",
                "src/core/a/mod.rs",
                "src/core/.r",
                "xrc/core/mod.rs",
                "src/core/mod.rx",
                "src/xxxx/mod.xs",
            ],
            [true, false, false, false, false, false],
        ),
        (
            "src/core/*.rs",
            [
                "src/core/mod.xs",
                "src/xxxx/mod.rs",
                "src/core/.rs",
                "src/core/a/b.rs",
                "a",
                "src/core/lib.rs",
            ],
            [false, false, true, false, false, true],
        ),
        (
            "src/core/**.rs",
            [
                "src/core/a/mod.rs",
                "src/core/.rs",
                "src/core/.r",
                "xrc/core/mod.rs",
                "src/core/mod.rx",
                "src/xxxx/mod.rs",
            ],
            [true, true, false, false, false, false],
        ),
        (
            "src/core/**.rs",
            [
                "src/core/mod.xs",
                "src/core/mod.rs",
                "src/xxxx/mod.xs",
                "",
                "src/core/a/b.rs",
                "src/core/x.rx",
            ],
            [false, true, false, false, true, false],
        ),
        (
            "src/core/**/*",
            [
                "src/core/a/b",
                "src/core/a",
                "src/core/",
                "xrc/core/a/b",
                "src/xxxx/a/b",
                "src/core/a/b/c",
            ],
            [true, false, false, false, false, true],
        ),
        (
            "src/core/**/*.rs",
            [
                "src/core/a/mod.rs",
                "src/core/mod.rs",
                "src/core/.rs",
                "xrc/core/a/mod.rs",
                "src/core/a/mod.rx",
                "src/xxxx/a/mod.rs",
            ],
            [true, false, false, false, false, false],
        ),
    ];
    for (pat_str, cands, expected) in cases {
        let pat: GlobPattern = GlobPattern::compile(pat_str).unwrap();
        pat.match_batch_into(&cands, &mut out);
        assert_eq!(out, expected);
        for (idx, &cand) in cands.iter().enumerate() {
            assert_eq!(out[idx], pat.is_match(cand));
        }
    }
    let prefix_dstar_edge: GlobPattern = GlobPattern::compile("src/core/**/*.rs").unwrap();
    prefix_dstar_edge.match_batch_into(
        &[
            "src/core/a/mod.xs",
            "src/core.rs",
            "src/core",
            "src/core/x/y/z.rs",
        ],
        &mut out,
    );
    assert_eq!(out, vec![false, false, false, true]);
    let prefix_dstar_noslash: GlobPattern = GlobPattern::compile("src/core**/*").unwrap();
    prefix_dstar_noslash
        .match_batch_into(&["src/core_no_slash", "src/core/a", "src/core"], &mut out);
    assert_eq!(out, vec![false, true, false]);
    let prefix_dstar_suf_noslash: GlobPattern = GlobPattern::compile("src/core**/*.rs").unwrap();
    prefix_dstar_suf_noslash.match_batch_into(
        &[
            "src/core_no_slash.rs",
            "src/core/a.rs",
            "src/core/a.xs",
            "src/xxxx/a.rs",
        ],
        &mut out,
    );
    assert_eq!(out, vec![false, true, false, false]);
    let contains_pat: GlobPattern = GlobPattern::compile("**needle**").unwrap();
    contains_pat.match_batch_into(&["xxneedleyy", "nope"], &mut out);
    assert_eq!(out, vec![true, false]);
    let cs_non_struct: GlobPattern = GlobPattern::compile("a?b*z").unwrap();
    cs_non_struct.match_batch_into(
        &[
            "",
            "a1b",
            "01b_z",
            "x1b_z",
            "é1b_z",
            "a1b_0",
            "a1b_y",
            "a1b_é",
            "a1b_mid_z",
            "a1c_mid_z",
        ],
        &mut out,
    );
    assert_eq!(
        out,
        vec![
            false, false, false, false, false, false, false, false, true, false
        ]
    );
    let cs_digit_anchors: GlobPattern = GlobPattern::compile("0?9*5").unwrap();
    cs_digit_anchors.match_batch_into(&["0a9x5", "1a9x5", "0a9x6", ""], &mut out);
    assert_eq!(out, vec![true, false, false, false]);
    let cs_empty_cand_match: GlobPattern = GlobPattern::compile("?**").unwrap();
    cs_empty_cand_match.match_batch_into(&["", "a", "é"], &mut out);
    assert_eq!(out, vec![false, true, true]);
    let cs_zero_min_non_struct: GlobPattern = GlobPattern::compile("a**b**c").unwrap();
    cs_zero_min_non_struct.match_batch_into(&["", "abc", "axbxc"], &mut out);
    assert_eq!(out, vec![false, true, true]);
    let ci_non_struct: GlobPattern = GlobPattern::compile_case_insensitive("A?B*Z").unwrap();
    let long_ci_hit: String = format!("a1b{}z", "x".repeat(270));
    let long_ci_miss: String = format!("a1c{}z", "x".repeat(270));
    ci_non_struct.match_batch_into(
        &[
            "",
            "a1b_z",
            "é1b_z",
            long_ci_hit.as_str(),
            long_ci_miss.as_str(),
        ],
        &mut out,
    );
    assert_eq!(out, vec![false, true, false, true, false]);
    let ci_star_all: GlobPattern = GlobPattern::compile_case_insensitive("**").unwrap();
    ci_star_all.match_batch_into(&["", "abc"], &mut out);
    assert_eq!(out, vec![true, true]);
    let ci_empty_brace: GlobPattern = GlobPattern::compile_case_insensitive("{,A}").unwrap();
    ci_empty_brace.match_batch_into(&["", "a", "b"], &mut out);
    assert_eq!(out, vec![true, true, false]);
}

#[test]
fn test_multi_branch_brace_batch_and_flat_expansion_r80() {
    let mut out: Vec<bool> = Vec::new();
    let too_many_alts: String = format!("*.{{{}}}", vec!["a"; 257].join(","));
    assert_eq!(
        GlobPattern::compile(&too_many_alts).unwrap_err(),
        GlobError::ExpansionLimitExceeded
    );
    assert!(GlobPattern::compile("{\\a,b}").unwrap().is_match("a"));
    assert!(GlobPattern::compile("{[a-z],9}").unwrap().is_match("m"));
    assert!(GlobPattern::compile("{a,b}[0-9]").unwrap().is_match("a5"));
    assert!(GlobPattern::compile("{a,b}\\x").unwrap().is_match("ax"));
    assert!(GlobPattern::compile("{a,b}}").is_err());

    let pats_cs: [&str; 12] = [
        "*.{rs,toml,md}",
        "src/*.{rs,toml}",
        "**/*.{rs,toml,md,json}",
        "src/**/*.{ts,tsx,js,jsx}",
        "**.{rs,toml}",
        "src/**.{ts,tsx}",
        "*.{c,h}",
        "src/*.{c,h}",
        "src/{*.rs,a/*.rs}",
        "*.{123456789,rs}",
        "{exact_one,exact_two}",
        "*.{a,b,c,d,e,f,g,h,i,j,k,l,m,n,o,p,q}",
    ];
    let cands: [&str; 22] = [
        "",
        "a",
        "a.c",
        "a.rs",
        "a.md",
        "src/a.c",
        "src/a.rs",
        "src/a.ts",
        "src/a/b.ts",
        "src/lib.toml",
        "src/sub/deep.tsx",
        "src/sub/deep.rs",
        "src/sub/deep.md",
        "src/sub/deep.json",
        "other/sub/deep.tsx",
        "other/sub/deep.rs",
        "SRC/SUB/DEEP.TSX",
        "SRC/A.C",
        "SRC/A.RS",
        "OTHER/FILE.MD",
        "src/long_miss_no_match.xyz",
        "src/sub/éÜñ_file.RS",
    ];
    for pat in pats_cs {
        let gp: GlobPattern = GlobPattern::compile(pat).unwrap();
        gp.match_batch_into(&cands, &mut out);
        let expected: Vec<bool> = cands.iter().map(|c: &&str| gp.is_match(c)).collect();
        assert_eq!(out, expected);

        let gp_ci: GlobPattern = GlobPattern::compile_case_insensitive(pat).unwrap();
        gp_ci.match_batch_into(&cands, &mut out);
        let expected_ci: Vec<bool> = cands.iter().map(|c: &&str| gp_ci.is_match(c)).collect();
        assert_eq!(out, expected_ci);
    }
    let mix_second: GlobPattern = GlobPattern::compile("{*.rs,exact_lit}").unwrap();
    mix_second.match_batch_into(&["foo.rs", "exact_lit", "miss"], &mut out);
    assert_eq!(out, vec![true, true, false]);
    let prefix_mismatch_brace: GlobPattern = GlobPattern::compile("{src/*.rs,lib/*.rs}").unwrap();
    prefix_mismatch_brace.match_batch_into(&["src/a.rs", "lib/a.rs", "bin/a.rs"], &mut out);
    assert_eq!(out, vec![true, true, false]);
    let short_and_len_check: GlobPattern = GlobPattern::compile("src/**/*{.rs,.abcdefg}").unwrap();
    short_and_len_check.match_batch_into(
        &[
            "src/a.rs",
            "src/x/.abcdefg",
            "src/short",
            "src/.abcdefg",
            "src/x/a.rs",
        ],
        &mut out,
    );
    assert_eq!(out, vec![false, true, false, false, true]);
    let long_suf_fallback: GlobPattern = GlobPattern::compile("src/**/*.{rs,abcdefgh}").unwrap();
    long_suf_fallback.match_batch_into(
        &["src/.abcdefgh", "src/x/.abcdefgh", "src/x/a.rs"],
        &mut out,
    );
    assert_eq!(out, vec![false, true, true]);
    let empty_suf_branch: GlobPattern = GlobPattern::compile("*.{rs,}").unwrap();
    empty_suf_branch.match_batch_into(&["a.rs", "a.", "a", "a/b"], &mut out);
    assert_eq!(out, vec![true, true, false, false]);
    let mode_mismatch: GlobPattern = GlobPattern::compile("{*.rs,**/*.toml}").unwrap();
    mode_mismatch.match_batch_into(&["a.rs", "x/a.toml", "x/a.rs"], &mut out);
    assert_eq!(out, vec![true, true, false]);
    let zero_suf_branch: GlobPattern = GlobPattern::compile("**/*{.rs,}").unwrap();
    zero_suf_branch.match_batch_into(&["x/a.rs", "x/file", "flat"], &mut out);
    assert_eq!(out, vec![true, true, false]);
    let one_byte_suf_long: GlobPattern = GlobPattern::compile("*{a,rs}").unwrap();
    one_byte_suf_long.match_batch_into(&["abcdefgha", "abcdefghrs", "abcdefghz", "x/a"], &mut out);
    assert_eq!(out, vec![true, true, false, false]);
    let ci_sym_prefix: GlobPattern =
        GlobPattern::compile_case_insensitive("_a/**/*.{rs,md}").unwrap();
    ci_sym_prefix.match_batch_into(
        &["_A/x/f.RS", "_b/x/f.RS", "Za/x/f.RS", "_a/x.rs"],
        &mut out,
    );
    assert_eq!(out, vec![true, false, false, false]);
    let ci_short_prefix: GlobPattern =
        GlobPattern::compile_case_insensitive("ab/*.{rs,c}").unwrap();
    ci_short_prefix.match_batch_into(&["AB/x.C", "AC/x.C", "AB/x.Z", "AB/a/b.C"], &mut out);
    assert_eq!(out, vec![true, false, false, false]);
    let cs_short_prefix: GlobPattern = GlobPattern::compile("ab/*.{rs,c}").unwrap();
    cs_short_prefix.match_batch_into(&["ab/x.c", "ac/x.c", "ab/x.z", "ab/a/b.c"], &mut out);
    assert_eq!(out, vec![true, false, false, false]);
}

#[test]
fn test_glob_batch_contains_dstar_wild_anchors_and_set80_r81() {
    let mut out: Vec<bool> = Vec::new();
    let contains_pat: GlobPattern = GlobPattern::compile("**/services/auth/**").unwrap();
    let contains_cands: [&str; 6] = [
        "short",
        "crates/app/services/auth/token.rs",
        "crates/app/services/billing/invoice.rs",
        "x/services/auth/a/b/c.rs",
        "services/auth/",
        "a/b/c/d/e/f/g/h/i/j/k/l/m/n/o/p/services/auth/end.rs",
    ];
    contains_pat.match_batch_into(&contains_cands, &mut out);
    let contains_exp: Vec<bool> = contains_cands
        .iter()
        .map(|s: &&str| contains_pat.is_match(s))
        .collect();
    assert_eq!(out, contains_exp);
    let long_needle_pat: GlobPattern =
        GlobPattern::compile("**/very_long_segment_needle_0123456789/**").unwrap();
    let long_cands: [&str; 4] = [
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/very_long_segment_needle_0123456789/z",
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/very_long_segment_wrong_0123456789/z",
        "short",
        "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb/very_long_segment_needle_0123456789/ok",
    ];
    long_needle_pat.match_batch_into(&long_cands, &mut out);
    let long_exp: Vec<bool> = long_cands
        .iter()
        .map(|s: &&str| long_needle_pat.is_match(s))
        .collect();
    assert_eq!(out, long_exp);
    let dstar_suf: GlobPattern = GlobPattern::compile("**/auth/**/*.rs").unwrap();
    let dstar_empty: GlobPattern = GlobPattern::compile("**/auth/**/*").unwrap();
    let dstar_cands: [&str; 9] = [
        "a",
        "crates/auth/file.ts",
        "crates/auth/file.xs",
        "crates/other/sub/file.rs",
        "crates/auth/file.rs",
        "crates/auth/sub/file.rs",
        "x/auth/a/b/c.rs",
        "x/auth/leaf",
        "x/auth/dir/leaf",
    ];
    for pat in [&dstar_suf, &dstar_empty] {
        pat.match_batch_into(&dstar_cands, &mut out);
        let exp: Vec<bool> = dstar_cands.iter().map(|s: &&str| pat.is_match(s)).collect();
        assert_eq!(out, exp);
    }
    let wa_both: GlobPattern = GlobPattern::compile("crates/**/auth/**/mod.rs").unwrap();
    let wa_pre: GlobPattern = GlobPattern::compile("crates/*/auth/*").unwrap();
    let wa_suf: GlobPattern = GlobPattern::compile("*/*/auth/*.rs").unwrap();
    let wa_none: GlobPattern = GlobPattern::compile("*/*auth*/*").unwrap();
    let wa_cands: [&str; 12] = [
        "x",
        "other/svc/auth/v1/mod.rs",
        "cxxxx/svc/auth/v1/mod.rs",
        "crates/svc/auth/v1/mod.ts",
        "crates/svc/auth/v1/mod.xs",
        "crates/svc/other/v1/mod.rs",
        "crates/svc/auth/v1/mod.rs",
        "crates/svc/auth/mod.rs",
        "crates/svc/auth/mod.ts",
        "a/b/auth/c.rs",
        "a/myauthx/b",
        "crates/svc/auth/sub/x.rs",
    ];
    for pat in [&wa_both, &wa_pre, &wa_suf, &wa_none] {
        pat.match_batch_into(&wa_cands, &mut out);
        let exp: Vec<bool> = wa_cands.iter().map(|s: &&str| pat.is_match(s)).collect();
        assert_eq!(out, exp);
    }
    let mut pats_80: Vec<String> = Vec::new();
    for k in 0usize..80 {
        pats_80.push(format!("**/mod_{k}/**/*.spec.ts"));
    }
    let set_80: GlobSet = GlobSet::compile(&pats_80).unwrap();
    let set_cands: [&str; 14] = [
        "no/match/here.txt",
        "still/no/match.txt",
        "another/miss.txt",
        "fourth/miss.txt",
        "a/mod_0/sub/x.spec.ts",
        "miss/lane1.txt",
        "a/mod_75/sub/y.spec.ts",
        "miss/lane3.txt",
        "miss/lane0.txt",
        "a/mod_1/sub/w.spec.ts",
        "miss/lane2.txt",
        "a/mod_76/sub/v.spec.ts",
        "tail/miss.txt",
        "a/mod_79/sub/z.spec.ts",
    ];
    set_80.matches_batch_into(&set_cands, &mut out);
    let set_exp: Vec<bool> = set_cands
        .iter()
        .map(|s: &&str| set_80.is_match(s))
        .collect();
    assert_eq!(out, set_exp);
    let mut pats_4170: Vec<String> = Vec::with_capacity(4_170);
    for k in 0usize..4_170 {
        pats_4170.push(format!("**/m{k}/**/*.ts"));
    }
    let set_4170: GlobSet = GlobSet::compile(&pats_4170).unwrap();
    set_4170.matches_batch_into(&["no/hit.txt", "a/m4169/x/y.ts"], &mut out);
    assert_eq!(out, vec![false, true]);
    let mut pats_80_dir1: Vec<String> = pats_80.clone();
    pats_80_dir1.push("src/**/*.rs".to_owned());
    let set_80_dir1: GlobSet = GlobSet::compile(&pats_80_dir1).unwrap();
    set_80_dir1.matches_batch_into(&set_cands, &mut out);
    let set_dir1_exp: Vec<bool> = set_cands
        .iter()
        .map(|s: &&str| set_80_dir1.is_match(s))
        .collect();
    assert_eq!(out, set_dir1_exp);
    let mut pats_80_dir2: Vec<String> = pats_80.clone();
    pats_80_dir2.push("src/app/**/*.rs".to_owned());
    let set_80_dir2: GlobSet = GlobSet::compile(&pats_80_dir2).unwrap();
    set_80_dir2.matches_batch_into(&set_cands, &mut out);
    let set_dir2_exp: Vec<bool> = set_cands
        .iter()
        .map(|s: &&str| set_80_dir2.is_match(s))
        .collect();
    assert_eq!(out, set_dir2_exp);
    pats_80.push("exact_file.toml".to_owned());
    let set_80_exact: GlobSet = GlobSet::compile(&pats_80).unwrap();
    set_80_exact.matches_batch_into(&set_cands, &mut out);
    let set_exact_exp: Vec<bool> = set_cands
        .iter()
        .map(|s: &&str| set_80_exact.is_match(s))
        .collect();
    assert_eq!(out, set_exact_exp);
}

#[test]
fn test_fixed_ascii_ops_and_anchored_tokens_batch_r84() {
    let mut out: Vec<bool> = Vec::new();
    let pat_fixed_ps: GlobPattern =
        GlobPattern::compile("src/mod_[0-9][0-9]/file_??_[a-f].rs").unwrap();
    let pat_fixed_no_p: GlobPattern = GlobPattern::compile("[0-Z][a-z]_ok.rs").unwrap();
    let pat_fixed_no_s: GlobPattern =
        GlobPattern::compile("src/[0-9]?[a-z\u{00E0}-\u{00FF}]").unwrap();
    let pat_fixed_bare: GlobPattern = GlobPattern::compile("?_[a-z]").unwrap();
    let cands_fixed: Vec<&str> = vec![
        "src/mod_01/file_ab_c.rs",
        "sXX/mod_01/file_ab_c.rs",
        "src/mod_01/file_a/_c.rs",
        "src/mod_01/file_\u{00E9}b_c.rs",
        "src/mod_01/file_\u{00E9}_c.rs",
        "src/mod_01/xile_ab_c.rs",
        "src/mod_01/file_ab_z.rs",
        "src/mod_01/file_ab_c.ts",
        "5a_ok.rs",
        "Za_ok.rs",
        "src/0x\u{00E1}",
        "src/0xa",
        "a_b",
        "\u{00E9}_b",
        "\u{00E9}_Z",
        "/_b",
        "x",
    ];
    for pat in [
        &pat_fixed_ps,
        &pat_fixed_no_p,
        &pat_fixed_no_s,
        &pat_fixed_bare,
    ] {
        pat.match_batch_into(&cands_fixed, &mut out);
        let exp: Vec<bool> = cands_fixed.iter().map(|s: &&str| pat.is_match(s)).collect();
        assert_eq!(out, exp);
    }
    let pat_wild_bare: GlobPattern = GlobPattern::compile("*[0-9]*_[a-z]").unwrap();
    let pat_wild_dstar_tail: GlobPattern = GlobPattern::compile("a/**/?[0-9]*").unwrap();
    let pat_wild_dstar_anchor: GlobPattern = GlobPattern::compile("a/**/?[0-9]*_zz[a-z]").unwrap();
    let pat_wild_star_miss: GlobPattern = GlobPattern::compile("a/?[0-9]*_zz[a-z]").unwrap();
    let pat_wild_ps: GlobPattern = GlobPattern::compile("src/**/?[0-9]*_end.rs").unwrap();
    let pat_wild_flat: GlobPattern = GlobPattern::compile_flat("a/*?[0-9]*_[/-z]?").unwrap();
    let cands_wild: Vec<&str> = vec![
        "pre0mid_a",
        "pre0mid_Z",
        "a/x0/y0z",
        "a/x0/nohit",
        "a/x0_no/y0_zzq",
        "a/x0_no/y0_no",
        "a/x0_no",
        "a/x0_zza",
        "ax/0_zza",
        "a/x0/\u{00E9}0_zza",
        "src/a/x0_end.rs",
        "src/a/x0_bad.xs",
        "sXX/a/x0_end.rs",
        "a/foo/0bar_/z",
    ];
    for pat in [
        &pat_wild_bare,
        &pat_wild_dstar_tail,
        &pat_wild_dstar_anchor,
        &pat_wild_star_miss,
        &pat_wild_ps,
        &pat_wild_flat,
    ] {
        pat.match_batch_into(&cands_wild, &mut out);
        let exp: Vec<bool> = cands_wild.iter().map(|s: &&str| pat.is_match(s)).collect();
        assert_eq!(out, exp);
    }
    let pat_multi_utf8: GlobPattern = GlobPattern::compile("{[0-9]a,[a-z]b}").unwrap();
    let cands_utf8: Vec<&str> = vec!["0a", "zb", "\u{00E9}a", "0\u{00E9}", "!a", "0!", "z"];
    pat_multi_utf8.match_batch_into(&cands_utf8, &mut out);
    let exp_utf8: Vec<bool> = cands_utf8
        .iter()
        .map(|s: &&str| pat_multi_utf8.is_match(s))
        .collect();
    assert_eq!(out, exp_utf8);
}

#[test]
fn test_ci_direct_batch_and_is_match_bytes_anchors_r87() {
    let pat_single_ci: GlobPattern =
        GlobPattern::compile_case_insensitive("workspace/**/*.tsx").unwrap();
    let pat_multi_ci: GlobPattern =
        GlobPattern::compile_case_insensitive("workspace/**/*_view.{tsx,jsx}").unwrap();
    let pat_complex_ci: GlobPattern =
        GlobPattern::compile_case_insensitive("workspace/*a*b*.tsx").unwrap();
    let long_hit: String = format!("Workspace/{}/a_mid_b_View.TSX", "d/".repeat(140));
    let long_miss: String = format!("Workspace/{}/no_match.RS", "d/".repeat(140));
    let cands: Vec<&str> = vec![
        "Workspace/Src/Panel_View.TSX",
        "Workspace/Src/Panel_View.JSX",
        "Workspace/Src/a_mid_b.TSX",
        "Workspace/Src/Other.RS",
        "Other/Src/Panel_View.TSX",
        long_hit.as_str(),
        long_miss.as_str(),
    ];
    let mut out: Vec<bool> = Vec::new();
    for pat in [&pat_single_ci, &pat_multi_ci, &pat_complex_ci] {
        pat.match_batch_into(&cands, &mut out);
        let exp: Vec<bool> = cands.iter().map(|s: &&str| pat.is_match(s)).collect();
        assert_eq!(out, exp);
    }
    let pat_empty: GlobPattern = GlobPattern::compile("").unwrap();
    assert!(pat_empty.is_match_bytes(b""));
    assert!(!pat_empty.is_match_bytes(b"a"));
    let pat_cs_hi: GlobPattern = GlobPattern::compile("src/*.rs").unwrap();
    assert!(!pat_cs_hi.is_match_bytes(b"s"));
    assert!(!pat_cs_hi.is_match_bytes(b"0rc/a.rs"));
    assert!(!pat_cs_hi.is_match_bytes(b"xrc/a.rs"));
    assert!(!pat_cs_hi.is_match_bytes(b"\xC3\xA9rc/a.rs"));
    assert!(!pat_cs_hi.is_match_bytes(b"src/a.r0"));
    assert!(!pat_cs_hi.is_match_bytes(b"src/a.rx"));
    assert!(!pat_cs_hi.is_match_bytes(b"src/a.r\xC3\xA9"));
    assert!(!pat_cs_hi.is_match_bytes(b"src/\xFF.rs"));
    assert!(pat_cs_hi.is_match_bytes(b"src/lib.rs"));
    let pat_cs_lo: GlobPattern = GlobPattern::compile("0*/9").unwrap();
    assert!(pat_cs_lo.is_match_bytes(b"0abc/9"));
    assert!(!pat_cs_lo.is_match_bytes(b"1abc/9"));
    assert!(!pat_cs_lo.is_match_bytes(b"0abc/8"));
    let pat_ci_lo: GlobPattern = GlobPattern::compile_case_insensitive("0*9").unwrap();
    assert!(pat_ci_lo.is_match_bytes(b"0abc9"));
    assert!(!pat_ci_lo.is_match_bytes(b"Aabc9"));
    assert!(!pat_ci_lo.is_match_bytes(b"0abcZ"));
    let pat_ci_hi: GlobPattern = GlobPattern::compile_case_insensitive("a*z").unwrap();
    assert!(pat_ci_hi.is_match_bytes(b"AbcZ"));
    assert!(!pat_ci_hi.is_match_bytes(b"BbcZ"));
    assert!(!pat_ci_hi.is_match_bytes(b"AbcY"));
    assert!(!pat_ci_hi.is_match_bytes(b"Abc\xFFZ"));
    let pat_non_ascii: GlobPattern = GlobPattern::compile("*\u{00E9}*").unwrap();
    assert!(pat_non_ascii.is_match_bytes("\u{00E9}x\u{00E9}".as_bytes()));
    assert!(!pat_non_ascii.is_match_bytes(b"\xFF\xFF"));
}

#[test]
fn test_glob_set_compile_deferred_wild_masks_and_incremental_r90() {
    let fixed_only: GlobSet = GlobSet::compile(["ab*cd", "ef*gh"]).unwrap();
    assert!(fixed_only.is_match("ab123cd"));
    assert!(!fixed_only.is_match("zz123cd"));
    let fixed_overflow_pats: Vec<String> = (0..70usize)
        .map(|i: usize| format!("aa*{i:02}*zz"))
        .collect();
    let fixed_overflow: GlobSet = GlobSet::compile(&fixed_overflow_pats).unwrap();
    assert!(fixed_overflow.is_match("aa_69_zz"));
    assert!(!fixed_overflow.is_match("bb_69_yy"));
    let mut pats: Vec<String> = Vec::with_capacity(140);
    for i in 0..64usize {
        pats.push(format!("*blk0_{i:02}*"));
    }
    for i in 0..64usize {
        pats.push(format!("aa*{i:02}*zz"));
    }
    for i in 0..12usize {
        pats.push(format!("*blk2_{i:02}*"));
    }
    let compiled: GlobSet = GlobSet::compile(&pats).unwrap();
    assert!(compiled.is_match("x_blk0_00_y"));
    assert!(compiled.is_match("aa_31_zz"));
    assert!(compiled.is_match("x_blk2_05_y"));
    assert!(!compiled.is_match("nope"));
    let mut inc: GlobSet = GlobSet::new();
    for pat in &pats {
        inc.add_str(pat).unwrap();
    }
    let ci_pat: GlobPattern = GlobPattern::compile_case_insensitive("*ci_tail*").unwrap();
    inc.add_pattern(ci_pat);
    assert!(inc.is_match("x_blk0_00_y"));
    assert!(inc.is_match("aa_31_zz"));
    assert!(inc.is_match("x_blk2_05_y"));
    assert!(inc.is_match("foo_CI_TAIL_bar"));
    assert!(!inc.is_match("nope"));
}

#[test]
fn test_simple_braces_stack_compile_and_fallbacks_r93() {
    let p_simple: GlobPattern = GlobPattern::compile("src/**/*.{rs,toml,md,json}").unwrap();
    assert!(p_simple.is_match("src/a/b.rs"));
    assert!(p_simple.is_match("src/sub/Cargo.toml"));
    assert!(p_simple.is_match("src/docs/readme.md"));
    assert!(p_simple.is_match("src/sub/pkg.json"));
    assert!(!p_simple.is_match("src/sub/main.py"));
    let p_flat: GlobPattern = GlobPattern::compile_flat("src/*.{rs,toml}").unwrap();
    assert!(p_flat.is_match("src/Cargo.toml"));
    let p_complex_alt: GlobPattern = GlobPattern::compile("{a?b*c*d,z}").unwrap();
    assert!(p_complex_alt.is_match("axb12c34d"));
    assert!(p_complex_alt.is_match("z"));
    let p_esc: GlobPattern = GlobPattern::compile(r"a\{b,c\}").unwrap();
    assert!(p_esc.is_match("a{b,c}"));
    let p_cls: GlobPattern = GlobPattern::compile("[a-z]{1,2}").unwrap();
    assert!(p_cls.is_match("k1"));
    let p_rbracket: GlobPattern = GlobPattern::compile("a]b{c,d}").unwrap();
    assert!(p_rbracket.is_match("a]bc"));
    let p_nested: GlobPattern = GlobPattern::compile("{a,{b,c}}").unwrap();
    assert!(p_nested.is_match("c"));
    let p_multi: GlobPattern = GlobPattern::compile("{a,b}{1,2}").unwrap();
    assert!(p_multi.is_match("b2"));
    assert!(GlobPattern::compile("a}b{c,d}").is_err());
    assert!(GlobPattern::compile("a{b,c}}").is_err());
    assert!(GlobPattern::compile("a{b,c").is_err());
    let long_pat: String = format!("{}{{a,b}}", "x".repeat(260));
    let p_long: GlobPattern = GlobPattern::compile(&long_pat).unwrap();
    assert!(p_long.is_match(&format!("{}b", "x".repeat(260))));
    let many_alts: String = format!(
        "{{{}}}",
        (0..260usize)
            .map(|i: usize| i.to_string())
            .collect::<Vec<String>>()
            .join(",")
    );
    assert_eq!(
        GlobPattern::compile(&many_alts).unwrap_err(),
        GlobError::ExpansionLimitExceeded
    );
}

#[test]
fn test_multi_brace_flat_compiler_all_edges_r99() {
    let p2: GlobPattern = GlobPattern::compile("src/{api,web}/{user,order}.{rs,ts}").unwrap();
    assert!(p2.is_match("src/api/user.rs"));
    assert!(p2.is_match("src/web/order.ts"));
    assert!(!p2.is_match("src/api/item.rs"));
    let p4: GlobPattern = GlobPattern::compile("{a,b}/{c,d}/{e,f}/{g,h}").unwrap();
    assert!(p4.is_match("a/d/e/h"));
    let p5: GlobPattern = GlobPattern::compile("{a,b}/{c,d}/{e,f}/{g,h}/{i,j}").unwrap();
    assert!(p5.is_match("b/c/f/g/j"));
    let p_complex: GlobPattern = GlobPattern::compile("{a,b}/?/{c,d}").unwrap();
    assert!(p_complex.is_match("a/x/d"));
    assert!(!p_complex.is_match("a/xy/d"));
    let p_17: GlobPattern =
        GlobPattern::compile("{a,b}/{1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17}").unwrap();
    assert!(p_17.is_match("b/17"));
    let long_multi: String = format!("{}/{{a,b}}/{{c,d}}", "x".repeat(260));
    let p_long: GlobPattern = GlobPattern::compile(&long_multi).unwrap();
    assert!(p_long.is_match(&format!("{}/b/d", "x".repeat(260))));
    let over_limit: &str = "{1,2,3,4,5,6,7,8,9,10}{1,2,3,4,5,6,7,8,9,10}{1,2,3,4,5,6,7,8,9,10}";
    assert_eq!(
        GlobPattern::compile(over_limit).unwrap_err(),
        GlobError::ExpansionLimitExceeded
    );
}
