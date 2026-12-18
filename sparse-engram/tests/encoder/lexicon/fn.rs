use super::*;

#[test]
fn lexicon_intern_separates_modes_and_lookup_prefers_symbol() {
    let mut lex: Lexicon = Lexicon::empty();
    let base_ram: usize = lex.estimated_ram_bytes();
    assert!(lex.is_empty());
    assert_eq!(lex.len(), 0);
    assert_eq!(lex.lookup("cat"), None);
    let text_id: u32 = lex.intern("cat", EncodingMode::Text);
    let cat_id: u32 = lex.intern("cat", EncodingMode::Category);
    let dup_text_id: u32 = lex.intern("cat", EncodingMode::Text);
    assert_eq!(text_id, 0);
    assert_eq!(cat_id, 1);
    assert_eq!(dup_text_id, 0);
    assert_eq!(lex.lookup("cat"), Some(0));
    let sym_id: u32 = lex.intern("cat", EncodingMode::Symbol);
    assert_eq!(sym_id, 2);
    assert_eq!(lex.lookup("cat"), Some(2));
    assert_eq!(lex.lookup_with_mode("cat", EncodingMode::Text), Some(0));
    assert_eq!(lex.lookup_with_mode("cat", EncodingMode::Category), Some(1));
    assert_eq!(lex.lookup_with_mode("cat", EncodingMode::Symbol), Some(2));
    assert_eq!(lex.resolve(1), Some("cat"));
    assert_eq!(lex.resolve(99), None);
    assert_eq!(lex.get(2).unwrap().get_mode(), EncodingMode::Symbol);
    assert_eq!(lex.len(), 3);
    assert!(!lex.is_empty());
    assert!(lex.estimated_ram_bytes() > base_ram);
}

#[test]
fn lexicon_from_entries_validates_contiguity_and_uniqueness() {
    let valid_entries: Vec<LexiconEntry> = vec![
        LexiconEntry::new(0, "alpha".to_string(), EncodingMode::Symbol),
        LexiconEntry::new(1, "alpha".to_string(), EncodingMode::Text),
    ];
    let rebuilt: Lexicon = Lexicon::from_entries(valid_entries.clone()).unwrap();
    assert_eq!(rebuilt.get_entries(), &valid_entries);
    assert_eq!(rebuilt.lookup("alpha"), Some(0));
    let gap_entries: Vec<LexiconEntry> = vec![
        LexiconEntry::new(0, "alpha".to_string(), EncodingMode::Symbol),
        LexiconEntry::new(2, "beta".to_string(), EncodingMode::Symbol),
    ];
    assert!(matches!(
        Lexicon::from_entries(gap_entries),
        Err(EngramError::CorruptData(_))
    ));
    let dup_entries: Vec<LexiconEntry> = vec![
        LexiconEntry::new(0, "alpha".to_string(), EncodingMode::Symbol),
        LexiconEntry::new(1, "alpha".to_string(), EncodingMode::Symbol),
    ];
    assert!(matches!(
        Lexicon::from_entries(dup_entries),
        Err(EngramError::CorruptData(_))
    ));
}
