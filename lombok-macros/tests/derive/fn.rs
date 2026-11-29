use super::*;

fn read_fn_rs() -> String {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/generate/fn.rs");
    read_to_string(&path).expect("generate/fn.rs is readable")
}

#[test]
fn new_uses_field_shorthand_initialisers() {
    let source: String = read_fn_rs();
    assert!(
        !source.contains("quote! { #original_name: #original_name }"),
        "New derive must emit the shorthand `Self {{ name }}`, not `Self {{ name: name }}`"
    );
}

#[test]
fn skipped_field_still_defaults_explicitly() {
    let source: String = read_fn_rs();
    assert!(
        source.contains("quote! { #original_name: Default::default() }"),
        "a #[new(skip)] field must be initialised with Default::default()"
    );
}

#[test]
fn new_constructor_is_usable() {
    let plain: NoSkip = NoSkip::new("hello".to_string(), 3);
    assert_eq!(plain.name, "hello");
    assert_eq!(plain.count, 3);
    let skipped: Skipped = Skipped::new("world".to_string());
    assert_eq!(skipped.name, "world");
    assert_eq!(skipped.schema, 0);
}

#[test]
fn data_custom_debug_and_display_header_parsing() {
    let mut item: FullDerived<i32> = FullDerived::new(7, "init".to_string());
    assert_eq!(item.get_id(), 7);
    assert_eq!(item.get_label().as_str(), "init");
    assert_eq!(item.get_value(), 0);
    assert!(item.secret.is_empty());
    item.set_id(9u16).set_label("updated");
    assert_eq!(item.get_id(), 9);
    assert_eq!(item.get_label().as_str(), "updated");
    let rendered: String = format!("{item}");
    assert!(!rendered.contains("secret"));
    assert!(rendered.contains("updated"));
    let mut tup: TupleDerived<i32> = TupleDerived::new(42, "a".to_string());
    assert_eq!(tup.get_0(), 42);
    assert!(tup.2.is_none());
    tup.set_1("b");
    assert_eq!(tup.get_1().as_str(), "b");
    let pretty: String = format!("{tup}");
    assert!(pretty.contains("TupleDerived"));
    assert!(pretty.contains("\"b\""));
}
