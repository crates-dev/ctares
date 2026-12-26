use super::*;

static NEXT_BIN_TMP_ID: AtomicU64 = AtomicU64::new(0);

async fn make_bin_temp_dir(tag: &str) -> PathBuf {
    let seq: u64 = NEXT_BIN_TMP_ID.fetch_add(1, Ordering::Relaxed);
    let dir: PathBuf = temp_dir().join(format!("crate_cli_bin_{tag}_{}_{seq}", process::id()));
    let _: io::Result<()> = remove_dir_all(&dir).await;
    create_dir_all(&dir).await.unwrap();
    dir
}

#[cfg(unix)]
async fn write_exec_script(path: &Path, body: &str) {
    let mut child: Child = Command::new("/bin/sh")
        .arg("-c")
        .arg("cat > \"$1\" && chmod 755 \"$1\"")
        .arg("sh")
        .arg(path)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(body.as_bytes()).unwrap();
    }
    let status: ExitStatus = child.wait().unwrap();
    assert!(status.success());
}

#[cfg(unix)]
fn build_path_with_prefix(prefix_dir: &Path) -> OsString {
    let existing: OsString = var_os("PATH").unwrap_or_default();
    let mut combined: OsString = OsString::from(prefix_dir.as_os_str());
    if !existing.is_empty() {
        combined.push(":");
        combined.push(existing);
    }
    combined
}

#[test]
fn test_logger_all_levels_and_disabled() {
    Logger::init(LevelFilter::Trace);
    log::trace!("trace-msg");
    log::debug!("debug-msg");
    log::info!("info-msg");
    log::warn!("warn-msg");
    log::error!("error-msg");
    log::logger().flush();
    Logger::init(LevelFilter::Error);
    let muted_record: Record<'_> = Record::builder()
        .args(format_args!("muted"))
        .level(Level::Info)
        .target("crate_cli_test_target")
        .build();
    log::logger().log(&muted_record);
    let target_only_err: Record<'_> = Record::builder()
        .args(format_args!("target-only"))
        .level(Level::Error)
        .target("crate_cli_test_target")
        .build();
    log::logger().log(&target_only_err);
    Logger::init(LevelFilter::Info);
}

#[tokio::test]
async fn test_help_version_and_execute_cli_direct() {
    HelpPrinter::print_help();
    VersionPrinter::print_version();
    let _: Args = Args::parse_args();
    let help_args: Args = Args::parse_args_from(["crate", "--help"]);
    assert_eq!(CliRunner::execute_cli(&help_args).await, 0);
    let ver_args: Args = Args::parse_args_from(["crate", "--version"]);
    assert_eq!(CliRunner::execute_cli(&ver_args).await, 0);
    let root: PathBuf = make_bin_temp_dir("direct").await;
    let missing: String = root
        .join("missing/Cargo.toml")
        .to_string_lossy()
        .into_owned();
    let bump_err: Args = Args::parse_args_from(["crate", "bump", "--manifest-path", &missing]);
    assert_eq!(CliRunner::execute_cli(&bump_err).await, 1);
    let sync_err: Args = Args::parse_args_from(["crate", "sync", "--manifest-path", &missing]);
    assert_eq!(CliRunner::execute_cli(&sync_err).await, 1);
    let pub_err: Args = Args::parse_args_from(["crate", "publish", "--manifest-path", &missing]);
    assert_eq!(CliRunner::execute_cli(&pub_err).await, 1);
    let cov_err: Args = Args::parse_args_from(["crate", "coverage", "--manifest-path", &missing]);
    assert_eq!(CliRunner::execute_cli(&cov_err).await, 1);
    let fmt_err: Args = Args::parse_args_from(["crate", "fmt", "--manifest-path", &missing]);
    assert_eq!(CliRunner::execute_cli(&fmt_err).await, 1);
    let pkg_manifest: PathBuf = root.join("Cargo.toml");
    write(
        &pkg_manifest,
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace]\nmembers = [\"sub\"]\n\n[workspace.package]\nversion = \"0.1.0\"\n\n[workspace.dependencies]\nsub = { path = \"sub\", version = \"0.1.0\" }\n",
    )
    .await
    .unwrap();
    create_dir_all(root.join("sub")).await.unwrap();
    write(
        root.join("sub/Cargo.toml"),
        "[package]\nname = \"sub\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .await
    .unwrap();
    let manifest_str: String = pkg_manifest.to_string_lossy().into_owned();
    let bump_ok: Args =
        Args::parse_args_from(["crate", "bump", "--patch", "--manifest-path", &manifest_str]);
    assert_eq!(CliRunner::execute_cli(&bump_ok).await, 0);
    let sync_ok: Args = Args::parse_args_from(["crate", "sync", "--manifest-path", &manifest_str]);
    assert_eq!(CliRunner::execute_cli(&sync_ok).await, 0);
    let input_json: PathBuf = root.join("in.json");
    write(&input_json, "{\"data\":[]}").await.unwrap();
    let input_str: String = input_json.to_string_lossy().into_owned();
    let cov_ok: Args = Args::parse_args_from([
        "crate",
        "coverage",
        "--manifest-path",
        &manifest_str,
        "--input-json",
        &input_str,
    ]);
    assert_eq!(CliRunner::execute_cli(&cov_ok).await, 0);
    let _: io::Result<()> = remove_dir_all(&root).await;
}

#[cfg(unix)]
#[tokio::test]
async fn test_crate_binary_cli_and_fake_toolchain() {
    let bin: &str = env!("CARGO_BIN_EXE_crate");
    let out_ver: Output = Command::new(bin).arg("--version").output().unwrap();
    assert!(out_ver.status.success());
    let out_help: Output = Command::new(bin).arg("--help").output().unwrap();
    assert!(out_help.status.success());
    let root: PathBuf = make_bin_temp_dir("cli").await;
    let missing_manifest: PathBuf = root.join("does_not_exist/Cargo.toml");
    let out_fail: Output = Command::new(bin)
        .args(["bump", "--manifest-path"])
        .arg(&missing_manifest)
        .output()
        .unwrap();
    assert!(!out_fail.status.success());
    let cov_dir: PathBuf = root.join("cov_ws");
    create_dir_all(cov_dir.join("src")).await.unwrap();
    let cov_manifest: PathBuf = cov_dir.join("Cargo.toml");
    write(
        &cov_manifest,
        "[package]\nname = \"covdemo\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .await
    .unwrap();
    let cov_src: PathBuf = cov_dir.join("src/lib.rs");
    write(&cov_src, "pub fn ok() {}\n").await.unwrap();
    let canon_cov_src: PathBuf = canonicalize(&cov_src).unwrap();
    let fake_cov_bin: PathBuf = root.join("fake_cov_bin");
    create_dir_all(&fake_cov_bin).await.unwrap();
    let fake_cov_cargo: PathBuf = fake_cov_bin.join("cargo");
    let fake_cov_script: String = format!(
        "#!/bin/sh\nOUT=\"\"\nwhile [ $# -gt 0 ]; do\n  if [ \"$1\" = \"--output-path\" ]; then\n    shift\n    OUT=\"$1\"\n  fi\n  shift\ndone\ncat <<'EOF' > \"$OUT\"\n{{\"data\":[{{\"files\":[{{\"filename\":\"{}\",\"segments\":[[1,1,1,true,true,false],[2,1,0,false,false,false]],\"branches\":[]}}],\"functions\":[]}}]}}\nEOF\n",
        canon_cov_src.display()
    );
    write_exec_script(&fake_cov_cargo, &fake_cov_script).await;
    let out_cov_rel: Output = Command::new(bin)
        .current_dir(&cov_dir)
        .env("PATH", build_path_with_prefix(&fake_cov_bin))
        .args([
            "coverage",
            "--manifest-path",
            "Cargo.toml",
            "--raw-json-out",
            "raw_rel.json",
            "--json-out",
            "rep_rel.json",
        ])
        .output()
        .unwrap();
    assert!(out_cov_rel.status.success());
    assert!(cov_dir.join("raw_rel.json").exists());
    assert!(cov_dir.join("rep_rel.json").exists());
    let empty_ws: PathBuf = root.join("empty_ws");
    create_dir_all(&empty_ws).await.unwrap();
    write(
        empty_ws.join("Cargo.toml"),
        "[workspace]\nmembers = []\n\n[workspace.package]\nversion = \"0.1.0\"\n",
    )
    .await
    .unwrap();
    let out_pub_empty: Output = Command::new(bin)
        .current_dir(&empty_ws)
        .args(["publish", "--manifest-path", "Cargo.toml"])
        .output()
        .unwrap();
    assert!(out_pub_empty.status.success());
    let pub_ws: PathBuf = root.join("pub_ws");
    create_dir_all(pub_ws.join("skip_pkg")).await.unwrap();
    create_dir_all(pub_ws.join("ok_pkg")).await.unwrap();
    create_dir_all(pub_ws.join("already_pkg")).await.unwrap();
    write(
        pub_ws.join("Cargo.toml"),
        "[workspace]\nmembers = [\"skip_pkg\", \"ok_pkg\", \"already_pkg\"]\n\n[workspace.package]\nversion = \"1.0.0\"\n\n[workspace.dependencies]\nok_pkg = { path = \"ok_pkg\", version = \"0.9.0\" }\n",
    )
    .await
    .unwrap();
    write(
        pub_ws.join("skip_pkg/Cargo.toml"),
        "[package]\nname = \"skip_pkg\"\nversion = \"1.0.0\"\npublish = false\n",
    )
    .await
    .unwrap();
    write(
        pub_ws.join("ok_pkg/Cargo.toml"),
        "[package]\nname = \"ok_pkg\"\nversion = \"1.0.0\"\n",
    )
    .await
    .unwrap();
    write(
        pub_ws.join("already_pkg/Cargo.toml"),
        "[package]\nname = \"already_pkg\"\nversion = \"1.0.0\"\n",
    )
    .await
    .unwrap();
    let fake_pub_bin: PathBuf = root.join("fake_pub_bin");
    create_dir_all(&fake_pub_bin).await.unwrap();
    write_exec_script(
        &fake_pub_bin.join("cargo"),
        "#!/bin/sh\ncase \"$PWD\" in\n  *already_pkg)\n    echo 'crate already_pkg@1.0.0 already exists on crates.io' >&2\n    exit 101\n    ;;\n  *)\n    exit 0\n    ;;\nesac\n",
    )
    .await;
    let out_pub_ok: Output = Command::new(bin)
        .env("PATH", build_path_with_prefix(&fake_pub_bin))
        .args(["publish", "--manifest-path"])
        .arg(pub_ws.join("Cargo.toml"))
        .output()
        .unwrap();
    assert!(out_pub_ok.status.success());
    let fake_pub_fail_bin: PathBuf = root.join("fake_pub_fail_bin");
    create_dir_all(&fake_pub_fail_bin).await.unwrap();
    write_exec_script(
        &fake_pub_fail_bin.join("cargo"),
        "#!/bin/sh\necho 'registry refused' >&2\nexit 101\n",
    )
    .await;
    let out_pub_fail: Output = Command::new(bin)
        .env("PATH", build_path_with_prefix(&fake_pub_fail_bin))
        .args(["publish", "--max-retries", "0", "--manifest-path"])
        .arg(pub_ws.join("Cargo.toml"))
        .output()
        .unwrap();
    assert!(!out_pub_fail.status.success());
    let fmt_ws: PathBuf = root.join("fmt_ws");
    create_dir_all(fmt_ws.join("src")).await.unwrap();
    write(
        fmt_ws.join("Cargo.toml"),
        "[package]\nname = \"fmtdemo\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .await
    .unwrap();
    write(
        fmt_ws.join("src/lib.rs"),
        "#[derive(Debug, Clone)]\npub struct Demo;\n",
    )
    .await
    .unwrap();
    write(fmt_ws.join("README.md"), "# Title\n").await.unwrap();
    let fake_fmt_ok: PathBuf = root.join("fake_fmt_ok");
    create_dir_all(&fake_fmt_ok).await.unwrap();
    write_exec_script(&fake_fmt_ok.join("cargo-clippy"), "#!/bin/sh\nexit 0\n").await;
    write_exec_script(&fake_fmt_ok.join("cargo"), "#!/bin/sh\nexit 0\n").await;
    let out_fmt_write: Output = Command::new(bin)
        .env("PATH", build_path_with_prefix(&fake_fmt_ok))
        .args(["fmt", "--manifest-path"])
        .arg(fmt_ws.join("Cargo.toml"))
        .output()
        .unwrap();
    assert!(out_fmt_write.status.success());
    let fake_fmt_noisy: PathBuf = root.join("fake_fmt_noisy");
    create_dir_all(&fake_fmt_noisy).await.unwrap();
    write_exec_script(&fake_fmt_noisy.join("cargo-clippy"), "#!/bin/sh\nexit 0\n").await;
    write_exec_script(
        &fake_fmt_noisy.join("cargo"),
        "#!/bin/sh\nprintf 'out line\\n'\nprintf 'err line 1\\n\\nerr line 2\\n' >&2\nexit 0\n",
    )
    .await;
    let out_fmt_noisy: Output = Command::new(bin)
        .current_dir(&fmt_ws)
        .env("PATH", &fake_fmt_noisy)
        .args(["fmt"])
        .output()
        .unwrap();
    assert!(out_fmt_noisy.status.success());
    let fake_fmt_noisy_fail: PathBuf = root.join("fake_fmt_noisy_fail");
    create_dir_all(&fake_fmt_noisy_fail).await.unwrap();
    write_exec_script(
        &fake_fmt_noisy_fail.join("cargo-clippy"),
        "#!/bin/sh\nexit 0\n",
    )
    .await;
    write_exec_script(
        &fake_fmt_noisy_fail.join("cargo"),
        "#!/bin/sh\nprintf 'err fail 1\\n\\nerr fail 2\\n' >&2\nexit 1\n",
    )
    .await;
    let out_fmt_noisy_fail: Output = Command::new(bin)
        .env("PATH", &fake_fmt_noisy_fail)
        .args(["fmt", "--check", "--manifest-path"])
        .arg(fmt_ws.join("Cargo.toml"))
        .output()
        .unwrap();
    assert!(!out_fmt_noisy_fail.status.success());
    let empty_rs_ws: PathBuf = root.join("empty_rs_ws");
    create_dir_all(&empty_rs_ws).await.unwrap();
    write(
        empty_rs_ws.join("Cargo.toml"),
        "[package]\nname = \"emptyrs\"\nversion = \"0.1.0\"\n",
    )
    .await
    .unwrap();
    let out_empty_rs: Output = Command::new(bin)
        .env("PATH", build_path_with_prefix(&fake_fmt_ok))
        .args(["fmt", "--manifest-path"])
        .arg(empty_rs_ws.join("Cargo.toml"))
        .output()
        .unwrap();
    assert!(out_empty_rs.status.success());
    let par_rs_ws: PathBuf = root.join("par_rs_ws");
    create_dir_all(par_rs_ws.join("src/nested")).await.unwrap();
    create_dir_all(par_rs_ws.join("sub/src")).await.unwrap();
    write(
        par_rs_ws.join("Cargo.toml"),
        "[workspace]\nmembers = [\"sub\", \"missing_sub\", 42]\n",
    )
    .await
    .unwrap();
    write(par_rs_ws.join("src/nested/skip.txt"), "not rust\n")
        .await
        .unwrap();
    for idx in 0..24 {
        let body: &str = match idx {
            0 => "#[derive(Debug, Clone)]\npub struct A;\n",
            1 => "#[derive(Clone, Debug)]\npub struct B;\n",
            2 => "#[derive(Debug, , Clone)]\r\npub struct C;\r\n",
            3 => "#[derive(Clone,Debug)]\npub struct D;\n",
            4 => "#[derive(Alpha, alpha)]\npub struct E;\n",
            5 => "#[derive(\u{00C9}lan, Alpha)]\npub struct F;\n",
            6 => "#[derive  (Debug, Clone)]\npub struct G;\n",
            7 => {
                "#[derive()]\n#[derive(unclosed\n#[derive(Clone)x\n#[derive(Clone)\n#[derive(Clone, Debug)]\npub struct H;\n"
            }
            8 => "pub struct Plain;\n",
            9 => "#[derive(a, a)]\npub struct Dup;\n",
            10 => "#[derive(Clone, Debug )]\n\npub struct KeepAfter;\npub const X: usize = 1;\n",
            11 => "#[derive(B, A)]\npub struct LastNoNewline;",
            _ => "#[derive(Debug, Clone)]\npub struct N;\n",
        };
        let target: PathBuf = if idx < 12 {
            par_rs_ws.join(format!("src/nested/f{idx:02}.rs"))
        } else {
            par_rs_ws.join(format!("sub/src/f{idx:02}.rs"))
        };
        write(target, body).await.unwrap();
    }
    symlink(
        par_rs_ws.join("src/nested/f00.rs"),
        par_rs_ws.join("src/nested/sym.rs"),
    )
    .unwrap();
    let out_par_rs: Output = Command::new(bin)
        .env("PATH", build_path_with_prefix(&fake_fmt_ok))
        .args(["fmt", "--manifest-path"])
        .arg(par_rs_ws.join("Cargo.toml"))
        .output()
        .unwrap();
    assert!(out_par_rs.status.success());
    let ws_no_members: PathBuf = root.join("ws_no_members");
    create_dir_all(&ws_no_members).await.unwrap();
    write(ws_no_members.join("Cargo.toml"), "[workspace]\n")
        .await
        .unwrap();
    let out_ws_no_m: Output = Command::new(bin)
        .env("PATH", build_path_with_prefix(&fake_fmt_ok))
        .args(["fmt", "--manifest-path"])
        .arg(ws_no_members.join("Cargo.toml"))
        .output()
        .unwrap();
    assert!(out_ws_no_m.status.success());
    let ws_bad_toml: PathBuf = root.join("ws_bad_toml");
    create_dir_all(&ws_bad_toml).await.unwrap();
    write(ws_bad_toml.join("Cargo.toml"), "[workspace\nbroken")
        .await
        .unwrap();
    let out_ws_bad: Output = Command::new(bin)
        .env("PATH", build_path_with_prefix(&fake_fmt_ok))
        .args(["fmt", "--manifest-path"])
        .arg(ws_bad_toml.join("Cargo.toml"))
        .output()
        .unwrap();
    assert!(out_ws_bad.status.success());
    let unformatted_ws: PathBuf = root.join("unformatted_ws");
    create_dir_all(unformatted_ws.join("src")).await.unwrap();
    write(
        unformatted_ws.join("Cargo.toml"),
        "[package]\nname = \"u\"\nversion = \"0.1.0\"\n",
    )
    .await
    .unwrap();
    write(unformatted_ws.join("README.md"), "#   Messy\n")
        .await
        .unwrap();
    let out_unfmt_write: Output = Command::new(bin)
        .env("PATH", build_path_with_prefix(&fake_fmt_ok))
        .args(["fmt", "--manifest-path"])
        .arg(unformatted_ws.join("Cargo.toml"))
        .output()
        .unwrap();
    assert!(out_unfmt_write.status.success());
    let out_fmt_check: Output = Command::new(bin)
        .env("PATH", build_path_with_prefix(&fake_fmt_ok))
        .args(["fmt", "--check", "--manifest-path"])
        .arg(fmt_ws.join("Cargo.toml"))
        .output()
        .unwrap();
    assert!(out_fmt_check.status.success());
    let fake_fmt_install: PathBuf = root.join("fake_fmt_install");
    create_dir_all(&fake_fmt_install).await.unwrap();
    write_exec_script(&fake_fmt_install.join("rustup"), "#!/bin/sh\nexit 0\n").await;
    write_exec_script(&fake_fmt_install.join("cargo"), "#!/bin/sh\nexit 0\n").await;
    let out_fmt_install: Output = Command::new(bin)
        .env("PATH", &fake_fmt_install)
        .args(["fmt", "--manifest-path"])
        .arg(fmt_ws.join("Cargo.toml"))
        .output()
        .unwrap();
    assert!(out_fmt_install.status.success());
    let fake_fmt_install_fail: PathBuf = root.join("fake_fmt_install_fail");
    create_dir_all(&fake_fmt_install_fail).await.unwrap();
    write_exec_script(&fake_fmt_install_fail.join("rustup"), "#!/bin/sh\nexit 1\n").await;
    write_exec_script(&fake_fmt_install_fail.join("cargo"), "#!/bin/sh\nexit 0\n").await;
    let out_fmt_install_fail: Output = Command::new(bin)
        .env("PATH", &fake_fmt_install_fail)
        .args(["fmt", "--manifest-path"])
        .arg(fmt_ws.join("Cargo.toml"))
        .output()
        .unwrap();
    assert!(!out_fmt_install_fail.status.success());
    let fake_clippy_fail: PathBuf = root.join("fake_clippy_fail");
    create_dir_all(&fake_clippy_fail).await.unwrap();
    write_exec_script(
        &fake_clippy_fail.join("cargo-clippy"),
        "#!/bin/sh\nexit 0\n",
    )
    .await;
    write_exec_script(
        &fake_clippy_fail.join("cargo"),
        "#!/bin/sh\nif [ \"$1\" = \"clippy\" ]; then\n  exit 1\nfi\nexit 0\n",
    )
    .await;
    let out_clippy_fail: Output = Command::new(bin)
        .env("PATH", &fake_clippy_fail)
        .args(["fmt", "--manifest-path"])
        .arg(fmt_ws.join("Cargo.toml"))
        .output()
        .unwrap();
    assert!(!out_clippy_fail.status.success());
    let fake_cargofmt_fail: PathBuf = root.join("fake_cargofmt_fail");
    create_dir_all(&fake_cargofmt_fail).await.unwrap();
    write_exec_script(
        &fake_cargofmt_fail.join("cargo-clippy"),
        "#!/bin/sh\nexit 0\n",
    )
    .await;
    write_exec_script(
        &fake_cargofmt_fail.join("cargo"),
        "#!/bin/sh\nif [ \"$1\" = \"fmt\" ]; then\n  exit 1\nfi\nexit 0\n",
    )
    .await;
    let out_cargofmt_fail: Output = Command::new(bin)
        .env("PATH", &fake_cargofmt_fail)
        .args(["fmt", "--manifest-path"])
        .arg(fmt_ws.join("Cargo.toml"))
        .output()
        .unwrap();
    assert!(!out_cargofmt_fail.status.success());
    let out_cargofmt_check_fail: Output = Command::new(bin)
        .env("PATH", &fake_cargofmt_fail)
        .args(["fmt", "--check", "--manifest-path"])
        .arg(fmt_ws.join("Cargo.toml"))
        .output()
        .unwrap();
    assert!(!out_cargofmt_check_fail.status.success());
    let _: io::Result<()> = remove_dir_all(&root).await;
}

#[cfg(unix)]
#[tokio::test]
async fn test_execute_unified_fmt_and_format_path_with_fake_cargo() {
    if let Ok(ws_dir_str) = var("CRATE_CLI_UNIFIED_FMT_CHILD") {
        let ws_dir: PathBuf = PathBuf::from(ws_dir_str);
        let manifest: PathBuf = ws_dir.join("Cargo.toml");
        let rep_file: UnifiedFmtReport = WorkspaceFormatter::execute_unified_fmt(&manifest, false)
            .await
            .unwrap();
        assert_eq!(rep_file.get_files_scanned(), 3);
        let rep_dir: UnifiedFmtReport = WorkspaceFormatter::execute_unified_fmt(&ws_dir, true)
            .await
            .unwrap();
        assert_eq!(rep_dir.get_files_formatted(), 0);
        let no_cargo: PathBuf = ws_dir.join("no_cargo_sub");
        let rep_no_cargo: UnifiedFmtReport =
            WorkspaceFormatter::execute_unified_fmt(&no_cargo, false)
                .await
                .unwrap();
        assert_eq!(rep_no_cargo.get_files_scanned(), 1);
        WorkspaceFormatter::format_path(&ws_dir).await.unwrap();
        WorkspaceFormatter::format_path(&ws_dir.join("src/lib.rs"))
            .await
            .unwrap();
        let bad_par: PathBuf = ws_dir.join("bad_par");
        let err_res: Result<UnifiedFmtReport, io::Error> =
            WorkspaceFormatter::execute_unified_fmt(&bad_par.join("Cargo.toml"), false).await;
        assert!(err_res.is_err());
        return;
    }
    let root: PathBuf = make_bin_temp_dir("unified_fmt").await;
    let ws: PathBuf = root.join("ws");
    create_dir_all(ws.join("src")).await.unwrap();
    create_dir_all(ws.join("no_cargo_sub")).await.unwrap();
    write(
        ws.join("Cargo.toml"),
        "[package]\nname = \"u\"\nversion = \"0.1.0\"\n",
    )
    .await
    .unwrap();
    write(
        ws.join("src/lib.rs"),
        "#[derive(Debug, Clone)]\npub struct X;\n",
    )
    .await
    .unwrap();
    write(ws.join("no_cargo_sub/a.md"), "#   Sub\n")
        .await
        .unwrap();
    let bad_par: PathBuf = ws.join("bad_par");
    create_dir_all(bad_par.join("src")).await.unwrap();
    write(
        bad_par.join("Cargo.toml"),
        "[package]\nname = \"badpar\"\nversion = \"0.1.0\"\n",
    )
    .await
    .unwrap();
    for idx in 0..22 {
        let p: PathBuf = bad_par.join(format!("src/f{idx:02}.rs"));
        write(&p, "#[derive(Debug, Clone)]\npub struct S;\n")
            .await
            .unwrap();
        if idx == 5 {
            set_permissions(&p, Permissions::from_mode(0o000)).unwrap();
        }
    }
    let fake_bin: PathBuf = root.join("fake_bin");
    create_dir_all(&fake_bin).await.unwrap();
    write_exec_script(&fake_bin.join("cargo"), "#!/bin/sh\nexit 0\n").await;
    let out: Output = Command::new(current_exe().unwrap())
        .args([
            "--exact",
            "bin::r#fn::test_execute_unified_fmt_and_format_path_with_fake_cargo",
        ])
        .env("PATH", build_path_with_prefix(&fake_bin))
        .env("CRATE_CLI_UNIFIED_FMT_CHILD", &ws)
        .output()
        .unwrap();
    let _: io::Result<()> =
        set_permissions(bad_par.join("src/f05.rs"), Permissions::from_mode(0o644));
    assert!(
        out.status.success(),
        "child failed: stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let _: io::Result<()> = remove_dir_all(&root).await;
}

#[cfg(unix)]
#[tokio::test(start_paused = true)]
async fn test_publish_rate_limit_and_backoff_paused_clock() {
    if let Ok(ws_dir_str) = var("CRATE_CLI_PUBLISH_CHILD") {
        Logger::init(LevelFilter::Info);
        let manifest: PathBuf = PathBuf::from(ws_dir_str).join("Cargo.toml");
        let results: Vec<PublishResult> =
            PublishRunner::execute_publish(manifest.to_str().unwrap(), 1)
                .await
                .unwrap();
        assert_eq!(results.len(), 3);
        assert_eq!(results[0].get_package_name(), "rl_ok");
        assert!(results[0].get_success());
        assert_eq!(results[0].get_retries(), 2);
        assert_eq!(results[1].get_package_name(), "norm_retry");
        assert!(results[1].get_success());
        assert_eq!(results[1].get_retries(), 1);
        assert_eq!(results[2].get_package_name(), "rl_exhaust");
        assert!(!results[2].get_success());
        assert_eq!(results[2].get_retries(), 26);
        return;
    }
    let root: PathBuf = make_bin_temp_dir("pub_paused").await;
    let ws_dir: PathBuf = root.join("ws");
    create_dir_all(ws_dir.join("rl_ok")).await.unwrap();
    create_dir_all(ws_dir.join("norm_retry")).await.unwrap();
    create_dir_all(ws_dir.join("rl_exhaust")).await.unwrap();
    write(
        ws_dir.join("Cargo.toml"),
        "[workspace]\nmembers = [\"rl_ok\", \"norm_retry\", \"rl_exhaust\"]\n\n[workspace.package]\nversion = \"1.0.0\"\n",
    )
    .await
    .unwrap();
    for name in ["rl_ok", "norm_retry", "rl_exhaust"] {
        write(
            ws_dir.join(format!("{name}/Cargo.toml")),
            format!("[package]\nname = \"{name}\"\nversion = \"1.0.0\"\n"),
        )
        .await
        .unwrap();
    }
    let fake_bin: PathBuf = root.join("fake_bin");
    create_dir_all(&fake_bin).await.unwrap();
    let state_dir: PathBuf = root.join("state");
    create_dir_all(&state_dir).await.unwrap();
    let script: String = format!(
        "#!/bin/sh\nSTATE=\"{}\"\ncase \"$PWD\" in\n  *rl_ok)\n    F=\"$STATE/rl_ok\"\n    N=0\n    if [ -f \"$F\" ]; then N=$(cat \"$F\"); fi\n    N=$((N + 1))\n    echo \"$N\" > \"$F\"\n    if [ \"$N\" -eq 1 ]; then\n      echo 'status 429 Too Many Requests: Please try again after Tue, 29 Sep 2020 04:55:57 GMT' >&2\n      exit 101\n    elif [ \"$N\" -eq 2 ]; then\n      echo 'status 429 Too Many Requests: no deadline' >&2\n      exit 101\n    fi\n    exit 0\n    ;;\n  *norm_retry)\n    F=\"$STATE/norm_retry\"\n    if [ ! -f \"$F\" ]; then\n      echo 1 > \"$F\"\n      echo 'transient network error' >&2\n      exit 101\n    fi\n    exit 0\n    ;;\n  *rl_exhaust)\n    echo 'status 429 Too Many Requests: Please try again after Tue, 29 Sep 2020 04:55:57 GMT' >&2\n    exit 101\n    ;;\nesac\nexit 0\n",
        state_dir.display()
    );
    write_exec_script(&fake_bin.join("cargo"), &script).await;
    let out: Output = Command::new(current_exe().unwrap())
        .args([
            "--exact",
            "bin::r#fn::test_publish_rate_limit_and_backoff_paused_clock",
        ])
        .env("PATH", build_path_with_prefix(&fake_bin))
        .env("CRATE_CLI_PUBLISH_CHILD", &ws_dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "child failed: stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let _: io::Result<()> = remove_dir_all(&root).await;
}
