use super::*;

static NEXT_COV_TMP_ID: AtomicU64 = AtomicU64::new(0);

async fn make_cov_temp_dir(tag: &str) -> PathBuf {
    let seq: u64 = NEXT_COV_TMP_ID.fetch_add(1, Ordering::Relaxed);
    let dir: PathBuf = temp_dir().join(format!("crate_cli_cov_{tag}_{}_{seq}", process::id()));
    let _: Result<(), io::Error> = remove_dir_all(&dir).await;
    create_dir_all(&dir).await.unwrap();
    dir
}

#[cfg(unix)]
fn write_exec_script(path: &Path, content: &str) {
    let mut child: Child = Command::new("/bin/sh")
        .arg("-c")
        .arg("cat > \"$1\" && chmod 755 \"$1\"")
        .arg("sh")
        .arg(path)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(content.as_bytes()).unwrap();
    }
    let status: ExitStatus = child.wait().unwrap();
    assert!(status.success());
}

fn sample_export_json(src_file: &str, test_file: &str, excluded_file: &str) -> String {
    serde_json::json!({
        "type": "llvm.coverage.json.export",
        "version": "2.0.1",
        "data": [{
            "files": [
                {
                    "filename": src_file,
                    "segments": [
                        [10, 1, 5, true, true, false],
                        [11, 1, 5, true, false, false],
                        [12, 1, 0, true, true, false],
                        [13, 1, 0, false, false, false]
                    ],
                    "branches": [
                        [10, 5, 10, 20, 4, 0, 0, 0, 4],
                        [10, 5, 10, 20, 0, 0, 0, 0, 4],
                        [11, 5, 11, 20, 2, 3, 0, 0, 4]
                    ]
                },
                {
                    "filename": src_file,
                    "segments": [
                        [10, 1, 0, true, true, false],
                        [11, 1, 2, true, false, false],
                        [12, 1, 0, true, true, false],
                        [13, 1, 0, false, false, false]
                    ],
                    "branches": [
                        [10, 5, 10, 20, 0, 0, 0, 0, 4]
                    ]
                },
                {
                    "filename": test_file,
                    "segments": [
                        [1, 1, 0, true, true, false],
                        [2, 1, 0, false, false, false]
                    ],
                    "branches": [
                        [1, 1, 1, 5, 0, 0, 0, 0, 4]
                    ]
                },
                {
                    "filename": excluded_file,
                    "segments": [
                        [1, 1, 0, true, true, false],
                        [2, 1, 0, false, false, false]
                    ],
                    "branches": []
                }
            ],
            "functions": [
                {
                    "name": "pkg::fn_covered",
                    "count": 5,
                    "filenames": [src_file],
                    "regions": [
                        [10, 1, 11, 10, 5, 0, 0, 0],
                        [11, 1, 11, 10, 3, 0, 0, 0]
                    ]
                },
                {
                    "name": "pkg::fn_covered",
                    "count": 0,
                    "filenames": [src_file],
                    "regions": [
                        [10, 1, 11, 10, 0, 0, 0, 0],
                        [11, 1, 11, 10, 0, 0, 0, 0]
                    ]
                },
                {
                    "name": "pkg::fn_uncovered",
                    "count": 0,
                    "filenames": [src_file],
                    "regions": [
                        [12, 1, 12, 15, 0, 0, 0, 0]
                    ]
                },
                {
                    "name": "pkg::test_helper",
                    "count": 0,
                    "filenames": [test_file],
                    "regions": [
                        [1, 1, 2, 1, 0, 0, 0, 0]
                    ]
                }
            ]
        }]
    })
    .to_string()
}

#[test]
fn test_coverage_options_default_does_not_gate_any_metric() {
    let opts: CoverageOptions = CoverageOptions::default();
    assert_eq!(opts.get_manifest_path(), "Cargo.toml");
    assert_eq!(opts.try_get_line_threshold(), None);
    assert_eq!(opts.try_get_branch_threshold(), None);
    assert_eq!(opts.try_get_region_threshold(), None);
    assert_eq!(opts.try_get_function_threshold(), None);
    assert_eq!(opts.try_get_instantiation_threshold(), None);
    assert_eq!(opts.try_get_inc_line_threshold(), None);
    assert_eq!(opts.try_get_inc_branch_threshold(), None);
    assert_eq!(opts.try_get_inc_region_threshold(), None);
    assert_eq!(opts.try_get_inc_function_threshold(), None);
    assert!(!opts.get_branch());
    assert!(opts.try_get_toolchain().is_none());
    assert!(opts.get_all_features());
    assert!(!opts.get_keep_profraw());
    assert_eq!(opts.try_get_show_missed(), None);
    assert!(opts.try_get_input_json().is_none());
    assert!(opts.try_get_raw_json_out().is_none());
    assert!(opts.try_get_json_out().is_none());
}

#[test]
fn test_parse_coverage_args_passthrough_and_thresholds() {
    let parsed: Args = Args::parse_args_from([
        "crate",
        "cov",
        "--manifest-path",
        "ws/Cargo.toml",
        "--line-threshold",
        "95.5",
        "--branch-threshold=90",
        "--region-threshold",
        "88",
        "--function-threshold=99",
        "--instantiation-threshold",
        "50",
        "--inc-line-threshold",
        "100",
        "--inc-branch-threshold=100",
        "--inc-region-threshold",
        "80",
        "--inc-function-threshold=100",
        "--base-ref",
        "origin/master",
        "--toolchain",
        "nightly",
        "--target-dir",
        "target/cov-custom",
        "-p",
        "pkg-a",
        "--package=pkg-b",
        "--exclude",
        "ignored-dir",
        "--no-all-features",
        "--keep-profraw",
        "--branch",
        "--show-missed",
        "--json-out",
        "out/cov.json",
        "--raw-json-out=out/raw.json",
        "--input-json",
        "in/raw.json",
        "--cargo-arg=--locked",
        "--features",
        "extra",
        "--",
        "--nocapture",
        "--test-threads=1",
    ]);
    assert_eq!(parsed.get_command(), CommandType::Coverage);
    let cov: &CoverageOptions = parsed.get_coverage();
    assert_eq!(cov.get_manifest_path(), "ws/Cargo.toml");
    assert_eq!(cov.try_get_line_threshold(), Some(95.5));
    assert_eq!(cov.try_get_branch_threshold(), Some(90.0));
    assert_eq!(cov.try_get_region_threshold(), Some(88.0));
    assert_eq!(cov.try_get_function_threshold(), Some(99.0));
    assert_eq!(cov.try_get_instantiation_threshold(), Some(50.0));
    assert_eq!(cov.try_get_inc_line_threshold(), Some(100.0));
    assert_eq!(cov.try_get_inc_branch_threshold(), Some(100.0));
    assert_eq!(cov.try_get_inc_region_threshold(), Some(80.0));
    assert_eq!(cov.try_get_inc_function_threshold(), Some(100.0));
    assert_eq!(cov.get_base_ref(), "origin/master");
    assert_eq!(cov.try_get_toolchain().as_deref(), Some("nightly"));
    assert_eq!(
        cov.try_get_target_dir().as_deref(),
        Some(Path::new("target/cov-custom"))
    );
    assert_eq!(
        cov.get_packages(),
        &vec!["pkg-a".to_owned(), "pkg-b".to_owned()]
    );
    assert_eq!(cov.get_excludes(), &vec!["ignored-dir".to_owned()]);
    assert!(!cov.get_all_features());
    assert!(cov.get_keep_profraw());
    assert!(cov.get_branch());
    assert_eq!(cov.try_get_show_missed(), Some(DEFAULT_SHOW_MISSED_FILES));
    assert_eq!(
        cov.try_get_json_out().as_deref(),
        Some(Path::new("out/cov.json"))
    );
    assert_eq!(
        cov.try_get_raw_json_out().as_deref(),
        Some(Path::new("out/raw.json"))
    );
    assert_eq!(
        cov.try_get_input_json().as_deref(),
        Some(Path::new("in/raw.json"))
    );
    assert_eq!(
        cov.get_cargo_args(),
        &vec![
            "--locked".to_owned(),
            "--features".to_owned(),
            "extra".to_owned()
        ]
    );
    assert_eq!(
        cov.get_test_args(),
        &vec!["--nocapture".to_owned(), "--test-threads=1".to_owned()]
    );
}

#[test]
fn test_parse_show_missed_explicit_numeric_and_bare() {
    let bare_end: Args = Args::parse_args_from(["crate", "coverage", "--show-missed"]);
    assert_eq!(
        bare_end.get_coverage().try_get_show_missed(),
        Some(DEFAULT_SHOW_MISSED_FILES)
    );
    let spaced: Args =
        Args::parse_args_from(["crate", "coverage", "--show-missed", "12", "--locked"]);
    assert_eq!(spaced.get_coverage().try_get_show_missed(), Some(12));
    assert_eq!(
        spaced.get_coverage().get_cargo_args(),
        &vec!["--locked".to_owned()]
    );
    let inline: Args = Args::parse_args_from(["crate", "coverage", "--show-missed=7"]);
    assert_eq!(inline.get_coverage().try_get_show_missed(), Some(7));
}

#[test]
fn test_check_metric_threshold_optional_and_exact_100() {
    assert_eq!(
        CoverageRunner::check_metric_threshold(0, 0, 100.0),
        (100.0, true)
    );
    assert!(!CoverageRunner::check_metric_threshold(9999, 10000, 100.0).1);
    assert_eq!(
        CoverageRunner::check_metric_threshold(10000, 10000, 100.0),
        (100.0, true)
    );
    assert_eq!(
        CoverageRunner::check_metric_threshold(95, 100, 95.0),
        (95.0, true)
    );
    assert_eq!(
        CoverageRunner::check_optional_threshold(0, 100, None),
        (0.0, true)
    );
    assert_eq!(
        CoverageRunner::check_optional_threshold(50, 100, Some(50.0)),
        (50.0, true)
    );
    assert_eq!(
        CoverageRunner::check_optional_threshold(49, 100, Some(50.0)),
        (49.0, false)
    );
}

#[tokio::test]
async fn test_parse_unified_diff_lines_handles_hunk_variants() {
    let root: PathBuf = make_cov_temp_dir("diff").await;
    let src_dir: PathBuf = root.join("src");
    create_dir_all(&src_dir).await.unwrap();
    let lib_file: PathBuf = src_dir.join("lib.rs");
    write(&lib_file, "fn a() {}\n").await.unwrap();
    let canon_lib: PathBuf = canonicalize(&lib_file).unwrap();
    let diff: &str = "\
diff --git a/src/lib.rs b/src/lib.rs
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -1,0 +10,3 @@
+line10
+line11
+line12
@@ -20,1 +25 @@
+line25
@@ -30,2 +31,0 @@
";
    let parsed: HashMap<PathBuf, HashSet<usize>> =
        CoverageRunner::parse_unified_diff_lines(&root, diff);
    let lines: &HashSet<usize> = parsed.get(&canon_lib).unwrap();
    assert!(lines.contains(&10));
    assert!(lines.contains(&11));
    assert!(lines.contains(&12));
    assert!(lines.contains(&25));
    assert!(!lines.contains(&31));
    assert_eq!(lines.len(), 4);
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
}

#[tokio::test]
async fn test_evaluate_llvm_cov_export_ungated_and_selective_gates() {
    let root: PathBuf = make_cov_temp_dir("eval").await;
    let src_dir: PathBuf = root.join("pkg/src");
    let test_dir: PathBuf = root.join("pkg/tests");
    let ex_dir: PathBuf = root.join("ignored/src");
    create_dir_all(&src_dir).await.unwrap();
    create_dir_all(&test_dir).await.unwrap();
    create_dir_all(&ex_dir).await.unwrap();
    let src_file: PathBuf = src_dir.join("fn.rs");
    let test_file: PathBuf = test_dir.join("fn.rs");
    let ex_file: PathBuf = ex_dir.join("fn.rs");
    write(&src_file, "fn f() {}\n").await.unwrap();
    write(&test_file, "fn t() {}\n").await.unwrap();
    write(&ex_file, "fn e() {}\n").await.unwrap();
    let canon_root: PathBuf = canonicalize(&root).unwrap();
    let canon_src: PathBuf = canonicalize(&src_file).unwrap();
    let raw_json: String = sample_export_json(
        &canon_src.to_string_lossy(),
        &test_file.to_string_lossy(),
        &ex_file.to_string_lossy(),
    );
    let mut changed: HashMap<PathBuf, HashSet<usize>> = HashMap::new();
    let mut set: HashSet<usize> = HashSet::new();
    set.insert(10);
    set.insert(12);
    changed.insert(canon_src.clone(), set);
    let mut opts_ungated: CoverageOptions = CoverageOptions::default();
    opts_ungated.set_excludes(vec!["ignored".to_owned()]);
    let mut early_changed: HashMap<PathBuf, HashSet<usize>> = HashMap::new();
    let mut early_set: HashSet<usize> = HashSet::new();
    early_set.insert(1);
    early_changed.insert(canon_src, early_set);
    let rep_early: CoverageReport = CoverageRunner::evaluate_llvm_cov_export(
        &canon_root,
        &raw_json,
        &early_changed,
        &opts_ungated,
    )
    .unwrap();
    assert_eq!(rep_early.get_inc_lines().get_total(), 0);
    let rep: CoverageReport =
        CoverageRunner::evaluate_llvm_cov_export(&canon_root, &raw_json, &changed, &opts_ungated)
            .unwrap();
    assert!(rep.get_passed());
    assert!(rep.get_failed_gates().is_empty());
    assert_eq!(rep.get_files().len(), 1);
    assert_eq!(rep.get_full_lines().get_covered(), 2);
    assert_eq!(rep.get_full_lines().get_total(), 3);
    assert_eq!(rep.get_full_branches().get_covered(), 3);
    assert_eq!(rep.get_full_branches().get_total(), 4);
    assert_eq!(rep.get_full_regions().get_covered(), 2);
    assert_eq!(rep.get_full_regions().get_total(), 3);
    assert_eq!(rep.get_full_functions().get_covered(), 1);
    assert_eq!(rep.get_full_functions().get_total(), 2);
    assert_eq!(rep.get_full_instantiations().get_covered(), 1);
    assert_eq!(rep.get_full_instantiations().get_total(), 3);
    assert_eq!(rep.get_inc_lines().get_covered(), 1);
    assert_eq!(rep.get_inc_lines().get_total(), 2);
    assert_eq!(rep.get_inc_branches().get_covered(), 1);
    assert_eq!(rep.get_inc_branches().get_total(), 2);
    assert_eq!(rep.get_inc_regions().get_covered(), 1);
    assert_eq!(rep.get_inc_regions().get_total(), 2);
    assert_eq!(rep.get_inc_functions().get_covered(), 1);
    assert_eq!(rep.get_inc_functions().get_total(), 2);
    let mut opts_line_ok: CoverageOptions = opts_ungated.clone();
    opts_line_ok.set_line_threshold(Some(60.0));
    let rep_ok: CoverageReport =
        CoverageRunner::evaluate_llvm_cov_export(&canon_root, &raw_json, &changed, &opts_line_ok)
            .unwrap();
    assert!(rep_ok.get_passed());
    let mut opts_branch_fail: CoverageOptions = opts_ungated.clone();
    opts_branch_fail.set_branch_threshold(Some(100.0));
    let err: CoverageError = CoverageRunner::evaluate_llvm_cov_export(
        &canon_root,
        &raw_json,
        &changed,
        &opts_branch_fail,
    )
    .unwrap_err();
    match err {
        CoverageError::ThresholdNotMet(failed_rep) => {
            assert!(!failed_rep.get_passed());
            assert_eq!(failed_rep.get_failed_gates().len(), 1);
            assert!(failed_rep.get_failed_gates()[0].contains("full_branches"));
        }
        other => panic!("unexpected error: {other}"),
    }
    let mut opts_multi_fail: CoverageOptions = opts_ungated;
    opts_multi_fail.set_line_threshold(Some(100.0));
    opts_multi_fail.set_region_threshold(Some(100.0));
    opts_multi_fail.set_function_threshold(Some(100.0));
    opts_multi_fail.set_instantiation_threshold(Some(100.0));
    opts_multi_fail.set_inc_line_threshold(Some(100.0));
    opts_multi_fail.set_inc_branch_threshold(Some(100.0));
    opts_multi_fail.set_inc_region_threshold(Some(100.0));
    opts_multi_fail.set_inc_function_threshold(Some(100.0));
    let multi_err: CoverageError = CoverageRunner::evaluate_llvm_cov_export(
        &canon_root,
        &raw_json,
        &changed,
        &opts_multi_fail,
    )
    .unwrap_err();
    match multi_err {
        CoverageError::ThresholdNotMet(failed_rep) => {
            assert_eq!(failed_rep.get_failed_gates().len(), 8);
        }
        other => panic!("unexpected error: {other}"),
    }
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
}

#[tokio::test]
async fn test_build_cargo_llvm_cov_args_modes_and_passthrough() {
    let root: PathBuf = make_cov_temp_dir("args").await;
    let manifest: PathBuf = root.join("Cargo.toml");
    let raw_out: PathBuf = root.join("raw.json");
    let opts_plain: CoverageOptions = CoverageOptions::default();
    let args_plain: Vec<String> =
        CoverageRunner::build_cargo_llvm_cov_args(&manifest, &root, &raw_out, &opts_plain);
    assert_eq!(args_plain[0], "llvm-cov");
    assert!(!args_plain.contains(&"+nightly".to_owned()));
    assert!(!args_plain.contains(&"--branch".to_owned()));
    assert!(args_plain.contains(&"--json".to_owned()));
    assert!(args_plain.contains(&"--tests".to_owned()));
    assert!(args_plain.contains(&"--all-features".to_owned()));
    assert!(args_plain.contains(&"--workspace".to_owned()));
    let mut opts_branch: CoverageOptions = CoverageOptions::default();
    opts_branch.set_branch_threshold(Some(100.0));
    opts_branch.set_packages(vec!["crate-a".to_owned()]);
    opts_branch.set_cargo_args(vec!["--lib".to_owned(), "--locked".to_owned()]);
    opts_branch.set_test_args(vec!["--nocapture".to_owned()]);
    opts_branch.set_keep_profraw(true);
    let args_branch: Vec<String> =
        CoverageRunner::build_cargo_llvm_cov_args(&manifest, &root, &raw_out, &opts_branch);
    assert_eq!(args_branch[0], "+nightly");
    assert_eq!(args_branch[1], "llvm-cov");
    assert!(args_branch.contains(&"--branch".to_owned()));
    assert!(args_branch.contains(&"--no-clean".to_owned()));
    assert!(!args_branch.contains(&"--tests".to_owned()));
    assert!(!args_branch.contains(&"--workspace".to_owned()));
    assert!(args_branch.contains(&"-p".to_owned()));
    assert!(args_branch.contains(&"crate-a".to_owned()));
    assert!(args_branch.contains(&"--locked".to_owned()));
    let sep_pos: usize = args_branch.iter().position(|a: &String| a == "--").unwrap();
    assert_eq!(args_branch[sep_pos + 1], "--nocapture");
    assert!(CoverageRunner::should_apply_dev_profile_overrides(
        &opts_branch
    ));
    let mut opts_rel: CoverageOptions = CoverageOptions::default();
    opts_rel.set_cargo_args(vec!["--release".to_owned()]);
    assert!(!CoverageRunner::should_apply_dev_profile_overrides(
        &opts_rel
    ));
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
}

#[tokio::test]
async fn test_execute_coverage_with_input_json_and_json_out() {
    let root: PathBuf = make_cov_temp_dir("exec_in").await;
    let manifest: PathBuf = root.join("Cargo.toml");
    let src_dir: PathBuf = root.join("src");
    create_dir_all(&src_dir).await.unwrap();
    write(
        &manifest,
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n",
    )
    .await
    .unwrap();
    let src_file: PathBuf = src_dir.join("lib.rs");
    write(&src_file, "pub fn x() {}\n").await.unwrap();
    let canon_src: PathBuf = canonicalize(&src_file).unwrap();
    let input_json: PathBuf = root.join("in.json");
    let json_out: PathBuf = root.join("out/report.json");
    let raw: String = serde_json::json!({
        "data": [{
            "files": [{
                "filename": canon_src.to_string_lossy(),
                "segments": [
                    [1, 1, 2, true, true, false],
                    [2, 1, 0, false, false, false]
                ],
                "branches": [
                    [1, 1, 1, 5, 1, 1, 0, 0, 4]
                ]
            }],
            "functions": [{
                "name": "demo::x",
                "count": 2,
                "filenames": [canon_src.to_string_lossy()],
                "regions": [[1, 1, 1, 14, 2, 0, 0, 0]]
            }]
        }]
    })
    .to_string();
    write(&input_json, raw).await.unwrap();
    let mut opts: CoverageOptions = CoverageOptions::default();
    opts.set_manifest_path(manifest.to_string_lossy().into_owned());
    opts.set_input_json(Some(input_json));
    opts.set_json_out(Some(json_out.clone()));
    opts.set_line_threshold(Some(100.0));
    opts.set_branch_threshold(Some(100.0));
    opts.set_region_threshold(Some(100.0));
    opts.set_function_threshold(Some(100.0));
    let report: CoverageReport = CoverageRunner::execute_coverage(&opts).await.unwrap();
    assert!(report.get_passed());
    assert!(json_out.exists());
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
}

#[cfg(unix)]
#[tokio::test]
async fn test_execute_coverage_invokes_cargo_llvm_cov_and_handles_missing_tool() {
    let root: PathBuf = make_cov_temp_dir("exec_stub").await;
    let manifest: PathBuf = root.join("Cargo.toml");
    let src_dir: PathBuf = root.join("src");
    create_dir_all(&src_dir).await.unwrap();
    write(
        &manifest,
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n",
    )
    .await
    .unwrap();
    let src_file: PathBuf = src_dir.join("lib.rs");
    write(&src_file, "pub fn x() {}\n").await.unwrap();
    let canon_src: PathBuf = canonicalize(&src_file).unwrap();
    let args_log: PathBuf = root.join("cargo_args.txt");
    let stub_ok: PathBuf = root.join("fake_cargo_ok.sh");
    let script_ok: String = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"{}\"\nprintf 'TARGET=%s\\nLLVM_TARGET=%s\\n' \"$CARGO_TARGET_DIR\" \"$CARGO_LLVM_COV_TARGET_DIR\" >> \"{}\"\nOUT=\"\"\nwhile [ $# -gt 0 ]; do\n  if [ \"$1\" = \"--output-path\" ]; then\n    shift\n    OUT=\"$1\"\n  fi\n  shift\ndone\ncat <<'EOF' > \"$OUT\"\n{{\"data\":[{{\"files\":[{{\"filename\":\"{}\",\"segments\":[[1,1,1,true,true,false],[2,1,0,false,false,false]],\"branches\":[[1,1,1,5,1,1,0,0,4]]}}],\"functions\":[{{\"name\":\"demo::x\",\"count\":1,\"filenames\":[\"{}\"],\"regions\":[[1,1,1,14,1,0,0,0]]}}]}}]}}\nEOF\n",
        args_log.display(),
        args_log.display(),
        canon_src.display(),
        canon_src.display()
    );
    write_exec_script(&stub_ok, &script_ok);
    let stub_missing: PathBuf = root.join("fake_cargo_missing.sh");
    write_exec_script(
        &stub_missing,
        "#!/bin/sh\necho 'error: no such command: `llvm-cov`' >&2\nexit 101\n",
    );
    let custom_target: PathBuf = root.join("iso_target");
    let mut opts: CoverageOptions = CoverageOptions::default();
    opts.set_manifest_path(manifest.to_string_lossy().into_owned());
    opts.set_cargo_bin(stub_ok.to_string_lossy().into_owned());
    opts.set_target_dir(Some(custom_target.clone()));
    opts.set_line_threshold(Some(100.0));
    opts.set_branch_threshold(Some(100.0));
    opts.set_cargo_args(vec!["--locked".to_owned()]);
    opts.set_test_args(vec!["--nocapture".to_owned()]);
    let report: CoverageReport = CoverageRunner::execute_coverage(&opts).await.unwrap();
    assert!(report.get_passed());
    let recorded: String = read_to_string(&args_log).await.unwrap();
    assert!(recorded.contains("+nightly"));
    assert!(recorded.contains("llvm-cov"));
    assert!(recorded.contains("--branch"));
    assert!(!recorded.contains("--target-dir"));
    assert!(recorded.contains(&format!("TARGET={}", custom_target.display())));
    assert!(recorded.contains(&format!("LLVM_TARGET={}", custom_target.display())));
    assert!(recorded.contains("--locked"));
    assert!(recorded.contains("--nocapture"));
    opts.set_cargo_bin(stub_missing.to_string_lossy().into_owned());
    let err: CoverageError = CoverageRunner::execute_coverage(&opts).await.unwrap_err();
    assert!(matches!(err, CoverageError::MissingCoverageTool(_)));
    assert!(format!("{err}").contains("cargo-llvm-cov"));
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
}

#[tokio::test]
async fn test_coverage_error_display_diff_segments_args_and_git_branches() {
    let io_err: CoverageError = CoverageError::from(io::Error::other("disk"));
    assert!(io_err.to_string().contains("coverage I/O error"));
    let cargo_err: CoverageError = CoverageError::CargoCoverageFailed("boom".to_owned());
    assert!(cargo_err.to_string().contains("cargo llvm-cov failed"));
    let git_err: CoverageError = CoverageError::GitDiffFailed("bad ref".to_owned());
    assert!(git_err.to_string().contains("git diff failed"));
    let parse_err: CoverageError = CoverageError::ReportParseFailed("bad json".to_owned());
    assert!(parse_err.to_string().contains("failed to parse"));
    let root: PathBuf = make_cov_temp_dir("cov_edges").await;
    let canon_root: PathBuf = canonicalize(&root).unwrap();
    let bad_diff: &str = "@@ -1 +2 @@\n+++ b/src/a.rs\n@@ -1 @@\n@@ -1 +bad @@\n@@ -1 +5,bad @@\n";
    let parsed_diff: HashMap<PathBuf, HashSet<usize>> =
        CoverageRunner::parse_unified_diff_lines(&canon_root, bad_diff);
    assert!(parsed_diff.is_empty());
    let mut prof_opts: CoverageOptions = CoverageOptions::default();
    prof_opts.set_cargo_args(vec!["--profile".to_owned(), "dev".to_owned()]);
    assert!(!CoverageRunner::should_apply_dev_profile_overrides(
        &prof_opts
    ));
    prof_opts.set_cargo_args(vec!["--profile=custom".to_owned()]);
    assert!(!CoverageRunner::should_apply_dev_profile_overrides(
        &prof_opts
    ));
    let invalid_eval: CoverageError = CoverageRunner::evaluate_llvm_cov_export(
        &canon_root,
        "not json",
        &HashMap::new(),
        &CoverageOptions::default(),
    )
    .unwrap_err();
    assert!(matches!(invalid_eval, CoverageError::ReportParseFailed(_)));
    let a_rs: PathBuf = canon_root.join("pkg_a/src/a.rs");
    let b_rs: PathBuf = canon_root.join("pkg_b/src/b.rs");
    let c_rs: PathBuf = canon_root.join("pkg_c/src/c.rs");
    let d_rs: PathBuf = canon_root.join("pkg_d/src/d.rs");
    let non_rs: PathBuf = canon_root.join("pkg_a/src/readme.txt");
    let top_tests: PathBuf = canon_root.join("tests/top.rs");
    let suffix_tests: PathBuf = canon_root.join("pkg_a/src/tests.rs");
    let target_rs: PathBuf = canon_root.join("target/debug/gen.rs");
    let exact_ex: PathBuf = canon_root.join("exact_exclude.rs");
    let complex_json: String = serde_json::json!({
        "data": [{
            "files": [
                {
                    "filename": non_rs.to_string_lossy(),
                    "segments": [],
                    "branches": []
                },
                {
                    "filename": top_tests.to_string_lossy(),
                    "segments": [],
                    "branches": []
                },
                {
                    "filename": suffix_tests.to_string_lossy(),
                    "segments": [],
                    "branches": []
                },
                {
                    "filename": target_rs.to_string_lossy(),
                    "segments": [],
                    "branches": []
                },
                {
                    "filename": exact_ex.to_string_lossy(),
                    "segments": [],
                    "branches": []
                },
                {
                    "filename": a_rs.to_string_lossy(),
                    "segments": [
                        "not-an-array",
                        [1, 1, 1],
                        [1, 1, 5, 1, 1],
                        [1, 5, 2, 1, 1, 0],
                        [2, 1, 0, 1, 1, 1],
                        [3, 1, 1, true, false, false],
                        [3, 1, 0, false, false, false],
                        [4, 1, 3, true, true, false],
                        [4, 8, 1, true, false, false],
                        [5, 1, 0, true, true, false],
                        "bad-next",
                        [6, 1, 2, true, true, false],
                        [6],
                        [7, 1, 2, true, true, false]
                    ],
                    "branches": [
                        "bad-br",
                        [1, 1, 1],
                        [1, 1, 1, 5, 0, 2]
                    ]
                },
                {
                    "filename": b_rs.to_string_lossy(),
                    "segments": [
                        [1, 1, 1, true, true, false],
                        [2, 1, 0, false, false, false]
                    ],
                    "branches": [
                        [1, 1, 1, 5, 1, 0]
                    ]
                },
                {
                    "filename": c_rs.to_string_lossy(),
                    "segments": [
                        [1, 1, 1, true, true, false],
                        [2, 1, 0, false, false, false]
                    ],
                    "branches": [
                        [1, 1, 1, 5, 1, 1]
                    ]
                }
            ],
            "functions": [
                {
                    "name": "empty_files",
                    "count": 1,
                    "filenames": [],
                    "regions": []
                },
                {
                    "name": "excluded_fn",
                    "count": 1,
                    "filenames": [non_rs.to_string_lossy()],
                    "regions": []
                },
                {
                    "name": "no_primary_region",
                    "count": 1,
                    "filenames": [a_rs.to_string_lossy(), d_rs.to_string_lossy(), non_rs.to_string_lossy()],
                    "regions": [
                        "bad-reg",
                        [1, 1, 1],
                        [1, 1, 1, 5, 1, 0, 0, 2],
                        [1, 1, 1, 5, 1, 99, 0, 0],
                        [1, 1, 1, 5, 1, 2, 0, 0],
                        [1, 1, 1, 5, 3, 1, 0, 0],
                        [1, 1, 1, 5, 1, 1, 0, 0]
                    ]
                },
                {
                    "name": "with_primary_region",
                    "count": 2,
                    "filenames": [a_rs.to_string_lossy()],
                    "regions": [
                        [1, 1, 2, 5, 2, 0, 0, 0],
                        [10, 1, 12, 5, 0, 0, 0, 0]
                    ]
                },
                {
                    "name": "with_primary_region_dup",
                    "count": 1,
                    "filenames": [a_rs.to_string_lossy()],
                    "regions": [
                        [1, 1, 2, 5, 1, 0, 0, 0, 99]
                    ]
                },
                {
                    "name": "untouched_fn",
                    "count": 1,
                    "filenames": [a_rs.to_string_lossy()],
                    "regions": [
                        [50, 1, 55, 5, 1, 0, 0, 0]
                    ]
                }
            ]
        }]
    })
    .to_string();
    let mut changed: HashMap<PathBuf, HashSet<usize>> = HashMap::new();
    let mut a_lines: HashSet<usize> = HashSet::new();
    a_lines.insert(1);
    a_lines.insert(2);
    a_lines.insert(5);
    a_lines.insert(999);
    changed.insert(a_rs.clone(), a_lines);
    let mut eval_opts: CoverageOptions = CoverageOptions::default();
    eval_opts.set_excludes(vec!["exact_exclude.rs".to_owned()]);
    eval_opts.set_show_missed(Some(1));
    eval_opts.set_line_threshold(Some(100.0));
    let fail_err: CoverageError =
        CoverageRunner::evaluate_llvm_cov_export(&canon_root, &complex_json, &changed, &eval_opts)
            .unwrap_err();
    assert!(fail_err.to_string().contains("coverage gate failed"));
    eval_opts.set_show_missed(Some(0));
    let _: CoverageError =
        CoverageRunner::evaluate_llvm_cov_export(&canon_root, &complex_json, &changed, &eval_opts)
            .unwrap_err();
    let ex_pkg_dir: PathBuf = root.join("real_ex");
    create_dir_all(&ex_pkg_dir).await.unwrap();
    write(
        ex_pkg_dir.join("Cargo.toml"),
        "[package]\nname = \"real-excluded-name\"\nversion = \"0.1.0\"\n",
    )
    .await
    .unwrap();
    let bad_ex_dir: PathBuf = root.join("bad_ex");
    create_dir_all(&bad_ex_dir).await.unwrap();
    write(bad_ex_dir.join("Cargo.toml"), "[package\nbroken")
        .await
        .unwrap();
    let no_name_ex_dir: PathBuf = root.join("no_name_ex");
    create_dir_all(&no_name_ex_dir).await.unwrap();
    write(
        no_name_ex_dir.join("Cargo.toml"),
        "[package]\nversion = \"1.0.0\"\n",
    )
    .await
    .unwrap();
    let manifest: PathBuf = root.join("Cargo.toml");
    write(
        &manifest,
        "[package]\nname = \"root\"\nversion = \"0.1.0\"\n",
    )
    .await
    .unwrap();
    let raw_out: PathBuf = root.join("sub/raw.json");
    let mut args_opts: CoverageOptions = CoverageOptions::default();
    args_opts.set_toolchain(Some(String::new()));
    args_opts.set_excludes(vec![
        "real_ex/".to_owned(),
        "bad_ex".to_owned(),
        "no_name_ex".to_owned(),
        "literal-pkg".to_owned(),
    ]);
    let args_empty_tc: Vec<String> =
        CoverageRunner::build_cargo_llvm_cov_args(&manifest, &root, &raw_out, &args_opts);
    assert_eq!(args_empty_tc[0], "llvm-cov");
    assert!(args_empty_tc.contains(&"real-excluded-name".to_owned()));
    assert!(args_empty_tc.contains(&"literal-pkg".to_owned()));
    let mut args_explicit: CoverageOptions = CoverageOptions::default();
    args_explicit.set_toolchain(Some("stable".to_owned()));
    args_explicit.set_all_features(false);
    args_explicit.set_branch(true);
    args_explicit.set_keep_profraw(true);
    args_explicit.set_cargo_args(vec![
        "--json".to_owned(),
        "--output-path=x.json".to_owned(),
        "--branch".to_owned(),
        "--manifest-path=Cargo.toml".to_owned(),
        "--all-features".to_owned(),
        "--no-clean".to_owned(),
        "--workspace".to_owned(),
    ]);
    let built_explicit: Vec<String> =
        CoverageRunner::build_cargo_llvm_cov_args(&manifest, &root, &raw_out, &args_explicit);
    assert_eq!(built_explicit[0], "+stable");
    let mut args_short_p: CoverageOptions = CoverageOptions::default();
    args_short_p.set_cargo_args(vec![
        "-p".to_owned(),
        "foo".to_owned(),
        "--all-features".to_owned(),
    ]);
    let built_short_p: Vec<String> =
        CoverageRunner::build_cargo_llvm_cov_args(&manifest, &root, &raw_out, &args_short_p);
    assert!(!built_short_p.contains(&"--workspace".to_owned()));
    let mut args_long_pkg: CoverageOptions = CoverageOptions::default();
    args_long_pkg.set_cargo_args(vec!["--package=bar".to_owned()]);
    let built_long_pkg: Vec<String> =
        CoverageRunner::build_cargo_llvm_cov_args(&manifest, &root, &raw_out, &args_long_pkg);
    assert!(!built_long_pkg.contains(&"--workspace".to_owned()));
    #[cfg(unix)]
    {
        let src_dir: PathBuf = root.join("src");
        create_dir_all(&src_dir).await.unwrap();
        let src_file: PathBuf = src_dir.join("lib.rs");
        write(&src_file, "pub fn y() {}\n").await.unwrap();
        let canon_src: PathBuf = canonicalize(&src_file).unwrap();
        let fake_ok: PathBuf = root.join("cargo_ok.sh");
        let ok_script: String = format!(
            "#!/bin/sh\nOUT=\"\"\nwhile [ $# -gt 0 ]; do\n  if [ \"$1\" = \"--output-path\" ]; then\n    shift\n    OUT=\"$1\"\n  fi\n  shift\ndone\ncat <<'EOF' > \"$OUT\"\n{{\"data\":[{{\"files\":[{{\"filename\":\"{}\",\"segments\":[[1,1,1,true,true,false],[2,1,0,false,false,false]],\"branches\":[]}}],\"functions\":[]}}]}}\nEOF\n",
            canon_src.display()
        );
        write_exec_script(&fake_ok, &ok_script);
        let fake_git_ok: PathBuf = root.join("git_ok.sh");
        write_exec_script(
            &fake_git_ok,
            "#!/bin/sh\nprintf '+++ b/src/lib.rs\\n@@ -1,0 +1,1 @@\\n'\nexit 0\n",
        );
        let fake_git_fail: PathBuf = root.join("git_fail.sh");
        write_exec_script(
            &fake_git_fail,
            "#!/bin/sh\necho 'git broke' >&2\nexit 128\n",
        );
        let fake_stdout_err: PathBuf = root.join("cargo_stdout_err.sh");
        write_exec_script(
            &fake_stdout_err,
            "#!/bin/sh\necho 'no such command: other'\nexit 1\n",
        );
        let fake_generic_err: PathBuf = root.join("cargo_generic_err.sh");
        write_exec_script(
            &fake_generic_err,
            "#!/bin/sh\necho 'build failed' >&2\nexit 1\n",
        );
        let mut exec_opts: CoverageOptions = CoverageOptions::default();
        exec_opts.set_manifest_path(manifest.to_string_lossy().into_owned());
        exec_opts.set_cargo_bin(fake_ok.to_string_lossy().into_owned());
        exec_opts.set_git_bin(fake_git_ok.to_string_lossy().into_owned());
        exec_opts.set_raw_json_out(Some(raw_out.clone()));
        exec_opts.set_cargo_args(vec!["--release".to_owned()]);
        let ok_rep: CoverageReport = CoverageRunner::execute_coverage(&exec_opts).await.unwrap();
        assert_eq!(ok_rep.get_inc_lines().get_total(), 1);
        assert!(raw_out.exists());
        exec_opts.set_cargo_bin(fake_stdout_err.to_string_lossy().into_owned());
        let stdout_err: CoverageError = CoverageRunner::execute_coverage(&exec_opts)
            .await
            .unwrap_err();
        assert!(matches!(stdout_err, CoverageError::CargoCoverageFailed(_)));
        exec_opts.set_raw_json_out(None);
        let _: CoverageError = CoverageRunner::execute_coverage(&exec_opts)
            .await
            .unwrap_err();
        exec_opts.set_cargo_bin(fake_generic_err.to_string_lossy().into_owned());
        assert!(matches!(
            CoverageRunner::execute_coverage(&exec_opts)
                .await
                .unwrap_err(),
            CoverageError::CargoCoverageFailed(_)
        ));
        exec_opts.set_cargo_bin(fake_ok.to_string_lossy().into_owned());
        exec_opts.set_git_bin(fake_git_fail.to_string_lossy().into_owned());
        exec_opts.set_inc_line_threshold(Some(100.0));
        let git_fail_err: CoverageError = CoverageRunner::execute_coverage(&exec_opts)
            .await
            .unwrap_err();
        assert!(matches!(git_fail_err, CoverageError::GitDiffFailed(_)));
        exec_opts.set_inc_line_threshold(None);
        exec_opts.set_inc_branch_threshold(Some(100.0));
        assert!(matches!(
            CoverageRunner::execute_coverage(&exec_opts)
                .await
                .unwrap_err(),
            CoverageError::GitDiffFailed(_)
        ));
        exec_opts.set_inc_branch_threshold(None);
        exec_opts.set_inc_region_threshold(Some(100.0));
        assert!(matches!(
            CoverageRunner::execute_coverage(&exec_opts)
                .await
                .unwrap_err(),
            CoverageError::GitDiffFailed(_)
        ));
        exec_opts.set_inc_region_threshold(None);
        exec_opts.set_inc_function_threshold(Some(100.0));
        assert!(matches!(
            CoverageRunner::execute_coverage(&exec_opts)
                .await
                .unwrap_err(),
            CoverageError::GitDiffFailed(_)
        ));
        exec_opts.set_git_bin(root.join("no_such_git").to_string_lossy().into_owned());
        let git_io_err: CoverageError = CoverageRunner::execute_coverage(&exec_opts)
            .await
            .unwrap_err();
        assert!(matches!(git_io_err, CoverageError::Io(_)));
        exec_opts.set_inc_function_threshold(None);
        let _: CoverageReport = CoverageRunner::execute_coverage(&exec_opts).await.unwrap();
    }
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
}

#[tokio::test]
async fn test_evaluate_tracks_target_prefixed_crate_and_excludes_nested_target_dir() {
    let root: PathBuf = make_cov_temp_dir("target_prefix").await;
    let src_dir: PathBuf = root.join("target-utils/src");
    create_dir_all(&src_dir).await.unwrap();
    let crate_src: PathBuf = src_dir.join("lib.rs");
    write(&crate_src, "pub fn a() {}\npub fn b() {}\n")
        .await
        .unwrap();
    let canon_root: PathBuf = canonicalize(&root).unwrap();
    let canon_src: PathBuf = canonicalize(&crate_src).unwrap();
    let alias_src: PathBuf = canon_root.join("target-utils/src/../src/lib.rs");
    let sibling_src: PathBuf = canon_root.join("ignored-extra/src/lib.rs");
    let root_target: PathBuf = canon_root.join("target/debug/gen.rs");
    let nested_target: PathBuf = canon_root.join("sub/target/debug/gen.rs");
    let raw_json: String = serde_json::json!({
        "data": [{
            "files": [
                {
                    "filename": canon_src.to_string_lossy(),
                    "segments": [
                        [1, 1, 1, true, true, false],
                        [2, 1, 0, true, true, false],
                        [3, 1, 0, false, false, false]
                    ],
                    "branches": []
                },
                {
                    "filename": alias_src.to_string_lossy(),
                    "segments": [
                        [1, 1, 0, true, true, false],
                        [2, 1, 2, true, true, false],
                        [3, 1, 0, false, false, false]
                    ],
                    "branches": []
                },
                {
                    "filename": sibling_src.to_string_lossy(),
                    "segments": [
                        [1, 1, 1, true, true, false],
                        [2, 1, 0, false, false, false]
                    ],
                    "branches": []
                },
                {
                    "filename": root_target.to_string_lossy(),
                    "segments": [
                        [1, 1, 0, true, true, false],
                        [2, 1, 0, false, false, false]
                    ],
                    "branches": []
                },
                {
                    "filename": nested_target.to_string_lossy(),
                    "segments": [
                        [1, 1, 0, true, true, false],
                        [2, 1, 0, false, false, false]
                    ],
                    "branches": []
                }
            ],
            "functions": []
        }]
    })
    .to_string();
    let mut opts: CoverageOptions = CoverageOptions::default();
    opts.set_excludes(vec!["ignored".to_owned()]);
    opts.set_line_threshold(Some(100.0));
    let report: CoverageReport =
        CoverageRunner::evaluate_llvm_cov_export(&canon_root, &raw_json, &HashMap::new(), &opts)
            .unwrap();
    assert!(report.get_passed());
    assert_eq!(report.get_files().len(), 2);
    assert_eq!(report.get_files()[0].get_path(), "ignored-extra/src/lib.rs");
    assert_eq!(report.get_files()[1].get_path(), "target-utils/src/lib.rs");
    assert_eq!(report.get_full_lines().get_covered(), 3);
    assert_eq!(report.get_full_lines().get_total(), 3);
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
}

#[cfg(unix)]
#[tokio::test]
async fn test_execute_coverage_passthrough_output_path_reads_and_preserves_file() {
    let root: PathBuf = make_cov_temp_dir("passthrough_out").await;
    let manifest: PathBuf = root.join("Cargo.toml");
    let src_dir: PathBuf = root.join("src");
    create_dir_all(&src_dir).await.unwrap();
    write(
        &manifest,
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n",
    )
    .await
    .unwrap();
    let src_file: PathBuf = src_dir.join("lib.rs");
    write(&src_file, "pub fn z() {}\n").await.unwrap();
    let canon_src: PathBuf = canonicalize(&src_file).unwrap();
    let stub: PathBuf = root.join("fake_cargo_passthrough.sh");
    let script: String = format!(
        "#!/bin/sh\nOUT=\"\"\nwhile [ $# -gt 0 ]; do\n  case \"$1\" in\n    --output-path)\n      shift\n      OUT=\"$1\"\n      ;;\n    --output-path=*)\n      OUT=\"${{1#--output-path=}}\"\n      ;;\n  esac\n  shift\ndone\ncat <<'EOF' > \"$OUT\"\n{{\"data\":[{{\"files\":[{{\"filename\":\"{}\",\"segments\":[[1,1,1,true,true,false],[2,1,0,false,false,false]],\"branches\":[]}}],\"functions\":[]}}]}}\nEOF\n",
        canon_src.display()
    );
    write_exec_script(&stub, &script);
    let out_spaced: PathBuf = root.join("out_spaced/custom.json");
    let mut opts_spaced: CoverageOptions = CoverageOptions::default();
    opts_spaced.set_manifest_path(manifest.to_string_lossy().into_owned());
    opts_spaced.set_cargo_bin(stub.to_string_lossy().into_owned());
    opts_spaced.set_line_threshold(Some(100.0));
    opts_spaced.set_cargo_args(vec![
        "--output-path-extra".to_owned(),
        "--output-path".to_owned(),
        out_spaced.to_string_lossy().into_owned(),
    ]);
    let rep_spaced: CoverageReport = CoverageRunner::execute_coverage(&opts_spaced)
        .await
        .unwrap();
    assert!(rep_spaced.get_passed());
    assert!(out_spaced.exists());
    let out_inline: PathBuf = root.join("out_inline/custom.json");
    let mut opts_inline: CoverageOptions = CoverageOptions::default();
    opts_inline.set_manifest_path(manifest.to_string_lossy().into_owned());
    opts_inline.set_cargo_bin(stub.to_string_lossy().into_owned());
    opts_inline.set_line_threshold(Some(100.0));
    opts_inline.set_cargo_args(vec![format!("--output-path={}", out_inline.display())]);
    let rep_inline: CoverageReport = CoverageRunner::execute_coverage(&opts_inline)
        .await
        .unwrap();
    assert!(rep_inline.get_passed());
    assert!(out_inline.exists());
    let _: Result<(), io::Error> = remove_dir_all(&root).await;
}

#[test]
fn test_coverage_zero_dom_row_deserializer_edge_cases() {
    let root: PathBuf = temp_dir();
    let opts: CoverageOptions = CoverageOptions::default();
    let empty_changed: HashMap<PathBuf, HashSet<usize>> = HashMap::new();
    let bad_payloads: [&str; 4] = [
        r#"{"data":[{"files":[{"filename":"a.rs","segments":[123]}]}]}"#,
        r#"{"data":[{"files":[{"filename":"a.rs","segments":[[1,1,1,"bad"]]}]}]}"#,
        r#"{"data":[{"files":[{"filename":"a.rs","branches":[123]}]}]}"#,
        r#"{"data":[{"functions":[{"count":1,"filenames":["a.rs"],"regions":[123]}]}]}"#,
    ];
    for payload in bad_payloads {
        let err: CoverageError =
            CoverageRunner::evaluate_llvm_cov_export(&root, payload, &empty_changed, &opts)
                .unwrap_err();
        assert!(matches!(err, CoverageError::ReportParseFailed(_)));
    }
    let short_payload: &str = r#"{"data":[{"files":[{"filename":"a.rs","segments":[[],[1,2],[1,2,3,true],[1,2,3,true,true,false,99]]}]}]}"#;
    let rep: CoverageReport =
        CoverageRunner::evaluate_llvm_cov_export(&root, short_payload, &empty_changed, &opts)
            .unwrap();
    assert!(rep.get_passed());
}

#[test]
fn test_coverage_parallel_file_aggregation_and_incremental() {
    let root: PathBuf = temp_dir();
    let mut files_json: Vec<serde_json::Value> = Vec::with_capacity(24);
    let mut funcs_json: Vec<serde_json::Value> = Vec::with_capacity(24);
    let mut changed: HashMap<PathBuf, HashSet<usize>> = HashMap::new();
    let mut idx: usize = 0;
    while idx < 24 {
        let rel: String = format!("src/par_{idx:02}.rs");
        let full: PathBuf = root.join(&rel);
        let full_str: String = full.to_string_lossy().into_owned();
        let covered_cnt: usize = usize::from((idx & 1) == 0);
        files_json.push(serde_json::json!({
            "filename": full_str,
            "segments": [
                [1, 1, 1, true, true, false],
                [2, 1, covered_cnt, true, true, false],
                [3, 1, 0, false, false, false]
            ],
            "branches": [
                [1, 4, 1, 12, 1, covered_cnt, 0, 0, 4]
            ]
        }));
        funcs_json.push(serde_json::json!({
            "name": format!("pkg::par_{idx:02}"),
            "count": covered_cnt,
            "filenames": [full_str],
            "regions": [
                [1, 1, 2, 10, covered_cnt, 0, 0, 0]
            ]
        }));
        if idx < 4 {
            let mut set: HashSet<usize> = HashSet::new();
            set.insert(1);
            set.insert(2);
            changed.insert(full, set);
        }
        idx += 1;
    }
    let payload: String = serde_json::json!({
        "type": "llvm.coverage.json.export",
        "version": "2.0.1",
        "data": [{
            "files": files_json,
            "functions": funcs_json
        }]
    })
    .to_string();
    let opts: CoverageOptions = CoverageOptions::default();
    let report: CoverageReport =
        CoverageRunner::evaluate_llvm_cov_export(&root, &payload, &changed, &opts).unwrap();
    assert_eq!(report.get_files().len(), 24);
    assert_eq!(report.get_full_lines().get_total(), 48);
    assert_eq!(report.get_full_lines().get_covered(), 36);
    assert_eq!(report.get_full_branches().get_total(), 48);
    assert_eq!(report.get_full_branches().get_covered(), 36);
    assert_eq!(report.get_inc_lines().get_total(), 8);
    assert_eq!(report.get_inc_lines().get_covered(), 6);
    assert_eq!(report.get_files()[0].get_path(), "src/par_00.rs");
    assert_eq!(report.get_files()[23].get_path(), "src/par_23.rs");
    let reader_report: CoverageReport =
        CoverageRunner::evaluate_llvm_cov_reader(&root, payload.as_bytes(), &changed, &opts)
            .unwrap();
    assert_eq!(reader_report, report);
    let escaped_full: String = root.join("src/\\u0065sc.rs").to_string_lossy().into_owned();
    let escaped_payload: String = format!(
        "{{\t\r\n \"type\":\"llvm.coverage.json.export\",\"k_true\":true,\"k_false\":false,\"k_null\":null,\"k_num1\":-1.5e2,\"k_num2\":2.5E+1,\"extra\":[{{\"nested\":true,\"q\":\"a\\\"b\"}}],\"data\":[{{\"totals\":{{\"lines\":1}},\"files\":[{{\"branches\":[[1,1,1,5,1,0,\"skip\"],\"ignored_br\",[1,2]],\"filename\":\"{escaped_full}\",\"segments\":[[1,1,1,1,true,0],\"ignored_seg\",[2,1,0,false,false,false]],\"summary\":{{\"ok\":true}}}}],\"functions\":[{{\"count\":2,\"filenames\":[\"{escaped_full}\"],\"name\":\"f\",\"regions\":[[1,1,1,5,2,0,0,0,\"extra\"],\"ignored_reg\",[1,2]]}},{{\"count\":1,\"filenames\":[\"{escaped_full}\"]}}]}},{{\"files\":[],\"functions\":[]}}]}}"
    );
    let esc_rep: CoverageReport = CoverageRunner::evaluate_llvm_cov_bytes(
        &root,
        escaped_payload.as_bytes(),
        &HashMap::new(),
        &opts,
    )
    .unwrap();
    assert_eq!(esc_rep.get_files().len(), 1);
    assert_eq!(esc_rep.get_full_lines().get_covered(), 1);
    assert_eq!(esc_rep.get_full_regions().get_covered(), 1);
    assert_eq!(esc_rep.get_full_functions().get_covered(), 1);
    let par_dup_full: String = root.join("src/par_dup.rs").to_string_lossy().into_owned();
    let mut dup_files: Vec<serde_json::Value> = Vec::new();
    let mut dup_funcs: Vec<serde_json::Value> = Vec::new();
    for idx in 0..32usize {
        let extra_line: usize = if idx < 16 { 2 } else { 5 };
        let cnt: usize = if idx == 0 {
            1
        } else if idx == 31 {
            9
        } else if idx < 16 {
            5
        } else {
            3
        };
        let br_count: usize = if idx < 16 { 1 } else { 3 };
        let mut brs: Vec<serde_json::Value> = Vec::new();
        for b in 0..br_count {
            brs.push(serde_json::json!([1 + b, 1, 1 + b, 4, cnt, 1, 0, 0, 4]));
        }
        dup_files.push(serde_json::json!({
            "filename": par_dup_full,
            "segments": [
                [1, 1, cnt, true, true, false],
                [extra_line, 1, cnt, true, true, false]
            ],
            "branches": brs
        }));
        let fn_span_base: usize = if idx < 16 { 1 } else { 1 + (idx & 3) };
        let mut regs: Vec<serde_json::Value> = Vec::new();
        for r in 0..br_count {
            regs.push(serde_json::json!([
                fn_span_base + r,
                1,
                fn_span_base + r,
                5,
                cnt,
                0,
                0,
                0
            ]));
        }
        dup_funcs.push(serde_json::json!({
            "count": cnt,
            "filenames": [par_dup_full],
            "regions": regs
        }));
    }
    let dup_payload: String = serde_json::json!({
        "data": [{ "files": dup_files, "functions": dup_funcs }]
    })
    .to_string();
    let dup_rep: CoverageReport = CoverageRunner::evaluate_llvm_cov_bytes(
        &root,
        dup_payload.as_bytes(),
        &HashMap::new(),
        &opts,
    )
    .unwrap();
    assert_eq!(dup_rep.get_files().len(), 1);
    assert_eq!(dup_rep.get_full_lines().get_covered(), 5);
    let malformed_cases: [&str; 24] = [
        "",
        "[]",
        "{} trailing",
        r#"{"unterminated"#,
        r#"{"data":123}"#,
        r#"{"data":[123]}"#,
        r#"{"data":[{"files":123}]}"#,
        r#"{"data":[{"files":[123]}]}"#,
        r#"{"data":[{"functions":[123]}]}"#,
        r#"{"data":[{"files":[{"filename":"unterminated"#,
        r#"{"data":[{"files":[{"filename":"a.rs","segments":[[1,1,1,tru]]}]}]}"#,
        r#"{"data":[{"files":[{"filename":"a.rs","segments":[[1,1,1,fals]]}]}]}"#,
        r#"{"data":[{"files":[{"filename":"a.rs","segments":[[1,1,1,"#,
        r#"{"data":[{"files":[{"filename":"a.rs","segments":[[99999999999999999999999]]}]}]}"#,
        r#"{"data":[{"files":[{"filename":"a.rs","segments":[["#,
        r#"{"data":[{"files":[{"filename":"a.rs","segments":["#,
        r#"{"data":[{"files":[{"filename":"a.rs","branches":["#,
        r#"{"data":[{"functions":[{"count":1,"filenames":["a.rs"],"regions":["#,
        r#"{"data":[{"functions":[{"count":"bad"}]}]}"#,
        r#"{"data":[{"functions":[{"count":1,"filenames":["a.rs"],"regions":[[1,2,3,4,5,6,7,8]]}]}],"extra":tru}"#,
        r#"{"data":[],"extra":fals}"#,
        r#"{"data":[],"extra":nul}"#,
        r#"{"data":[],"extra":x}"#,
        r#"{"data":[],"extra":"#,
    ];
    for bad in malformed_cases {
        let err: CoverageError =
            CoverageRunner::evaluate_llvm_cov_bytes(&root, bad.as_bytes(), &HashMap::new(), &opts)
                .unwrap_err();
        assert!(matches!(err, CoverageError::ReportParseFailed(_)));
    }
    let eof_num: &str = r#"{"data":[{"functions":[{"count":"#;
    assert!(matches!(
        CoverageRunner::evaluate_llvm_cov_bytes(&root, eof_num.as_bytes(), &HashMap::new(), &opts)
            .unwrap_err(),
        CoverageError::ReportParseFailed(_)
    ));
    let trailing_num_eof: &str = r#"{"data":[],"k":123"#;
    assert!(matches!(
        CoverageRunner::evaluate_llvm_cov_bytes(
            &root,
            trailing_num_eof.as_bytes(),
            &HashMap::new(),
            &opts
        )
        .unwrap_err(),
        CoverageError::ReportParseFailed(_)
    ));
    let bad_escape_json: &str = r#"{"data":[{"files":[{"filename":"\q"}]}]}"#;
    assert!(matches!(
        CoverageRunner::evaluate_llvm_cov_bytes(
            &root,
            bad_escape_json.as_bytes(),
            &HashMap::new(),
            &opts
        )
        .unwrap_err(),
        CoverageError::ReportParseFailed(_)
    ));
    let bad_utf8: [u8; 6] = [b'{', b'"', 0xFF, b'"', b':', b'1'];
    assert!(matches!(
        CoverageRunner::evaluate_llvm_cov_bytes(&root, &bad_utf8, &HashMap::new(), &opts)
            .unwrap_err(),
        CoverageError::ReportParseFailed(_)
    ));
    struct TinyChunkReader<'a> {
        data: &'a [u8],
        pos: usize,
        chunk: usize,
    }
    impl io::Read for TinyChunkReader<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.pos >= self.data.len() {
                return Ok(0);
            }
            let take: usize = self.chunk.min(buf.len()).min(self.data.len() - self.pos);
            buf[..take].copy_from_slice(&self.data[self.pos..self.pos + take]);
            self.pos += take;
            Ok(take)
        }
    }
    let stream_src: PathBuf = root.join("src/stream.rs");
    let rich_stream_json: String = format!(
        "  {{ \"meta\": {{\"nested\": {{\"inner\": [1, true, false, null, \"a\\\"b\\\\c\"]}}}}, \"extra_arr\": [1, 2], \"extra_str\": \"hello\\\"world\", \"extra_num\": 42 , \"extra_bool\": true, \"data\": [ {{\"summary\": {{\"ok\": true}}, \"files\": [ {{\"filename\": \"{}\", \"segments\": [[1,1,1,true,true,false],[2,1,0,false,false,false]], \"branches\": [[1,1,1,5,1,0,0,0,0]]}}, {{\"filename\": \"{}\", \"segments\": [[1,1,2,true,true,false],[2,1,0,false,false,false]], \"branches\": []}} ], \"functions\": [ {{\"count\": 1, \"filenames\": [\"{}\"], \"regions\": [[1,1,1,10,1,0,0,0]]}}, {{\"count\": 0, \"filenames\": [\"{}\"], \"regions\": [[1,1,1,10,0,0,0,0]]}} ]}}, {{\"files\": [], \"functions\": []}} ] }}  ",
        stream_src.to_string_lossy(),
        stream_src.to_string_lossy(),
        stream_src.to_string_lossy(),
        stream_src.to_string_lossy()
    );
    let bytes_rep: CoverageReport = CoverageRunner::evaluate_llvm_cov_bytes(
        &root,
        rich_stream_json.as_bytes(),
        &HashMap::new(),
        &opts,
    )
    .unwrap();
    let stream_rep: CoverageReport = CoverageRunner::evaluate_llvm_cov_reader(
        &root,
        TinyChunkReader {
            data: rich_stream_json.as_bytes(),
            pos: 0,
            chunk: 5,
        },
        &HashMap::new(),
        &opts,
    )
    .unwrap();
    assert_eq!(stream_rep, bytes_rep);
    let stream_bad_cases: [&str; 13] = [
        "",
        "{} extra",
        r#"{"a":"unterminated"#,
        r#"{"a":{"nested":1"#,
        r#"{"a":123"#,
        r#"{"a":tru}"#,
        r#"{"a":123abc}"#,
        r#"{"a":"#,
        r#"{"data":1}"#,
        r#"{"data":[1]}"#,
        r#"{"data":[{"files":[1]}]}"#,
        r#"{"data":[{"functions":[1]}]}"#,
        r#"{"data":[{"files":[{"filename":"a.rs","segments":[[1,1,1,tru]]}]}]}"#,
    ];
    for bad in stream_bad_cases {
        let err: CoverageError = CoverageRunner::evaluate_llvm_cov_reader(
            &root,
            TinyChunkReader {
                data: bad.as_bytes(),
                pos: 0,
                chunk: 3,
            },
            &HashMap::new(),
            &opts,
        )
        .unwrap_err();
        assert!(matches!(err, CoverageError::ReportParseFailed(_)));
    }
    let long_ws_payload: String = format!(
        "{}{{\"data\":[]}}{}",
        " ".repeat(70_000),
        " ".repeat(70_000)
    );
    let ws_rep: CoverageReport = CoverageRunner::evaluate_llvm_cov_reader(
        &root,
        long_ws_payload.as_bytes(),
        &HashMap::new(),
        &opts,
    )
    .unwrap();
    assert!(ws_rep.get_files().is_empty());
    let long_val_payload: String = format!("{{\"pad\":{},\"data\":[]}}", "1".repeat(70_000));
    let val_rep: CoverageReport = CoverageRunner::evaluate_llvm_cov_reader(
        &root,
        long_val_payload.as_bytes(),
        &HashMap::new(),
        &opts,
    )
    .unwrap();
    assert!(val_rep.get_files().is_empty());
}

#[test]
fn test_round86_coverage_compact_parser_and_out_of_order_spans() {
    let root: PathBuf = temp_dir().join("crate_cli_round86_cov");
    let opts: CoverageOptions = CoverageOptions::default();
    let file_a: String = root.join("src/r86.rs").to_string_lossy().into_owned();
    let payload: String = format!(
        "{{\"data\":[{{\"files\":[{{\"segments\":[[1,1,100000000000000000,true,true,false],[2,1,1000000000000000000,true,true,false],[3, 1,1,true,true,false],[4,1, 1,true,true,false],[5,1,1,true, true,false],[6,1,1,true,true, false],[7,1,1,true,false,false]],\"branches\":[[1,1,1,5,1,0,\"tail\"],[1,1,1,6,1,0 ],[1,2],[1, 2, 3, 4, 5, 6]],\"filename\":\"{file_a}\"}}],\"functions\":[{{\"count\":1000000000000000000,\"regions\":[[1,1,1,5,1,0,0,0,\"tail\"],[1,2],[1, 2, 3, 4, 5, 6, 7, 8],[1,1,1,5,1,0,0,0]],\"filenames\":[\"{file_a}\"]}}]}}]}}"
    );
    let rep: CoverageReport =
        CoverageRunner::evaluate_llvm_cov_bytes(&root, payload.as_bytes(), &HashMap::new(), &opts)
            .unwrap();
    assert_eq!(rep.get_files().len(), 1);
    assert_eq!(rep.get_full_lines().get_covered(), 6);
    assert_eq!(rep.get_full_branches().get_total(), 6);
    assert_eq!(rep.get_full_functions().get_covered(), 1);
    let eof_long_num: &str = r#"{"data":[{"functions":[{"count":1000000000000000000"#;
    assert!(matches!(
        CoverageRunner::evaluate_llvm_cov_bytes(
            &root,
            eof_long_num.as_bytes(),
            &HashMap::new(),
            &opts
        )
        .unwrap_err(),
        CoverageError::ReportParseFailed(_)
    ));
}
