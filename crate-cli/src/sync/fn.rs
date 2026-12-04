use super::*;

/// Overwrite a string `Item` in-place, keeping the original decor
/// (whitespace / comments) so the rendered document only differs in the
/// string literal itself.
///
/// # Arguments
///
/// - `&mut Item` - Slot holding the value to replace.
/// - `&str` - New string content.
pub(crate) fn set_item_string_preserving_decor(slot: &mut Item, new_string: &str) {
    let mut replacement: Item = value(new_string);
    if let Some(old_value) = slot.as_value()
        && let Some(new_value) = replacement.as_value_mut()
    {
        *new_value.decor_mut() = old_value.decor().clone();
    }
    *slot = replacement;
}

/// Read the workspace root version from a manifest: prefer
/// `[workspace.package].version`, fall back to `[package].version` (same
/// recognition rule as `execute_bump`).
///
/// # Arguments
///
/// - `&DocumentMut` - Parsed manifest.
///
/// # Returns
///
/// - `Option<String>` - Root version, or `None` when the workspace has no
///   shared version (virtual workspace with per-member versions).
fn read_root_version(doc: &DocumentMut) -> Option<String> {
    let workspace_version: Option<&str> = doc
        .get(TOML_WORKSPACE)
        .and_then(|workspace: &Item| workspace.get(TOML_PACKAGE))
        .and_then(|package: &Item| package.get(TOML_VERSION))
        .and_then(|version_item: &Item| version_item.as_str());
    let package_version: Option<&str> = doc
        .get(TOML_PACKAGE)
        .and_then(|package: &Item| package.get(TOML_VERSION))
        .and_then(|version_item: &Item| version_item.as_str());
    workspace_version
        .or(package_version)
        .map(|version: &str| version.to_string())
}

/// Resolve a member's own version: literal `[package].version`, or the
/// shared workspace version when the member uses `version.workspace = true`.
///
/// # Arguments
///
/// - `&DocumentMut` - Parsed member manifest.
/// - `Option<&str>` - Shared workspace version, if any.
///
/// # Returns
///
/// - `Result<String, SyncError>` - The member's effective version.
fn read_member_version(
    member_doc: &DocumentMut,
    workspace_version: Option<&str>,
) -> Result<String, SyncError> {
    let version_item: &Item = member_doc
        .get(TOML_PACKAGE)
        .and_then(|package: &Item| package.get(TOML_VERSION))
        .ok_or_else(|| SyncError::MemberNameMissing(CARGO_TOML.to_string()))?;
    if let Some(version) = version_item.as_str() {
        return Ok(version.to_string());
    }
    let inherits: bool = version_item
        .get(TOML_WORKSPACE)
        .and_then(|workspace_item: &Item| workspace_item.as_bool())
        .unwrap_or(false);
    if inherits && let Some(version) = workspace_version {
        return Ok(version.to_string());
    }
    Err(SyncError::WorkspaceVersionMissing(CARGO_TOML.to_string()))
}

/// Read `[workspace.members]` list from a workspace manifest.
///
/// # Arguments
///
/// - `&DocumentMut` - Parsed manifest.
///
/// # Returns
///
/// - `Result<Vec<String>, SyncError>` - Member path list, or an error.
fn read_workspace_members(doc: &DocumentMut) -> Result<Vec<String>, SyncError> {
    let members: Vec<String> = doc
        .get(TOML_WORKSPACE)
        .and_then(|workspace: &Item| workspace.get(TOML_MEMBERS))
        .and_then(|members_item: &Item| members_item.as_array())
        .ok_or_else(|| SyncError::WorkspaceMembersMissing(CARGO_TOML.to_string()))?
        .iter()
        .filter_map(|member: &toml_edit::Value| member.as_str().map(|s: &str| s.to_string()))
        .collect();
    Ok(members)
}

/// Read `[package].name` from a single member crate's Cargo.toml.
///
/// # Arguments
///
/// - `&DocumentMut` - Parsed member manifest.
///
/// # Returns
///
/// - `Result<String, SyncError>` - Crate name, or an error if missing.
fn read_member_crate_name(doc: &DocumentMut) -> Result<String, SyncError> {
    let name: String = doc
        .get(TOML_PACKAGE)
        .and_then(|package: &Item| package.get(TOML_NAME))
        .and_then(|name_item: &Item| name_item.as_str())
        .ok_or_else(|| SyncError::MemberNameMissing(CARGO_TOML.to_string()))?
        .to_string();
    Ok(name)
}

/// Indexes `[workspace.dependencies]` path entries once by relative `path` for O(1) lookup.
///
/// # Arguments
///
/// - `&DocumentMut` - Parsed workspace manifest.
///
/// # Returns
///
/// - `HashMap<String, (String, Option<String>)>` - Map from `path` to `(alias, existing_version)`.
fn index_workspace_dep_entries(doc: &DocumentMut) -> HashMap<String, (String, Option<String>)> {
    let mut index: HashMap<String, (String, Option<String>)> = HashMap::new();
    let Some(deps) = doc
        .get(TOML_WORKSPACE)
        .and_then(|workspace: &Item| workspace.get(TOML_DEPENDENCIES))
        .and_then(|deps_item: &Item| deps_item.as_table_like())
    else {
        return index;
    };
    for (alias, entry) in deps.iter() {
        if let Some(path) = entry
            .get(TOML_PATH)
            .and_then(|path_item: &Item| path_item.as_str())
        {
            let existing_version: Option<String> = entry
                .get(TOML_VERSION)
                .and_then(|version_item: &Item| version_item.as_str())
                .map(|version: &str| version.to_string());
            index
                .entry(path.to_string())
                .or_insert_with(|| (alias.to_string(), existing_version));
        }
    }
    index
}

/// Set the entry's `version` field to `workspace_version`, in-place and
/// decor-preserving when the field already exists.
///
/// # Arguments
///
/// - `&mut dyn TableLike` - Mutable `[workspace.dependencies]` table.
/// - `&str` - Dep LHS alias of the entry to update.
/// - `&str` - Workspace version to write into the entry's `version` field.
fn rewrite_entry_version(deps: &mut dyn TableLike, current_alias: &str, workspace_version: &str) {
    let Some(entry) = deps.get_mut(current_alias) else {
        return;
    };
    match entry.get_mut(TOML_VERSION) {
        Some(version_slot) => set_item_string_preserving_decor(version_slot, workspace_version),
        None => {
            if let Some(entry_table) = entry.as_table_like_mut() {
                entry_table.insert(TOML_VERSION, value(workspace_version));
            }
        }
    }
}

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
    let content: String = read_to_string(path).await?;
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
    // A root package (monorepo with `[package]` at the workspace root) can
    // itself be referenced as `path = "."` in `[workspace.dependencies]`;
    // include it so its entry stays aligned with the workspace version.
    let dep_index: HashMap<String, (String, Option<String>)> = index_workspace_dep_entries(&doc);
    let mut member_paths: Vec<String> = Vec::with_capacity(members.len() + 1);
    if doc.get(TOML_PACKAGE).is_some() {
        member_paths.push(".".to_string());
    }
    member_paths.extend(members.iter().cloned());
    let base_dir: &Path = path.parent().unwrap_or_else(|| Path::new("."));
    for member_path in &member_paths {
        let member_manifest_path: PathBuf = base_dir.join(member_path).join(CARGO_TOML);
        if !member_manifest_path.exists() {
            return Err(SyncError::MemberManifestMissing(
                member_manifest_path.display().to_string(),
            ));
        }
        let member_content: String = read_to_string(&member_manifest_path).await?;
        let member_doc: DocumentMut = member_content
            .parse()
            .map_err(|_error: TomlError| SyncError::ManifestParseError)?;
        let canonical_alias: String = read_member_crate_name(&member_doc)?;
        // Homogeneous workspaces (root version exists) align every entry to
        // the root version; heterogeneous virtual workspaces align each
        // entry to the member's own version.
        let target_version: String = match &workspace_version {
            Some(version) => version.clone(),
            None => read_member_version(&member_doc, None)?,
        };
        let (current_alias, existing_version): (String, Option<String>) =
            match dep_index.get(member_path.as_str()) {
                Some((alias, ver)) => (alias.clone(), ver.clone()),
                None => {
                    log::info!(
                        "sync: {} -> no [workspace.dependencies] entry, skipping",
                        member_path
                    );
                    continue;
                }
            };
        let alias_needs_rename: bool = current_alias != canonical_alias;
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
        rewrite_entry_version(deps, &current_alias, &target_version);
        if alias_needs_rename {
            if let Some(entry) = deps.remove(&current_alias) {
                deps.insert(&canonical_alias, entry);
            }
            log::info!(
                "sync: {} renamed {} -> {}",
                member_path,
                current_alias,
                canonical_alias
            );
            renamed_entries.push((current_alias, canonical_alias.clone()));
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
