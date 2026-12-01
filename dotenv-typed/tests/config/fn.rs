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
}
