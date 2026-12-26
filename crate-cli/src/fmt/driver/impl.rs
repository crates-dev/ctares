use super::*;

/// Static methods for [`WorkspaceFormatter`].
impl WorkspaceFormatter {
    /// Resolves the unified formatting strategy for `path` based on filename and extension matching VS Code `settings.json`.
    ///
    /// # Arguments
    ///
    /// - `&Path` - File path to classify.
    ///
    /// # Returns
    ///
    /// - `FileFormatKind` - Matched formatting strategy or `FileFormatKind::Unsupported`.
    #[inline]
    pub fn detect_format_kind(path: &Path) -> FileFormatKind {
        let Some(name) = path.file_name().and_then(OsStr::to_str) else {
            return FileFormatKind::Unsupported;
        };
        detect_format_kind_name(name)
    }

    /// Formats text content in memory according to the file type inferred from `path` matching VS Code save behavior.
    ///
    /// # Arguments
    ///
    /// - `&Path` - File path used to determine the target formatter.
    /// - `&str` - Raw UTF-8 file content.
    ///
    /// # Returns
    ///
    /// - `String` - Formatted text content (or unchanged input when no-op, unsupported, or syntactically invalid).
    #[inline]
    pub fn format_text_by_path(path: &Path, input: &str) -> String {
        let Some(name) = path.file_name().and_then(OsStr::to_str) else {
            return input.to_string();
        };
        let kind: FileFormatKind = detect_format_kind_name(name);
        if kind == FileFormatKind::Yaml && !FMT_NAME_YAML.contains(&name) {
            return YamlFormatter::format_yaml(input);
        }
        format_text_by_kind(kind, path, input)
    }

    /// Recursively discovers and formats all supported non-Rust text files under `root` (or a single file).
    ///
    /// Uses a work-stealing thread pool when scanning multiple files while preserving deterministic sorted output order.
    ///
    /// # Arguments
    ///
    /// - `&Path` - Root workspace directory or individual file path.
    /// - `bool` - When `true`, verifies formatting without modifying disk and returns an error if changes are needed.
    ///
    /// # Returns
    ///
    /// - `Result<UnifiedFmtReport, io::Error>` - Structured report of scanned and formatted files.
    pub fn format_workspace_text_files(
        root: &Path,
        check: bool,
    ) -> Result<UnifiedFmtReport, io::Error> {
        let max_workers: usize = available_parallelism()
            .map(|n: NonZeroUsize| n.get())
            .unwrap_or(1);
        Self::format_workspace_text_files_with_cap(root, check, max_workers)
    }

    /// Discovers and formats supported non-Rust text files under `root` bounded to at most `max_workers` threads.
    ///
    /// # Arguments
    ///
    /// - `&Path` - Root workspace directory or individual file path.
    /// - `bool` - When `true`, verifies formatting without modifying disk.
    /// - `usize` - Maximum worker threads (`1` avoids oversubscribing concurrent `rustfmt` children).
    ///
    /// # Returns
    ///
    /// - `Result<UnifiedFmtReport, io::Error>` - Structured report of scanned and formatted files.
    pub(crate) fn format_workspace_text_files_with_cap(
        root: &Path,
        check: bool,
        max_workers: usize,
    ) -> Result<UnifiedFmtReport, io::Error> {
        let ignore_rules: Vec<PrettierIgnoreRule> = if root.is_dir() {
            load_prettier_ignore(root)
        } else {
            Vec::new()
        };
        let has_negated_rules: bool = ignore_rules
            .iter()
            .any(|rule: &PrettierIgnoreRule| rule.get_negated());
        let mut files: Vec<(PathBuf, FileFormatKind)> = Vec::new();
        collect_text_files(
            root,
            root,
            &ignore_rules,
            has_negated_rules,
            max_workers,
            &mut files,
        )?;
        files.sort_by(|a: &(PathBuf, FileFormatKind), b: &(PathBuf, FileFormatKind)| a.0.cmp(&b.0));
        let total_files: usize = files.len();
        let worker_count: usize = if max_workers <= 1 || total_files < FMT_PARALLEL_THRESHOLD {
            1
        } else {
            let scaled: usize = (total_files / FMT_FILES_PER_WORKER).max(1);
            max_workers.min(scaled).min(total_files)
        };
        let mut changed_files: Vec<String> = Vec::new();
        if worker_count <= 1 {
            let mut read_buf: String = String::with_capacity(4_096);
            for (file_path, kind) in &files {
                if let Some(changed) =
                    format_single_text_file(file_path, *kind, check, &mut read_buf)?
                {
                    changed_files.push(changed);
                }
            }
        } else {
            let next_idx: AtomicUsize = AtomicUsize::new(0);
            let worker_results: Vec<Vec<IndexedFmtOutcome>> = scope(|s: &Scope<'_, '_>| {
                let mut handles: Vec<ScopedJoinHandle<'_, Vec<IndexedFmtOutcome>>> =
                    Vec::with_capacity(worker_count);
                for _ in 0..worker_count {
                    let files_ref: &[(PathBuf, FileFormatKind)] = &files;
                    let next_ref: &AtomicUsize = &next_idx;
                    handles.push(s.spawn(move || {
                        let mut local: Vec<IndexedFmtOutcome> = Vec::new();
                        let mut read_buf: String = String::with_capacity(4_096);
                        loop {
                            let idx: usize = next_ref.fetch_add(1, Ordering::Relaxed);
                            if idx >= files_ref.len() {
                                break;
                            }
                            let (ref path, kind): (PathBuf, FileFormatKind) = files_ref[idx];
                            match format_single_text_file(path, kind, check, &mut read_buf) {
                                Ok(Some(changed)) => local.push((idx, Ok(changed))),
                                Ok(None) => {}
                                Err(err) => local.push((idx, Err(err))),
                            }
                        }
                        local
                    }));
                }
                let mut collected: Vec<Vec<IndexedFmtOutcome>> = Vec::with_capacity(worker_count);
                for handle in handles {
                    collected.push(handle.join().unwrap_or_default());
                }
                collected
            });
            let mut merged: Vec<IndexedFmtOutcome> = Vec::new();
            for part in worker_results {
                merged.extend(part);
            }
            merged.sort_by_key(|(idx, _): &IndexedFmtOutcome| *idx);
            for (_, res) in merged {
                changed_files.push(res?);
            }
        }
        let formatted_count: usize = changed_files.len();
        let report: UnifiedFmtReport =
            UnifiedFmtReport::new(total_files, formatted_count, check, changed_files);
        if check && report.get_files_formatted() > 0 {
            return Err(io::Error::other(format!(
                "{ERROR_TEXT_FMT_CHECK_FAILED}: {}",
                report.get_changed_files().join(", ")
            )));
        }
        Ok(report)
    }

    /// Resolves the direct toolchain `rustfmt` executable when `found` is a `.cargo/bin` rustup proxy shim.
    ///
    /// # Arguments
    ///
    /// - `&Path` - Candidate `rustfmt` binary path discovered on `PATH`.
    /// - `&Path` - Workspace root directory checked for `rust-toolchain` overrides.
    /// - `Option<&str>` - Optional `RUSTUP_TOOLCHAIN` override value.
    ///
    /// # Returns
    ///
    /// - `PathBuf` - Direct toolchain `rustfmt` path when resolvable, otherwise `found.to_path_buf()`.
    pub fn resolve_rustfmt_binary(
        found: &Path,
        workspace_root: &Path,
        toolchain_override: Option<&str>,
    ) -> PathBuf {
        resolve_direct_rustfmt(found, workspace_root, toolchain_override)
            .unwrap_or_else(|| found.to_path_buf())
    }

    /// Executes the unified text and Rust formatting pipeline (all text files, derive sorting, and `cargo fmt`) without clippy-fix.
    ///
    /// Designed as the shared first pass called by both `crate fmt` and framework CLIs such as `euv fmt` and `hyperlane fmt`.
    ///
    /// # Arguments
    ///
    /// - `&Path` - Workspace root directory or Cargo.toml manifest path.
    /// - `bool` - When `true`, checks formatting without writing files.
    ///
    /// # Returns
    ///
    /// - `Result<UnifiedFmtReport, io::Error>` - Unified text formatting report or error.
    pub async fn execute_unified_fmt(
        root: &Path,
        check: bool,
    ) -> Result<UnifiedFmtReport, io::Error> {
        let (workspace_root, manifest_path): (PathBuf, PathBuf) = if root.is_file() {
            let parent: PathBuf = root
                .parent()
                .filter(|p: &&Path| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
                .to_path_buf();
            (parent, root.to_path_buf())
        } else {
            (root.to_path_buf(), root.join(CARGO_TOML))
        };
        if !check && manifest_path.exists() {
            let manifest_str: String = manifest_path.display().to_string();
            let (text_res, derive_res): (
                Result<UnifiedFmtReport, io::Error>,
                Result<(), io::Error>,
            ) = scope(|s: &Scope<'_, '_>| {
                let derive_handle: ScopedJoinHandle<'_, Result<(), io::Error>> =
                    s.spawn(|| format_derive_attributes_sync(&manifest_str));
                let text_out: Result<UnifiedFmtReport, io::Error> =
                    WorkspaceFormatter::format_workspace_text_files(&workspace_root, false);
                let derive_out: Result<(), io::Error> = derive_handle.join().unwrap_or(Ok(()));
                (text_out, derive_out)
            });
            let report: UnifiedFmtReport = text_res?;
            derive_res?;
            run_cargo_fmt(Some(&manifest_str), false).await?;
            return Ok(report);
        }
        if check && manifest_path.exists() {
            let rust_pending: Option<Result<RustfmtPendingRun, io::Error>> =
                spawn_parallel_rustfmt(&manifest_path, true);
            let text_res: Result<UnifiedFmtReport, io::Error> =
                WorkspaceFormatter::format_workspace_text_files_with_cap(&workspace_root, true, 1);
            let rust_res: Option<Result<(), io::Error>> =
                rust_pending.map(|spawned: Result<RustfmtPendingRun, io::Error>| {
                    spawned.and_then(wait_parallel_rustfmt)
                });
            let report: UnifiedFmtReport = text_res?;
            match rust_res {
                Some(res) => res?,
                None => {
                    let manifest_str: String = manifest_path.display().to_string();
                    run_cargo_fmt(Some(&manifest_str), true).await?;
                }
            }
            return Ok(report);
        }
        let report: UnifiedFmtReport =
            WorkspaceFormatter::format_workspace_text_files(&workspace_root, check)?;
        Ok(report)
    }

    /// Execute fmt command across all workspace text files and Rust sources.
    ///
    /// # Arguments
    ///
    /// - `&Args` - The parsed arguments
    ///
    /// # Returns
    ///
    /// - `Result<(), io::Error>` - Success or error
    pub async fn execute_fmt(args: &Args) -> Result<(), io::Error> {
        let manifest_path: String = args
            .manifest_path
            .clone()
            .unwrap_or_else(|| CARGO_TOML.to_string());
        let manifest: &Path = Path::new(&manifest_path);
        let workspace_root: &Path = manifest
            .parent()
            .filter(|p: &&Path| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        if args.check {
            let rust_pending: Option<Result<RustfmtPendingRun, io::Error>> =
                spawn_parallel_rustfmt(manifest, true);
            let text_res: Result<UnifiedFmtReport, io::Error> =
                WorkspaceFormatter::format_workspace_text_files_with_cap(workspace_root, true, 1);
            let rust_res: Option<Result<(), io::Error>> =
                rust_pending.map(|spawned: Result<RustfmtPendingRun, io::Error>| {
                    spawned.and_then(wait_parallel_rustfmt)
                });
            let _: UnifiedFmtReport = text_res?;
            match rust_res {
                Some(res) => res?,
                None => run_cargo_fmt(args.manifest_path.as_deref(), true).await?,
            }
            return Ok(());
        }
        let (text_res, derive_res): (Result<UnifiedFmtReport, io::Error>, Result<(), io::Error>) =
            scope(|s: &Scope<'_, '_>| {
                let derive_handle: ScopedJoinHandle<'_, Result<(), io::Error>> =
                    s.spawn(|| format_derive_attributes_sync(&manifest_path));
                let text_out: Result<UnifiedFmtReport, io::Error> =
                    WorkspaceFormatter::format_workspace_text_files(workspace_root, false);
                let derive_out: Result<(), io::Error> = derive_handle.join().unwrap_or(Ok(()));
                (text_out, derive_out)
            });
        let report: UnifiedFmtReport = text_res?;
        derive_res?;
        if report.get_files_formatted() > 0 {
            log::info!(
                "Formatted {} text files (scanned {})",
                report.get_files_formatted(),
                report.get_files_scanned()
            );
        }
        run_cargo_fmt(args.manifest_path.as_deref(), false).await?;
        execute_clippy_fix(args).await?;
        Ok(())
    }

    /// Format code or supported text files at a specific path.
    ///
    /// # Arguments
    ///
    /// - `&Path` - Path to file or directory to format
    ///
    /// # Returns
    ///
    /// - `Result<(), io::Error>` - Success or error
    pub async fn format_path(path: &Path) -> Result<(), io::Error> {
        let kind: FileFormatKind = WorkspaceFormatter::detect_format_kind(path);
        if path.is_file() && kind != FileFormatKind::Rust {
            if is_active_text_format(kind) {
                let _: UnifiedFmtReport =
                    WorkspaceFormatter::format_workspace_text_files(path, false)?;
            }
            return Ok(());
        }
        if path.is_dir() {
            let _: UnifiedFmtReport = WorkspaceFormatter::format_workspace_text_files(path, false)?;
        }
        let mut cmd: Command = Command::new(CARGO);
        cmd.arg(CARGO_FMT).arg("--").arg(path);
        cmd.stdout(Stdio::null()).stderr(Stdio::null());
        let _: ExitStatus = cmd.status().await?;
        Ok(())
    }
}
