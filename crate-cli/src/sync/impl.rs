use super::*;

/// Static methods for [`SyncRunner`].
impl SyncRunner {
    /// Align every local path entry under `[workspace.dependencies]` with the
    /// workspace root version, and (optionally) the dep alias with the member
    /// crate's actual `[package].name`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Path to the workspace root Cargo.toml.
    ///
    /// # Returns
    ///
    /// - `Result<SyncReport, SyncError>` - Summary of what was rewritten.
    ///
    /// # Behavior
    ///
    /// * Reads the root version via `read_root_version` (workspace package
    ///   version first, plain package version as fallback). Errors out if
    ///   neither exists.
    /// * Reads `[workspace.members]`. Errors out if it is missing.
    /// * When the root manifest also has `[package]` (monorepo with a root
    ///   package), the root package itself is processed first as member path
    ///   the workspace root itself, so a `path` entry pointing at the root
    ///   stays aligned too.
    /// * For each member path:
    ///     1. Opens `<member_path>/Cargo.toml` and reads its `[package].name`.
    ///     2. Locates the existing `[workspace.dependencies]` entry whose
    ///        `path = \"<member_path>\"` and captures its current LHS alias.
    ///     3. If the entry is already aligned (alias + version both
    ///        correct), skip it.
    ///     4. Otherwise rewrite the entry in-place: align `version` to the
    ///        root version, and rename the LHS alias to match the crate's
    ///        `[package].name` when the alias differs.
    /// * Edits are applied on a `toml_edit::DocumentMut`, so comments, key
    ///   order and inline-table formatting outside the edited values are
    ///   preserved byte-for-byte.
    /// * `file_changed` is true iff at least one rename or version-rewrite
    ///   actually happened (so a no-op run is genuinely idempotent and
    ///   does not write the file).
    pub async fn execute_sync(manifest_path: &str) -> Result<SyncReport, SyncError> {
        let path: &Path = Path::new(manifest_path);
        let content: String = fs::read_to_string(path)?;
        let base_dir: &Path = path.parent().unwrap_or(Path::new("."));
        if let Some(fast_root) = fast_scan_root_workspace_manifest(&content, true)
            && fast_root.saw_members
        {
            if fast_root.members.is_empty() {
                log::info!("sync: no workspace members, nothing to do");
                return Ok(SyncReport {
                    workspace_version: fast_root.workspace_version.unwrap_or_default(),
                    renamed_entries: Vec::new(),
                    versioned_entries: Vec::new(),
                    file_changed: false,
                });
            }
            let mut member_paths: Vec<String> = Vec::with_capacity(fast_root.members.len() + 1);
            if fast_root.has_root_package {
                member_paths.push(".".to_string());
            }
            member_paths.extend(fast_root.members.iter().cloned());
            let mut all_aligned: bool = true;
            for member_path in &member_paths {
                let member_manifest_path: PathBuf = base_dir.join(member_path).join(CARGO_TOML);
                if let Some((current_alias, existing_version)) =
                    fast_root.dep_index.get(member_path.as_str())
                {
                    let (canonical_alias, target_version): (String, String) =
                        read_member_name_and_version_sync(
                            &member_manifest_path,
                            fast_root.workspace_version.as_deref(),
                        )?;
                    if current_alias.as_str() != canonical_alias.as_str()
                        || existing_version.as_deref() != Some(target_version.as_str())
                    {
                        all_aligned = false;
                        break;
                    }
                } else if !member_manifest_path.exists() {
                    return Err(SyncError::MemberManifestMissing(
                        member_manifest_path.display().to_string(),
                    ));
                }
            }
            if all_aligned {
                let report_version: String = fast_root
                    .workspace_version
                    .unwrap_or_else(|| REPORT_PER_MEMBER_VERSION.to_string());
                log::info!("sync: already in sync: v{}", report_version);
                return Ok(SyncReport {
                    workspace_version: report_version,
                    renamed_entries: Vec::new(),
                    versioned_entries: Vec::new(),
                    file_changed: false,
                });
            }
        }
        let mut doc: DocumentMut = content
            .parse()
            .map_err(|_error: TomlError| SyncError::ManifestParseError)?;
        let workspace_version: Option<String> = read_root_version(&doc);
        let members: Vec<String> = read_workspace_members(&doc)?;
        if members.is_empty() {
            log::info!("sync: no workspace members, nothing to do");
            return Ok(SyncReport {
                workspace_version: workspace_version.unwrap_or_default(),
                renamed_entries: Vec::new(),
                versioned_entries: Vec::new(),
                file_changed: false,
            });
        }
        let mut renamed_entries: Vec<(String, String)> = Vec::new();
        let mut versioned_entries: Vec<(String, String)> = Vec::new();
        let mut needs_rewrite: bool = false;
        let dep_index: HashMap<String, (String, Option<String>)> =
            index_workspace_dep_entries(&doc);
        let mut member_paths: Vec<String> = Vec::with_capacity(members.len() + 1);
        if doc.get(TOML_PACKAGE).is_some() {
            member_paths.push(".".to_string());
        }
        member_paths.extend(members.iter().cloned());
        for member_path in &member_paths {
            let member_manifest_path: PathBuf = base_dir.join(member_path).join(CARGO_TOML);
            let Some((current_alias, existing_version)) = dep_index.get(member_path.as_str())
            else {
                if !member_manifest_path.exists() {
                    return Err(SyncError::MemberManifestMissing(
                        member_manifest_path.display().to_string(),
                    ));
                }
                log::info!(
                    "sync: {} -> no [workspace.dependencies] entry, skipping",
                    member_path
                );
                continue;
            };
            let (canonical_alias, target_version): (String, String) =
                read_member_name_and_version_sync(
                    &member_manifest_path,
                    workspace_version.as_deref(),
                )?;
            let alias_needs_rename: bool = current_alias.as_str() != canonical_alias.as_str();
            let version_needs_rewrite: bool =
                existing_version.as_deref() != Some(target_version.as_str());
            if !alias_needs_rename && !version_needs_rewrite {
                continue;
            }
            needs_rewrite = true;
            let deps: &mut dyn TableLike = doc
                .get_mut(TOML_WORKSPACE)
                .and_then(|workspace: &mut Item| workspace.get_mut(TOML_DEPENDENCIES))
                .and_then(|deps_item: &mut Item| deps_item.as_table_like_mut())
                .ok_or(SyncError::ManifestParseError)?;
            rewrite_entry_version(deps, current_alias, &target_version)?;
            if alias_needs_rename {
                let entry: Item = deps
                    .remove(current_alias)
                    .ok_or(SyncError::ManifestParseError)?;
                deps.insert(&canonical_alias, entry);
                log::info!(
                    "sync: {} renamed {} -> {}",
                    member_path,
                    current_alias,
                    canonical_alias
                );
                renamed_entries.push((current_alias.clone(), canonical_alias.clone()));
            } else {
                log::info!(
                    "sync: {} -> {} v{}",
                    member_path,
                    canonical_alias,
                    target_version
                );
            }
            versioned_entries.push((member_path.clone(), canonical_alias));
        }
        let file_changed: bool = needs_rewrite;
        let report_version: String =
            workspace_version.unwrap_or_else(|| REPORT_PER_MEMBER_VERSION.to_string());
        if file_changed {
            write(path, doc.to_string()).await?;
            log::info!(
                "sync: wrote {} entries to v{}",
                versioned_entries.len(),
                report_version
            );
        } else {
            log::info!("sync: already in sync: v{}", report_version);
        }
        Ok(SyncReport {
            workspace_version: report_version,
            renamed_entries,
            versioned_entries,
            file_changed,
        })
    }
}
