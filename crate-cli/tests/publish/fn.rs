use super::*;

#[test]
fn test_package_creation() {
    let package: Package = Package::new(
        "test-package".to_string(),
        "0.1.0".to_string(),
        PathBuf::from("."),
        vec![],
        true,
    );
    assert_eq!(package.get_name(), "test-package");
    assert_eq!(package.get_version(), "0.1.0");
    assert!(package.get_local_dependencies().is_empty());
}

#[test]
fn test_package_clone() {
    let package: Package = Package::new(
        "test-package".to_string(),
        "0.1.0".to_string(),
        PathBuf::from("."),
        vec!["dep1".to_string()],
        true,
    );
    let cloned: Package = package.clone();
    assert_eq!(cloned.get_name(), package.get_name());
    assert_eq!(cloned.get_version(), package.get_version());
    assert_eq!(cloned.get_local_dependencies().len(), 1);
}

#[test]
fn test_package_equality() {
    let package1: Package = Package::new(
        "test".to_string(),
        "0.1.0".to_string(),
        PathBuf::from("."),
        vec![],
        true,
    );
    let package2: Package = Package::new(
        "test".to_string(),
        "0.1.0".to_string(),
        PathBuf::from("."),
        vec![],
        true,
    );
    assert_eq!(package1, package2);
}

#[test]
fn test_publish_result_success() {
    let result: PublishResult = PublishResult::new("test".to_string(), true, None, 0);
    assert_eq!(result.get_package_name(), "test");
    assert!(result.get_success());
    assert!(result.try_get_error().is_none());
    assert_eq!(result.get_retries(), 0);
}

#[test]
fn test_publish_result_failure() {
    let result: PublishResult = PublishResult::new(
        "test".to_string(),
        false,
        Some("network error".to_string()),
        3,
    );
    assert!(!result.get_success());
    assert_eq!(result.try_get_error().as_deref(), Some("network error"));
    assert_eq!(result.get_retries(), 3);
}

#[test]
fn test_publish_result_clone() {
    let result: PublishResult = PublishResult::new("test".to_string(), true, None, 0);
    let cloned: PublishResult = result.clone();
    assert_eq!(cloned.get_package_name(), result.get_package_name());
    assert_eq!(cloned.get_success(), result.get_success());
    assert_eq!(cloned.try_get_error(), result.try_get_error());
    assert_eq!(cloned.get_retries(), result.get_retries());
}

#[test]
fn test_publish_error_display() {
    let error1: PublishError = PublishError::ManifestParseError;
    assert!(error1.to_string().contains("Failed to parse"));
    let error2: PublishError = PublishError::CircularDependency;
    assert!(error2.to_string().contains("Circular dependency"));
}

#[test]
fn test_publish_error_from_io() {
    let io_error: io::Error = io::Error::new(io::ErrorKind::NotFound, "test");
    let publish_error: PublishError = PublishError::from(io_error);
    assert!(publish_error.to_string().contains("IO error"));
}

async fn create_test_package(base: &Path, name: &str, dependencies: &str) {
    let package_dir: PathBuf = base.join(name);
    let manifest: String = format!(
        "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n{dependencies}"
    );
    fs::create_dir_all(&package_dir).await.unwrap();
    fs::write(package_dir.join("Cargo.toml"), manifest)
        .await
        .unwrap();
}

fn package_names(packages: &[Package]) -> Vec<&str> {
    packages
        .iter()
        .map(|package: &Package| package.get_name().as_str())
        .collect()
}

#[tokio::test]
async fn test_resolve_publish_order_follows_members_order() {
    let temp_dir: PathBuf = temp_dir().join("hyperlane_cli_test_order_members");
    let _cleanup = fs::remove_dir_all(&temp_dir).await;
    fs::create_dir_all(&temp_dir).await.unwrap();
    fs::write(
        temp_dir.join("Cargo.toml"),
        "[workspace]\nmembers = [\"zed\", \"alpha\", \"mid\"]\n",
    )
    .await
    .unwrap();
    for name in ["zed", "alpha", "mid"] {
        create_test_package(&temp_dir, name, "").await;
    }
    let manifest_path: String = temp_dir.join("Cargo.toml").to_string_lossy().to_string();
    let packages: Vec<Package> = PublishRunner::resolve_publish_order(&manifest_path)
        .await
        .unwrap();
    assert_eq!(package_names(&packages), vec!["zed", "alpha", "mid"]);
    let _ = fs::remove_dir_all(&temp_dir).await;
}

#[tokio::test]
async fn test_resolve_publish_order_appends_root_package_last() {
    let temp_dir: PathBuf = temp_dir().join("hyperlane_cli_test_order_root_last");
    let _cleanup = fs::remove_dir_all(&temp_dir).await;
    fs::create_dir_all(&temp_dir).await.unwrap();
    fs::write(
        temp_dir.join("Cargo.toml"),
        "[package]\nname = \"rootpkg\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\nmembers = [\"sub\"]\n",
    )
    .await
    .unwrap();
    create_test_package(&temp_dir, "sub", "").await;
    let manifest_path: String = temp_dir.join("Cargo.toml").to_string_lossy().to_string();
    let packages: Vec<Package> = PublishRunner::resolve_publish_order(&manifest_path)
        .await
        .unwrap();
    assert_eq!(package_names(&packages), vec!["sub", "rootpkg"]);
    let _ = fs::remove_dir_all(&temp_dir).await;
}

#[tokio::test]
async fn test_resolve_publish_order_without_root_package() {
    let temp_dir: PathBuf = temp_dir().join("hyperlane_cli_test_order_virtual");
    let _cleanup = fs::remove_dir_all(&temp_dir).await;
    fs::create_dir_all(&temp_dir).await.unwrap();
    fs::write(
        temp_dir.join("Cargo.toml"),
        "[workspace]\nmembers = [\"one\", \"two\"]\n",
    )
    .await
    .unwrap();
    create_test_package(&temp_dir, "one", "").await;
    create_test_package(&temp_dir, "two", "").await;
    let manifest_path: String = temp_dir.join("Cargo.toml").to_string_lossy().to_string();
    let packages: Vec<Package> = PublishRunner::resolve_publish_order(&manifest_path)
        .await
        .unwrap();
    assert_eq!(package_names(&packages), vec!["one", "two"]);
    let _ = fs::remove_dir_all(&temp_dir).await;
}

#[tokio::test]
async fn test_resolve_publish_order_rejects_dependent_before_dependency() {
    let temp_dir: PathBuf = temp_dir().join("hyperlane_cli_test_order_invalid");
    let _cleanup = fs::remove_dir_all(&temp_dir).await;
    fs::create_dir_all(&temp_dir).await.unwrap();
    fs::write(
        temp_dir.join("Cargo.toml"),
        "[workspace]\nmembers = [\"a\", \"b\"]\n",
    )
    .await
    .unwrap();
    create_test_package(
        &temp_dir,
        "a",
        "\n[dependencies]\nb = { path = \"../b\" }\n",
    )
    .await;
    create_test_package(&temp_dir, "b", "").await;
    let manifest_path: String = temp_dir.join("Cargo.toml").to_string_lossy().to_string();
    let result: Result<Vec<Package>, PublishError> =
        PublishRunner::resolve_publish_order(&manifest_path).await;
    match result {
        Err(PublishError::InvalidPublishOrder(message)) => {
            assert!(message.contains("a depends on b"));
            assert!(message.contains("workspace.members"));
        }
        _ => panic!("expected InvalidPublishOrder"),
    }
    let _ = fs::remove_dir_all(&temp_dir).await;
}

#[tokio::test]
async fn test_resolve_publish_order_accepts_dependency_before_dependent() {
    let temp_dir: PathBuf = temp_dir().join("hyperlane_cli_test_order_valid");
    let _cleanup = fs::remove_dir_all(&temp_dir).await;
    fs::create_dir_all(&temp_dir).await.unwrap();
    fs::write(
        temp_dir.join("Cargo.toml"),
        "[workspace]\nmembers = [\"b\", \"a\"]\n",
    )
    .await
    .unwrap();
    create_test_package(
        &temp_dir,
        "a",
        "\n[dependencies]\nb = { path = \"../b\" }\n",
    )
    .await;
    create_test_package(&temp_dir, "b", "").await;
    let manifest_path: String = temp_dir.join("Cargo.toml").to_string_lossy().to_string();
    let packages: Vec<Package> = PublishRunner::resolve_publish_order(&manifest_path)
        .await
        .unwrap();
    assert_eq!(package_names(&packages), vec!["b", "a"]);
    let _ = fs::remove_dir_all(&temp_dir).await;
}

#[test]
fn test_is_already_published() {
    assert!(PublishRunner::is_already_published(
        "error: crate version `21.6.3` is already published"
    ));
    assert!(PublishRunner::is_already_published(
        "error: the remote server responded with an error (status 403 Forbidden): this crate version has already been uploaded"
    ));
    assert!(PublishRunner::is_already_published(
        "error: crate euv-core@0.26.3 already exists on crates.io index"
    ));
    assert!(!PublishRunner::is_already_published(
        "error: failed to verify project tarball"
    ));
    assert!(!PublishRunner::is_already_published(""));
}

#[test]
fn test_is_already_published_matches_live_cargo_message() {
    let default_registry: &str = "error: failed to publish stripe-pay-core v10.2.2 to registry at https://github.com/rust-lang/crates.io-index\n\nCaused by:\n  crate stripe-pay-core@10.2.2 already exists on crates.io\n";
    assert!(PublishRunner::is_already_published(default_registry));
    let renamed_registry: &str = "error: failed to publish bin-encode-decode v10.2.2 to registry at sparse+https://index.crates.io/\n\nCaused by:\n  crate bin-encode-decode@10.2.2 already exists on registry `crates-io`\n";
    assert!(PublishRunner::is_already_published(renamed_registry));
    assert!(!PublishRunner::is_already_published(
        "error: crates cannot be published to crates.io with dependencies sourced from other registries"
    ));
    assert!(!PublishRunner::is_already_published(
        "error: failed to publish foo v1.0.0 (HTTP 403, banned)"
    ));
}

#[test]
fn test_is_rate_limited() {
    assert!(PublishRunner::is_rate_limited(
        "error: failed to publish stripe-pay-core v10.2.2 to registry at https://crates.io\n\nCaused by:\n  the remote server responded with an error (status 429 Too Many Requests): You have published too many new crates in a short period of time. Please try again after Tue, 29 Sep 2026 04:55:57 GMT and see https://crates.io/docs/rate-limits for more details.\n"
    ));
    assert!(PublishRunner::is_rate_limited(
        "error: (status 429 Too Many Requests): try later"
    ));
    assert!(!PublishRunner::is_rate_limited(
        "error: failed to verify project tarball"
    ));
    assert!(!PublishRunner::is_rate_limited(""));
}

#[test]
fn test_parse_rate_limit_wait_secs_reads_registry_deadline() {
    let stderr: &str = "error: failed to publish stripe-pay-core v10.2.2 to registry at https://crates.io\n\nCaused by:\n  the remote server responded with an error (status 429 Too Many Requests): You have published too many new crates in a short period of time. Please try again after Tue, 29 Sep 2026 04:55:57 GMT and see https://crates.io/docs/rate-limits for more details.\n";
    let wait: u64 = PublishRunner::parse_rate_limit_wait_secs(stderr).unwrap();
    assert!(wait <= 11 * 60);
    assert!(wait >= 30);
}

#[test]
fn test_parse_rate_limit_wait_secs_resolves_the_parsed_deadline() {
    let stderr: &str = "Please try again after Tue, 29 Sep 2026 04:55:57 GMT";
    let wait: u64 = PublishRunner::parse_rate_limit_wait_secs(stderr).unwrap();
    let ceiling: u64 = 5 * 3600 + 30;
    assert!(
        wait <= ceiling,
        "wait {wait}s exceeds the single-wait ceiling, so the deadline was mis-parsed"
    );
}

#[test]
fn test_parse_rate_limit_wait_secs_clamps_a_far_future_deadline() {
    let stderr: &str = "Please try again after Fri, 01 Jan 2027 00:00:00 GMT";
    let wait: u64 = PublishRunner::parse_rate_limit_wait_secs(stderr).unwrap();
    let ceiling: u64 = 5 * 3600 + 30;
    assert!(wait <= ceiling, "wait {wait}s was not clamped");
}

#[test]
fn test_parse_rate_limit_wait_secs_keeps_a_near_deadline_short() {
    let past: u64 = PublishRunner::parse_rate_limit_wait_secs(
        "Please try again after Tue, 29 Sep 2020 04:55:57 GMT",
    )
    .unwrap();
    assert_eq!(
        past, 30,
        "an elapsed deadline must cost only the skew allowance"
    );
}

#[test]
fn test_parse_rate_limit_wait_secs_absent_deadline() {
    assert!(
        PublishRunner::parse_rate_limit_wait_secs("error: status 429 Too Many Requests").is_none()
    );
    assert!(PublishRunner::parse_rate_limit_wait_secs("").is_none());
    assert!(
        PublishRunner::parse_rate_limit_wait_secs("Please try again after not-a-timestamp GMT")
            .is_none()
    );
}

#[test]
fn test_parse_rate_limit_wait_secs_honours_a_parsed_deadline() {
    let readable: u64 = PublishRunner::parse_rate_limit_wait_secs(
        "Please try again after Tue, 29 Sep 2026 04:55:57 GMT",
    )
    .unwrap();
    assert!(readable <= 11 * 60);
}

#[tokio::test]
async fn test_resolve_publish_order_positions_root_before_dependents() {
    let temp_dir: PathBuf = temp_dir().join("crate_cli_test_order_root_middle");
    let _cleanup = fs::remove_dir_all(&temp_dir).await;
    fs::create_dir_all(&temp_dir).await.unwrap();
    fs::write(
        temp_dir.join("Cargo.toml"),
        "[package]\nname = \"facade\"\nversion = \"1.0.0\"\nedition = \"2021\"\n\n[dependencies]\ncore = { path = \"core\" }\n\n[workspace]\nmembers = [\"core\", \"ui\"]\n",
    )
    .await
    .unwrap();
    create_test_package(&temp_dir, "core", "").await;
    create_test_package(
        &temp_dir,
        "ui",
        "\n[dependencies]\nfacade = { path = \"..\" }\n",
    )
    .await;
    let manifest_path: String = temp_dir.join("Cargo.toml").to_string_lossy().to_string();
    let packages: Vec<Package> = PublishRunner::resolve_publish_order(&manifest_path)
        .await
        .unwrap();
    assert_eq!(package_names(&packages), vec!["core", "facade", "ui"]);
    let _ = fs::remove_dir_all(&temp_dir).await;
}

#[tokio::test]
async fn test_resolve_publish_order_root_position_conflict_errors() {
    let temp_dir: PathBuf = temp_dir().join("crate_cli_test_order_root_conflict");
    let _cleanup = fs::remove_dir_all(&temp_dir).await;
    fs::create_dir_all(&temp_dir).await.unwrap();
    fs::write(
        temp_dir.join("Cargo.toml"),
        "[package]\nname = \"facade\"\nversion = \"1.0.0\"\nedition = \"2021\"\n\n[dependencies]\ncore = { path = \"core\" }\n\n[workspace]\nmembers = [\"ui\", \"core\"]\n",
    )
    .await
    .unwrap();
    create_test_package(&temp_dir, "core", "").await;
    create_test_package(
        &temp_dir,
        "ui",
        "\n[dependencies]\nfacade = { path = \"..\" }\n",
    )
    .await;
    let manifest_path: String = temp_dir.join("Cargo.toml").to_string_lossy().to_string();
    let result: Result<Vec<Package>, PublishError> =
        PublishRunner::resolve_publish_order(&manifest_path).await;
    match result {
        Err(PublishError::InvalidPublishOrder(message)) => {
            assert!(message.contains("facade"));
            assert!(message.contains("workspace.members"));
        }
        _ => panic!("expected InvalidPublishOrder"),
    }
    let _ = fs::remove_dir_all(&temp_dir).await;
}

#[tokio::test]
async fn test_resolve_publish_order_resolves_workspace_inherited_version() {
    let temp_dir: PathBuf = temp_dir().join("crate_cli_test_order_inherited_version");
    let _cleanup = fs::remove_dir_all(&temp_dir).await;
    fs::create_dir_all(&temp_dir).await.unwrap();
    fs::write(
        temp_dir.join("Cargo.toml"),
        "[workspace]\nmembers = [\"inherited\"]\n\n[workspace.package]\nversion = \"9.9.9\"\nedition = \"2021\"\n",
    )
    .await
    .unwrap();
    let package_dir: PathBuf = temp_dir.join("inherited");
    fs::create_dir_all(&package_dir).await.unwrap();
    fs::write(
        package_dir.join("Cargo.toml"),
        "[package]\nname = \"inherited\"\nversion.workspace = true\nedition.workspace = true\n",
    )
    .await
    .unwrap();
    let manifest_path: String = temp_dir.join("Cargo.toml").to_string_lossy().to_string();
    let packages: Vec<Package> = PublishRunner::resolve_publish_order(&manifest_path)
        .await
        .unwrap();
    assert_eq!(packages.len(), 1);
    assert_eq!(packages[0].get_version(), "9.9.9");
    let _ = fs::remove_dir_all(&temp_dir).await;
}

#[tokio::test]
async fn test_resolve_publish_order_reads_publish_flag() {
    let temp_dir: PathBuf = temp_dir().join("crate_cli_test_order_publish_flag");
    let _cleanup = fs::remove_dir_all(&temp_dir).await;
    fs::create_dir_all(&temp_dir).await.unwrap();
    fs::write(
        temp_dir.join("Cargo.toml"),
        "[workspace]\nmembers = [\"skipme\", \"shipme\"]\n",
    )
    .await
    .unwrap();
    let skip_dir: PathBuf = temp_dir.join("skipme");
    fs::create_dir_all(&skip_dir).await.unwrap();
    fs::write(
        skip_dir.join("Cargo.toml"),
        "[package]\nname = \"skipme\"\nversion = \"0.1.0\"\nedition = \"2021\"\npublish = false\n",
    )
    .await
    .unwrap();
    create_test_package(&temp_dir, "shipme", "").await;
    let manifest_path: String = temp_dir.join("Cargo.toml").to_string_lossy().to_string();
    let packages: Vec<Package> = PublishRunner::resolve_publish_order(&manifest_path)
        .await
        .unwrap();
    assert_eq!(packages[0].get_name(), "skipme");
    assert!(!packages[0].get_publish());
    assert_eq!(packages[1].get_name(), "shipme");
    assert!(packages[1].get_publish());
    let _ = fs::remove_dir_all(&temp_dir).await;
}

#[tokio::test]
async fn test_resolve_publish_order_ignores_path_only_dev_dependencies() {
    let temp_dir: PathBuf = temp_dir().join("crate_cli_test_order_dev_dep");
    let _cleanup = fs::remove_dir_all(&temp_dir).await;
    fs::create_dir_all(&temp_dir).await.unwrap();
    fs::write(
        temp_dir.join("Cargo.toml"),
        "[package]\nname = \"facade\"\nversion = \"1.0.0\"\nedition = \"2021\"\n\n[dependencies]\ncore = { path = \"core\" }\n\n[workspace]\nmembers = [\"core\", \"macros\"]\n",
    )
    .await
    .unwrap();
    create_test_package(&temp_dir, "core", "").await;
    create_test_package(
        &temp_dir,
        "macros",
        "\n[dev-dependencies]\nfacade = { path = \"../\" }\n",
    )
    .await;
    let manifest_path: String = temp_dir.join("Cargo.toml").to_string_lossy().to_string();
    let packages: Vec<Package> = PublishRunner::resolve_publish_order(&manifest_path)
        .await
        .unwrap();
    assert_eq!(package_names(&packages), vec!["core", "macros", "facade"]);
    let _ = fs::remove_dir_all(&temp_dir).await;
}

#[tokio::test]
async fn test_publish_discovery_errors_globs_and_date_branches() {
    let err_sync: PublishError = PublishError::SyncFailed(SyncError::ManifestParseError);
    assert!(err_sync.to_string().contains("workspace sync failed"));
    let err_ord: PublishError = PublishError::InvalidPublishOrder("bad order".to_owned());
    assert!(err_ord.to_string().contains("bad order"));
    let feb_wait: u64 = PublishRunner::parse_rate_limit_wait_secs(
        "Please try again after Mon, 02, Feb 2020 01:02:03 GMT",
    )
    .unwrap();
    assert_eq!(feb_wait, 30);
    assert!(
        PublishRunner::parse_rate_limit_wait_secs(
            "Please try again after Mon, xx Feb 2020 01:02:03 GMT"
        )
        .is_none()
    );
    assert!(
        PublishRunner::parse_rate_limit_wait_secs(
            "Please try again after Mon, 02 Foo 2020 01:02:03 GMT"
        )
        .is_none()
    );
    let root: PathBuf = temp_dir().join(format!("crate_cli_pub_edges_{}", process::id()));
    let _: io::Result<()> = fs::remove_dir_all(&root).await;
    fs::create_dir_all(&root).await.unwrap();
    let bad_root: PathBuf = root.join("bad.toml");
    fs::write(&bad_root, "[workspace\nbroken").await.unwrap();
    assert!(matches!(
        PublishRunner::resolve_publish_order(bad_root.to_str().unwrap())
            .await
            .unwrap_err(),
        PublishError::ManifestParseError
    ));
    let no_ws: PathBuf = root.join("no_ws");
    fs::create_dir_all(&no_ws).await.unwrap();
    fs::write(
        no_ws.join("Cargo.toml"),
        "[package]\nname = \"solo\"\nversion = \"0.1.0\"\n\n[dependencies]\nserde = \"1.0\"\nwsdep = { workspace = true }\nnotws = { workspace = false }\n\n[build-dependencies]\nbdep = { path = \"../none\" }\n\n[dev-dependencies]\nvdev = { path = \"../none\", version = \"0.1.0\" }\n",
    )
    .await
    .unwrap();
    let solo_pkgs: Vec<Package> =
        PublishRunner::resolve_publish_order(no_ws.join("Cargo.toml").to_str().unwrap())
            .await
            .unwrap();
    assert_eq!(package_names(&solo_pkgs), vec!["solo"]);
    let ws_no_members: PathBuf = root.join("ws_no_members");
    fs::create_dir_all(&ws_no_members).await.unwrap();
    fs::write(ws_no_members.join("Cargo.toml"), "[workspace]\n")
        .await
        .unwrap();
    assert!(
        PublishRunner::resolve_publish_order(ws_no_members.join("Cargo.toml").to_str().unwrap())
            .await
            .unwrap()
            .is_empty()
    );
    let glob_ws: PathBuf = root.join("glob_ws");
    fs::create_dir_all(glob_ws.join("crates/pkg1"))
        .await
        .unwrap();
    fs::create_dir_all(glob_ws.join("crates/empty_dir"))
        .await
        .unwrap();
    fs::write(glob_ws.join("crates/file.txt"), "hello")
        .await
        .unwrap();
    fs::write(
        glob_ws.join("Cargo.toml"),
        "[workspace]\nmembers = [123, \"missing_dir\", \"missing_glob/*\", \"crates/*\"]\n\n[workspace.package]\nversion = \"3.0.0\"\n",
    )
    .await
    .unwrap();
    fs::write(
        glob_ws.join("crates/pkg1/Cargo.toml"),
        "[package]\nname = \"pkg1\"\n",
    )
    .await
    .unwrap();
    let glob_pkgs: Vec<Package> =
        PublishRunner::resolve_publish_order(glob_ws.join("Cargo.toml").to_str().unwrap())
            .await
            .unwrap();
    assert_eq!(glob_pkgs.len(), 1);
    assert_eq!(glob_pkgs[0].get_version(), "3.0.0");
    let bad_member_ws: PathBuf = root.join("bad_member_ws");
    fs::create_dir_all(bad_member_ws.join("m")).await.unwrap();
    fs::write(
        bad_member_ws.join("Cargo.toml"),
        "[workspace]\nmembers = [\"m\"]\n",
    )
    .await
    .unwrap();
    fs::write(bad_member_ws.join("m/Cargo.toml"), "[package\nbad")
        .await
        .unwrap();
    assert!(matches!(
        PublishRunner::resolve_publish_order(bad_member_ws.join("Cargo.toml").to_str().unwrap())
            .await
            .unwrap_err(),
        PublishError::ManifestParseError
    ));
    fs::write(
        bad_member_ws.join("m/Cargo.toml"),
        "[package]\nname = \"m\"\nversion.workspace = false\n",
    )
    .await
    .unwrap();
    assert!(matches!(
        PublishRunner::resolve_publish_order(bad_member_ws.join("Cargo.toml").to_str().unwrap())
            .await
            .unwrap_err(),
        PublishError::ManifestParseError
    ));
    fs::write(
        bad_member_ws.join("m/Cargo.toml"),
        "[package]\nname = \"m\"\n",
    )
    .await
    .unwrap();
    assert!(matches!(
        PublishRunner::resolve_publish_order(bad_member_ws.join("Cargo.toml").to_str().unwrap())
            .await
            .unwrap_err(),
        PublishError::ManifestParseError
    ));
    let root_no_dep_ws: PathBuf = root.join("root_no_dep_ws");
    fs::create_dir_all(&root_no_dep_ws).await.unwrap();
    fs::write(
        root_no_dep_ws.join("Cargo.toml"),
        "[package]\nname = \"rpkg\"\nversion = \"1.0.0\"\n\n[workspace]\nmembers = [\"child\"]\n",
    )
    .await
    .unwrap();
    create_test_package(
        &root_no_dep_ws,
        "child",
        "\n[dependencies]\nrpkg = { path = \"..\" }\n",
    )
    .await;
    let ordered_root: Vec<Package> =
        PublishRunner::resolve_publish_order(root_no_dep_ws.join("Cargo.toml").to_str().unwrap())
            .await
            .unwrap();
    assert_eq!(package_names(&ordered_root), vec!["rpkg", "child"]);
    let _: io::Result<()> = fs::remove_dir_all(&root).await;
}

#[tokio::test]
async fn test_publish_fast_package_manifest_scanner_and_fallbacks() {
    let root: PathBuf = temp_dir().join("crate_cli_test_fast_pkg_scanner");
    let _: io::Result<()> = fs::remove_dir_all(&root).await;
    fs::create_dir_all(&root).await.unwrap();
    let ws: PathBuf = root.join("ws");
    for member in ["a", "b", "c", "d", "e", "f", "g"] {
        fs::create_dir_all(ws.join(member)).await.unwrap();
    }
    fs::write(
        ws.join("Cargo.toml"),
        "[workspace.package]\nversion = \"5.0.0\"\n\n[workspace]\nmembers = [\"a\", \"b\", \"c\", \"d\", \"e\", \"f\", \"g\"]\n",
    )
    .await
    .unwrap();
    fs::write(
        ws.join("a/Cargo.toml"),
        "[package]\n# comment\nname = \"a\"\nversion = { workspace = true }\npublish = true\ndescription = \"\"\"single line\"\"\"\nexclude = [\n    \"tmp\",\n]\n\n[dependencies]\nserde = \"1.0\" # comment\n\n[dev-dependencies]\ntokio = { workspace = true, features = [\"full\"] }\n",
    )
    .await
    .unwrap();
    fs::write(
        ws.join("b/Cargo.toml"),
        "[package]\nname = \"b\"\nversion.workspace = true\n\n[dependencies]\na.workspace = true\n\n[build-dependencies]\na = { path = \"../a\" }\n\n[dev-dependencies]\na = { path = \"../a\", version = \"5.0.0\" }\n",
    )
    .await
    .unwrap();
    fs::write(
        ws.join("c/Cargo.toml"),
        "[package]\nname = \"c\"\nversion = \"5.0.0\"\npublish = []\n\n[dependencies]\na = { path = \"../a\" }\n",
    )
    .await
    .unwrap();
    fs::write(
        ws.join("d/Cargo.toml"),
        "[package]\nname = \"d\"\nversion = \"5.0.0\"\n\n[dependencies.a]\npath = \"../a\"\n",
    )
    .await
    .unwrap();
    fs::write(
        ws.join("e/Cargo.toml"),
        "[package]\nname = \"e\"\nversion = \"5.0.0\"\ndescription = \"\"\"\nmulti\nline\n\"\"\"\n\n[dependencies]\na = { path = \"../a\" }\n",
    )
    .await
    .unwrap();
    fs::write(
        ws.join("f/Cargo.toml"),
        "[package]\nname = \"f\"\nversion = \"5.0.0\"\n\n[dependencies]\na = { path = \"../a\", extra = {} }\n",
    )
    .await
    .unwrap();
    fs::write(
        ws.join("g/Cargo.toml"),
        "[package]\nname = \"g\"\nversion = \"5.0.0\"\n\n[target.'cfg(unix)'.dependencies]\na = { path = \"../a\" }\n",
    )
    .await
    .unwrap();
    let ordered: Vec<Package> =
        PublishRunner::resolve_publish_order(ws.join("Cargo.toml").to_str().unwrap())
            .await
            .unwrap();
    assert_eq!(ordered.len(), 7);
    assert_eq!(ordered[0].get_name(), "a");
    let no_fast_root: PathBuf = root.join("no_fast_root");
    fs::create_dir_all(no_fast_root.join("m1")).await.unwrap();
    fs::write(
        no_fast_root.join("Cargo.toml"),
        "[workspace]\nmembers = ['m1']\n\n[workspace.package]\nversion = \"6.0.0\"\n",
    )
    .await
    .unwrap();
    fs::write(
        no_fast_root.join("m1/Cargo.toml"),
        "[package]\nname = \"m1\"\nversion = \"6.0.0\"\n\n[dependencies]\next = { path = \"../missing\", version = \"1\\u002e0\" }\n",
    )
    .await
    .unwrap();
    let fallback_pkgs: Vec<Package> =
        PublishRunner::resolve_publish_order(no_fast_root.join("Cargo.toml").to_str().unwrap())
            .await
            .unwrap();
    assert_eq!(package_names(&fallback_pkgs), vec!["m1"]);
    let edge_ws: PathBuf = root.join("edge_ws");
    for member in ["a", "b", "p1", "p2", "p3", "p4", "p5", "p6"] {
        fs::create_dir_all(edge_ws.join(member)).await.unwrap();
    }
    fs::write(
        edge_ws.join("Cargo.toml"),
        "[workspace.package]\nversion = \"7.0.0\"\n\n[workspace]\nmembers = [\"a\", \"b\", \"p1\", \"p2\", \"p3\", \"p4\", \"p5\", \"p6\"]\n",
    )
    .await
    .unwrap();
    fs::write(edge_ws.join("a/Cargo.toml"), "[package]\nname = \"a\"\n")
        .await
        .unwrap();
    fs::write(
        edge_ws.join("b/Cargo.toml"),
        "[package]\nname = \"b\"\nversion = \"7.0.0\"\n\n[dependencies]\na = { path = \"../a\", optional = true, }\n\n[dev-dependencies]\na.workspace = true\n",
    )
    .await
    .unwrap();
    fs::write(
        edge_ws.join("p1/Cargo.toml"),
        "[package]\nname = \"p1\"\nversion = \"7.0.0\"\n\n[package.metadata]\nfoo = 1\n",
    )
    .await
    .unwrap();
    fs::write(
        edge_ws.join("p2/Cargo.toml"),
        "[package]\nname = \"p2\"\nversion = \"7.0.0\"\n\n[build-dependencies.a]\npath = \"../a\"\n",
    )
    .await
    .unwrap();
    fs::write(
        edge_ws.join("p3/Cargo.toml"),
        "[package]\nname = \"p3\"\nversion = \"7.0.0\"\n\n[dev-dependencies.a]\npath = \"../a\"\n",
    )
    .await
    .unwrap();
    fs::write(
        edge_ws.join("p4/Cargo.toml"),
        "[package]\nname = \"p4\"\nversion.workspace = true\ndescription = \"\"\"\nmulti\nline\n\"\"\"\n\n[dependencies]\nserde = \"1.0\"\nlog = { version = \"0.4\" }\na = { workspace = true }\n\n[build-dependencies]\na = { path = \"../a\" }\n\n[dev-dependencies]\na = { path = \"../a\" }\nb = { path = \"../b\", version = \"7.0.0\" }\n",
    )
    .await
    .unwrap();
    fs::write(
        edge_ws.join("p5/Cargo.toml"),
        "[package]\nname = \"p5\"\nversion = \"7.0.0\"\n\n[dependencies]\na = { path = \"../a\", workspace = false }\n",
    )
    .await
    .unwrap();
    fs::write(
        edge_ws.join("p6/Cargo.toml"),
        "[package]\nname = \"p6\"\nversion = \"7.0.0\"\n\n[dependencies]\na.workspace = false\n",
    )
    .await
    .unwrap();
    let edge_ordered: Vec<Package> =
        PublishRunner::resolve_publish_order(edge_ws.join("Cargo.toml").to_str().unwrap())
            .await
            .unwrap();
    assert_eq!(edge_ordered.len(), 8);
    let solo_fallback: PathBuf = root.join("solo_fallback");
    fs::create_dir_all(&solo_fallback).await.unwrap();
    fs::write(
        solo_fallback.join("Cargo.toml"),
        "[package]\nname = \"solo_fb\"\nversion = \"1.0.0\"\ndescription = \"\"\"\nmulti\n\"\"\"\n\n[workspace]\n",
    )
    .await
    .unwrap();
    let solo_pkgs: Vec<Package> =
        PublishRunner::resolve_publish_order(solo_fallback.join("Cargo.toml").to_str().unwrap())
            .await
            .unwrap();
    assert_eq!(package_names(&solo_pkgs), vec!["solo_fb"]);
    let solo_no_ws: PathBuf = root.join("solo_no_ws");
    fs::create_dir_all(&solo_no_ws).await.unwrap();
    fs::write(
        solo_no_ws.join("Cargo.toml"),
        "[package]\nname = \"solo_plain\"\nversion = \"1.0.0\"\ndescription = \"\"\"\nmulti\n\"\"\"\n",
    )
    .await
    .unwrap();
    let solo_plain_pkgs: Vec<Package> =
        PublishRunner::resolve_publish_order(solo_no_ws.join("Cargo.toml").to_str().unwrap())
            .await
            .unwrap();
    assert_eq!(package_names(&solo_plain_pkgs), vec!["solo_plain"]);
    let dir_err_pub: PathBuf = root.join("dir_err_pub");
    fs::create_dir_all(dir_err_pub.join("m/Cargo.toml"))
        .await
        .unwrap();
    fs::write(
        dir_err_pub.join("Cargo.toml"),
        "[workspace]\nmembers = [\"m\"]\n",
    )
    .await
    .unwrap();
    assert!(matches!(
        PublishRunner::resolve_publish_order(dir_err_pub.join("Cargo.toml").to_str().unwrap())
            .await
            .unwrap_err(),
        PublishError::IoError(_)
    ));
    let bad_pub_members: [&str; 8] = [
        "[package]\nname = \"m\"\nversion = { workspace = false }\n",
        "[package]\nname = \"m\"\nversion = \"1.0.0\"\n[dependencies]\na = {\n path = \"../a\"\n}\n",
        "[package]\nname = \"m\"\nversion = \"1.0.0\"\n[dependencies]\na = 123\n",
        "[package]\nname = \"m\"\nversion = \"1.0.0\"\n[dependencies]\na = { path = \"../a\" } }\n",
        "[package]\nname = \"m\"\nversion = \"1.0.0\"\n[dependencies]\na = { path = \"../a }\n",
        "[package]\nname = \"m\"\nversion = \"1.0.0\"\n[dependencies]\na = { features = [\"x\" }\n",
        "[package]\nname = \"m\"\nversion = 123\n",
        "[package]\nname = \"m\"\nversion = \"1.0.0\"\n[dependencies]\nnot_a_kv\n",
    ];
    for (idx, bad_mem) in bad_pub_members.iter().enumerate() {
        let bdir: PathBuf = root.join(format!("bad_pub_{idx}"));
        fs::create_dir_all(bdir.join("m")).await.unwrap();
        fs::write(
            bdir.join("Cargo.toml"),
            "[workspace]\nmembers = [\"m\"]\n[workspace.package]\nversion = \"1.0.0\"\n",
        )
        .await
        .unwrap();
        fs::write(bdir.join("m/Cargo.toml"), bad_mem).await.unwrap();
        let res: Result<Vec<Package>, PublishError> =
            PublishRunner::resolve_publish_order(bdir.join("Cargo.toml").to_str().unwrap()).await;
        if idx == 1 || idx == 2 {
            assert!(res.is_ok(), "bad_pub_{idx}");
        } else {
            assert!(res.is_err(), "bad_pub_{idx}");
        }
    }
    let _: io::Result<()> = fs::remove_dir_all(&root).await;
}
