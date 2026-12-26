use super::*;

fn sync_tmp_dir(name: &str) -> PathBuf {
    temp_dir().join(format!("ctares_sync_{}_{}", process::id(), name))
}

#[test]
fn test_sync_report_creation() {
    let report: SyncReport = SyncReport::new(
        "1.2.3".to_string(),
        vec![("old".to_string(), "new".to_string())],
        vec![("a".to_string(), "b".to_string())],
        true,
    );
    assert_eq!(report.get_workspace_version(), "1.2.3");
    assert_eq!(report.get_renamed_entries().len(), 1);
    assert_eq!(report.get_versioned_entries().len(), 1);
    assert!(report.get_file_changed());
}

#[test]
fn test_sync_report_clone() {
    let report: SyncReport = SyncReport::new("0.1.0".to_string(), Vec::new(), Vec::new(), false);
    let cloned: SyncReport = report.clone();
    assert_eq!(cloned, report);
}

#[test]
fn test_sync_report_equality() {
    let report_a: SyncReport = SyncReport::new("1.0.0".to_string(), vec![], vec![], false);
    let report_b: SyncReport = SyncReport::new("1.0.0".to_string(), vec![], vec![], false);
    assert_eq!(report_a, report_b);
}

#[test]
fn test_sync_error_display() {
    let error_a: SyncError = SyncError::ManifestParseError;
    assert!(error_a.to_string().contains("Failed to parse"));
    let error_b: SyncError = SyncError::ManifestSerializeError;
    assert!(error_b.to_string().contains("Failed to serialize"));
    let error_c: SyncError = SyncError::WorkspaceVersionMissing("test".to_string());
    assert!(error_c.to_string().contains("workspace.package.version"));
    assert!(error_c.to_string().contains("test"));
    let error_d: SyncError = SyncError::WorkspaceMembersMissing("test".to_string());
    assert!(error_d.to_string().contains("workspace.members"));
    let error_e: SyncError = SyncError::MemberManifestMissing("test".to_string());
    assert!(error_e.to_string().contains("member crate Cargo.toml"));
    let error_f: SyncError = SyncError::MemberNameMissing("test".to_string());
    assert!(error_f.to_string().contains("[package].name"));
}

#[test]
fn test_sync_error_from_io() {
    let io_error: io::Error = io::Error::new(io::ErrorKind::NotFound, "missing");
    let sync_error: SyncError = SyncError::from(io_error);
    assert!(sync_error.to_string().contains("IO error"));
}

#[tokio::test]
async fn test_execute_sync_idempotent_when_already_synced() {
    let tmp_dir: PathBuf = sync_tmp_dir("test_sync_idempotent");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(&tmp_dir).await.unwrap();
    let workspace_manifest: PathBuf = tmp_dir.join("Cargo.toml");
    let member_dir: PathBuf = tmp_dir.join("alpha");
    create_dir_all(&member_dir).await.unwrap();
    let member_manifest: PathBuf = member_dir.join("Cargo.toml");
    let workspace_content: &str = r#"[workspace]
members = ["alpha"]

[workspace.package]
version = "0.1.0"

[workspace.dependencies]
alpha = { path = "alpha", version = "0.1.0" }
"#;
    write(&workspace_manifest, workspace_content).await.unwrap();
    let member_content: &str = r#"[package]
name = "alpha"
version = "0.1.0"
edition = "2024"
"#;
    write(&member_manifest, member_content).await.unwrap();
    let report: SyncReport = SyncRunner::execute_sync(workspace_manifest.to_str().unwrap())
        .await
        .unwrap();
    assert_eq!(report.get_workspace_version(), "0.1.0");
    assert_eq!(report.get_versioned_entries().len(), 0);
    assert_eq!(report.get_renamed_entries().len(), 0);
    assert!(!report.get_file_changed());
    let second_report: SyncReport = SyncRunner::execute_sync(workspace_manifest.to_str().unwrap())
        .await
        .unwrap();
    assert!(!second_report.get_file_changed());
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
}

#[tokio::test]
async fn test_execute_sync_rewrites_version_literal() {
    let tmp_dir: PathBuf = sync_tmp_dir("test_sync_rewrite_version");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(&tmp_dir).await.unwrap();
    let workspace_manifest: PathBuf = tmp_dir.join("Cargo.toml");
    let member_dir: PathBuf = tmp_dir.join("beta");
    create_dir_all(&member_dir).await.unwrap();
    let member_manifest: PathBuf = member_dir.join("Cargo.toml");
    let workspace_content: &str = r#"[workspace]
members = ["beta"]

[workspace.package]
version = "0.2.0"

[workspace.dependencies]
beta = { path = "beta", version = "0.1.5" }
"#;
    write(&workspace_manifest, workspace_content).await.unwrap();
    let member_content: &str = r#"[package]
name = "beta"
version = "0.1.5"
edition = "2024"
"#;
    write(&member_manifest, member_content).await.unwrap();
    let report: SyncReport = SyncRunner::execute_sync(workspace_manifest.to_str().unwrap())
        .await
        .unwrap();
    assert_eq!(report.get_workspace_version(), "0.2.0");
    assert!(report.get_file_changed());
    let updated: String = read_to_string(&workspace_manifest).await.unwrap();
    assert!(updated.contains(r#"beta = { path = "beta", version = "0.2.0" }"#));
    assert!(!updated.contains(r#"version = "0.1.5""#));
    let second_report: SyncReport = SyncRunner::execute_sync(workspace_manifest.to_str().unwrap())
        .await
        .unwrap();
    assert!(!second_report.get_file_changed());
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
}

#[tokio::test]
async fn test_execute_sync_renames_dep_alias_to_match_member_crate_name() {
    let tmp_dir: PathBuf = sync_tmp_dir("test_sync_rename_alias");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(&tmp_dir).await.unwrap();
    let workspace_manifest: PathBuf = tmp_dir.join("Cargo.toml");
    let member_dir: PathBuf = tmp_dir.join("gamma");
    create_dir_all(&member_dir).await.unwrap();
    let member_manifest: PathBuf = member_dir.join("Cargo.toml");
    let workspace_content: &str = r#"[workspace]
members = ["gamma"]

[workspace.package]
version = "0.3.0"

[workspace.dependencies]
stale_alias = { path = "gamma", version = "0.3.0" }
"#;
    write(&workspace_manifest, workspace_content).await.unwrap();
    let member_content: &str = r#"[package]
name = "gamma"
version = "0.3.0"
edition = "2024"
"#;
    write(&member_manifest, member_content).await.unwrap();
    let report: SyncReport = SyncRunner::execute_sync(workspace_manifest.to_str().unwrap())
        .await
        .unwrap();
    assert_eq!(report.get_renamed_entries().len(), 1);
    assert_eq!(report.get_renamed_entries()[0].0, "stale_alias");
    assert_eq!(report.get_renamed_entries()[0].1, "gamma");
    assert!(report.get_file_changed());
    let updated: String = read_to_string(&workspace_manifest).await.unwrap();
    assert!(updated.contains(r#"gamma = { path = "gamma", version = "0.3.0" }"#));
    assert!(!updated.contains("stale_alias"));
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
}

#[tokio::test]
async fn test_execute_sync_handles_multiple_members() {
    let tmp_dir: PathBuf = sync_tmp_dir("test_sync_multiple");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(&tmp_dir).await.unwrap();
    let workspace_manifest: PathBuf = tmp_dir.join("Cargo.toml");
    for member in ["one", "two", "three"] {
        let member_dir: PathBuf = tmp_dir.join(member);
        create_dir_all(&member_dir).await.unwrap();
        let member_content: String = format!(
            r#"[package]
name = "{member}"
version = "0.0.0"
edition = "2024"
"#
        );
        write(&member_dir.join("Cargo.toml"), member_content)
            .await
            .unwrap();
    }
    let workspace_content: &str = r#"[workspace]
members = ["one", "two", "three"]

[workspace.package]
version = "9.9.9"

[workspace.dependencies]
one = { path = "one", version = "0.0.0" }
two = { path = "two", version = "0.0.0" }
three = { path = "three", version = "0.0.0" }
"#;
    write(&workspace_manifest, workspace_content).await.unwrap();
    let report: SyncReport = SyncRunner::execute_sync(workspace_manifest.to_str().unwrap())
        .await
        .unwrap();
    assert_eq!(report.get_workspace_version(), "9.9.9");
    assert_eq!(report.get_versioned_entries().len(), 3);
    let updated: String = read_to_string(&workspace_manifest).await.unwrap();
    for member in ["one", "two", "three"] {
        assert!(
            updated.contains(&format!(
                r#"{member} = {{ path = "{member}", version = "9.9.9" }}"#
            )),
            "expected preserved inline-form workspace.dependencies.{member} entry in:\n{updated}"
        );
    }
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
}

#[tokio::test]
async fn test_execute_sync_errors_on_missing_member_manifest() {
    let tmp_dir: PathBuf = sync_tmp_dir("test_sync_missing_member");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(&tmp_dir).await.unwrap();
    let workspace_manifest: PathBuf = tmp_dir.join("Cargo.toml");
    let workspace_content: &str = r#"[workspace]
members = ["does_not_exist"]

[workspace.package]
version = "1.0.0"
"#;
    write(&workspace_manifest, workspace_content).await.unwrap();
    let result: Result<SyncReport, SyncError> =
        SyncRunner::execute_sync(workspace_manifest.to_str().unwrap()).await;
    assert!(result.is_err());
    match result.unwrap_err() {
        SyncError::MemberManifestMissing(_) => {}
        other => panic!("expected MemberManifestMissing, got {other:?}"),
    }
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
}

#[tokio::test]
async fn test_execute_sync_errors_on_missing_workspace_version() {
    let tmp_dir: PathBuf = sync_tmp_dir("test_sync_no_version");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(&tmp_dir).await.unwrap();
    let workspace_manifest: PathBuf = tmp_dir.join("Cargo.toml");
    let member_dir: PathBuf = tmp_dir.join("inheritor");
    create_dir_all(&member_dir).await.unwrap();
    write(
        &member_dir.join("Cargo.toml"),
        r#"[package]
name = "inheritor"
version.workspace = true
edition = "2024"
"#,
    )
    .await
    .unwrap();
    let workspace_content: &str = r#"[workspace]
members = ["inheritor"]

[workspace.dependencies]
inheritor = { path = "inheritor", version = "0.1.0" }
"#;
    write(&workspace_manifest, workspace_content).await.unwrap();
    let result: Result<SyncReport, SyncError> =
        SyncRunner::execute_sync(workspace_manifest.to_str().unwrap()).await;
    assert!(result.is_err());
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
}

#[tokio::test]
async fn test_execute_sync_heterogeneous_workspace_uses_member_versions() {
    let tmp_dir: PathBuf = sync_tmp_dir("test_sync_heterogeneous");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(&tmp_dir).await.unwrap();
    let workspace_manifest: PathBuf = tmp_dir.join("Cargo.toml");
    for (name, version) in [("alpha", "1.2.1"), ("beta", "0.7.1")] {
        let member_dir: PathBuf = tmp_dir.join(name);
        create_dir_all(&member_dir).await.unwrap();
        write(
            &member_dir.join("Cargo.toml"),
            format!("[package]\nname = \"{name}\"\nversion = \"{version}\"\nedition = \"2024\"\n"),
        )
        .await
        .unwrap();
    }
    let workspace_content: &str = r#"[workspace]
members = ["alpha", "beta"]

[workspace.dependencies]
alpha = { path = "alpha", version = "0.0.0" }
beta = { path = "beta", version = "0.0.0" }
"#;
    write(&workspace_manifest, workspace_content).await.unwrap();
    let report: SyncReport = SyncRunner::execute_sync(workspace_manifest.to_str().unwrap())
        .await
        .unwrap();
    assert!(report.get_file_changed());
    assert_eq!(report.get_versioned_entries().len(), 2);
    let synced: String = read_to_string(&workspace_manifest).await.unwrap();
    assert!(synced.contains("alpha = { path = \"alpha\", version = \"1.2.1\" }"));
    assert!(synced.contains("beta = { path = \"beta\", version = \"0.7.1\" }"));
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
}

#[tokio::test]
async fn test_execute_sync_skips_members_without_dep_entry() {
    let tmp_dir: PathBuf = sync_tmp_dir("test_sync_no_dep");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(&tmp_dir).await.unwrap();
    let workspace_manifest: PathBuf = tmp_dir.join("Cargo.toml");
    let member_dir: PathBuf = tmp_dir.join("solo");
    create_dir_all(&member_dir).await.unwrap();
    write(
        &member_dir.join("Cargo.toml"),
        r#"[package]
name = "solo"
version = "0.0.0"
edition = "2024"
"#,
    )
    .await
    .unwrap();
    let workspace_content: &str = r#"[workspace]
members = ["solo"]

[workspace.package]
version = "0.1.0"
"#;
    write(&workspace_manifest, workspace_content).await.unwrap();
    let report: SyncReport = SyncRunner::execute_sync(workspace_manifest.to_str().unwrap())
        .await
        .unwrap();
    assert!(!report.get_file_changed());
    assert_eq!(report.get_versioned_entries().len(), 0);
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
}

#[tokio::test]
async fn test_execute_sync_preserves_manifest_formatting() {
    let tmp_dir: PathBuf = sync_tmp_dir("test_sync_preserve_format");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(&tmp_dir).await.unwrap();
    let workspace_manifest: PathBuf = tmp_dir.join("Cargo.toml");
    let member_dir: PathBuf = tmp_dir.join("delta");
    create_dir_all(&member_dir).await.unwrap();
    let workspace_content: &str = r#"[workspace]
members = ["delta"]

[workspace.package]
version = "1.0.0"

# comment above workspace.dependencies must survive
[workspace.dependencies]
delta = { path = "delta", version = "0.9.9" }
serde = { version = "1.0.0", features = ["derive"] }

[profile.dev]
opt-level = 3
"#;
    let expected_content: &str = r#"[workspace]
members = ["delta"]

[workspace.package]
version = "1.0.0"

# comment above workspace.dependencies must survive
[workspace.dependencies]
delta = { path = "delta", version = "1.0.0" }
serde = { version = "1.0.0", features = ["derive"] }

[profile.dev]
opt-level = 3
"#;
    write(&workspace_manifest, workspace_content).await.unwrap();
    write(
        &member_dir.join("Cargo.toml"),
        r#"[package]
name = "delta"
version = "0.9.9"
edition = "2024"
"#,
    )
    .await
    .unwrap();
    let report: SyncReport = SyncRunner::execute_sync(workspace_manifest.to_str().unwrap())
        .await
        .unwrap();
    assert!(report.get_file_changed());
    let updated: String = read_to_string(&workspace_manifest).await.unwrap();
    assert_eq!(updated, expected_content);
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
}

#[tokio::test]
async fn test_execute_sync_falls_back_to_package_version() {
    let tmp_dir: PathBuf = sync_tmp_dir("test_sync_package_version_fallback");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(&tmp_dir).await.unwrap();
    let workspace_manifest: PathBuf = tmp_dir.join("Cargo.toml");
    let member_dir: PathBuf = tmp_dir.join("epsilon");
    create_dir_all(&member_dir).await.unwrap();
    let workspace_content: &str = r#"[package]
name = "root"
version = "2.0.0"

[workspace]
members = ["epsilon"]

[workspace.dependencies]
epsilon = { path = "epsilon", version = "1.0.0" }
"#;
    write(&workspace_manifest, workspace_content).await.unwrap();
    write(
        &member_dir.join("Cargo.toml"),
        r#"[package]
name = "epsilon"
version = "1.0.0"
edition = "2024"
"#,
    )
    .await
    .unwrap();
    let report: SyncReport = SyncRunner::execute_sync(workspace_manifest.to_str().unwrap())
        .await
        .unwrap();
    assert_eq!(report.get_workspace_version(), "2.0.0");
    assert!(report.get_file_changed());
    let updated: String = read_to_string(&workspace_manifest).await.unwrap();
    assert!(updated.contains(r#"epsilon = { path = "epsilon", version = "2.0.0" }"#));
    assert!(updated.contains("[package]\nname = \"root\"\nversion = \"2.0.0\""));
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
}

#[tokio::test]
async fn test_execute_sync_error_and_edge_branches() {
    let tmp_dir: PathBuf = sync_tmp_dir("edge_branches");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(&tmp_dir).await.unwrap();
    let bad_root: PathBuf = tmp_dir.join("bad.toml");
    write(&bad_root, "[workspace\nbroken").await.unwrap();
    assert!(matches!(
        SyncRunner::execute_sync(bad_root.to_str().unwrap())
            .await
            .unwrap_err(),
        SyncError::ManifestParseError
    ));
    let no_members: PathBuf = tmp_dir.join("no_members.toml");
    write(&no_members, "[workspace.package]\nversion = \"1.0.0\"\n")
        .await
        .unwrap();
    assert!(matches!(
        SyncRunner::execute_sync(no_members.to_str().unwrap())
            .await
            .unwrap_err(),
        SyncError::WorkspaceMembersMissing(_)
    ));
    let empty_members: PathBuf = tmp_dir.join("empty_members.toml");
    write(
        &empty_members,
        "[workspace]\nmembers = []\n\n[workspace.package]\nversion = \"1.0.0\"\n",
    )
    .await
    .unwrap();
    let empty_rep: SyncReport = SyncRunner::execute_sync(empty_members.to_str().unwrap())
        .await
        .unwrap();
    assert!(!empty_rep.get_file_changed());
    let ws_cases: PathBuf = tmp_dir.join("ws_cases");
    create_dir_all(ws_cases.join("m1")).await.unwrap();
    write(
        ws_cases.join("Cargo.toml"),
        "[workspace]\nmembers = [\"m1\"]\n\n[workspace.dependencies]\nm1 = { path = \"m1\" }\n",
    )
    .await
    .unwrap();
    write(ws_cases.join("m1/Cargo.toml"), "[package\nbad")
        .await
        .unwrap();
    assert!(matches!(
        SyncRunner::execute_sync(ws_cases.join("Cargo.toml").to_str().unwrap())
            .await
            .unwrap_err(),
        SyncError::ManifestParseError
    ));
    write(
        ws_cases.join("m1/Cargo.toml"),
        "[package]\nversion = \"1.0.0\"\n",
    )
    .await
    .unwrap();
    assert!(matches!(
        SyncRunner::execute_sync(ws_cases.join("Cargo.toml").to_str().unwrap())
            .await
            .unwrap_err(),
        SyncError::MemberNameMissing(_)
    ));
    write(ws_cases.join("m1/Cargo.toml"), "[package]\nname = \"m1\"\n")
        .await
        .unwrap();
    assert!(matches!(
        SyncRunner::execute_sync(ws_cases.join("Cargo.toml").to_str().unwrap())
            .await
            .unwrap_err(),
        SyncError::MemberNameMissing(_)
    ));
    write(
        ws_cases.join("m1/Cargo.toml"),
        "[package]\nname = \"m1\"\nversion = \"1.2.3\"\n",
    )
    .await
    .unwrap();
    let inserted_rep: SyncReport =
        SyncRunner::execute_sync(ws_cases.join("Cargo.toml").to_str().unwrap())
            .await
            .unwrap();
    assert!(inserted_rep.get_file_changed());
    let after_insert: String = read_to_string(ws_cases.join("Cargo.toml")).await.unwrap();
    assert!(after_insert.contains("version = \"1.2.3\""));
    let ws_table_ver: PathBuf = tmp_dir.join("ws_table_ver");
    create_dir_all(ws_table_ver.join("m2")).await.unwrap();
    write(
        ws_table_ver.join("Cargo.toml"),
        "[workspace]\nmembers = [\"m2\"]\n\n[workspace.package]\nversion = \"2.0.0\"\n\n[workspace.dependencies.m2]\npath = \"m2\"\n[workspace.dependencies.m2.version]\nfoo = 1\n",
    )
    .await
    .unwrap();
    write(
        ws_table_ver.join("m2/Cargo.toml"),
        "[package]\nname = \"m2\"\nversion = \"2.0.0\"\n",
    )
    .await
    .unwrap();
    let table_rep: SyncReport =
        SyncRunner::execute_sync(ws_table_ver.join("Cargo.toml").to_str().unwrap())
            .await
            .unwrap();
    assert!(table_rep.get_file_changed());
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
}

#[tokio::test]
async fn test_execute_sync_fast_scanner_and_fallback_variants() {
    let tmp_dir: PathBuf = sync_tmp_dir("fast_scanner_variants");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(&tmp_dir).await.unwrap();
    let noop_ws: PathBuf = tmp_dir.join("noop_ws");
    create_dir_all(noop_ws.join("alpha")).await.unwrap();
    create_dir_all(noop_ws.join("beta")).await.unwrap();
    write(
        noop_ws.join("Cargo.toml"),
        "[workspace.package]\nversion = \"3.0.0\" # comment\nexclude = [\n    \"target\",\n]\n\n[workspace] # header comment\nmembers = [\n    \"alpha\", # inline comment\n    \"beta\",\n] # close comment\n\n[workspace.dependencies]\nalpha = { path = \"alpha\", version = \"3.0.0\", features = [\"f1\", \"f2\"] }\nserde = \"1.0\" # ext dep\nother = { version = \"1.0\", features = [\"a\"] }\n",
    )
    .await
    .unwrap();
    write(
        noop_ws.join("alpha/Cargo.toml"),
        "[package]\n# comment\nname = \"alpha\" # name comment\nversion.workspace = true\ndescription = \"\"\"single line triple\"\"\"\n[dependencies]\n",
    )
    .await
    .unwrap();
    write(
        noop_ws.join("beta/Cargo.toml"),
        "[package]\nname = \"beta\"\nversion.workspace = true\n",
    )
    .await
    .unwrap();
    let noop_rep: SyncReport =
        SyncRunner::execute_sync(noop_ws.join("Cargo.toml").to_str().unwrap())
            .await
            .unwrap();
    assert!(!noop_rep.get_file_changed());
    assert_eq!(noop_rep.get_workspace_version(), "3.0.0");
    let root_pkg_noop: PathBuf = tmp_dir.join("root_pkg_noop");
    create_dir_all(root_pkg_noop.join("sub")).await.unwrap();
    write(
        root_pkg_noop.join("Cargo.toml"),
        "[package]\nname = \"root_pkg\"\nversion = \"4.0.0\"\n\n[workspace]\nmembers = [\"sub\"]\n\n[workspace.dependencies]\nroot_pkg = { path = \".\", version = \"4.0.0\" }\nsub = { path = \"sub\", version = \"4.0.0\" }\n",
    )
    .await
    .unwrap();
    write(
        root_pkg_noop.join("sub/Cargo.toml"),
        "[package]\nname = \"sub\"\nversion = \"4.0.0\"\n",
    )
    .await
    .unwrap();
    let root_noop_rep: SyncReport =
        SyncRunner::execute_sync(root_pkg_noop.join("Cargo.toml").to_str().unwrap())
            .await
            .unwrap();
    assert!(!root_noop_rep.get_file_changed());
    let empty_members_ws: PathBuf = tmp_dir.join("empty_members");
    create_dir_all(&empty_members_ws).await.unwrap();
    write(
        empty_members_ws.join("Cargo.toml"),
        "[workspace]\nmembers = []\n\n[workspace.package]\nversion = \"1.0.0\"\n",
    )
    .await
    .unwrap();
    let empty_rep: SyncReport =
        SyncRunner::execute_sync(empty_members_ws.join("Cargo.toml").to_str().unwrap())
            .await
            .unwrap();
    assert!(!empty_rep.get_file_changed());
    let missing_non_dep: PathBuf = tmp_dir.join("missing_non_dep");
    create_dir_all(&missing_non_dep).await.unwrap();
    write(
        missing_non_dep.join("Cargo.toml"),
        "[workspace]\nmembers = [\"ghost\"]\n\n[workspace.package]\nversion = \"1.0.0\"\n",
    )
    .await
    .unwrap();
    assert!(matches!(
        SyncRunner::execute_sync(missing_non_dep.join("Cargo.toml").to_str().unwrap())
            .await
            .unwrap_err(),
        SyncError::MemberManifestMissing(_)
    ));
    let fallback_cases: [(&str, &str); 8] = [
        (
            "esc_member",
            "[workspace]\nmembers = [\"a\\u0031\"]\n[workspace.package]\nversion = \"1.0.0\"\n",
        ),
        (
            "single_quote_member",
            "[workspace]\nmembers = ['a1']\n[workspace.package]\nversion = \"1.0.0\"\n",
        ),
        (
            "multiline_desc_root",
            "[workspace.package]\nversion = \"1.0.0\"\ndescription = \"\"\"\nline1\n\"\"\"\n[workspace]\nmembers = [\"a1\"]\n",
        ),
        (
            "multiline_squote_root",
            "[workspace.package]\nversion = \"1.0.0\"\ndescription = '''\nline1\n'''\n[workspace]\nmembers = [\"a1\"]\n",
        ),
        (
            "esc_dep_inline",
            "[workspace]\nmembers = [\"a1\"]\n[workspace.package]\nversion = \"1.0.0\"\n[workspace.dependencies]\na1 = { path = \"a\\u0031\", version = \"1.0.0\" }\n",
        ),
        (
            "nested_brace_dep",
            "[workspace]\nmembers = [\"a1\"]\n[workspace.package]\nversion = \"1.0.0\"\n[workspace.dependencies]\na1 = { path = \"a1\", version = \"1.0.0\", extra = {} }\n",
        ),
        (
            "non_string_dep_val",
            "[workspace]\nmembers = [\"a1\"]\n[workspace.package]\nversion = \"1.0.0\"\n[workspace.dependencies]\na1 = { path = \"a1\", version = \"1.0.0\" }\nflag = true\n",
        ),
        (
            "multiline_dep_table",
            "[workspace]\nmembers = [\"a1\"]\n[workspace.package]\nversion = \"1.0.0\"\n[workspace.dependencies]\na1 = { path = \"a1\", version = \"1.0.0\" }\n[workspace.dependencies.ext]\nversion = \"1.0\"\n",
        ),
    ];
    for (case_name, root_toml) in fallback_cases {
        let case_dir: PathBuf = tmp_dir.join(case_name);
        create_dir_all(case_dir.join("a1")).await.unwrap();
        write(case_dir.join("Cargo.toml"), root_toml).await.unwrap();
        write(
            case_dir.join("a1/Cargo.toml"),
            "[package]\nname = \"a1\"\nversion = \"1.0.0\"\ndescription = \"\"\"\nmulti\nline\n\"\"\"\n",
        )
        .await
        .unwrap();
        let rep: SyncReport =
            SyncRunner::execute_sync(case_dir.join("Cargo.toml").to_str().unwrap())
                .await
                .unwrap();
        assert!(!rep.get_file_changed(), "case {case_name}");
    }
    let hetero_noop: PathBuf = tmp_dir.join("hetero_noop");
    create_dir_all(hetero_noop.join("h1")).await.unwrap();
    write(
        hetero_noop.join("Cargo.toml"),
        "[workspace]\nmembers = [\"h1\"]\n\n[workspace.dependencies]\nh1 = { path = \"h1\", version = \"2.3.4\" }\n",
    )
    .await
    .unwrap();
    write(
        hetero_noop.join("h1/Cargo.toml"),
        "[package]\nname = \"h1\"\nversion = \"2.3.4\"\n",
    )
    .await
    .unwrap();
    let hetero_rep: SyncReport =
        SyncRunner::execute_sync(hetero_noop.join("Cargo.toml").to_str().unwrap())
            .await
            .unwrap();
    assert!(!hetero_rep.get_file_changed());
    let extra_sync_ws: PathBuf = tmp_dir.join("extra_sync_ws");
    create_dir_all(extra_sync_ws.join("m1")).await.unwrap();
    write(
        extra_sync_ws.join("Cargo.toml"),
        "[workspace.package]\nversion = \"1.0.0\"\nedition = \"2024\"\ndescription = \"hello # world\"\n\n[workspace]\nresolver = \"2\"\nmembers = [\"m1\"]\n\n[workspace.dependencies]\nm1 = { path = \"m1\", version = \"1.0.0\", optional = true, }\n",
    )
    .await
    .unwrap();
    write(
        extra_sync_ws.join("m1/Cargo.toml"),
        "[package]\nname = \"m1\"\nversion = \"1.0.0\"\nexclude = [\n    \"tmp\",\n]\n",
    )
    .await
    .unwrap();
    assert!(
        !SyncRunner::execute_sync(extra_sync_ws.join("Cargo.toml").to_str().unwrap())
            .await
            .unwrap()
            .get_file_changed()
    );
    let esc_name_ws: PathBuf = tmp_dir.join("esc_name_ws");
    create_dir_all(esc_name_ws.join("m1")).await.unwrap();
    write(
        esc_name_ws.join("Cargo.toml"),
        "[workspace]\nmembers = [\"m1\"]\n[workspace.package]\nversion = \"1.0.0\"\n[workspace.dependencies]\nm1 = { path = \"m1\", version = \"1.0.0\" }\n",
    )
    .await
    .unwrap();
    write(
        esc_name_ws.join("m1/Cargo.toml"),
        "[package]\nname = \"m\\u0031\"\nversion = \"1.0.0\"\n",
    )
    .await
    .unwrap();
    assert!(
        !SyncRunner::execute_sync(esc_name_ws.join("Cargo.toml").to_str().unwrap())
            .await
            .unwrap()
            .get_file_changed()
    );
    let slow_empty_ws: PathBuf = tmp_dir.join("slow_empty_ws");
    create_dir_all(&slow_empty_ws).await.unwrap();
    write(
        slow_empty_ws.join("Cargo.toml"),
        "[workspace.package]\nversion = \"1.0.0\"\ndescription = \"\"\"\nmulti\n\"\"\"\n[workspace]\nmembers = []\n",
    )
    .await
    .unwrap();
    assert!(
        !SyncRunner::execute_sync(slow_empty_ws.join("Cargo.toml").to_str().unwrap())
            .await
            .unwrap()
            .get_file_changed()
    );
    let slow_missing_ws: PathBuf = tmp_dir.join("slow_missing_ws");
    create_dir_all(&slow_missing_ws).await.unwrap();
    write(
        slow_missing_ws.join("Cargo.toml"),
        "[workspace.package]\nversion = \"1.0.0\"\ndescription = \"\"\"\nmulti\n\"\"\"\n[workspace]\nmembers = [\"ghost\"]\n",
    )
    .await
    .unwrap();
    assert!(matches!(
        SyncRunner::execute_sync(slow_missing_ws.join("Cargo.toml").to_str().unwrap())
            .await
            .unwrap_err(),
        SyncError::MemberManifestMissing(_)
    ));
    let dir_err_ws: PathBuf = tmp_dir.join("dir_err_ws");
    create_dir_all(dir_err_ws.join("m1/Cargo.toml"))
        .await
        .unwrap();
    write(
        dir_err_ws.join("Cargo.toml"),
        "[workspace]\nmembers = [\"m1\"]\n[workspace.package]\nversion = \"1.0.0\"\n[workspace.dependencies]\nm1 = { path = \"m1\", version = \"1.0.0\" }\n",
    )
    .await
    .unwrap();
    assert!(matches!(
        SyncRunner::execute_sync(dir_err_ws.join("Cargo.toml").to_str().unwrap())
            .await
            .unwrap_err(),
        SyncError::IoError(_)
    ));
    let malformed_roots: [&str; 8] = [
        "[workspace]\nmembers = [\"a\"] extra\n",
        "[workspace]\nmembers = [\"a\n",
        "[workspace]\nmembers = [\n\"a\"\n",
        "[workspace]\nmembers = [\"a\"]\n[workspace.dependencies]\na = { path = \"a\" } }\n",
        "[workspace]\nmembers = [\"a\"]\n[workspace.dependencies]\na = { path = \"a }\n",
        "[workspace]\nmembers = [\"a\"]\n[workspace.dependencies]\na = { features = [\"x\" }\n",
        "[workspace]\nmembers = [\"a\"]\n[workspace.dependencies]\na = {\n path = \"a\"\n}\n",
        "[workspace]\nmembers = [\"a\"]\n[workspace.dependencies]\nnot_a_kv\n",
    ];
    for (idx, bad_toml) in malformed_roots.iter().enumerate() {
        let bad_dir: PathBuf = tmp_dir.join(format!("bad_root_{idx}"));
        create_dir_all(&bad_dir).await.unwrap();
        write(bad_dir.join("Cargo.toml"), bad_toml).await.unwrap();
        let res: Result<SyncReport, SyncError> =
            SyncRunner::execute_sync(bad_dir.join("Cargo.toml").to_str().unwrap()).await;
        assert!(res.is_err(), "bad_root_{idx}");
    }
    let malformed_members: [&str; 2] =
        ["[package]\nname = \"a\" extra\n", "[package]\nname = \"a\n"];
    for (idx, bad_member) in malformed_members.iter().enumerate() {
        let bad_dir: PathBuf = tmp_dir.join(format!("bad_mem_{idx}"));
        create_dir_all(bad_dir.join("a")).await.unwrap();
        write(
            bad_dir.join("Cargo.toml"),
            "[workspace]\nmembers = [\"a\"]\n[workspace.package]\nversion = \"1.0.0\"\n[workspace.dependencies]\na = { path = \"a\", version = \"1.0.0\" }\n",
        )
        .await
        .unwrap();
        write(bad_dir.join("a/Cargo.toml"), bad_member)
            .await
            .unwrap();
        assert!(matches!(
            SyncRunner::execute_sync(bad_dir.join("Cargo.toml").to_str().unwrap())
                .await
                .unwrap_err(),
            SyncError::ManifestParseError
        ));
    }
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
}
