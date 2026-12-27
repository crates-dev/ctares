use super::*;

#[test]
fn test_dotenv_parsing_quotes_and_interpolation() {
    let raw: &str = "\n# app settings\nexport APP_HOST=127.0.0.1\nAPP_PORT=8080 # inline comment\nAPP_URL=\"http://${APP_HOST}:${APP_PORT}/api\"\nAPP_SINGLE='${APP_HOST}'\nAPP_ENABLED=yes\nAPP_TIMEOUT=15s\nAPP_ORIGINS=a.test, b.test , c.test\nAPP_SECRET=super-secret-value\n";
    let cfg: EnvConfig = EnvConfig::from_dotenv_str(raw).unwrap().with_prefix("APP_");
    assert_eq!(cfg.get("HOST"), Some("127.0.0.1"));
    assert_eq!(cfg.parse_or::<u16>("PORT", 3000).unwrap(), 8080);
    assert_eq!(cfg.get("URL"), Some("http://127.0.0.1:8080/api"));
    assert_eq!(cfg.get("SINGLE"), Some("${APP_HOST}"));
    assert!(cfg.get_bool_or("ENABLED", false).unwrap());
    assert_eq!(
        cfg.get_duration_or("TIMEOUT", Duration::from_secs(1))
            .unwrap(),
        Duration::from_secs(15)
    );
    assert_eq!(cfg.get_list("ORIGINS"), vec!["a.test", "b.test", "c.test"]);
    let secret: SecretString = cfg.require_secret("SECRET").unwrap();
    assert_eq!(secret.expose(), "super-secret-value");
    assert_eq!(format!("{secret:?}"), "[REDACTED]");
    assert_eq!(format!("{secret}"), "[REDACTED]");
    assert!(cfg.require("NON_EXISTENT").is_err());
}

#[test]
fn test_dotenv_syntax_errors() {
    assert!(DotenvParser::parse_dotenv("NO_EQUALS_SIGN").is_err());
    assert!(DotenvParser::parse_dotenv("123BAD=val").is_err());
    assert!(DotenvParser::parse_dotenv("KEY=\"unclosed").is_err());
    assert!(DotenvParser::parse_dotenv("KEY='unclosed").is_err());
    assert!(DotenvParser::parse_dotenv("KEY=\"trailing\\").is_err());
    assert!(DotenvParser::parse_dotenv("export   ").is_err());
    assert!(DotenvParser::parse_dotenv("FOO BAR=baz").is_err());
    assert!(DotenvParser::parse_dotenv("FOO BAR").is_err());
    assert!(DotenvParser::parse_dotenv("FOO   ").is_err());
    assert!(DotenvParser::parse_dotenv("123NOEQ").is_err());
}

#[test]
fn test_dotenv_comprehensive_coverage() {
    let empty: EnvConfig = EnvConfig::new();
    assert!(empty.is_empty());
    assert_eq!(empty.len(), 0);
    assert_eq!(empty.get("ANY"), None);
    assert_eq!(empty.get_or("ANY", "fb"), "fb");
    assert_eq!(empty.parse_or::<u32>("ANY", 42).unwrap(), 42);
    assert!(empty.get_bool_or("ANY", true).unwrap());
    assert_eq!(
        empty
            .get_duration_or("ANY", Duration::from_secs(7))
            .unwrap(),
        Duration::from_secs(7)
    );
    assert!(empty.get_list("ANY").is_empty());
    let proc_env: EnvConfig = EnvConfig::from_process_env();
    assert!(!proc_env.is_empty());
    let mut manual: EnvConfig = EnvConfig::new();
    manual.set("FIRST", "1");
    manual.set("FIRST", "2");
    assert_eq!(manual.get("FIRST"), Some("2"));
    assert_eq!(manual.get("MISSING_UNPREFIXED"), None);
    let mut i: usize = 0;
    while i < 40 {
        let key: String = format!("APP_K{i:02}");
        let val: String = format!("v{i}");
        manual.set(key, val);
        i += 1;
    }
    let mut j: usize = 0;
    while j < 40 {
        let key: String = format!("APP_K{j:02}");
        let val: String = format!("v{j}");
        assert_eq!(manual.get(&key), Some(val.as_str()));
        j += 1;
    }
    manual.set("APP_LONG_KEY_DIFFERENT_LEN", "ok");
    let prefixed: EnvConfig = manual.with_prefix("APP_");
    let mut p: usize = 0;
    while p < 40 {
        let suffix: String = format!("K{p:02}");
        let expected: String = format!("v{p}");
        assert_eq!(prefixed.get(&suffix), Some(expected.as_str()));
        let missing_same_len: String = format!("Z{p:02}");
        assert_eq!(prefixed.get(&missing_same_len), None);
        p += 1;
    }
    assert_eq!(prefixed.get("LONG_KEY_DIFFERENT_LEN"), Some("ok"));
    assert_eq!(prefixed.get("SHORT"), None);
    let temp_path: PathBuf = temp_dir().join(format!("dotenv_typed_cov_{}.env", process::id()));
    let file_content: &str = concat!(
        "FIRST_EMPTY_BUCKET=$UNSET_VAR\r\n",
        "  export   HOST = 127.0.0.1   \n",
        "_UNDER=ok\n",
        "env=not_export\n",
        "e=1\n",
        "PLAIN_DQ=\"hello\"\n",
        "ESC_ONLY=\"\\na\\rb\\tc\\\"d\\\\e\\xf\\é\"\n",
        "ESC_DOLLAR=\"\\n\\$HOST ${HOST} $HOST $_UNDER $MISSING ${MISSING} ${UNCLOSED $123 $HOST-end $\"\n",
        "ESC_END=\"a\\n\"\n",
        "SQ_EMPTY=''\n",
        "EMPTY_VAL=\n",
        "INLINE_HASH=foo#bar\n",
        "INLINE_ONLY= # comment\n",
        "UTF8_END=café\n",
        "VAL_SPACES=   spaced   \n",
        "B_ONE=1\n",
        "B_TRUE=TRUE\n",
        "B_ON=on\n",
        "B_ZERO=0\n",
        "B_FALSE=False\n",
        "B_NO=no\n",
        "B_OFF=OFF\n",
        "B_BAD=maybe\n",
        "B_WS=   \n",
        "D_MS=250ms\n",
        "D_S=3s\n",
        "D_M=2m\n",
        "D_H=1h\n",
        "D_RAW=500\n",
        "D_BAD=invalid\n",
        "D_WS=   \n",
        "N_BAD=not_a_number\n",
        "DUP=first\n",
        "DUP=second\n",
    );
    write(&temp_path, file_content).unwrap();
    let mut from_file: EnvConfig = EnvConfig::new();
    let merge_res: Result<&mut EnvConfig, EnvError> = from_file.merge_dotenv_file(&temp_path);
    let _: io::Result<()> = remove_file(&temp_path);
    assert!(merge_res.is_ok());
    assert_eq!(from_file.get("HOST"), Some("127.0.0.1"));
    assert_eq!(from_file.get("_UNDER"), Some("ok"));
    assert_eq!(from_file.get("env"), Some("not_export"));
    assert_eq!(from_file.get("e"), Some("1"));
    assert_eq!(from_file.get("PLAIN_DQ"), Some("hello"));
    assert_eq!(from_file.get("ESC_ONLY"), Some("\na\rb\tc\"d\\exfé"));
    assert_eq!(
        from_file.get("ESC_DOLLAR"),
        Some("\n\\127.0.0.1 127.0.0.1 127.0.0.1 ok   ${UNCLOSED $123 127.0.0.1-end $")
    );
    assert_eq!(from_file.get("ESC_END"), Some("a\n"));
    assert_eq!(from_file.get("SQ_EMPTY"), Some(""));
    assert_eq!(from_file.get("EMPTY_VAL"), Some(""));
    assert_eq!(from_file.get("INLINE_HASH"), Some("foo#bar"));
    assert_eq!(from_file.get("INLINE_ONLY"), Some("# comment"));
    assert_eq!(from_file.get("UTF8_END"), Some("café"));
    assert_eq!(from_file.get("VAL_SPACES"), Some("spaced"));
    assert_eq!(from_file.get("DUP"), Some("second"));
    assert_eq!(from_file.get_or("HOST", "fb"), "127.0.0.1");
    assert_eq!(from_file.get_or("EMPTY_VAL", "fb"), "fb");
    assert!(from_file.require("EMPTY_VAL").is_err());
    assert_eq!(from_file.parse_or::<u32>("EMPTY_VAL", 9).unwrap(), 9);
    assert!(from_file.parse_or::<u32>("N_BAD", 9).is_err());
    assert!(from_file.get_bool_or("B_ONE", false).unwrap());
    assert!(from_file.get_bool_or("B_TRUE", false).unwrap());
    assert!(from_file.get_bool_or("B_ON", false).unwrap());
    assert!(!from_file.get_bool_or("B_ZERO", true).unwrap());
    assert!(!from_file.get_bool_or("B_FALSE", true).unwrap());
    assert!(!from_file.get_bool_or("B_NO", true).unwrap());
    assert!(!from_file.get_bool_or("B_OFF", true).unwrap());
    assert!(from_file.get_bool_or("B_WS", true).unwrap());
    assert!(from_file.get_bool_or("B_BAD", false).is_err());
    assert_eq!(
        from_file
            .get_duration_or("D_MS", Duration::from_secs(0))
            .unwrap(),
        Duration::from_millis(250)
    );
    assert_eq!(
        from_file
            .get_duration_or("D_S", Duration::from_secs(0))
            .unwrap(),
        Duration::from_secs(3)
    );
    assert_eq!(
        from_file
            .get_duration_or("D_M", Duration::from_secs(0))
            .unwrap(),
        Duration::from_secs(120)
    );
    assert_eq!(
        from_file
            .get_duration_or("D_H", Duration::from_secs(0))
            .unwrap(),
        Duration::from_secs(3600)
    );
    assert_eq!(
        from_file
            .get_duration_or("D_RAW", Duration::from_secs(0))
            .unwrap(),
        Duration::from_millis(500)
    );
    assert_eq!(
        from_file
            .get_duration_or("D_WS", Duration::from_secs(4))
            .unwrap(),
        Duration::from_secs(4)
    );
    assert!(
        from_file
            .get_duration_or("D_BAD", Duration::from_secs(0))
            .is_err()
    );
    let io_err: EnvError = from_file.merge_dotenv_file(&temp_path).unwrap_err();
    let missing_err: EnvError = from_file.require("ABSENT").unwrap_err();
    let parse_err: EnvError = from_file.parse_or::<u32>("N_BAD", 0).unwrap_err();
    let syntax_err: EnvError = DotenvParser::parse_dotenv("NO_EQ").unwrap_err();
    assert!(format!("{io_err}").starts_with("failed to read .env file: "));
    assert!(format!("{missing_err}").contains("ABSENT"));
    assert!(format!("{parse_err}").contains("N_BAD"));
    assert!(format!("{syntax_err}").contains("line 1"));
    let parsed_map: BTreeMap<String, String> = DotenvParser::parse_dotenv("A=1\nB=$A\n").unwrap();
    assert_eq!(parsed_map.get("B").map(String::as_str), Some("1"));
    let mut big_doc: String = String::new();
    let mut k: usize = 0;
    while k < 30 {
        big_doc.push_str(&format!("VAR_{k}=val_{k}\n"));
        k += 1;
    }
    let mut m: usize = 0;
    while m < 30 {
        big_doc.push_str(&format!("REF_{m}=${{VAR_{m}}}\n"));
        m += 1;
    }
    let big_cfg: EnvConfig = EnvConfig::from_dotenv_str(&big_doc).unwrap();
    assert_eq!(big_cfg.get("REF_29"), Some("val_29"));
    let empty_secret: SecretString = SecretString::new("");
    assert!(empty_secret.is_empty());
    assert_eq!(empty_secret.len(), 0);
    let non_empty_secret: SecretString = SecretString::new("abc");
    assert!(!non_empty_secret.is_empty());
    assert_eq!(non_empty_secret.len(), 3);
    let mut mid_doc: String = String::new();
    let mut u: usize = 0;
    while u < 18 {
        mid_doc.push_str(&format!("PFX_AA_{u:02}=val_{u}\n"));
        u += 1;
    }
    mid_doc.push_str("PFX_BB_00=coll_lo\n");
    mid_doc.push_str("PFX_BB_17=coll_hi\n");
    mid_doc.push_str("OTH_AA_17=other_pfx\n");
    mid_doc.push_str("PFX_A=one\n");
    mid_doc.push_str("PFX_=exact_prefix\n");
    mid_doc.push_str("X=single_char_prefix\n");
    mid_doc.push_str("PFX_AA_17=updated_17\n");
    mid_doc.push_str("UNQUOTED_DOLLAR=prefix_${PFX_A}_1234567890_tail\n");
    mid_doc.push_str("DQ_LONG_ESC=\"1234567890\\n${PFX_A}_trailing_text\"\n");
    let mid_cfg: EnvConfig = EnvConfig::from_dotenv_str(&mid_doc).unwrap();
    assert_eq!(mid_cfg.get(""), None);
    assert_eq!(mid_cfg.get("PFX_AA_17"), Some("updated_17"));
    assert_eq!(mid_cfg.get("PFX_BB_00"), Some("coll_lo"));
    assert_eq!(mid_cfg.get("PFX_BB_17"), Some("coll_hi"));
    assert_eq!(mid_cfg.get("PFX_CC_00"), None);
    assert_eq!(mid_cfg.get("PFX_CC_17"), None);
    assert_eq!(
        mid_cfg.get("UNQUOTED_DOLLAR"),
        Some("prefix_one_1234567890_tail")
    );
    assert_eq!(
        mid_cfg.get("DQ_LONG_ESC"),
        Some("1234567890\none_trailing_text")
    );
    let mid_prefixed: EnvConfig = mid_cfg.clone().with_prefix("PFX_");
    assert_eq!(mid_prefixed.get("AA_17"), Some("updated_17"));
    assert_eq!(mid_prefixed.get("BB_00"), Some("coll_lo"));
    assert_eq!(mid_prefixed.get("BB_17"), Some("coll_hi"));
    assert_eq!(mid_prefixed.get("CC_17"), None);
    assert_eq!(mid_prefixed.get("AA10"), None);
    assert_eq!(mid_prefixed.get("AA07"), None);
    assert_eq!(mid_prefixed.get("A"), Some("one"));
    assert_eq!(mid_prefixed.get(""), Some("exact_prefix"));
    let other_prefixed: EnvConfig = mid_cfg.clone().with_prefix("OTH_");
    assert_eq!(other_prefixed.get("AA_17"), Some("other_pfx"));
    assert_eq!(other_prefixed.get("AA_00"), None);
    let single_char_pfx: EnvConfig = mid_cfg.with_prefix("X");
    assert_eq!(single_char_pfx.get(""), Some("single_char_prefix"));
    let edge_doc: &str = concat!(
        "B_BAD1=x\n",
        "B_BAD2=xx\n",
        "B_BAD3=foo\n",
        "B_BAD4=abcd\n",
        "B_BAD5=falsx\n",
        "B_BAD5B=xxxxx\n",
        "B_LEAD=\"  true  \"\n",
        "D_EMPTY_S=s\n",
        "D_EMPTY_MS=ms\n",
        "D_OVERFLOW=99999999999999999999999999999s\n",
        "LIST_GAPS= a , , b , \n",
    );
    let edge_cfg: EnvConfig = EnvConfig::from_dotenv_str(edge_doc).unwrap();
    assert!(edge_cfg.get_bool_or("B_BAD1", false).is_err());
    assert!(edge_cfg.get_bool_or("B_BAD2", false).is_err());
    assert!(edge_cfg.get_bool_or("B_BAD3", false).is_err());
    assert!(edge_cfg.get_bool_or("B_BAD4", false).is_err());
    assert!(edge_cfg.get_bool_or("B_BAD5", false).is_err());
    assert!(edge_cfg.get_bool_or("B_BAD5B", false).is_err());
    assert!(edge_cfg.get_bool_or("B_LEAD", false).unwrap());
    assert!(
        edge_cfg
            .get_duration_or("D_EMPTY_S", Duration::from_secs(0))
            .is_err()
    );
    assert!(
        edge_cfg
            .get_duration_or("D_EMPTY_MS", Duration::from_secs(0))
            .is_err()
    );
    assert!(
        edge_cfg
            .get_duration_or("D_OVERFLOW", Duration::from_secs(0))
            .is_err()
    );
    assert_eq!(edge_cfg.get_list("LIST_GAPS"), vec!["a", "b"]);
    let mut big_heap_cfg: EnvConfig = EnvConfig::new();
    let long_prefix: &str = "VERY_LONG_HEAP_PREFIX_OVER_24_BYTES_";
    let long_suffix: &str = "AND_A_VERY_LONG_KEY_NAME_EXCEEDING_64_BYTES_TOTAL";
    let long_full: String = format!("{long_prefix}{long_suffix}");
    let mut h_idx: usize = 0;
    while h_idx < 36 {
        big_heap_cfg.set(format!("H_{h_idx}"), format!("hv_{h_idx}"));
        h_idx += 1;
    }
    big_heap_cfg.set(&long_full, "found_long");
    assert_eq!(big_heap_cfg.get(""), None);
    let big_prefixed: EnvConfig = big_heap_cfg.with_prefix(long_prefix);
    assert_eq!(big_prefixed.get(long_suffix), Some("found_long"));
    assert_eq!(
        big_prefixed.get("MISSING_LONG_SUFFIX_OVER_64_BYTES_TOTAL_CHECK"),
        None
    );
    let mut heap_ref_doc: String = String::new();
    let mut r_idx: usize = 0;
    while r_idx < 36 {
        heap_ref_doc.push_str(&format!("HV_{r_idx}=x_{r_idx}\n"));
        r_idx += 1;
    }
    heap_ref_doc.push_str("HV_MISSING=${DOES_NOT_EXIST_IN_HEAP}\n");
    let heap_ref_cfg: EnvConfig = EnvConfig::from_dotenv_str(&heap_ref_doc).unwrap();
    assert_eq!(heap_ref_cfg.get("HV_MISSING"), Some(""));
    assert!(DotenvParser::parse_dotenv("UNCLOSED_8=\"1234567812345678").is_err());
    assert!(DotenvParser::parse_dotenv("UNCLOSED_10=\"1234567890").is_err());
}

#[test]
fn test_dotenv_default_interpolation_and_keys() {
    let doc: &str = concat!(
        "HOST=prod.local\n",
        "EMPTY=\n",
        "A=${HOST:-fallback}\n",
        "B=${MISSING:-fallback}\n",
        "C=${EMPTY:-empty_fallback}\n",
        "D=${EMPTY-only_unset}\n",
        "E=${MISSING-unset_default}\n",
        "F=${HOST:}\n",
        "G=${HOST:other}\n"
    );
    let cfg: EnvConfig = EnvConfig::from_dotenv_str(doc).unwrap();
    assert_eq!(cfg.get("A"), Some("prod.local"));
    assert_eq!(cfg.get("B"), Some("fallback"));
    assert_eq!(cfg.get("C"), Some("empty_fallback"));
    assert_eq!(cfg.get("D"), Some(""));
    assert_eq!(cfg.get("E"), Some("unset_default"));
    assert_eq!(cfg.get("F"), Some(""));
    assert_eq!(cfg.get("G"), Some(""));
    let keys: Vec<&str> = cfg.keys();
    assert_eq!(
        keys,
        vec!["HOST", "EMPTY", "A", "B", "C", "D", "E", "F", "G"]
    );
}

#[test]
fn test_dotenv_simd_chunk_boundaries() {
    let doc: &str = concat!(
        "K_BASE=alpha\n",
        "LONG_SQ='0123456789abcdef0123456789abcdef_tail'\n",
        "MID_SQ='0123456789ab'\n",
        "LONG_DQ=\"0123456789abcdef0123456789abcdef_end\"\n",
        "LONG_DQ_MID=\"0123456789abcdef_end\"\n",
        "LONG_DQ_VAR=\"0123456789abcdef0123456789abcdef_${K_BASE}_done\"\n",
        "LONG_UNQ=0123456789abcdef0123456789abcdef_plain\n",
        "LONG_UNQ_COMMENT=0123456789abcdef0123456789abcdef # trailing\n",
        "LONG_UNQ_VAR=0123456789abcdef0123456789abcdef_${K_BASE}\n",
        "MID_UNQ=0123456789ab # mid\n",
        "EOF_NO_LF=0123456789abcdef0123456789abcdef_eof"
    );
    let cfg: EnvConfig = EnvConfig::from_dotenv_str(doc).unwrap();
    assert_eq!(
        cfg.get("LONG_SQ"),
        Some("0123456789abcdef0123456789abcdef_tail")
    );
    assert_eq!(cfg.get("MID_SQ"), Some("0123456789ab"));
    assert_eq!(
        cfg.get("LONG_DQ"),
        Some("0123456789abcdef0123456789abcdef_end")
    );
    assert_eq!(cfg.get("LONG_DQ_MID"), Some("0123456789abcdef_end"));
    assert_eq!(
        cfg.get("LONG_DQ_VAR"),
        Some("0123456789abcdef0123456789abcdef_alpha_done")
    );
    assert_eq!(
        cfg.get("LONG_UNQ"),
        Some("0123456789abcdef0123456789abcdef_plain")
    );
    assert_eq!(
        cfg.get("LONG_UNQ_COMMENT"),
        Some("0123456789abcdef0123456789abcdef")
    );
    assert_eq!(
        cfg.get("LONG_UNQ_VAR"),
        Some("0123456789abcdef0123456789abcdef_alpha")
    );
    assert_eq!(cfg.get("MID_UNQ"), Some("0123456789ab"));
    assert_eq!(
        cfg.get("EOF_NO_LF"),
        Some("0123456789abcdef0123456789abcdef_eof")
    );
    assert!(DotenvParser::parse_dotenv("UNCLOSED_20=\"0123456789abcdef0123456789").is_err());
    assert!(DotenvParser::parse_dotenv("UNCLOSED_SQ20='0123456789abcdef0123456789").is_err());
    let hi_half_doc: &str = "HI_DQ=\"0123456789abcdef01234567\" # trailing_padding_1234567890\n\
UNQ_LO=0123456789 # comment_padding_0123456789abcdef0123456789\n\
UNQ_HI=0123456789abcdef0123 # comment_padding_0123456789abcdef0123456789\n";
    let hi_half_cfg: EnvConfig = EnvConfig::from_dotenv_str(hi_half_doc).unwrap();
    assert_eq!(hi_half_cfg.get("HI_DQ"), Some("0123456789abcdef01234567"));
    assert_eq!(hi_half_cfg.get("UNQ_LO"), Some("0123456789"));
    assert_eq!(hi_half_cfg.get("UNQ_HI"), Some("0123456789abcdef0123"));
    let clean64_digit_key: String = format!("AA=1111\n1BAD=2222\nCC={}\n", "3".repeat(50));
    assert!(DotenvParser::parse_view(&clean64_digit_key).is_err());
    let clean64_empty_key: String = format!("AA=1111\n=2222\nCC={}\n", "3".repeat(55));
    assert!(DotenvParser::parse_view(&clean64_empty_key).is_err());
    let clean64_missing_eq: String = format!("AA=1111\nNOEQ2222\nCC={}\n", "3".repeat(52));
    assert!(DotenvParser::parse_view(&clean64_missing_eq).is_err());
    let dirty64_digit_key: String = format!("# c\n1BAD=2222\nCC={}\n", "3".repeat(55));
    assert!(DotenvParser::parse_view(&dirty64_digit_key).is_err());
    let dirty64_empty_key: String = format!("# c\n=2222\nCC={}\n", "3".repeat(60));
    assert!(DotenvParser::parse_view(&dirty64_empty_key).is_err());
}

#[test]
fn test_dotenv_parse_100_lines_benchmark() {
    let mut doc: String = String::with_capacity(4096);
    let mut i: usize = 0;
    while i < 100 {
        if i.is_multiple_of(10) {
            doc.push_str("# section comment line\n");
        }
        doc.push_str(&format!(
            "APP_SERVICE_KEY_{i:03}=value_payload_{i:03}_alpha\n"
        ));
        i += 1;
    }
    let iters: usize = 5_000;
    let start: Instant = Instant::now();
    let mut count: usize = 0;
    let mut k: usize = 0;
    while k < iters {
        let cfg: EnvConfig = EnvConfig::from_dotenv_str(black_box(&doc)).unwrap();
        count += cfg.len();
        k += 1;
    }
    let ns: f64 = start.elapsed().as_nanos() as f64 / iters as f64;
    assert_eq!(count, iters * 100);
    let start_view: Instant = Instant::now();
    let mut vcount: usize = 0;
    let mut m: usize = 0;
    while m < iters {
        let view: EnvView<'_> = DotenvParser::parse_view(black_box(&doc)).unwrap();
        vcount += view.len();
        m += 1;
    }
    let view_ns: f64 = start_view.elapsed().as_nanos() as f64 / iters as f64;
    assert_eq!(vcount, iters * 100);
    println!("[bench dotenv-typed] parse_100_lines={ns:.2}ns/op view_100_lines={view_ns:.2}ns/op");
}

#[test]
fn test_dotenv_env_view_and_64b_scanner_boundaries() {
    let empty_view: EnvView<'_> = EnvView::parse("").unwrap();
    assert!(empty_view.is_empty());
    assert_eq!(empty_view.len(), 0);
    assert_eq!(empty_view.get("ANY"), None);
    assert!(empty_view.keys().is_empty());
    assert!(empty_view.to_btree_map().is_empty());
    assert!(DotenvParser::parse_view("NO_EQUALS_HERE").is_err());
    let view_doc: &str = concat!(
        "A=one\n",
        "A=two\n",
        "EMPTY=\n",
        "ESC=\"line1\\nline2\"\n",
        "REF_RAW=${A}\n",
        "REF_EXP=$ESC\n",
        "DEF_NONEMPTY=${A:-fb}\n",
        "DEF_EMPTY=${EMPTY:-fb_empty}\n",
        "DEF_UNSET=${MISSING:-fb_unset}\n",
        "DEF_KEEP_EMPTY=${EMPTY-fb_keep}\n",
    );
    let view: EnvView<'_> = DotenvParser::parse_view(view_doc).unwrap();
    assert!(!view.is_empty());
    assert_eq!(view.len(), 9);
    assert_eq!(view.get("A"), Some("two"));
    assert_eq!(view.get("ESC"), Some("line1\nline2"));
    assert_eq!(view.get("REF_RAW"), Some("two"));
    assert_eq!(view.get("REF_EXP"), Some("line1\nline2"));
    assert_eq!(view.get("DEF_NONEMPTY"), Some("two"));
    assert_eq!(view.get("DEF_EMPTY"), Some("fb_empty"));
    assert_eq!(view.get("DEF_UNSET"), Some("fb_unset"));
    assert_eq!(view.get("DEF_KEEP_EMPTY"), Some(""));
    assert_eq!(view.get("NO_SUCH_KEY"), None);
    assert_eq!(view.keys().len(), 9);
    let map: BTreeMap<String, String> = view.to_btree_map();
    assert_eq!(map.get("REF_EXP").map(String::as_str), Some("line1\nline2"));
    let mut small_grow_doc: String = String::new();
    let mut gi: usize = 0;
    while gi < 40 {
        small_grow_doc.push_str(&format!("G{gi:02}={gi}\n"));
        gi += 1;
    }
    small_grow_doc.push_str("G05=updated\nREF_G=$G05\n");
    let small_grow_view: EnvView<'_> = EnvView::parse(&small_grow_doc).unwrap();
    assert_eq!(small_grow_view.get("G05"), Some("updated"));
    assert_eq!(small_grow_view.get("REF_G"), Some("updated"));
    assert_eq!(small_grow_view.get("G99"), None);
    let mut big_grow_doc: String = String::new();
    let mut bi: usize = 0;
    while bi < 270 {
        big_grow_doc.push_str(&format!("BIG_KEY_ENTRY_{bi:03}=payload_val_{bi:03}\n"));
        bi += 1;
    }
    let big_grow_view: EnvView<'_> = EnvView::parse(&big_grow_doc).unwrap();
    assert_eq!(big_grow_view.len(), 270);
    assert_eq!(
        big_grow_view.get("BIG_KEY_ENTRY_269"),
        Some("payload_val_269")
    );
    let mut blocks: String = String::new();
    blocks.push_str(
        "\n   \n# cmt\r\nEM=\nUT=café   \nAS=hi  \nSP= sp\nA =1\nexport EX=2\nDQ=\"3\"\nPAD=",
    );
    while blocks.len() < 127 {
        blocks.push('x');
    }
    blocks.push('\n');
    let pad63_eq_doc: String = format!("{}=\nAFTER=ok\n{}", "K".repeat(63), "Z=1\n".repeat(16));
    let v_eq63_empty: EnvView<'_> = EnvView::parse(&pad63_eq_doc).unwrap();
    assert_eq!(v_eq63_empty.get(&"K".repeat(63)), Some(""));
    assert_eq!(v_eq63_empty.get("AFTER"), Some("ok"));
    let eq63_val_doc: String = format!("{}=val_after_64\n{}", "M".repeat(63), "Z=1\n".repeat(16));
    let v_eq63_val: EnvView<'_> = EnvView::parse(&eq63_val_doc).unwrap();
    assert_eq!(v_eq63_val.get(&"M".repeat(63)), Some("val_after_64"));
    let cr_at_63: String = format!("A={}\r\n{}", "v".repeat(61), "Z=1\n".repeat(16));
    let v_cr63: EnvView<'_> = EnvView::parse(&cr_at_63).unwrap();
    assert_eq!(v_cr63.get("A"), Some("v".repeat(61).as_str()));
    let cross_lines: [String; 12] = [
        format!("P0={}", "a".repeat(70)),
        format!("P1= {}", "b".repeat(70)),
        format!("P2={}#c", "c".repeat(65)),
        format!("P3={}$P0", "d".repeat(65)),
        format!("{}=", "Q".repeat(70)),
        format!("{}=val", "R".repeat(70)),
        format!("{}= val", "S".repeat(70)),
        format!("{} =val", "T".repeat(70)),
        format!("  {}=val", "U".repeat(70)),
        format!("LONG_V={}", "v".repeat(140)),
        format!("{}=w", "W".repeat(127)),
        format!("{}=x", "X".repeat(140)),
    ];
    let cross_cases: String = format!("{}\n", cross_lines.join("\n"));
    let cross_doc: String = format!("{blocks}{cross_cases}{}", "TAIL=ok\n".repeat(10));
    let cross_cfg: EnvConfig = EnvConfig::from_dotenv_str(&cross_doc).unwrap();
    assert_eq!(cross_cfg.get("EM"), Some(""));
    assert_eq!(cross_cfg.get("UT"), Some("café"));
    assert_eq!(cross_cfg.get("SP"), Some("sp"));
    assert_eq!(cross_cfg.get("A"), Some("1"));
    assert_eq!(cross_cfg.get("EX"), Some("2"));
    assert_eq!(cross_cfg.get("DQ"), Some("3"));
    assert_eq!(cross_cfg.get("P0"), Some("a".repeat(70).as_str()));
    assert_eq!(cross_cfg.get("P1"), Some("b".repeat(70).as_str()));
    assert_eq!(
        cross_cfg.get("P2"),
        Some(format!("{}#c", "c".repeat(65)).as_str())
    );
    assert_eq!(cross_cfg.get(&"Q".repeat(70)), Some(""));
    assert_eq!(cross_cfg.get(&"R".repeat(70)), Some("val"));
    assert_eq!(cross_cfg.get(&"S".repeat(70)), Some("val"));
    assert_eq!(cross_cfg.get(&"T".repeat(70)), Some("val"));
    assert_eq!(cross_cfg.get(&"U".repeat(70)), Some("val"));
    assert_eq!(cross_cfg.get("LONG_V"), Some("v".repeat(140).as_str()));
    assert_eq!(cross_cfg.get(&"W".repeat(127)), Some("w"));
    assert_eq!(cross_cfg.get(&"X".repeat(140)), Some("x"));
    let cross_eq_after_64_special: String =
        format!("{}=val#1\n{}", "Y".repeat(66), "Z=1\n".repeat(16));
    let v_y: EnvView<'_> = EnvView::parse(&cross_eq_after_64_special).unwrap();
    assert_eq!(v_y.get(&"Y".repeat(66)), Some("val#1"));
    let cross_eq_before_64_cr_empty: String =
        format!("{}=\r\n{}", "N".repeat(62), "Z=1\n".repeat(16));
    let v_n: EnvView<'_> = EnvView::parse(&cross_eq_before_64_cr_empty).unwrap();
    assert_eq!(v_n.get(&"N".repeat(62)), Some(""));
    let multi_eq_127_no_val: String = format!("{}=\n{}", "J".repeat(127), "Z=1\n".repeat(16));
    let v_j: EnvView<'_> = EnvView::parse(&multi_eq_127_no_val).unwrap();
    assert_eq!(v_j.get(&"J".repeat(127)), Some(""));
    let multi_eq_120_val: String = format!("{}=abc\n{}", "H".repeat(120), "Z=1\n".repeat(16));
    let v_h: EnvView<'_> = EnvView::parse(&multi_eq_120_val).unwrap();
    assert_eq!(v_h.get(&"H".repeat(120)), Some("abc"));
    let short_tail_doc: &str = "   \n  # cmt\nexample=1\nUTF8_TAIL=café\r\n\n";
    let short_tail_view: EnvView<'_> = EnvView::parse(short_tail_doc).unwrap();
    assert_eq!(short_tail_view.get("example"), Some("1"));
    assert_eq!(short_tail_view.get("UTF8_TAIL"), Some("café"));
    let cross_bad_key_before_eq: String = format!(
        "{} ={}\n{}",
        "B".repeat(50),
        "v".repeat(20),
        "Z=1\n".repeat(16)
    );
    let v_bk: EnvView<'_> = EnvView::parse(&cross_bad_key_before_eq).unwrap();
    assert_eq!(v_bk.get(&"B".repeat(50)), Some("v".repeat(20).as_str()));
    let cross_digit_eq_before: String = format!(
        "1{}={}\n{}",
        "D".repeat(50),
        "v".repeat(20),
        "Z=1\n".repeat(16)
    );
    assert!(EnvView::parse(&cross_digit_eq_before).is_err());
    let cross_digit_eq_after: String = format!("1{}=val\n{}", "D".repeat(66), "Z=1\n".repeat(16));
    assert!(EnvView::parse(&cross_digit_eq_after).is_err());
    let cross_no_eq: String = format!("NO_EQ_{}\n{}", "N".repeat(66), "Z=1\n".repeat(16));
    assert!(EnvView::parse(&cross_no_eq).is_err());
    let cross_space_after_eq64: String = format!("{}= val\n{}", "S".repeat(66), "Z=1\n".repeat(16));
    let v_sp64: EnvView<'_> = EnvView::parse(&cross_space_after_eq64).unwrap();
    assert_eq!(v_sp64.get(&"S".repeat(66)), Some("val"));
}

#[test]
fn test_dotenv_lazy_index_duplicates_and_mutations() {
    let empty_cfg: EnvConfig = EnvConfig::from_dotenv_str("").unwrap();
    assert!(empty_cfg.is_empty());
    assert_eq!(empty_cfg.len(), 0);
    assert_eq!(empty_cfg.get("X"), None);
    let dup_small_doc: &str = "K1=a\nK2=b\nK1=c\nSHORT4=d\nLONG_KEY_8B=e\n";
    let mut dup_cfg: EnvConfig = EnvConfig::from_dotenv_str(dup_small_doc).unwrap();
    assert_eq!(dup_cfg.len(), 4);
    assert_eq!(dup_cfg.keys(), vec!["K1", "K2", "SHORT4", "LONG_KEY_8B"]);
    assert_eq!(dup_cfg.get("K1"), Some("c"));
    dup_cfg.set("K2", "updated");
    assert_eq!(dup_cfg.get("K2"), Some("updated"));
    assert_eq!(dup_cfg.len(), 4);
    let dup_view: EnvView<'_> = EnvView::parse(dup_small_doc).unwrap();
    assert_eq!(dup_view.len(), 4);
    assert_eq!(dup_view.keys(), vec!["K1", "K2", "SHORT4", "LONG_KEY_8B"]);
    assert_eq!(dup_view.get("K1"), Some("c"));
    let mut dup_big_doc: String = String::new();
    let mut i: usize = 0;
    while i < 40 {
        dup_big_doc.push_str(&format!("ITEM_KEY_{i:02}=val_{i}\n"));
        i += 1;
    }
    dup_big_doc.push_str("ITEM_KEY_05=override_05\n");
    let big_cfg: EnvConfig = EnvConfig::from_dotenv_str(&dup_big_doc).unwrap();
    assert_eq!(big_cfg.len(), 40);
    assert_eq!(big_cfg.get("ITEM_KEY_05"), Some("override_05"));
    assert_eq!(big_cfg.keys().len(), 40);
    let big_view: EnvView<'_> = EnvView::parse(&dup_big_doc).unwrap();
    assert_eq!(big_view.len(), 40);
    assert_eq!(big_view.get("ITEM_KEY_05"), Some("override_05"));
    assert_eq!(big_view.keys().len(), 40);
    let mut unique_big_doc: String = String::new();
    let mut u: usize = 0;
    while u < 45 {
        unique_big_doc.push_str(&format!("UNIQ_KEY_{u:02}=uval_{u}\n"));
        u += 1;
    }
    let uniq_cfg: EnvConfig = EnvConfig::from_dotenv_str(&unique_big_doc).unwrap();
    assert_eq!(uniq_cfg.len(), 45);
    assert_eq!(uniq_cfg.keys().len(), 45);
    assert_eq!(uniq_cfg.get("UNIQ_KEY_44"), Some("uval_44"));
    let uniq_view: EnvView<'_> = EnvView::parse(&unique_big_doc).unwrap();
    assert_eq!(uniq_view.len(), 45);
    assert_eq!(uniq_view.keys().len(), 45);
    assert_eq!(uniq_view.get("UNIQ_KEY_44"), Some("uval_44"));
    let temp_merge: PathBuf = temp_dir().join(format!("dotenv_merge_lazy_{}.env", process::id()));
    write(&temp_merge, "MERGED_K=ok\n").unwrap();
    let mut existing: EnvConfig = EnvConfig::from_dotenv_str("BASE_K=1\n").unwrap();
    existing.merge_dotenv_file(&temp_merge).unwrap();
    let _: io::Result<()> = remove_file(&temp_merge);
    assert_eq!(existing.get("BASE_K"), Some("1"));
    assert_eq!(existing.get("MERGED_K"), Some("ok"));
    let mut clean_edges: String = String::new();
    clean_edges.push_str(&"A=1\n".repeat(16));
    clean_edges.push_str(&format!("{}=\n", "K".repeat(63)));
    clean_edges.push_str(&format!("{}=v\n", "L".repeat(66)));
    clean_edges.push_str("\n\n");
    clean_edges.push_str(&"B=2\n".repeat(16));
    let clean_view: EnvView<'_> = EnvView::parse(&clean_edges).unwrap();
    assert_eq!(clean_view.get(&"K".repeat(63)), Some(""));
    assert_eq!(clean_view.get(&"L".repeat(66)), Some("v"));
    let clean_err_doc: String = format!("{}\n1BAD=x\n{}", "A=1\n".repeat(16), "B=2\n".repeat(16));
    assert!(EnvView::parse(&clean_err_doc).is_err());
    let clean_no_eq_doc: String = format!("{}\nNOEQ\n{}", "A=1\n".repeat(16), "B=2\n".repeat(16));
    assert!(EnvView::parse(&clean_no_eq_doc).is_err());
    let clean_eq_start: String = format!("{}=val\n{}", "A=1\n".repeat(16), "B=2\n".repeat(16));
    assert!(EnvView::parse(&clean_eq_start).is_err());
    let mut many_bloom: String = String::new();
    let mut bi: usize = 0;
    while bi < 260 {
        many_bloom.push_str(&format!("COLL_TEST_{bi:03}=v{bi}\n"));
        bi += 1;
    }
    let bloom_fp_cfg: EnvConfig = EnvConfig::from_dotenv_str(&many_bloom).unwrap();
    assert_eq!(bloom_fp_cfg.len(), 260);
    assert_eq!(bloom_fp_cfg.keys().len(), 260);
    assert_eq!(bloom_fp_cfg.get("COLL_TEST_259"), Some("v259"));
    let bloom_fp_view: EnvView<'_> = EnvView::parse(&many_bloom).unwrap();
    assert_eq!(bloom_fp_view.len(), 260);
    assert_eq!(bloom_fp_view.keys().len(), 260);
    assert_eq!(bloom_fp_view.get("COLL_TEST_259"), Some("v259"));
    let pre_dup_interp: &str = "X=old\nX=new\nY=$X\n";
    let interp_cfg: EnvConfig = EnvConfig::from_dotenv_str(pre_dup_interp).unwrap();
    assert_eq!(interp_cfg.get("Y"), Some("new"));
    let interp_view: EnvView<'_> = EnvView::parse(pre_dup_interp).unwrap();
    assert_eq!(interp_view.get("Y"), Some("new"));
    let empty_cfg: EnvConfig = EnvConfig::new();
    assert_eq!(empty_cfg.get("MISSING"), None);
    let first_interp: EnvView<'_> = EnvView::parse("A=$MISS\n").unwrap();
    assert_eq!(first_interp.get("A"), Some(""));
    let mut dirty_carry: String = String::new();
    dirty_carry.push_str("# comment pad\n");
    dirty_carry.push_str(&format!("{}=v\r\n", "K".repeat(48)));
    dirty_carry.push_str(&format!("{}=\n", "M".repeat(62)));
    dirty_carry.push_str(&format!("{}= spaced\n", "N".repeat(62)));
    dirty_carry.push_str(&format!("{}=val#c\n", "P".repeat(70)));
    dirty_carry.push_str(&format!("{}={}\n", "Q".repeat(65), "v".repeat(70)));
    dirty_carry.push_str(&format!("{}={}\n", "R".repeat(130), "w".repeat(10)));
    dirty_carry.push_str(&format!("{}={}\n", "S".repeat(63), "z".repeat(70)));
    dirty_carry.push_str(&format!("{}=val_ok\n", "T".repeat(126)));
    dirty_carry.push_str(&format!("{}={}\n", "U".repeat(55), "x".repeat(80)));
    dirty_carry.push_str("  SP_KEY=val\n");
    dirty_carry.push_str(&format!("{}=  val_sp\n", "W".repeat(63)));
    let pad_to_63: String = format!("{}{}={}\n", "#c\n", "A".repeat(60), "V");
    let dc_view: EnvView<'_> = EnvView::parse(&dirty_carry).unwrap();
    assert_eq!(dc_view.get(&"M".repeat(62)), Some(""));
    assert_eq!(dc_view.get(&"N".repeat(62)), Some("spaced"));
    assert_eq!(dc_view.get(&"P".repeat(70)), Some("val#c"));
    assert_eq!(dc_view.get(&"R".repeat(130)), Some("wwwwwwwwww"));
    assert_eq!(dc_view.get(&"W".repeat(63)), Some("val_sp"));
    let p63_view: EnvView<'_> = EnvView::parse(&pad_to_63).unwrap();
    assert_eq!(p63_view.get(&"A".repeat(60)), Some("V"));
    let clean_sp_val: String = format!(
        "{}{}= ok\n{}",
        "A=1\n".repeat(15),
        "C".repeat(20),
        "B=2\n".repeat(16)
    );
    let csv: EnvView<'_> = EnvView::parse(&clean_sp_val).unwrap();
    assert_eq!(csv.get(&"C".repeat(20)), Some("ok"));
    let clean_eq_at_63: String = format!("#x\n{}=\n{}", "D".repeat(60), "E=1\n".repeat(16));
    let ce63: EnvView<'_> = EnvView::parse(&clean_eq_at_63).unwrap();
    assert_eq!(ce63.get(&"D".repeat(60)), Some(""));
    let dirty_val_at_64: String = format!("#x\n{}={}\n{}", "F".repeat(61), "", "G=1\n".repeat(16));
    let dv64: EnvView<'_> = EnvView::parse(&dirty_val_at_64).unwrap();
    assert_eq!(dv64.get(&"F".repeat(61)), Some(""));
    let dirty_key_cross: String = format!(
        "#x\n{}={}\n#y\n{}",
        "H".repeat(62),
        "ok",
        "I=1\n".repeat(16)
    );
    let dkc: EnvView<'_> = EnvView::parse(&dirty_key_cross).unwrap();
    assert_eq!(dkc.get(&"H".repeat(62)), Some("ok"));
    let dirty_eq_exact_127: String = format!("#x\n{}=\n#z\n", "J".repeat(124));
    let de127: EnvView<'_> = EnvView::parse(&dirty_eq_exact_127).unwrap();
    assert_eq!(de127.get(&"J".repeat(124)), Some(""));
    let dirty_b1_empty_val: String =
        format!("#c\n{}=\n# dirty\n{}", "A".repeat(60), "B=1\n".repeat(16));
    let db1e: EnvView<'_> = EnvView::parse(&dirty_b1_empty_val).unwrap();
    assert_eq!(db1e.get(&"A".repeat(60)), Some(""));
    let dirty_b1_sp_val: String = format!(
        "#c\n{}= spaced\n# dirty\n{}",
        "A".repeat(60),
        "B=1\n".repeat(16)
    );
    let db1s: EnvView<'_> = EnvView::parse(&dirty_b1_sp_val).unwrap();
    assert_eq!(db1s.get(&"A".repeat(60)), Some("spaced"));
    let dirty_b1_eq_eol: String =
        format!("#c\n{}KK=\n# dirty\n{}", "K".repeat(61), "B=1\n".repeat(16));
    let db1eol: EnvView<'_> = EnvView::parse(&dirty_b1_eq_eol).unwrap();
    assert_eq!(db1eol.get(&format!("{}KK", "K".repeat(61))), Some(""));
    let dirty_b1_val_carry: String = format!(
        "#c\nK={}{} #  end\n{}",
        "v".repeat(59),
        "v".repeat(60),
        "B=1\n".repeat(16)
    );
    let db1vc: EnvView<'_> = EnvView::parse(&dirty_b1_val_carry).unwrap();
    assert_eq!(
        db1vc.get("K"),
        Some(format!("{}{}", "v".repeat(59), "v".repeat(60)).as_str())
    );
    let dirty_b1_no_eq: String = format!("#c\n{}{} =val\n", "K".repeat(61), "K".repeat(63));
    let db1ne: EnvView<'_> = EnvView::parse(&dirty_b1_no_eq).unwrap();
    assert_eq!(db1ne.get(&"K".repeat(124)), Some("val"));
    let dirty_b1_eq63: String = format!("#c\n{}-{}={}v\n", "K".repeat(61), "K".repeat(62), "");
    assert!(EnvView::parse(&dirty_b1_eq63).is_err());
    let clean_b1_lead_sp: String = format!("#c\n  {}=v\n{}", "A".repeat(58), "B=1\n".repeat(16));
    let cb1s: EnvView<'_> = EnvView::parse(&clean_b1_lead_sp).unwrap();
    assert_eq!(cb1s.get(&"A".repeat(58)), Some("v"));
    let clean_b1_val_sp: String = format!("#c\n{}=  v\n{}", "A".repeat(58), "B=1\n".repeat(16));
    let cb1v: EnvView<'_> = EnvView::parse(&clean_b1_val_sp).unwrap();
    assert_eq!(cb1v.get(&"A".repeat(58)), Some("v"));
    let mut fp_doc: String = String::with_capacity(24_000);
    fp_doc.push_str("zzzzzzzz=0\n");
    let mut fi: usize = 0;
    while fi < 1_000 {
        fp_doc.push_str(&format!("Z_BLOOM_FP_{fi:04}=v{fi}\n"));
        fi += 1;
    }
    let fp_cfg: EnvConfig = EnvConfig::from_dotenv_str(&fp_doc).unwrap();
    assert_eq!(fp_cfg.len(), 1_001);
    assert_eq!(fp_cfg.keys().len(), 1_001);
    let fp_view: EnvView<'_> = EnvView::parse(&fp_doc).unwrap();
    assert_eq!(fp_view.len(), 1_001);
    assert_eq!(fp_view.keys().len(), 1_001);
}

#[test]
fn test_parse_bytes_into_simd_and_all_edge_cases() {
    let mut pairs: Vec<(&[u8], &[u8])> = Vec::new();
    DotenvParser::parse_bytes_into(b"", &mut pairs).unwrap();
    assert!(pairs.is_empty());
    let mut clean_doc: String = String::new();
    let mut i: usize = 0;
    while i < 80 {
        clean_doc.push_str(&format!("KEY_{i:02}=val_{i:02}\n"));
        i += 1;
    }
    DotenvParser::parse_bytes_into(clean_doc.as_bytes(), &mut pairs).unwrap();
    assert_eq!(pairs.len(), 80);
    assert_eq!(pairs[0], (b"KEY_00".as_slice(), b"val_00".as_slice()));
    assert_eq!(pairs[79], (b"KEY_79".as_slice(), b"val_79".as_slice()));
    DotenvParser::parse_bytes_into(clean_doc.as_bytes(), &mut pairs).unwrap();
    assert_eq!(pairs.len(), 80);
    let mut tiny_cap: Vec<(&[u8], &[u8])> = Vec::new();
    let dense: String = "A=1\n".repeat(40);
    DotenvParser::parse_bytes_into(dense.as_bytes(), &mut tiny_cap).unwrap();
    assert_eq!(tiny_cap.len(), 40);
    let mixed: &str = concat!(
        "# header comment\n",
        "\n",
        "   \n",
        "export  EXP_KEY = 'single quoted' \r\n",
        "DQ_KEY=\"hello \\\"world\\\"\"\n",
        "EMPTY_VAL=\n",
        "COMMENT_VAL=abc   # trailing comment\n",
        "HASH_NO_SPACE=a#b\n",
        "CLEAN_LINE=simple_value_123\n",
        "TAIL_KEY=tail_val"
    );
    DotenvParser::parse_bytes_into(mixed.as_bytes(), &mut pairs).unwrap();
    assert_eq!(pairs.len(), 7);
    assert_eq!(
        pairs[0],
        (b"EXP_KEY".as_slice(), b"single quoted".as_slice())
    );
    assert_eq!(
        pairs[1],
        (b"DQ_KEY".as_slice(), b"hello \\\"world\\\"".as_slice())
    );
    assert_eq!(pairs[2], (b"EMPTY_VAL".as_slice(), b"".as_slice()));
    assert_eq!(pairs[3], (b"COMMENT_VAL".as_slice(), b"abc".as_slice()));
    assert_eq!(pairs[4], (b"HASH_NO_SPACE".as_slice(), b"a#b".as_slice()));
    assert_eq!(
        pairs[5],
        (b"CLEAN_LINE".as_slice(), b"simple_value_123".as_slice())
    );
    assert_eq!(pairs[6], (b"TAIL_KEY".as_slice(), b"tail_val".as_slice()));
    let long_clean: String = format!(
        "LONG_KEY_SPANNING_ONE_BLOCK={}\nA=1\n\nB=2\n",
        "x".repeat(70)
    );
    DotenvParser::parse_bytes_into(long_clean.as_bytes(), &mut pairs).unwrap();
    assert_eq!(pairs.len(), 3);
    let long_key_block: String = format!("{}=1\nB=2\n", "K".repeat(70));
    DotenvParser::parse_bytes_into(long_key_block.as_bytes(), &mut pairs).unwrap();
    assert_eq!(pairs.len(), 2);
    let dirty_carry: String = format!("# c\n{}K={}\n# next\nC=3\n", "A".repeat(62), "v".repeat(20));
    DotenvParser::parse_bytes_into(dirty_carry.as_bytes(), &mut pairs).unwrap();
    assert_eq!(pairs.len(), 2);
    let dirty_carry_eq: String = format!("# c\n{}={}\nC=3\n", "A".repeat(58), "v".repeat(20));
    DotenvParser::parse_bytes_into(dirty_carry_eq.as_bytes(), &mut pairs).unwrap();
    assert_eq!(pairs.len(), 2);
    let dirty_trailing_tail: String = format!("# c\nA=1\r\n{}B=2\n", " ".repeat(60));
    DotenvParser::parse_bytes_into(dirty_trailing_tail.as_bytes(), &mut pairs).unwrap();
    assert_eq!(pairs.len(), 2);
    let clean_block_empty_first: String = format!("\n{}", "A=1\n".repeat(20));
    DotenvParser::parse_bytes_into(clean_block_empty_first.as_bytes(), &mut pairs).unwrap();
    assert_eq!(pairs.len(), 20);
    let clean_block_empty_mid: String = format!("A=1\n\n{}", "B=2\n".repeat(20));
    DotenvParser::parse_bytes_into(clean_block_empty_mid.as_bytes(), &mut pairs).unwrap();
    assert_eq!(pairs.len(), 21);
    assert!(DotenvParser::parse_bytes_into(b"NO_EQUALS_LINE", &mut pairs).is_err());
    assert!(DotenvParser::parse_bytes_into(b"=empty_key", &mut pairs).is_err());
    assert!(DotenvParser::parse_bytes_into(b"1BAD=val", &mut pairs).is_err());
    assert!(DotenvParser::parse_bytes_into(b"BAD-KEY=val", &mut pairs).is_err());
    assert!(DotenvParser::parse_bytes_into(b"K='unclosed", &mut pairs).is_err());
    assert!(DotenvParser::parse_bytes_into(b"K=\"unclosed", &mut pairs).is_err());
    let clean_err_first_noeq: String = format!("NOEQ\n{}", "A=1\n".repeat(20));
    assert!(DotenvParser::parse_bytes_into(clean_err_first_noeq.as_bytes(), &mut pairs).is_err());
    let clean_err_first_bad: String = format!("1BAD=1\n{}", "A=1\n".repeat(20));
    assert!(DotenvParser::parse_bytes_into(clean_err_first_bad.as_bytes(), &mut pairs).is_err());
    let clean_err_mid_noeq: String = format!("A=1\nNOEQ\n{}", "B=2\n".repeat(20));
    assert!(DotenvParser::parse_bytes_into(clean_err_mid_noeq.as_bytes(), &mut pairs).is_err());
    let clean_err_mid_bad: String = format!("A=1\n1BAD=1\n{}", "B=2\n".repeat(20));
    assert!(DotenvParser::parse_bytes_into(clean_err_mid_bad.as_bytes(), &mut pairs).is_err());
    let crlf_tail: &[u8] = b"ONLY_CRLF=1\r\nTAIL=2\r";
    DotenvParser::parse_bytes_into(crlf_tail, &mut pairs).unwrap();
    assert_eq!(pairs.len(), 2);
    DotenvParser::parse_bytes_into(b"_UNDER_KEY=1\nEMPTY_SP=   \n", &mut pairs).unwrap();
    assert_eq!(pairs.len(), 2);
    assert_eq!(pairs[0], (b"_UNDER_KEY".as_slice(), b"1".as_slice()));
    assert_eq!(pairs[1], (b"EMPTY_SP".as_slice(), b"".as_slice()));
    assert!(DotenvParser::parse_bytes_into(b"export   ", &mut pairs).is_err());
    let span_two_clean: String = format!("LONG_VAL={}\nA=1\n", "x".repeat(140));
    DotenvParser::parse_bytes_into(span_two_clean.as_bytes(), &mut pairs).unwrap();
    assert_eq!(pairs.len(), 2);
    let clean_err_first_empty: String = format!("=v\n{}", "A=1\n".repeat(20));
    assert!(DotenvParser::parse_bytes_into(clean_err_first_empty.as_bytes(), &mut pairs).is_err());
    let clean_err_mid_empty: String = format!("A=1\n=v\n{}", "B=2\n".repeat(20));
    assert!(DotenvParser::parse_bytes_into(clean_err_mid_empty.as_bytes(), &mut pairs).is_err());
    let dirty_eq_empty: String = format!("#c\n=v\n{}", "A=1\n".repeat(20));
    assert!(DotenvParser::parse_bytes_into(dirty_eq_empty.as_bytes(), &mut pairs).is_err());
    let dirty_digit_key: String = format!("#c\n1A=v\n{}", "A=1\n".repeat(20));
    assert!(DotenvParser::parse_bytes_into(dirty_digit_key.as_bytes(), &mut pairs).is_err());
    let dirty_exact_64: String = format!("# {}\n{}", "c".repeat(61), "A=1\n".repeat(16));
    DotenvParser::parse_bytes_into(dirty_exact_64.as_bytes(), &mut pairs).unwrap();
    assert_eq!(pairs.len(), 16);
    let dirty_carry_no_eq: String = format!("# c\n{}=1\n", "K".repeat(62));
    DotenvParser::parse_bytes_into(dirty_carry_no_eq.as_bytes(), &mut pairs).unwrap();
    assert_eq!(pairs.len(), 1);
    let url_doc: String = concat!(
        "DATABASE_URL=postgres://user:pass@db.internal:5432/prod?sslmode=require\n",
        "API_ENDPOINT=https://api.example.com/v1/users?page=1&limit=100\n",
        "REDIS_URL=redis://:secret@cache.local:6379/0\n",
    )
    .to_owned();
    DotenvParser::parse_bytes_into(url_doc.as_bytes(), &mut pairs).unwrap();
    assert_eq!(pairs.len(), 3);
    let url_view: EnvView<'_> = EnvView::parse(&url_doc).unwrap();
    assert_eq!(
        url_view.get("REDIS_URL"),
        Some("redis://:secret@cache.local:6379/0")
    );
    let bad_key_plain: String = format!(
        "GOOD_URL=https://a.b/c\nBAD-KEY=https://a.b/d\n{}",
        "K=1\n".repeat(16)
    );
    assert!(EnvView::parse(&bad_key_plain).is_err());
    assert!(DotenvParser::parse_bytes_into(bad_key_plain.as_bytes(), &mut pairs).is_err());
    let dirty_then_clean_block: String =
        format!("# c\n{}={}\nA=1\n", "K".repeat(62), "v".repeat(70));
    DotenvParser::parse_bytes_into(dirty_then_clean_block.as_bytes(), &mut pairs).unwrap();
    assert_eq!(pairs.len(), 2);
    let dirty_val_span_two: String =
        format!("# c\nK={} {}\n# end\n", "v".repeat(70), "w".repeat(10));
    DotenvParser::parse_bytes_into(dirty_val_span_two.as_bytes(), &mut pairs).unwrap();
    assert_eq!(pairs.len(), 1);
    let dirty_key_span_two: String = format!("# c\n{}=1\n# end\n", "K".repeat(140));
    DotenvParser::parse_bytes_into(dirty_key_span_two.as_bytes(), &mut pairs).unwrap();
    assert_eq!(pairs.len(), 1);
    let dirty_carry_into_clean: String =
        format!("A=1\n{}= {}\nB=2\n", "K".repeat(55), "v".repeat(75));
    DotenvParser::parse_bytes_into(dirty_carry_into_clean.as_bytes(), &mut pairs).unwrap();
    assert_eq!(pairs.len(), 3);
    let dirty_exact_end_64: String = format!("# {}\nA=1\n", "c".repeat(61));
    DotenvParser::parse_bytes_into(dirty_exact_end_64.as_bytes(), &mut pairs).unwrap();
    assert_eq!(pairs.len(), 1);
    let dirty_tail_has_eq: String = format!("# c\n{}={}v\n", "K".repeat(55), "v".repeat(20));
    DotenvParser::parse_bytes_into(dirty_tail_has_eq.as_bytes(), &mut pairs).unwrap();
    assert_eq!(pairs.len(), 1);
    let plain_lf0_long_val: String = format!(
        "URL_KEY=https://api.example.com/{}/end\nNEXT=https://b.c\n",
        "a".repeat(120)
    );
    let pv1: EnvView<'_> = EnvView::parse(&plain_lf0_long_val).unwrap();
    assert_eq!(pv1.len(), 2);
    DotenvParser::parse_bytes_into(plain_lf0_long_val.as_bytes(), &mut pairs).unwrap();
    assert_eq!(pairs.len(), 2);
    let plain_lf0_long_key_noeq: String = format!(
        "K-{}=https://a.b/c\n{}",
        "K".repeat(70),
        "X=https://a.b\n".repeat(4)
    );
    assert!(EnvView::parse(&plain_lf0_long_key_noeq).is_err());
    assert!(EnvConfig::from_dotenv_str(&plain_lf0_long_key_noeq).is_err());
    assert!(
        DotenvParser::parse_bytes_into(plain_lf0_long_key_noeq.as_bytes(), &mut pairs).is_err()
    );
    let plain_blank_line0: String = format!(
        "\nURL1=https://a.b/c\n\nURL2=https://d.e/f\n{}",
        "K=a:b\n".repeat(10)
    );
    let pv2: EnvView<'_> = EnvView::parse(&plain_blank_line0).unwrap();
    assert_eq!(pv2.len(), 3);
    assert_eq!(
        EnvConfig::from_dotenv_str(&plain_blank_line0)
            .unwrap()
            .len(),
        3
    );
    DotenvParser::parse_bytes_into(plain_blank_line0.as_bytes(), &mut pairs).unwrap();
    assert_eq!(pairs.len(), 12);
    let plain_err_line0_noeq: String = format!("https://no.equals.line\n{}", "K=a:b\n".repeat(12));
    assert!(EnvView::parse(&plain_err_line0_noeq).is_err());
    assert!(EnvConfig::from_dotenv_str(&plain_err_line0_noeq).is_err());
    assert!(DotenvParser::parse_bytes_into(plain_err_line0_noeq.as_bytes(), &mut pairs).is_err());
    let plain_err_line0_badkey: String = format!("1BAD=https://a.b/c\n{}", "K=a:b\n".repeat(12));
    assert!(EnvView::parse(&plain_err_line0_badkey).is_err());
    assert!(EnvConfig::from_dotenv_str(&plain_err_line0_badkey).is_err());
    assert!(DotenvParser::parse_bytes_into(plain_err_line0_badkey.as_bytes(), &mut pairs).is_err());
    let plain_err_line0_emptykey: String = format!("=https://a.b/c\n{}", "K=a:b\n".repeat(12));
    assert!(EnvView::parse(&plain_err_line0_emptykey).is_err());
    assert!(EnvConfig::from_dotenv_str(&plain_err_line0_emptykey).is_err());
    assert!(
        DotenvParser::parse_bytes_into(plain_err_line0_emptykey.as_bytes(), &mut pairs).is_err()
    );
    let plain_err_mid_noeq: String = format!("A=a:b\nno_eq:url\n{}", "K=a:b\n".repeat(12));
    assert!(EnvView::parse(&plain_err_mid_noeq).is_err());
    assert!(EnvConfig::from_dotenv_str(&plain_err_mid_noeq).is_err());
    assert!(DotenvParser::parse_bytes_into(plain_err_mid_noeq.as_bytes(), &mut pairs).is_err());
    let plain_err_mid_emptykey: String = format!("A=a:b\n=a:b\n{}", "K=a:b\n".repeat(12));
    assert!(EnvView::parse(&plain_err_mid_emptykey).is_err());
    assert!(EnvConfig::from_dotenv_str(&plain_err_mid_emptykey).is_err());
    assert!(DotenvParser::parse_bytes_into(plain_err_mid_emptykey.as_bytes(), &mut pairs).is_err());
    let plain_err_mid_digitkey: String = format!("A=a:b\n1K=a:b\n{}", "K=a:b\n".repeat(12));
    assert!(EnvView::parse(&plain_err_mid_digitkey).is_err());
    assert!(EnvConfig::from_dotenv_str(&plain_err_mid_digitkey).is_err());
    assert!(DotenvParser::parse_bytes_into(plain_err_mid_digitkey.as_bytes(), &mut pairs).is_err());
    let plain_exact_64_tail: String = format!(
        "{}={}\n{}={}\n",
        "K".repeat(20),
        "a:b/".repeat(10),
        "M".repeat(61),
        "a:b"
    );
    let pv3: EnvView<'_> = EnvView::parse(&plain_exact_64_tail).unwrap();
    assert_eq!(pv3.len(), 2);
    assert_eq!(
        EnvConfig::from_dotenv_str(&plain_exact_64_tail)
            .unwrap()
            .len(),
        2
    );
    DotenvParser::parse_bytes_into(plain_exact_64_tail.as_bytes(), &mut pairs).unwrap();
    assert_eq!(pairs.len(), 2);
    let plain_exact_64_end: String = format!(
        "{}={}\n{}",
        "K".repeat(3),
        "a:b/".repeat(14),
        "M=a:b\n".repeat(12)
    );
    let pv4: EnvView<'_> = EnvView::parse(&plain_exact_64_end).unwrap();
    assert_eq!(pv4.len(), 2);
    assert_eq!(
        EnvConfig::from_dotenv_str(&plain_exact_64_end)
            .unwrap()
            .len(),
        2
    );
    DotenvParser::parse_bytes_into(plain_exact_64_end.as_bytes(), &mut pairs).unwrap();
    assert_eq!(pairs.len(), 13);
    let plain_carry_no_eq_block: String = format!("A=a:b\n{}=https://x.y\n", "K".repeat(62));
    let pv5: EnvView<'_> = EnvView::parse(&plain_carry_no_eq_block).unwrap();
    assert_eq!(pv5.len(), 2);
    assert_eq!(
        EnvConfig::from_dotenv_str(&plain_carry_no_eq_block)
            .unwrap()
            .len(),
        2
    );
    DotenvParser::parse_bytes_into(plain_carry_no_eq_block.as_bytes(), &mut pairs).unwrap();
    assert_eq!(pairs.len(), 2);
    let plain_carry_eq_block: String = format!("A=a:b\n{}={}\n", "K".repeat(55), "a:b/".repeat(20));
    let pv6: EnvView<'_> = EnvView::parse(&plain_carry_eq_block).unwrap();
    assert_eq!(pv6.len(), 2);
    assert_eq!(
        EnvConfig::from_dotenv_str(&plain_carry_eq_block)
            .unwrap()
            .len(),
        2
    );
    DotenvParser::parse_bytes_into(plain_carry_eq_block.as_bytes(), &mut pairs).unwrap();
    assert_eq!(pairs.len(), 2);
    let plain_carry_key_end_64: String = format!("A=a:b\n{}={}\n", "K".repeat(58), "https://x.y");
    let pv7: EnvView<'_> = EnvView::parse(&plain_carry_key_end_64).unwrap();
    assert_eq!(pv7.len(), 2);
    assert_eq!(
        EnvConfig::from_dotenv_str(&plain_carry_key_end_64)
            .unwrap()
            .len(),
        2
    );
    DotenvParser::parse_bytes_into(plain_carry_key_end_64.as_bytes(), &mut pairs).unwrap();
    assert_eq!(pairs.len(), 2);
    assert_eq!(
        EnvConfig::from_dotenv_str(&plain_lf0_long_val)
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn test_dotenv_duration_u64_lengths_and_simd_get_list_r56() {
    let doc: &str = concat!(
        "D_MAX=18446744073709551615ms\n",
        "D_OVF=18446744073709551616ms\n",
        "D_BAD20=1844674407370955161ams\n",
        "D_BADSHORT=12x3ms\n",
        "D_EMPTY=ms\n",
        "LIST_LONG=alpha, beta, gamma, delta, epsilon, zeta, eta, theta, iota, kappa, , trailing,\n",
        "LIST_EMPTY=   \n",
    );
    let cfg: EnvConfig = EnvConfig::from_dotenv_str(doc).unwrap();
    assert_eq!(
        cfg.get_duration_or("D_MAX", Duration::ZERO).unwrap(),
        Duration::from_millis(u64::MAX)
    );
    assert!(cfg.get_duration_or("D_OVF", Duration::ZERO).is_err());
    assert!(cfg.get_duration_or("D_BAD20", Duration::ZERO).is_err());
    assert!(cfg.get_duration_or("D_BADSHORT", Duration::ZERO).is_err());
    assert!(cfg.get_duration_or("D_EMPTY", Duration::ZERO).is_err());
    assert_eq!(
        cfg.get_list("LIST_LONG"),
        vec![
            "alpha", "beta", "gamma", "delta", "epsilon", "zeta", "eta", "theta", "iota", "kappa",
            "trailing"
        ]
    );
    assert!(cfg.get_list("LIST_EMPTY").is_empty());
    assert!(cfg.get_list("LIST_MISSING").is_empty());
}

#[test]
fn test_dotenv_single_pass_dq_unescape_stack_heap_and_errors_r59() {
    let base_doc: &str = "NAME=world\n";
    let long_esc_plain: String = format!(
        "{base_doc}LONG_PLAIN=\"{}\\n\\r\\t\\\"\\\\\\x\\é{}\"\n",
        "a".repeat(300),
        "b".repeat(250)
    );
    let cfg_plain: EnvConfig = EnvConfig::from_dotenv_str(&long_esc_plain).unwrap();
    assert_eq!(
        cfg_plain.get("LONG_PLAIN"),
        Some(format!("{}\n\r\t\"\\xé{}", "a".repeat(300), "b".repeat(250)).as_str())
    );
    let long_esc_var: String = format!(
        "{base_doc}LONG_VAR=\"{}\\n${{NAME}}\\$100{}\"\n",
        "c".repeat(300),
        "d".repeat(250)
    );
    let cfg_var: EnvConfig = EnvConfig::from_dotenv_str(&long_esc_var).unwrap();
    assert_eq!(
        cfg_var.get("LONG_VAR"),
        Some(format!("{}\nworld\\$100{}", "c".repeat(300), "d".repeat(250)).as_str())
    );
    let stack_esc_var: &str = "NAME=world\nSHORT=\"\\n$NAME\\$5\"\nLEAD_BSLASH=\"\\nhello\"\n";
    let cfg_stack: EnvConfig = EnvConfig::from_dotenv_str(stack_esc_var).unwrap();
    assert_eq!(cfg_stack.get("SHORT"), Some("\nworld\\$5"));
    assert_eq!(cfg_stack.get("LEAD_BSLASH"), Some("\nhello"));
    assert!(EnvConfig::from_dotenv_str("BAD_EOF=\"abc\\").is_err());
    assert!(EnvConfig::from_dotenv_str("BAD_AFTER_ESC=\"abc\\n").is_err());
    assert!(EnvConfig::from_dotenv_str("BAD_UNCLOSED=\"abc\\ndef").is_err());
    let long_unclosed: String = format!("BAD_LONG=\"{}\\n{}", "e".repeat(300), "f".repeat(250));
    assert!(EnvConfig::from_dotenv_str(&long_unclosed).is_err());
    let view_plain: EnvView<'_> = EnvView::parse(&long_esc_plain).unwrap();
    assert_eq!(
        view_plain.get("LONG_PLAIN"),
        Some(format!("{}\n\r\t\"\\xé{}", "a".repeat(300), "b".repeat(250)).as_str())
    );
    let view_var: EnvView<'_> = EnvView::parse(&long_esc_var).unwrap();
    assert_eq!(
        view_var.get("LONG_VAR"),
        Some(format!("{}\nworld\\$100{}", "c".repeat(300), "d".repeat(250)).as_str())
    );
    let view_stack: EnvView<'_> = EnvView::parse(stack_esc_var).unwrap();
    assert_eq!(view_stack.get("SHORT"), Some("\nworld\\$5"));
    assert_eq!(view_stack.get("LEAD_BSLASH"), Some("\nhello"));
}

#[test]
fn test_dotenv_prefixed_heap_and_parse_u64_ascii_r61() {
    let mut doc: String = String::new();
    let mut i: usize = 0;
    while i < 40 {
        doc.push_str(&format!("APP_KEY_{i:02}=val_{i:02}\n"));
        i += 1;
    }
    let long_suffix: String = "Z".repeat(70);
    doc.push_str(&format!("APP_{long_suffix}=long_ok\n"));
    doc.push_str(concat!(
        "D1=5ms\n",
        "D1_BAD=xms\n",
        "D2=12ms\n",
        "D2_B0=a2ms\n",
        "D2_B1=1ams\n",
        "D3=123ms\n",
        "D3_B0=a23ms\n",
        "D3_B1=1a3ms\n",
        "D3_B2=12ams\n",
        "D4=1234ms\n",
        "D4_B0=a234ms\n",
        "D4_B1=1a34ms\n",
        "D4_B2=12a4ms\n",
        "D4_B3=123ams\n",
        "D5=12345ms\n",
        "D5_B0=a2345ms\n",
        "D5_B1=1a345ms\n",
        "D5_B2=12a45ms\n",
        "D5_B3=123a5ms\n",
        "D5_B4=1234ams\n",
        "D8=12345678ms\n",
        "D19=1234567890123456789ms\n",
    ));
    let cfg: EnvConfig = EnvConfig::from_dotenv_str(&doc).unwrap();
    let prefixed: EnvConfig = cfg.clone().with_prefix("APP_");
    assert_eq!(prefixed.get("KEY_00"), Some("val_00"));
    assert_eq!(prefixed.get("KEY_39"), Some("val_39"));
    assert_eq!(prefixed.get("MISSING_KEY"), None);
    assert_eq!(prefixed.get(&long_suffix), Some("long_ok"));
    assert_eq!(
        cfg.get_duration_or("D1", Duration::ZERO).unwrap(),
        Duration::from_millis(5)
    );
    assert_eq!(
        cfg.get_duration_or("D2", Duration::ZERO).unwrap(),
        Duration::from_millis(12)
    );
    assert_eq!(
        cfg.get_duration_or("D3", Duration::ZERO).unwrap(),
        Duration::from_millis(123)
    );
    assert_eq!(
        cfg.get_duration_or("D4", Duration::ZERO).unwrap(),
        Duration::from_millis(1234)
    );
    assert_eq!(
        cfg.get_duration_or("D5", Duration::ZERO).unwrap(),
        Duration::from_millis(12345)
    );
    assert_eq!(
        cfg.get_duration_or("D8", Duration::ZERO).unwrap(),
        Duration::from_millis(12_345_678)
    );
    assert_eq!(
        cfg.get_duration_or("D19", Duration::ZERO).unwrap(),
        Duration::from_millis(1_234_567_890_123_456_789)
    );
    for bad in [
        "D1_BAD", "D2_B0", "D2_B1", "D3_B0", "D3_B1", "D3_B2", "D4_B0", "D4_B1", "D4_B2", "D4_B3",
        "D5_B0", "D5_B1", "D5_B2", "D5_B3", "D5_B4",
    ] {
        assert!(cfg.get_duration_or(bad, Duration::ZERO).is_err());
    }
}

#[test]
fn test_dotenv_indexed_simd_parse_or_ints_and_list64_r63() {
    let mut doc: String = String::new();
    let mut i: usize = 0;
    while i < 70 {
        doc.push_str(&format!("PRE_{i:02}=val_{i:02}\n"));
        i += 1;
    }
    doc.push_str("REF_LATE=${PRE_05}\n");
    doc.push_str("REF_MISS=${NO_SUCH_KEY:-fallback}\n");
    doc.push_str("REF_SELF=${REF_LATE}\n");
    doc.push_str("CLEAN_A=11111111111111111111111111111111\n");
    doc.push_str("CLEAN_B=22222222222222222222222222222222\n");
    doc.push_str("CLEAN_C=33333333333333333333333333333333\n");
    doc.push_str("# comment after indexed transition\n");
    doc.push('\n');
    doc.push_str("URL_IDX=https://api.example.com:8443/v1/items\n");
    doc.push_str("QUOTED_IDX=\"hello world\"\n");
    doc.push_str("CRLF_IDX=win_val\r\n");
    doc.push_str(&format!("LONG_KEY_{}=long_val\n", "K".repeat(70)));
    doc.push_str(&format!("LONG_VAL_IDX={}\n", "v".repeat(75)));
    doc.push_str(&format!("CARRY_EQ_{}={}\n", "M".repeat(52), "x".repeat(30)));
    doc.push_str("1DIGIT_KEY_ERR_SKIP_GUARD=ok\n");
    let valid_doc: String = doc.replace("1DIGIT_KEY_ERR_SKIP_GUARD=ok\n", "FINAL_OK=yes\n");
    let cfg: EnvConfig = EnvConfig::from_dotenv_str(&valid_doc).unwrap();
    assert_eq!(cfg.get("REF_LATE"), Some("val_05"));
    assert_eq!(cfg.get("REF_MISS"), Some("fallback"));
    assert_eq!(cfg.get("REF_SELF"), Some("val_05"));
    assert_eq!(cfg.get("CLEAN_A"), Some("11111111111111111111111111111111"));
    assert_eq!(
        cfg.get("URL_IDX"),
        Some("https://api.example.com:8443/v1/items")
    );
    assert_eq!(cfg.get("QUOTED_IDX"), Some("hello world"));
    assert_eq!(cfg.get("CRLF_IDX"), Some("win_val"));
    assert_eq!(cfg.get("FINAL_OK"), Some("yes"));
    let view: EnvView<'_> = EnvView::parse(&valid_doc).unwrap();
    assert_eq!(view.get("REF_LATE"), Some("val_05"));
    assert_eq!(view.get("REF_SELF"), Some("val_05"));
    assert_eq!(view.get("QUOTED_IDX"), Some("hello world"));
    assert_eq!(view.get("CRLF_IDX"), Some("win_val"));
    assert_eq!(view.get("FINAL_OK"), Some("yes"));
    let err_doc: String = format!("{valid_doc}NO_EQUALS_AFTER_INDEX\n{}", "A=1\n".repeat(20));
    assert!(EnvConfig::from_dotenv_str(&err_doc).is_err());
    assert!(EnvView::parse(&err_doc).is_err());
    let mut merged: EnvConfig = EnvConfig::from_dotenv_str("INIT=1\n").unwrap();
    assert_eq!(merged.get("INIT"), Some("1"));
    let tmp_path: PathBuf = temp_dir().join("dotenv_typed_indexed_simd_r63.env");
    let merge_body: String = format!(
        "M1=one\nM2=two\n# comment\n\nM_Q=\"quoted\"\nM_CR=cr\r\n{}={}\nM_URL=https://a.b/c\n",
        "A".repeat(66),
        "b".repeat(20)
    );
    write(&tmp_path, &merge_body).unwrap();
    merged.merge_dotenv_file(&tmp_path).unwrap();
    let _: io::Result<()> = remove_file(&tmp_path);
    assert_eq!(merged.get("M1"), Some("one"));
    assert_eq!(merged.get("M_Q"), Some("quoted"));
    assert_eq!(merged.get("M_CR"), Some("cr"));
    assert_eq!(merged.get("M_URL"), Some("https://a.b/c"));
    let int_doc: String = format!(
        concat!(
            "U64=18446744073709551615\n",
            "USIZE=424242\n",
            "U32=4000000000\n",
            "U16=65535\n",
            "U8=255\n",
            "I64_POS=9223372036854775807\n",
            "I64_NEG=-42\n",
            "I64_MIN=-9223372036854775808\n",
            "I64_OVF=9223372036854775808\n",
            "I64_UND=-9223372036854775809\n",
            "ISIZE=-1234\n",
            "I32=-100000\n",
            "I16=-32000\n",
            "I8=-128\n",
            "FLT=3.25\n",
            "BAD=not_a_number\n",
            "LIST_WIDE={},a, b , , c,d,{}\n",
        ),
        "x".repeat(70),
        "y".repeat(70)
    );
    let icfg: EnvConfig = EnvConfig::from_dotenv_str(&int_doc).unwrap();
    assert_eq!(icfg.parse_or::<u64>("U64", 0).unwrap(), u64::MAX);
    assert_eq!(icfg.parse_or::<usize>("USIZE", 0).unwrap(), 424_242);
    assert_eq!(icfg.parse_or::<u32>("U32", 0).unwrap(), 4_000_000_000);
    assert_eq!(icfg.parse_or::<u16>("U16", 0).unwrap(), 65_535);
    assert_eq!(icfg.parse_or::<u8>("U8", 0).unwrap(), 255);
    assert_eq!(icfg.parse_or::<i64>("I64_POS", 0).unwrap(), i64::MAX);
    assert_eq!(icfg.parse_or::<i64>("I64_NEG", 0).unwrap(), -42);
    assert_eq!(icfg.parse_or::<i64>("I64_MIN", 0).unwrap(), i64::MIN);
    assert!(icfg.parse_or::<i64>("I64_OVF", 0).is_err());
    assert!(icfg.parse_or::<i64>("I64_UND", 0).is_err());
    assert_eq!(icfg.parse_or::<isize>("ISIZE", 0).unwrap(), -1234);
    assert_eq!(icfg.parse_or::<i32>("I32", 0).unwrap(), -100_000);
    assert_eq!(icfg.parse_or::<i16>("I16", 0).unwrap(), -32_000);
    assert_eq!(icfg.parse_or::<i8>("I8", 0).unwrap(), -128);
    assert_eq!(icfg.parse_or::<f64>("FLT", 0.0).unwrap(), 3.25);
    assert!(icfg.parse_or::<u8>("U64", 0).is_err());
    assert!(icfg.parse_or::<u16>("U32", 0).is_err());
    assert!(icfg.parse_or::<i8>("I32", 0).is_err());
    assert!(icfg.parse_or::<i16>("I32", 0).is_err());
    assert!(icfg.parse_or::<i32>("I64_POS", 0).is_err());
    assert!(icfg.parse_or::<u64>("BAD", 0).is_err());
    assert!(icfg.parse_or::<i64>("BAD", 0).is_err());
    let wide_list: Vec<String> = icfg.get_list("LIST_WIDE");
    assert_eq!(wide_list.len(), 6);
    assert_eq!(wide_list[1], "a");
    assert_eq!(wide_list[2], "b");
    assert_eq!(wide_list[3], "c");
    assert_eq!(wide_list[4], "d");
    let mut dup_doc: String = String::new();
    let mut di: usize = 0;
    while di < 70 {
        dup_doc.push_str(&format!("DUP_{di:02}=first_{di:02}\n"));
        di += 1;
    }
    dup_doc.push_str("DUP_00=second_00\nREF_DUP=${DUP_00}\n");
    dup_doc.push_str(&format!("EXACT_64_PAD={}\n", "a".repeat(50)));
    dup_doc.push_str(&format!("VERY_LONG_VAL={}\n", "v".repeat(140)));
    let dup_cfg: EnvConfig = EnvConfig::from_dotenv_str(&dup_doc).unwrap();
    assert_eq!(dup_cfg.get("REF_DUP"), Some("second_00"));
    let dup_view: EnvView<'_> = EnvView::parse(&dup_doc).unwrap();
    assert_eq!(dup_view.get("REF_DUP"), Some("second_00"));
    let idx_err_empty_key: String = format!("{dup_doc}=bad\n{}", "A=1\n".repeat(20));
    assert!(EnvConfig::from_dotenv_str(&idx_err_empty_key).is_err());
    assert!(EnvView::parse(&idx_err_empty_key).is_err());
    let idx_err_digit_key: String = format!("{dup_doc}1BAD=v\n{}", "A=1\n".repeat(20));
    assert!(EnvConfig::from_dotenv_str(&idx_err_digit_key).is_err());
    assert!(EnvView::parse(&idx_err_digit_key).is_err());
    let mut exact64_view_doc: String = String::new();
    let mut vi: usize = 0;
    while vi < 70 {
        exact64_view_doc.push_str(&format!("VW_{vi:02}=val_{vi:02}\n"));
        vi += 1;
    }
    exact64_view_doc.push_str("VW_REF=${VW_01}\n");
    exact64_view_doc.push_str(&format!(
        "{}={}\n{}={}\n",
        "K".repeat(31),
        "v".repeat(31),
        "M".repeat(31),
        "w".repeat(31)
    ));
    let exact64_view: EnvView<'_> = EnvView::parse(&exact64_view_doc).unwrap();
    assert_eq!(exact64_view.get("VW_REF"), Some("val_01"));
    assert_eq!(
        exact64_view.get(&"K".repeat(31)),
        Some("v".repeat(31).as_str())
    );
    let mut empty_idx: EnvConfig = EnvConfig::new();
    assert_eq!(empty_idx.get("MISSING"), None);
    let tmp_empty: PathBuf = temp_dir().join("dotenv_typed_empty_idx_r63.env");
    write(&tmp_empty, "X=${MISSING:-def}\n").unwrap();
    empty_idx.merge_dotenv_file(&tmp_empty).unwrap();
    let _: io::Result<()> = remove_file(&tmp_empty);
    assert_eq!(empty_idx.get("X"), Some("def"));
    let mut exact64_cfg: EnvConfig = EnvConfig::from_dotenv_str("A=1\n").unwrap();
    assert_eq!(exact64_cfg.get("A"), Some("1"));
    let tmp_e64: PathBuf = temp_dir().join("dotenv_typed_exact64_idx_r63.env");
    let exact_block: String = format!(
        "{}={}\n{}={}\n",
        "K".repeat(31),
        "v".repeat(31),
        "M".repeat(31),
        "w".repeat(31)
    );
    write(&tmp_e64, &exact_block).unwrap();
    exact64_cfg.merge_dotenv_file(&tmp_e64).unwrap();
    let _: io::Result<()> = remove_file(&tmp_e64);
    assert_eq!(
        exact64_cfg.get(&"K".repeat(31)),
        Some("v".repeat(31).as_str())
    );
}

#[test]
fn test_dotenv_sink_squote_non_closing_tail_r67() {
    let doc: String = format!(
        "A='val' # comment\nB=\"double_ok\"\nC='single_ok'\nD={}\n",
        "x".repeat(48)
    );
    let cfg: EnvConfig = EnvConfig::from_dotenv_str(&doc).unwrap();
    assert_eq!(cfg.get("A"), Some("val"));
    assert_eq!(cfg.get("B"), Some("double_ok"));
    assert_eq!(cfg.get("C"), Some("single_ok"));
}

#[test]
fn test_dotenv_quoted_block_fast_paths_r73() {
    let mut doc: String = String::new();
    doc.push_str("DQ_CLEAN=\"alpha_123\"\n");
    doc.push_str("SQ_CLEAN='beta_456'\n");
    doc.push_str("EMPTY=\n");
    doc.push_str("SP_VAL= \n");
    doc.push_str("UNBAL=foo\"\n");
    doc.push_str("CROSS_SQ='single_value_crossing_the_64_byte_simd_block_boundary_here'\n");
    doc.push_str("SQ_SPACE='hello # world'\n");
    doc.push_str("DQ_SPACE=\"hello world\"\n");
    doc.push_str("CROSS_DQ=\"double_value_crossing_the_next_64_byte_simd_block_boundary\"\n");
    doc.push_str("SP_VAL2= \n");
    doc.push_str("TAIL_PLAIN=done_value_padding_for_full_64_byte_block_end_0123456789\n");
    let mut pairs: Vec<(&[u8], &[u8])> = Vec::new();
    DotenvParser::parse_bytes_into(doc.as_bytes(), &mut pairs).unwrap();
    assert_eq!(pairs.len(), 11);
    assert_eq!(pairs[0], (b"DQ_CLEAN".as_slice(), b"alpha_123".as_slice()));
    assert_eq!(pairs[1], (b"SQ_CLEAN".as_slice(), b"beta_456".as_slice()));
    assert_eq!(pairs[2], (b"EMPTY".as_slice(), b"".as_slice()));
    assert_eq!(pairs[3], (b"SP_VAL".as_slice(), b"".as_slice()));
    assert_eq!(
        pairs[6],
        (b"SQ_SPACE".as_slice(), b"hello # world".as_slice())
    );
    assert_eq!(
        pairs[7],
        (b"DQ_SPACE".as_slice(), b"hello world".as_slice())
    );
    let view: EnvView<'_> = EnvView::parse(&doc).unwrap();
    assert_eq!(view.get("DQ_CLEAN"), Some("alpha_123"));
    assert_eq!(view.get("SQ_CLEAN"), Some("beta_456"));
    assert_eq!(view.get("SQ_SPACE"), Some("hello # world"));
    assert_eq!(view.get("DQ_SPACE"), Some("hello world"));
    assert_eq!(
        view.get("CROSS_SQ"),
        Some("single_value_crossing_the_64_byte_simd_block_boundary_here")
    );
    assert_eq!(
        view.get("CROSS_DQ"),
        Some("double_value_crossing_the_next_64_byte_simd_block_boundary")
    );
    let cfg: EnvConfig = EnvConfig::from_dotenv_str(&doc).unwrap();
    assert_eq!(cfg.get("DQ_CLEAN"), Some("alpha_123"));
    assert_eq!(cfg.get("SQ_CLEAN"), Some("beta_456"));
    assert_eq!(cfg.get("SQ_SPACE"), Some("hello # world"));
    let mut cfg_idx: EnvConfig = EnvConfig::from_dotenv_str("SEED=1\n").unwrap();
    assert_eq!(cfg_idx.get("SEED"), Some("1"));
    let tmp_idx: PathBuf = temp_dir().join("dotenv_typed_quoted_block_idx_r73.env");
    write(&tmp_idx, &doc).unwrap();
    cfg_idx.merge_dotenv_file(&tmp_idx).unwrap();
    let _: io::Result<()> = remove_file(&tmp_idx);
    assert_eq!(cfg_idx.get("DQ_CLEAN"), Some("alpha_123"));
    assert_eq!(cfg_idx.get("SQ_CLEAN"), Some("beta_456"));
    assert_eq!(cfg_idx.get("SQ_SPACE"), Some("hello # world"));
    assert_eq!(cfg_idx.get("SP_VAL"), Some(""));
}

#[test]
fn test_env_view_to_btree_map_dedup_and_bloom_fp_r80() {
    let dup_doc: &str = "A=1\nB=2\nA=3\nC=4\nB=5\n";
    let dup_view: EnvView<'_> = EnvView::parse(dup_doc).unwrap();
    let dup_map: BTreeMap<String, String> = dup_view.to_btree_map();
    assert_eq!(dup_map.len(), 3);
    assert_eq!(dup_map.get("A").map(String::as_str), Some("3"));
    assert_eq!(dup_map.get("B").map(String::as_str), Some("5"));
    assert_eq!(dup_map.get("C").map(String::as_str), Some("4"));
    let mut bloom_doc: String = String::with_capacity(24_000);
    bloom_doc.push_str("zzzzzzzz=0\n");
    let mut idx: usize = 0;
    while idx < 1_000 {
        bloom_doc.push_str(&format!("Z_BLOOM_FP_{idx:04}=v{idx}\n"));
        idx += 1;
    }
    let bloom_view: EnvView<'_> = EnvView::parse(&bloom_doc).unwrap();
    let bloom_map: BTreeMap<String, String> = bloom_view.to_btree_map();
    assert_eq!(bloom_map.len(), 1_001);
    assert_eq!(
        bloom_map.get("Z_BLOOM_FP_0999").map(String::as_str),
        Some("v999")
    );
}

#[test]
fn test_parse_bytes_into_simd_dquote_escapes_and_hash_comments_r81() {
    let mut pairs: Vec<(&[u8], &[u8])> = Vec::new();
    let doc: &str = "DQ_LONG=\"abcdefghijklmnopqrstuvwxyz0123456789_plain_value\"\n\
         DQ_ESC=\"prefix_0123456789_\\\"escaped\\\"_\\\\_tail_0123456789\"\n\
         DQ_DOLLAR=\"prefix_0123456789_$VAR_after_0123456789\"\n\
         UNQ_PLAIN=service.internal:8080/api/v1/health/ready/check\n\
         UNQ_HASH_MID=service.internal:8080/path#frag#2_still_value\n\
         UNQ_HASH_SP=service.internal:8080/path#frag # trailing comment\n\
         UNQ_HASH_TAB=service.internal:8080/api/v1/status\t# tab comment\n";
    DotenvParser::parse_bytes_into(doc.as_bytes(), &mut pairs).unwrap();
    assert_eq!(pairs.len(), 7);
    assert_eq!(
        pairs[0].1,
        b"abcdefghijklmnopqrstuvwxyz0123456789_plain_value"
    );
    assert_eq!(
        pairs[1].1,
        b"prefix_0123456789_\\\"escaped\\\"_\\\\_tail_0123456789"
    );
    assert_eq!(pairs[2].1, b"prefix_0123456789_$VAR_after_0123456789");
    assert_eq!(
        pairs[3].1,
        b"service.internal:8080/api/v1/health/ready/check"
    );
    assert_eq!(pairs[4].1, b"service.internal:8080/path#frag#2_still_value");
    assert_eq!(pairs[5].1, b"service.internal:8080/path#frag");
    assert_eq!(
        pairs[6].1,
        b"service.internal:8080/api/v1/status\t# tab comment"
    );
    let unclosed_doc: &str = "DQ_UNCLOSED=\"unclosed_0123456789_0123456789_trailing\\";
    assert!(DotenvParser::parse_bytes_into(unclosed_doc.as_bytes(), &mut pairs).is_err());
    let unclosed_plain: &str = "DQ_UNCLOSED2=\"unclosed_0123456789_0123456789_plain";
    assert!(DotenvParser::parse_bytes_into(unclosed_plain.as_bytes(), &mut pairs).is_err());
}

#[test]
fn test_duration_swar_8digit_and_trim_end_r93() {
    let doc: &str = "\
        D8=12345678ms\n\
        D12=123456789012  s\n\
        D16=1234567890123456ms\n\
        D19=1234567890123456789\n\
        DM=5  m\n\
        DH=2  h\n\
        BAD8=1234x678ms\n\
        BAD12=12345678ab12ms\n\
        BAD10=123456789xms\n";
    let cfg: EnvConfig = EnvConfig::from_dotenv_str(doc).unwrap();
    assert_eq!(
        cfg.get_duration_or("D8", Duration::ZERO).unwrap(),
        Duration::from_millis(12_345_678)
    );
    assert_eq!(
        cfg.get_duration_or("D12", Duration::ZERO).unwrap(),
        Duration::from_secs(123_456_789_012)
    );
    assert_eq!(
        cfg.get_duration_or("D16", Duration::ZERO).unwrap(),
        Duration::from_millis(1_234_567_890_123_456)
    );
    assert_eq!(
        cfg.get_duration_or("D19", Duration::ZERO).unwrap(),
        Duration::from_millis(1_234_567_890_123_456_789)
    );
    assert_eq!(
        cfg.get_duration_or("DM", Duration::ZERO).unwrap(),
        Duration::from_secs(300)
    );
    assert_eq!(
        cfg.get_duration_or("DH", Duration::ZERO).unwrap(),
        Duration::from_secs(7200)
    );
    assert!(cfg.get_duration_or("BAD8", Duration::ZERO).is_err());
    assert!(cfg.get_duration_or("BAD12", Duration::ZERO).is_err());
    assert!(cfg.get_duration_or("BAD10", Duration::ZERO).is_err());
}
