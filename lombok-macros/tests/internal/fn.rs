use super::*;

#[test]
#[should_panic(expected = "only supported for structs")]
fn expand_lombok_data_rejects_enum() {
    let input: DeriveInput = parse_quote! {
        enum NotAStruct {
            A,
        }
    };
    let _: proc_macro2::TokenStream = expand_lombok_data(&input, true, true, true);
}

#[test]
#[should_panic(expected = "Debug derive is not supported for unions")]
fn expand_custom_debug_rejects_union() {
    let input: DeriveInput = parse_quote! {
        union BadUnion {
            a: u8,
        }
    };
    let _: proc_macro2::TokenStream = expand_custom_debug(&input);
}

#[test]
#[should_panic(expected = "only supported for structs")]
fn expand_new_constructor_rejects_enum() {
    let input: DeriveInput = parse_quote! {
        enum NotAStruct {
            A,
        }
    };
    let _: proc_macro2::TokenStream = expand_new_constructor(&input, Visibility::Public);
}

#[test]
fn item_header_rejects_non_item_kind() {
    let parsed: Result<ItemHeader, Error> = parse2(quote! { fn invalid() {} });
    assert!(parsed.is_err());
}

#[test]
fn parse_new_visibility_ignores_unknown_ident_and_defaults_public() {
    let input: DeriveInput = parse_quote! {
        #[new(other)]
        struct UnknownVis;
    };
    assert_eq!(parse_new_visibility(&input), Visibility::Public);
}

#[test]
#[should_panic(expected = "Failed to parse visibility from group tokens")]
fn parse_new_visibility_rejects_multi_token_pub_group() {
    let input: DeriveInput = parse_quote! {
        #[new(pub(crate extra))]
        struct BadVis;
    };
    let _: Visibility = parse_new_visibility(&input);
}

#[test]
#[should_panic(expected = "Failed to parse visibility from group tokens")]
fn parse_new_visibility_rejects_unknown_pub_group() {
    let input: DeriveInput = parse_quote! {
        #[new(pub(unknown))]
        struct BadVis;
    };
    let _: Visibility = parse_new_visibility(&input);
}

#[test]
#[should_panic(expected = "Failed to parse visibility from group tokens")]
fn parse_new_visibility_rejects_unknown_grouped_vis() {
    let input: DeriveInput = parse_quote! {
        #[new((unknown))]
        struct BadVis;
    };
    let _: Visibility = parse_new_visibility(&input);
}

#[test]
fn parameter_type_token_classification_edge_cases() {
    assert_eq!(
        ParameterType::from_token_stream(&quote!(AsRef<str>)),
        ParameterType::AsRef
    );
    assert_eq!(
        ParameterType::from_token_stream(&quote!(Into<u64>)),
        ParameterType::Into
    );
    assert_eq!(
        ParameterType::from_token_stream(&quote!(AsMut<u32>)),
        ParameterType::AsMut
    );
    assert_eq!(
        ParameterType::from_token_stream(&quote!(Deref<Target = u32>)),
        ParameterType::Deref
    );
    assert_eq!(
        ParameterType::from_token_stream(&quote!(impl<u32>)),
        ParameterType::Direct
    );
    assert_eq!(
        ParameterType::from_token_stream(&quote!(CustomTrait<u32>)),
        ParameterType::Custom
    );
    assert_eq!(
        ParameterType::from_token_stream(&quote!(impl Into<u32>)),
        ParameterType::Direct
    );
    assert_eq!(
        ParameterType::from_token_stream(&quote!(crate::Bar<u32>)),
        ParameterType::Custom
    );
    assert_eq!(
        ParameterType::from_token_stream(&quote!(<u32>)),
        ParameterType::Custom
    );
    assert_eq!(
        ParameterType::from_token_stream(&quote!(a < b > c)),
        ParameterType::Custom
    );
    assert_eq!(
        ParameterType::from_token_stream(&quote!(foo < u32)),
        ParameterType::Direct
    );
    assert_eq!(
        ParameterType::from_token_stream(&quote!(u32)),
        ParameterType::Direct
    );
    assert_eq!(
        ParameterType::from_token_stream(&quote!(+ < u32 >)),
        ParameterType::Custom
    );
    assert_eq!(
        ParameterType::from_token_stream(&quote!((u32, u32))),
        ParameterType::Direct
    );
}

#[test]
fn collect_field_accessor_configs_ignores_multi_segment_attrs() {
    let input: DeriveInput = parse_quote! {
        struct MultiAttr {
            #[foo::bar(baz)]
            #[foo::qux]
            #[doc = "text"]
            x: u8,
        }
    };
    let Data::Struct(data_struct) = input.data else {
        panic!("expected struct");
    };
    let Fields::Named(named) = data_struct.fields else {
        panic!("expected named fields");
    };
    let field: &Field = named.named.first().unwrap();
    let cfg: FieldAccessorConfigs = collect_field_accessor_configs(&field.attrs, true, true, true);
    assert!(cfg.get_cfg.is_none());
    assert!(cfg.get_mut_cfg.is_none());
    assert!(cfg.set_cfg.is_none());
}

#[test]
fn expand_lombok_data_handles_unusual_option_and_result_paths() {
    let input: DeriveInput = parse_quote! {
        struct EdgePaths<'a> {
            #[get(type(deref))]
            a: custom::Option,
            #[get(type(deref))]
            b: custom::Option<'a>,
            #[get(type(deref))]
            c: custom::Result,
            #[get(type(deref))]
            d: custom::Result<'a, u32, u8>,
            #[get(type(deref))]
            e: custom::Result<u32>,
        }
    };
    let named_out: proc_macro2::TokenStream = expand_lombok_data(&input, true, false, false);
    assert!(!named_out.is_empty());
    let tuple_input: DeriveInput = parse_quote! {
        struct TupleEdgePaths<'a>(
            #[get(type(deref))] custom::Option,
            #[get(type(deref))] custom::Option<'a>,
            #[get(type(deref))] custom::Result,
            #[get(type(deref))] custom::Result<'a, u32, u8>,
            #[get(type(deref))] custom::Result<u32>,
        );
    };
    let tuple_out: proc_macro2::TokenStream = expand_lombok_data(&tuple_input, true, false, false);
    assert!(!tuple_out.is_empty());
}

#[test]
fn expand_lombok_data_covers_bare_attrs_cross_mode_and_type_normalization() {
    let bare_input: DeriveInput = parse_quote! {
        struct BareAndCross {
            #[get]
            #[get]
            #[get_mut]
            #[get_mut]
            #[set]
            #[set]
            #[get(pub)]
            #[get_mut(pub)]
            #[set(pub)]
            #[doc(hidden)]
            a: String,
        }
    };
    assert!(!expand_lombok_data(&bare_input, true, false, false).is_empty());
    assert!(!expand_lombok_data(&bare_input, false, true, false).is_empty());
    assert!(!expand_lombok_data(&bare_input, false, false, true).is_empty());
    let norm_input: DeriveInput = parse_quote! {
        struct NormTypes<'a> {
            ptr_bare: *const dyn Fn(),
            ref_bare: &'a dyn Fn(),
            ptr_pinned: *const (dyn Fn() + 'static),
            assoc_need: *const (dyn Iterator<Item = *const dyn Fn()> + 'static),
            assoc_clean: *const (dyn Iterator<Item = u8> + 'static),
            type_arg_need: *const (dyn PartialEq<*const dyn Fn()> + 'static),
            life_arg_need: *const (dyn BorrowWithLife<'static, *const dyn Fn()> + 'static),
            life_arg_clean: *const (dyn BorrowWithLife<'static, u8> + 'static),
            ref_path_need: &'a crate::boxed::Box<dyn Fn()>,
            tuple_ref_and_bare: (&'a dyn Fn(), *const dyn Fn(), fn()),
            array_need: [*const dyn Fn(); 1],
            slice_need: *const [*const dyn Fn()],
            plain_tuple: (u8, u8),
            plain_array: [u8; 1],
            plain_slice: &'static [u8],
            plain_ptr: *const u8,
            plain_fn: fn(),
        }
    };
    assert!(!expand_lombok_data(&norm_input, true, false, false).is_empty());
}
