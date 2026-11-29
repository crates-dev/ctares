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
        &EncodingKey::from_secret(secret),
        Algorithm::HS256,
    )
    .unwrap();
    format!("{signing_input}.{sig_b64}")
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
