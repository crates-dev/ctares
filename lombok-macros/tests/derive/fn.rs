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

#[test]
fn individual_derives_visibilities_and_attr_parsing() {
    #[derive(Getter)]
    struct OnlyGetter {
        #[get(pub)]
        #[get(pub(crate))]
        #[doc = "documented"]
        #[rustfmt::skip]
        a: String,
        #[get(pub(crate))]
        b: String,
        #[get(pub(super))]
        c: String,
        #[get(private)]
        d: String,
        #[get(pub(self))]
        e: String,
        #[get(pub())]
        f: String,
        #[get(pub(in crate))]
        g: String,
        #[get(pub[x])]
        h: String,
        #[get((pub))]
        i: String,
        #[get(unknown_flag, type(reference))]
        j: String,
        #[get(type)]
        k: String,
        #[get(type[copy])]
        l: String,
        #[get(type())]
        m: String,
        #[get(type(a b))]
        n: String,
        #[doc(hidden)]
        o: String,
    }
    let og: OnlyGetter = OnlyGetter {
        a: "1".to_string(),
        b: "2".to_string(),
        c: "3".to_string(),
        d: "4".to_string(),
        e: "5".to_string(),
        f: "6".to_string(),
        g: "7".to_string(),
        h: "8".to_string(),
        i: "9".to_string(),
        j: "10".to_string(),
        k: "11".to_string(),
        l: "12".to_string(),
        m: "13".to_string(),
        n: "14".to_string(),
        o: "15".to_string(),
    };
    assert_eq!(og.get_a(), "1");
    assert_eq!(og.get_b(), "2");
    assert_eq!(og.get_c(), "3");
    assert_eq!(og.get_d(), "4");
    assert_eq!(og.get_e(), "5");
    assert_eq!(og.get_f(), "6");
    assert_eq!(og.get_g(), "7");
    assert_eq!(og.get_h(), "8");
    assert_eq!(og.get_i(), "9");
    assert_eq!(og.get_j(), "10");
    assert_eq!(og.get_k(), "11");
    assert_eq!(og.get_l(), "12");
    assert_eq!(og.get_m(), "13");
    assert_eq!(og.get_n(), "14");
    assert_eq!(og.get_o(), "15");
    #[derive(GetterMut)]
    struct OnlyGetterMut {
        #[get_mut(pub)]
        #[get_mut(pub(crate))]
        #[get_mut(type(ignored))]
        x: String,
        y: String,
        #[get_mut(pub(crate))]
        z: String,
        #[get_mut(pub(super))]
        w: String,
        #[get_mut(private)]
        p: String,
    }
    let mut ogm: OnlyGetterMut = OnlyGetterMut {
        x: String::new(),
        y: String::new(),
        z: String::new(),
        w: String::new(),
        p: String::new(),
    };
    ogm.get_mut_x().push('a');
    ogm.get_mut_y().push('b');
    ogm.get_mut_z().push('c');
    ogm.get_mut_w().push('d');
    ogm.get_mut_p().push('e');
    assert_eq!(
        format!("{}{}{}{}{}", ogm.x, ogm.y, ogm.z, ogm.w, ogm.p),
        "abcde"
    );
    trait CustomSetTrait<T> {}
    #[derive(Clone, Copy)]
    struct WrapU32(u32);
    impl AsMut<u32> for WrapU32 {
        fn as_mut(&mut self) -> &mut u32 {
            &mut self.0
        }
    }
    impl Deref for WrapU32 {
        type Target = u32;

        fn deref(&self) -> &Self::Target {
            &self.0
        }
    }
    impl CustomSetTrait<u32> for WrapU32 {}
    #[derive(Setter)]
    struct OnlySetter {
        #[set(pub)]
        #[set(pub(crate))]
        a: String,
        b: String,
        #[set(type(AsMut<u32> + Into<WrapU32>))]
        c: WrapU32,
        #[set(type(Deref<Target = u32> + Into<WrapU32>))]
        d: WrapU32,
        #[set(type(CustomSetTrait<u32> + Into<WrapU32>))]
        e: WrapU32,
        #[set(type(u32))]
        f: u32,
        #[set(type((u8, u8)))]
        g: (u8, u8),
    }
    let mut os: OnlySetter = OnlySetter {
        a: String::new(),
        b: String::new(),
        c: WrapU32(0),
        d: WrapU32(0),
        e: WrapU32(0),
        f: 0,
        g: (0, 0),
    };
    os.set_a("1".to_string())
        .set_b("2".to_string())
        .set_c(WrapU32(3))
        .set_d(WrapU32(4))
        .set_e(WrapU32(5))
        .set_f(6)
        .set_g((7, 8));
    assert_eq!(os.a, "1");
    assert_eq!(os.b, "2");
    assert_eq!(os.c.0 + os.d.0 + os.e.0 + os.f, 18);
    assert_eq!(os.g, (7, 8));
}

#[test]
fn new_visibility_variants_and_unit_structs() {
    #[derive(Data, CustomDebug, New)]
    struct UnitAll;
    let unit: UnitAll = UnitAll::new();
    assert_eq!(format!("{unit:?}"), "UnitAll");
    #[derive(New)]
    #[new(pub)]
    struct NPub {
        a: u8,
    }
    #[derive(New)]
    #[new(pub(crate))]
    struct NPubCrate {
        a: u8,
    }
    #[derive(New)]
    #[new(pub(super))]
    struct NPubSuper {
        a: u8,
    }
    #[derive(New)]
    #[new(private)]
    struct NPriv {
        a: u8,
    }
    #[derive(New)]
    #[new(crate)]
    struct NCrate {
        a: u8,
    }
    #[derive(New)]
    #[new(super)]
    struct NSuper {
        a: u8,
    }
    #[derive(New)]
    #[new(other, pub)]
    struct NOtherPub {
        #[new(other)]
        #[doc = "doc"]
        a: u8,
    }
    #[derive(New)]
    #[new((, crate))]
    struct NGroupCrate {
        a: u8,
    }
    #[derive(New)]
    #[new(pub[crate])]
    struct NPubBracket {
        a: u8,
    }
    #[derive(New)]
    #[new()]
    struct NEmpty {
        a: u8,
    }
    #[derive(New)]
    #[repr(C)]
    #[doc = "outer"]
    struct NDocOnly {
        a: u8,
    }
    assert_eq!(NPub::new(1).a, 1);
    assert_eq!(NPubCrate::new(2).a, 2);
    assert_eq!(NPubSuper::new(3).a, 3);
    assert_eq!(NPriv::new(4).a, 4);
    assert_eq!(NCrate::new(5).a, 5);
    assert_eq!(NSuper::new(6).a, 6);
    assert_eq!(NOtherPub::new(7).a, 7);
    assert_eq!(NGroupCrate::new(8).a, 8);
    assert_eq!(NPubBracket::new(9).a, 9);
    assert_eq!(NEmpty::new(10).a, 10);
    assert_eq!(NDocOnly::new(11).a, 11);
}

#[test]
fn display_header_parsing_and_custom_debug_all_shapes() {
    #[derive(Debug, DisplayDebug)]
    #[repr(C)]
    struct PrivDisp {
        x: u8,
    }
    #[derive(Debug, DisplayDebug)]
    pub(crate) struct CrateTupleDisp(u8);
    #[derive(Debug, DisplayDebug)]
    enum DispEnum {
        One,
    }
    #[derive(DisplayDebug)]
    union DispUnion {
        x: u8,
    }
    impl Debug for DispUnion {
        fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
            f.write_str("DispUnion")
        }
    }
    let pd: PrivDisp = PrivDisp { x: 1 };
    let ctd: CrateTupleDisp = CrateTupleDisp(2);
    let de: DispEnum = DispEnum::One;
    let du: DispUnion = DispUnion { x: 3 };
    assert!(format!("{pd}").contains("PrivDisp"));
    assert!(format!("{pd:#}").contains("PrivDisp"));
    assert!(format!("{ctd}").contains("CrateTupleDisp"));
    assert_eq!(ctd.0, 2);
    assert_eq!(format!("{de}"), "One");
    assert_eq!(format!("{du}"), "DispUnion");
    assert_eq!(unsafe { du.x }, 3);
    #[derive(CustomDebug)]
    struct AllSkippedNamed {
        #[debug((skip))]
        _a: u8,
    }
    #[derive(CustomDebug)]
    struct KeptAttrNamed {
        #[debug((keep))]
        #[debug(keep)]
        #[doc = "doc"]
        a: u8,
        b: u8,
    }
    #[derive(CustomDebug)]
    struct AllSkippedTuple(#[debug(skip)] u8);
    #[derive(CustomDebug)]
    enum DebugEnum {
        Named {
            a: u8,
            #[debug(skip)]
            _secret: u8,
            b: u8,
        },
        NamedAllSkip {
            #[debug(skip)]
            _only: u8,
        },
        Tuple(u8, #[debug(skip)] u8, u8),
        TupleAllSkip(#[debug(skip)] u8),
        Unit,
    }
    let asn: AllSkippedNamed = AllSkippedNamed { _a: 1 };
    let kan: KeptAttrNamed = KeptAttrNamed { a: 1, b: 2 };
    let ast: AllSkippedTuple = AllSkippedTuple(1);
    let en1: DebugEnum = DebugEnum::Named {
        a: 1,
        _secret: 9,
        b: 2,
    };
    let en2: DebugEnum = DebugEnum::NamedAllSkip { _only: 3 };
    let en3: DebugEnum = DebugEnum::Tuple(4, 9, 5);
    let en4: DebugEnum = DebugEnum::TupleAllSkip(6);
    let en5: DebugEnum = DebugEnum::Unit;
    assert_eq!(format!("{asn:?}"), "AllSkippedNamed");
    assert_eq!(format!("{kan:?}"), "KeptAttrNamed { a: 1, b: 2 }");
    assert!(format!("{kan:#?}").contains("a: 1"));
    assert_eq!(format!("{ast:?}"), "AllSkippedTuple");
    assert_eq!(ast.0, 1);
    assert_eq!(format!("{en1:?}"), "Named { a: 1, b: 2 }");
    assert!(format!("{en1:#?}").contains("b: 2"));
    assert_eq!(format!("{en2:?}"), "NamedAllSkip");
    assert_eq!(format!("{en3:?}"), "Tuple(4, 5)");
    assert!(format!("{en3:#?}").contains("5"));
    assert_eq!(format!("{en4:?}"), "TupleAllSkip");
    assert_eq!(format!("{en5:?}"), "Unit");
}

#[test]
fn getter_return_modes_option_result_smart_ptrs_and_long_names() {
    mod one_arg_result {
        use super::*;

        pub(super) type Result<T> = result::Result<T, u8>;
    }
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    struct SelfDeref(u32);
    impl Deref for SelfDeref {
        type Target = SelfDeref;

        fn deref(&self) -> &Self::Target {
            self
        }
    }
    #[derive(Clone, Data)]
    struct NamedModes {
        #[get(pub)]
        opt_ref: Option<u32>,
        #[get(type(clone))]
        opt_clone: Option<u32>,
        #[get(type(copy))]
        opt_copy: Option<u32>,
        #[get(type(deref))]
        opt_deref: Option<u32>,
        #[get(pub)]
        res_ref: Result<String, u32>,
        #[get(type(clone))]
        res_clone: Result<String, u32>,
        #[get(type(copy))]
        res_copy: Result<u32, u32>,
        #[get(type(deref))]
        res_deref: Result<String, u32>,
        #[get(type(deref))]
        boxed: Box<u32>,
        #[get(type(deref))]
        rc_val: Rc<String>,
        #[get(type(deref))]
        arc_val: Arc<String>,
        #[get(type(deref))]
        self_deref: SelfDeref,
        #[get(type(deref))]
        single_res: one_arg_result::Result<u32>,
        #[get(pub)]
        aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa:
            Option<u8>,
    }
    let nm: NamedModes = NamedModes {
        opt_ref: Some(1),
        opt_clone: Some(2),
        opt_copy: Some(3),
        opt_deref: Some(4),
        res_ref: Ok("a".to_string()),
        res_clone: Ok("b".to_string()),
        res_copy: Ok(5),
        res_deref: Ok("c".to_string()),
        boxed: Box::new(6),
        rc_val: Rc::new("rc".to_string()),
        arc_val: Arc::new("arc".to_string()),
        self_deref: SelfDeref(99),
        single_res: Ok(8),
        aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: Some(11),
    };
    assert_eq!(nm.get_opt_ref(), 1);
    assert_eq!(*nm.try_get_opt_ref(), Some(1));
    assert_eq!(nm.get_opt_clone(), Some(2));
    assert_eq!(nm.try_get_opt_clone(), Some(2));
    assert_eq!(nm.get_opt_copy(), Some(3));
    assert_eq!(nm.try_get_opt_copy(), Some(3));
    assert_eq!(nm.get_opt_deref(), 4);
    assert_eq!(nm.try_get_opt_deref(), Some(&4));
    assert_eq!(nm.get_res_ref(), "a");
    assert_eq!(*nm.try_get_res_ref(), Ok("a".to_string()));
    assert_eq!(nm.get_res_clone(), Ok("b".to_string()));
    assert_eq!(nm.try_get_res_clone(), Ok("b".to_string()));
    assert_eq!(nm.get_res_copy(), Ok(5));
    assert_eq!(nm.try_get_res_copy(), Ok(5));
    assert_eq!(nm.get_res_deref(), "c");
    assert_eq!(nm.try_get_res_deref(), Ok(&"c".to_string()));
    assert_eq!(nm.get_boxed(), 6);
    assert_eq!(nm.get_rc_val(), "rc");
    assert_eq!(nm.get_arc_val(), "arc");
    assert_eq!(nm.get_self_deref(), SelfDeref(99));
    assert_eq!(nm.get_single_res(), 8);
    assert_eq!(nm.get_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(), 11);
    assert_eq!(*nm.try_get_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(), Some(11));
    #[derive(Clone, Data)]
    struct TupleModes(
        #[get(pub)] Option<u32>,
        #[get(type(clone))] Option<u32>,
        #[get(type(copy))] Option<u32>,
        #[get(type(deref))] Option<u32>,
        #[get(pub)] Result<String, u32>,
        #[get(type(clone))] Result<String, u32>,
        #[get(type(copy))] Result<u32, u32>,
        #[get(type(deref))] Result<String, u32>,
        #[get(type(deref))] u32,
        #[get(type(deref))] one_arg_result::Result<u32>,
        #[get(skip)]
        #[get_mut(skip)]
        #[set(skip)]
        u8,
        #[get(type(copy))] u8,
        #[get(type(deref))] (u8, u8),
    );
    let mut tm: TupleModes = TupleModes(
        Some(1),
        Some(2),
        Some(3),
        Some(4),
        Ok("x".to_string()),
        Ok("y".to_string()),
        Ok(5),
        Ok("z".to_string()),
        6,
        Ok(7),
        8,
        9,
        (1, 2),
    );
    assert_eq!(tm.get_0(), 1);
    assert_eq!(*tm.try_get_0(), Some(1));
    assert_eq!(tm.get_1(), Some(2));
    assert_eq!(tm.try_get_1(), Some(2));
    assert_eq!(tm.get_2(), Some(3));
    assert_eq!(tm.try_get_2(), Some(3));
    assert_eq!(tm.get_3(), 4);
    assert_eq!(tm.try_get_3(), Some(&4));
    assert_eq!(tm.get_4(), "x");
    assert_eq!(*tm.try_get_4(), Ok("x".to_string()));
    assert_eq!(tm.get_5(), Ok("y".to_string()));
    assert_eq!(tm.try_get_5(), Ok("y".to_string()));
    assert_eq!(tm.get_6(), Ok(5));
    assert_eq!(tm.try_get_6(), Ok(5));
    assert_eq!(tm.get_7(), "z");
    assert_eq!(tm.try_get_7(), Ok(&"z".to_string()));
    assert_eq!(tm.get_8(), 6);
    assert_eq!(tm.get_9(), 7);
    assert_eq!(tm.10, 8);
    assert_eq!(tm.get_11(), 9);
    *tm.get_mut_11() = 10;
    assert_eq!(tm.get_11(), 10);
    assert_eq!(tm.get_12(), (1, 2));
    #[derive(Data)]
    struct TuplePartialSkip(#[get(skip)] u8, #[get_mut(skip)] u8, #[set(skip)] u8);
    let mut tps: TuplePartialSkip = TuplePartialSkip(1, 2, 3);
    *tps.get_mut_0() = 4;
    tps.set_1(5);
    assert_eq!(*tps.get_1(), 5);
    assert_eq!(*tps.get_2(), 3);
    #[derive(Setter)]
    struct TupleOnlySetter(u8);
    let mut tos: TupleOnlySetter = TupleOnlySetter(0);
    tos.set_0(42);
    assert_eq!(tos.0, 42);
}

#[test]
fn type_normalization_covers_macro_group_type() {
    macro_rules! define_grouped_getter {
        ($t:ty) => {
            #[derive(Getter)]
            struct GroupedGetter {
                grouped: $t,
            }
            let noop: fn() = || {};
            let gg: GroupedGetter = GroupedGetter {
                grouped: &noop as &dyn Fn() as *const dyn Fn(),
            };
            let _: &*const (dyn Fn() + 'static) = gg.get_grouped();
        };
    }
    define_grouped_getter!(*const dyn Fn());
}

#[test]
fn custom_debug_fast_path_matches_std_debug_for_all_types() {
    #[derive(New)]
    #[new(other)]
    struct NewUnknownIdent;
    let _: NewUnknownIdent = NewUnknownIdent::new();
    #[derive(CustomDebug)]
    struct FastDbg {
        id: u32,
        plain: String,
        escaped: String,
        long_text: String,
        flag_t: bool,
        flag_f: bool,
        opt_some: Option<String>,
        opt_none: Option<u32>,
        slice_ref: &'static str,
    }
    let long_s: String = "x".repeat(300);
    let item: FastDbg = FastDbg {
        id: 255,
        plain: String::from("hello world"),
        escaped: String::from("a\"b\\c\nd"),
        long_text: long_s.clone(),
        flag_t: true,
        flag_f: false,
        opt_some: Some(String::from("ok")),
        opt_none: None,
        slice_ref: "static-str",
    };
    let expected: String = format!(
        "FastDbg {{ id: 255, plain: \"hello world\", escaped: \"a\\\"b\\\\c\\nd\", long_text: \"{long_s}\", flag_t: true, flag_f: false, opt_some: Some(\"ok\"), opt_none: None, slice_ref: \"static-str\" }}"
    );
    assert_eq!(format!("{item:?}"), expected);
    assert!(format!("{item:x?}").contains("id: ff"));
    assert!(format!("{item:#?}").contains('\n'));
}
