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
    let mut new_value: toml_edit::Value = new_string.into();
    if let Some(old_value) = slot.as_value() {
        *new_value.decor_mut() = old_value.decor().clone();
    }
    *slot = Item::Value(new_value);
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
pub(crate) fn read_root_version(doc: &DocumentMut) -> Option<String> {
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

/// Resolve a member's own literal `[package].version` for heterogeneous virtual workspaces.
///
/// # Arguments
///
/// - `&DocumentMut` - Parsed member manifest.
///
/// # Returns
///
/// - `Result<String, SyncError>` - The member's literal version.
pub(crate) fn read_member_version(member_doc: &DocumentMut) -> Result<String, SyncError> {
    let version_item: &Item = member_doc
        .get(TOML_PACKAGE)
        .and_then(|package: &Item| package.get(TOML_VERSION))
        .ok_or_else(|| SyncError::MemberNameMissing(CARGO_TOML.to_string()))?;
    version_item
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| SyncError::WorkspaceVersionMissing(CARGO_TOML.to_string()))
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
pub(crate) fn read_workspace_members(doc: &DocumentMut) -> Result<Vec<String>, SyncError> {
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
pub(crate) fn read_member_crate_name(doc: &DocumentMut) -> Result<String, SyncError> {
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
pub(crate) fn index_workspace_dep_entries(
    doc: &DocumentMut,
) -> HashMap<String, (String, Option<String>)> {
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
///
/// # Returns
///
/// - `Result<(), SyncError>` - `Ok(())` once updated, or `SyncError::ManifestParseError` if the entry is not a table.
pub(crate) fn rewrite_entry_version(
    deps: &mut dyn TableLike,
    current_alias: &str,
    workspace_version: &str,
) -> Result<(), SyncError> {
    let entry_table: &mut dyn TableLike = deps
        .get_mut(current_alias)
        .and_then(|entry: &mut Item| entry.as_table_like_mut())
        .ok_or(SyncError::ManifestParseError)?;
    match entry_table.get_mut(TOML_VERSION) {
        Some(version_slot) => set_item_string_preserving_decor(version_slot, workspace_version),
        None => {
            entry_table.insert(TOML_VERSION, value(workspace_version));
        }
    }
    Ok(())
}
