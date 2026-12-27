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

#[test]
fn test_version_comparators_validation_satisfies_all_and_sort() {
    assert!(CompareVersion::is_valid("1.2.3"));
    assert!(CompareVersion::is_valid("1.2.3-rc.1"));
    assert!(!CompareVersion::is_valid("1.bad.3"));
    assert!(CompareVersion::matches_comparator("1.2.3", ">=1.2.3").unwrap());
    assert!(!CompareVersion::matches_comparator("1.2.2", ">=1.2.3").unwrap());
    assert!(CompareVersion::matches_comparator("1.2.3", "<=1.2.3").unwrap());
    assert!(!CompareVersion::matches_comparator("1.2.4", "<=1.2.3").unwrap());
    assert!(CompareVersion::matches_comparator("1.2.4", ">1.2.3").unwrap());
    assert!(!CompareVersion::matches_comparator("1.2.3", ">1.2.3").unwrap());
    assert!(CompareVersion::matches_comparator("1.2.2", "<1.2.3").unwrap());
    assert!(!CompareVersion::matches_comparator("1.2.3", "<1.2.3").unwrap());
    assert!(CompareVersion::matches_comparator("1.2.3", "=1.2.3").unwrap());
    assert!(!CompareVersion::matches_comparator("1.2.4", "=1.2.3").unwrap());
    assert!(CompareVersion::matches_comparator("1.2.4", "^1.2.0").unwrap());
    assert!(CompareVersion::matches_comparator("1.2.4", "~1.2.0").unwrap());
    assert_eq!(
        CompareVersion::matches_comparator("1.2.3", "").unwrap_err(),
        VersionError::InvalidRangeFormat
    );
    assert_eq!(
        CompareVersion::matches_comparator("1.2.3", "!1.2.3").unwrap_err(),
        VersionError::InvalidRangeFormat
    );
    assert!(CompareVersion::matches_comparator("1.2.3", ">").is_err());
    assert!(CompareVersion::matches_comparator("1.2.3", "<").is_err());
    assert!(CompareVersion::matches_comparator("1.2.3", "=bad").is_err());
    assert!(CompareVersion::matches_comparator("1.2.3", ">=bad").is_err());
    assert!(CompareVersion::matches_comparator("1.2.3", "<=bad").is_err());
    assert!(CompareVersion::satisfies_all("1.5.2", &[">=1.2.0", "<2.0.0", "^1.4.0"]).unwrap());
    assert!(CompareVersion::satisfies_all("1.5.2", &[">=1.2.0-alpha", "<2.0.0"]).unwrap());
    assert!(!CompareVersion::satisfies_all("1.5.2", &[">=1.2.0-alpha", "<1.5.0"]).unwrap());
    assert!(CompareVersion::satisfies_all("1.5.2-rc1", &[">=1.2.0", "<2.0.0"]).unwrap());
    assert!(!CompareVersion::satisfies_all("1.5.2-rc1", &[">=2.0.0"]).unwrap());
    assert!(CompareVersion::matches_comparator("1.5.2-rc1", ">=1.2.0").unwrap());
    assert!(CompareVersion::matches_comparator("1.5.2-rc1", "<=2.0.0").unwrap());
    assert!(CompareVersion::matches_comparator("1.5.2-rc1", ">1.5.2").unwrap());
    assert!(CompareVersion::matches_comparator("1.5.2-rc1", "<2.0.0").unwrap());
    assert!(CompareVersion::matches_comparator("1.5.2-rc1", "=1.5.2-rc1").unwrap());
    assert!(CompareVersion::matches_comparator("1.5.2-rc1", "^1.5.0").unwrap());
    assert!(CompareVersion::matches_comparator("1.5.2-rc1", "~1.5.0").unwrap());
    assert!(CompareVersion::satisfies_all("1.5.2", &[]).unwrap());
    assert!(CompareVersion::satisfies_all("1.5.2", &[""]).is_err());
    assert!(!CompareVersion::satisfies_all("2.0.0", &[">=1.2.0", "<2.0.0"]).unwrap());
    assert!(CompareVersion::satisfies_all("1.5.2", &["bad"]).is_err());
    let mut list: [&str; 4] = ["2.0.0", "1.10.0", "1.2.0", "1.2.0-alpha"];
    CompareVersion::sort_versions(&mut list).unwrap();
    assert_eq!(list, ["1.2.0", "1.2.0-alpha", "1.10.0", "2.0.0"]);
    let mut bad_list: [&str; 2] = ["1.0.0", "x.y.z"];
    assert!(CompareVersion::sort_versions(&mut bad_list).is_err());
}

#[test]
fn test_version_packed_fast_path_boundaries_and_ranges() {
    assert_eq!(
        CompareVersion::compare_version("12.34.56", "12.34.56").unwrap(),
        VersionLevel::Equal
    );
    assert_eq!(
        CompareVersion::compare_version("12.34.56", "12.34.57").unwrap(),
        VersionLevel::Less
    );
    assert_eq!(
        CompareVersion::compare_version("12.34.58", "12.34.57").unwrap(),
        VersionLevel::Greater
    );
    assert_eq!(
        CompareVersion::compare_version("999999.999999.999999", "999999.999999.999998").unwrap(),
        VersionLevel::Greater
    );
    assert_eq!(
        CompareVersion::compare_version("1000000.0.0", "999999.999999.999999").unwrap(),
        VersionLevel::Greater
    );
    assert_eq!(
        CompareVersion::compare_version("1.1000000.0", "1.999999.0").unwrap(),
        VersionLevel::Greater
    );
    assert_eq!(
        CompareVersion::compare_version("1.2.1000000", "1.2.999999").unwrap(),
        VersionLevel::Greater
    );
    assert_eq!(
        CompareVersion::compare_version("123456.123456.1234567", "123456.123456.1234566").unwrap(),
        VersionLevel::Greater
    );
    assert_eq!(
        CompareVersion::compare_version("123456", "0.0.123456").unwrap(),
        VersionLevel::Equal
    );
    assert_eq!(
        CompareVersion::compare_version("12345.", "1.0.0").unwrap_err(),
        VersionError::PatchVersionError
    );
    assert_eq!(
        CompareVersion::compare_version("10..20", "1.0.0").unwrap_err(),
        VersionError::MinorVersionError
    );
    assert_eq!(
        CompareVersion::compare_version("10.234", "10.0.234").unwrap(),
        VersionLevel::Equal
    );
    assert_eq!(
        CompareVersion::compare_version("10.20.", "1.0.0").unwrap_err(),
        VersionError::PatchVersionError
    );
    assert_eq!(
        CompareVersion::compare_version("10.20.3a", "1.0.0").unwrap_err(),
        VersionError::PatchVersionError
    );
    assert!(CompareVersion::is_valid("12.34.56"));
    assert!(CompareVersion::is_valid("1234567.0.0"));
    assert!(!CompareVersion::is_valid("10.20.3a"));
    assert!(CompareVersion::matches_version_range("1.2.5", "^1.2.0").unwrap());
    assert!(CompareVersion::matches_version_range("1.3.0", "^1.2.0").unwrap());
    assert!(!CompareVersion::matches_version_range("1.1.9", "^1.2.0").unwrap());
    assert!(!CompareVersion::matches_version_range("2.0.0", "^1.2.0").unwrap());
    assert!(CompareVersion::matches_version_range("1.2.5", "~1.2.3").unwrap());
    assert!(!CompareVersion::matches_version_range("1.2.2", "~1.2.3").unwrap());
    assert!(!CompareVersion::matches_version_range("1.3.0", "~1.2.3").unwrap());
    assert!(!CompareVersion::matches_version_range("2.2.3", "~1.2.3").unwrap());
    assert!(CompareVersion::matches_version_range("1.2.3-rc", "~1.2.3").unwrap());
    assert!(!CompareVersion::matches_version_range("2.0.0-alpha", "^1.2.0").unwrap());
    assert!(!CompareVersion::matches_version_range("1.3.0-alpha", "~1.2.3").unwrap());
    assert_eq!(
        CompareVersion::compare_version("1000.0.1", "999.9.9").unwrap(),
        VersionLevel::Greater
    );
    assert_eq!(
        CompareVersion::compare_version("1.2.1000", "1.2.999").unwrap(),
        VersionLevel::Greater
    );
    assert!(CompareVersion::compare_version(".1.2.3", "1.0.0").is_err());
    assert!(CompareVersion::compare_version(".12.34", "1.0.0").is_err());
    assert!(CompareVersion::compare_version("12..34", "1.0.0").is_err());
    assert!(CompareVersion::compare_version("12.34.", "1.0.0").is_err());
    assert!(CompareVersion::compare_version("1..2.3", "1.0.0").is_err());
    assert!(CompareVersion::compare_version("1.2.3.", "1.0.0").is_err());
    assert!(CompareVersion::compare_version("12345678", "0.0.12345678").is_ok());
    assert!(CompareVersion::compare_version("1234567890", "0.0.1234567890").is_ok());
    assert!(CompareVersion::compare_version("123456789.", "1.0.0").is_err());
    assert!(CompareVersion::compare_version("123456789.1", "1.0.0").is_ok());
    assert!(CompareVersion::compare_version("123456.1234567.1", "1.0.0").is_ok());
    assert!(CompareVersion::compare_version("123456.123456.", "1.0.0").is_err());
    assert!(CompareVersion::compare_version("123456.a.1", "1.0.0").is_err());
    assert!(CompareVersion::compare_version("123456.1a.1", "1.0.0").is_err());
    assert!(CompareVersion::compare_version("123456.12.1a", "1.0.0").is_err());
    assert!(CompareVersion::compare_version("123456..1", "1.0.0").is_err());
    assert!(CompareVersion::compare_version("a12345678", "1.0.0").is_err());
    assert!(CompareVersion::compare_version("123456.12", "1.0.0").is_ok());
    assert!(CompareVersion::compare_version("123456.12.", "1.0.0").is_err());
    assert!(CompareVersion::compare_version("1.2.3456789", "1.0.0").is_ok());
    assert!(CompareVersion::compare_version("1234567.8.9", "1.0.0").is_ok());
    assert!(CompareVersion::compare_version("12345a.8.9", "1.0.0").is_err());
    assert!(CompareVersion::compare_version("123456.123456.7890", "1.0.0").is_ok());
    assert!(CompareVersion::matches_comparator("12.34.56", "=12.34.56").unwrap());
    assert!(!CompareVersion::matches_comparator("12.34.56", "=12.34.57").unwrap());
    assert!(CompareVersion::matches_comparator("12.34.56", ">=12.34.56").unwrap());
    assert!(CompareVersion::matches_comparator("12.34.56", ">12.34.55").unwrap());
    assert!(!CompareVersion::matches_comparator("12.34.56", ">12.34.56").unwrap());
    assert!(CompareVersion::matches_comparator("12.34.56", "<=12.34.56").unwrap());
    assert!(CompareVersion::matches_comparator("12.34.56", "<12.34.57").unwrap());
    assert!(!CompareVersion::matches_comparator("12.34.56", "<12.34.56").unwrap());
    assert!(CompareVersion::matches_comparator("12.34.56", "^12.0.0").unwrap());
    assert!(CompareVersion::matches_comparator("12.34.56", "~12.34.0").unwrap());
    assert!(
        CompareVersion::satisfies_all("12.34.56", &[">=12.0.0", "<13.0.0", "^12.34.0"]).unwrap()
    );
    assert!(!CompareVersion::satisfies_all("12.34.56", &[">=12.0.0", "<12.34.56"]).unwrap());
    assert!(CompareVersion::satisfies_all("12.34.56", &[">=12.0.0", "bad"]).is_err());
    assert!(CompareVersion::satisfies_all("12.34.56-alpha", &[">=12.0.0", "<13.0.0"]).unwrap());
    let mut packed_vers: Vec<&str> = vec!["17.8.0", "1.2.3", "10.0.1", "17.7.12", "1.2.3"];
    CompareVersion::sort_versions(&mut packed_vers).unwrap();
    assert_eq!(
        packed_vers,
        vec!["1.2.3", "1.2.3", "10.0.1", "17.7.12", "17.8.0"]
    );
    let mut mixed_vers: Vec<&str> = vec!["1.2.3", "1.2.3-alpha", "1.2.2", "1.2.4"];
    CompareVersion::sort_versions(&mut mixed_vers).unwrap();
    assert_eq!(mixed_vers, vec!["1.2.2", "1.2.3", "1.2.3-alpha", "1.2.4"]);
    let mut big_packed: Vec<String> = (0..36usize)
        .rev()
        .map(|i: usize| format!("1.{i}.0"))
        .collect();
    CompareVersion::sort_versions(&mut big_packed).unwrap();
    assert_eq!(big_packed[0], "1.0.0");
    assert_eq!(big_packed[35], "1.35.0");
    let mut big_mixed: Vec<String> = (0..35usize)
        .rev()
        .map(|i: usize| format!("2.{i}.0"))
        .collect();
    big_mixed.push(String::from("2.0.0-alpha"));
    CompareVersion::sort_versions(&mut big_mixed).unwrap();
    assert_eq!(big_mixed[0], "2.0.0");
    assert_eq!(big_mixed[1], "2.0.0-alpha");
    assert_eq!(big_mixed[35], "2.34.0");
    assert!(!CompareVersion::matches_version_range("2.0.0-alpha", "^1.0.0-alpha").unwrap());
    assert!(CompareVersion::matches_version_range("1.3.0-alpha", "^1.2.0-alpha").unwrap());
    assert!(!CompareVersion::matches_comparator("2.2.4", "^1.2.0").unwrap());
    assert!(!CompareVersion::matches_comparator("1.3.0", "~1.2.0").unwrap());
    let mut wide_u16: Vec<&str> = vec!["70000.1.0", "1.2.3", "65536.0.0"];
    CompareVersion::sort_versions(&mut wide_u16).unwrap();
    assert_eq!(wide_u16, vec!["1.2.3", "65536.0.0", "70000.1.0"]);
    let mut heap_packed: Vec<String> = (0..135usize)
        .rev()
        .map(|i: usize| format!("1.{i}.0"))
        .collect();
    CompareVersion::sort_versions(&mut heap_packed).unwrap();
    assert_eq!(heap_packed[0], "1.0.0");
    assert_eq!(heap_packed[134], "1.134.0");
    let mut heap_mixed: Vec<String> = (0..134usize)
        .rev()
        .map(|i: usize| format!("2.{i}.0"))
        .collect();
    heap_mixed.push(String::from("2.0.0-alpha"));
    CompareVersion::sort_versions(&mut heap_mixed).unwrap();
    assert_eq!(heap_mixed[0], "2.0.0");
    assert_eq!(heap_mixed[1], "2.0.0-alpha");
    let mut huge_packed: Vec<String> = (0..1_030usize)
        .rev()
        .map(|i: usize| format!("3.{i}.0"))
        .collect();
    CompareVersion::sort_versions(&mut huge_packed).unwrap();
    assert_eq!(huge_packed[0], "3.0.0");
    assert_eq!(huge_packed[1_029], "3.1029.0");
}

#[test]
fn test_matches_range_batch_into_and_benchmark() {
    let mut out: Vec<bool> = vec![true];
    CompareVersion::matches_range_batch_into::<&str>(&[], "^1.2.0", &mut out).unwrap();
    assert!(out.is_empty());
    assert_eq!(
        CompareVersion::matches_range_batch_into(&["1.2.3"], "", &mut out).unwrap_err(),
        VersionError::InvalidRangeFormat
    );
    assert_eq!(
        CompareVersion::matches_range_batch_into(&["1.2.3"], "=1.2.3", &mut out).unwrap_err(),
        VersionError::InvalidRangeFormat
    );
    assert_eq!(
        CompareVersion::matches_range_batch_into(&["1.2.3"], "^1.bad.0", &mut out).unwrap_err(),
        VersionError::MinorVersionError
    );
    assert_eq!(
        CompareVersion::matches_range_batch_into(&["bad.2.3"], "^1.2.0", &mut out).unwrap_err(),
        VersionError::MajorVersionError
    );
    let versions: [&str; 7] = [
        "1.2.0",
        "1.2.5",
        "1.3.0",
        "2.0.0",
        "1.1.9",
        "1.2.3-alpha",
        "1.3.0-beta",
    ];
    CompareVersion::matches_range_batch_into(&versions, "^1.2.0", &mut out).unwrap();
    assert_eq!(out, vec![true, true, true, false, false, true, true]);
    CompareVersion::matches_range_batch_into(&versions, "~1.2.0", &mut out).unwrap();
    assert_eq!(out, vec![true, true, false, false, false, true, false]);
    CompareVersion::matches_range_batch_into(&versions, "^1.2.0-alpha", &mut out).unwrap();
    assert_eq!(out, vec![false, true, true, false, false, true, true]);
    CompareVersion::matches_range_batch_into(&versions, "~1.2.3-alpha", &mut out).unwrap();
    assert_eq!(out, vec![false, true, false, false, false, true, false]);
    assert_eq!(
        CompareVersion::matches_range_batch_into(&["1.2.bad"], "^1.2.0-alpha", &mut out)
            .unwrap_err(),
        VersionError::PatchVersionError
    );
    let bench_vers: Vec<String> = (0..128usize)
        .map(|i: usize| format!("{}.{}.{}", 1 + (i & 1), i % 10, i % 20))
        .collect();
    let mut b_out: Vec<bool> = Vec::with_capacity(128);
    let iters: usize = 10_000;
    let t0: Instant = Instant::now();
    let mut acc: usize = 0;
    let mut i: usize = 0;
    while i < iters {
        b_out.clear();
        for v in black_box(&bench_vers) {
            b_out.push(CompareVersion::matches_version_range(v, "^1.2.0").unwrap());
        }
        acc += usize::from(b_out[0]);
        i += 1;
    }
    let single_ns: f64 = t0.elapsed().as_nanos() as f64 / (iters * 128) as f64;
    let t1: Instant = Instant::now();
    let mut j: usize = 0;
    while j < iters {
        CompareVersion::matches_range_batch_into(black_box(&bench_vers), "^1.2.0", &mut b_out)
            .unwrap();
        acc += usize::from(b_out[0]);
        j += 1;
    }
    let batch_ns: f64 = t1.elapsed().as_nanos() as f64 / (iters * 128) as f64;
    assert!(acc < usize::MAX);
    println!(
        "[bench compare-version] range_single={single_ns:.2}ns/item range_batch={batch_ns:.2}ns/item"
    );
}

#[test]
fn test_sort_versions_in_place_radix_paths() {
    let mut odd_passes: Vec<String> = (0..260u32)
        .map(|i: u32| {
            let x: u32 = i.wrapping_mul(2654435761) ^ 0x5A5A_A5A5;
            format!("{}.{}.{}", (x >> 16) % 50, (x >> 8) % 100, x % 200)
        })
        .collect();
    CompareVersion::sort_versions_in_place(&mut odd_passes).unwrap();
    for pair in odd_passes.windows(2) {
        assert!(
            CompareVersion::compare_version(&pair[0], &pair[1]).unwrap() != VersionLevel::Greater
        );
    }
    let mut even_passes: Vec<String> = (0..200u32)
        .map(|i: u32| format!("{}.{}.{}", (i * 13) % 400, (i * 7) % 300, (i * 11) % 300))
        .collect();
    CompareVersion::sort_versions_in_place(&mut even_passes).unwrap();
    for pair in even_passes.windows(2) {
        assert!(
            CompareVersion::compare_version(&pair[0], &pair[1]).unwrap() != VersionLevel::Greater
        );
    }
    let mut all_same: Vec<&str> = vec!["1.2.3"; 140];
    CompareVersion::sort_versions_in_place(&mut all_same).unwrap();
    assert_eq!(all_same[0], "1.2.3");
    let mut mixed_pre: Vec<String> = (0..140u32)
        .map(|i: u32| {
            if i == 100 {
                String::from("1.0.0-alpha")
            } else {
                format!("1.{}.0", 140 - i)
            }
        })
        .collect();
    CompareVersion::sort_versions_in_place(&mut mixed_pre).unwrap();
    assert_eq!(mixed_pre[0], "1.0.0-alpha");
    let mut huge_same: Vec<&str> = vec!["1.2.3"; 65_536];
    huge_same[0] = "1.2.4";
    CompareVersion::sort_versions_in_place(&mut huge_same).unwrap();
    assert_eq!(huge_same[0], "1.2.3");
    assert_eq!(huge_same[65_535], "1.2.4");
    let mut small_sorted: Vec<&str> = vec!["1.0.0", "1.0.1", "1.2.0", "2.0.0"];
    CompareVersion::sort_versions_in_place(&mut small_sorted).unwrap();
    assert_eq!(small_sorted, vec!["1.0.0", "1.0.1", "1.2.0", "2.0.0"]);
    let mut small_sorted_owned: Vec<String> = vec![
        String::from("1.0.0"),
        String::from("1.0.1"),
        String::from("2.0.0"),
    ];
    CompareVersion::sort_versions_in_place(&mut small_sorted_owned).unwrap();
    assert_eq!(small_sorted_owned[0], "1.0.0");
    let mut hi_byte_first: Vec<String> = (0..72u32)
        .rev()
        .map(|i: u32| format!("1.0.{}", i * 256))
        .collect();
    CompareVersion::sort_versions_in_place(&mut hi_byte_first).unwrap();
    assert_eq!(hi_byte_first[0], "1.0.0");
    assert_eq!(hi_byte_first[71], "1.0.18176");
    let mut refs_unsorted: Vec<&str> = Vec::with_capacity(72);
    let mut r_idx: usize = 0;
    while r_idx < 72 {
        refs_unsorted.push(if (r_idx & 1) == 0 { "2.0.0" } else { "1.0.0" });
        r_idx += 1;
    }
    CompareVersion::sort_versions_in_place(&mut refs_unsorted).unwrap();
    assert_eq!(refs_unsorted[0], "1.0.0");
    assert_eq!(refs_unsorted[71], "2.0.0");
    assert!(CompareVersion::compare_version("1.1234567.1", "1.0.0").is_ok());
    assert!(CompareVersion::compare_version("1.12a.1", "1.0.0").is_err());
    assert!(CompareVersion::compare_version("1.123a.1", "1.0.0").is_err());
    assert!(CompareVersion::compare_version("12a.1.1", "1.0.0").is_err());
    let mut wide_radix_fallback: Vec<String> = (0..66u32)
        .rev()
        .map(|i: u32| {
            if i == 33 {
                String::from("70000.0.0")
            } else {
                format!("{}.0.0", i)
            }
        })
        .collect();
    CompareVersion::sort_versions_in_place(&mut wide_radix_fallback).unwrap();
    assert_eq!(wide_radix_fallback[65], "70000.0.0");
    let mut odd_len_radix: Vec<String> = (0..65u32)
        .rev()
        .map(|i: u32| format!("{}.{}.{}", i % 7, i % 11, i))
        .collect();
    CompareVersion::sort_versions_in_place(&mut odd_len_radix).unwrap();
    for pair in odd_len_radix.windows(2) {
        assert!(
            CompareVersion::compare_version(&pair[0], &pair[1]).unwrap() != VersionLevel::Greater
        );
    }
}

#[test]
fn test_matches_range_batch_4way_fallback_and_lazy_base_r59() {
    let mut out: Vec<bool> = Vec::new();
    let mixed_4way: [&str; 6] = [
        "1.2.3",
        "1.3.0-alpha",
        "2.0.0",
        "1.2.4",
        "1.2.5-rc1",
        "1.4.0",
    ];
    CompareVersion::matches_range_batch_into(&mixed_4way, "^1.2.3", &mut out).unwrap();
    assert_eq!(out, vec![true, true, false, true, true, true]);
    let tail_fallback: [&str; 5] = ["1.2.3", "1.2.4", "1.2.5", "1.2.6", "1.2.7-beta"];
    CompareVersion::matches_range_batch_into(&tail_fallback, "~1.2.3", &mut out).unwrap();
    assert_eq!(out, vec![true, true, true, true, true]);
    let err_in_4way: [&str; 4] = ["1.2.3", "1.bad.0", "1.2.5", "1.2.6"];
    assert!(CompareVersion::matches_range_batch_into(&err_in_4way, "^1.2.0", &mut out).is_err());
    let err_in_tail: [&str; 5] = ["1.2.3", "1.2.4", "1.2.5", "1.2.6", "1.bad.0"];
    assert!(CompareVersion::matches_range_batch_into(&err_in_tail, "^1.2.0", &mut out).is_err());
    let all_fallback_quad: [&str; 8] = [
        "1.2.3-a", "1.2.4", "1.2.5", "1.2.6", "1.2.7-b", "1.2.8", "1.2.9", "1.2.10-c",
    ];
    CompareVersion::matches_range_batch_into(&all_fallback_quad, "^1.2.3", &mut out).unwrap();
    assert_eq!(out, vec![true; 8]);
}

#[test]
fn test_compare_packed_mixed_and_prerelease_sort_r69() {
    assert_eq!(
        CompareVersion::compare_version("1.2.3", "1.2.3-alpha").unwrap(),
        VersionLevel::Less
    );
    assert_eq!(
        CompareVersion::compare_version("2.0.0", "1.2.3-alpha").unwrap(),
        VersionLevel::Greater
    );
    assert_eq!(
        CompareVersion::compare_version("1.0.2", "1.2").unwrap(),
        VersionLevel::Equal
    );
    assert!(CompareVersion::compare_version("1.2.3", "1.bad.0").is_err());
    let mut large_pre: Vec<String> = Vec::with_capacity(70);
    large_pre.push(String::from("2.0.0-beta"));
    let mut i: u32 = 1;
    while i < 70 {
        if i.is_multiple_of(5) {
            large_pre.push(format!("{}.{}.{}-alpha", (70 - i) % 9, i % 7, i % 5));
        } else {
            large_pre.push(format!("{}.{}.{}", (70 - i) % 9, i % 7, i % 5));
        }
        i += 1;
    }
    CompareVersion::sort_versions(&mut large_pre).unwrap();
    for pair in large_pre.windows(2) {
        assert!(
            CompareVersion::compare_version(&pair[0], &pair[1]).unwrap() != VersionLevel::Greater
        );
    }
}

#[test]
fn test_matches_comparator_and_satisfies_all_packed_u64_r96() {
    assert!(CompareVersion::matches_comparator("1.2.3", "^1.0.0").unwrap());
    assert!(!CompareVersion::matches_comparator("1.2.3", "^1.3.0").unwrap());
    assert!(!CompareVersion::matches_comparator("2.0.0", "^1.0.0").unwrap());
    assert!(CompareVersion::matches_comparator("1.2.3", "~1.2.0").unwrap());
    assert!(!CompareVersion::matches_comparator("1.2.3", "~1.2.4").unwrap());
    assert!(!CompareVersion::matches_comparator("1.3.0", "~1.2.0").unwrap());
    assert!(CompareVersion::matches_comparator("1.2.3", "=1.2.3").unwrap());
    assert!(!CompareVersion::matches_comparator("1.2.3", "=1.2.4").unwrap());
    assert!(CompareVersion::matches_comparator("1.2.3", ">=1.2.3").unwrap());
    assert!(CompareVersion::matches_comparator("1.2.3", ">1.2.2").unwrap());
    assert!(CompareVersion::matches_comparator("1.2.3", "<=1.2.3").unwrap());
    assert!(CompareVersion::matches_comparator("1.2.3", "<1.2.4").unwrap());
    assert!(CompareVersion::matches_comparator("1.2.3", ">=1.2.0-alpha.1").unwrap());
    assert!(CompareVersion::matches_comparator("1.2.3", "").is_err());
    assert!(CompareVersion::matches_comparator("1.2.3", "!1.0.0").is_err());
    assert!(CompareVersion::matches_comparator("1.2.3", ">").is_err());
    assert!(CompareVersion::matches_comparator("1.2.3", "<").is_err());
    let all_ops: [&str; 7] = [
        "^1.0.0", "~1.2.0", "=1.2.3", ">=1.2.0", ">1.0.0", "<=1.2.3", "<2.0.0",
    ];
    assert!(CompareVersion::satisfies_all("1.2.3", &all_ops).unwrap());
    assert!(!CompareVersion::satisfies_all("1.2.3", &["^1.3.0"]).unwrap());
    assert!(!CompareVersion::satisfies_all("1.2.3", &["^2.0.0"]).unwrap());
    assert!(!CompareVersion::satisfies_all("1.2.3", &["~1.2.4"]).unwrap());
    assert!(!CompareVersion::satisfies_all("1.2.3", &["~1.3.0"]).unwrap());
    assert!(CompareVersion::satisfies_all("1.2.3", &[">=1.2", ">=1.2.0-alpha.1"]).unwrap());
    assert!(!CompareVersion::satisfies_all("1.2.3", &[">=2.0.0-alpha.1"]).unwrap());
    assert!(CompareVersion::satisfies_all("1.2.3", &["!1.0.0"]).is_err());
    assert!(CompareVersion::satisfies_all("1.2.3", &["=1.bad.0"]).is_err());
}
