use super::*;

fn bump_tmp_dir(name: &str) -> PathBuf {
    temp_dir().join(format!("ctares_bump_{}_{}", process::id(), name))
}

#[test]
fn test_bump_version_type_enum() {
    assert_eq!(BumpVersionType::Patch, BumpVersionType::Patch);
    assert_eq!(BumpVersionType::Minor, BumpVersionType::Minor);
    assert_eq!(BumpVersionType::Major, BumpVersionType::Major);
    assert_eq!(BumpVersionType::Release, BumpVersionType::Release);
    assert_eq!(BumpVersionType::Alpha, BumpVersionType::Alpha);
    assert_eq!(BumpVersionType::Beta, BumpVersionType::Beta);
    assert_eq!(BumpVersionType::Rc, BumpVersionType::Rc);
}

#[test]
fn test_version_struct_creation() {
    let version: Version = Version::new(1, 2, 3, Some("alpha.1".to_string()));
    assert_eq!(version.get_major(), 1);
    assert_eq!(version.get_minor(), 2);
    assert_eq!(version.get_patch(), 3);
    assert_eq!(version.try_get_prerelease().as_deref(), Some("alpha.1"));
}

#[test]
fn test_version_clone() {
    let version: Version = Version::new(1, 2, 3, Some("beta".to_string()));
    let cloned: Version = version.clone();
    assert_eq!(cloned.get_major(), version.get_major());
    assert_eq!(cloned.get_minor(), version.get_minor());
    assert_eq!(cloned.get_patch(), version.get_patch());
    assert_eq!(cloned.try_get_prerelease(), version.try_get_prerelease());
}

#[tokio::test]
async fn test_execute_bump_integration() {
    let tmp_dir: PathBuf = bump_tmp_dir("test_bump");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(&tmp_dir).await.unwrap();
    let manifest_path: PathBuf = tmp_dir.join("Cargo.toml");
    let content: &str = r#"[package]
name = "test-package"
version = "0.1.0"
edition = "2024"
"#;
    write(&manifest_path, content).await.unwrap();
    let result: Result<String, Box<dyn error::Error>> =
        BumpRunner::execute_bump(manifest_path.to_str().unwrap(), &BumpVersionType::Patch).await;
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "0.1.1");
    let updated_content: String = read_to_string(&manifest_path).await.unwrap();
    assert!(updated_content.contains("version = \"0.1.1\""));
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
}

#[tokio::test]
async fn test_execute_bump_minor() {
    let tmp_dir: PathBuf = bump_tmp_dir("test_bump_minor");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(&tmp_dir).await.unwrap();
    let manifest_path: PathBuf = tmp_dir.join("Cargo.toml");
    let content: &str = r#"[package]
name = "test-package"
version = "0.1.0"
edition = "2024"
"#;
    write(&manifest_path, content).await.unwrap();
    let result: Result<String, Box<dyn error::Error>> =
        BumpRunner::execute_bump(manifest_path.to_str().unwrap(), &BumpVersionType::Minor).await;
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "0.2.0");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
}

#[tokio::test]
async fn test_execute_bump_major() {
    let tmp_dir: PathBuf = bump_tmp_dir("test_bump_major");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(&tmp_dir).await.unwrap();
    let manifest_path: PathBuf = tmp_dir.join("Cargo.toml");
    let content: &str = r#"[package]
name = "test-package"
version = "0.1.0"
edition = "2024"
"#;
    write(&manifest_path, content).await.unwrap();
    let result: Result<String, Box<dyn error::Error>> =
        BumpRunner::execute_bump(manifest_path.to_str().unwrap(), &BumpVersionType::Major).await;
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "1.0.0");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
}

#[tokio::test]
async fn test_execute_bump_alpha() {
    let tmp_dir: PathBuf = bump_tmp_dir("test_bump_alpha");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(&tmp_dir).await.unwrap();
    let manifest_path: PathBuf = tmp_dir.join("Cargo.toml");
    let content: &str = r#"[package]
name = "test-package"
version = "0.1.0"
edition = "2024"
"#;
    write(&manifest_path, content).await.unwrap();
    let result: Result<String, Box<dyn error::Error>> =
        BumpRunner::execute_bump(manifest_path.to_str().unwrap(), &BumpVersionType::Alpha).await;
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "0.1.0-alpha");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
}

#[tokio::test]
async fn test_execute_bump_beta() {
    let tmp_dir: PathBuf = bump_tmp_dir("test_bump_beta");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(&tmp_dir).await.unwrap();
    let manifest_path: PathBuf = tmp_dir.join("Cargo.toml");
    let content: &str = r#"[package]
name = "test-package"
version = "0.1.0-alpha.2"
edition = "2024"
"#;
    write(&manifest_path, content).await.unwrap();
    let result: Result<String, Box<dyn error::Error>> =
        BumpRunner::execute_bump(manifest_path.to_str().unwrap(), &BumpVersionType::Beta).await;
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "0.1.0-beta.1");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
}

#[tokio::test]
async fn test_execute_bump_rc() {
    let tmp_dir: PathBuf = bump_tmp_dir("test_bump_rc");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(&tmp_dir).await.unwrap();
    let manifest_path: PathBuf = tmp_dir.join("Cargo.toml");
    let content: &str = r#"[package]
name = "test-package"
version = "0.1.0-beta.1"
edition = "2024"
"#;
    write(&manifest_path, content).await.unwrap();
    let result: Result<String, Box<dyn error::Error>> =
        BumpRunner::execute_bump(manifest_path.to_str().unwrap(), &BumpVersionType::Rc).await;
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "0.1.0-rc.1");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
}

#[tokio::test]
async fn test_execute_bump_release() {
    let tmp_dir: PathBuf = bump_tmp_dir("test_bump_release");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(&tmp_dir).await.unwrap();
    let manifest_path: PathBuf = tmp_dir.join("Cargo.toml");
    let content: &str = r#"[package]
name = "test-package"
version = "0.1.0-alpha"
edition = "2024"
"#;
    write(&manifest_path, content).await.unwrap();
    let result: Result<String, Box<dyn error::Error>> =
        BumpRunner::execute_bump(manifest_path.to_str().unwrap(), &BumpVersionType::Release).await;
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "0.1.0");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
}

#[tokio::test]
async fn test_execute_bump_no_version_field() {
    let tmp_dir: PathBuf = bump_tmp_dir("test_bump_no_version");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(&tmp_dir).await.unwrap();
    let manifest_path: PathBuf = tmp_dir.join("Cargo.toml");
    let content: &str = r#"[package]
name = "test-package"
edition = "2024"
"#;
    write(&manifest_path, content).await.unwrap();
    let result: Result<String, Box<dyn error::Error>> =
        BumpRunner::execute_bump(manifest_path.to_str().unwrap(), &BumpVersionType::Patch).await;
    assert!(result.is_err());
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
}

#[tokio::test]
async fn test_execute_bump_preserves_manifest_formatting() {
    let tmp_dir: PathBuf = bump_tmp_dir("test_bump_preserve_format");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(&tmp_dir).await.unwrap();
    let manifest_path: PathBuf = tmp_dir.join("Cargo.toml");
    let content: &str = r#"[package]
name = "root"
version.workspace = true

[workspace.package]
version = "21.5.2"
edition = "2024"

# comment above workspace.dependencies must survive
[workspace.dependencies]
hyperlane-core = { path = "core", version = "21.5.2" }
serde = { version = "1.0.229", features = ["derive"] }

[profile.dev]
opt-level = 3
"#;
    let expected: &str = r#"[package]
name = "root"
version.workspace = true

[workspace.package]
version = "21.5.3"
edition = "2024"

# comment above workspace.dependencies must survive
[workspace.dependencies]
hyperlane-core = { path = "core", version = "21.5.2" }
serde = { version = "1.0.229", features = ["derive"] }

[profile.dev]
opt-level = 3
"#;
    write(&manifest_path, content).await.unwrap();
    let result: Result<String, Box<dyn error::Error>> =
        BumpRunner::execute_bump(manifest_path.to_str().unwrap(), &BumpVersionType::Patch).await;
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "21.5.3");
    let updated: String = read_to_string(&manifest_path).await.unwrap();
    assert_eq!(updated, expected);
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
}

#[tokio::test]
async fn test_execute_bump_virtual_workspace_members() {
    let tmp_dir: PathBuf = bump_tmp_dir("test_bump_ws_members");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(tmp_dir.join("alpha")).await.unwrap();
    create_dir_all(tmp_dir.join("beta")).await.unwrap();
    let root_content: &str = r#"[workspace]
members = ["alpha", "beta"]

[workspace.dependencies]
beta = { path = "beta", version = "2.3.4" }

serde = { version = "1.0.229", features = ["derive"] }
"#;
    let alpha_content: &str = r#"[package]
name = "alpha"
version = "0.1.0"
edition = "2024"

[dependencies]
beta = { path = "../beta", version = "2.3.4" }

[dev-dependencies]
beta = { path = "../beta" }
"#;
    let beta_content: &str = r#"[package]
name = "beta"
version = "2.3.4"
edition = "2024"
"#;
    let manifest_path: PathBuf = tmp_dir.join("Cargo.toml");
    write(&manifest_path, root_content).await.unwrap();
    write(tmp_dir.join("alpha/Cargo.toml"), alpha_content)
        .await
        .unwrap();
    write(tmp_dir.join("beta/Cargo.toml"), beta_content)
        .await
        .unwrap();
    let result: Result<String, Box<dyn error::Error>> =
        BumpRunner::execute_bump(manifest_path.to_str().unwrap(), &BumpVersionType::Minor).await;
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "2 workspace members");
    let root_updated: String = read_to_string(&manifest_path).await.unwrap();
    assert_eq!(
        root_updated,
        r#"[workspace]
members = ["alpha", "beta"]

[workspace.dependencies]
beta = { path = "beta", version = "2.4.0" }

serde = { version = "1.0.229", features = ["derive"] }
"#
    );
    let alpha_updated: String = read_to_string(tmp_dir.join("alpha/Cargo.toml"))
        .await
        .unwrap();
    assert_eq!(
        alpha_updated,
        r#"[package]
name = "alpha"
version = "0.2.0"
edition = "2024"

[dependencies]
beta = { path = "../beta", version = "2.4.0" }

[dev-dependencies]
beta = { path = "../beta" }
"#
    );
    let beta_updated: String = read_to_string(tmp_dir.join("beta/Cargo.toml"))
        .await
        .unwrap();
    assert_eq!(
        beta_updated,
        r#"[package]
name = "beta"
version = "2.4.0"
edition = "2024"
"#
    );
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
}

#[tokio::test]
async fn test_execute_bump_virtual_workspace_glob_members() {
    let tmp_dir: PathBuf = bump_tmp_dir("test_bump_ws_glob");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(tmp_dir.join("crates/one")).await.unwrap();
    create_dir_all(tmp_dir.join("crates/two")).await.unwrap();
    create_dir_all(tmp_dir.join("crates/notacrate"))
        .await
        .unwrap();
    let root_content: &str = r#"[workspace]
members = ["crates/*"]
"#;
    write(tmp_dir.join("Cargo.toml"), root_content)
        .await
        .unwrap();
    for (member, version) in [("one", "0.1.0"), ("two", "1.2.3")] {
        let content: String = format!(
            "[package]\nname = \"{member}\"\nversion = \"{version}\"\nedition = \"2024\"\n"
        );
        write(tmp_dir.join(format!("crates/{member}/Cargo.toml")), content)
            .await
            .unwrap();
    }
    let result: Result<String, Box<dyn error::Error>> = BumpRunner::execute_bump(
        tmp_dir.join("Cargo.toml").to_str().unwrap(),
        &BumpVersionType::Patch,
    )
    .await;
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "2 workspace members");
    let one: String = read_to_string(tmp_dir.join("crates/one/Cargo.toml"))
        .await
        .unwrap();
    assert!(one.contains("version = \"0.1.1\""));
    let two: String = read_to_string(tmp_dir.join("crates/two/Cargo.toml"))
        .await
        .unwrap();
    assert!(two.contains("version = \"1.2.4\""));
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
}

#[tokio::test]
async fn test_execute_bump_shared_version_monorepo_leaves_members_untouched() {
    let tmp_dir: PathBuf = bump_tmp_dir("test_bump_ws_shared");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(tmp_dir.join("core")).await.unwrap();
    let root_content: &str = r#"[workspace]
members = ["core"]

[workspace.package]
version = "21.7.0"
edition = "2024"
"#;
    let core_content: &str = r#"[package]
name = "core"
version.workspace = true
edition.workspace = true
"#;
    let manifest_path: PathBuf = tmp_dir.join("Cargo.toml");
    write(&manifest_path, root_content).await.unwrap();
    write(tmp_dir.join("core/Cargo.toml"), core_content)
        .await
        .unwrap();
    let result: Result<String, Box<dyn error::Error>> =
        BumpRunner::execute_bump(manifest_path.to_str().unwrap(), &BumpVersionType::Patch).await;
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "21.7.1");
    let core_after: String = read_to_string(tmp_dir.join("core/Cargo.toml"))
        .await
        .unwrap();
    assert_eq!(core_after, core_content);
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
}

#[tokio::test]
async fn test_execute_bump_virtual_workspace_skips_inherited_member() {
    let tmp_dir: PathBuf = bump_tmp_dir("test_bump_ws_skip_inherited");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(tmp_dir.join("a")).await.unwrap();
    create_dir_all(tmp_dir.join("b")).await.unwrap();
    let root_content: &str = r#"[workspace]
members = ["a", "b"]

[workspace.package]
edition = "2024"
"#;
    write(tmp_dir.join("Cargo.toml"), root_content)
        .await
        .unwrap();
    write(
        tmp_dir.join("a/Cargo.toml"),
        "[package]\nname = \"a\"\nversion = \"1.0.0\"\nedition = \"2024\"\n",
    )
    .await
    .unwrap();
    let b_content: &str = "[package]\nname = \"b\"\nversion.workspace = true\nedition = \"2024\"\n";
    write(tmp_dir.join("b/Cargo.toml"), b_content)
        .await
        .unwrap();
    let result: Result<String, Box<dyn error::Error>> = BumpRunner::execute_bump(
        tmp_dir.join("Cargo.toml").to_str().unwrap(),
        &BumpVersionType::Patch,
    )
    .await;
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "1 workspace members");
    let a: String = read_to_string(tmp_dir.join("a/Cargo.toml")).await.unwrap();
    assert!(a.contains("version = \"1.0.1\""));
    let b_after: String = read_to_string(tmp_dir.join("b/Cargo.toml")).await.unwrap();
    assert_eq!(b_after, b_content);
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
}

#[tokio::test]
async fn test_execute_bump_empty_workspace_without_package_errors() {
    let tmp_dir: PathBuf = bump_tmp_dir("test_bump_ws_empty");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(&tmp_dir).await.unwrap();
    let manifest_path: PathBuf = tmp_dir.join("Cargo.toml");
    write(&manifest_path, "[workspace]\nmembers = []\n")
        .await
        .unwrap();
    let result: Result<String, Box<dyn error::Error>> =
        BumpRunner::execute_bump(manifest_path.to_str().unwrap(), &BumpVersionType::Patch).await;
    assert!(result.is_err());
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
}

#[tokio::test]
async fn test_execute_bump_virtual_workspace_prerelease_members() {
    let tmp_dir: PathBuf = bump_tmp_dir("test_bump_ws_prerelease");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(tmp_dir.join("rc")).await.unwrap();
    write(
        tmp_dir.join("Cargo.toml"),
        "[workspace]\nmembers = [\"rc\"]\n",
    )
    .await
    .unwrap();
    write(
        tmp_dir.join("rc/Cargo.toml"),
        "[package]\nname = \"rc\"\nversion = \"0.1.0-alpha.1\"\nedition = \"2024\"\n",
    )
    .await
    .unwrap();
    let result: Result<String, Box<dyn error::Error>> = BumpRunner::execute_bump(
        tmp_dir.join("Cargo.toml").to_str().unwrap(),
        &BumpVersionType::Alpha,
    )
    .await;
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "1 workspace members");
    let rc: String = read_to_string(tmp_dir.join("rc/Cargo.toml")).await.unwrap();
    assert!(rc.contains("version = \"0.1.0-alpha.2\""));
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
}

#[tokio::test]
async fn test_execute_bump_error_and_realign_edge_cases() {
    let tmp_dir: PathBuf = bump_tmp_dir("edge_cases");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(&tmp_dir).await.unwrap();
    let bad_toml: PathBuf = tmp_dir.join("bad.toml");
    write(&bad_toml, "[package\nname =").await.unwrap();
    assert!(
        BumpRunner::execute_bump(bad_toml.to_str().unwrap(), &BumpVersionType::Patch)
            .await
            .is_err()
    );
    let non_str_ver: PathBuf = tmp_dir.join("non_str.toml");
    write(&non_str_ver, "[package]\nname = \"x\"\nversion = 123\n")
        .await
        .unwrap();
    assert!(
        BumpRunner::execute_bump(non_str_ver.to_str().unwrap(), &BumpVersionType::Patch)
            .await
            .is_err()
    );
    let four_part_ver: PathBuf = tmp_dir.join("four_part.toml");
    write(
        &four_part_ver,
        "[package]\nname = \"x\"\nversion = \"1.2.3.4\"\n",
    )
    .await
    .unwrap();
    assert!(
        BumpRunner::execute_bump(four_part_ver.to_str().unwrap(), &BumpVersionType::Patch)
            .await
            .is_err()
    );
    let pre_only: PathBuf = tmp_dir.join("pre_only.toml");
    write(
        &pre_only,
        "[package]\nname = \"x\"\nversion = \"0.1.0-alpha\"\n",
    )
    .await
    .unwrap();
    assert_eq!(
        BumpRunner::execute_bump(pre_only.to_str().unwrap(), &BumpVersionType::Alpha)
            .await
            .unwrap(),
        "0.1.0-alpha.1"
    );
    let ws_missing: PathBuf = tmp_dir.join("ws_missing");
    create_dir_all(&ws_missing).await.unwrap();
    write(
        ws_missing.join("Cargo.toml"),
        "[workspace]\nmembers = [\"nope\"]\n",
    )
    .await
    .unwrap();
    assert!(
        BumpRunner::execute_bump(
            ws_missing.join("Cargo.toml").to_str().unwrap(),
            &BumpVersionType::Patch
        )
        .await
        .is_err()
    );
    let ws_bad_member: PathBuf = tmp_dir.join("ws_bad_member");
    create_dir_all(ws_bad_member.join("m")).await.unwrap();
    write(
        ws_bad_member.join("Cargo.toml"),
        "[workspace]\nmembers = [\"m\"]\n",
    )
    .await
    .unwrap();
    write(ws_bad_member.join("m/Cargo.toml"), "[package\nbroken")
        .await
        .unwrap();
    assert!(
        BumpRunner::execute_bump(
            ws_bad_member.join("Cargo.toml").to_str().unwrap(),
            &BumpVersionType::Patch
        )
        .await
        .is_err()
    );
    write(
        ws_bad_member.join("m/Cargo.toml"),
        "[package]\nname = \"m\"\n",
    )
    .await
    .unwrap();
    assert!(
        BumpRunner::execute_bump(
            ws_bad_member.join("Cargo.toml").to_str().unwrap(),
            &BumpVersionType::Patch
        )
        .await
        .is_err()
    );
    write(
        ws_bad_member.join("m/Cargo.toml"),
        "[package]\nname = \"m\"\nversion = \"bad\"\n",
    )
    .await
    .unwrap();
    assert!(
        BumpRunner::execute_bump(
            ws_bad_member.join("Cargo.toml").to_str().unwrap(),
            &BumpVersionType::Patch
        )
        .await
        .is_err()
    );
    write(
        ws_bad_member.join("m/Cargo.toml"),
        "[package]\nname = \"m\"\nversion.workspace = true\n",
    )
    .await
    .unwrap();
    assert_eq!(
        BumpRunner::execute_bump(
            ws_bad_member.join("Cargo.toml").to_str().unwrap(),
            &BumpVersionType::Patch
        )
        .await
        .unwrap(),
        "0 workspace members"
    );
    let ws_realign: PathBuf = tmp_dir.join("ws_realign");
    create_dir_all(ws_realign.join("crates/a")).await.unwrap();
    create_dir_all(ws_realign.join("crates/b")).await.unwrap();
    create_dir_all(ws_realign.join("unbumped")).await.unwrap();
    write(ws_realign.join("crates/plain.txt"), "not a dir")
        .await
        .unwrap();
    write(
        ws_realign.join("Cargo.toml"),
        "[workspace]\nmembers = [\"missing_glob/*\", \"crates/*\"]\n\n[workspace.dependencies]\next = \"1.0\"\nmissing_dep = { path = \"no_such_dir\", version = \"0.1.0\" }\nunbumped = { path = \"unbumped\", version = \"0.1.0\" }\nalready = { path = \"crates/b\", version = \"1.0.1\" }\n",
    )
    .await
    .unwrap();
    write(
        ws_realign.join("crates/a/Cargo.toml"),
        "[package]\nname = \"a\"\nversion = \"0.1.0\"\n\n[target]\nnon_table = 1\n\n[target.'cfg(unix)'.dependencies]\nb = { path = \"../b\", version = \"1.0.0\" }\n",
    )
    .await
    .unwrap();
    write(
        ws_realign.join("crates/b/Cargo.toml"),
        "[package]\nname = \"b\"\nversion = \"1.0.0\"\n",
    )
    .await
    .unwrap();
    let res: String = BumpRunner::execute_bump(
        ws_realign.join("Cargo.toml").to_str().unwrap(),
        &BumpVersionType::Patch,
    )
    .await
    .unwrap();
    assert_eq!(res, "2 workspace members");
    let a_after: String = read_to_string(ws_realign.join("crates/a/Cargo.toml"))
        .await
        .unwrap();
    assert!(a_after.contains("version = \"1.0.1\""));
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
}

#[tokio::test]
async fn test_execute_bump_workspace_benchmark() {
    let tmp_dir: PathBuf = bump_tmp_dir("test_bump_bench");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(&tmp_dir).await.unwrap();
    let manifest_path: PathBuf = tmp_dir.join("Cargo.toml");
    let mut doc: String = String::from(
        "[workspace.package]\nversion = \"17.15.0\"\nedition = \"2024\"\nlicense = \"MIT\"\n\n[workspace]\nresolver = \"2\"\nmembers = [\n",
    );
    let mut i: usize = 0;
    while i < 36 {
        doc.push_str(&format!("    \"crate-{i:02}\",\n"));
        i += 1;
    }
    doc.push_str("]\n\n[workspace.dependencies]\n");
    let mut j: usize = 0;
    while j < 40 {
        doc.push_str(&format!(
            "dep-{j:02} = {{ version = \"1.0.{j}\", features = [\"full\"] }}\n"
        ));
        j += 1;
    }
    write(&manifest_path, &doc).await.unwrap();
    let path_str: &str = manifest_path.to_str().unwrap();
    let iters: usize = 100;
    let start: Instant = Instant::now();
    let mut last: String = String::new();
    let mut k: usize = 0;
    while k < iters {
        last = BumpRunner::execute_bump(black_box(path_str), &BumpVersionType::Patch)
            .await
            .unwrap();
        k += 1;
    }
    let us: f64 = start.elapsed().as_nanos() as f64 / (iters as f64 * 1_000.0);
    assert_eq!(last, "17.15.100");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    println!("[bench crate-cli] bump_workspace_36={us:.2}us/op");
}

#[tokio::test]
async fn test_fast_bump_manifest_edge_cases_and_fallbacks() {
    let tmp_dir: PathBuf = bump_tmp_dir("test_fast_bump_edges");
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
    create_dir_all(&tmp_dir).await.unwrap();
    let crlf_path: PathBuf = tmp_dir.join("crlf.toml");
    let crlf_doc: &str = "# top\r\n[workspace] # ws\r\nresolver = \"2\"\r\nplain_no_eq\r\n[workspace.package] # wp\r\nversion = \"1.2.3\" # keep\r\n[package]\r\nname = \"demo\"\r\nversion = \"0.1.0\"\r\n";
    write(&crlf_path, crlf_doc).await.unwrap();
    let bumped_crlf: String =
        BumpRunner::execute_bump(crlf_path.to_str().unwrap(), &BumpVersionType::Patch)
            .await
            .unwrap();
    assert_eq!(bumped_crlf, "1.2.4");
    let crlf_after: String = read_to_string(&crlf_path).await.unwrap();
    assert!(crlf_after.contains("version = \"1.2.4\" # keep\r\n"));
    let ml_path: PathBuf = tmp_dir.join("multiline.toml");
    let ml_doc: &str = "[package]\nname = \"ml\"\ndescription = \"\"\"\nline one\nline two\n\"\"\"\nversion = \"0.5.0\"\n";
    write(&ml_path, ml_doc).await.unwrap();
    let bumped_ml: String =
        BumpRunner::execute_bump(ml_path.to_str().unwrap(), &BumpVersionType::Minor)
            .await
            .unwrap();
    assert_eq!(bumped_ml, "0.6.0");
    let ml_ws_path: PathBuf = tmp_dir.join("multiline_ws.toml");
    let ml_ws_doc: &str = "[workspace]\nmembers = []\n\n[workspace.package]\ndescription = \"\"\"\nws one\nws two\n\"\"\"\nversion = \"2.1.0\"\n";
    write(&ml_ws_path, ml_ws_doc).await.unwrap();
    let bumped_ml_ws: String =
        BumpRunner::execute_bump(ml_ws_path.to_str().unwrap(), &BumpVersionType::Patch)
            .await
            .unwrap();
    assert_eq!(bumped_ml_ws, "2.1.1");
    let bad_ver_path: PathBuf = tmp_dir.join("bad_ver.toml");
    write(&bad_ver_path, "[package]\nname = \"b\"\nversion = 123\n")
        .await
        .unwrap();
    assert!(
        BumpRunner::execute_bump(bad_ver_path.to_str().unwrap(), &BumpVersionType::Patch)
            .await
            .is_err()
    );
    let bad_sem_path: PathBuf = tmp_dir.join("bad_sem.toml");
    write(
        &bad_sem_path,
        "[package]\nname = \"b\"\nversion = \"bad\"\n",
    )
    .await
    .unwrap();
    assert!(
        BumpRunner::execute_bump(bad_sem_path.to_str().unwrap(), &BumpVersionType::Patch)
            .await
            .is_err()
    );
    let _: io::Result<()> = remove_dir_all(&tmp_dir).await;
}
