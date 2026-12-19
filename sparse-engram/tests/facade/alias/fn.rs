use super::*;

#[test]
fn alias_router_expansion_matching_and_lifecycle() {
    let mut router: AliasRouter = AliasRouter::default();
    assert!(router.is_empty());
    assert_eq!(router.len(), 0);
    assert_eq!(router.expand_query("   "), "");
    router.add_alias("   ", "ignored");
    router.add_alias("ignored", "   ");
    router.add_alias("深色", "dark theme");
    router.add_alias("dark", "深色");
    router.add_alias("dark mode", "night appearance");
    router.add_alias("dup", "dark theme");
    let expanded_zh: String = router.expand_query("切换 深色");
    assert!(expanded_zh.contains("dark theme"));
    let expanded_en: String = router.expand_query("dark");
    assert!(expanded_en.contains("深色"));
    let expanded_subword: String = router.expand_query("aardvark");
    assert!(!expanded_subword.contains("深色"));
    let expanded_phrase: String = router.expand_query("enable dark mode");
    assert!(expanded_phrase.contains("night appearance"));
    let expanded_dedup: String = router.expand_query("深色 dup");
    assert_eq!(expanded_dedup.matches("dark theme").count(), 1);
    router.register("cmd.dark", "Dark Theme", "appearance toggle");
    router.register("cmd.light", "Light Theme", "bright daytime");
    assert!(!router.is_empty());
    assert_eq!(router.len(), 2);
    let hits: Vec<SparseSearchHit> = router.match_query("深色", 2);
    assert!(!hits.is_empty());
    assert_eq!(hits[0].get_id(), "cmd.dark");
    let preset: AliasRouter =
        AliasRouter::with_aliases(&[("搜索", "search workspace"), ("记忆", "memory recall")]);
    assert!(preset.expand_query("搜索").contains("search workspace"));
    assert!(preset.expand_query("记忆").contains("memory recall"));
    let mut preset_mut: AliasRouter = preset.clone();
    preset_mut.register("cmd.search", "Search Workspace", "find files");
    let preset_hits: Vec<SparseSearchHit> = preset_mut.match_query("搜索", 1);
    assert_eq!(preset_hits[0].get_id(), "cmd.search");
    router.clear();
    assert!(router.is_empty());
    assert_eq!(router.len(), 0);
}
