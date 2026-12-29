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

/// Returns `true` when `line` opens or closes an odd number of TOML triple-quoted delimiters.
///
/// Allows single-line `description = """..."""` entries to remain on the fast path while
/// forcing fallback to a full TOML parser whenever a multiline string actually spans lines.
///
/// # Arguments
///
/// - `&str` - Trimmed single TOML line.
///
/// # Returns
///
/// - `bool` - `true` if `"""` or `'''` appears an odd number of times on `line`.
#[inline]
pub(crate) fn has_unclosed_multiline_quote(line: &str) -> bool {
    if line.contains(TOML_TRIPLE_DQUOTE)
        && !line.matches(TOML_TRIPLE_DQUOTE).count().is_multiple_of(2)
    {
        return true;
    }
    line.contains(TOML_TRIPLE_SQUOTE) && !line.matches(TOML_TRIPLE_SQUOTE).count().is_multiple_of(2)
}

/// Strips a trailing `# ...` TOML comment outside double-quoted strings.
///
/// # Arguments
///
/// - `&str` - Trimmed single TOML line.
///
/// # Returns
///
/// - `&str` - Trimmed line slice with any unquoted comment removed.
#[inline]
pub(crate) fn strip_toml_line_comment(line: &str) -> &str {
    let bytes: &[u8] = line.as_bytes();
    let mut in_quotes: bool = false;
    let mut i: usize = 0;
    while i < bytes.len() {
        let b: u8 = bytes[i];
        if b == TOML_BYTE_DQUOTE {
            in_quotes = !in_quotes;
        } else if b == TOML_BYTE_HASH && !in_quotes {
            return line[..i].trim_end();
        }
        i += 1;
    }
    line
}

/// Parses one line or remainder of a TOML string array (`["a", "b"]` or multiline items) into `out`.
///
/// Returns `Some(true)` once the closing `]` is seen, `Some(false)` when the array continues on the next line,
/// or `None` when escapes, non-string items, or unexpected tokens require full TOML parsing.
///
/// # Arguments
///
/// - `&str` - Array content slice (after `[` on the first line, or full trimmed continuation line).
/// - `&mut Vec<String>` - Output string vector appended in declaration order.
///
/// # Returns
///
/// - `Option<bool>` - `Some(closed)` on fast-path hit, else `None`.
pub(crate) fn parse_toml_string_array_chunk(raw: &str, out: &mut Vec<String>) -> Option<bool> {
    let bytes: &[u8] = raw.as_bytes();
    let len: usize = bytes.len();
    let mut i: usize = 0;
    while i < len {
        let b: u8 = bytes[i];
        if b.is_ascii_whitespace() || b == TOML_BYTE_COMMA {
            i += 1;
            continue;
        }
        if b == TOML_BYTE_HASH {
            return Some(false);
        }
        if b == TOML_BYTE_RBRACKET {
            let tail: &str = raw[i + 1..].trim_start();
            if tail.is_empty() || tail.starts_with('#') {
                return Some(true);
            }
            return None;
        }
        if b != TOML_BYTE_DQUOTE {
            return None;
        }
        i += 1;
        let start: usize = i;
        while i < len && bytes[i] != TOML_BYTE_DQUOTE {
            if bytes[i] == TOML_BYTE_BACKSLASH {
                return None;
            }
            i += 1;
        }
        if i >= len {
            return None;
        }
        out.push(raw[start..i].to_string());
        i += 1;
    }
    Some(false)
}

/// Extracts `path` and optional `version` string literals from a single-line TOML inline dependency table.
///
/// Returns `None` on nested braces, backslash escapes, or non-string `path`/`version` values.
///
/// # Arguments
///
/// - `&str` - Content between `{` and `}` of a `[workspace.dependencies]` inline table.
///
/// # Returns
///
/// - `Option<(Option<&str>, Option<&str>)>` - `(optional_path, optional_version)` on fast-path hit.
fn scan_inline_path_and_version(inner: &str) -> Option<(Option<&str>, Option<&str>)> {
    let bytes: &[u8] = inner.as_bytes();
    let len: usize = bytes.len();
    let mut path_val: Option<&str> = None;
    let mut version_val: Option<&str> = None;
    let mut in_quotes: bool = false;
    let mut bracket_depth: usize = 0;
    let mut start: usize = 0;
    let mut i: usize = 0;
    while i <= len {
        let is_end: bool = i == len;
        let b: u8 = if is_end { TOML_BYTE_COMMA } else { bytes[i] };
        if !is_end {
            if b == TOML_BYTE_BACKSLASH {
                return None;
            }
            if b == TOML_BYTE_DQUOTE {
                in_quotes = !in_quotes;
                i += 1;
                continue;
            }
            if !in_quotes {
                if b == TOML_BYTE_LBRACE || b == TOML_BYTE_RBRACE {
                    return None;
                }
                if b == TOML_BYTE_LBRACKET {
                    bracket_depth += 1;
                    i += 1;
                    continue;
                }
                if b == TOML_BYTE_RBRACKET {
                    bracket_depth = bracket_depth.saturating_sub(1);
                    i += 1;
                    continue;
                }
            }
        }
        if !in_quotes && bracket_depth == 0 && b == TOML_BYTE_COMMA {
            let seg: &str = inner[start..i].trim();
            if let Some((k, v)) = seg.split_once('=') {
                let key: &str = k.trim();
                let val: &str = v.trim();
                if key == TOML_PATH {
                    path_val = Some(parse_simple_toml_quoted(val)?);
                } else if key == TOML_VERSION {
                    version_val = Some(parse_simple_toml_quoted(val)?);
                }
            }
            start = i + 1;
        }
        i += 1;
    }
    if in_quotes || bracket_depth != 0 {
        return None;
    }
    Some((path_val, version_val))
}

/// Byte-level zero-TOML-DOM fast scanner for a workspace root `Cargo.toml`.
///
/// Extracts root version, `[workspace.members]`, `[package]` presence, and (when `collect_deps` is true)
/// `[workspace.dependencies]` path entries in a single pass, returning `None` on complex syntax so callers
/// fall back cleanly to `toml_edit::DocumentMut` or `toml::from_str`.
///
/// # Arguments
///
/// - `&str` - Raw root `Cargo.toml` text.
/// - `bool` - Whether to index `[workspace.dependencies]` path entries.
///
/// # Returns
///
/// - `Option<FastWorkspaceRoot>` - Scanned workspace root metadata on fast-path hit, else `None`.
pub(crate) fn fast_scan_root_workspace_manifest(
    content: &str,
    collect_deps: bool,
) -> Option<FastWorkspaceRoot> {
    let mut section: u8 = 0;
    let mut in_members_array: bool = false;
    let mut saw_workspace: bool = false;
    let mut saw_members: bool = false;
    let mut members: Vec<String> = Vec::new();
    let mut ws_pkg_version: Option<String> = None;
    let mut ws_pkg_edition: Option<String> = None;
    let mut pkg_version: Option<String> = None;
    let mut has_root_package: bool = false;
    let mut dep_index: HashMap<String, (String, Option<String>)> = HashMap::new();
    for raw_line in content.lines() {
        let trimmed: &str = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if has_unclosed_multiline_quote(trimmed) {
            return None;
        }
        if in_members_array {
            let closed: bool = parse_toml_string_array_chunk(trimmed, &mut members)?;
            in_members_array = !closed;
            continue;
        }
        if trimmed.starts_with('[') {
            let header: &str = strip_toml_line_comment(trimmed);
            if header == TOML_SEC_WORKSPACE {
                section = 1;
                saw_workspace = true;
            } else if header == TOML_SEC_WORKSPACE_PKG {
                section = 2;
                saw_workspace = true;
            } else if header == TOML_SEC_PACKAGE {
                section = 3;
                has_root_package = true;
            } else if header == TOML_SEC_WORKSPACE_DEPS {
                section = 4;
                saw_workspace = true;
            } else if collect_deps && header.starts_with(TOML_PREFIX_WORKSPACE_DEPS_SUB) {
                return None;
            } else {
                section = 0;
            }
            continue;
        }
        if section == 0 {
            continue;
        }
        let line: &str = strip_toml_line_comment(trimmed);
        let Some((lhs, rhs)) = line.split_once('=') else {
            if section == 4 {
                return None;
            }
            continue;
        };
        let key: &str = lhs.trim();
        let val: &str = rhs.trim();
        if section == 1 {
            if key == TOML_MEMBERS {
                saw_members = true;
                let after_open: &str = val.strip_prefix('[')?;
                let closed: bool = parse_toml_string_array_chunk(after_open, &mut members)?;
                in_members_array = !closed;
            }
        } else if section == 2 {
            if key == TOML_VERSION {
                ws_pkg_version = Some(parse_simple_toml_quoted(val)?.to_string());
            } else if key == TOML_EDITION {
                ws_pkg_edition = Some(parse_simple_toml_quoted(val)?.to_string());
            }
        } else if section == 3 {
            if key == TOML_VERSION {
                pkg_version = parse_simple_toml_quoted(val).map(str::to_string);
            }
        } else if collect_deps {
            if let Some(inner) = val
                .strip_prefix('{')
                .and_then(|s: &str| s.strip_suffix('}'))
            {
                let (path_opt, ver_opt): (Option<&str>, Option<&str>) =
                    scan_inline_path_and_version(inner)?;
                if let Some(path_str) = path_opt {
                    dep_index
                        .entry(path_str.to_string())
                        .or_insert_with(|| (key.to_string(), ver_opt.map(str::to_string)));
                }
            } else if parse_simple_toml_quoted(val).is_none() {
                return None;
            }
        }
    }
    if in_members_array {
        return None;
    }
    Some(FastWorkspaceRoot {
        workspace_version: ws_pkg_version.or(pkg_version),
        workspace_edition: ws_pkg_edition,
        members,
        saw_workspace,
        saw_members,
        has_root_package,
        dep_index,
    })
}

/// Extracts an unescaped double-quoted TOML string literal, ignoring any trailing `#` comment.
///
/// Returns `None` on non-string values, backslash escapes, or unexpected trailing tokens.
///
/// # Arguments
///
/// - `&str` - Right-hand side of a TOML key-value assignment.
///
/// # Returns
///
/// - `Option<&str>` - Inner string slice when trivially unescaped, else `None`.
#[inline]
pub(crate) fn parse_simple_toml_quoted(raw: &str) -> Option<&str> {
    let rest: &str = raw.trim_start().strip_prefix('"')?;
    let bytes: &[u8] = rest.as_bytes();
    let mut i: usize = 0;
    while i < bytes.len() {
        let b: u8 = bytes[i];
        if b == TOML_BYTE_BACKSLASH {
            return None;
        }
        if b == TOML_BYTE_DQUOTE {
            let tail: &str = rest[i + 1..].trim_start();
            if tail.is_empty() || tail.starts_with('#') {
                return Some(&rest[..i]);
            }
            return None;
        }
        i += 1;
    }
    None
}

/// Byte-level fast scanner extracting `[package].name` and optional literal `[package].version` without a TOML DOM.
///
/// Returns `None` on multiline strings, subtables, or missing `[package].name` so callers fall back to `DocumentMut`.
///
/// # Arguments
///
/// - `&str` - Raw member `Cargo.toml` text.
///
/// # Returns
///
/// - `Option<(String, Option<String>)>` - `(package_name, optional_literal_version)` on fast-path hit.
pub(crate) fn fast_scan_package_name_version(content: &str) -> Option<(String, Option<String>)> {
    let mut in_package: bool = false;
    let mut name: Option<String> = None;
    let mut version: Option<String> = None;
    for raw_line in content.lines() {
        let line: &str = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if has_unclosed_multiline_quote(line) {
            return None;
        }
        if line.starts_with('[') {
            in_package = line == TOML_SEC_PACKAGE;
            continue;
        }
        if !in_package {
            continue;
        }
        let Some((lhs, rhs)) = line.split_once('=') else {
            continue;
        };
        let key: &str = lhs.trim();
        if key == TOML_NAME {
            name = Some(parse_simple_toml_quoted(rhs)?.to_string());
        } else if key == TOML_VERSION {
            version = parse_simple_toml_quoted(rhs).map(str::to_string);
        }
    }
    Some((name?, version))
}

/// Reads a member manifest's `[package].name` and resolves the target version synchronously.
///
/// Uses [`fast_scan_package_name_version`] to bypass `toml_edit::DocumentMut` on standard manifests,
/// falling back to full TOML parsing on complex or malformed manifests.
///
/// # Arguments
///
/// - `&Path` - Member `Cargo.toml` path.
/// - `Option<&str>` - Shared workspace root version, or `None` for heterogeneous virtual workspaces.
///
/// # Returns
///
/// - `Result<(String, String), SyncError>` - `(crate_name, target_version)` or sync error.
pub(crate) fn read_member_name_and_version_sync(
    manifest_path: &Path,
    workspace_version: Option<&str>,
) -> Result<(String, String), SyncError> {
    let content: String = match fs::read_to_string(manifest_path) {
        Ok(text) => text,
        Err(err) if err.kind() == ErrorKind::NotFound => {
            return Err(SyncError::MemberManifestMissing(
                manifest_path.display().to_string(),
            ));
        }
        Err(err) => return Err(SyncError::IoError(err)),
    };
    if let Some((name, member_ver)) = fast_scan_package_name_version(&content) {
        if let Some(ws_ver) = workspace_version {
            return Ok((name, ws_ver.to_string()));
        }
        if let Some(m_ver) = member_ver {
            return Ok((name, m_ver));
        }
    }
    let member_doc: DocumentMut = content
        .parse()
        .map_err(|_error: TomlError| SyncError::ManifestParseError)?;
    let name: String = read_member_crate_name(&member_doc)?;
    let target_version: String = match workspace_version {
        Some(ws_ver) => ws_ver.to_string(),
        None => read_member_version(&member_doc)?,
    };
    Ok((name, target_version))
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
