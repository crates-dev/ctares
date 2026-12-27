use super::*;

fn create_test_jwt_service() -> JwtService {
    let config: JwtConfig = JwtConfig::new(
        "test_secret_key".to_string(),
        3600,
        "test_issuer".to_string(),
    );
    JwtService::from(config)
}

#[test]
fn test_extra_claims_creation() {
    let claims: ExtraJwtClaims =
        ExtraJwtClaims::new("test_subject".to_string(), "test_issuer".to_string(), 3600);
    assert_eq!(claims.get_sub(), "test_subject");
    assert_eq!(claims.get_iss(), "test_issuer");
    assert!(claims.get_extra().is_empty());
}

#[test]
fn test_extra_claims_with_extra() {
    let mut extra: HashMap<String, Value> = HashMap::new();
    extra.insert("user_id".to_string(), json!(12345));
    extra.insert("role".to_string(), json!("admin"));
    extra.insert("is_active".to_string(), json!(true));
    extra.insert("metadata".to_string(), json!({"key": "value"}));
    let claims: ExtraJwtClaims =
        ExtraJwtClaims::new("test_subject".to_string(), "test_issuer".to_string(), 3600)
            .extend_extra(extra.clone());
    assert_eq!(claims.get("user_id"), Some(&json!(12345)));
    assert_eq!(claims.get("role"), Some(&json!("admin")));
    assert_eq!(claims.get("is_active"), Some(&json!(true)));
    assert_eq!(claims.get("metadata"), Some(&json!({"key": "value"})));
    assert!(claims.contains_key("user_id"));
    assert!(!claims.contains_key("non_existent"));
}

#[test]
fn test_generate_and_validate_token_with_extra_claims() {
    let jwt_service: JwtService = create_test_jwt_service();
    let mut extra: HashMap<String, Value> = HashMap::new();
    extra.insert("user_id".to_string(), json!(12345));
    extra.insert("role".to_string(), json!("admin"));
    let token_result: Result<JwtToken, String> =
        jwt_service.generate_token_with_extra_claims("test_user", extra.clone());
    assert!(token_result.is_ok());
    let token: JwtToken = token_result.unwrap();
    assert!(!token.get_token().is_empty());
    assert_eq!(token.get_token_type(), "Bearer");
    let validation_result: Result<ExtraJwtClaims, JwtValidationError> =
        jwt_service.validate_token_with_extra_claims(token.get_token());
    assert!(validation_result.is_ok());
    let claims: ExtraJwtClaims = validation_result.unwrap();
    assert_eq!(claims.get_sub(), "test_user");
    assert_eq!(claims.get("user_id"), Some(&json!(12345)));
    assert_eq!(claims.get("role"), Some(&json!("admin")));
}

#[test]
fn test_get_from_token() {
    let jwt_service: JwtService = create_test_jwt_service();
    let mut extra: HashMap<String, Value> = HashMap::new();
    extra.insert("department".to_string(), json!("engineering"));
    let token: JwtToken = jwt_service
        .generate_token_with_extra_claims("employee_123", extra)
        .unwrap();
    let dept_result: Result<Option<Value>, JwtValidationError> =
        jwt_service.get_from_token(token.get_token(), "department");
    assert!(dept_result.is_ok());
    assert_eq!(dept_result.unwrap(), Some(json!("engineering")));
    let non_existent_result: Result<Option<Value>, JwtValidationError> =
        jwt_service.get_from_token(token.get_token(), "non_existent");
    assert!(non_existent_result.is_ok());
    assert_eq!(non_existent_result.unwrap(), None);
    let reserved_result: Result<Option<Value>, JwtValidationError> =
        jwt_service.get_from_token(token.get_token(), "sub");
    assert_eq!(reserved_result, Ok(None));
}

#[test]
fn test_standard_token_roundtrip_and_security_rejections() {
    let jwt_service: JwtService = create_test_jwt_service();
    let token: JwtToken = jwt_service.generate_token("user_\"escaped\"\\1").unwrap();
    assert_eq!(token.get_token_type(), "Bearer");
    assert_eq!(token.get_expires_in(), 3600);
    let claims: JwtExtraJwtClaims = jwt_service.validate_token(token.get_token()).unwrap();
    assert_eq!(claims.get_sub(), "user_\"escaped\"\\1");
    assert_eq!(claims.get_iss(), "test_issuer");
    assert_eq!(
        jwt_service
            .get_subject_from_token(token.get_token())
            .unwrap(),
        "user_\"escaped\"\\1"
    );
    assert!(!jwt_service.is_token_expired(token.get_token()).unwrap());
    let wrong_secret_service: JwtService = JwtService::from(JwtConfig::new(
        "wrong_secret_key".to_string(),
        3600,
        "test_issuer".to_string(),
    ));
    assert_eq!(
        wrong_secret_service
            .validate_token(token.get_token())
            .unwrap_err(),
        JwtValidationError::InvalidSignature
    );
    let wrong_issuer_service: JwtService = JwtService::from(JwtConfig::new(
        "test_secret_key".to_string(),
        3600,
        "other_issuer".to_string(),
    ));
    assert_eq!(
        wrong_issuer_service
            .validate_token(token.get_token())
            .unwrap_err(),
        JwtValidationError::InvalidIssuer
    );
    let tampered: String = format!("{}x", token.get_token());
    assert!(jwt_service.validate_token(&tampered).is_err());
}

fn encode_test_b64url(input: &[u8]) -> String {
    let table: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out: Vec<u8> = Vec::with_capacity((input.len() * 4).div_ceil(3));
    let mut idx: usize = 0;
    while idx + 3 <= input.len() {
        let hi: u32 = ((input[idx] as u32) << 16) | ((input[idx + 1] as u32) << 8);
        let chunk: u32 = hi | (input[idx + 2] as u32);
        out.push(table[((chunk >> 18) & 0x3F) as usize]);
        out.push(table[((chunk >> 12) & 0x3F) as usize]);
        out.push(table[((chunk >> 6) & 0x3F) as usize]);
        out.push(table[(chunk & 0x3F) as usize]);
        idx += 3;
    }
    let rem: usize = input.len() - idx;
    if rem == 1 {
        let chunk: u32 = (input[idx] as u32) << 16;
        out.push(table[((chunk >> 18) & 0x3F) as usize]);
        out.push(table[((chunk >> 12) & 0x3F) as usize]);
    } else if rem == 2 {
        let chunk: u32 = ((input[idx] as u32) << 16) | ((input[idx + 1] as u32) << 8);
        out.push(table[((chunk >> 18) & 0x3F) as usize]);
        out.push(table[((chunk >> 12) & 0x3F) as usize]);
        out.push(table[((chunk >> 6) & 0x3F) as usize]);
    }
    String::from_utf8(out).unwrap()
}

fn sign_raw_hs256_payload(payload_json: &str, secret: &[u8]) -> String {
    let header_b64: &str = "eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9";
    let payload_b64: String = encode_test_b64url(payload_json.as_bytes());
    let signing_input: String = format!("{header_b64}.{payload_b64}");
    let sig_b64: String = sign(
        signing_input.as_bytes(),
        &EncodingKey::from_secret(secret).unwrap(),
        Algorithm::HS256,
    )
    .unwrap();
    format!("{signing_input}.{sig_b64}")
}

#[test]
fn test_empty_secret_fallback_keys_reject_hs256_operations() {
    let empty_cfg: JwtConfig = JwtConfig::new(String::new(), 3600, "test_issuer".to_string());
    let empty_svc: JwtService = JwtService::from(empty_cfg);
    assert!(empty_svc.generate_token("user_sub").is_err());
    assert!(empty_svc.validate_token("a.b.c").is_err());
}

#[test]
fn test_unicode_escaped_aud_is_rejected_when_validate_aud_enabled() {
    let jwt_service: JwtService = create_test_jwt_service();
    let payload: &str = r#"{"sub":"u1","iss":"test_issuer","exp":4102444800,"iat":1700000000,"nbf":1700000000,"\u0061ud":"other","role":"admin"}"#;
    let token: String = sign_raw_hs256_payload(payload, b"test_secret_key");
    let expected: JwtValidationError = JwtValidationError::Other("InvalidAudience".to_string());
    assert_eq!(jwt_service.validate_token(&token).unwrap_err(), expected);
    assert_eq!(
        jwt_service
            .validate_token_with_claims::<HashMap<String, Value>, _>(&token)
            .unwrap_err(),
        expected
    );
    assert_eq!(
        jwt_service
            .validate_token_with_extra_claims(&token)
            .unwrap_err(),
        expected
    );
    assert_eq!(
        jwt_service.get_from_token(&token, "role").unwrap_err(),
        expected
    );
    assert!(jwt_service.get_subject_from_token(&token).is_err());
    assert!(jwt_service.is_token_expired(&token).is_err());
}

#[test]
fn test_get_from_token_aud_when_validate_aud_disabled_and_duplicate_keys() {
    let mut jwt_service: JwtService = create_test_jwt_service();
    let mut validation: Validation = Validation::new(Algorithm::HS256);
    validation.validate_aud = false;
    validation.set_issuer(&["test_issuer"]);
    jwt_service.set_validation(validation);
    let mut extra: HashMap<String, Value> = HashMap::new();
    extra.insert("aud".to_string(), json!("my-service"));
    extra.insert("role".to_string(), json!("admin"));
    let token: JwtToken = jwt_service
        .generate_token_with_extra_claims("employee_123", extra)
        .unwrap();
    assert_eq!(
        jwt_service
            .get_from_token(token.get_token(), "aud")
            .unwrap(),
        Some(json!("my-service"))
    );
    let dup_payload: &str = r#"{"sub":"u1","sub":"u2","iss":"test_issuer","exp":4102444800,"iat":1700000000,"role":"admin"}"#;
    let dup_token: String = sign_raw_hs256_payload(dup_payload, b"test_secret_key");
    assert!(
        jwt_service
            .validate_token_with_extra_claims(&dup_token)
            .is_err()
    );
    assert!(jwt_service.get_from_token(&dup_token, "role").is_err());
}

fn sign_raw_hs256_b64(payload_b64: &str, secret: &[u8]) -> String {
    let header_b64: &str = "eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9";
    let signing_input: String = format!("{header_b64}.{payload_b64}");
    let sig_b64: String = sign(
        signing_input.as_bytes(),
        &EncodingKey::from_secret(secret).unwrap(),
        Algorithm::HS256,
    )
    .unwrap();
    format!("{signing_input}.{sig_b64}")
}

fn sign_raw_hs256_bytes(payload_bytes: &[u8], secret: &[u8]) -> String {
    let payload_b64: String = encode_test_b64url(payload_bytes);
    sign_raw_hs256_b64(&payload_b64, secret)
}

fn sign_custom_header_hs256(payload_json: &str, secret: &[u8]) -> String {
    let header_b64: String = encode_test_b64url(br#"{"alg":"HS256","typ":"JWT"}"#);
    let payload_b64: String = encode_test_b64url(payload_json.as_bytes());
    let signing_input: String = format!("{header_b64}.{payload_b64}");
    let sig_b64: String = sign(
        signing_input.as_bytes(),
        &EncodingKey::from_secret(secret).unwrap(),
        Algorithm::HS256,
    )
    .unwrap();
    format!("{signing_input}.{sig_b64}")
}

fn now_secs() -> usize {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as usize
}

#[test]
fn test_models_display_and_error_conversions() {
    let config: JwtConfig = JwtConfig::with_settings("sec".to_string(), 120, "iss_one".to_string());
    assert_eq!(config.get_secret(), "sec");
    assert_eq!(config.get_expiration_seconds(), 120);
    assert_eq!(config.get_issuer(), "iss_one");
    let std_claims: JwtExtraJwtClaims = JwtExtraJwtClaims::new("s1", "i1", 100, 10, 10);
    assert_eq!(std_claims.get_sub(), "s1");
    assert_eq!(std_claims.get_iss(), "i1");
    assert_eq!(std_claims.get_exp(), 100);
    assert_eq!(std_claims.get_iat(), 10);
    assert_eq!(std_claims.get_nbf(), 10);
    let mut extra_claims: ExtraJwtClaims = ExtraJwtClaims::new("s2", "i2", 200)
        .insert("k1".to_string(), json!("v1"))
        .insert("k2".to_string(), json!(42));
    assert_eq!(extra_claims.remove("k1"), Some(json!("v1")));
    assert_eq!(extra_claims.remove("missing"), None);
    assert_eq!(JwtValidationError::Expired.to_string(), "Token has expired");
    assert_eq!(
        JwtValidationError::InvalidSignature.to_string(),
        "Invalid token signature"
    );
    assert_eq!(
        JwtValidationError::InvalidIssuer.to_string(),
        "Invalid token issuer"
    );
    assert_eq!(
        JwtValidationError::InvalidSubject.to_string(),
        "Invalid token subject"
    );
    assert_eq!(
        JwtValidationError::NotYetValid.to_string(),
        "Token is not yet valid"
    );
    assert_eq!(JwtValidationError::Malformed.to_string(), "Malformed token");
    assert_eq!(
        JwtValidationError::Other("custom_err".to_string()).to_string(),
        "custom_err"
    );
    assert_eq!(
        JwtValidationError::from(errors::Error::from(errors::ErrorKind::ExpiredSignature)),
        JwtValidationError::Expired
    );
    assert_eq!(
        JwtValidationError::from(errors::Error::from(errors::ErrorKind::InvalidSignature)),
        JwtValidationError::InvalidSignature
    );
    assert_eq!(
        JwtValidationError::from(errors::Error::from(errors::ErrorKind::InvalidIssuer)),
        JwtValidationError::InvalidIssuer
    );
    assert_eq!(
        JwtValidationError::from(errors::Error::from(errors::ErrorKind::InvalidSubject)),
        JwtValidationError::InvalidSubject
    );
    assert_eq!(
        JwtValidationError::from(errors::Error::from(errors::ErrorKind::ImmatureSignature)),
        JwtValidationError::NotYetValid
    );
    let other_err: JwtValidationError =
        JwtValidationError::from(errors::Error::from(errors::ErrorKind::InvalidToken));
    assert!(matches!(other_err, JwtValidationError::Other(_)));
}

#[test]
fn test_payload_and_key_length_sweeps_for_simd_and_sha256_boundaries() {
    let jwt_service: JwtService = create_test_jwt_service();
    for sub_len in 0..=80usize {
        let sub: String = "a".repeat(sub_len);
        let tok: JwtToken = jwt_service.generate_token(&sub).unwrap();
        let parsed: JwtExtraJwtClaims = jwt_service.validate_token(tok.get_token()).unwrap();
        assert_eq!(parsed.get_sub(), &sub);
    }
    let long_exp_service: JwtService = JwtService::from(JwtConfig::new(
        "test_secret_key".to_string(),
        10_000_000_000,
        "test_issuer".to_string(),
    ));
    let tok_fast_11: JwtToken = long_exp_service.generate_token("u_fast_11").unwrap();
    let tok_fast_11_hit: JwtToken = long_exp_service.generate_token("u_fast_11b").unwrap();
    assert_eq!(
        long_exp_service
            .validate_token(tok_fast_11.get_token())
            .unwrap()
            .get_sub(),
        "u_fast_11"
    );
    assert_eq!(
        long_exp_service
            .validate_token(tok_fast_11_hit.get_token())
            .unwrap()
            .get_sub(),
        "u_fast_11b"
    );
    let long_sub_200: String = "z".repeat(200);
    let tok_slow_11: JwtToken = long_exp_service.generate_token(&long_sub_200).unwrap();
    assert_eq!(
        long_exp_service
            .validate_token(tok_slow_11.get_token())
            .unwrap()
            .get_sub(),
        &long_sub_200
    );
    let escaped_ctrl_sub: String = "a\"b\\c\x01d".to_string();
    let tok_ctrl: JwtToken = jwt_service.generate_token(&escaped_ctrl_sub).unwrap();
    assert_eq!(
        jwt_service
            .validate_token(tok_ctrl.get_token())
            .unwrap()
            .get_sub(),
        &escaped_ctrl_sub
    );
    let ctrl_only_tok: JwtToken = jwt_service.generate_token("ctrl\x01only").unwrap();
    assert_eq!(
        jwt_service
            .validate_token(ctrl_only_tok.get_token())
            .unwrap()
            .get_sub(),
        "ctrl\x01only"
    );
    let slash_only_tok: JwtToken = jwt_service.generate_token("slash\\only").unwrap();
    assert_eq!(
        jwt_service
            .validate_token(slash_only_tok.get_token())
            .unwrap()
            .get_sub(),
        "slash\\only"
    );
    let escaped_iss_service: JwtService = JwtService::from(JwtConfig::new(
        "test_secret_key".to_string(),
        3600,
        "iss\"\\esc".to_string(),
    ));
    let tok_esc_iss: JwtToken = escaped_iss_service.generate_token("plain_sub").unwrap();
    assert_eq!(
        escaped_iss_service
            .validate_token(tok_esc_iss.get_token())
            .unwrap()
            .get_iss(),
        "iss\"\\esc"
    );
    let huge_sub: String = "h".repeat(5000);
    let tok_huge: JwtToken = jwt_service.generate_token(&huge_sub).unwrap();
    assert_eq!(
        jwt_service
            .validate_token(tok_huge.get_token())
            .unwrap()
            .get_sub(),
        &huge_sub
    );
    assert_eq!(
        jwt_service
            .get_subject_from_token(tok_huge.get_token())
            .unwrap(),
        huge_sub
    );
    assert!(!jwt_service.is_token_expired(tok_huge.get_token()).unwrap());
    let key_variants: Vec<String> = vec![
        "a".to_string(),
        "a".to_string(),
        "b".to_string(),
        "abc".to_string(),
        "abd".to_string(),
        "12345678AAAA".to_string(),
        "12345678BBBB".to_string(),
        "AAAAAAAA12345678".to_string(),
        "BBBBBBBB12345678".to_string(),
        "k".repeat(65),
        "k".repeat(65),
        "m".repeat(120),
        "m".repeat(120),
        "n".repeat(120),
    ];
    for secret in key_variants {
        let svc: JwtService = JwtService::from(JwtConfig::new(secret, 3600, "iss".to_string()));
        let t: JwtToken = svc.generate_token("u").unwrap();
        assert_eq!(svc.validate_token(t.get_token()).unwrap().get_sub(), "u");
    }
}

#[test]
fn test_validation_matrix_and_key_fallbacks() {
    let now: usize = now_secs();
    let cfg: JwtConfig = JwtConfig::new(
        "test_secret_key".to_string(),
        3600,
        "test_issuer".to_string(),
    );
    let rsa_enc_svc: JwtService = JwtService::new(
        cfg.clone(),
        EncodingKey::from_rsa_der(&[]),
        DecodingKey::from_secret(b"test_secret_key").unwrap(),
        Validation::new(Algorithm::HS256),
    );
    assert!(rsa_enc_svc.generate_token("u").is_err());
    assert!(
        rsa_enc_svc
            .generate_token_with_claims("u", TestCustomClaims::default())
            .is_err()
    );
    assert!(
        rsa_enc_svc
            .generate_token_with_extra_claims("u", HashMap::new())
            .is_err()
    );
    let base_svc: JwtService = create_test_jwt_service();
    let valid_tok: JwtToken = base_svc.generate_token("user_sub").unwrap();
    let rsa_n_e_svc: JwtService = JwtService::new(
        cfg.clone(),
        EncodingKey::from_secret(b"test_secret_key").unwrap(),
        DecodingKey::from_rsa_components("AQAB", "AQAB").unwrap(),
        Validation::new(Algorithm::HS256),
    );
    assert!(rsa_n_e_svc.validate_token(valid_tok.get_token()).is_err());
    let rsa_der_dec_svc: JwtService = JwtService::new(
        cfg.clone(),
        EncodingKey::from_secret(b"test_secret_key").unwrap(),
        DecodingKey::from_rsa_der(&[0u8; 4]),
        Validation::new(Algorithm::HS256),
    );
    assert!(
        rsa_der_dec_svc
            .validate_token(valid_tok.get_token())
            .is_err()
    );
    let mut v_empty_algs: Validation = Validation::new(Algorithm::HS256);
    v_empty_algs.algorithms.clear();
    let mut svc: JwtService = create_test_jwt_service();
    svc.set_validation(v_empty_algs);
    assert!(svc.validate_token(valid_tok.get_token()).is_err());
    let mut v_aud: Validation = Validation::new(Algorithm::HS256);
    v_aud.set_audience(&["my_aud"]);
    v_aud.set_issuer(&["test_issuer"]);
    svc.set_validation(v_aud);
    assert!(svc.validate_token(valid_tok.get_token()).is_ok());
    let mut v_reject_soon: Validation = Validation::new(Algorithm::HS256);
    v_reject_soon.reject_tokens_expiring_in_less_than = 10;
    v_reject_soon.set_issuer(&["test_issuer"]);
    svc.set_validation(v_reject_soon);
    assert_eq!(
        svc.validate_token(valid_tok.get_token()).unwrap().get_sub(),
        "user_sub"
    );
    let mut v_hs384: Validation = Validation::new(Algorithm::HS384);
    v_hs384.set_issuer(&["test_issuer"]);
    svc.set_validation(v_hs384);
    assert!(svc.validate_token(valid_tok.get_token()).is_err());
    let mut v_mixed_non_hmac: Validation = Validation::new(Algorithm::HS256);
    v_mixed_non_hmac.algorithms = vec![Algorithm::HS256, Algorithm::RS256];
    v_mixed_non_hmac.set_issuer(&["test_issuer"]);
    svc.set_validation(v_mixed_non_hmac);
    assert!(svc.validate_token(valid_tok.get_token()).is_err());
    let mut v_hmac_no_hs256: Validation = Validation::new(Algorithm::HS384);
    v_hmac_no_hs256.algorithms = vec![Algorithm::HS384, Algorithm::HS512];
    v_hmac_no_hs256.set_issuer(&["test_issuer"]);
    svc.set_validation(v_hmac_no_hs256);
    assert!(svc.validate_token(valid_tok.get_token()).is_err());
    let mut v_hmac_multi: Validation = Validation::new(Algorithm::HS256);
    v_hmac_multi.algorithms = vec![Algorithm::HS384, Algorithm::HS256];
    v_hmac_multi.set_issuer(&["test_issuer"]);
    svc.set_validation(v_hmac_multi);
    assert_eq!(
        svc.validate_token(valid_tok.get_token()).unwrap().get_sub(),
        "user_sub"
    );
    let single_req_cases: [&str; 6] = ["exp", "sub", "iss", "iat", "nbf", "aud"];
    for req_claim in single_req_cases {
        let mut v_req: Validation = Validation::new(Algorithm::HS256);
        v_req.required_spec_claims = HashSet::from([req_claim.to_string()]);
        v_req.set_issuer(&["test_issuer"]);
        svc.set_validation(v_req);
        let res: Result<JwtExtraJwtClaims, JwtValidationError> =
            svc.validate_token(valid_tok.get_token());
        if req_claim == "aud" {
            assert!(res.is_err());
        } else {
            assert!(res.is_ok());
        }
    }
    let mut v_req_empty: Validation = Validation::new(Algorithm::HS256);
    v_req_empty.required_spec_claims.clear();
    v_req_empty.set_issuer(&["test_issuer"]);
    svc.set_validation(v_req_empty);
    assert!(svc.validate_token(valid_tok.get_token()).is_ok());
    let mut v_req_all5: Validation = Validation::new(Algorithm::HS256);
    v_req_all5.required_spec_claims = HashSet::from([
        "exp".to_string(),
        "sub".to_string(),
        "iss".to_string(),
        "iat".to_string(),
        "nbf".to_string(),
    ]);
    v_req_all5.set_issuer(&["test_issuer"]);
    svc.set_validation(v_req_all5);
    assert!(svc.validate_token(valid_tok.get_token()).is_ok());
    let mut v_req_multi_bad: Validation = Validation::new(Algorithm::HS256);
    v_req_multi_bad.required_spec_claims = HashSet::from(["exp".to_string(), "aud".to_string()]);
    v_req_multi_bad.set_issuer(&["test_issuer"]);
    svc.set_validation(v_req_multi_bad);
    assert!(svc.validate_token(valid_tok.get_token()).is_err());
    let mut v_no_time: Validation = Validation::new(Algorithm::HS256);
    v_no_time.validate_exp = false;
    v_no_time.validate_nbf = false;
    v_no_time.iss = None;
    v_no_time.sub = Some("user_sub".to_string());
    svc.set_validation(v_no_time.clone());
    assert!(svc.validate_token(valid_tok.get_token()).is_ok());
    v_no_time.sub = Some("other_sub".to_string());
    svc.set_validation(v_no_time);
    assert_eq!(
        svc.validate_token(valid_tok.get_token()).unwrap_err(),
        JwtValidationError::InvalidSubject
    );
    let mut v_nbf: Validation = Validation::new(Algorithm::HS256);
    v_nbf.validate_exp = false;
    v_nbf.validate_nbf = true;
    v_nbf.set_issuer(&["test_issuer"]);
    svc.set_validation(v_nbf);
    assert!(svc.validate_token(valid_tok.get_token()).is_ok());
    let future_nbf_payload: String = format!(
        r#"{{"sub":"u","iss":"test_issuer","exp":{},"iat":{},"nbf":{}}}"#,
        now + 7200,
        now,
        now + 3600
    );
    let future_nbf_tok: String = sign_raw_hs256_payload(&future_nbf_payload, b"test_secret_key");
    assert_eq!(
        svc.validate_token(&future_nbf_tok).unwrap_err(),
        JwtValidationError::NotYetValid
    );
    let mut v_iss_empty: Validation = Validation::new(Algorithm::HS256);
    v_iss_empty.iss = Some(HashSet::new());
    svc.set_validation(v_iss_empty);
    assert_eq!(
        svc.validate_token(valid_tok.get_token()).unwrap_err(),
        JwtValidationError::InvalidIssuer
    );
    let mut v_iss_multi: Validation = Validation::new(Algorithm::HS256);
    v_iss_multi.set_issuer(&["test_issuer", "second_issuer"]);
    svc.set_validation(v_iss_multi);
    assert!(svc.validate_token(valid_tok.get_token()).is_ok());
    let mut v_iss_multi_miss: Validation = Validation::new(Algorithm::HS256);
    v_iss_multi_miss.set_issuer(&["other_one", "other_two"]);
    svc.set_validation(v_iss_multi_miss);
    assert_eq!(
        svc.validate_token(valid_tok.get_token()).unwrap_err(),
        JwtValidationError::InvalidIssuer
    );
    let mut v_req_no_nbf: Validation = Validation::new(Algorithm::HS256);
    v_req_no_nbf.required_spec_claims = HashSet::from(["exp".to_string(), "sub".to_string()]);
    v_req_no_nbf.set_issuer(&["test_issuer"]);
    svc.set_validation(v_req_no_nbf);
    let mut extra: HashMap<String, Value> = HashMap::new();
    extra.insert("k".to_string(), json!(1));
    let extra_tok: JwtToken = base_svc
        .generate_token_with_extra_claims("u", extra)
        .unwrap();
    assert!(
        svc.validate_token_with_extra_claims(extra_tok.get_token())
            .is_ok()
    );
    let mut v_req_multi_nbf: Validation = Validation::new(Algorithm::HS256);
    v_req_multi_nbf.required_spec_claims = HashSet::from(["exp".to_string(), "nbf".to_string()]);
    v_req_multi_nbf.set_issuer(&["test_issuer"]);
    svc.set_validation(v_req_multi_nbf);
    assert!(
        svc.validate_token_with_extra_claims(extra_tok.get_token())
            .is_err()
    );
    let mut v_req_single_nbf: Validation = Validation::new(Algorithm::HS256);
    v_req_single_nbf.required_spec_claims = HashSet::from(["nbf".to_string()]);
    v_req_single_nbf.set_issuer(&["test_issuer"]);
    svc.set_validation(v_req_single_nbf);
    assert!(
        svc.validate_token_with_extra_claims(extra_tok.get_token())
            .is_err()
    );
    let mut v_req_zero: Validation = Validation::new(Algorithm::HS256);
    v_req_zero.required_spec_claims.clear();
    v_req_zero.set_issuer(&["test_issuer"]);
    svc.set_validation(v_req_zero);
    assert!(
        svc.validate_token_with_extra_claims(extra_tok.get_token())
            .is_ok()
    );
}

#[test]
fn test_malformed_tokens_b64url_and_standard_parser_edges() {
    let jwt_service: JwtService = create_test_jwt_service();
    let now: usize = now_secs();
    let future_exp: usize = now + 3600;
    let hdr: &str = "eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9";
    let bad_split_tokens: Vec<String> = vec![
        "short".to_string(),
        format!("{hdr}.{}", "A".repeat(42)),
        format!("wrong_header.e30.{}", "A".repeat(43)),
        format!("{hdr}.e30X{}", "A".repeat(43)),
        format!("{hdr}.a.b.{}", "A".repeat(43)),
        format!("{hdr}.{}a.b.{}", "A".repeat(16), "A".repeat(43)),
        format!("{hdr}.a.b{}.{}", "A".repeat(16), "A".repeat(43)),
    ];
    for tok in &bad_split_tokens {
        assert!(jwt_service.validate_token(tok).is_err());
    }
    let good_tok: JwtToken = jwt_service.generate_token("u").unwrap();
    let last_dot: usize = good_tok.get_token().rfind('.').unwrap();
    let prefix: &str = &good_tok.get_token()[..=last_dot];
    let bad_sig_char: String = format!("{prefix}!{}", "A".repeat(42));
    assert!(jwt_service.validate_token(&bad_sig_char).is_err());
    let bad_sig_bits: String = format!("{prefix}{}B", "A".repeat(42));
    assert!(jwt_service.validate_token(&bad_sig_bits).is_err());
    let bad_sig_valid_b64: String = format!("{prefix}{}", "A".repeat(43));
    assert_eq!(
        jwt_service.validate_token(&bad_sig_valid_b64).unwrap_err(),
        JwtValidationError::InvalidSignature
    );
    let bad_b64_payloads: Vec<String> = vec![
        "AAAAA".to_string(),
        "!!!!".to_string(),
        "AB".to_string(),
        "AAB".to_string(),
        format!("!{}", "A".repeat(67)),
        "A".repeat(64),
        "A".repeat(66),
        "A".repeat(67),
        format!("{}!", "A".repeat(351)),
        "A".repeat(345),
    ];
    for payload_b64 in &bad_b64_payloads {
        let tok: String = sign_raw_hs256_b64(payload_b64, b"test_secret_key");
        assert!(jwt_service.validate_token(&tok).is_err());
        assert!(jwt_service.get_subject_from_token(&tok).is_err());
        assert!(jwt_service.is_token_expired(&tok).is_err());
    }
    let utf8_sub_tok: JwtToken = jwt_service.generate_token("用户_é").unwrap();
    assert_eq!(
        jwt_service
            .validate_token(utf8_sub_tok.get_token())
            .unwrap()
            .get_sub(),
        "用户_é"
    );
    let mut bad_utf8_payload: Vec<u8> = b"{\"sub\":\"".to_vec();
    bad_utf8_payload.extend_from_slice(&[0xff, 0xfe]);
    bad_utf8_payload.extend_from_slice(
        format!(r#"","iss":"test_issuer","exp":{future_exp},"iat":{now},"nbf":{now}}}"#).as_bytes(),
    );
    let bad_utf8_tok: String = sign_raw_hs256_bytes(&bad_utf8_payload, b"test_secret_key");
    assert!(jwt_service.validate_token(&bad_utf8_tok).is_err());
    let zero_exp_payload: String =
        r#"{"sub":"u","iss":"test_issuer","exp":0,"iat":0,"nbf":0}"#.to_string();
    let zero_exp_tok: String = sign_raw_hs256_payload(&zero_exp_payload, b"test_secret_key");
    assert_eq!(
        jwt_service.validate_token(&zero_exp_tok).unwrap_err(),
        JwtValidationError::Expired
    );
    let parser_edge_payloads: Vec<String> = vec![
        r#"{"sub":"a\nb","iss":"test_issuer","exp":1,"iat":1,"nbf":1}"#.to_string(),
        "{\"sub\":\"a\nb\",\"iss\":\"test_issuer\",\"exp\":1,\"iat\":1,\"nbf\":1}".to_string(),
        r#"{"sub":"unterminated"#.to_string(),
        r#"{"iss":"test_issuer","sub":"u","exp":4102444800,"iat":1700000000,"nbf":1700000000}"#
            .to_string(),
        r#"{"sub":"u","x":"test_issuer","exp":1,"iat":1,"nbf":1}"#.to_string(),
        r#"{"sub":"u","iss":"a\\b","exp":4102444800,"iat":1700000000,"nbf":1700000000}"#.to_string(),
        r#"{"sub":"u","iss":"test_issuer","x":1,"iat":1,"nbf":1}"#.to_string(),
        r#"{"sub":"u","iss":"test_issuer","exp":"#.to_string(),
        r#"{"sub":"u","iss":"test_issuer","exp":"1","iat":1,"nbf":1}"#.to_string(),
        r#"{"sub":"u","iss":"test_issuer","exp":0"#.to_string(),
        r#"{"sub":"u","iss":"test_issuer","exp":01,"iat":1,"nbf":1}"#.to_string(),
        r#"{"sub":"u","iss":"test_issuer","exp":12a,"iat":1,"nbf":1}"#.to_string(),
        r#"{"sub":"u","iss":"test_issuer","exp":99999999999999999999,"iat":1,"nbf":1}"#.to_string(),
        r#"{"sub":"u","iss":"test_issuer","exp":18446744073709551616,"iat":1,"nbf":1}"#.to_string(),
        r#"{"sub":"u","iss":"test_issuer","exp":123"#.to_string(),
        r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"x":1,"nbf":1}"#.to_string(),
        r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"iat":"1","nbf":1}"#.to_string(),
        r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"iat":1,"x":1}"#.to_string(),
        r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"iat":1,"nbf":"1"}"#.to_string(),
        r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"iat":1700000000,"nbf":1700000000} "#
            .to_string(),
        r#"{"sub":"a","iss":"test_issuer","exp":4102444800,"iat":1700000000,"nbf":1700000000,"au":1,"audx":2,"a":3}"#
            .to_string(),
        r#"{"a":1,"sub":"u","iss":"test_issuer","exp":4102444800,"iat":1700000000,"nbf":1700000000,"b":"a"}"#
            .to_string(),
    ];
    for payload in &parser_edge_payloads {
        let tok: String = sign_raw_hs256_payload(payload, b"test_secret_key");
        let _: Result<JwtExtraJwtClaims, JwtValidationError> = jwt_service.validate_token(&tok);
    }
    let long_expired_sub: String = "e".repeat(300);
    let long_expired_payload: String =
        format!(r#"{{"sub":"{long_expired_sub}","iss":"test_issuer","exp":1,"iat":1,"nbf":1}}"#);
    let long_expired_tok: String =
        sign_raw_hs256_payload(&long_expired_payload, b"test_secret_key");
    assert_eq!(
        jwt_service.validate_token(&long_expired_tok).unwrap_err(),
        JwtValidationError::Expired
    );
    assert!(
        jwt_service
            .get_subject_from_token(&long_expired_tok)
            .is_err()
    );
    assert!(jwt_service.is_token_expired(&long_expired_tok).is_err());
    let long_reordered_ok: String = format!(
        r#"{{"iss":"test_issuer","sub":"{long_expired_sub}","exp":{future_exp},"iat":{now},"nbf":{now}}}"#
    );
    let long_reordered_tok: String = sign_raw_hs256_payload(&long_reordered_ok, b"test_secret_key");
    assert!(!jwt_service.is_token_expired(&long_reordered_tok).unwrap());
    let long_bad_json: String = format!("{{\"x\":\"{}\"}}", "z".repeat(300));
    let long_bad_json_tok: String = sign_raw_hs256_payload(&long_bad_json, b"test_secret_key");
    assert!(jwt_service.is_token_expired(&long_bad_json_tok).is_err());
    let short_aud_tok: String = sign_raw_hs256_payload(
        &format!(
            r#"{{"sub":"u","iss":"test_issuer","exp":{future_exp},"iat":{now},"nbf":{now},"aud":"svc"}}"#
        ),
        b"test_secret_key",
    );
    assert!(jwt_service.is_token_expired(&short_aud_tok).is_err());
    let reordered_expired_payload: String =
        r#"{"iss":"test_issuer","sub":"u","exp":1,"iat":1,"nbf":1}"#.to_string();
    let reordered_expired_tok: String =
        sign_raw_hs256_payload(&reordered_expired_payload, b"test_secret_key");
    assert_eq!(
        jwt_service
            .validate_token(&reordered_expired_tok)
            .unwrap_err(),
        JwtValidationError::Expired
    );
    let mut no_aud_svc: JwtService = create_test_jwt_service();
    let mut no_aud_val: Validation = Validation::new(Algorithm::HS256);
    no_aud_val.validate_aud = false;
    no_aud_val.set_issuer(&["test_issuer"]);
    no_aud_svc.set_validation(no_aud_val);
    let with_aud_payload: String = format!(
        r#"{{"sub":"u","iss":"test_issuer","exp":{future_exp},"iat":{now},"nbf":{now},"aud":"x"}}"#
    );
    let with_aud_tok: String = sign_raw_hs256_payload(&with_aud_payload, b"test_secret_key");
    assert!(no_aud_svc.validate_token(&with_aud_tok).is_ok());
    assert!(jwt_service.validate_token(&with_aud_tok).is_err());
    let tail_quote_payload: &str = r#"{"a":"x"}"#;
    let tail_quote_tok: String = sign_raw_hs256_payload(tail_quote_payload, b"test_secret_key");
    assert!(jwt_service.validate_token(&tail_quote_tok).is_err());
    let custom_hdr_payload: String = format!(
        r#"{{"sub":"hdr_u","iss":"test_issuer","exp":{future_exp},"iat":{now},"nbf":{now}}}"#
    );
    let custom_hdr_tok: String = sign_custom_header_hs256(&custom_hdr_payload, b"test_secret_key");
    assert_eq!(
        jwt_service
            .validate_token(&custom_hdr_tok)
            .unwrap()
            .get_sub(),
        "hdr_u"
    );
    assert_eq!(
        jwt_service.get_subject_from_token(&custom_hdr_tok).unwrap(),
        "hdr_u"
    );
    assert!(!jwt_service.is_token_expired(&custom_hdr_tok).unwrap());
}

#[test]
fn test_subject_expiry_and_custom_claims_paths() {
    let jwt_service: JwtService = create_test_jwt_service();
    let now: usize = now_secs();
    let future_exp: usize = now + 3600;
    let wrong_secret_tok: String = sign_raw_hs256_payload(
        &format!(r#"{{"sub":"u","iss":"test_issuer","exp":{future_exp},"iat":{now},"nbf":{now}}}"#),
        b"wrong_secret",
    );
    assert!(
        jwt_service
            .get_subject_from_token(&wrong_secret_tok)
            .is_err()
    );
    assert!(jwt_service.is_token_expired(&wrong_secret_tok).is_err());
    let expired_fast_payload: String =
        r#"{"sub":"u","iss":"test_issuer","exp":1,"iat":1,"nbf":1}"#.to_string();
    let expired_fast_tok: String =
        sign_raw_hs256_payload(&expired_fast_payload, b"test_secret_key");
    assert!(
        jwt_service
            .get_subject_from_token(&expired_fast_tok)
            .is_err()
    );
    assert!(jwt_service.is_token_expired(&expired_fast_tok).is_err());
    let leeway_expired_payload: String = format!(
        r#"{{"sub":"u","iss":"test_issuer","exp":{},"iat":{},"nbf":{}}}"#,
        now - 10,
        now - 20,
        now - 20
    );
    let leeway_expired_tok: String =
        sign_raw_hs256_payload(&leeway_expired_payload, b"test_secret_key");
    assert!(jwt_service.is_token_expired(&leeway_expired_tok).unwrap());
    let reordered_ok_payload: String = format!(
        r#"{{"iss":"test_issuer","sub":"reord_u","exp":{future_exp},"iat":{now},"nbf":{now}}}"#
    );
    let reordered_ok_tok: String =
        sign_raw_hs256_payload(&reordered_ok_payload, b"test_secret_key");
    assert_eq!(
        jwt_service
            .get_subject_from_token(&reordered_ok_tok)
            .unwrap(),
        "reord_u"
    );
    assert!(!jwt_service.is_token_expired(&reordered_ok_tok).unwrap());
    let reordered_bad_iss: String = format!(
        r#"{{"iss":"bad_issuer","sub":"reord_u","exp":{future_exp},"iat":{now},"nbf":{now}}}"#
    );
    let reordered_bad_iss_tok: String =
        sign_raw_hs256_payload(&reordered_bad_iss, b"test_secret_key");
    assert!(
        jwt_service
            .get_subject_from_token(&reordered_bad_iss_tok)
            .is_err()
    );
    let invalid_json_tok: String = sign_raw_hs256_payload("{}", b"test_secret_key");
    assert!(
        jwt_service
            .get_subject_from_token(&invalid_json_tok)
            .is_err()
    );
    assert!(jwt_service.is_token_expired(&invalid_json_tok).is_err());
    let mut no_aud_svc: JwtService = create_test_jwt_service();
    let mut no_aud_val: Validation = Validation::new(Algorithm::HS256);
    no_aud_val.validate_aud = false;
    no_aud_val.set_issuer(&["test_issuer"]);
    no_aud_svc.set_validation(no_aud_val);
    let aud_std_payload: String = format!(
        r#"{{"sub":"u","iss":"test_issuer","exp":{future_exp},"iat":{now},"nbf":{now},"aud":"x"}}"#
    );
    let aud_std_tok: String = sign_raw_hs256_payload(&aud_std_payload, b"test_secret_key");
    assert_eq!(
        no_aud_svc.get_subject_from_token(&aud_std_tok).unwrap(),
        "u"
    );
    let custom_claims: TestCustomClaims = TestCustomClaims {
        tenant: "acme".to_string(),
        level: 7,
    };
    let custom_tok: JwtToken = jwt_service
        .generate_token_with_claims("cust_u", custom_claims.clone())
        .unwrap();
    let validated_custom: CustomExtraJwtClaims<TestCustomClaims> = jwt_service
        .validate_token_with_claims::<TestCustomClaims, _>(custom_tok.get_token())
        .unwrap();
    assert_eq!(validated_custom.get_custom(), &custom_claims);
    assert_eq!(validated_custom.get_sub(), "cust_u");
    let big_custom_claims: TestCustomClaims = TestCustomClaims {
        tenant: "x".repeat(20_000),
        level: 9,
    };
    let big_custom_tok: JwtToken = jwt_service
        .generate_token_with_claims("big_u", big_custom_claims.clone())
        .unwrap();
    let validated_big: CustomExtraJwtClaims<TestCustomClaims> = jwt_service
        .validate_token_with_claims::<TestCustomClaims, _>(big_custom_tok.get_token())
        .unwrap();
    assert_eq!(validated_big.get_custom(), &big_custom_claims);
    assert!(
        jwt_service
            .generate_token_with_claims("u", FailingSerializeClaims)
            .is_err()
    );
    assert_eq!(
        jwt_service
            .validate_token_with_claims::<TestCustomClaims, _>(&wrong_secret_tok)
            .unwrap_err(),
        JwtValidationError::InvalidSignature
    );
    assert!(
        jwt_service
            .validate_token_with_claims::<TestCustomClaims, _>("bad.token")
            .is_err()
    );
    assert!(
        jwt_service
            .validate_token_with_claims::<TestCustomClaims, _>(&invalid_json_tok)
            .is_err()
    );
    let expired_custom_payload: String =
        r#"{"tenant":"acme","level":1,"sub":"u","iss":"test_issuer","exp":1,"iat":1}"#.to_string();
    let expired_custom_tok: String =
        sign_raw_hs256_payload(&expired_custom_payload, b"test_secret_key");
    assert_eq!(
        jwt_service
            .validate_token_with_claims::<TestCustomClaims, _>(&expired_custom_tok)
            .unwrap_err(),
        JwtValidationError::Expired
    );
    let aud_custom_payload: String = format!(
        r#"{{"tenant":"acme","level":1,"sub":"u","iss":"test_issuer","exp":{future_exp},"iat":{now},"aud":"x"}}"#
    );
    let aud_custom_tok: String = sign_raw_hs256_payload(&aud_custom_payload, b"test_secret_key");
    assert!(
        no_aud_svc
            .validate_token_with_claims::<TestCustomClaims, _>(&aud_custom_tok)
            .is_ok()
    );
    let custom_hdr_custom_payload: String = format!(
        r#"{{"tenant":"acme","level":2,"sub":"u","iss":"test_issuer","exp":{future_exp},"iat":{now},"nbf":{now}}}"#
    );
    let custom_hdr_custom_tok: String =
        sign_custom_header_hs256(&custom_hdr_custom_payload, b"test_secret_key");
    let mut nbf_svc: JwtService = create_test_jwt_service();
    let mut nbf_val: Validation = Validation::new(Algorithm::HS256);
    nbf_val.validate_nbf = true;
    nbf_val.set_issuer(&["test_issuer"]);
    nbf_svc.set_validation(nbf_val);
    assert_eq!(
        nbf_svc
            .validate_token_with_claims::<TestCustomClaims, _>(&custom_hdr_custom_tok)
            .unwrap()
            .get_custom()
            .level,
        2
    );
    let mut multi_req_svc: JwtService = create_test_jwt_service();
    let mut multi_req_val: Validation = Validation::new(Algorithm::HS256);
    multi_req_val.set_required_spec_claims(&["exp", "iss"]);
    multi_req_val.set_issuer(&["test_issuer"]);
    multi_req_svc.set_validation(multi_req_val);
    assert_eq!(
        multi_req_svc
            .validate_token_with_claims::<TestCustomClaims, _>(custom_tok.get_token())
            .unwrap()
            .get_sub(),
        "cust_u"
    );
    let mut zero_req_svc: JwtService = create_test_jwt_service();
    let mut zero_req_val: Validation = Validation::new(Algorithm::HS256);
    zero_req_val.set_required_spec_claims(&[] as &[&str]);
    zero_req_val.set_issuer(&["test_issuer"]);
    zero_req_svc.set_validation(zero_req_val);
    assert_eq!(
        zero_req_svc
            .validate_token_with_claims::<TestCustomClaims, _>(custom_tok.get_token())
            .unwrap()
            .get_sub(),
        "cust_u"
    );
    let esc_iss_payload: String = format!(
        r#"{{"sub":"u","iss":"test_\"issuer","exp":{future_exp},"iat":{now},"role":"ok"}}"#
    );
    let esc_iss_tok: String = sign_raw_hs256_payload(&esc_iss_payload, b"test_secret_key");
    let mut esc_iss_svc: JwtService = create_test_jwt_service();
    let mut esc_iss_val: Validation = Validation::new(Algorithm::HS256);
    esc_iss_val.set_issuer(&["test_\"issuer"]);
    esc_iss_svc.set_validation(esc_iss_val);
    assert_eq!(
        esc_iss_svc
            .validate_token_with_extra_claims(&esc_iss_tok)
            .unwrap()
            .get_extra()
            .get("role"),
        Some(&json!("ok"))
    );
    let double_obj_payload: String = format!(
        r#"{{"sub":"u","iss":"test_issuer","exp":{future_exp},"iat":{now},"role":"ok"}} {{}}"#
    );
    let double_obj_tok: String = sign_raw_hs256_payload(&double_obj_payload, b"test_secret_key");
    assert!(
        jwt_service
            .validate_token_with_extra_claims(&double_obj_tok)
            .is_err()
    );
    assert_eq!(
        jwt_service
            .validate_token_with_extra_claims(&wrong_secret_tok)
            .unwrap_err(),
        JwtValidationError::InvalidSignature
    );
    assert!(
        jwt_service
            .validate_token_with_extra_claims("bad.token")
            .is_err()
    );
    assert!(
        jwt_service
            .validate_token_with_extra_claims(&invalid_json_tok)
            .is_err()
    );
    assert_eq!(
        jwt_service
            .validate_token_with_extra_claims(&expired_custom_tok)
            .unwrap_err(),
        JwtValidationError::Expired
    );
    assert!(
        no_aud_svc
            .validate_token_with_extra_claims(&aud_custom_tok)
            .is_ok()
    );
    assert!(
        nbf_svc
            .validate_token_with_extra_claims(&custom_hdr_custom_tok)
            .is_ok()
    );
    assert_eq!(
        nbf_svc
            .get_from_token(&custom_hdr_custom_tok, "tenant")
            .unwrap(),
        Some(json!("acme"))
    );
    assert!(nbf_svc.get_from_token("bad.token", "tenant").is_err());
    assert_eq!(
        jwt_service
            .get_from_token(&wrong_secret_tok, "tenant")
            .unwrap_err(),
        JwtValidationError::InvalidSignature
    );
    assert!(jwt_service.get_from_token("bad.token", "tenant").is_err());
}

#[test]
fn test_extract_extra_claim_fast_and_single_field_visitor_full_matrix() {
    let jwt_service: JwtService = create_test_jwt_service();
    let mut no_aud_svc: JwtService = create_test_jwt_service();
    let mut no_aud_val: Validation = Validation::new(Algorithm::HS256);
    no_aud_val.validate_aud = false;
    no_aud_val.set_issuer(&["test_issuer"]);
    no_aud_svc.set_validation(no_aud_val);
    let now: usize = now_secs();
    let future_exp: usize = now + 3600;
    let rich_fast_payload: String = format!(
        r#"{{"s":"v","n":42,"z":0,"t":true,"f":false,"nu":null,"sub":"u","iss":"test_issuer","iat":0,"exp":{future_exp}}}"#
    );
    let rich_fast_tok: String = sign_raw_hs256_payload(&rich_fast_payload, b"test_secret_key");
    assert_eq!(
        jwt_service.get_from_token(&rich_fast_tok, "s").unwrap(),
        Some(json!("v"))
    );
    assert_eq!(
        jwt_service.get_from_token(&rich_fast_tok, "n").unwrap(),
        Some(json!(42))
    );
    assert_eq!(
        jwt_service.get_from_token(&rich_fast_tok, "z").unwrap(),
        Some(json!(0))
    );
    assert_eq!(
        jwt_service.get_from_token(&rich_fast_tok, "t").unwrap(),
        Some(json!(true))
    );
    assert_eq!(
        jwt_service.get_from_token(&rich_fast_tok, "f").unwrap(),
        Some(json!(false))
    );
    assert_eq!(
        jwt_service.get_from_token(&rich_fast_tok, "nu").unwrap(),
        Some(json!(null))
    );
    assert_eq!(
        jwt_service.get_from_token(&rich_fast_tok, "none").unwrap(),
        None
    );
    let end_iat_payload: String =
        format!(r#"{{"sub":"u","iss":"test_issuer","exp":{future_exp},"a":1,"iat":{now}}}"#);
    let end_iat_tok: String = sign_raw_hs256_payload(&end_iat_payload, b"test_secret_key");
    assert_eq!(
        jwt_service.get_from_token(&end_iat_tok, "a").unwrap(),
        Some(json!(1))
    );
    let zero_exp_fast: String =
        r#"{"sub":"u","iss":"test_issuer","exp":0,"iat":1,"k":"v"}"#.to_string();
    let zero_exp_fast_tok: String = sign_raw_hs256_payload(&zero_exp_fast, b"test_secret_key");
    assert_eq!(
        jwt_service
            .get_from_token(&zero_exp_fast_tok, "k")
            .unwrap_err(),
        JwtValidationError::Expired
    );
    let aud_fast_payload: String = format!(
        r#"{{"sub":"u","iss":"test_issuer","exp":{future_exp},"iat":{now},"aud":"svc","k":"v"}}"#
    );
    let aud_fast_tok: String = sign_raw_hs256_payload(&aud_fast_payload, b"test_secret_key");
    assert!(jwt_service.get_from_token(&aud_fast_tok, "k").is_err());
    assert_eq!(
        no_aud_svc.get_from_token(&aud_fast_tok, "aud").unwrap(),
        Some(json!("svc"))
    );
    let slow_valid_payload: String = format!(
        r#"{{"sub":"u\"1","iss":"test_issuer","exp":{future_exp},"iat":{now},"aud":"svc","obj":{{"a":1}},"other":2}}"#
    );
    let slow_valid_tok: String = sign_raw_hs256_payload(&slow_valid_payload, b"test_secret_key");
    assert!(jwt_service.get_from_token(&slow_valid_tok, "obj").is_err());
    assert_eq!(
        no_aud_svc.get_from_token(&slow_valid_tok, "aud").unwrap(),
        Some(json!("svc"))
    );
    assert_eq!(
        no_aud_svc.get_from_token(&slow_valid_tok, "obj").unwrap(),
        Some(json!({"a": 1}))
    );
    let slow_expired_payload: String =
        r#"{"sub":"u","iss":"test_issuer","exp":1,"iat":1,"obj":{}}"#.to_string();
    let slow_expired_tok: String =
        sign_raw_hs256_payload(&slow_expired_payload, b"test_secret_key");
    assert_eq!(
        jwt_service
            .get_from_token(&slow_expired_tok, "obj")
            .unwrap_err(),
        JwtValidationError::Expired
    );
    let slow_huge_payload: String = format!(
        r#"{{"sub":"u","iss":"test_issuer","exp":{future_exp},"iat":{now},"obj":{{"big":"{}"}}}}"#,
        "x".repeat(5000)
    );
    let slow_huge_tok: String = sign_raw_hs256_payload(&slow_huge_payload, b"test_secret_key");
    assert!(jwt_service.get_from_token(&slow_huge_tok, "obj").is_ok());
    let edge_payloads: Vec<(&str, &str)> = vec![
        ("a", "k"),
        ("[1,2,3]", "k"),
        (r#"{"a":1} "#, "k"),
        ("{}", "k"),
        (r#"{ "sub":"u"}"#, "k"),
        (
            r#"{"\u0073ub":"u","iss":"test_issuer","exp":4102444800,"iat":1}"#,
            "k",
        ),
        (r#"{"sub" :"u"}"#, "k"),
        (
            r#"{"sub":123,"iss":"test_issuer","exp":4102444800,"iat":1}"#,
            "k",
        ),
        (
            r#"{"sub":"a\\b","iss":"test_issuer","exp":4102444800,"iat":1}"#,
            "k",
        ),
        (
            r#"{"sub":"u","iss":"test_issuer","iss":"test_issuer","exp":4102444800,"iat":1}"#,
            "k",
        ),
        (r#"{"sub":"u","iss":123,"exp":4102444800,"iat":1}"#, "k"),
        (r#"{"sub":"u","iss":"a\\b","exp":4102444800,"iat":1}"#, "k"),
        (
            r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"exp":4102444800,"iat":1}"#,
            "k",
        ),
        (r#"{"sub":"u","iss":"test_issuer","exp":"x","iat":1}"#, "k"),
        (r#"{"sub":"u","iss":"test_issuer","exp":12a,"iat":1}"#, "k"),
        (
            r#"{"sub":"u","iss":"test_issuer","exp":99999999999999999999,"iat":1}"#,
            "k",
        ),
        (
            r#"{"sub":"u","iss":"test_issuer","exp":18446744073709551616,"iat":1}"#,
            "k",
        ),
        (
            r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"iat":1,"iat":2}"#,
            "k",
        ),
        (
            r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"iat":"x"}"#,
            "k",
        ),
        (
            r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"iat":12a}"#,
            "k",
        ),
        (
            r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"iat":1,"k":"a\\b"}"#,
            "k",
        ),
        (
            r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"iat":1,"k":1.5}"#,
            "k",
        ),
        (
            r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"iat":1,"k":01}"#,
            "k",
        ),
        (
            r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"iat":1,"k":99999999999999999999}"#,
            "k",
        ),
        (
            r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"iat":1,"k":18446744073709551616}"#,
            "k",
        ),
        (
            r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"iat":1,"k":1}"#,
            "k",
        ),
        (
            r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"iat":1}{"x":1}"#,
            "k",
        ),
        (r#"{"sub":"u" "iss":"test_issuer"}"#, "k"),
        (r#"{"sub":"u","iss":"test_issuer","iat":1}"#, "k"),
        (r#"{"sub":"u","iss":"test_issuer","exp":4102444800}"#, "k"),
        (r#"{"iss":"test_issuer","exp":4102444800,"iat":1}"#, "k"),
        (r#"{"sub":"u","exp":4102444800,"iat":1}"#, "k"),
        (
            r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"iat":1,"x":{}} trailing"#,
            "k",
        ),
        (r#"{"sub":"u","iss":"test_issuer","iat":1,"x":{}}"#, "k"),
        (
            r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"x":{}}"#,
            "k",
        ),
        (
            r#"{"iss":"test_issuer","exp":4102444800,"iat":1,"x":{}}"#,
            "k",
        ),
        (r#"{"sub":"u","exp":4102444800,"iat":1,"x":{}}"#, "k"),
        (r#"{1:2}"#, "k"),
        (r#"{"aud":bad}"#, "aud"),
        (r#"{"aud":bad}"#, "k"),
        (r#"{"k":bad}"#, "k"),
        (r#"{"x":bad}"#, "k"),
    ];
    for (payload, target_key) in edge_payloads {
        let tok: String = sign_raw_hs256_payload(payload, b"test_secret_key");
        let _: Result<Option<Value>, JwtValidationError> =
            jwt_service.get_from_token(&tok, target_key);
    }
    let long_secret_cfg: JwtConfig = JwtConfig::new(
        "long_secret_key_greater_than_sixteen_bytes_0123456789",
        3600,
        "test_issuer",
    );
    let long_svc: JwtService = JwtService::from(long_secret_cfg);
    let long_t1: JwtToken = long_svc.generate_token("u1").unwrap();
    let long_t2: JwtToken = long_svc.generate_token("u2").unwrap();
    assert_eq!(
        long_svc
            .validate_token(long_t1.get_token())
            .unwrap()
            .get_sub(),
        "u1"
    );
    assert_eq!(
        long_svc
            .validate_token(long_t2.get_token())
            .unwrap()
            .get_sub(),
        "u2"
    );
    let big_valid_payload: &str =
        r#"{"sub":"u","iss":"test_issuer","exp":1000000000000000000,"iat":1,"nbf":1}"#;
    let big_valid_tok: String = sign_raw_hs256_payload(big_valid_payload, b"test_secret_key");
    let big_claims: JwtExtraJwtClaims = jwt_service.validate_token(&big_valid_tok).unwrap();
    assert_eq!(big_claims.get_exp(), 1_000_000_000_000_000_000);
    let big_bad_payload: &str =
        r#"{"sub":"u","iss":"test_issuer","exp":1000000000000000000x,"iat":1,"nbf":1}"#;
    let big_bad_tok: String = sign_raw_hs256_payload(big_bad_payload, b"test_secret_key");
    assert!(jwt_service.validate_token(&big_bad_tok).is_err());
}

#[test]
fn test_validate_token_with_keys_rotation_and_stack_fast_paths() {
    let old_cfg: JwtConfig = JwtConfig::new("old_secret_key", 3600, "test_issuer");
    let old_svc: JwtService = JwtService::from(old_cfg);
    let new_cfg: JwtConfig = JwtConfig::new("new_secret_key", 3600, "test_issuer");
    let new_svc: JwtService = JwtService::from(new_cfg);
    let old_token: JwtToken = old_svc.generate_token("alice").unwrap();
    let new_token: JwtToken = new_svc.generate_token("bob").unwrap();
    assert_eq!(
        new_svc
            .get_subject_from_token(new_token.get_token())
            .unwrap(),
        "bob"
    );
    assert!(!new_svc.is_token_expired(new_token.get_token()).unwrap());
    let fallbacks: [DecodingKey; 1] = [DecodingKey::from_secret(b"old_secret_key").unwrap()];
    let claims_new: JwtExtraJwtClaims = new_svc
        .validate_token_with_keys(new_token.get_token(), &fallbacks)
        .unwrap();
    assert_eq!(claims_new.get_sub(), "bob");
    let claims_old: JwtExtraJwtClaims = new_svc
        .validate_token_with_keys(old_token.get_token(), &fallbacks)
        .unwrap();
    assert_eq!(claims_old.get_sub(), "alice");
    let unknown_cfg: JwtConfig = JwtConfig::new("unknown_secret", 3600, "test_issuer");
    let unknown_svc: JwtService = JwtService::from(unknown_cfg);
    let unknown_tok: JwtToken = unknown_svc.generate_token("eve").unwrap();
    assert!(
        new_svc
            .validate_token_with_keys(unknown_tok.get_token(), &fallbacks)
            .is_err()
    );
    let expired_payload: &str = r#"{"sub":"exp_u","iss":"test_issuer","exp":1,"iat":1,"nbf":1}"#;
    let expired_tok: String = sign_raw_hs256_payload(expired_payload, b"new_secret_key");
    assert_eq!(
        new_svc
            .validate_token_with_keys(&expired_tok, &fallbacks)
            .unwrap_err(),
        JwtValidationError::Expired
    );
}

#[test]
fn test_jwt_simd_pipeline_edge_cases_and_throughput() {
    let cfg: JwtConfig = JwtConfig::new(
        "super_secret_hs256_signing_key_0123456789",
        3600,
        "auth.example.com",
    );
    let svc: JwtService = JwtService::from(cfg);
    let long_sub: &str = "user_account_identifier_0123456789_abcdef";
    let tok: JwtToken = svc.generate_token(long_sub).unwrap();
    let claims: JwtExtraJwtClaims = svc.validate_token(tok.get_token()).unwrap();
    assert_eq!(claims.get_sub(), long_sub);
    assert_eq!(claims.get_iss(), "auth.example.com");
    let utf8_sub: &str = "用户_αβγδεζηθικλμνξοπ_0123456789";
    let utf8_tok: JwtToken = svc.generate_token(utf8_sub).unwrap();
    assert_eq!(
        svc.validate_token(utf8_tok.get_token()).unwrap().get_sub(),
        utf8_sub
    );
    let esc_sub: &str = "user_0123456789abcdef_\"quoted\"_end";
    let esc_tok: JwtToken = svc.generate_token(esc_sub).unwrap();
    assert_eq!(
        svc.validate_token(esc_tok.get_token()).unwrap().get_sub(),
        esc_sub
    );
    let four_part_bad_sig: String = format!(
        "eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJ1MSJ9.extra.{}",
        "A".repeat(43)
    );
    assert!(svc.validate_token(&four_part_bad_sig).is_err());
    let short_four_part: String = format!(
        "eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9.a.b.{}",
        "A".repeat(43)
    );
    assert!(svc.validate_token(&short_four_part).is_err());
    let short_bad_sig: String = format!(
        "eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9.eyJ9.{}",
        "A".repeat(43)
    );
    assert_eq!(
        svc.validate_token(&short_bad_sig).unwrap_err(),
        JwtValidationError::InvalidSignature
    );
    let short_sub_tok: String = sign_raw_hs256_payload(
        r#"{"sub":"u"}"#,
        b"super_secret_hs256_signing_key_0123456789",
    );
    assert!(svc.validate_token(&short_sub_tok).is_err());
    let tail_utf8_tok: String = sign_raw_hs256_payload(
        r#"{"sub":"0123456789abcdef","iss":"é"}"#,
        b"super_secret_hs256_signing_key_0123456789",
    );
    assert!(svc.validate_token(&tail_utf8_tok).is_err());
    let tail_esc_tok: String = sign_raw_hs256_payload(
        r#"{"sub":"u","iss":"a\\b"}"#,
        b"super_secret_hs256_signing_key_0123456789",
    );
    assert!(svc.validate_token(&tail_esc_tok).is_err());
    let tail_ctrl_tok: String = sign_raw_hs256_payload(
        "{\"sub\":\"u\",\"iss\":\"a\x01b\"}",
        b"super_secret_hs256_signing_key_0123456789",
    );
    assert!(svc.validate_token(&tail_ctrl_tok).is_err());
    let tail_aud_payload: &str = r#"{"sub":"u1","iss":"auth.example.com","exp":4102444800,"iat":1700000000,"nbf":1700000000,"x":"1234567890","aud":"z"}"#;
    let tail_aud_tok: String = sign_raw_hs256_payload(
        tail_aud_payload,
        b"super_secret_hs256_signing_key_0123456789",
    );
    assert!(svc.validate_token(&tail_aud_tok).is_err());
    let tail_aux_payload: &str = r#"{"sub":"u1","iss":"auth.example.com","exp":4102444800,"iat":1700000000,"nbf":1700000000,"x":"abc","aux":1}"#;
    let tail_aux_tok: String = sign_raw_hs256_payload(
        tail_aux_payload,
        b"super_secret_hs256_signing_key_0123456789",
    );
    assert!(svc.validate_token(&tail_aux_tok).is_ok());
    let tail_audx_payload: &str = r#"{"sub":"u1","iss":"auth.example.com","exp":4102444800,"iat":1700000000,"nbf":1700000000,"x":"abc","audx":1}"#;
    let tail_audx_tok: String = sign_raw_hs256_payload(
        tail_audx_payload,
        b"super_secret_hs256_signing_key_0123456789",
    );
    assert!(svc.validate_token(&tail_audx_tok).is_ok());
    let tail_bs_payload: &str = r#"{"sub":"u1","iss":"auth.example.com","exp":4102444800,"iat":1700000000,"nbf":1700000000,"x":"12345678901234\\z"}"#;
    let tail_bs_tok: String = sign_raw_hs256_payload(
        tail_bs_payload,
        b"super_secret_hs256_signing_key_0123456789",
    );
    assert!(svc.validate_token(&tail_bs_tok).is_ok());
    let mut extra: HashMap<String, Value> = HashMap::new();
    extra.insert("tenant_id".to_string(), json!("org_0123456789_abcdef_xyz"));
    extra.insert("role".to_string(), json!("platform_administrator"));
    let extra_tok: JwtToken = svc
        .generate_token_with_extra_claims(long_sub, extra)
        .unwrap();
    assert_eq!(
        svc.validate_token_with_extra_claims(extra_tok.get_token())
            .unwrap()
            .get_sub(),
        long_sub
    );
    let empty_extra_tok: JwtToken = svc
        .generate_token_with_extra_claims(long_sub, HashMap::new())
        .unwrap();
    let empty_parsed: ExtraJwtClaims = svc
        .validate_token_with_extra_claims(empty_extra_tok.get_token())
        .unwrap();
    assert!(empty_parsed.get_extra().is_empty());
    let mut big_extra: HashMap<String, Value> = HashMap::new();
    for idx in 0..18usize {
        let _: Option<Value> = big_extra.insert(format!("k{idx:02}"), json!(idx));
    }
    let big_extra_tok: JwtToken = svc
        .generate_token_with_extra_claims(long_sub, big_extra)
        .unwrap();
    let big_parsed: ExtraJwtClaims = svc
        .validate_token_with_extra_claims(big_extra_tok.get_token())
        .unwrap();
    assert_eq!(big_parsed.get_extra().len(), 18);
    let utf8_sub: &str = "user_0123456789_caf\u{00e9}_end";
    let utf8_tok: JwtToken = svc.generate_token(utf8_sub).unwrap();
    assert_eq!(
        svc.validate_token(utf8_tok.get_token()).unwrap().get_sub(),
        utf8_sub
    );
    let bad_extra_sep: String = sign_raw_hs256_payload(
        r#"{"sub":"u1","iss":"auth.example.com","exp":4102444800,"iat":1700000000 }"#,
        b"super_secret_hs256_signing_key_0123456789",
    );
    assert!(svc.validate_token_with_extra_claims(&bad_extra_sep).is_ok());
    let unordered_empty_extra: String = sign_raw_hs256_payload(
        r#"{"iss":"auth.example.com","sub":"u1","exp":4102444800,"iat":1700000000}"#,
        b"super_secret_hs256_signing_key_0123456789",
    );
    assert!(
        svc.validate_token_with_extra_claims(&unordered_empty_extra)
            .unwrap()
            .get_extra()
            .is_empty()
    );
    let aud_far_payload: &str = r#"{"sub":"user_0123456789_abcdef","iss":"auth.example.com","exp":4102444800,"iat":1700000000,"nbf":1700000000,"note":"0123456789abcdef0123456789abcdef","aud":"other"}"#;
    let aud_far_tok: String = sign_raw_hs256_payload(
        aud_far_payload,
        b"super_secret_hs256_signing_key_0123456789",
    );
    assert_eq!(
        svc.validate_token(&aud_far_tok).unwrap_err(),
        JwtValidationError::Other("InvalidAudience".to_string())
    );
    let iterations: usize = 200_000;
    let raw_tok: &str = tok.get_token();
    let start_gen: Instant = Instant::now();
    let mut gen_len: usize = 0;
    for _ in 0..iterations {
        let t: JwtToken = svc.generate_token(black_box(long_sub)).unwrap();
        gen_len = gen_len.wrapping_add(black_box(t.get_token().len()));
    }
    let gen_ns: f64 = start_gen.elapsed().as_nanos() as f64 / iterations as f64;
    let start_val: Instant = Instant::now();
    let mut val_exp: usize = 0;
    for _ in 0..iterations {
        let c: JwtExtraJwtClaims = svc.validate_token(black_box(raw_tok)).unwrap();
        val_exp = val_exp.wrapping_add(black_box(c.get_exp()));
    }
    let val_ns: f64 = start_val.elapsed().as_nanos() as f64 / iterations as f64;
    let start_sub: Instant = Instant::now();
    let mut sub_len: usize = 0;
    for _ in 0..iterations {
        let s: String = svc.get_subject_from_token(black_box(raw_tok)).unwrap();
        sub_len = sub_len.wrapping_add(black_box(s.len()));
    }
    let sub_ns: f64 = start_sub.elapsed().as_nanos() as f64 / iterations as f64;
    let mut extra_map: HashMap<String, Value> = HashMap::new();
    let _: Option<Value> = extra_map.insert("role".to_string(), json!("admin"));
    let _: Option<Value> = extra_map.insert("uid".to_string(), json!(424242));
    let _: Option<Value> = extra_map.insert("active".to_string(), json!(true));
    let extra_tok: JwtToken = svc
        .generate_token_with_extra_claims(long_sub, extra_map)
        .unwrap();
    let raw_extra_tok: &str = extra_tok.get_token();
    let start_extra: Instant = Instant::now();
    let mut extra_cnt: usize = 0;
    for _ in 0..iterations {
        let ec: ExtraJwtClaims = svc
            .validate_token_with_extra_claims(black_box(raw_extra_tok))
            .unwrap();
        extra_cnt = extra_cnt.wrapping_add(black_box(ec.get_extra().len()));
    }
    let extra_ns: f64 = start_extra.elapsed().as_nanos() as f64 / iterations as f64;
    let start_extra_borrowed: Instant = Instant::now();
    let mut extra_borrowed_cnt: usize = 0;
    for _ in 0..iterations {
        let cnt: usize = svc
            .validate_token_extra_borrowed(
                black_box(raw_extra_tok),
                |claims: &ExtraClaimsRef<'_>| {
                    let mut acc: usize = claims.len();
                    if let Some(v) = claims.get("uid").and_then(ExtraClaimValueRef::as_u64) {
                        acc = acc.wrapping_add(v as usize);
                    }
                    acc
                },
            )
            .unwrap();
        extra_borrowed_cnt = extra_borrowed_cnt.wrapping_add(black_box(cnt));
    }
    let extra_borrowed_ns: f64 =
        start_extra_borrowed.elapsed().as_nanos() as f64 / iterations as f64;
    let batch_tokens: Vec<String> = (0..64usize)
        .map(|i: usize| {
            let mut bm: HashMap<String, Value> = HashMap::new();
            let _: Option<Value> = bm.insert("role".to_string(), json!("admin"));
            let _: Option<Value> = bm.insert("uid".to_string(), json!(424242 + i));
            let _: Option<Value> = bm.insert("active".to_string(), json!(true));
            svc.generate_token_with_extra_claims(format!("{long_sub}_{i}"), bm)
                .unwrap()
                .get_token()
                .to_owned()
        })
        .collect();
    let mut batch_out: Vec<Result<usize, JwtValidationError>> = Vec::with_capacity(64);
    let batch_rounds: usize = 3_125;
    let start_batch_borrowed: Instant = Instant::now();
    let mut batch_borrowed_cnt: usize = 0;
    for _ in 0..batch_rounds {
        svc.validate_tokens_extra_borrowed_batch_into(
            black_box(&batch_tokens),
            &mut batch_out,
            |claims: &ExtraClaimsRef<'_>| {
                let mut acc: usize = claims.len();
                if let Some(v) = claims.get("uid").and_then(ExtraClaimValueRef::as_u64) {
                    acc = acc.wrapping_add(v as usize);
                }
                acc
            },
        );
        batch_borrowed_cnt = batch_borrowed_cnt.wrapping_add(*batch_out[0].as_ref().unwrap());
    }
    let batch_extra_borrowed_ns: f64 = start_batch_borrowed.elapsed().as_nanos() as f64
        / (batch_rounds * batch_tokens.len()) as f64;
    let gen_subs: Vec<String> = (0..64usize)
        .map(|i: usize| format!("user_batch_id_{i:04}"))
        .collect();
    let mut gen_tok_out: Vec<JwtToken> = Vec::with_capacity(64);
    let start_batch_gen: Instant = Instant::now();
    let mut batch_gen_cnt: usize = 0;
    for _ in 0..batch_rounds {
        svc.generate_tokens_batch_into(black_box(&gen_subs), &mut gen_tok_out)
            .unwrap();
        batch_gen_cnt = batch_gen_cnt.wrapping_add(gen_tok_out[0].get_token().len());
    }
    let batch_gen_ns: f64 =
        start_batch_gen.elapsed().as_nanos() as f64 / (batch_rounds * gen_subs.len()) as f64;
    let mut flat_buf: Vec<u8> = Vec::with_capacity(16_384);
    let mut flat_ranges: Vec<Range<usize>> = Vec::with_capacity(64);
    let start_batch_flat: Instant = Instant::now();
    let mut batch_flat_cnt: usize = 0;
    for _ in 0..batch_rounds {
        svc.generate_token_strings_batch_into(
            black_box(&gen_subs),
            &mut flat_buf,
            &mut flat_ranges,
        )
        .unwrap();
        batch_flat_cnt = batch_flat_cnt.wrapping_add(flat_ranges[0].len());
    }
    let batch_gen_flat_ns: f64 =
        start_batch_flat.elapsed().as_nanos() as f64 / (batch_rounds * gen_subs.len()) as f64;
    assert!(
        gen_len > 0
            && val_exp > 0
            && sub_len > 0
            && extra_cnt > 0
            && extra_borrowed_cnt > 0
            && batch_borrowed_cnt > 0
            && batch_gen_cnt > 0
            && batch_flat_cnt > 0
    );
    println!(
        "[bench jwt-service] gen={gen_ns:.2}ns/op val={val_ns:.2}ns/op sub={sub_ns:.2}ns/op extra={extra_ns:.2}ns/op extra_borrowed={extra_borrowed_ns:.2}ns/op batch_extra_borrowed={batch_extra_borrowed_ns:.2}ns/op batch_gen={batch_gen_ns:.2}ns/op batch_gen_flat={batch_gen_flat_ns:.2}ns/op"
    );
}

#[test]
fn test_validate_token_extra_borrowed_full_matrix() {
    let svc: JwtService = create_test_jwt_service();
    let mut no_aud_svc: JwtService = create_test_jwt_service();
    let mut no_aud_val: Validation = Validation::new(Algorithm::HS256);
    no_aud_val.validate_aud = false;
    no_aud_val.set_issuer(&["test_issuer"]);
    no_aud_svc.set_validation(no_aud_val);
    let now: usize = now_secs();
    let future_exp: usize = now + 3600;
    let empty_tok: JwtToken = svc
        .generate_token_with_extra_claims("u_empty", HashMap::new())
        .unwrap();
    let empty_ok: bool = svc
        .validate_token_extra_borrowed(empty_tok.get_token(), |c: &ExtraClaimsRef<'_>| {
            c.get_sub() == "u_empty"
                && c.get_iss() == "test_issuer"
                && c.get_exp() >= future_exp.saturating_sub(5)
                && c.get_iat() <= now + 5
                && c.is_empty()
                && c.is_empty()
                && !c.contains_key("missing")
        })
        .unwrap();
    assert!(empty_ok);
    let mut flat_extra: HashMap<String, Value> = HashMap::new();
    let _: Option<Value> = flat_extra.insert("role".to_string(), json!("admin"));
    let _: Option<Value> = flat_extra.insert("uid".to_string(), json!(42));
    let _: Option<Value> = flat_extra.insert("active".to_string(), json!(true));
    let _: Option<Value> = flat_extra.insert("muted".to_string(), json!(false));
    let _: Option<Value> = flat_extra.insert("opt".to_string(), json!(null));
    let flat_tok: JwtToken = svc
        .generate_token_with_extra_claims("u_flat", flat_extra)
        .unwrap();
    svc.validate_token_extra_borrowed(flat_tok.get_token(), |c: &ExtraClaimsRef<'_>| {
        assert!(
            svc.validate_token_with_extra_claims(empty_tok.get_token())
                .is_ok()
        );
        let role: ExtraClaimValueRef<'_> = c.get("role").unwrap();
        let uid: ExtraClaimValueRef<'_> = c.get("uid").unwrap();
        let active: ExtraClaimValueRef<'_> = c.get("active").unwrap();
        let muted: ExtraClaimValueRef<'_> = c.get("muted").unwrap();
        let opt: ExtraClaimValueRef<'_> = c.get("opt").unwrap();
        assert_eq!(c.len(), 5);
        assert!(!c.is_empty());
        assert!(c.contains_key("role"));
        assert_eq!(role.as_str(), Some("admin"));
        assert_eq!(role.as_u64(), None);
        assert_eq!(role.as_i64(), None);
        assert_eq!(role.as_f64(), None);
        assert_eq!(role.as_bool(), None);
        assert!(!role.is_null());
        assert_eq!(role.as_json(), None);
        assert_eq!(uid.as_u64(), Some(42));
        assert_eq!(uid.as_str(), None);
        assert_eq!(active.as_bool(), Some(true));
        assert_eq!(muted.as_bool(), Some(false));
        assert!(opt.is_null());
    })
    .unwrap();
    let unordered_payload: String =
        format!(r#"{{"k":"v","iss":"test_issuer","sub":"u_ord","iat":{now},"exp":{future_exp}}}"#);
    let unordered_tok: String = sign_raw_hs256_payload(&unordered_payload, b"test_secret_key");
    let ord_val: Option<String> = svc
        .validate_token_extra_borrowed(&unordered_tok, |c: &ExtraClaimsRef<'_>| {
            c.get("k")
                .and_then(ExtraClaimValueRef::as_str)
                .map(str::to_owned)
        })
        .unwrap();
    assert_eq!(ord_val.as_deref(), Some("v"));
    let aud_payload: String = format!(
        r#"{{"sub":"u_aud","iss":"test_issuer","exp":{future_exp},"iat":{now},"aud":"svc"}}"#
    );
    let aud_tok: String = sign_raw_hs256_payload(&aud_payload, b"test_secret_key");
    assert!(
        svc.validate_token_extra_borrowed(&aud_tok, |c: &ExtraClaimsRef<'_>| c.len())
            .is_err()
    );
    assert_eq!(
        no_aud_svc
            .validate_token_extra_borrowed(&aud_tok, |c: &ExtraClaimsRef<'_>| {
                c.get("aud")
                    .and_then(ExtraClaimValueRef::as_str)
                    .map(str::to_owned)
            })
            .unwrap()
            .as_deref(),
        Some("svc")
    );
    let mut slow_extra: HashMap<String, Value> = HashMap::new();
    let _: Option<Value> = slow_extra.insert("neg".to_string(), json!(-7));
    let _: Option<Value> = slow_extra.insert("flt".to_string(), json!(3.5));
    let _: Option<Value> = slow_extra.insert("obj".to_string(), json!({"x": 1}));
    let _: Option<Value> = slow_extra.insert("arr".to_string(), json!([1, 2]));
    let _: Option<Value> = slow_extra.insert("s".to_string(), json!("hi"));
    let _: Option<Value> = slow_extra.insert("u".to_string(), json!(9));
    let _: Option<Value> = slow_extra.insert("b".to_string(), json!(true));
    let _: Option<Value> = slow_extra.insert("n".to_string(), json!(null));
    let slow_tok: JwtToken = svc
        .generate_token_with_extra_claims("u_slow", slow_extra)
        .unwrap();
    let slow_ok: bool = svc
        .validate_token_extra_borrowed(slow_tok.get_token(), |c: &ExtraClaimsRef<'_>| {
            c.get("neg").and_then(ExtraClaimValueRef::as_i64) == Some(-7)
                && c.get("flt").and_then(ExtraClaimValueRef::as_f64) == Some(3.5)
                && c.get("obj").and_then(ExtraClaimValueRef::as_json) == Some(&json!({"x": 1}))
                && c.get("arr").and_then(ExtraClaimValueRef::as_json) == Some(&json!([1, 2]))
                && c.get("s").and_then(ExtraClaimValueRef::as_str) == Some("hi")
                && c.get("u").and_then(ExtraClaimValueRef::as_u64) == Some(9)
                && c.get("b").and_then(ExtraClaimValueRef::as_bool) == Some(true)
                && c.get("n").is_some_and(ExtraClaimValueRef::is_null)
        })
        .unwrap();
    assert!(slow_ok);
    let mut overflow_extra: HashMap<String, Value> = HashMap::new();
    for idx in 0..18usize {
        let _: Option<Value> = overflow_extra.insert(format!("k{idx:02}"), json!(idx));
    }
    let overflow_tok: JwtToken = svc
        .generate_token_with_extra_claims("u_over", overflow_extra)
        .unwrap();
    assert_eq!(
        svc.validate_token_extra_borrowed(overflow_tok.get_token(), |c: &ExtraClaimsRef<'_>| {
            c.len()
        })
        .unwrap(),
        18
    );
    let mut seventeen_small: String =
        format!(r#"{{"sub":"u","iss":"test_issuer","exp":{future_exp},"iat":{now}"#);
    for idx in 0..17usize {
        seventeen_small.push_str(&format!(r#","a{idx}":{idx}"#));
    }
    seventeen_small.push('}');
    let seventeen_tok: String = sign_raw_hs256_payload(&seventeen_small, b"test_secret_key");
    assert_eq!(
        svc.validate_token_extra_borrowed(&seventeen_tok, |c: &ExtraClaimsRef<'_>| c.len())
            .unwrap(),
        17
    );
    let expired_payload: String =
        r#"{"sub":"u","iss":"test_issuer","exp":1,"iat":1,"k":"v"}"#.to_string();
    let expired_tok: String = sign_raw_hs256_payload(&expired_payload, b"test_secret_key");
    assert_eq!(
        svc.validate_token_extra_borrowed(&expired_tok, |c: &ExtraClaimsRef<'_>| c.len())
            .unwrap_err(),
        JwtValidationError::Expired
    );
    let wrong_sig_tok: String = sign_raw_hs256_payload(&unordered_payload, b"wrong_key");
    assert_eq!(
        svc.validate_token_extra_borrowed(&wrong_sig_tok, |c: &ExtraClaimsRef<'_>| c.len())
            .unwrap_err(),
        JwtValidationError::InvalidSignature
    );
    assert!(
        svc.validate_token_extra_borrowed("not.a.jwt", |c: &ExtraClaimsRef<'_>| c.len())
            .is_err()
    );
    for bad_payload in [
        "a",
        "[]",
        "{}",
        r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"x":1,"iat":1}"#,
        r#"{"sub":"u","iss":"test_issuer","exp":"bad","iat":1}"#,
        r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"iat":1,"k":"v";}"#,
        r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"iat":1 }"#,
        r#"{ "sub":"u","iss":"test_issuer","exp":4102444800,"iat":1}"#,
        r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"iat":1,"sub":"u2"}"#,
        r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"iat":1,"iss":"i2"}"#,
        r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"iat":1,"exp":4102444800}"#,
        r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"iat":1,"iat":2}"#,
        r#"{"sub":"u","iss":"test_issuer","exp":4102444800}"#,
        r#"{"sub":"u","iss":"test_issuer","iat":1}"#,
        r#"{"sub" :"u","iss":"test_issuer","exp":4102444800,"iat":1}"#,
        r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"iat":1,"k":1} "#,
        r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"iat":1},"x":2}"#,
        r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"iat":1,"k":1},"x":2}"#,
        r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"iat":1,"k":1 }"#,
        r#"{"sub":1,"iss":"test_issuer","exp":4102444800,"iat":1}"#,
        r#"{"sub":"u","iss":1,"exp":4102444800,"iat":1}"#,
        r#"{"sub":"u\n","iss":"test_issuer","exp":4102444800,"iat":1}"#,
        r#"{"sub":"u","iss":"test\nissuer","exp":4102444800,"iat":1}"#,
        r#"{"sub":"u","iss":"test_issuer","exp":4102444800,"iat":1,"k":"01234567890123456789012345678901234567890123456789012345678901234567890123456789012345678901234567890123456789012345678901234567890123456789012345678901234567890123456789012345678901234567890123456789012345678901234567890123456789012345678901234567890123456789"}"#,
    ] {
        let tok_raw: String = sign_raw_hs256_payload(bad_payload, b"test_secret_key");
        let expected_ok: bool = svc.validate_token_with_extra_claims(&tok_raw).is_ok();
        let got_ok: bool = svc
            .validate_token_extra_borrowed(&tok_raw, |c: &ExtraClaimsRef<'_>| c.len())
            .is_ok();
        assert_eq!(got_ok, expected_ok);
    }
    let bad_b64_input: &str = "eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9.!!!";
    let bad_b64_key: EncodingKey = EncodingKey::from_secret(b"test_secret_key").unwrap();
    let bad_b64_sig: String =
        sign(bad_b64_input.as_bytes(), &bad_b64_key, Algorithm::HS256).unwrap();
    let bad_b64_tok: String = format!("{bad_b64_input}.{bad_b64_sig}");
    assert!(
        svc.validate_token_extra_borrowed(&bad_b64_tok, |c: &ExtraClaimsRef<'_>| c.len())
            .is_err()
    );
}

#[test]
fn test_validate_tokens_batch_2_batch_and_extra_borrowed_matrix() {
    let svc: JwtService = create_test_jwt_service();
    let now: usize = now_secs();
    let future_exp: usize = now + 3600;
    let t0: JwtToken = svc.generate_token("u0").unwrap();
    let t1: JwtToken = svc.generate_token("u1").unwrap();
    let t_long_rem: JwtToken = svc.generate_token("u".repeat(52)).unwrap();
    let t_multi_blk: JwtToken = svc.generate_token("m".repeat(140)).unwrap();
    let t_big_stack: JwtToken = svc.generate_token("b".repeat(320)).unwrap();
    let bad_sig: String = sign_raw_hs256_payload(
        &format!(
            r#"{{"sub":"bad","iss":"test_issuer","exp":{future_exp},"iat":{now},"nbf":{now}}}"#
        ),
        b"wrong_secret_key",
    );
    let expired_tok: String = sign_raw_hs256_payload(
        r#"{"sub":"exp","iss":"test_issuer","exp":1,"iat":1,"nbf":1}"#,
        b"test_secret_key",
    );
    let future_nbf_tok: String = sign_raw_hs256_payload(
        &format!(
            r#"{{"sub":"nbf","iss":"test_issuer","exp":{},"iat":{now},"nbf":{}}}"#,
            now + 7200,
            now + 3600
        ),
        b"test_secret_key",
    );
    let bad_iss_tok: String = sign_raw_hs256_payload(
        &format!(r#"{{"sub":"u0","iss":"other_iss","exp":{future_exp},"iat":{now},"nbf":{now}}}"#),
        b"test_secret_key",
    );
    let custom_hdr_tok: String = sign_custom_header_hs256(
        &format!(
            r#"{{"sub":"ch","iss":"test_issuer","exp":{future_exp},"iat":{now},"nbf":{now}}}"#
        ),
        b"test_secret_key",
    );
    let empty_res: Vec<Result<JwtExtraJwtClaims, JwtValidationError>> =
        svc.validate_tokens_batch::<&str>(&[]);
    assert!(empty_res.is_empty());
    let empty_extra: Vec<Result<usize, JwtValidationError>> = svc
        .validate_tokens_extra_borrowed_batch::<&str, _, _>(&[], |c: &ExtraClaimsRef<'_>| {
            c.get_sub().len()
        });
    assert!(empty_extra.is_empty());
    let [p0, p1]: [Result<JwtExtraJwtClaims, JwtValidationError>; 2] =
        svc.validate_tokens_batch_2([t0.get_token().as_str(), t1.get_token().as_str()]);
    assert_eq!(p0.unwrap().get_sub(), "u0");
    assert_eq!(p1.unwrap().get_sub(), "u1");
    let [m0, m1]: [Result<JwtExtraJwtClaims, JwtValidationError>; 2] =
        svc.validate_tokens_batch_2([
            t_long_rem.get_token().as_str(),
            t_multi_blk.get_token().as_str(),
        ]);
    assert_eq!(m0.unwrap().get_sub().len(), 52);
    assert_eq!(m1.unwrap().get_sub().len(), 140);
    let [e0, e1]: [Result<JwtExtraJwtClaims, JwtValidationError>; 2] =
        svc.validate_tokens_batch_2([bad_sig.as_str(), expired_tok.as_str()]);
    assert_eq!(e0.unwrap_err(), JwtValidationError::InvalidSignature);
    assert_eq!(e1.unwrap_err(), JwtValidationError::Expired);
    let [f0, f1]: [Result<JwtExtraJwtClaims, JwtValidationError>; 2] =
        svc.validate_tokens_batch_2([t_big_stack.get_token().as_str(), custom_hdr_tok.as_str()]);
    assert_eq!(f0.unwrap().get_sub().len(), 320);
    assert_eq!(f1.unwrap().get_sub(), "ch");
    let mixed: Vec<&str> = vec![
        t0.get_token().as_str(),
        t1.get_token().as_str(),
        t_long_rem.get_token().as_str(),
        t_multi_blk.get_token().as_str(),
        bad_sig.as_str(),
        expired_tok.as_str(),
        bad_iss_tok.as_str(),
        t_big_stack.get_token().as_str(),
        custom_hdr_tok.as_str(),
        "not.a.jwt",
        t0.get_token().as_str(),
    ];
    let batch_res: Vec<Result<JwtExtraJwtClaims, JwtValidationError>> =
        svc.validate_tokens_batch(&mixed);
    assert_eq!(batch_res.len(), mixed.len());
    for (idx, &tok) in mixed.iter().enumerate() {
        let expected: Result<JwtExtraJwtClaims, JwtValidationError> = svc.validate_token(tok);
        assert_eq!(batch_res[idx].is_ok(), expected.is_ok());
        if let (Ok(got_c), Ok(exp_c)) = (&batch_res[idx], &expected) {
            assert_eq!(got_c.get_sub(), exp_c.get_sub());
        }
    }
    let mut borrowed_out: Vec<Result<String, JwtValidationError>> = Vec::new();
    svc.validate_tokens_extra_borrowed_batch_into(
        &mixed,
        &mut borrowed_out,
        |c: &ExtraClaimsRef<'_>| c.get_sub().to_owned(),
    );
    assert_eq!(borrowed_out.len(), mixed.len());
    for (idx, &tok) in mixed.iter().enumerate() {
        let expected: Result<String, JwtValidationError> =
            svc.validate_token_extra_borrowed(tok, |c: &ExtraClaimsRef<'_>| c.get_sub().to_owned());
        assert_eq!(borrowed_out[idx].is_ok(), expected.is_ok());
        if let (Ok(got_s), Ok(exp_s)) = (&borrowed_out[idx], &expected) {
            assert_eq!(got_s, exp_s);
        }
    }
    let mut nbf_sub_svc: JwtService = create_test_jwt_service();
    let mut nbf_val: Validation = Validation::new(Algorithm::HS256);
    nbf_val.validate_nbf = true;
    nbf_val.sub = Some("u0".to_string());
    nbf_val.set_issuer(&["test_issuer", "alt_issuer"]);
    nbf_sub_svc.set_validation(nbf_val);
    let nbf_batch: Vec<Result<JwtExtraJwtClaims, JwtValidationError>> = nbf_sub_svc
        .validate_tokens_batch(&[
            t0.get_token().as_str(),
            t1.get_token().as_str(),
            future_nbf_tok.as_str(),
            bad_iss_tok.as_str(),
        ]);
    assert!(nbf_batch[0].is_ok());
    assert_eq!(
        nbf_batch[1].as_ref().unwrap_err(),
        &JwtValidationError::InvalidSubject
    );
    assert_eq!(
        nbf_batch[2].as_ref().unwrap_err(),
        &JwtValidationError::NotYetValid
    );
    assert_eq!(
        nbf_batch[3].as_ref().unwrap_err(),
        &JwtValidationError::InvalidIssuer
    );
    let mut no_iss_svc: JwtService = create_test_jwt_service();
    let mut no_iss_val: Validation = Validation::new(Algorithm::HS256);
    no_iss_val.iss = None;
    no_iss_svc.set_validation(no_iss_val);
    let [ni0, ni1]: [Result<JwtExtraJwtClaims, JwtValidationError>; 2] =
        no_iss_svc.validate_tokens_batch_2([t0.get_token().as_str(), bad_iss_tok.as_str()]);
    assert!(ni0.is_ok());
    assert!(ni1.is_ok());
    let mut slow_svc: JwtService = create_test_jwt_service();
    let mut slow_val: Validation = Validation::new(Algorithm::HS256);
    slow_val.set_audience(&["aud-a"]);
    slow_val.set_required_spec_claims(&["exp", "aud"]);
    slow_svc.set_validation(slow_val);
    let slow_pair: [Result<JwtExtraJwtClaims, JwtValidationError>; 2] =
        slow_svc.validate_tokens_batch_2([t0.get_token().as_str(), t1.get_token().as_str()]);
    assert!(slow_pair[0].is_err());
    assert!(slow_pair[1].is_err());
    let slow_batch: Vec<Result<JwtExtraJwtClaims, JwtValidationError>> =
        slow_svc.validate_tokens_batch(&[t0.get_token().as_str(), t1.get_token().as_str()]);
    assert_eq!(slow_batch.len(), 2);
    let slow_extra: Vec<Result<usize, JwtValidationError>> = slow_svc
        .validate_tokens_extra_borrowed_batch(
            &[t0.get_token().as_str()],
            |c: &ExtraClaimsRef<'_>| c.len(),
        );
    assert_eq!(slow_extra.len(), 1);
    let mut aud_extra_map: HashMap<String, Value> = HashMap::new();
    let _: Option<Value> = aud_extra_map.insert("aud".to_string(), json!("svc"));
    let aud_tok: JwtToken = svc
        .generate_token_with_extra_claims("u_aud", aud_extra_map)
        .unwrap();
    let mut rem56_len: usize = 30;
    let rem56_tok: String = loop {
        let p: String = format!(
            r#"{{"sub":"{}","iss":"test_issuer","exp":{future_exp},"iat":{now},"nbf":{now}}}"#,
            "x".repeat(rem56_len)
        );
        let tok: String = sign_raw_hs256_payload(&p, b"test_secret_key");
        let sig_in_len: usize = tok.len() - 44;
        if sig_in_len / 64 == 2 && sig_in_len % 64 >= 56 {
            break tok;
        }
        rem56_len += 1;
    };
    let mut rem30_len: usize = 5;
    let rem30_tok: String = loop {
        let p: String = format!(
            r#"{{"sub":"{}","iss":"test_issuer","exp":{future_exp},"iat":{now},"nbf":{now}}}"#,
            "y".repeat(rem30_len)
        );
        let tok: String = sign_raw_hs256_payload(&p, b"test_secret_key");
        let sig_in_len: usize = tok.len() - 44;
        if sig_in_len / 64 == 2 && sig_in_len % 64 < 56 {
            break tok;
        }
        rem30_len += 1;
    };
    let extra_edge: Vec<Result<usize, JwtValidationError>> = svc
        .validate_tokens_extra_borrowed_batch(
            &[aud_tok.get_token().as_str(), rem56_tok.as_str()],
            |c: &ExtraClaimsRef<'_>| c.len(),
        );
    assert!(extra_edge[0].is_err());
    assert!(extra_edge[1].is_ok());
    let same_len_bad_iss: String = sign_raw_hs256_payload(
        &format!(
            r#"{{"sub":"u0","iss":"wrong_issue","exp":{future_exp},"iat":{now},"nbf":{now}}}"#
        ),
        b"test_secret_key",
    );
    let empty_obj_tok: String = sign_raw_hs256_payload("{}", b"test_secret_key");
    let bad_b64_in: &str = "eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9.!!!";
    let bad_b64_k: EncodingKey = EncodingKey::from_secret(b"test_secret_key").unwrap();
    let bad_b64_s: String = sign(bad_b64_in.as_bytes(), &bad_b64_k, Algorithm::HS256).unwrap();
    let bad_b64_tok: String = format!("{bad_b64_in}.{bad_b64_s}");
    let [rev0, rev1]: [Result<JwtExtraJwtClaims, JwtValidationError>; 2] = svc
        .validate_tokens_batch_2([
            t_multi_blk.get_token().as_str(),
            t_long_rem.get_token().as_str(),
        ]);
    assert_eq!(rev0.unwrap().get_sub().len(), 140);
    assert_eq!(rev1.unwrap().get_sub().len(), 52);
    let [rem_pair0, rem_pair1]: [Result<JwtExtraJwtClaims, JwtValidationError>; 2] =
        svc.validate_tokens_batch_2([rem56_tok.as_str(), rem30_tok.as_str()]);
    assert!(rem_pair0.is_ok());
    assert!(rem_pair1.is_ok());
    let [rem_pair2, rem_pair3]: [Result<JwtExtraJwtClaims, JwtValidationError>; 2] =
        svc.validate_tokens_batch_2([rem30_tok.as_str(), rem56_tok.as_str()]);
    assert!(rem_pair2.is_ok());
    assert!(rem_pair3.is_ok());
    let [ok_bad0, ok_bad1]: [Result<JwtExtraJwtClaims, JwtValidationError>; 2] =
        svc.validate_tokens_batch_2([t0.get_token().as_str(), bad_sig.as_str()]);
    assert!(ok_bad0.is_ok());
    assert_eq!(ok_bad1.unwrap_err(), JwtValidationError::InvalidSignature);
    let [ok_big0, ok_big1]: [Result<JwtExtraJwtClaims, JwtValidationError>; 2] =
        svc.validate_tokens_batch_2([t0.get_token().as_str(), t_big_stack.get_token().as_str()]);
    assert!(ok_big0.is_ok());
    assert_eq!(ok_big1.unwrap().get_sub().len(), 320);
    let [big_ok0, big_ok1]: [Result<JwtExtraJwtClaims, JwtValidationError>; 2] =
        svc.validate_tokens_batch_2([t_big_stack.get_token().as_str(), t0.get_token().as_str()]);
    assert_eq!(big_ok0.unwrap().get_sub().len(), 320);
    assert!(big_ok1.is_ok());
    let [ok_iss0, ok_iss1]: [Result<JwtExtraJwtClaims, JwtValidationError>; 2] =
        svc.validate_tokens_batch_2([t0.get_token().as_str(), same_len_bad_iss.as_str()]);
    assert!(ok_iss0.is_ok());
    assert_eq!(ok_iss1.unwrap_err(), JwtValidationError::InvalidIssuer);
    let slot1_batch: Vec<Result<JwtExtraJwtClaims, JwtValidationError>> = svc
        .validate_tokens_batch(&[
            t0.get_token().as_str(),
            bad_sig.as_str(),
            t0.get_token().as_str(),
            t_big_stack.get_token().as_str(),
            t_big_stack.get_token().as_str(),
            t0.get_token().as_str(),
        ]);
    assert!(slot1_batch[0].is_ok());
    assert_eq!(
        slot1_batch[1].as_ref().unwrap_err(),
        &JwtValidationError::InvalidSignature
    );
    assert!(slot1_batch[2].is_ok());
    assert!(slot1_batch[3].is_ok());
    assert!(slot1_batch[4].is_ok());
    assert!(slot1_batch[5].is_ok());
    let extra_fallback: Vec<Result<usize, JwtValidationError>> = svc
        .validate_tokens_extra_borrowed_batch(
            &[
                bad_b64_tok.as_str(),
                empty_obj_tok.as_str(),
                bad_sig.as_str(),
                t_big_stack.get_token().as_str(),
            ],
            |c: &ExtraClaimsRef<'_>| c.len(),
        );
    assert!(extra_fallback[0].is_err());
    assert!(extra_fallback[1].is_err());
    assert!(extra_fallback[2].is_err());
    assert!(extra_fallback[3].is_ok());
    let mut no_exp_aud_svc: JwtService = create_test_jwt_service();
    let mut no_exp_aud_val: Validation = Validation::new(Algorithm::HS256);
    no_exp_aud_val.validate_exp = false;
    no_exp_aud_val.validate_aud = false;
    no_exp_aud_val.validate_nbf = false;
    no_exp_aud_val.set_issuer(&["test_issuer"]);
    no_exp_aud_svc.set_validation(no_exp_aud_val);
    let no_exp_res: Vec<Result<JwtExtraJwtClaims, JwtValidationError>> =
        no_exp_aud_svc.validate_tokens_batch(&[expired_tok.as_str(), t0.get_token().as_str()]);
    assert!(no_exp_res[0].is_ok());
    assert!(no_exp_res[1].is_ok());
    let no_aud_extra: Vec<Result<usize, JwtValidationError>> = no_exp_aud_svc
        .validate_tokens_extra_borrowed_batch(
            &[aud_tok.get_token().as_str(), t0.get_token().as_str()],
            |c: &ExtraClaimsRef<'_>| c.len(),
        );
    assert!(no_aud_extra[0].is_ok());
    assert!(no_aud_extra[1].is_ok());
    let utf8_extra_tok: JwtToken = svc.generate_token("u_caf\u{00e9}").unwrap();
    let quad_edge_std: Vec<Result<JwtExtraJwtClaims, JwtValidationError>> = svc
        .validate_tokens_batch(&[
            "not.a.valid.jwt",
            t0.get_token().as_str(),
            t1.get_token().as_str(),
            t0.get_token().as_str(),
            rem56_tok.as_str(),
            rem30_tok.as_str(),
            t0.get_token().as_str(),
            t_big_stack.get_token().as_str(),
            bad_sig.as_str(),
            t0.get_token().as_str(),
        ]);
    assert!(quad_edge_std[0].is_err());
    assert!(quad_edge_std[4].is_ok());
    assert!(quad_edge_std[8].is_err());
    let quad_edge_extra: Vec<Result<usize, JwtValidationError>> = svc
        .validate_tokens_extra_borrowed_batch(
            &[
                "not.a.valid.jwt",
                t0.get_token().as_str(),
                t1.get_token().as_str(),
                t0.get_token().as_str(),
                rem30_tok.as_str(),
                rem56_tok.as_str(),
                t0.get_token().as_str(),
                utf8_extra_tok.get_token().as_str(),
                rem30_tok.as_str(),
                rem30_tok.as_str(),
                rem56_tok.as_str(),
                rem30_tok.as_str(),
                rem30_tok.as_str(),
                rem30_tok.as_str(),
                rem30_tok.as_str(),
                rem56_tok.as_str(),
                t_big_stack.get_token().as_str(),
                t0.get_token().as_str(),
                t0.get_token().as_str(),
                t0.get_token().as_str(),
                t0.get_token().as_str(),
                t_big_stack.get_token().as_str(),
                t0.get_token().as_str(),
                t0.get_token().as_str(),
                t0.get_token().as_str(),
                t0.get_token().as_str(),
                t_big_stack.get_token().as_str(),
                t0.get_token().as_str(),
            ],
            |c: &ExtraClaimsRef<'_>| c.len(),
        );
    assert!(quad_edge_extra[0].is_err());
    assert!(quad_edge_extra[7].is_ok());
    let pair_malformed: Vec<Result<JwtExtraJwtClaims, JwtValidationError>> =
        svc.validate_tokens_batch(&["bad.tok", t0.get_token().as_str()]);
    assert!(pair_malformed[0].is_err());
    assert!(pair_malformed[1].is_ok());
    let pair_slot1_bad: Vec<Result<JwtExtraJwtClaims, JwtValidationError>> =
        svc.validate_tokens_batch(&[t0.get_token().as_str(), bad_sig.as_str()]);
    assert!(pair_slot1_bad[0].is_ok());
    assert!(pair_slot1_bad[1].is_err());
    let pair_slot1_big: Vec<Result<JwtExtraJwtClaims, JwtValidationError>> =
        svc.validate_tokens_batch(&[t0.get_token().as_str(), t_big_stack.get_token().as_str()]);
    assert!(pair_slot1_big[0].is_ok());
    assert!(pair_slot1_big[1].is_ok());
    let quad_lane3_big: Vec<Result<JwtExtraJwtClaims, JwtValidationError>> = svc
        .validate_tokens_batch(&[
            t0.get_token().as_str(),
            t0.get_token().as_str(),
            t0.get_token().as_str(),
            t_big_stack.get_token().as_str(),
        ]);
    assert!(quad_lane3_big[3].is_ok());
    let quad_r0_ge56: Vec<Result<JwtExtraJwtClaims, JwtValidationError>> = svc
        .validate_tokens_batch(&[
            rem56_tok.as_str(),
            rem30_tok.as_str(),
            rem30_tok.as_str(),
            rem30_tok.as_str(),
        ]);
    assert!(quad_r0_ge56[0].is_ok());
    let neg_extra_tok: String = sign_raw_hs256_payload(
        &format!(r#"{{"sub":"u1","iss":"test_issuer","exp":{future_exp},"iat":{now},"neg":-7}}"#),
        b"test_secret_key",
    );
    assert_eq!(
        svc.validate_token_extra_borrowed(&neg_extra_tok, |c: &ExtraClaimsRef<'_>| {
            c.get("neg").and_then(ExtraClaimValueRef::as_i64)
        })
        .unwrap(),
        Some(-7)
    );
    let pair_malformed_extra: Vec<Result<usize, JwtValidationError>> = svc
        .validate_tokens_extra_borrowed_batch(
            &["bad.tok", t0.get_token().as_str()],
            |c: &ExtraClaimsRef<'_>| c.len(),
        );
    assert!(pair_malformed_extra[0].is_err());
    assert!(pair_malformed_extra[1].is_ok());
    let cfg: JwtConfig = JwtConfig::new("test_secret_key", 3600, "test_issuer");
    let rsa_n_e_svc: JwtService = JwtService::new(
        cfg.clone(),
        EncodingKey::from_secret(b"test_secret_key").unwrap(),
        DecodingKey::from_rsa_components("AQAB", "AQAB").unwrap(),
        Validation::new(Algorithm::HS256),
    );
    let rsa_der_svc: JwtService = JwtService::new(
        cfg,
        EncodingKey::from_secret(b"test_secret_key").unwrap(),
        DecodingKey::from_rsa_der(&[0u8; 4]),
        Validation::new(Algorithm::HS256),
    );
    for non_hmac in [&rsa_n_e_svc, &rsa_der_svc] {
        let [nh0, nh1]: [Result<JwtExtraJwtClaims, JwtValidationError>; 2] =
            non_hmac.validate_tokens_batch_2([t0.get_token().as_str(), t1.get_token().as_str()]);
        assert!(nh0.is_err());
        assert!(nh1.is_err());
        let nh_b: Vec<Result<JwtExtraJwtClaims, JwtValidationError>> =
            non_hmac.validate_tokens_batch(&[t0.get_token().as_str(), t1.get_token().as_str()]);
        assert!(nh_b[0].is_err());
        let nh_e: Vec<Result<usize, JwtValidationError>> = non_hmac
            .validate_tokens_extra_borrowed_batch(
                &[t0.get_token().as_str(), t1.get_token().as_str()],
                |c: &ExtraClaimsRef<'_>| c.len(),
            );
        assert!(nh_e[0].is_err());
    }
}

#[test]
fn test_generate_tokens_batch_into_parity_and_edges() {
    let svc: JwtService = create_test_jwt_service();
    let mut out: Vec<JwtToken> = Vec::new();
    svc.generate_tokens_batch_into::<&str>(&[], &mut out)
        .unwrap();
    assert!(out.is_empty());
    let short_subs: [&str; 3] = ["u0", "u1", "u2"];
    let short_batch: Vec<JwtToken> = svc.generate_tokens_batch(&short_subs).unwrap();
    assert_eq!(short_batch.len(), 3);
    for (idx, tok) in short_batch.iter().enumerate() {
        let claims: JwtExtraJwtClaims = svc.validate_token(tok.get_token()).unwrap();
        assert_eq!(claims.get_sub(), short_subs[idx]);
    }
    let long_a: String = "a".repeat(52);
    let long_b: String = "b".repeat(120);
    let huge_sub: String = "z".repeat(420);
    let subs: Vec<&str> = vec![
        "user-000",
        "user-001",
        "user-002",
        "user-003",
        "user-004",
        "esc\"sub",
        long_a.as_str(),
        long_b.as_str(),
        huge_sub.as_str(),
        "tail-009",
    ];
    svc.generate_tokens_batch_into(&subs, &mut out).unwrap();
    assert_eq!(out.len(), subs.len());
    let tok_refs: Vec<&str> = out
        .iter()
        .map(|t: &JwtToken| t.get_token().as_str())
        .collect();
    let validated: Vec<Result<JwtExtraJwtClaims, JwtValidationError>> =
        svc.validate_tokens_batch(&tok_refs);
    for (idx, res) in validated.into_iter().enumerate() {
        let claims: JwtExtraJwtClaims = res.unwrap();
        assert_eq!(claims.get_sub(), subs[idx]);
        assert_eq!(claims.get_iss(), "test_issuer");
    }
    let quad_diff_blocks: Vec<&str> = vec!["short-0", long_a.as_str(), long_b.as_str(), "short-3"];
    let diff_out: Vec<JwtToken> = svc.generate_tokens_batch(&quad_diff_blocks).unwrap();
    for (idx, tok) in diff_out.iter().enumerate() {
        let claims: JwtExtraJwtClaims = svc.validate_token(tok.get_token()).unwrap();
        assert_eq!(claims.get_sub(), quad_diff_blocks[idx]);
    }
    let esc_iss_svc: JwtService =
        JwtService::from(JwtConfig::new("test_secret_key", 3600, "iss\"escaped"));
    let esc_out: Vec<JwtToken> = esc_iss_svc
        .generate_tokens_batch(&["s0", "s1", "s2", "s3"])
        .unwrap();
    assert_eq!(esc_out.len(), 4);
    for tok in &esc_out {
        assert_eq!(
            esc_iss_svc
                .validate_token(tok.get_token())
                .unwrap()
                .get_iss(),
            "iss\"escaped"
        );
    }
    let fresh_exp_svc: JwtService =
        JwtService::from(JwtConfig::new("test_secret_key", 7200, "test_issuer"));
    let fresh_out: Vec<JwtToken> = fresh_exp_svc
        .generate_tokens_batch(&["f0", "f1", "f2", "f3", "f4"])
        .unwrap();
    assert_eq!(fresh_out.len(), 5);
    let bad_enc_svc: JwtService = JwtService::new(
        JwtConfig::new("test_secret_key", 3600, "test_issuer"),
        EncodingKey::from_ed_der(&[]),
        DecodingKey::from_secret(b"test_secret_key").unwrap(),
        Validation::new(Algorithm::HS256),
    );
    assert!(bad_enc_svc.generate_tokens_batch(&["x"]).is_err());
    let bad_ts_tok: String = sign_raw_hs256_payload(
        r#"{"sub":"u0","iss":"test_issuer","exp":12345678a0,"iat":1234567890,"nbf":1234567890}"#,
        b"test_secret_key",
    );
    assert!(svc.validate_token(&bad_ts_tok).is_err());
    assert!(svc.validate_token_with_extra_claims(&bad_ts_tok).is_err());
    let bad_ts_tok2: String = sign_raw_hs256_payload(
        r#"{"sub":"u0","iss":"test_issuer","exp":123456789a,"iat":1234567890,"nbf":1234567890}"#,
        b"test_secret_key",
    );
    assert!(svc.validate_token(&bad_ts_tok2).is_err());
    assert!(svc.validate_token_with_extra_claims(&bad_ts_tok2).is_err());
    let cold_thread_res: Vec<JwtToken> = thread::spawn(|| {
        let cold_svc: JwtService = create_test_jwt_service();
        cold_svc
            .generate_tokens_batch(&["c0", "c1", "c2", "c3"])
            .unwrap()
    })
    .join()
    .unwrap();
    assert_eq!(cold_thread_res.len(), 4);
    let s_short: String = "s".repeat(4);
    let s_rem56: String = "r".repeat(32);
    let s_exact128: String = "e".repeat(35);
    let s_2blk: String = "m".repeat(58);
    let s_3blk: String = "l".repeat(110);
    let s_huge: String = "h".repeat(300);
    let quad_edge_batches: [[&str; 4]; 18] = [
        [
            s_2blk.as_str(),
            s_2blk.as_str(),
            s_2blk.as_str(),
            s_2blk.as_str(),
        ],
        [
            s_exact128.as_str(),
            s_exact128.as_str(),
            s_exact128.as_str(),
            s_exact128.as_str(),
        ],
        [
            s_3blk.as_str(),
            s_short.as_str(),
            s_short.as_str(),
            s_short.as_str(),
        ],
        [
            s_short.as_str(),
            s_3blk.as_str(),
            s_short.as_str(),
            s_short.as_str(),
        ],
        [
            s_short.as_str(),
            s_short.as_str(),
            s_3blk.as_str(),
            s_short.as_str(),
        ],
        [
            s_short.as_str(),
            s_short.as_str(),
            s_short.as_str(),
            s_3blk.as_str(),
        ],
        [
            s_rem56.as_str(),
            s_short.as_str(),
            s_short.as_str(),
            s_short.as_str(),
        ],
        [
            s_short.as_str(),
            s_rem56.as_str(),
            s_short.as_str(),
            s_short.as_str(),
        ],
        [
            s_short.as_str(),
            s_short.as_str(),
            s_rem56.as_str(),
            s_short.as_str(),
        ],
        [
            s_short.as_str(),
            s_short.as_str(),
            s_short.as_str(),
            s_rem56.as_str(),
        ],
        [
            s_huge.as_str(),
            s_short.as_str(),
            s_short.as_str(),
            s_short.as_str(),
        ],
        [
            s_short.as_str(),
            s_huge.as_str(),
            s_short.as_str(),
            s_short.as_str(),
        ],
        [
            s_short.as_str(),
            s_short.as_str(),
            s_huge.as_str(),
            s_short.as_str(),
        ],
        [
            s_short.as_str(),
            s_short.as_str(),
            s_short.as_str(),
            s_huge.as_str(),
        ],
        ["e\"0", s_short.as_str(), s_short.as_str(), s_short.as_str()],
        [s_short.as_str(), "e\"1", s_short.as_str(), s_short.as_str()],
        [s_short.as_str(), s_short.as_str(), "e\"2", s_short.as_str()],
        [s_short.as_str(), s_short.as_str(), s_short.as_str(), "e\"3"],
    ];
    for batch in quad_edge_batches {
        svc.generate_tokens_batch_into(&batch, &mut out).unwrap();
        assert_eq!(out.len(), 4);
        for (idx, tok) in out.iter().enumerate() {
            let claims: JwtExtraJwtClaims = svc.validate_token(tok.get_token()).unwrap();
            assert_eq!(claims.get_sub(), batch[idx]);
        }
        let mut f_buf: Vec<u8> = Vec::new();
        let mut f_ranges: Vec<Range<usize>> = Vec::new();
        svc.generate_token_strings_batch_into(&batch, &mut f_buf, &mut f_ranges)
            .unwrap();
        assert_eq!(f_ranges.len(), 4);
        for (idx, range) in f_ranges.iter().enumerate() {
            let tok_str: &str = from_utf8(&f_buf[range.clone()]).unwrap();
            let claims: JwtExtraJwtClaims = svc.validate_token(tok_str).unwrap();
            assert_eq!(claims.get_sub(), batch[idx]);
        }
    }
    let mut flat_buf: Vec<u8> = Vec::new();
    let mut flat_ranges: Vec<Range<usize>> = Vec::new();
    let empty_subs: [&str; 0] = [];
    svc.generate_token_strings_batch_into(&empty_subs, &mut flat_buf, &mut flat_ranges)
        .unwrap();
    assert!(flat_buf.is_empty() && flat_ranges.is_empty());
    let short_subs: [&str; 3] = ["s0", "s1", "s2"];
    svc.generate_token_strings_batch_into(&short_subs, &mut flat_buf, &mut flat_ranges)
        .unwrap();
    assert_eq!(flat_ranges.len(), 3);
    for (idx, range) in flat_ranges.iter().enumerate() {
        let tok_str: &str = from_utf8(&flat_buf[range.clone()]).unwrap();
        assert_eq!(
            svc.validate_token(tok_str).unwrap().get_sub(),
            short_subs[idx]
        );
    }
    let five_subs: [&str; 5] = ["a", "ab", "abc", "abcd", "f4"];
    svc.generate_token_strings_batch_into(&five_subs, &mut flat_buf, &mut flat_ranges)
        .unwrap();
    assert_eq!(flat_ranges.len(), 5);
    for (idx, range) in flat_ranges.iter().enumerate() {
        let tok_str: &str = from_utf8(&flat_buf[range.clone()]).unwrap();
        assert_eq!(
            svc.validate_token(tok_str).unwrap().get_sub(),
            five_subs[idx]
        );
    }
    let mut esc_cfg: JwtConfig = JwtConfig::default();
    esc_cfg.set_secret("test_secret_key_for_jwt_testing_1234567890".to_string());
    esc_cfg.set_issuer("iss\"quote".to_string());
    esc_cfg.set_expiration_seconds(3600);
    let esc_svc: JwtService = JwtService::from(esc_cfg);
    esc_svc
        .generate_token_strings_batch_into(&five_subs, &mut flat_buf, &mut flat_ranges)
        .unwrap();
    assert_eq!(flat_ranges.len(), 5);
    let mut big_iss_cfg: JwtConfig = JwtConfig::default();
    big_iss_cfg.set_secret("test_secret_key_for_jwt_testing_1234567890".to_string());
    big_iss_cfg.set_issuer("i".repeat(320));
    big_iss_cfg.set_expiration_seconds(3600);
    let big_iss_svc: JwtService = JwtService::from(big_iss_cfg);
    big_iss_svc
        .generate_token_strings_batch_into(&five_subs, &mut flat_buf, &mut flat_ranges)
        .unwrap();
    assert_eq!(flat_ranges.len(), 5);
    let mut diff_exp_cfg: JwtConfig = JwtConfig::default();
    diff_exp_cfg.set_secret("test_secret_key_for_jwt_testing_1234567890".to_string());
    diff_exp_cfg.set_issuer("test_issuer".to_string());
    diff_exp_cfg.set_expiration_seconds(7200);
    let diff_exp_svc: JwtService = JwtService::from(diff_exp_cfg);
    diff_exp_svc
        .generate_token_strings_batch_into(&five_subs, &mut flat_buf, &mut flat_ranges)
        .unwrap();
    assert_eq!(flat_ranges.len(), 5);
    let fresh_svc: JwtService = diff_exp_svc;
    let fresh_len: usize = thread::spawn(move || {
        let mut t_buf: Vec<u8> = Vec::new();
        let mut t_ranges: Vec<Range<usize>> = Vec::new();
        fresh_svc
            .generate_token_strings_batch_into(
                &["fresh0", "fresh1", "fresh2", "fresh3"],
                &mut t_buf,
                &mut t_ranges,
            )
            .unwrap();
        t_ranges.len()
    })
    .join()
    .unwrap();
    assert_eq!(fresh_len, 4);
    let mut bad_cfg: JwtConfig = JwtConfig::default();
    bad_cfg.set_secret(String::new());
    bad_cfg.set_issuer("test_issuer".to_string());
    bad_cfg.set_expiration_seconds(3600);
    let mut bad_svc: JwtService = JwtService::from(bad_cfg);
    bad_svc.set_encoding_key(EncodingKey::from_rsa_der(&[0u8; 4]));
    assert!(
        bad_svc
            .generate_token_strings_batch_into(&five_subs, &mut flat_buf, &mut flat_ranges)
            .is_err()
    );
    let jwt_service: JwtService = create_test_jwt_service();
    let now: usize = now_secs();
    let future_exp: usize = now + 3600;
    let iss_first_edges: Vec<String> = vec![
        format!(r#"{{"iss":"test_issuer","x":1,"iat":{now},"nbf":{now},"sub":"u"}}"#),
        format!(r#"{{"iss":"test_issuer","exp":{future_exp},"x":1,"nbf":{now},"sub":"u"}}"#),
        format!(r#"{{"iss":"test_issuer","exp":{future_exp},"iat":{now},"x":1,"sub":"u"}}"#),
        format!(r#"{{"iss":"test_issuer","exp":{future_exp},"iat":{now},"nbf":{now},"x":"u"}}"#),
        format!(
            r#"{{"iss":"test_issuer","exp":{future_exp},"iat":{now},"nbf":{now},"sub":"u","extra":1}}"#
        ),
    ];
    for payload in &iss_first_edges {
        let tok: String = sign_raw_hs256_payload(payload, b"test_secret_key");
        let _: Result<JwtExtraJwtClaims, JwtValidationError> = jwt_service.validate_token(&tok);
    }
    let long_sub_140: String = "s".repeat(140);
    let long_subs: [&str; 4] = [
        long_sub_140.as_str(),
        long_sub_140.as_str(),
        long_sub_140.as_str(),
        long_sub_140.as_str(),
    ];
    let mut long_buf: Vec<u8> = Vec::new();
    let mut long_ranges: Vec<Range<usize>> = Vec::new();
    jwt_service
        .generate_token_strings_batch_into(&long_subs, &mut long_buf, &mut long_ranges)
        .unwrap();
    assert_eq!(long_ranges.len(), 4);
    for r in &long_ranges {
        let tok: &str = from_utf8(&long_buf[r.clone()]).unwrap();
        let claims: JwtExtraJwtClaims = jwt_service.validate_token(tok).unwrap();
        assert_eq!(claims.get_sub(), long_sub_140.as_str());
    }
    let long_sub_200: String = "l".repeat(200);
    let long_subs_200: [&str; 4] = [
        long_sub_200.as_str(),
        long_sub_200.as_str(),
        long_sub_200.as_str(),
        long_sub_200.as_str(),
    ];
    jwt_service
        .generate_token_strings_batch_into(&long_subs_200, &mut long_buf, &mut long_ranges)
        .unwrap();
    assert_eq!(long_ranges.len(), 4);
    for r in &long_ranges {
        let tok: &str = from_utf8(&long_buf[r.clone()]).unwrap();
        let claims: JwtExtraJwtClaims = jwt_service.validate_token(tok).unwrap();
        assert_eq!(claims.get_sub(), long_sub_200.as_str());
    }
    let mut exact_cfg: JwtConfig = JwtConfig::default();
    exact_cfg.set_secret("test_secret_key".to_string());
    exact_cfg.set_issuer("i".repeat(31));
    exact_cfg.set_expiration_seconds(3600);
    let exact_svc: JwtService = JwtService::from(exact_cfg);
    let mut exact_buf: Vec<u8> = Vec::new();
    let mut exact_ranges: Vec<Range<usize>> = Vec::new();
    for pad_len in 0..48usize {
        let mut p_cfg: JwtConfig = JwtConfig::default();
        p_cfg.set_secret("test_secret_key".to_string());
        p_cfg.set_issuer("i".repeat(12 + pad_len));
        p_cfg.set_expiration_seconds(3600);
        let p_svc: JwtService = JwtService::from(p_cfg);
        p_svc
            .generate_token_strings_batch_into(
                &["a", "b", "c", "d"],
                &mut exact_buf,
                &mut exact_ranges,
            )
            .unwrap();
        assert_eq!(exact_ranges.len(), 4);
    }
    exact_svc
        .generate_token_strings_batch_into(
            &["u0", "u1", "u2", "u3"],
            &mut exact_buf,
            &mut exact_ranges,
        )
        .unwrap();
    assert_eq!(exact_ranges.len(), 4);
    let mut long_iss_cfg: JwtConfig = JwtConfig::default();
    long_iss_cfg.set_secret("test_secret_key".to_string());
    long_iss_cfg.set_issuer("i".repeat(72));
    long_iss_cfg.set_expiration_seconds(3600);
    let long_iss_svc: JwtService = JwtService::from(long_iss_cfg);
    long_iss_svc
        .generate_token_strings_batch_into(
            &["s0", "s1", "s2", "s3"],
            &mut exact_buf,
            &mut exact_ranges,
        )
        .unwrap();
    assert_eq!(exact_ranges.len(), 4);
    let mut cached_toks: Vec<String> = Vec::with_capacity(16);
    for round in 0..2usize {
        exact_svc
            .generate_token_strings_batch_into(
                &["sub_a", "sub_b", "sub_c", "sub_d"],
                &mut exact_buf,
                &mut exact_ranges,
            )
            .unwrap();
        assert_eq!(exact_ranges.len(), 4);
        if round == 0 {
            for r in &exact_ranges {
                cached_toks.push(from_utf8(&exact_buf[r.clone()]).unwrap().to_owned());
            }
        }
    }
    let mut short_sub_toks: Vec<String> = Vec::with_capacity(12);
    for tok in cached_toks.iter().take(4) {
        short_sub_toks.push(tok.clone());
    }
    for idx in 0..4usize {
        short_sub_toks.push(
            exact_svc
                .generate_token(format!("s{idx}"))
                .unwrap()
                .get_token()
                .to_owned(),
        );
    }
    for idx in 0..4usize {
        short_sub_toks.push(
            exact_svc
                .generate_token(format!("short_diff_{idx}"))
                .unwrap()
                .get_token()
                .to_owned(),
        );
    }
    let mut val_out: Vec<Result<JwtExtraJwtClaims, JwtValidationError>> = Vec::new();
    exact_svc.validate_tokens_batch_into(&short_sub_toks, &mut val_out);
    assert_eq!(val_out.len(), 12);
    assert!(val_out.iter().all(Result::is_ok));
    let mut extra_toks: Vec<String> = Vec::with_capacity(16);
    for idx in 0..4usize {
        let mut m: HashMap<String, Value> = HashMap::new();
        let _: Option<Value> = m.insert("k".to_string(), json!(idx));
        extra_toks.push(
            exact_svc
                .generate_token_with_extra_claims(
                    format!("shared_prefix_subject_0123456789_{idx}"),
                    m,
                )
                .unwrap()
                .get_token()
                .to_owned(),
        );
    }
    for idx in 0..4usize {
        let mut m: HashMap<String, Value> = HashMap::new();
        let _: Option<Value> = m.insert("k".to_string(), json!(idx));
        extra_toks.push(
            exact_svc
                .generate_token_with_extra_claims(
                    format!("other_prefix_subject_0123456789_{idx}"),
                    m,
                )
                .unwrap()
                .get_token()
                .to_owned(),
        );
    }
    for idx in 0..4usize {
        let mut m: HashMap<String, Value> = HashMap::new();
        let _: Option<Value> = m.insert("k".to_string(), json!(idx));
        extra_toks.push(
            exact_svc
                .generate_token_with_extra_claims(format!("d{idx}_diff"), m)
                .unwrap()
                .get_token()
                .to_owned(),
        );
    }
    let mut extra_out: Vec<Result<usize, JwtValidationError>> = Vec::new();
    exact_svc.validate_tokens_extra_borrowed_batch_into(
        &extra_toks,
        &mut extra_out,
        |c: &ExtraClaimsRef<'_>| c.len(),
    );
    assert_eq!(extra_out.len(), 12);
    assert!(extra_out.iter().all(Result::is_ok));
    let mut short_v_toks: Vec<String> = Vec::with_capacity(8);
    for s_len in [2usize, 10, 22, 34] {
        let mut s_cfg: JwtConfig = JwtConfig::default();
        s_cfg.set_secret("test_secret_key".to_string());
        s_cfg.set_issuer("i".repeat(s_len));
        s_cfg.set_expiration_seconds(3600);
        let s_svc: JwtService = JwtService::from(s_cfg);
        s_svc
            .generate_token_strings_batch_into(
                &["a", "bb", "ccc", "dddd"],
                &mut exact_buf,
                &mut exact_ranges,
            )
            .unwrap();
        short_v_toks.clear();
        for r in &exact_ranges {
            short_v_toks.push(from_utf8(&exact_buf[r.clone()]).unwrap().to_owned());
        }
        s_svc.validate_tokens_batch_into(&short_v_toks, &mut val_out);
        assert_eq!(val_out.len(), 4);
        assert!(val_out.iter().all(Result::is_ok));
    }
    let mut alt_exp_cfg: JwtConfig = JwtConfig::default();
    alt_exp_cfg.set_secret("test_secret_key".to_string());
    alt_exp_cfg.set_issuer("i".repeat(31));
    alt_exp_cfg.set_expiration_seconds(7200);
    let alt_exp_svc: JwtService = JwtService::from(alt_exp_cfg);
    alt_exp_svc
        .generate_token_strings_batch_into(
            &["e0", "e1", "e2", "e3"],
            &mut exact_buf,
            &mut exact_ranges,
        )
        .unwrap();
    assert_eq!(exact_ranges.len(), 4);
    let mut alt_iss_same_len_cfg: JwtConfig = JwtConfig::default();
    alt_iss_same_len_cfg.set_secret("test_secret_key".to_string());
    alt_iss_same_len_cfg.set_issuer("j".repeat(31));
    alt_iss_same_len_cfg.set_expiration_seconds(7200);
    let alt_iss_same_len_svc: JwtService = JwtService::from(alt_iss_same_len_cfg);
    alt_iss_same_len_svc
        .generate_token_strings_batch_into(
            &["e0", "e1", "e2", "e3"],
            &mut exact_buf,
            &mut exact_ranges,
        )
        .unwrap();
    assert_eq!(exact_ranges.len(), 4);
    let tiny_tok: String = sign_raw_hs256_payload(r#"{"sub":"u"}"#, b"test_secret_key");
    let p_a: String = exact_svc
        .generate_token("shared_p64_alpha_0123456789_001")
        .unwrap()
        .get_token()
        .to_owned();
    let p_b: String = exact_svc
        .generate_token("other_p64_beta_0123456789_002")
        .unwrap()
        .get_token()
        .to_owned();
    let branch_toks: Vec<String> = vec![
        tiny_tok.clone(),
        p_a.clone(),
        p_a.clone(),
        p_a.clone(),
        p_a.clone(),
        p_a.clone(),
        p_a.clone(),
        p_a.clone(),
        p_a.clone(),
        p_a.clone(),
        p_a.clone(),
        p_a.clone(),
        p_b.clone(),
        p_b.clone(),
        p_b.clone(),
        p_b.clone(),
        p_a.clone(),
        p_a.clone(),
        p_b.clone(),
        p_a.clone(),
        p_a.clone(),
        p_a.clone(),
        p_a.clone(),
        p_b.clone(),
    ];
    exact_svc.validate_tokens_batch_into(&branch_toks, &mut val_out);
    assert_eq!(val_out.len(), branch_toks.len());
    exact_svc.validate_tokens_extra_borrowed_batch_into(
        &branch_toks,
        &mut extra_out,
        |c: &ExtraClaimsRef<'_>| c.len(),
    );
    assert_eq!(extra_out.len(), branch_toks.len());
    let long_prefix_a: String =
        "shared_128_prefix_alpha_0123456789_abcdefghijklmnopqrstuvwxyz_0123456789".to_string();
    let long_prefix_b: String =
        "shared_128_prefix_bravo_9876543210_zyxwvutsrqponmlkjihgfedcba_9876543210".to_string();
    let mut tok_128: Vec<String> = Vec::with_capacity(16);
    for k in 0..8usize {
        let mut bm: HashMap<String, Value> = HashMap::new();
        let _: Option<Value> = bm.insert("uid".to_string(), json!(100 + k));
        tok_128.push(
            exact_svc
                .generate_token_with_extra_claims(format!("{long_prefix_a}_{k}"), bm)
                .unwrap()
                .get_token()
                .to_owned(),
        );
    }
    for k in 0..8usize {
        let mut bm: HashMap<String, Value> = HashMap::new();
        let _: Option<Value> = bm.insert("uid".to_string(), json!(200 + k));
        tok_128.push(
            exact_svc
                .generate_token_with_extra_claims(format!("{long_prefix_b}_{k}"), bm)
                .unwrap()
                .get_token()
                .to_owned(),
        );
    }
    exact_svc.validate_tokens_extra_borrowed_batch_into(
        &tok_128,
        &mut extra_out,
        |c: &ExtraClaimsRef<'_>| c.len(),
    );
    assert_eq!(extra_out.len(), 16);
    assert!(extra_out.iter().all(Result::is_ok));
    let quad_len_subs: [&str; 16] = [
        "s0",
        "s1",
        "s2",
        "s3",
        "medium_sub_0001",
        "medium_sub_0002",
        "medium_sub_0003",
        "medium_sub_0004",
        "longer_subject_28_bytes_0001",
        "longer_subject_28_bytes_0002",
        "longer_subject_28_bytes_0003",
        "longer_subject_28_bytes_0004",
        "very_long_subject_exceeding_36_raw_bytes_fallback_0001",
        "very_long_subject_exceeding_36_raw_bytes_fallback_0002",
        "very_long_subject_exceeding_36_raw_bytes_fallback_0003",
        "very_long_subject_exceeding_36_raw_bytes_fallback_0004",
    ];
    exact_svc
        .generate_token_strings_batch_into(&quad_len_subs, &mut exact_buf, &mut exact_ranges)
        .unwrap();
    assert_eq!(exact_ranges.len(), 16);
    let mut quad_len_toks: Vec<String> = Vec::with_capacity(16);
    for r in &exact_ranges {
        quad_len_toks.push(from_utf8(&exact_buf[r.clone()]).unwrap().to_owned());
    }
    exact_svc.validate_tokens_batch_into(&quad_len_toks, &mut val_out);
    assert_eq!(val_out.len(), 16);
    assert!(val_out.iter().all(Result::is_ok));
    let short_cfg: JwtConfig = JwtConfig::new("a", 3600, "b");
    let mut short_svc: JwtService = JwtService::from(short_cfg);
    let mut short_val: Validation = Validation::new(Algorithm::HS256);
    short_val.validate_exp = false;
    short_val.validate_aud = false;
    short_val.set_issuer(&["b"]);
    short_svc.set_validation(short_val);
    let tiny_input: &str =
        "eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJ1IiwiaXNzIjoiYiIsImV4cCI6MSwiaWF0IjoxfQ";
    let tiny_sig: String = sign(
        tiny_input.as_bytes(),
        &EncodingKey::from_secret(b"a").unwrap(),
        Algorithm::HS256,
    )
    .unwrap();
    let tiny_tok: String = format!("{tiny_input}.{tiny_sig}");
    let long_a: String = "same_prefix_for_w01_block_padding_alpha_0000000000".to_owned();
    let long_b: String = "same_prefix_for_w01_block_padding_bravo_0000000000".to_owned();
    let mut mixed_w01_toks: Vec<String> = vec![tiny_tok.clone(); 4];
    for (idx, extra_pad) in ["x", "x", "x", &"z".repeat(70)].iter().enumerate() {
        let mut bm: HashMap<String, Value> = HashMap::new();
        let _: Option<Value> = bm.insert("tag".to_string(), json!(extra_pad));
        let _: Option<Value> = bm.insert("n".to_string(), json!(idx));
        mixed_w01_toks.push(
            short_svc
                .generate_token_with_extra_claims(format!("{long_a}_{idx}"), bm)
                .unwrap()
                .get_token()
                .to_owned(),
        );
    }
    let mut rem56_pad: String = String::new();
    for pad_len in 0..64usize {
        let cand_pad: String = "y".repeat(pad_len);
        let mut bm: HashMap<String, Value> = HashMap::new();
        let _: Option<Value> = bm.insert("tag".to_string(), json!(&cand_pad));
        let _: Option<Value> = bm.insert("n".to_string(), json!(0usize));
        let cand_tok: String = short_svc
            .generate_token_with_extra_claims(format!("{long_b}_0"), bm)
            .unwrap()
            .get_token()
            .to_owned();
        let d2: usize = cand_tok.rsplit_once('.').unwrap().0.len();
        if d2 >= 128 && (d2 % 64) >= 56 {
            rem56_pad = cand_pad;
            break;
        }
    }
    for idx in 0..4usize {
        let mut bm: HashMap<String, Value> = HashMap::new();
        let _: Option<Value> = bm.insert("tag".to_string(), json!(&rem56_pad));
        let _: Option<Value> = bm.insert("n".to_string(), json!(idx));
        mixed_w01_toks.push(
            short_svc
                .generate_token_with_extra_claims(format!("{long_b}_{idx}"), bm)
                .unwrap()
                .get_token()
                .to_owned(),
        );
    }
    for idx in 0..4usize {
        let mut bm: HashMap<String, Value> = HashMap::new();
        let _: Option<Value> = bm.insert("n".to_string(), json!(idx));
        let sub_val: String = format!(
            "same_prefix_only_64_bytes_{}_{}",
            if idx == 3 {
                "diff_w01_segment_9999"
            } else {
                "same_w01_segment_0000"
            },
            idx
        );
        mixed_w01_toks.push(
            short_svc
                .generate_token_with_extra_claims(sub_val, bm)
                .unwrap()
                .get_token()
                .to_owned(),
        );
    }
    mixed_w01_toks.push(tiny_tok.clone());
    mixed_w01_toks.push(tiny_tok.clone());
    mixed_w01_toks.push(tiny_tok.clone());
    mixed_w01_toks.push(tiny_tok);
    let mut mixed_out: Vec<Result<usize, JwtValidationError>> = Vec::new();
    short_svc.validate_tokens_extra_borrowed_batch_into(
        &mixed_w01_toks,
        &mut mixed_out,
        |c: &ExtraClaimsRef<'_>| c.len(),
    );
    assert_eq!(mixed_out.len(), 20);
    assert!(mixed_out.iter().all(Result::is_ok));
    let esc_tok: String = short_svc
        .generate_token_with_extra_claims("esc\"sub\\01234567890123456789", HashMap::new())
        .unwrap()
        .get_token()
        .to_owned();
    let esc_batch: [String; 2] = [esc_tok.clone(), esc_tok];
    short_svc.validate_tokens_extra_borrowed_batch_into(
        &esc_batch,
        &mut mixed_out,
        |c: &ExtraClaimsRef<'_>| c.len(),
    );
    assert_eq!(mixed_out.len(), 2);
    assert!(mixed_out.iter().all(Result::is_ok));
}

#[test]
fn test_generate_token_strings_batch_into_w012_short56_and_chunk16_matrix() {
    fn make_svc(iss: &str) -> JwtService {
        let cfg: JwtConfig = JwtConfig::new(
            "jwt_w012_short56_matrix_secret_key_0123456789".to_string(),
            3600,
            iss.to_string(),
        );
        JwtService::from(cfg)
    }
    fn verify_batch(svc: &JwtService, subs: &[String]) {
        let mut flat_buf: Vec<u8> = Vec::new();
        let mut ranges: Vec<Range<usize>> = Vec::new();
        svc.generate_token_strings_batch_into(subs, &mut flat_buf, &mut ranges)
            .unwrap();
        assert_eq!(ranges.len(), subs.len());
        for (idx, r) in ranges.iter().enumerate() {
            let tok: &str = from_utf8(&flat_buf[r.clone()]).unwrap();
            let claims: JwtExtraJwtClaims = svc.validate_token(tok).unwrap();
            assert_eq!(claims.get_sub(), &subs[idx]);
        }
    }
    let svc_short_iss: JwtService = make_svc("ab");
    let svc_mid_iss: JwtService = make_svc("issuer_mid_len_01234567890123");
    let svc_w012_iss: JwtService = make_svc("issuer_w012_len_012345678901234567890123");
    let mut short_chunk16: Vec<String> = (0..16usize).map(|i: usize| format!("u{i:02}")).collect();
    verify_batch(&svc_short_iss, &short_chunk16);
    short_chunk16[15] = "u\"15".to_string();
    verify_batch(&svc_short_iss, &short_chunk16);
    let long_chunk16: Vec<String> = (0..16usize)
        .map(|i: usize| format!("subject_over_32_bytes_chunk16_break_{i:02}"))
        .collect();
    verify_batch(&svc_short_iss, &long_chunk16);
    let short_uniform_cases: Vec<Vec<String>> = vec![
        (0..4usize).map(|i: usize| format!("a{i}")).collect(),
        (0..4usize)
            .map(|i: usize| format!("sub_len_14_{i:03}"))
            .collect(),
        (0..4usize)
            .map(|i: usize| format!("sub_len_26_padded_{i:08}"))
            .collect(),
        (0..4usize)
            .map(|i: usize| format!("sub_len_35_padded_012345678_{i:07}"))
            .collect(),
        vec![
            "s0".to_string(),
            "sub_medium_1".to_string(),
            "sub_longer_00002".to_string(),
            "s3".to_string(),
        ],
    ];
    for iss in [
        "a",
        "ab",
        "issuer_0123",
        "issuer_012345678901234",
        "issuer_0123456789012345678901234567",
    ] {
        let svc: JwtService = make_svc(iss);
        for case in &short_uniform_cases {
            verify_batch(&svc, case);
        }
    }
    let w012_cases: Vec<Vec<String>> = vec![
        (0..4usize).map(|i: usize| format!("w{i:03}")).collect(),
        (0..4usize)
            .map(|i: usize| format!("w012_short16_{i:02}"))
            .collect(),
        (0..4usize)
            .map(|i: usize| format!("w012_short32_payload_{i:04}"))
            .collect(),
        vec![
            "a0".to_string(),
            "w012_short32_mix_0000001".to_string(),
            "w012_short32_mix_0000002".to_string(),
            "b3".to_string(),
        ],
        vec![
            "s_len_08".to_string(),
            "sub_length_22_chars_01".to_string(),
            "sub_length_22_chars_02".to_string(),
            "s_len_08".to_string(),
        ],
        vec![
            "s_len_08".to_string(),
            "w012_two_chunk_0123456789012345678901234567890123456789012345".to_string(),
            "s_len_08".to_string(),
            "s_len_08".to_string(),
        ],
        (0..4usize)
            .map(|i: usize| format!("w012_mid_32_56_subject_payload_01234567_{i:04}"))
            .collect(),
        (0..4usize)
            .map(|i: usize| format!("w012_ge56_subject_payload_012345678901234567890123456789_{i:04}"))
            .collect(),
        (0..4usize)
            .map(|i: usize| {
                format!(
                    "w012_two_blocks_common_subject_012345678901234567890123456789012345678901234567890123456789_{i:04}"
                )
            })
            .collect(),
        vec![
            "tiny".to_string(),
            "w012_mixed_chunks_012345678901234567890123456789012345678901234567890123456789"
                .to_string(),
            "medium_subject_0123456789".to_string(),
            "w012_mixed_chunks_tail_01234567890123456789012345678901234567890123456789".to_string(),
        ],
    ];
    for svc in [&svc_short_iss, &svc_mid_iss, &svc_w012_iss] {
        for case in &w012_cases {
            verify_batch(svc, case);
        }
    }
    let prefixed_tail_cases: Vec<Vec<String>> = vec![
        (0..4usize)
            .map(|i: usize| {
                format!("prefixed_ge56_0123456789012345678901234567890123456789012345678901234567890123456789012345_{i:04}")
            })
            .collect(),
        vec![
            "p0_01234567890123456789012345678901234567890123456789012345".to_string(),
            "p1_0123456789012345678901234567890123456789012345678901234567890123456789012345678901234567890123456789"
                .to_string(),
            "p2_01234567890123456789012345678901234567890123456789012345".to_string(),
            "p3_01234567890123456789012345678901234567890123456789012345".to_string(),
        ],
    ];
    for case in &prefixed_tail_cases {
        verify_batch(&svc_short_iss, case);
    }
}

#[test]
fn test_round36_w0_short56_and_extra_borrowed_edge_coverage() {
    fn sign_b64(payload_b64: &str) -> String {
        let key: EncodingKey = EncodingKey::from_secret(b"r36_cov_secret_key_0123456789").unwrap();
        let signing_input: String = format!("eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9.{payload_b64}");
        let sig: String = sign(signing_input.as_bytes(), &key, Algorithm::HS256).unwrap();
        format!("{signing_input}.{sig}")
    }
    let secret: &str = "r36_cov_secret_key_0123456789";
    let mut flat_buf: Vec<u8> = Vec::new();
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for iss_len in 0..24usize {
        let cfg: JwtConfig = JwtConfig::new(secret.to_string(), 3600, "a".repeat(iss_len));
        let svc: JwtService = JwtService::from(cfg);
        for sub_len in 16..=22usize {
            let subs: Vec<String> = (0..4usize)
                .map(|idx: usize| format!("{}{idx}", "s".repeat(sub_len - 1)))
                .collect();
            svc.generate_token_strings_batch_into(&subs, &mut flat_buf, &mut ranges)
                .unwrap();
            assert_eq!(ranges.len(), 4);
            for (idx, r) in ranges.iter().enumerate() {
                let tok: &str = from_utf8(&flat_buf[r.clone()]).unwrap();
                let claims: JwtExtraJwtClaims = svc.validate_token(tok).unwrap();
                assert_eq!(claims.get_sub(), &subs[idx]);
            }
        }
    }
    let mut diff_len_subs: Vec<String> = (0..8usize)
        .map(|idx: usize| format!("user_sub_len18_00{idx}"))
        .collect();
    diff_len_subs[4] = "user_sub_len19_0004".to_string();
    let mut esc_subs: Vec<String> = (0..8usize)
        .map(|idx: usize| format!("user_sub_len18_00{idx}"))
        .collect();
    esc_subs[4] = "user_sub\"len18_004".to_string();
    for iss_len in 14..22usize {
        let cfg: JwtConfig = JwtConfig::new(secret.to_string(), 3600, "a".repeat(iss_len));
        let svc: JwtService = JwtService::from(cfg);
        svc.generate_token_strings_batch_into(&diff_len_subs, &mut flat_buf, &mut ranges)
            .unwrap();
        assert_eq!(ranges.len(), 8);
        svc.generate_token_strings_batch_into(&esc_subs, &mut flat_buf, &mut ranges)
            .unwrap();
        assert_eq!(ranges.len(), 8);
    }
    let w0_cfg: JwtConfig = JwtConfig::new(secret.to_string(), 3600, "test_issuer".to_string());
    let w0_svc: JwtService = JwtService::from(w0_cfg);
    let mut chunk16_ge16: Vec<String> = (0..16usize)
        .map(|idx: usize| format!("chunk16_subject_len_25_{idx:02}"))
        .collect();
    w0_svc
        .generate_token_strings_batch_into(&chunk16_ge16, &mut flat_buf, &mut ranges)
        .unwrap();
    assert_eq!(ranges.len(), 16);
    chunk16_ge16[15] = "chunk16_subject\"len_25_15".to_string();
    w0_svc
        .generate_token_strings_batch_into(&chunk16_ge16, &mut flat_buf, &mut ranges)
        .unwrap();
    assert_eq!(ranges.len(), 16);
    let short14_subs: Vec<String> = (0..16usize)
        .map(|idx: usize| format!("sub_len14_{idx:04}"))
        .collect();
    w0_svc
        .generate_token_strings_batch_into(&short14_subs, &mut flat_buf, &mut ranges)
        .unwrap();
    assert_eq!(ranges.len(), 16);
    let mut val_cfg: JwtConfig = JwtConfig::new(secret.to_string(), 3600, "b".to_string());
    val_cfg.set_expiration_seconds(3600);
    let mut val_svc: JwtService = JwtService::from(val_cfg);
    let mut val: Validation = Validation::new(Algorithm::HS256);
    val.validate_exp = false;
    val.validate_aud = false;
    val.set_issuer(&["b"]);
    val_svc.set_validation(val);
    let p48: String = encode_test_b64url(br#"{"iss":"b","iat":1,"sub":"a00","exp":9999999999}"#);
    let p49: String = encode_test_b64url(br#"{"iss":"b","iat":1,"sub":"b000","exp":9999999999}"#);
    let p50: String = encode_test_b64url(br#"{"iss":"b","iat":1,"sub":"c0000","exp":9999999999}"#);
    let p51: String = encode_test_b64url(br#"{"iss":"b","iat":1,"sub":"d00000","exp":9999999999}"#);
    assert_eq!(p48.len(), 64);
    assert_eq!(p49.len(), 66);
    assert_eq!(p50.len(), 67);
    assert_eq!(p51.len(), 68);
    let quad_valid: [String; 4] = [
        sign_b64(&p48),
        sign_b64(&p49),
        sign_b64(&p50),
        sign_b64(&p51),
    ];
    let mut out: Vec<Result<usize, JwtValidationError>> = Vec::new();
    val_svc.validate_tokens_extra_borrowed_batch_into(
        &quad_valid,
        &mut out,
        |c: &ExtraClaimsRef<'_>| c.len(),
    );
    assert_eq!(out.len(), 4);
    assert!(out.iter().all(Result::is_ok));
    let mut p68_bad: Vec<u8> = p51.as_bytes().to_vec();
    p68_bad[67] = b'!';
    let mut p66_bad_char: Vec<u8> = p49.as_bytes().to_vec();
    p66_bad_char[65] = b'!';
    let mut p66_bad_bits: Vec<u8> = p49.as_bytes().to_vec();
    p66_bad_bits[65] = b'B';
    let quad_err1: [String; 4] = [
        sign_b64(&format!("{p48}A")),
        sign_b64(from_utf8(&p68_bad).unwrap()),
        sign_b64(from_utf8(&p66_bad_char).unwrap()),
        sign_b64(from_utf8(&p66_bad_bits).unwrap()),
    ];
    val_svc.validate_tokens_extra_borrowed_batch_into(
        &quad_err1,
        &mut out,
        |c: &ExtraClaimsRef<'_>| c.len(),
    );
    assert_eq!(out.len(), 4);
    assert!(out.iter().all(Result::is_err));
    let mut p67_bad_char: Vec<u8> = p50.as_bytes().to_vec();
    p67_bad_char[66] = b'!';
    let mut p67_bad_bits: Vec<u8> = p50.as_bytes().to_vec();
    p67_bad_bits[66] = b'B';
    let mut bad_sig_tok: String = sign_b64(&p48);
    let last_byte: u8 = bad_sig_tok.pop().unwrap() as u8;
    bad_sig_tok.push(if last_byte == b'A' { 'B' } else { 'A' });
    let short_payload: String = encode_test_b64url(br#"{"iss":"b","iat":1,"sub":"z","exp":1}"#);
    assert!(short_payload.len() < 64);
    let quad_err2: [String; 4] = [
        sign_b64(from_utf8(&p67_bad_char).unwrap()),
        sign_b64(from_utf8(&p67_bad_bits).unwrap()),
        bad_sig_tok,
        sign_b64(&short_payload),
    ];
    val_svc.validate_tokens_extra_borrowed_batch_into(
        &quad_err2,
        &mut out,
        |c: &ExtraClaimsRef<'_>| c.len(),
    );
    assert_eq!(out.len(), 4);
    assert!(out[0].is_err());
    assert!(out[1].is_err());
    assert!(out[2].is_err());
    assert!(out[3].is_ok());
    let mut raw49_bs: Vec<u8> = br#"{"iss":"b","iat":1,"sub":"e000","exp":9999999999}"#.to_vec();
    raw49_bs[48] = b'\\';
    let mut raw49_ctrl: Vec<u8> = br#"{"iss":"b","iat":1,"sub":"f000","exp":9999999999}"#.to_vec();
    raw49_ctrl[48] = 0x01;
    let mut raw50_bs: Vec<u8> = br#"{"iss":"b","iat":1,"sub":"g0000","exp":9999999999}"#.to_vec();
    raw50_bs[48] = b'\\';
    raw50_bs[49] = b'\\';
    let mut raw50_ctrl: Vec<u8> = br#"{"iss":"b","iat":1,"sub":"h0000","exp":9999999999}"#.to_vec();
    raw50_ctrl[48] = 0x01;
    raw50_ctrl[49] = 0x01;
    let quad_non_plain: [String; 4] = [
        sign_b64(&encode_test_b64url(&raw49_bs)),
        sign_b64(&encode_test_b64url(&raw49_ctrl)),
        sign_b64(&encode_test_b64url(&raw50_bs)),
        sign_b64(&encode_test_b64url(&raw50_ctrl)),
    ];
    val_svc.validate_tokens_extra_borrowed_batch_into(
        &quad_non_plain,
        &mut out,
        |c: &ExtraClaimsRef<'_>| c.len(),
    );
    assert_eq!(out.len(), 4);
    assert!(out.iter().all(Result::is_err));
    for bad_lit in [
        r#"{"sub":"u","iss":"b","exp":9999999999,"a":txxx}"#,
        r#"{"sub":"u","iss":"b","exp":9999999999,"a":fxxx}"#,
        r#"{"sub":"u","iss":"b","exp":9999999999,"a":nxxx}"#,
    ] {
        let tok: String = sign_b64(&encode_test_b64url(bad_lit.as_bytes()));
        let res: Result<usize, JwtValidationError> =
            val_svc.validate_token_extra_borrowed(&tok, |c: &ExtraClaimsRef<'_>| c.len());
        assert!(res.is_err());
    }
}

#[test]
fn test_round41_w01_flat_and_tokens_reuse_coverage() {
    let mut cfg_w01: JwtConfig = JwtConfig::default();
    let _: &mut JwtConfig = cfg_w01.set_secret("round41_w01_secret_key_0123456789".to_string());
    let _: &mut JwtConfig = cfg_w01.set_issuer("issuer_w01_len25_01234567".to_string());
    let _: &mut JwtConfig = cfg_w01.set_expiration_seconds(3600);
    let svc_w01: JwtService = JwtService::from(cfg_w01);
    let mut flat_buf: Vec<u8> = Vec::new();
    let mut flat_ranges: Vec<Range<usize>> = Vec::new();
    for subs in [
        vec!["", "", "", ""],
        vec!["a", "b", "c", "d"],
        vec!["u001", "u002", "u003", "u004"],
        vec![
            "sub_len_13_00",
            "sub_len_13_01",
            "sub_len_13_02",
            "sub_len_13_03",
        ],
        vec![
            "u001",
            "u002",
            "u003",
            "long_diff",
            "u005",
            "u006",
            "u007",
            "u008",
        ],
        vec![
            "u\"01", "u002", "u003", "u004", "u005", "u006", "u007", "u008",
        ],
        vec![
            "u001", "u\\02", "u003", "u004", "u005", "u006", "u007", "u008",
        ],
        vec![
            "u001", "u002", "u\"03", "u004", "u005", "u006", "u007", "u008",
        ],
        vec![
            "u001", "u002", "u003", "u\x0104", "u005", "u006", "u007", "u008",
        ],
    ] {
        svc_w01
            .generate_token_strings_batch_into(&subs, &mut flat_buf, &mut flat_ranges)
            .unwrap();
        assert_eq!(flat_ranges.len(), subs.len());
        for (idx, r) in flat_ranges.iter().enumerate() {
            let tok_s: &str = from_utf8(&flat_buf[r.clone()]).unwrap();
            assert_eq!(svc_w01.validate_token(tok_s).unwrap().get_sub(), subs[idx]);
        }
    }
    let mut cfg_w0_13: JwtConfig = JwtConfig::default();
    let _: &mut JwtConfig = cfg_w0_13.set_secret("round41_w0_secret_key_0123456789".to_string());
    let _: &mut JwtConfig = cfg_w0_13.set_issuer("issuer_w0_l13".to_string());
    let _: &mut JwtConfig = cfg_w0_13.set_expiration_seconds(3600);
    let svc_w0_13: JwtService = JwtService::from(cfg_w0_13);
    let mut tok_out: Vec<JwtToken> = Vec::new();
    let subs_16: [&str; 4] = [
        "sub_sixteen_0001",
        "sub_sixteen_0002",
        "sub_sixteen_0003",
        "sub_sixteen_0004",
    ];
    svc_w0_13
        .generate_tokens_batch_into(&subs_16, &mut tok_out)
        .unwrap();
    assert_eq!(tok_out.len(), 4);
    let _: &mut JwtToken = tok_out[0].set_token_type("Custom".to_string());
    let _: &mut JwtToken = tok_out[1].set_token(String::new());
    svc_w0_13
        .generate_tokens_batch_into(&subs_16, &mut tok_out)
        .unwrap();
    for (idx, tok) in tok_out.iter().enumerate() {
        assert_eq!(tok.get_token_type(), "Bearer");
        assert_eq!(
            svc_w0_13.validate_token(tok.get_token()).unwrap().get_sub(),
            subs_16[idx]
        );
    }
    let mut cfg_w0_20: JwtConfig = JwtConfig::default();
    let _: &mut JwtConfig = cfg_w0_20.set_secret("round41_w0_secret_key_0123456789".to_string());
    let _: &mut JwtConfig = cfg_w0_20.set_issuer("issuer_w0_len20_0123".to_string());
    let _: &mut JwtConfig = cfg_w0_20.set_expiration_seconds(3600);
    let svc_w0_20: JwtService = JwtService::from(cfg_w0_20);
    for subs in [
        [
            "user_batch_id_0001",
            "user_batch_id_0002",
            "user_batch_id_0003",
            "user_batch_id_0004",
        ],
        [
            "user_batch_id_00001",
            "user_batch_id_00002",
            "user_batch_id_00003",
            "user_batch_id_00004",
        ],
        [
            "user_batch_id_000001",
            "user_batch_id_000002",
            "user_batch_id_000003",
            "user_batch_id_000004",
        ],
        [
            "user_batch_id_00000001",
            "user_batch_id_00000002",
            "user_batch_id_00000003",
            "user_batch_id_00000004",
        ],
        ["short", "short", "short", "short"],
        [
            "user_batch_id_0001",
            "user_batch_id_0002",
            "short",
            "user_batch_id_0004",
        ],
        [
            "user_batch_id_0001",
            "user_batch_id_\"002",
            "user_batch_id_0003",
            "user_batch_id_0004",
        ],
    ] {
        svc_w0_20
            .generate_tokens_batch_into(&subs, &mut tok_out)
            .unwrap();
        assert_eq!(tok_out.len(), 4);
        for (idx, tok) in tok_out.iter().enumerate() {
            assert_eq!(
                svc_w0_20.validate_token(tok.get_token()).unwrap().get_sub(),
                subs[idx]
            );
        }
    }
    svc_w0_20
        .generate_token_strings_batch_into(&subs_16, &mut flat_buf, &mut flat_ranges)
        .unwrap();
    for (idx, r) in flat_ranges.iter().enumerate() {
        let tok_s: &str = from_utf8(&flat_buf[r.clone()]).unwrap();
        assert_eq!(
            svc_w0_20.validate_token(tok_s).unwrap().get_sub(),
            subs_16[idx]
        );
    }
}

#[test]
fn test_round45_schema_cache_and_exp_first_prefix_coverage() {
    let svc: JwtService = create_test_jwt_service();
    let secret: &[u8] = svc.get_config().get_secret().as_bytes();
    let iss: &str = svc.get_config().get_issuer().as_str();
    let now: usize = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as usize;
    let exp: usize = now + 3600;
    let exp_only: String = sign_raw_hs256_payload(
        &format!("{{\"exp\":{exp},\"iat\":{now},\"iss\":\"{iss}\",\"sub\":\"exp_only\"}}"),
        secret,
    );
    let (sub_v, cnt_v): (String, usize) = svc
        .validate_token_extra_borrowed(&exp_only, |c: &ExtraClaimsRef<'_>| {
            (c.get_sub().to_owned(), c.len())
        })
        .unwrap();
    assert_eq!(sub_v, "exp_only");
    assert_eq!(cnt_v, 0);
    let exp_with_extra: String = sign_raw_hs256_payload(
        &format!(
            "{{\"exp\":{exp},\"iat\":{now},\"iss\":\"{iss}\",\"sub\":\"exp_extra\",\"role\":\"ops\",\"uid\":7}}"
        ),
        secret,
    );
    let role_v: String = svc
        .validate_token_extra_borrowed(&exp_with_extra, |c: &ExtraClaimsRef<'_>| {
            c.get("role")
                .and_then(ExtraClaimValueRef::as_str)
                .unwrap()
                .to_owned()
        })
        .unwrap();
    assert_eq!(role_v, "ops");
    for payload in [
        format!("{{\"exp\":\"bad\",\"iat\":{now},\"iss\":\"{iss}\",\"sub\":\"u\"}}"),
        format!("{{\"exp\":{exp},\"sub\":\"u\",\"iss\":\"{iss}\",\"iat\":{now}}}"),
        format!("{{\"exp\":{exp},\"iat\":\"bad\",\"iss\":\"{iss}\",\"sub\":\"u\"}}"),
        format!("{{\"exp\":{exp},\"iat\":{now},\"sub\":\"u\",\"iss\":\"{iss}\"}}"),
        format!("{{\"exp\":{exp},\"iat\":{now},\"iss\":\"unterminated}}"),
        format!("{{\"exp\":{exp},\"iat\":{now},\"iss\":\"{iss}\",\"role\":\"a\",\"sub\":\"u\"}}"),
        format!("{{\"exp\":{exp},\"iat\":{now},\"iss\":\"{iss}\",\"sub\":\"unterminated}}"),
        format!("{{\"exp\":{exp},\"iat\":{now},\"iss\":\"{iss}\",\"sub\":\"u\" }}"),
    ] {
        let tok: String = sign_raw_hs256_payload(&payload, secret);
        let _: Result<usize, JwtValidationError> =
            svc.validate_token_extra_borrowed(&tok, |c: &ExtraClaimsRef<'_>| c.len());
    }
    let long_sub: &str = "user_round45_prefix_shared_subject_0123456789";
    let t_seed: String = sign_raw_hs256_payload(
        &format!(
            "{{\"sub\":\"{long_sub}_0\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now},\"s\":\"ok\",\"n\":9,\"t\":true,\"f\":false,\"z\":null}}"
        ),
        secret,
    );
    let t_hit_prefix: String = sign_raw_hs256_payload(
        &format!(
            "{{\"sub\":\"{long_sub}_1\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now},\"z\":null,\"f\":false,\"t\":true,\"n\":10,\"s\":\"yes\"}}"
        ),
        secret,
    );
    let t_hit_no_prefix: String = sign_raw_hs256_payload(
        &format!(
            "{{\"sub\":\"short_sub\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now},\"k\":\"v\"}}"
        ),
        secret,
    );
    let t_no_extra: String = sign_raw_hs256_payload(
        &format!("{{\"sub\":\"{long_sub}_2\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now}}}"),
        secret,
    );
    let t_non_sub_start: String = sign_raw_hs256_payload(
        &format!("{{\"iss\":\"{iss}\",\"sub\":\"u\",\"exp\":{exp},\"iat\":{now}}}"),
        secret,
    );
    let t_mid_mismatch: String = sign_raw_hs256_payload(
        &format!(
            "{{\"sub\":\"{long_sub}_3\",\"iss\":\"{iss}\",\"exp\":{},\"iat\":{now}}}",
            exp + 1
        ),
        secret,
    );
    let t_mid_oob: String =
        sign_raw_hs256_payload(&format!("{{\"sub\":\"{long_sub}_4\"}}"), secret);
    let t_bad_first_sep: String = sign_raw_hs256_payload(
        &format!("{{\"sub\":\"{long_sub}_5\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now} }}"),
        secret,
    );
    let t_bad_key_quote: String = sign_raw_hs256_payload(
        &format!(
            "{{\"sub\":\"{long_sub}_6\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now}, \"k\":1}}"
        ),
        secret,
    );
    let t_bad_key_colon: String = sign_raw_hs256_payload(
        &format!(
            "{{\"sub\":\"{long_sub}_7\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now},\"k\" :1}}"
        ),
        secret,
    );
    let t_dup_sub: String = sign_raw_hs256_payload(
        &format!(
            "{{\"sub\":\"{long_sub}_8\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now},\"sub\":\"x\"}}"
        ),
        secret,
    );
    let t_dup_iss: String = sign_raw_hs256_payload(
        &format!(
            "{{\"sub\":\"{long_sub}_9\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now},\"iss\":\"x\"}}"
        ),
        secret,
    );
    let t_dup_exp: String = sign_raw_hs256_payload(
        &format!(
            "{{\"sub\":\"{long_sub}_a\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now},\"exp\":1}}"
        ),
        secret,
    );
    let t_dup_iat: String = sign_raw_hs256_payload(
        &format!(
            "{{\"sub\":\"{long_sub}_b\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now},\"iat\":1}}"
        ),
        secret,
    );
    let t_aud: String = sign_raw_hs256_payload(
        &format!(
            "{{\"sub\":\"{long_sub}_c\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now},\"aud\":\"a\"}}"
        ),
        secret,
    );
    let t_nested_val: String = sign_raw_hs256_payload(
        &format!(
            "{{\"sub\":\"{long_sub}_d\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now},\"arr\":[1]}}"
        ),
        secret,
    );
    let t_bad_sep: String = sign_raw_hs256_payload(
        &format!(
            "{{\"sub\":\"{long_sub}_e\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now},\"k\":1 }}"
        ),
        secret,
    );
    let t_unterm_prefix: String =
        sign_raw_hs256_payload(&format!("{{\"sub\":\"{long_sub}_unterminated}}"), secret);
    let t_unterm_short: String = sign_raw_hs256_payload("{\"sub\":\"unterminated}", secret);
    let t_unterm_key: String = sign_raw_hs256_payload(
        &format!("{{\"sub\":\"{long_sub}_f\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now},\"k}}"),
        secret,
    );
    let t_unterm_str: String = sign_raw_hs256_payload(
        &format!(
            "{{\"sub\":\"{long_sub}_g\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now},\"k\":\"v}}"
        ),
        secret,
    );
    let t_overflow_num: String = sign_raw_hs256_payload(
        &format!(
            "{{\"sub\":\"{long_sub}_h\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now},\"k\":99999999999999999999999999}}"
        ),
        secret,
    );
    let mut many_pairs: String =
        format!("{{\"sub\":\"{long_sub}_i\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now}");
    let mut ki: usize = 0;
    while ki < 17 {
        many_pairs.push_str(&format!(",\"k{ki}\":{ki}"));
        ki += 1;
    }
    many_pairs.push('}');
    let t_17_extras: String = sign_raw_hs256_payload(&many_pairs, secret);
    let exp_trailing_brace: String = sign_raw_hs256_payload(
        &format!("{{\"exp\":{exp},\"iat\":{now},\"iss\":\"{iss}\",\"sub\":\"u\"}}}}"),
        secret,
    );
    let t_no_extra_trailing_brace: String = sign_raw_hs256_payload(
        &format!("{{\"sub\":\"u\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now}}}}}"),
        secret,
    );
    let t_extra_bad_sep_space: String = sign_raw_hs256_payload(
        &format!("{{\"sub\":\"u\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now},\"a\":\"x\" }}"),
        secret,
    );
    let t_extra_trailing_brace: String = sign_raw_hs256_payload(
        &format!("{{\"sub\":\"u\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now},\"a\":1}}}}"),
        secret,
    );
    let batch: Vec<String> = vec![
        t_seed,
        t_hit_prefix,
        t_hit_no_prefix,
        t_no_extra,
        t_non_sub_start,
        t_mid_mismatch,
        t_mid_oob,
        t_bad_first_sep,
        t_bad_key_quote,
        t_bad_key_colon,
        t_dup_sub,
        t_dup_iss,
        t_dup_exp,
        t_dup_iat,
        t_aud,
        t_nested_val,
        t_bad_sep,
        t_unterm_prefix,
        t_unterm_short,
        t_unterm_key,
        t_unterm_str,
        t_overflow_num,
        t_17_extras,
        exp_only,
        exp_trailing_brace,
        t_no_extra_trailing_brace,
        t_extra_bad_sep_space,
        t_extra_trailing_brace,
    ];
    let mut out: Vec<Result<usize, JwtValidationError>> = Vec::new();
    svc.validate_tokens_extra_borrowed_batch_into(&batch, &mut out, |c: &ExtraClaimsRef<'_>| {
        c.len()
    });
    assert_eq!(out.len(), batch.len());
    assert_eq!(out[0].as_ref().unwrap(), &5);
    assert_eq!(out[1].as_ref().unwrap(), &5);
    assert_eq!(out[2].as_ref().unwrap(), &1);
    assert_eq!(out[3].as_ref().unwrap(), &0);
    assert_eq!(out[4].as_ref().unwrap(), &0);
    assert_eq!(out[5].as_ref().unwrap(), &0);
    assert_eq!(out[22].as_ref().unwrap(), &17);
    assert_eq!(out[23].as_ref().unwrap(), &0);
    assert!(out[24].is_err());
    assert!(out[25].is_err());
    assert_eq!(out[26].as_ref().unwrap(), &1);
    assert!(out[27].is_err());
    let mut sub_svc: JwtService = create_test_jwt_service();
    let mut sub_val: Validation = Validation::new(Algorithm::HS256);
    sub_val.set_issuer(&[iss]);
    sub_val.sub = Some("u_sub_match".to_string());
    sub_svc.set_validation(sub_val);
    let t_sub_ok: String = sign_raw_hs256_payload(
        &format!(
            "{{\"sub\":\"u_sub_match\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now},\"a\":1}}"
        ),
        secret,
    );
    let t_sub_bad: String = sign_raw_hs256_payload(
        &format!(
            "{{\"sub\":\"u_sub_other\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now},\"a\":1}}"
        ),
        secret,
    );
    let sub_pair: [String; 2] = [t_sub_ok, t_sub_bad];
    sub_svc.validate_tokens_extra_borrowed_batch_into(
        &sub_pair,
        &mut out,
        |c: &ExtraClaimsRef<'_>| c.len(),
    );
    assert_eq!(out[0].as_ref().unwrap(), &1);
    assert!(out[1].is_err());
    let t_expired_first: String = sign_raw_hs256_payload(
        &format!("{{\"sub\":\"u_exp\",\"iss\":\"{iss}\",\"exp\":1,\"iat\":1,\"a\":1}}"),
        secret,
    );
    let exp_pair: [String; 2] = [t_expired_first.clone(), t_expired_first];
    svc.validate_tokens_extra_borrowed_batch_into(&exp_pair, &mut out, |c: &ExtraClaimsRef<'_>| {
        c.len()
    });
    assert!(out[0].is_err());
    assert!(out[1].is_err());
    for first_payload in [
        format!("{{\"iss\":\"{iss}\",\"sub\":\"u\",\"exp\":{exp},\"iat\":{now}}}"),
        format!("{{\"sub\":\"u\",\"exp\":{exp},\"iss\":\"{iss}\",\"iat\":{now}}}"),
        format!("{{\"sub\":\"u\",\"iss\":\"{iss}\",\"iat\":{now},\"exp\":{exp}}}"),
        format!("{{\"sub\":\"u\",\"iss\":\"{iss}\",\"exp\":{exp},\"k\":1,\"iat\":{now}}}"),
    ] {
        let tok0: String = sign_raw_hs256_payload(&first_payload, secret);
        let pair: [String; 2] = [tok0.clone(), tok0];
        svc.validate_tokens_extra_borrowed_batch_into(&pair, &mut out, |c: &ExtraClaimsRef<'_>| {
            c.len()
        });
        assert!(out[0].is_ok());
    }
    let long_iss: String = "i".repeat(80);
    let mut cfg_long_iss: JwtConfig = JwtConfig::default();
    let _: &mut JwtConfig = cfg_long_iss.set_secret(svc.get_config().get_secret().clone());
    let _: &mut JwtConfig = cfg_long_iss.set_issuer(long_iss.clone());
    let _: &mut JwtConfig = cfg_long_iss.set_expiration_seconds(3600);
    let svc_long_iss: JwtService = JwtService::from(cfg_long_iss);
    let t_long_mid: String = sign_raw_hs256_payload(
        &format!("{{\"sub\":\"u\",\"iss\":\"{long_iss}\",\"exp\":{exp},\"iat\":{now}}}"),
        secret,
    );
    let pair_long: [String; 2] = [t_long_mid.clone(), t_long_mid];
    svc_long_iss.validate_tokens_extra_borrowed_batch_into(
        &pair_long,
        &mut out,
        |c: &ExtraClaimsRef<'_>| c.len(),
    );
    assert!(out[0].is_ok());
    assert!(out[1].is_ok());
}

#[test]
fn test_round48_w01_escape_reuse_and_scan_u64_coverage() {
    let mut cfg: JwtConfig = JwtConfig::default();
    let _: &mut JwtConfig = cfg.set_secret("round48_w01_secret_key_012345678".to_string());
    let _: &mut JwtConfig = cfg.set_issuer("issuer_w0_l13".to_string());
    let _: &mut JwtConfig = cfg.set_expiration_seconds(3600);
    let svc: JwtService = JwtService::from(cfg);
    let subs_shared_esc: [&str; 8] = [
        "shared_prefix_16_1",
        "shared_prefix_16_2",
        "shared_prefix_16_3",
        "shared_prefix_16_4",
        "shared_prefix_16_5",
        "shared_prefix_16_6",
        "shared_prefix_16_\"",
        "shared_prefix_16_8",
    ];
    let mut tok_out: Vec<JwtToken> = Vec::new();
    svc.generate_tokens_batch_into(&subs_shared_esc, &mut tok_out)
        .unwrap();
    assert_eq!(tok_out.len(), 8);
    for (idx, tok) in tok_out.iter().enumerate() {
        assert_eq!(
            svc.validate_token(tok.get_token()).unwrap().get_sub(),
            subs_shared_esc[idx]
        );
    }
    let _: &mut JwtToken = tok_out[0].set_token_type("BearXX".to_string());
    let _: &mut JwtToken = tok_out[1].set_token_type("Tok".to_string());
    let subs_ok: [&str; 4] = [
        "shared_prefix_16_a",
        "shared_prefix_16_b",
        "shared_prefix_16_c",
        "shared_prefix_16_d",
    ];
    svc.generate_tokens_batch_into(&subs_ok, &mut tok_out)
        .unwrap();
    assert_eq!(tok_out[0].get_token_type(), "Bearer");
    assert_eq!(tok_out[1].get_token_type(), "Bearer");
    let mut flat_buf: Vec<u8> = Vec::new();
    let mut flat_ranges: Vec<Range<usize>> = Vec::new();
    svc.generate_token_strings_batch_into(&subs_shared_esc, &mut flat_buf, &mut flat_ranges)
        .unwrap();
    assert_eq!(flat_ranges.len(), 8);
    for (idx, r) in flat_ranges.iter().enumerate() {
        let tok_s: &str = from_utf8(&flat_buf[r.clone()]).unwrap();
        assert_eq!(
            svc.validate_token(tok_s).unwrap().get_sub(),
            subs_shared_esc[idx]
        );
    }
    let svc_ex: JwtService = create_test_jwt_service();
    let secret: &[u8] = svc_ex.get_config().get_secret().as_bytes();
    let iss: &str = svc_ex.get_config().get_issuer().as_str();
    let now: usize = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as usize;
    let exp: usize = now + 3600;
    let t_seed: String = sign_raw_hs256_payload(
        &format!("{{\"sub\":\"u_r48_0\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now},\"n\":9}}"),
        secret,
    );
    let t_zero_ok: String = sign_raw_hs256_payload(
        &format!("{{\"sub\":\"u_r48_1\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now},\"n\":0}}"),
        secret,
    );
    let t_zero_bad: String = sign_raw_hs256_payload(
        &format!("{{\"sub\":\"u_r48_2\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now},\"n\":01}}"),
        secret,
    );
    let t_zero_ok2: String = t_zero_ok.clone();
    let batch: [String; 4] = [t_seed, t_zero_ok, t_zero_bad, t_zero_ok2];
    let mut res: Vec<Result<usize, JwtValidationError>> = Vec::new();
    svc_ex.validate_tokens_extra_borrowed_batch_into(&batch, &mut res, |c: &ExtraClaimsRef<'_>| {
        c.len()
    });
    assert_eq!(res[0].as_ref().unwrap(), &1);
    assert_eq!(res[1].as_ref().unwrap(), &1);
    assert!(res[2].is_err());
    assert_eq!(res[3].as_ref().unwrap(), &1);
}

#[test]
fn test_round53_schema_literals_w012_cache_and_flat_tail_coverage() {
    let mut cfg: JwtConfig = JwtConfig::default();
    let _: &mut JwtConfig = cfg.set_secret("round53_secret_key_0123456789abc".to_string());
    let _: &mut JwtConfig = cfg.set_issuer("issuer_w0_l13".to_string());
    let _: &mut JwtConfig = cfg.set_expiration_seconds(3600);
    let svc: JwtService = JwtService::from(cfg);
    let subs5: [&str; 5] = [
        "shared_prefix_16_1",
        "shared_prefix_16_2",
        "shared_prefix_16_3",
        "shared_prefix_16_4",
        "shared_prefix_16_5",
    ];
    let mut flat_buf: Vec<u8> = Vec::new();
    let mut flat_ranges: Vec<Range<usize>> = Vec::new();
    svc.generate_token_strings_batch_into(&subs5, &mut flat_buf, &mut flat_ranges)
        .unwrap();
    assert_eq!(flat_ranges.len(), 5);
    let long_subs4: [String; 4] = [
        format!("{}_0", "a".repeat(90)),
        format!("{}_1", "b".repeat(90)),
        format!("{}_2", "c".repeat(90)),
        format!("{}_3", "d".repeat(90)),
    ];
    svc.generate_token_strings_batch_into(&long_subs4, &mut flat_buf, &mut flat_ranges)
        .unwrap();
    assert_eq!(flat_ranges.len(), 4);
    for (idx, r) in flat_ranges.iter().enumerate() {
        let tok_s: &str = from_utf8(&flat_buf[r.clone()]).unwrap();
        assert_eq!(
            svc.validate_token(tok_s).unwrap().get_sub(),
            &long_subs4[idx]
        );
    }
    let secret: &[u8] = svc.get_config().get_secret().as_bytes();
    let iss: &str = svc.get_config().get_issuer().as_str();
    let now: usize = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as usize;
    let exp: usize = now + 3600;
    let p24: &str = "shared_24_byte_prefix_01";
    let mut w012_batch: Vec<String> = Vec::new();
    for i in 0..8usize {
        w012_batch.push(sign_raw_hs256_payload(
            &format!(
                "{{\"sub\":\"{p24}_AAAAAAAAAAAAAAAAAAAAAAAAAAAA_{i}\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now},\"ok\":true}}"
            ),
            secret,
        ));
    }
    for i in 0..4usize {
        w012_batch.push(sign_raw_hs256_payload(
            &format!(
                "{{\"sub\":\"{p24}_AAAAAAAAAAAAAAAAAAAAAAAA_ZZZZ_{i}\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now},\"ok\":true}}"
            ),
            secret,
        ));
    }
    for i in 0..4usize {
        w012_batch.push(sign_raw_hs256_payload(
            &format!(
                "{{\"sub\":\"{p24}_BBBBBBBBBBBBBBBBBBBBBBBBBBBB_{i}\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now},\"ok\":true}}"
            ),
            secret,
        ));
    }
    for i in 0..4usize {
        w012_batch.push(sign_raw_hs256_payload(
            &format!(
                "{{\"sub\":\"{p24}_CCCCCCCCCCCCCCCCCCCC_{i}_tail_extra_0123456789\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now},\"ok\":false}}"
            ),
            secret,
        ));
    }
    for i in 0..4usize {
        w012_batch.push(sign_raw_hs256_payload(
            &format!(
                "{{\"sub\":\"{p24}_DDDDDDDDDDDDDDDDDDDD_{i}_tail_extra_0123456789\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now},\"ok\":null}}"
            ),
            secret,
        ));
    }
    let mut w_res: Vec<Result<usize, JwtValidationError>> = Vec::new();
    svc.validate_tokens_extra_borrowed_batch_into(
        &w012_batch,
        &mut w_res,
        |c: &ExtraClaimsRef<'_>| c.len(),
    );
    assert!(
        w_res
            .iter()
            .all(|r: &Result<usize, JwtValidationError>| r.as_ref().ok() == Some(&1))
    );
    let bad_vals: [&str; 11] = [
        "t",
        "trux",
        "f",
        "falx",
        "falx,\"b\":1",
        "falsx",
        "n",
        "nulx",
        "nulx,\"b\":1",
        "null",
        "true",
    ];
    let mut bad_batch: Vec<String> = Vec::with_capacity(12);
    bad_batch.push(sign_raw_hs256_payload(
        &format!(
            "{{\"sub\":\"u_r53_seed\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now},\"a\":true}}"
        ),
        secret,
    ));
    for (idx, bv) in bad_vals.iter().enumerate() {
        bad_batch.push(sign_raw_hs256_payload(
            &format!(
                "{{\"sub\":\"u_r53_{idx}\",\"iss\":\"{iss}\",\"exp\":{exp},\"iat\":{now},\"a\":{bv}}}"
            ),
            secret,
        ));
    }
    let mut bad_res: Vec<Result<usize, JwtValidationError>> = Vec::new();
    svc.validate_tokens_extra_borrowed_batch_into(
        &bad_batch,
        &mut bad_res,
        |c: &ExtraClaimsRef<'_>| c.len(),
    );
    assert_eq!(bad_res[0].as_ref().unwrap(), &1);
    for r in &bad_res[1..10] {
        assert!(r.is_err());
    }
    assert_eq!(bad_res[10].as_ref().unwrap(), &1);
    assert_eq!(bad_res[11].as_ref().unwrap(), &1);
    let valid_long: String = w012_batch[0].clone();
    let dot1: usize = valid_long.find('.').unwrap();
    let mut corrupt_b64: Vec<u8> = valid_long.as_bytes().to_vec();
    corrupt_b64[dot1 + 10] = b'!';
    let corrupt_tok: String = String::from_utf8(corrupt_b64).unwrap();
    let dot2: usize = corrupt_tok.rfind('.').unwrap();
    let header_payload: &str = &corrupt_tok[..dot2];
    let re_signed: String = {
        let sig_b64: String = sign(
            header_payload.as_bytes(),
            svc.get_encoding_key(),
            Algorithm::HS256,
        )
        .unwrap();
        format!("{header_payload}.{sig_b64}")
    };
    assert!(svc.validate_token(&re_signed).is_err());
    assert!(
        svc.validate_token_extra_borrowed(&re_signed, |c: &ExtraClaimsRef<'_>| c.len())
            .is_err()
    );
}

#[test]
fn test_round64_verify_cache_and_neon_tail_coverage() {
    let secret: &[u8] = b"test_secret_key";
    let svc: JwtService = create_test_jwt_service();
    let now: usize = now_secs();
    let exp: usize = now + 3600;
    let tail_cases: [String; 10] = [
        format!(r#"{{"iss":"test_issuer","exp":{exp},"iat":{now},"nbf":{now},"sub":"a\b"}}"#),
        format!(
            "{{\"iss\":\"test_issuer\",\"exp\":{exp},\"iat\":{now},\"nbf\":{now},\"sub\":\"a\x01b\"}}"
        ),
        format!(r#"{{"iss":"test_issuer","exp":{exp},"iat":{now},"nbf":{now},"sub":"aé"}}"#),
        format!(r#"{{"iss":"test_issuer","exp":{exp},"iat":{now},"nbf":{now},"sub":"éa\b"}}"#),
        format!(
            "{{\"iss\":\"test_issuer\",\"exp\":{exp},\"iat\":{now},\"nbf\":{now},\"sub\":\"éa\x01b\"}}"
        ),
        format!(r#"{{"iss":"test_issuer","exp":{exp},"iat":{now},"nbf":{now},"sub":"unterminated"#),
        format!(
            r#"{{"iss":"test_issuer","exp":{exp},"iat":{now},"nbf":{now},"sub":"0123456789abcdef"#
        ),
        format!(r#"{{"iss":"test_issuer","exp":1234567x90,"iat":{now},"nbf":{now},"sub":"u"}}"#),
        format!(r#"{{"iss":"test_issuer","exp":12345678x0,"iat":{now},"nbf":{now},"sub":"u"}}"#),
        format!(r#"{{"iss":"test_issuer","exp":123456789x,"iat":{now},"nbf":{now},"sub":"u"}}"#),
    ];
    for payload in &tail_cases {
        let tok: String = sign_raw_hs256_payload(payload, secret);
        let _: Result<JwtExtraJwtClaims, JwtValidationError> = svc.validate_token(&tok);
    }
    let mut no_iss_svc: JwtService = create_test_jwt_service();
    let mut no_iss_val: Validation = Validation::new(Algorithm::HS256);
    no_iss_val.iss = None;
    no_iss_svc.set_validation(no_iss_val);
    let mut multi_iss_batch: Vec<String> = Vec::with_capacity(8);
    for idx in 0..4usize {
        multi_iss_batch.push(sign_raw_hs256_payload(
            &format!(
                r#"{{"iss":"alpha_issuer_001","exp":{exp},"iat":{now},"nbf":{now},"sub":"u{idx}"}}"#
            ),
            secret,
        ));
    }
    for idx in 0..4usize {
        multi_iss_batch.push(sign_raw_hs256_payload(
            &format!(
                r#"{{"iss":"beta__issuer_002","exp":{exp},"iat":{now},"nbf":{now},"sub":"v{idx}"}}"#
            ),
            secret,
        ));
    }
    let res_batch: Vec<Result<JwtExtraJwtClaims, JwtValidationError>> =
        no_iss_svc.validate_tokens_batch(&multi_iss_batch);
    assert!(res_batch.iter().all(Result::is_ok));
    let mut borrowed_out: Vec<Result<usize, JwtValidationError>> = Vec::new();
    no_iss_svc.validate_tokens_extra_borrowed_batch_into(
        &multi_iss_batch,
        &mut borrowed_out,
        |c: &ExtraClaimsRef<'_>| c.get_sub().len(),
    );
    assert!(borrowed_out.iter().all(Result::is_ok));
    let short_a: String = sign_raw_hs256_payload(
        &format!(r#"{{"iss":"a","exp":{exp},"iat":{now},"nbf":{now},"sub":"u1"}}"#),
        secret,
    );
    let short_b: String = sign_raw_hs256_payload(
        &format!(r#"{{"iss":"a","exp":{exp},"iat":{now},"nbf":{now},"sub":"u2"}}"#),
        secret,
    );
    let long_a: String = sign_raw_hs256_payload(
        &format!(
            r#"{{"iss":"a","exp":{exp},"iat":{now},"nbf":{now},"sub":"{}"}}"#,
            "p".repeat(80)
        ),
        secret,
    );
    let long_b: String = sign_raw_hs256_payload(
        &format!(
            r#"{{"iss":"a","exp":{exp},"iat":{now},"nbf":{now},"sub":"{}"}}"#,
            "p".repeat(82)
        ),
        secret,
    );
    let long_c: String = sign_raw_hs256_payload(
        &format!(
            r#"{{"iss":"a","exp":{exp},"iat":{now},"nbf":{now},"sub":"{}"}}"#,
            "q".repeat(80)
        ),
        secret,
    );
    for tok in [&short_a, &short_b, &long_a, &long_b, &long_c] {
        assert!(no_iss_svc.validate_token(tok).is_ok());
    }
}

#[test]
fn test_round71_iss_first_schema_and_b64_prefix_coverage() {
    let secret: &[u8] = b"test_secret_key";
    let mut svc: JwtService = create_test_jwt_service();
    let mut val: Validation = Validation::new(Algorithm::HS256);
    val.iss = None;
    svc.set_validation(val);
    let now: usize = now_secs();
    let exp: usize = now + 3600;
    let long_iss_a: &str = "issuer-long-prefix-for-128-byte-b64-cache-000001";
    let long_iss_b: &str = "issuer-long-prefix-for-128-byte-b64-OTHER-000002";
    let mut batch_128: Vec<String> = Vec::with_capacity(12);
    for idx in 0..4usize {
        batch_128.push(sign_raw_hs256_payload(
            &format!(
                r#"{{"iss":"{long_iss_a}","exp":{exp},"iat":{now},"sub":"user_{idx:02}","role":"admin","tier":1}}"#
            ),
            secret,
        ));
    }
    for idx in 0..4usize {
        batch_128.push(sign_raw_hs256_payload(
            &format!(
                r#"{{"iss":"{long_iss_b}","exp":{exp},"iat":{now},"sub":"user_{idx:02}","role":"admin","tier":1}}"#
            ),
            secret,
        ));
    }
    batch_128.push(sign_raw_hs256_payload(
        &format!(r#"{{"iss":"a","exp":{exp},"iat":{now},"sub":"s"}}"#),
        secret,
    ));
    batch_128.push(sign_raw_hs256_payload(
        &format!(
            r#"{{"iss":"{long_iss_a}","exp":{exp},"iat":{now},"sub":"user_99","role":"admin","tier":1}}"#
        ),
        secret,
    ));
    let mut out_128: Vec<Result<String, JwtValidationError>> = Vec::new();
    svc.validate_tokens_extra_borrowed_batch_into(
        &batch_128,
        &mut out_128,
        |c: &ExtraClaimsRef<'_>| c.get_sub().to_owned(),
    );
    assert_eq!(out_128.len(), batch_128.len());
    assert!(out_128.iter().all(Result::is_ok));
    let mid_iss: &str = "issuer-mid-len-prefix-012345678901234";
    let mid_iss_diff: &str = "issuer-mid-len-prefix-012345678901234-diff-tail";
    let batch_schema_mid: Vec<String> = vec![
        sign_raw_hs256_payload(
            &format!(
                r#"{{"iss":"{mid_iss}","exp":{exp},"iat":{now},"sub":"sub_alpha_000001","k":"v"}}"#
            ),
            secret,
        ),
        sign_raw_hs256_payload(
            &format!(r#"{{"iss":"x","exp":{exp},"iat":{now},"sub":"y"}}"#),
            secret,
        ),
        sign_raw_hs256_payload(
            &format!(
                r#"{{"iss":"{mid_iss_diff}","exp":{exp},"iat":{now},"sub":"sub_beta","k":"v"}}"#
            ),
            secret,
        ),
        sign_raw_hs256_payload(
            &format!(
                r#"{{"iss":"{mid_iss}","exp":{exp},"iat":{now},"sub":"sub_gamma_000002","k":"v"}}"#
            ),
            secret,
        ),
        sign_raw_hs256_payload(
            &format!(
                r#"{{"iss":"completely-different-issuer","exp":{exp},"iat":{now},"sub":"sub_delta","k":"v"}}"#
            ),
            secret,
        ),
    ];
    svc.validate_tokens_extra_borrowed_batch_into(
        &batch_schema_mid,
        &mut out_128,
        |c: &ExtraClaimsRef<'_>| c.get_sub().to_owned(),
    );
    assert!(out_128.iter().all(Result::is_ok));
    let batch_short_iss: Vec<String> = vec![
        sign_raw_hs256_payload(
            &format!(r#"{{"iss":"s","exp":{exp},"iat":{now},"sub":"short_u0","k":"v"}}"#),
            secret,
        ),
        sign_raw_hs256_payload(
            &format!(r#"{{"iss":"s","exp":{exp},"iat":{now},"sub":"short_u1","k":"v"}}"#),
            secret,
        ),
        sign_raw_hs256_payload(
            &format!(r#"{{"iss":"other","exp":{exp},"iat":{now},"sub":"short_u2","k":"v"}}"#),
            secret,
        ),
    ];
    svc.validate_tokens_extra_borrowed_batch_into(
        &batch_short_iss,
        &mut out_128,
        |c: &ExtraClaimsRef<'_>| c.get_sub().to_owned(),
    );
    assert!(out_128.iter().all(Result::is_ok));
    let huge_iss: String = "a".repeat(88);
    let learn_early_payloads: [String; 5] = [
        format!(r#"{{"iss":"a","sub":"u1","exp":{exp},"iat":{now}}}"#),
        format!(r#"{{"iss":"a","exp":{exp},"sub":"u1","iat":{now}}}"#),
        format!(r#"{{"iss":"a","exp":{exp},"iat":{now},"role":"x","sub":"u1"}}"#),
        format!(r#"{{"iss":"{huge_iss}","exp":{exp},"iat":{now},"sub":"u1"}}"#),
        format!(r#"{{"exp":{exp},"iat":{now},"iss":"a","sub":"u1"}}"#),
    ];
    for payload in &learn_early_payloads {
        let tok: String = sign_raw_hs256_payload(payload, secret);
        svc.validate_tokens_extra_borrowed_batch_into(
            &[tok.as_str(), tok.as_str()],
            &mut out_128,
            |c: &ExtraClaimsRef<'_>| c.get_sub().to_owned(),
        );
        assert!(out_128.iter().all(Result::is_ok));
    }
    let parser_fallback_payloads: [String; 9] = [
        format!(r#"{{"iss":"a\"b","exp":{exp},"iat":{now},"sub":"u1"}}"#),
        r#"{"iss":"unterminated}"#.to_string(),
        format!(r#"{{"iss":"a","exp":"bad","iat":{now},"sub":"u1"}}"#),
        format!(r#"{{"iss":"a","exp":{exp},"sub":"u1","iat":{now}}}"#),
        format!(r#"{{"iss":"a","exp":{exp},"iat":"bad","sub":"u1"}}"#),
        format!(r#"{{"iss":"a","exp":{exp},"iat":{now},"role":"x","sub":"u1"}}"#),
        format!(r#"{{"iss":"a","exp":{exp},"iat":{now},"sub":"a\"b"}}"#),
        format!(r#"{{"iss":"a","exp":{exp},"iat":{now},"sub":"unterminated}}"#),
        format!(r#"{{"iss":"a","exp":{exp},"iat":{now},"sub":"u1"}}}}"#),
    ];
    for payload in &parser_fallback_payloads {
        let tok: String = sign_raw_hs256_payload(payload, secret);
        let _: Result<ExtraJwtClaims, JwtValidationError> =
            svc.validate_token_with_extra_claims(&tok);
        let _: Result<String, JwtValidationError> = svc
            .validate_token_extra_borrowed(&tok, |c: &ExtraClaimsRef<'_>| c.get_sub().to_owned());
    }
    let parser_edge_payloads: [String; 6] = [
        format!(r#"{{"iss":"test_issuer","exp":{exp},"iat":{now},"sub":"u1"}}"#),
        format!(r#"{{"iss":"test_issuer","exp":{exp},"iat":{now},"sub":"u1" }}"#),
        format!(r#"{{"iss":"test_issuer","exp":{exp},"iat":{now},"sub":"u1","k":"v"}}"#),
        format!(r#"{{"sub":"u1","iss":"test_issuer","exp":{exp},"iat":{now}}}"#),
        format!(r#"{{"sub":"u1","iss":"test_issuer","exp":{exp},"iat":{now} }}"#),
        format!(r#"{{"sub":"u1","iss":"test_issuer","exp":{exp},"iat":{now},"k":"v"}}"#),
    ];
    for payload in &parser_edge_payloads {
        let tok: String = sign_raw_hs256_payload(payload, secret);
        let owned_res: ExtraJwtClaims = svc.validate_token_with_extra_claims(&tok).unwrap();
        assert_eq!(owned_res.get_sub(), "u1");
        let borrowed_sub: String = svc
            .validate_token_extra_borrowed(&tok, |c: &ExtraClaimsRef<'_>| c.get_sub().to_owned())
            .unwrap();
        assert_eq!(borrowed_sub, "u1");
    }
    let mut strict_svc: JwtService = create_test_jwt_service();
    let mut strict_val: Validation = Validation::new(Algorithm::HS256);
    strict_val.set_issuer(&["test_issuer"]);
    strict_svc.set_validation(strict_val);
    let strict_tok: String = sign_raw_hs256_payload(
        &format!(r#"{{"iss":"test_issuer","exp":{exp},"iat":{now},"sub":"u1","k":"v"}}"#),
        secret,
    );
    assert!(
        strict_svc
            .validate_token_with_extra_claims(&strict_tok)
            .is_ok()
    );
    let wrong_iss_tok: String = sign_raw_hs256_payload(
        &format!(r#"{{"iss":"wrong_issuer","exp":{exp},"iat":{now},"sub":"u1","k":"v"}}"#),
        secret,
    );
    assert!(
        strict_svc
            .validate_token_with_extra_claims(&wrong_iss_tok)
            .is_err()
    );
}

#[test]
fn test_round76_shared_101_b64_prefix_quad_coverage() {
    let svc: JwtService = create_test_jwt_service();
    let secret: &[u8] = b"test_secret_key";
    let now: usize = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as usize;
    let exp: usize = now + 3_600;
    let short_prefix: &str = "shared_prefix_0123456789_0123456789_";
    let mut diff_at_97: Vec<String> = Vec::with_capacity(4);
    for idx in 0..4_usize {
        let payload: String = format!(
            r#"{{"sub":"{short_prefix}{idx}_tail","iss":"test_issuer","exp":{exp},"iat":{now},"role":"ops"}}"#
        );
        diff_at_97.push(sign_raw_hs256_payload(&payload, secret));
    }
    let long_prefix: &str = "shared_prefix_0123456789_0123456789_012345";
    let mut shared_101_diff_103: Vec<String> = Vec::with_capacity(4);
    for idx in 0..4_usize {
        let payload: String = format!(
            r#"{{"sub":"{long_prefix}{idx}_tail","iss":"test_issuer","exp":{exp},"iat":{now},"role":"ops"}}"#
        );
        shared_101_diff_103.push(sign_raw_hs256_payload(&payload, secret));
    }
    let mut out: Vec<Result<String, JwtValidationError>> = Vec::new();
    svc.validate_tokens_extra_borrowed_batch_into(
        &diff_at_97,
        &mut out,
        |c: &ExtraClaimsRef<'_>| c.get_sub().to_owned(),
    );
    assert_eq!(out.len(), 4);
    assert!(out.iter().all(Result::is_ok));
    svc.validate_tokens_extra_borrowed_batch_into(
        &shared_101_diff_103,
        &mut out,
        |c: &ExtraClaimsRef<'_>| c.get_sub().to_owned(),
    );
    assert_eq!(out.len(), 4);
    assert!(out.iter().all(Result::is_ok));
}

#[test]
fn test_round78_encode_extra_claims_all_value_kinds_coverage() {
    let cfg: JwtConfig = JwtConfig::with_settings(
        "secret_key_for_round78".to_string(),
        3_600,
        "iss\"escaped\\test".to_string(),
    );
    let svc: JwtService = JwtService::from(cfg);
    let mut extra: HashMap<String, Value> = HashMap::new();
    let _: Option<Value> = extra.insert("nil".to_string(), Value::Null);
    let _: Option<Value> = extra.insert("flag_t".to_string(), json!(true));
    let _: Option<Value> = extra.insert("flag_f".to_string(), json!(false));
    let _: Option<Value> = extra.insert("u_small".to_string(), json!(7u64));
    let _: Option<Value> = extra.insert("u_tens".to_string(), json!(42u64));
    let _: Option<Value> = extra.insert("u_big".to_string(), json!(12_345u64));
    let _: Option<Value> = extra.insert("neg".to_string(), json!(-99i64));
    let _: Option<Value> = extra.insert("flt".to_string(), json!(3.5f64));
    let _: Option<Value> = extra.insert("plain".to_string(), json!("ok"));
    let _: Option<Value> = extra.insert("esc\"key".to_string(), json!("val\"quote\\slash"));
    let _: Option<Value> = extra.insert("arr".to_string(), json!([1, "two"]));
    let _: Option<Value> = extra.insert("obj".to_string(), json!({"nested": true}));
    let tok: JwtToken = svc
        .generate_token_with_extra_claims("sub\"escaped\\user", extra)
        .unwrap();
    let decoded: ExtraJwtClaims = svc
        .validate_token_with_extra_claims(tok.get_token())
        .unwrap();
    assert_eq!(decoded.get_sub(), "sub\"escaped\\user");
    assert_eq!(decoded.get_iss(), "iss\"escaped\\test");
    assert_eq!(decoded.get_extra().get("nil"), Some(&Value::Null));
    assert_eq!(decoded.get_extra().get("flag_t"), Some(&json!(true)));
    assert_eq!(decoded.get_extra().get("flag_f"), Some(&json!(false)));
    assert_eq!(decoded.get_extra().get("u_small"), Some(&json!(7u64)));
    assert_eq!(decoded.get_extra().get("u_tens"), Some(&json!(42u64)));
    assert_eq!(decoded.get_extra().get("u_big"), Some(&json!(12_345u64)));
    assert_eq!(decoded.get_extra().get("neg"), Some(&json!(-99i64)));
    assert_eq!(decoded.get_extra().get("flt"), Some(&json!(3.5f64)));
    assert_eq!(decoded.get_extra().get("plain"), Some(&json!("ok")));
    assert_eq!(
        decoded.get_extra().get("esc\"key"),
        Some(&json!("val\"quote\\slash"))
    );
    assert_eq!(decoded.get_extra().get("arr"), Some(&json!([1, "two"])));
    assert_eq!(
        decoded.get_extra().get("obj"),
        Some(&json!({"nested": true}))
    );
}

#[test]
fn test_round83_extra_claims_prefix_cache_and_fallback_coverage() {
    let mut extra: HashMap<String, Value> = HashMap::new();
    let _: Option<Value> = extra.insert("role".to_string(), json!("admin"));
    let svc_a: JwtService = JwtService::from(JwtConfig::new(
        "r83_secret_key".to_string(),
        3600,
        "iss_alpha".to_string(),
    ));
    let _: JwtToken = svc_a.generate_token("std_user").unwrap();
    let tok1: JwtToken = svc_a
        .generate_token_with_extra_claims("u1", extra.clone())
        .unwrap();
    let tok2: JwtToken = svc_a
        .generate_token_with_extra_claims("u2", extra.clone())
        .unwrap();
    assert_eq!(
        svc_a
            .validate_token_with_extra_claims(tok1.get_token())
            .unwrap()
            .get_sub(),
        "u1"
    );
    assert_eq!(
        svc_a
            .validate_token_with_extra_claims(tok2.get_token())
            .unwrap()
            .get_sub(),
        "u2"
    );
    let svc_b: JwtService = JwtService::from(JwtConfig::new(
        "r83_secret_key".to_string(),
        3600,
        "iss_bravo".to_string(),
    ));
    let tok_b: JwtToken = svc_b
        .generate_token_with_extra_claims("u3", extra.clone())
        .unwrap();
    assert_eq!(
        svc_b
            .validate_token_with_extra_claims(tok_b.get_token())
            .unwrap()
            .get_iss(),
        "iss_bravo"
    );
    let svc_long_len: JwtService = JwtService::from(JwtConfig::new(
        "r83_secret_key".to_string(),
        3600,
        "iss_different_len".to_string(),
    ));
    let tok_l1: JwtToken = svc_long_len
        .generate_token_with_extra_claims("u4", extra.clone())
        .unwrap();
    assert_eq!(
        svc_long_len
            .validate_token_with_extra_claims(tok_l1.get_token())
            .unwrap()
            .get_iss(),
        "iss_different_len"
    );
    let svc_exp2: JwtService = JwtService::from(JwtConfig::new(
        "r83_secret_key".to_string(),
        7200,
        "iss_different_len".to_string(),
    ));
    let tok_e2: JwtToken = svc_exp2
        .generate_token_with_extra_claims("u5", extra.clone())
        .unwrap();
    assert_eq!(
        svc_exp2
            .validate_token_with_extra_claims(tok_e2.get_token())
            .unwrap()
            .get_sub(),
        "u5"
    );
    let mut big_extra: HashMap<String, Value> = HashMap::new();
    let _: Option<Value> = big_extra.insert("blob".to_string(), json!("x".repeat(5000)));
    let tok_big: JwtToken = svc_a
        .generate_token_with_extra_claims("u_big", big_extra)
        .unwrap();
    assert_eq!(
        svc_a
            .validate_token_with_extra_claims(tok_big.get_token())
            .unwrap()
            .get_sub(),
        "u_big"
    );
    let long_iss: String = "i".repeat(70);
    let svc_huge_iss: JwtService = JwtService::from(JwtConfig::new(
        "r83_secret_key".to_string(),
        3600,
        long_iss.clone(),
    ));
    let tok_huge_iss: JwtToken = svc_huge_iss
        .generate_token_with_extra_claims("u6", extra)
        .unwrap();
    assert_eq!(
        svc_huge_iss
            .validate_token_with_extra_claims(tok_huge_iss.get_token())
            .unwrap()
            .get_iss(),
        &long_iss
    );
}

#[test]
fn test_round86_validate_tokens_batch_into_full_branch_coverage() {
    fn make_custom(enc_key: &EncodingKey, payload_json: &str) -> String {
        let mut hdr_b64: String = String::from("eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9.");
        let encoded_payload: String = encode_test_b64url(payload_json.as_bytes());
        hdr_b64.push_str(&encoded_payload);
        let sig: String = sign(hdr_b64.as_bytes(), enc_key, Algorithm::HS256).unwrap();
        format!("{hdr_b64}.{sig}")
    }
    let secret: &str = "r86_batch_secret_key_0123456789abcdef";
    let enc_key: EncodingKey = EncodingKey::from_secret(secret.as_bytes()).unwrap();
    let dec_key: DecodingKey = DecodingKey::from_secret(secret.as_bytes()).unwrap();
    let iss_a: &str = "iss_28_chars_01234567_A_bcde";
    let iss_b: &str = "iss_28_chars_01234567_B_bcde";
    let mut val_any_iss: Validation = Validation::new(Algorithm::HS256);
    val_any_iss.validate_nbf = true;
    let svc_any: JwtService = JwtService::new(
        JwtConfig::new(secret.to_string(), 3600, iss_a.to_string()),
        enc_key.clone(),
        dec_key.clone(),
        val_any_iss,
    );
    let mut batch: Vec<String> = Vec::new();
    for i in 0..8usize {
        batch.push(make_custom(
            &enc_key,
            &format!(
                "{{\"iss\":\"{iss_a}\",\"exp\":1900000000,\"iat\":1700000000,\"nbf\":1700000000,\"sub\":\"sub_{i:02}\"}}"
            ),
        ));
    }
    for i in 0..4usize {
        batch.push(make_custom(
            &enc_key,
            &format!(
                "{{\"iss\":\"{iss_a}\",\"exp\":1800000000,\"iat\":1700000000,\"nbf\":1700000000,\"sub\":\"sub_{i:02}\"}}"
            ),
        ));
    }
    for i in 0..4usize {
        let exp_v: u64 = if i == 0 { 1900000000 } else { 1800000000 };
        batch.push(make_custom(
            &enc_key,
            &format!(
                "{{\"iss\":\"{iss_a}\",\"exp\":{exp_v},\"iat\":1700000000,\"nbf\":1700000000,\"sub\":\"sub_{i:02}\"}}"
            ),
        ));
    }
    for i in 0..4usize {
        let exp_v: u64 = if i == 0 { 1900000000 } else { 1800000000 };
        batch.push(make_custom(
            &enc_key,
            &format!(
                "{{\"iss\":\"{iss_a}\",\"exp\":{exp_v},\"iat\":1700000000,\"nbf\":1700000000,\"sub\":\"sub_{i:02}\"}}"
            ),
        ));
    }
    for i in 0..4usize {
        let exp_v: u64 = if i == 0 { 1900000000 } else { 1800000000 };
        batch.push(make_custom(
            &enc_key,
            &format!(
                "{{\"iss\":\"{iss_b}\",\"exp\":{exp_v},\"iat\":1700000000,\"nbf\":1700000000,\"sub\":\"sub_{i:02}\"}}"
            ),
        ));
    }
    for i in 0..4usize {
        batch.push(make_custom(
            &enc_key,
            &format!(
                "{{\"iss\":\"{iss_b}\",\"exp\":1900000000,\"iat\":1700000000,\"nbf\":1700000000,\"sub\":\"sub_{i:02}\"}}"
            ),
        ));
    }
    for i in 0..4usize {
        let iss_v: &str = if i == 1 { iss_b } else { iss_a };
        batch.push(make_custom(
            &enc_key,
            &format!(
                "{{\"iss\":\"{iss_v}\",\"exp\":1900000000,\"iat\":1700000000,\"nbf\":1700000000,\"sub\":\"sub_{i:02}\"}}"
            ),
        ));
    }
    for i in 0..4usize {
        let iss_v: &str = if i == 2 { iss_b } else { iss_a };
        batch.push(make_custom(
            &enc_key,
            &format!(
                "{{\"iss\":\"{iss_v}\",\"exp\":1900000000,\"iat\":1700000000,\"nbf\":1700000000,\"sub\":\"sub_{i:02}\"}}"
            ),
        ));
    }
    for i in 0..4usize {
        batch.push(make_custom(
            &enc_key,
            &format!("{{\"iss\":\"{iss_a}\",\"exp\":1900000000,\"sub\":\"{i}\"}}"),
        ));
    }
    batch.push(make_custom(
        &enc_key,
        &format!(
            "{{\"iss\":\"{iss_a}\",\"exp\":1900000000,\"iat\":1700000000,\"nbf\":1700000000,\"sub\":\"esc\\\"sub\"}}"
        ),
    ));
    batch.push(make_custom(
        &enc_key,
        &format!(
            "{{\"iss\":\"{iss_a}\",\"exp\":1900000000,\"iat\":1700000000,\"nbf\":1700000000,\"sub\":\"extra_tail\",\"x\":1}}"
        ),
    ));
    batch.push(make_custom(
        &enc_key,
        "{\"iss\":\"a\",\"exp\":1900000000,\"iat\":1700000000,\"nbf\":1700000000,\"sub\":\"x\"}",
    ));
    let bad_b64_input: &str = "eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9.!!!invalid_b64!!!";
    let bad_b64_sig: String = sign(bad_b64_input.as_bytes(), &enc_key, Algorithm::HS256).unwrap();
    batch.push(format!("{bad_b64_input}.{bad_b64_sig}"));
    let mut out: Vec<Result<JwtExtraJwtClaims, JwtValidationError>> = Vec::new();
    svc_any.validate_tokens_batch_into(&batch, &mut out);
    assert_eq!(out.len(), batch.len());
    assert!(out[0].is_ok());
    assert!(out[out.len() - 2].is_ok());
    assert!(out[out.len() - 1].is_err());
    let non_ascii_tok: String = make_custom(
        &enc_key,
        &format!(
            "{{\"iss\":\"{iss_a}\",\"exp\":1900000000,\"iat\":1700000000,\"nbf\":1700000000,\"sub\":\"\u{00e9}_non_ascii_01\"}}"
        ),
    );
    let non_ascii_batch: [String; 2] = [non_ascii_tok.clone(), non_ascii_tok];
    svc_any.validate_tokens_batch_into(&non_ascii_batch, &mut out);
    assert_eq!(out.len(), 2);
    assert!(out.iter().all(Result::is_ok));
    let huge_iss: String = "i".repeat(130);
    let huge_iss_tok: String = make_custom(
        &enc_key,
        &format!(
            "{{\"iss\":\"{huge_iss}\",\"exp\":1900000000,\"iat\":1700000000,\"nbf\":1700000000,\"sub\":\"u0\"}}"
        ),
    );
    let huge_iss_batch: [String; 2] = [huge_iss_tok.clone(), huge_iss_tok];
    svc_any.validate_tokens_batch_into(&huge_iss_batch, &mut out);
    assert_eq!(out.len(), 2);
    assert!(out.iter().all(Result::is_ok));
    let mut val_sub: Validation = Validation::new(Algorithm::HS256);
    val_sub.sub = Some("expected_sub".to_string());
    let svc_sub: JwtService = JwtService::new(
        JwtConfig::new(secret.to_string(), 3600, iss_a.to_string()),
        enc_key.clone(),
        dec_key,
        val_sub,
    );
    let sub_batch: [String; 3] = [
        make_custom(
            &enc_key,
            &format!(
                "{{\"iss\":\"{iss_a}\",\"exp\":1900000000,\"iat\":1700000000,\"nbf\":1700000000,\"sub\":\"expected_sub\"}}"
            ),
        ),
        make_custom(
            &enc_key,
            &format!(
                "{{\"iss\":\"{iss_a}\",\"exp\":1900000000,\"iat\":1700000000,\"nbf\":1700000000,\"sub\":\"expected_sub\"}}"
            ),
        ),
        make_custom(
            &enc_key,
            &format!(
                "{{\"iss\":\"{iss_a}\",\"exp\":1900000000,\"iat\":1700000000,\"nbf\":1700000000,\"sub\":\"wrong_sub\"}}"
            ),
        ),
    ];
    svc_sub.validate_tokens_batch_into(&sub_batch, &mut out);
    assert_eq!(out.len(), 3);
    assert!(out[0].is_ok());
    assert!(out[1].is_ok());
    assert_eq!(
        out[2].as_ref().unwrap_err(),
        &JwtValidationError::InvalidSubject
    );
    let exp_tok: String = make_custom(
        &enc_key,
        &format!("{{\"iss\":\"{iss_a}\",\"exp\":1,\"iat\":1,\"nbf\":1,\"sub\":\"u0\"}}"),
    );
    let exp_batch: [String; 2] = [exp_tok.clone(), exp_tok];
    svc_any.validate_tokens_batch_into(&exp_batch, &mut out);
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].as_ref().unwrap_err(), &JwtValidationError::Expired);
    assert_eq!(out[1].as_ref().unwrap_err(), &JwtValidationError::Expired);
}

#[test]
fn test_round88_custom_claims_stack_writer_heap_and_error_coverage() {
    #[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
    struct EmptyCustom {}
    #[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
    struct LargeCustom {
        blob: String,
    }
    let svc_esc: JwtService = JwtService::from(JwtConfig::new(
        "round88_secret_key_0123456789",
        3600,
        "iss\"esc\\88",
    ));
    let empty_tok: JwtToken = svc_esc
        .generate_token_with_claims("sub\"esc\\88", EmptyCustom {})
        .unwrap();
    let empty_dec: CustomExtraJwtClaims<EmptyCustom> = svc_esc
        .validate_token_with_claims(empty_tok.get_token())
        .unwrap();
    assert_eq!(empty_dec.get_sub(), "sub\"esc\\88");
    assert_eq!(empty_dec.get_iss(), "iss\"esc\\88");
    let big_claims: LargeCustom = LargeCustom {
        blob: "x".repeat(320),
    };
    let big_tok: JwtToken = svc_esc
        .generate_token_with_claims("big_sub", big_claims.clone())
        .unwrap();
    let big_dec: CustomExtraJwtClaims<LargeCustom> = svc_esc
        .validate_token_with_claims(big_tok.get_token())
        .unwrap();
    assert_eq!(big_dec.get_custom(), &big_claims);
    let mut wrong_iss_val: Validation = Validation::new(Algorithm::HS256);
    wrong_iss_val.set_issuer(&["other_issuer"]);
    let mut svc_wrong_iss: JwtService = svc_esc.clone();
    svc_wrong_iss.set_validation(wrong_iss_val);
    let err_iss: Result<CustomExtraJwtClaims<LargeCustom>, JwtValidationError> =
        svc_wrong_iss.validate_token_with_claims(big_tok.get_token());
    assert_eq!(err_iss.unwrap_err(), JwtValidationError::InvalidIssuer);
    let mut val_allow_aud: Validation = Validation::new(Algorithm::HS256);
    val_allow_aud.validate_aud = true;
    val_allow_aud.set_issuer(&["iss\"esc\\88"]);
    let mut svc_aud_scan: JwtService = svc_esc.clone();
    svc_aud_scan.set_validation(val_allow_aud);
    let big_with_aud: LargeCustom = LargeCustom {
        blob: format!("{}\"aud\"tail", "y".repeat(280)),
    };
    let big_aud_tok: JwtToken = svc_esc
        .generate_token_with_claims("aud_sub", big_with_aud.clone())
        .unwrap();
    let dec_aud: CustomExtraJwtClaims<LargeCustom> = svc_aud_scan
        .validate_token_with_claims(big_aud_tok.get_token())
        .unwrap();
    assert_eq!(dec_aud.get_custom(), &big_with_aud);
    let non_obj_res: Result<JwtToken, String> = svc_esc.generate_token_with_claims("sub", 42_u32);
    assert!(non_obj_res.is_err());
    let bad_b64_payload: &str = "eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9.!!!";
    let bad_sig: String = sign(
        bad_b64_payload.as_bytes(),
        &EncodingKey::from_secret(b"round88_secret_key_0123456789").unwrap(),
        Algorithm::HS256,
    )
    .unwrap();
    let bad_b64_tok: String = format!("{bad_b64_payload}.{bad_sig}");
    assert!(
        svc_esc
            .validate_token_with_claims::<EmptyCustom, _>(&bad_b64_tok)
            .is_err()
    );
    let bad_long_payload: String =
        format!("eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9.{}", "!".repeat(360));
    let bad_long_sig: String = sign(
        bad_long_payload.as_bytes(),
        &EncodingKey::from_secret(b"round88_secret_key_0123456789").unwrap(),
        Algorithm::HS256,
    )
    .unwrap();
    let bad_long_tok: String = format!("{bad_long_payload}.{bad_long_sig}");
    assert!(
        svc_esc
            .validate_token_with_claims::<LargeCustom, _>(&bad_long_tok)
            .is_err()
    );
    let bad_json_tok: String = sign_raw_hs256_payload(
        &format!(
            "{{\"blob\":\"{}\",\"sub\":\"s\",\"iss\":\"iss\\\"esc\\\\88\",\"exp\":1900000000}}",
            "z".repeat(300)
        ),
        b"round88_secret_key_0123456789",
    );
    assert!(
        svc_esc
            .validate_token_with_claims::<LargeCustom, _>(&bad_json_tok)
            .is_err()
    );
}

#[test]
fn test_round92_validate_token_with_keys_cache_and_fallback_edges() {
    let primary_svc: JwtService = JwtService::from(JwtConfig::new(
        "round92-primary-secret-key",
        3600,
        "auth.round92.dev",
    ));
    let fb_secrets: [&str; 5] = [
        "round92-fallback-secret-01",
        "round92-fallback-secret-02",
        "round92-fallback-secret-03",
        "round92-fallback-secret-longer-04",
        "round92-fallback-secret-05",
    ];
    let long_secret: String = "L".repeat(80);
    let mut fb_keys: Vec<DecodingKey> = fb_secrets
        .iter()
        .map(|s: &&str| DecodingKey::from_secret(s.as_bytes()).unwrap())
        .collect();
    fb_keys.push(DecodingKey::from_secret(long_secret.as_bytes()).unwrap());
    let tok_primary: JwtToken = primary_svc.generate_token("u-primary").unwrap();
    assert_eq!(
        primary_svc
            .validate_token_with_keys(tok_primary.get_token(), &fb_keys)
            .unwrap()
            .get_sub(),
        "u-primary"
    );
    for (idx, sec) in fb_secrets.iter().enumerate() {
        let svc_i: JwtService = JwtService::from(JwtConfig::new(*sec, 3600, "auth.round92.dev"));
        let tok_i: JwtToken = svc_i.generate_token(format!("u-fb-{idx}")).unwrap();
        let c1: JwtExtraJwtClaims = primary_svc
            .validate_token_with_keys(tok_i.get_token(), &fb_keys)
            .unwrap();
        let c2: JwtExtraJwtClaims = primary_svc
            .validate_token_with_keys(tok_i.get_token(), &fb_keys)
            .unwrap();
        assert_eq!(c1.get_sub().as_str(), format!("u-fb-{idx}"));
        assert_eq!(c2.get_sub().as_str(), format!("u-fb-{idx}"));
    }
    let long_svc: JwtService = JwtService::from(JwtConfig::new(
        long_secret.as_str(),
        3600,
        "auth.round92.dev",
    ));
    let tok_long: JwtToken = long_svc.generate_token("u-long-key").unwrap();
    assert_eq!(
        primary_svc
            .validate_token_with_keys(tok_long.get_token(), &fb_keys)
            .unwrap()
            .get_sub(),
        "u-long-key"
    );
    let wrong_svc: JwtService = JwtService::from(JwtConfig::new(
        "round92-unknown-secret",
        3600,
        "auth.round92.dev",
    ));
    let tok_wrong: JwtToken = wrong_svc.generate_token("u-wrong").unwrap();
    assert_eq!(
        primary_svc
            .validate_token_with_keys(tok_wrong.get_token(), &fb_keys)
            .unwrap_err(),
        JwtValidationError::InvalidSignature
    );
    let bad_sig_tok: String = format!(
        "eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJ1MSJ9.{}",
        "!".repeat(43)
    );
    assert!(
        primary_svc
            .validate_token_with_keys(&bad_sig_tok, &fb_keys)
            .is_err()
    );
    let extra_dot_tok: String = format!(
        "eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9.a.b.{}",
        "A".repeat(43)
    );
    assert!(
        primary_svc
            .validate_token_with_keys(&extra_dot_tok, &fb_keys)
            .is_err()
    );
    let ec_key: DecodingKey = DecodingKey::from_ec_der(&[1u8; 32]);
    let mixed_keys: [DecodingKey; 2] = [
        ec_key.clone(),
        DecodingKey::from_secret(fb_secrets[0].as_bytes()).unwrap(),
    ];
    let fb0_svc: JwtService =
        JwtService::from(JwtConfig::new(fb_secrets[0], 3600, "auth.round92.dev"));
    let tok_fb0: JwtToken = fb0_svc.generate_token("u-after-ec").unwrap();
    assert_eq!(
        primary_svc
            .validate_token_with_keys(tok_fb0.get_token(), &mixed_keys)
            .unwrap()
            .get_sub(),
        "u-after-ec"
    );
    let ec_slice: [DecodingKey; 1] = [ec_key.clone()];
    assert!(
        primary_svc
            .validate_token_with_keys(tok_wrong.get_token(), &ec_slice)
            .is_err()
    );
    assert!(
        primary_svc
            .validate_token_with_keys(&bad_sig_tok, &ec_slice)
            .is_err()
    );
    assert!(
        primary_svc
            .validate_token_with_keys(&extra_dot_tok, &ec_slice)
            .is_err()
    );
    let non_hmac_svc: JwtService = JwtService::new(
        JwtConfig::new("x", 3600, "auth.round92.dev"),
        EncodingKey::from_secret(b"x").unwrap(),
        ec_key,
        Validation::new(Algorithm::HS256),
    );
    assert!(
        non_hmac_svc
            .validate_token_with_keys(tok_fb0.get_token(), &fb_keys)
            .is_err()
    );
    let mut nbf_val: Validation = Validation::new(Algorithm::HS256);
    nbf_val.validate_nbf = true;
    nbf_val.set_issuer(&["auth.round92.dev"]);
    let nbf_svc: JwtService = JwtService::new(
        JwtConfig::new("round92-primary-secret-key", 3600, "auth.round92.dev"),
        EncodingKey::from_secret(b"round92-primary-secret-key").unwrap(),
        DecodingKey::from_secret(b"round92-primary-secret-key").unwrap(),
        nbf_val,
    );
    assert_eq!(
        nbf_svc
            .validate_token_with_keys(tok_fb0.get_token(), &fb_keys)
            .unwrap()
            .get_sub(),
        "u-after-ec"
    );
    assert!(
        nbf_svc
            .validate_token_with_keys(tok_wrong.get_token(), &fb_keys)
            .is_err()
    );
    let huge_sub: String = "s".repeat(260);
    let tok_huge: JwtToken = fb0_svc.generate_token(&huge_sub).unwrap();
    assert_eq!(
        primary_svc
            .validate_token_with_keys(tok_huge.get_token(), &fb_keys)
            .unwrap()
            .get_sub(),
        huge_sub.as_str()
    );
    let bad_iss_svc: JwtService =
        JwtService::from(JwtConfig::new(fb_secrets[0], 3600, "wrong.issuer.dev"));
    let tok_bad_iss: JwtToken = bad_iss_svc.generate_token("u-bad-iss").unwrap();
    assert_eq!(
        primary_svc
            .validate_token_with_keys(tok_bad_iss.get_token(), &fb_keys)
            .unwrap_err(),
        JwtValidationError::InvalidIssuer
    );
    let bad_payload_b64: String =
        format!("eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9.{}", "!".repeat(20));
    let bad_payload_sig: String = sign(
        bad_payload_b64.as_bytes(),
        &EncodingKey::from_secret(fb_secrets[0].as_bytes()).unwrap(),
        Algorithm::HS256,
    )
    .unwrap();
    let bad_payload_tok: String = format!("{bad_payload_b64}.{bad_payload_sig}");
    assert!(
        primary_svc
            .validate_token_with_keys(&bad_payload_tok, &fb_keys)
            .is_err()
    );
    let non_canon_payload: String = sign_raw_hs256_payload(
        r#"{"iss":"auth.round92.dev","sub":"u-nc","exp":4102444800,"iat":1700000000,"nbf":1700000000}"#,
        fb_secrets[0].as_bytes(),
    );
    assert_eq!(
        primary_svc
            .validate_token_with_keys(&non_canon_payload, &fb_keys)
            .unwrap()
            .get_sub(),
        "u-nc"
    );
    let mut leeway_val: Validation = Validation::new(Algorithm::HS256);
    leeway_val.reject_tokens_expiring_in_less_than = 1;
    leeway_val.set_issuer(&["auth.round92.dev"]);
    let leeway_svc: JwtService = JwtService::new(
        JwtConfig::new("round92-primary-secret-key", 3600, "auth.round92.dev"),
        EncodingKey::from_secret(b"round92-primary-secret-key").unwrap(),
        DecodingKey::from_secret(b"round92-primary-secret-key").unwrap(),
        leeway_val,
    );
    let tok_primary_lw: JwtToken = primary_svc.generate_token("u-lw-primary").unwrap();
    assert_eq!(
        leeway_svc
            .validate_token_with_keys(tok_primary_lw.get_token(), &fb_keys)
            .unwrap()
            .get_sub(),
        "u-lw-primary"
    );
    assert_eq!(
        leeway_svc
            .validate_token_with_keys(tok_fb0.get_token(), &fb_keys)
            .unwrap()
            .get_sub(),
        "u-after-ec"
    );
}

#[test]
fn test_round94_get_from_token_plain_ascii_and_prefix_paths() {
    let svc: JwtService = create_test_jwt_service();
    let now: usize = now_secs();
    let future_exp: usize = now + 3600;
    let empty_tok: JwtToken = svc
        .generate_token_with_extra_claims("u-empty-get", HashMap::new())
        .unwrap();
    assert_eq!(
        svc.get_from_token(empty_tok.get_token(), "role").unwrap(),
        None
    );
    let mut extra: HashMap<String, Value> = HashMap::new();
    let _: Option<Value> = extra.insert("role".to_string(), json!("architect"));
    let _: Option<Value> = extra.insert("uid".to_string(), json!(42u64));
    let _: Option<Value> = extra.insert("ok".to_string(), json!(true));
    let _: Option<Value> = extra.insert("off".to_string(), json!(false));
    let _: Option<Value> = extra.insert("nil".to_string(), json!(null));
    let tok: JwtToken = svc
        .generate_token_with_extra_claims("u-r94", extra)
        .unwrap();
    assert_eq!(
        svc.get_from_token(tok.get_token(), "role").unwrap(),
        Some(json!("architect"))
    );
    assert_eq!(
        svc.get_from_token(tok.get_token(), "uid").unwrap(),
        Some(json!(42u64))
    );
    assert_eq!(
        svc.get_from_token(tok.get_token(), "ok").unwrap(),
        Some(json!(true))
    );
    assert_eq!(
        svc.get_from_token(tok.get_token(), "off").unwrap(),
        Some(json!(false))
    );
    assert_eq!(
        svc.get_from_token(tok.get_token(), "nil").unwrap(),
        Some(json!(null))
    );
    assert_eq!(svc.get_from_token(tok.get_token(), "absent").unwrap(), None);
    let mut non_ascii: HashMap<String, Value> = HashMap::new();
    let _: Option<Value> = non_ascii.insert("city".to_string(), json!("Z\u{00fc}rich"));
    let na_tok: JwtToken = svc
        .generate_token_with_extra_claims("u-na", non_ascii)
        .unwrap();
    assert_eq!(
        svc.get_from_token(na_tok.get_token(), "city").unwrap(),
        Some(json!("Z\u{00fc}rich"))
    );
    let sub_first_empty: String = sign_raw_hs256_payload(
        &format!(r#"{{"sub":"u-sf","iss":"test_issuer","exp":{future_exp},"iat":{now}}}"#),
        b"test_secret_key",
    );
    assert_eq!(svc.get_from_token(&sub_first_empty, "k").unwrap(), None);
    let sub_first_extra: String = sign_raw_hs256_payload(
        &format!(
            r#"{{"sub":"u-sf","iss":"test_issuer","exp":{future_exp},"iat":{now},"role":"ops"}}"#
        ),
        b"test_secret_key",
    );
    assert_eq!(
        svc.get_from_token(&sub_first_extra, "role").unwrap(),
        Some(json!("ops"))
    );
    let reordered: String = sign_raw_hs256_payload(
        &format!(
            r#"{{"exp":{future_exp},"iat":{now},"iss":"test_issuer","sub":"u-re","tag":"v1"}}"#
        ),
        b"test_secret_key",
    );
    assert_eq!(
        svc.get_from_token(&reordered, "tag").unwrap(),
        Some(json!("v1"))
    );
    let bad_sep_iss: String = sign_raw_hs256_payload(
        &format!(r#"{{"iss":"test_issuer","exp":{future_exp},"iat":{now},"sub":"u-x" }}"#),
        b"test_secret_key",
    );
    assert_eq!(svc.get_from_token(&bad_sep_iss, "k").unwrap(), None);
    let bad_sep_sub: String = sign_raw_hs256_payload(
        &format!(r#"{{"sub":"u-x","iss":"test_issuer","exp":{future_exp},"iat":{now} }}"#),
        b"test_secret_key",
    );
    assert_eq!(svc.get_from_token(&bad_sep_sub, "k").unwrap(), None);
    let aud_tok: String = sign_raw_hs256_payload(
        &format!(
            r#"{{"iss":"test_issuer","exp":{future_exp},"iat":{now},"sub":"u-a","aud":"svc"}}"#
        ),
        b"test_secret_key",
    );
    assert!(svc.get_from_token(&aud_tok, "aud").is_err());
    let expired_tok: String = sign_raw_hs256_payload(
        r#"{"iss":"test_issuer","exp":1,"iat":1,"sub":"u-exp","k":"v"}"#,
        b"test_secret_key",
    );
    assert_eq!(
        svc.get_from_token(&expired_tok, "k").unwrap_err(),
        JwtValidationError::Expired
    );
}

#[test]
fn test_round97_batch_reuse_w01_w012_and_custom_claims_prefix_coverage() {
    for iss in [
        "auth.example.com",
        "service-issuer-medium-012345678",
        "identity-platform.prod.internal.example.com",
    ] {
        let svc: JwtService = JwtService::from(JwtConfig::new(
            "round97_batch_secret_key_0123456".to_string(),
            3_600,
            iss.to_string(),
        ));
        let mut out: Vec<JwtToken> = Vec::new();
        let subs9: Vec<String> = (0..9usize).map(|i: usize| format!("u{i:03}")).collect();
        svc.generate_tokens_batch_into(&subs9, &mut out).unwrap();
        assert_eq!(out.len(), 9);
        for (i, tok) in out.iter().enumerate() {
            assert_eq!(
                svc.validate_token(tok.get_token()).unwrap().get_sub(),
                &subs9[i]
            );
        }
        let subs_long9: Vec<String> = (0..9usize)
            .map(|i: usize| format!("long_subject_payload_over_36_bytes_0123456789_{i:02}"))
            .collect();
        svc.generate_tokens_batch_into(&subs_long9, &mut out)
            .unwrap();
        assert_eq!(out.len(), 9);
        for (i, tok) in out.iter().enumerate() {
            assert_eq!(
                svc.validate_token(tok.get_token()).unwrap().get_sub(),
                &subs_long9[i]
            );
        }
        let subs_esc5: [&str; 5] = ["u\"0", "u1", "u2", "u3", "tail_sub"];
        svc.generate_tokens_batch_into(&subs_esc5, &mut out)
            .unwrap();
        assert_eq!(out.len(), 5);
        for (i, tok) in out.iter().enumerate() {
            assert_eq!(
                svc.validate_token(tok.get_token()).unwrap().get_sub(),
                subs_esc5[i]
            );
        }
        let mut fresh_out: Vec<JwtToken> = Vec::new();
        svc.generate_tokens_batch_into(&subs_esc5, &mut fresh_out)
            .unwrap();
        assert_eq!(fresh_out.len(), 5);
        let empty_obj: HashMap<String, Value> = HashMap::new();
        let t_empty1: JwtToken = svc
            .generate_token_with_claims("sub_e1", empty_obj.clone())
            .unwrap();
        let t_empty2: JwtToken = svc.generate_token_with_claims("sub_e2", empty_obj).unwrap();
        assert_eq!(
            svc.validate_token_with_claims::<HashMap<String, Value>, _>(t_empty1.get_token())
                .unwrap()
                .get_sub(),
            "sub_e1"
        );
        assert_eq!(
            svc.validate_token_with_claims::<HashMap<String, Value>, _>(t_empty2.get_token())
                .unwrap()
                .get_sub(),
            "sub_e2"
        );
        let t_custom: JwtToken = svc
            .generate_token_with_claims("sub_c1", TestCustomClaims::default())
            .unwrap();
        assert_eq!(
            svc.validate_token_with_claims::<TestCustomClaims, _>(t_custom.get_token())
                .unwrap()
                .get_sub(),
            "sub_c1"
        );
        assert!(
            svc.generate_token_with_claims("sub_non_obj", 42u32)
                .is_err()
        );
    }
    let long_iss: String = "i".repeat(72);
    let svc_long: JwtService = JwtService::from(JwtConfig::new(
        "round97_batch_secret_key_0123456".to_string(),
        3_600,
        long_iss,
    ));
    let t_long_empty: JwtToken = svc_long
        .generate_token_with_claims("sub_le", HashMap::<String, Value>::new())
        .unwrap();
    assert_eq!(
        svc_long
            .validate_token_with_claims::<HashMap<String, Value>, _>(t_long_empty.get_token())
            .unwrap()
            .get_sub(),
        "sub_le"
    );
    let t_long_custom: JwtToken = svc_long
        .generate_token_with_claims("sub_lc", TestCustomClaims::default())
        .unwrap();
    assert_eq!(
        svc_long
            .validate_token_with_claims::<TestCustomClaims, _>(t_long_custom.get_token())
            .unwrap()
            .get_sub(),
        "sub_lc"
    );
    let svc_esc: JwtService = JwtService::from(JwtConfig::new(
        "round97_batch_secret_key_0123456".to_string(),
        3_600,
        "iss\"escaped".to_string(),
    ));
    let t_esc: JwtToken = svc_esc
        .generate_token_with_claims("sub_esc", TestCustomClaims::default())
        .unwrap();
    assert_eq!(
        svc_esc
            .validate_token_with_claims::<TestCustomClaims, _>(t_esc.get_token())
            .unwrap()
            .get_sub(),
        "sub_esc"
    );
}

#[test]
fn test_round100_jwt_custom_claims_direct_prefix_strip_and_fallbacks() {
    let secret: &[u8] = b"round100_custom_claims_secret_key_0123456789";
    let svc: JwtService = JwtService::from(JwtConfig::new(
        String::from_utf8_lossy(secret).to_string(),
        3_600,
        "test_issuer".to_string(),
    ));
    let now: u64 = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let future_exp: u64 = now + 3_600;
    let past_exp: u64 = now.saturating_sub(3_600);

    let tok_valid: JwtToken = svc
        .generate_token_with_claims(
            "user_ok",
            TestCustomClaims {
                tenant: "acme".to_string(),
                level: 7,
            },
        )
        .unwrap();
    let dec_valid: CustomExtraJwtClaims<TestCustomClaims> = svc
        .validate_token_with_claims(tok_valid.get_token())
        .unwrap();
    assert_eq!(dec_valid.get_sub(), "user_ok");
    assert_eq!(dec_valid.get_custom().tenant, "acme");
    assert_eq!(dec_valid.get_custom().level, 7);

    let tok_empty: JwtToken = svc
        .generate_token_with_claims("user_empty", HashMap::<String, Value>::new())
        .unwrap();
    let dec_empty: CustomExtraJwtClaims<HashMap<String, Value>> = svc
        .validate_token_with_claims(tok_empty.get_token())
        .unwrap();
    assert_eq!(dec_empty.get_sub(), "user_empty");
    assert!(dec_empty.get_custom().is_empty());

    let tok_empty_expired: String = sign_raw_hs256_payload(
        &format!("{{\"iss\":\"test_issuer\",\"exp\":{past_exp},\"iat\":{past_exp},\"sub\":\"u\"}}"),
        secret,
    );
    assert_eq!(
        svc.validate_token_with_claims::<HashMap<String, Value>, _>(&tok_empty_expired)
            .unwrap_err(),
        JwtValidationError::Expired
    );

    let tok_custom_expired: String = sign_raw_hs256_payload(
        &format!(
            "{{\"iss\":\"test_issuer\",\"exp\":{past_exp},\"iat\":{past_exp},\"sub\":\"u\",\"tenant\":\"a\",\"level\":1}}"
        ),
        secret,
    );
    assert_eq!(
        svc.validate_token_with_claims::<TestCustomClaims, _>(&tok_custom_expired)
            .unwrap_err(),
        JwtValidationError::Expired
    );

    let tok_wrong_iss: String = sign_raw_hs256_payload(
        &format!(
            "{{\"iss\":\"other_issuer\",\"exp\":{future_exp},\"iat\":{now},\"sub\":\"u\",\"tenant\":\"a\",\"level\":1}}"
        ),
        secret,
    );
    assert_eq!(
        svc.validate_token_with_claims::<TestCustomClaims, _>(&tok_wrong_iss)
            .unwrap_err(),
        JwtValidationError::InvalidIssuer
    );

    let tok_type_mismatch: String = sign_raw_hs256_payload(
        &format!(
            "{{\"iss\":\"test_issuer\",\"exp\":{future_exp},\"iat\":{now},\"sub\":\"u\",\"tenant\":\"a\",\"level\":\"bad\"}}"
        ),
        secret,
    );
    assert!(
        svc.validate_token_with_claims::<TestCustomClaims, _>(&tok_type_mismatch)
            .is_err()
    );

    let tok_short_tail: String = sign_raw_hs256_payload(
        &format!("{{\"iss\":\"test_issuer\",\"exp\":{future_exp},\"iat\":{now},\"sub\":\"u\",x}}"),
        secret,
    );
    assert!(
        svc.validate_token_with_claims::<TestCustomClaims, _>(&tok_short_tail)
            .is_err()
    );

    let tok_trailing_ws: String = sign_raw_hs256_payload(
        &format!("{{\"iss\":\"test_issuer\",\"exp\":{future_exp},\"iat\":{now},\"sub\":\"u\"}} "),
        secret,
    );
    assert_eq!(
        svc.validate_token_with_claims::<HashMap<String, Value>, _>(&tok_trailing_ws)
            .unwrap()
            .get_sub(),
        "u"
    );

    assert!(
        svc.validate_token_with_claims::<TestCustomClaims, _>(tok_empty.get_token())
            .is_err()
    );

    let tok_non_std_3char: String = sign_raw_hs256_payload(
        &format!(
            "{{\"iss\":\"test_issuer\",\"exp\":{future_exp},\"iat\":{now},\"sub\":\"u\",\"foo\":1,\"tenant\":\"a\",\"level\":2}}"
        ),
        secret,
    );
    assert_eq!(
        svc.validate_token_with_claims::<TestCustomClaims, _>(&tok_non_std_3char)
            .unwrap()
            .get_custom()
            .level,
        2
    );

    for (shadow_key, shadow_val) in [
        ("sub", "\"u\""),
        ("iss", "\"test_issuer\""),
        ("exp", &future_exp.to_string()),
        ("iat", &now.to_string()),
    ] {
        let payload: String = format!(
            "{{\"iss\":\"test_issuer\",\"exp\":{future_exp},\"iat\":{now},\"sub\":\"u\",\"tenant\":\"a\",\"level\":2,\"{shadow_key}\":{shadow_val}}}"
        );
        let tok: String = sign_raw_hs256_payload(&payload, secret);
        assert!(
            svc.validate_token_with_claims::<TestCustomClaims, _>(&tok)
                .is_err()
        );
    }

    let non_canon_payloads: Vec<String> = vec![
        format!(
            "{{\"sub\":\"u\",\"iss\":\"test_issuer\",\"exp\":{future_exp},\"iat\":{now},\"tenant\":\"a\",\"level\":1}}"
        ),
        format!(
            "{{\"iss\":\"test_issuer\",\"iat\":{now},\"exp\":{future_exp},\"sub\":\"u\",\"tenant\":\"a\",\"level\":1}}"
        ),
        format!(
            "{{\"iss\":\"test_issuer\",\"exp\":{future_exp},\"sub\":\"u\",\"iat\":{now},\"tenant\":\"a\",\"level\":1}}"
        ),
        format!(
            "{{\"iss\":\"test_issuer\",\"exp\":{future_exp},\"iat\":{now},\"tenant\":\"a\",\"level\":1,\"sub\":\"u\"}}"
        ),
        format!(
            "{{\"iss\":\"test_issuer\",\"exp\":{future_exp},\"iat\":{now},\"sub\":\"u\\\"1\",\"tenant\":\"a\",\"level\":1}}"
        ),
    ];
    for payload in non_canon_payloads {
        let tok: String = sign_raw_hs256_payload(&payload, secret);
        let dec: CustomExtraJwtClaims<TestCustomClaims> =
            svc.validate_token_with_claims(&tok).unwrap();
        assert_eq!(dec.get_custom().level, 1);
    }

    let malformed_prefix_payloads: Vec<String> = vec![
        format!(
            "{{\"iss\":\"test_issuer\",\"exp\":\"bad\",\"iat\":{now},\"sub\":\"u\",\"tenant\":\"a\",\"level\":1}}"
        ),
        format!(
            "{{\"iss\":\"test_issuer\",\"exp\":{future_exp},\"iat\":\"bad\",\"sub\":\"u\",\"tenant\":\"a\",\"level\":1}}"
        ),
        format!(
            "{{\"iss\":\"test_issuer\",\"exp\":{future_exp},\"iat\":{now},\"sub\":\"u\" \"tenant\":\"a\"}}"
        ),
    ];
    for payload in malformed_prefix_payloads {
        let tok: String = sign_raw_hs256_payload(&payload, secret);
        assert!(
            svc.validate_token_with_claims::<TestCustomClaims, _>(&tok)
                .is_err()
        );
    }

    let big_tenant: String = "t".repeat(320);
    let tok_heap: JwtToken = svc
        .generate_token_with_claims(
            "user_heap",
            TestCustomClaims {
                tenant: big_tenant.clone(),
                level: 9,
            },
        )
        .unwrap();
    let dec_heap: CustomExtraJwtClaims<TestCustomClaims> = svc
        .validate_token_with_claims(tok_heap.get_token())
        .unwrap();
    assert_eq!(dec_heap.get_sub(), "user_heap");
    assert_eq!(dec_heap.get_custom().tenant, big_tenant);
    assert_eq!(dec_heap.get_custom().level, 9);
}
