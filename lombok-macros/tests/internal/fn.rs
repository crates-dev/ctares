use super::*;

#[test]
#[should_panic(expected = "only supported for structs")]
fn expand_lombok_data_rejects_enum() {
    let input: DeriveInput = parse_quote! {
        enum NotAStruct {
            A,
        }
    };
    let _: TokenStream = expand_lombok_data(&input, true, true, true);
}

#[test]
#[should_panic(expected = "Debug derive is not supported for unions")]
fn expand_custom_debug_rejects_union() {
    let input: DeriveInput = parse_quote! {
        union BadUnion {
            a: u8,
        }
    };
    let _: TokenStream = expand_custom_debug(&input);
}

#[test]
#[should_panic(expected = "only supported for structs")]
fn expand_new_constructor_rejects_enum() {
    let input: DeriveInput = parse_quote! {
        enum NotAStruct {
            A,
        }
    };
    let _: TokenStream = expand_new_constructor(&input, Visibility::Public);
}

#[test]
fn item_header_rejects_non_item_kind() {
    let parsed: Result<ItemHeader, Error> = parse2(quote! { fn invalid() {} });
    assert!(parsed.is_err());
}

#[test]
fn parse_new_visibility_ignores_unknown_ident_and_defaults_public() {
    let input: DeriveInput = parse_quote! {
        #[new(other, foo, bar, baz)]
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
    let named_out: TokenStream = expand_lombok_data(&input, true, false, false);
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
    let tuple_out: TokenStream = expand_lombok_data(&tuple_input, true, false, false);
    assert!(!tuple_out.is_empty());
}

#[test]
fn expand_lombok_data_explicit_public_visibility_grammar_matches_default() {
    let visibility: Ident = Ident::new("pub", Span::call_site());
    let default_input: DeriveInput = parse_quote! { struct S { a: String } };
    let cases: [(TokenStream, bool, bool, bool); 5] = [
        (
            quote! { struct S { #[get(#visibility)] a: String } },
            true,
            false,
            false,
        ),
        (
            quote! { struct S { #[get(#visibility [x])] a: String } },
            true,
            false,
            false,
        ),
        (
            quote! { struct S { #[get((#visibility))] a: String } },
            true,
            false,
            false,
        ),
        (
            quote! { struct S { #[get_mut(#visibility)] a: String } },
            false,
            true,
            false,
        ),
        (
            quote! { struct S { #[set(#visibility)] a: String } },
            false,
            false,
            true,
        ),
    ];
    for (case, need_getter, need_getter_mut, need_setter) in cases {
        let input: DeriveInput = parse2(case).expect("accessor visibility fixture parses");
        assert!(input.attrs.is_empty());
        let actual: TokenStream =
            expand_lombok_data(&input, need_getter, need_getter_mut, need_setter);
        let expected: TokenStream =
            expand_lombok_data(&default_input, need_getter, need_getter_mut, need_setter);
        assert_eq!(actual.to_string(), expected.to_string());
    }
}

#[test]
fn expand_new_constructor_explicit_public_visibility_grammar_matches_default() {
    let visibility: Ident = Ident::new("pub", Span::call_site());
    let default_input: DeriveInput = parse_quote! { struct S { a: u8 } };
    let cases: [TokenStream; 3] = [
        quote! { #[new(#visibility)] struct S { a: u8 } },
        quote! { #[new(other, #visibility)] struct S { a: u8 } },
        quote! { #[new(#visibility[crate])] struct S { a: u8 } },
    ];
    for case in cases {
        let input: DeriveInput = parse2(case).expect("constructor visibility fixture parses");
        assert_eq!(parse_new_visibility(&input), Visibility::Public);
        let actual: TokenStream = expand_new_constructor(&input, Visibility::Public);
        let expected: TokenStream = expand_new_constructor(&default_input, Visibility::Public);
        assert_eq!(actual.to_string(), expected.to_string());
    }
}

#[test]
fn expand_lombok_data_covers_bare_attrs_cross_mode_and_type_normalization() {
    let visibility: Ident = Ident::new("pub", Span::call_site());
    let bare_input: DeriveInput = parse_quote! {
        struct BareAndCross {
            #[get]
            #[get]
            #[get_mut]
            #[get_mut]
            #[set]
            #[set]
            #[get(#visibility)]
            #[get_mut(#visibility)]
            #[set(#visibility)]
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
    let mut group_input: DeriveInput = parse_quote! {
        struct GroupNorm {
            g: u8,
        }
    };
    if let Data::Struct(ref mut s) = group_input.data
        && let Fields::Named(ref mut named) = s.fields
        && let Some(field) = named.named.first_mut()
    {
        field.ty = Type::Group(TypeGroup {
            attrs: Vec::new(),
            group_token: Default::default(),
            elem: Box::new(parse_quote!(*const dyn Fn())),
        });
    }
    assert!(!expand_lombok_data(&group_input, true, false, false).is_empty());
}

#[test]
fn item_header_covers_all_valid_shapes() {
    let cases: [TokenStream; 7] = [
        quote! { #[doc = "a"] pub(crate) struct S<T> where T: Copy { x: T } },
        quote! { pub struct Plain { x: u8 } },
        quote! { pub enum E { A } },
        quote! { union U { a: u8 } },
        quote! { struct TupWhere<T>(T) where T: Copy; },
        quote! { struct TupPlain(u8); },
        quote! { struct Unit; },
    ];
    for case in cases {
        let parsed: Result<ItemHeader, Error> = parse2(case);
        assert!(parsed.is_ok());
    }
}

#[test]
fn parse_new_visibility_covers_all_variants() {
    let visibility: Ident = Ident::new("pub", Span::call_site());
    let pub_bare: DeriveInput =
        parse2(quote! { #[new(#visibility)] struct A; }).expect("bare visibility fixture parses");
    assert_eq!(parse_new_visibility(&pub_bare), Visibility::Public);
    let pub_crate: DeriveInput = parse_quote! { #[new(pub(crate))] struct B; };
    assert_eq!(parse_new_visibility(&pub_crate), Visibility::PublicCrate);
    let pub_super: DeriveInput = parse_quote! { #[new(pub(super))] struct C; };
    assert_eq!(parse_new_visibility(&pub_super), Visibility::PublicSuper);
    let pub_bracket: DeriveInput = parse2(quote! { #[new(#visibility[x])] struct D; })
        .expect("bracket visibility fixture parses");
    assert_eq!(parse_new_visibility(&pub_bracket), Visibility::Public);
    let crate_kw: DeriveInput = parse_quote! { #[new(crate)] struct E; };
    assert_eq!(parse_new_visibility(&crate_kw), Visibility::PublicCrate);
    let super_kw: DeriveInput = parse_quote! { #[new(super)] struct F; };
    assert_eq!(parse_new_visibility(&super_kw), Visibility::PublicSuper);
    let priv_kw: DeriveInput = parse_quote! { #[new(private)] struct G; };
    assert_eq!(parse_new_visibility(&priv_kw), Visibility::Private);
    let grouped: DeriveInput = parse_quote! { #[new((private, 123))] struct H; };
    assert_eq!(parse_new_visibility(&grouped), Visibility::Private);
    let punct: DeriveInput = parse_quote! { #[new(+)] struct I; };
    assert_eq!(parse_new_visibility(&punct), Visibility::Public);
    let other_attr: DeriveInput = parse_quote! { #[doc = "x"] #[repr(C)] struct J; };
    assert_eq!(parse_new_visibility(&other_attr), Visibility::Public);
}

#[test]
fn expand_custom_debug_and_new_and_data_all_shapes() {
    let long_field: Ident = Ident::new(&"a".repeat(130), Span::call_site());
    let data_named: DeriveInput = parse_quote! {
        struct FullNamed {
            #[get(skip)]
            #[get_mut(skip)]
            #[set(skip)]
            skipped: u8,
            #[get(type(copy))]
            #[get_mut(pub(crate))]
            #[get_mut(pub(super))]
            #[set(type(Into<u64>))]
            num: u64,
            #[get(type(clone))]
            #[set(type(AsRef<str>))]
            text: String,
            #[set(type(u32))]
            direct_set: u32,
            #[get(type(deref))]
            opt_val: Option<u32>,
            #[get(type(deref))]
            res_val: Result<u32, String>,
            #[get(type(deref))]
            box_val: Box<u32>,
            #[get(type(deref))]
            rc_val: std::rc::Rc<u32>,
            #[get(type(deref))]
            arc_val: std::sync::Arc<u32>,
            #[get(type(deref))]
            custom_deref: MyRef,
            #[get(type(deref))]
            non_path_deref: (u8, u8),
            opt_default: Option<u32>,
            #[get(type(clone))]
            opt_clone: Option<u32>,
            #[get(type(copy))]
            opt_copy: Option<u32>,
            res_default: Result<u32, String>,
            #long_field: Option<u8>,
        }
    };
    assert!(!expand_lombok_data(&data_named, true, true, true).is_empty());
    let data_tuple: DeriveInput = parse_quote! {
        struct FullTuple(
            #[get(skip)] #[get_mut(skip)] #[set(skip)] u8,
            #[get(type(copy))] #[set(type(Into<u64>))] u64,
            #[get(type(clone))] #[set(type(AsRef<str>))] String,
            #[set(type(u32))] u32,
            #[get(type(deref))] Option<u32>,
            #[get(type(deref))] Result<u32, String>,
            #[get(type(deref))] Box<u32>,
            #[get(type(deref))] std::rc::Rc<u32>,
            #[get(type(deref))] std::sync::Arc<u32>,
            #[get(type(deref))] MyRef,
            #[get(type(deref))] (u8, u8),
            Option<u32>,
            #[get(type(clone))] Option<u32>,
            #[get(type(copy))] Option<u32>,
            Result<u32, String>,
        );
    };
    assert!(!expand_lombok_data(&data_tuple, true, true, true).is_empty());
    assert!(!expand_lombok_data(&data_tuple, false, true, false).is_empty());
    assert!(!expand_lombok_data(&data_tuple, false, false, true).is_empty());
    let data_unit: DeriveInput = parse_quote! { struct UnitData; };
    assert!(!expand_lombok_data(&data_unit, true, true, true).is_empty());
    let dbg_cases: [DeriveInput; 7] = [
        parse_quote! { struct D1 { a: u8, #[debug(skip)] b: u8, #[debug(other)] #[other(skip)] c: String } },
        parse_quote! { struct D2 { #[debug(skip)] a: u8 } },
        parse_quote! { struct D3(u8, #[debug(skip)] u8, String); },
        parse_quote! { struct D4(#[debug(skip)] u8); },
        parse_quote! { struct D5; },
        parse_quote! {
            enum DE {
                Named { a: u8, #[debug(skip)] b: u8, c: String },
                NamedAllSkip { #[debug(skip)] a: u8 },
                Unnamed(u8, #[debug(skip)] u8, String),
                UnnamedAllSkip(#[debug(skip)] u8),
                Unit,
            }
        },
        parse_quote! { struct D6 { #[other] a: u8 } },
    ];
    for dbg_case in dbg_cases {
        assert!(!expand_custom_debug(&dbg_case).is_empty());
    }
    let new_cases: [DeriveInput; 3] = [
        parse_quote! { struct N1 { a: u8, #[new(skip)] b: u8, #[new(other)] #[other(skip)] #[other] c: u8 } },
        parse_quote! { struct N2(u8, #[new(skip)] u8); },
        parse_quote! { struct N3; },
    ];
    for new_case in new_cases {
        assert!(!expand_new_constructor(&new_case, Visibility::Public).is_empty());
    }
    let mut stack_buf: StackFmtBuf = StackFmtBuf::new();
    let long_chunk: String = "a".repeat(130);
    let _: fmt::Result = Write::write_str(&mut stack_buf, &long_chunk);
    let _: fmt::Result = Write::write_str(&mut stack_buf, "extra");
    assert!(stack_buf.as_str().is_none());
}
