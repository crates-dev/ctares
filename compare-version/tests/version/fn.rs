use super::*;

#[test]
fn test_compare_version() {
    let version1: &str = "1.2.3-alpha";
    let version2: &str = "1.2.3-alpha";
    let result: Result<VersionLevel, VersionError> =
        CompareVersion::compare_version(version1, version2);
    assert_eq!(result.unwrap(), VersionLevel::Equal);
    let version1: &str = "1.2.3";
    let version2: &str = "1.2.3-alpha";
    let result: Result<VersionLevel, VersionError> =
        CompareVersion::compare_version(version1, version2);
    assert_eq!(result.unwrap(), VersionLevel::Less);
    let version1: &str = "1.2.2";
    let version2: &str = "1.2.3-alpha";
    let result: Result<VersionLevel, VersionError> =
        CompareVersion::compare_version(version1, version2);
    assert_eq!(result.unwrap(), VersionLevel::Less);
    let version1: &str = "1.2.4";
    let version2: &str = "1.2.3-alpha";
    let result: Result<VersionLevel, VersionError> =
        CompareVersion::compare_version(version1, version2);
    assert_eq!(result.unwrap(), VersionLevel::Greater);
    let version1: &str = "1.2.4";
    let version2: &str = "1.2.3";
    let result: Result<VersionLevel, VersionError> =
        CompareVersion::compare_version(version1, version2);
    assert_eq!(result.unwrap(), VersionLevel::Greater);
    let version1: &str = "1.2.4";
    let version2: &str = "1.2.5";
    let result: Result<VersionLevel, VersionError> =
        CompareVersion::compare_version(version1, version2);
    assert_eq!(result.unwrap(), VersionLevel::Less);
    let version1: &str = "1.2.4";
    let version2: &str = "1.2.4";
    let result: Result<VersionLevel, VersionError> =
        CompareVersion::compare_version(version1, version2);
    assert_eq!(result.unwrap(), VersionLevel::Equal);
}

#[test]
fn test_matches_version_range() {
    let version: &str = "1.2.3-alpha";
    let range1: &str = "^1.2.0";
    let range2: &str = "~1.2.3";
    let result: bool = CompareVersion::matches_version_range(version, range1).unwrap_or_default();
    assert!(result);
    let result: bool = CompareVersion::matches_version_range(version, range2).unwrap_or_default();
    assert!(result);
    let version: &str = "1.2.5-alpha";
    let range1: &str = "^1.2.0";
    let range2: &str = "~1.2.3";
    let result: bool = CompareVersion::matches_version_range(version, range1).unwrap_or_default();
    assert!(result);
    let result: bool = CompareVersion::matches_version_range(version, range2).unwrap_or_default();
    assert!(result);
    let version: &str = "1.3.0";
    let range1: &str = "^1.2.0";
    let range2: &str = "~1.2.3";
    let result: bool = CompareVersion::matches_version_range(version, range1).unwrap_or_default();
    assert!(result);
    let result: bool = CompareVersion::matches_version_range(version, range2).unwrap_or_default();
    assert!(!result);
    let version: &str = "2.0.0";
    let range1: &str = "^1.2.0";
    let range2: &str = "~1.2.3";
    let result: bool = CompareVersion::matches_version_range(version, range1).unwrap_or_default();
    assert!(!result);
    let result: bool = CompareVersion::matches_version_range(version, range2).unwrap_or_default();
    assert!(!result);
    let version: &str = "1.0.0";
    let range1: &str = "^1.2.0";
    let range2: &str = "~1.2.3";
    let result: bool = CompareVersion::matches_version_range(version, range1).unwrap_or_default();
    assert!(!result);
    let result: bool = CompareVersion::matches_version_range(version, range2).unwrap_or_default();
    assert!(!result);
}

#[test]
fn test_version_edge_cases_and_errors() {
    assert_eq!(
        CompareVersion::compare_version("1.2", "1.0.2").unwrap(),
        VersionLevel::Equal
    );
    assert_eq!(
        CompareVersion::compare_version("5", "0.0.5").unwrap(),
        VersionLevel::Equal
    );
    assert_eq!(
        CompareVersion::compare_version("1.2.3.4", "1.2.4").unwrap(),
        VersionLevel::Equal
    );
    assert_eq!(
        CompareVersion::compare_version("1.2.3-alpha.1", "1.2.1").unwrap(),
        VersionLevel::Equal
    );
    assert_eq!(
        CompareVersion::compare_version("1.2.3-a.4-beta", "1.2.4-beta").unwrap(),
        VersionLevel::Equal
    );
    assert!(CompareVersion::compare_version("1.2.x", "1.2.3").is_err());
    assert_eq!(
        CompareVersion::compare_version("+1.2.3", "1.2.3").unwrap(),
        VersionLevel::Equal
    );
    assert_eq!(
        CompareVersion::compare_version("4294967295.0.0", "4294967294.9.9").unwrap(),
        VersionLevel::Greater
    );
    assert_eq!(
        CompareVersion::compare_version("4294967296.0.0", "1.0.0").unwrap_err(),
        VersionError::MajorVersionError
    );
    assert_eq!(
        CompareVersion::compare_version("1.bad.0", "1.0.0").unwrap_err(),
        VersionError::MinorVersionError
    );
    assert_eq!(
        CompareVersion::compare_version("1.2.bad", "1.0.0").unwrap_err(),
        VersionError::PatchVersionError
    );
    assert_eq!(
        CompareVersion::matches_version_range("1.2.3", "=1.2.3").unwrap_err(),
        VersionError::InvalidRangeFormat
    );
    assert_eq!(
        format!("{}", VersionError::InvalidRangeFormat),
        "Unsupported range format, only '^' or '~' are supported"
    );
    assert_eq!(
        format!("{}", VersionError::ParseError(String::from("oops"))),
        "Parse error: oops"
    );
    assert_eq!(
        format!("{}", VersionError::MajorVersionError),
        "Major version parsing error"
    );
    assert_eq!(
        format!("{}", VersionError::MinorVersionError),
        "Minor version parsing error"
    );
    assert_eq!(
        format!("{}", VersionError::PatchVersionError),
        "Patch version parsing error"
    );
    assert_eq!(
        CompareVersion::compare_version(".1.2", "1.0.0").unwrap_err(),
        VersionError::MajorVersionError
    );
    assert_eq!(
        CompareVersion::compare_version("1..2", "1.0.0").unwrap_err(),
        VersionError::MinorVersionError
    );
    assert_eq!(
        CompareVersion::compare_version("1.2.", "1.0.0").unwrap_err(),
        VersionError::PatchVersionError
    );
    assert_eq!(
        CompareVersion::compare_version("12345", "0.0.12345").unwrap(),
        VersionLevel::Equal
    );
    assert_eq!(
        CompareVersion::compare_version("1a.2.3", "1.0.0").unwrap_err(),
        VersionError::MajorVersionError
    );
    assert_eq!(
        CompareVersion::compare_version("1234.", "1.0.0").unwrap_err(),
        VersionError::PatchVersionError
    );
    assert_eq!(
        CompareVersion::compare_version("1.234", "1.0.234").unwrap(),
        VersionLevel::Equal
    );
    assert_eq!(
        CompareVersion::compare_version("1.23.4", "1.23.4").unwrap(),
        VersionLevel::Equal
    );
    assert_eq!(
        CompareVersion::compare_version("1.2a.4", "1.0.0").unwrap_err(),
        VersionError::MinorVersionError
    );
    assert_eq!(
        CompareVersion::compare_version("1.1234567890.0", "1.1234567890.0").unwrap(),
        VersionLevel::Equal
    );
    assert_eq!(
        CompareVersion::compare_version("1.23.", "1.0.0").unwrap_err(),
        VersionError::PatchVersionError
    );
    assert_eq!(
        CompareVersion::compare_version("1.2.34", "1.2.34").unwrap(),
        VersionLevel::Equal
    );
    assert_eq!(
        CompareVersion::compare_version("1.2.1234567890", "1.2.1234567890").unwrap(),
        VersionLevel::Equal
    );
    assert_eq!(
        CompareVersion::compare_version("1.2-beta", "1.0.2-beta").unwrap(),
        VersionLevel::Equal
    );
    assert_eq!(
        CompareVersion::compare_version("1.2.3", "1.2.bad").unwrap_err(),
        VersionError::PatchVersionError
    );
    assert_eq!(
        CompareVersion::compare_version("1.2.3", "1.3.0").unwrap(),
        VersionLevel::Less
    );
    assert_eq!(
        CompareVersion::compare_version("1.2.3-beta", "1.2.3-alpha").unwrap(),
        VersionLevel::Greater
    );
    assert_eq!(
        CompareVersion::matches_version_range("1.2.3", "").unwrap_err(),
        VersionError::InvalidRangeFormat
    );
    assert_eq!(
        CompareVersion::matches_version_range("bad.2.3", "^1.0.0").unwrap_err(),
        VersionError::MajorVersionError
    );
    assert_eq!(
        CompareVersion::matches_version_range("1.2.3", "^1.bad.0").unwrap_err(),
        VersionError::MinorVersionError
    );
}
