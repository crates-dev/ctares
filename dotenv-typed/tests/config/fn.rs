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
    assert!(parse_dotenv("NO_EQUALS_SIGN").is_err());
    assert!(parse_dotenv("123BAD=val").is_err());
    assert!(parse_dotenv("KEY=\"unclosed").is_err());
    assert!(parse_dotenv("KEY='unclosed").is_err());
    assert!(parse_dotenv("KEY=\"trailing\\").is_err());
    assert!(parse_dotenv("export   ").is_err());
    assert!(parse_dotenv("FOO BAR=baz").is_err());
    assert!(parse_dotenv("FOO BAR").is_err());
    assert!(parse_dotenv("FOO   ").is_err());
    assert!(parse_dotenv("123NOEQ").is_err());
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
    let syntax_err: EnvError = parse_dotenv("NO_EQ").unwrap_err();
    assert!(format!("{io_err}").starts_with("failed to read .env file: "));
    assert!(format!("{missing_err}").contains("ABSENT"));
    assert!(format!("{parse_err}").contains("N_BAD"));
    assert!(format!("{syntax_err}").contains("line 1"));
    let parsed_map: BTreeMap<String, String> = parse_dotenv("A=1\nB=$A\n").unwrap();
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
}
