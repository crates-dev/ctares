use super::*;

/// Byte-level surgical fast path bumping `[workspace.package].version` or `[package].version` without a TOML DOM.
///
/// Preserves every comment, blank line, and formatting byte outside the quoted version literal.
/// Returns `None` for virtual workspaces, multiline strings, non-string versions, or malformed manifests
/// so the caller falls back transparently to `toml_edit::DocumentMut`.
///
/// # Arguments
///
/// - `&str` - Raw `Cargo.toml` text.
/// - `&BumpVersionType` - Version bump strategy.
///
/// # Returns
///
/// - `Option<(String, String)>` - `(new_version, updated_manifest)` on fast-path hit, else `None`.
pub(crate) fn fast_bump_manifest_version(
    content: &str,
    bump_type: &BumpVersionType,
) -> Option<(String, String)> {
    let bytes: &[u8] = content.as_bytes();
    let total_len: usize = bytes.len();
    let mut section: u8 = 0;
    let mut has_root_package: bool = false;
    let mut has_members: bool = false;
    let mut ws_pkg_span: Option<(usize, usize)> = None;
    let mut pkg_span: Option<(usize, usize)> = None;
    let mut pos: usize = 0;
    while pos < total_len {
        let line_start: usize = pos;
        while pos < total_len && bytes[pos] != TOML_BYTE_LF {
            pos += 1;
        }
        let line_end: usize = if pos > line_start && bytes[pos - 1] == TOML_BYTE_CR {
            pos - 1
        } else {
            pos
        };
        if pos < total_len {
            pos += 1;
        }
        let raw_line: &str = &content[line_start..line_end];
        let lead_ws: usize = raw_line.len() - raw_line.trim_start().len();
        let trimmed: &str = raw_line[lead_ws..].trim_end();
        if trimmed.is_empty() || trimmed.as_bytes()[0] == TOML_BYTE_HASH {
            continue;
        }
        if has_unclosed_multiline_quote(trimmed) {
            return None;
        }
        if trimmed.as_bytes()[0] == TOML_BYTE_LBRACKET {
            let header: &str = strip_toml_line_comment(trimmed);
            if header == TOML_SEC_WORKSPACE_PKG {
                section = 1;
            } else if header == TOML_SEC_PACKAGE {
                section = 2;
                has_root_package = true;
            } else if header == TOML_SEC_WORKSPACE {
                section = 3;
            } else {
                section = 0;
            }
            continue;
        }
        if section == 0 {
            continue;
        }
        let no_comment: &str = strip_toml_line_comment(trimmed);
        let Some(eq_rel) = no_comment.find('=') else {
            continue;
        };
        let key: &str = no_comment[..eq_rel].trim();
        let rhs: &str = &no_comment[eq_rel + 1..];
        if section == 3 {
            if key == TOML_MEMBERS {
                has_members = true;
            }
            continue;
        }
        if key != TOML_VERSION {
            continue;
        }
        let lit: &str = parse_simple_toml_quoted(rhs)?;
        let rhs_ws: usize = rhs.len() - rhs.trim_start().len();
        let val_start: usize = line_start + lead_ws + eq_rel + 1 + rhs_ws + 1;
        let val_end: usize = val_start + lit.len();
        if section == 1 {
            ws_pkg_span = Some((val_start, val_end));
        } else {
            pkg_span = Some((val_start, val_end));
        }
    }
    if ws_pkg_span.is_none() && !has_root_package && has_members {
        return None;
    }
    let (val_start, val_end): (usize, usize) = ws_pkg_span.or(pkg_span)?;
    let new_version: String = bump_version_str(&content[val_start..val_end], bump_type)?;
    let mut updated: String =
        String::with_capacity(content.len() - (val_end - val_start) + new_version.len());
    updated.push_str(&content[..val_start]);
    updated.push_str(&new_version);
    updated.push_str(&content[val_end..]);
    Some((new_version, updated))
}

/// Parse a version string into Version struct
///
/// # Arguments
///
/// - `&str` - The version string to parse (e.g. 0.1.0 or 0.1.0-alpha)
///
/// # Returns
///
/// - `Option<Version>` - Parsed version if successful, None otherwise
pub(crate) fn parse_version(version_str: &str) -> Option<Version> {
    let (version_part, prerelease): (&str, Option<String>) = match version_str.split_once('-') {
        Some((base, pre)) => {
            let first_pre: &str = pre.split('-').next().unwrap_or(pre);
            (base, Some(first_pre.to_string()))
        }
        None => (version_str, None),
    };
    let mut nums: Split<'_, char> = version_part.split('.');
    let major: u64 = nums.next()?.parse().ok()?;
    let minor: u64 = nums.next()?.parse().ok()?;
    let patch: u64 = nums.next()?.parse().ok()?;
    if nums.next().is_some() {
        return None;
    }
    Some(Version {
        major,
        minor,
        patch,
        prerelease,
    })
}

/// Parse pre-release identifier to extract type and number
///
/// # Arguments
///
/// - `&str` - The pre-release string (e.g. alpha, alpha.1, beta.2)
///
/// # Returns
///
/// - `(&str, u64)` - Tuple of (pre_release_type, number)
pub(crate) fn parse_prerelease(prerelease: &str) -> (&str, u64) {
    let mut parts: Split<'_, char> = prerelease.split('.');
    let pre_type: &str = parts.next().unwrap_or(prerelease);
    let number: u64 = parts.next().and_then(|s: &str| s.parse().ok()).unwrap_or(0);
    (pre_type, number)
}

/// Get the next pre-release version string
///
/// # Arguments
///
/// - `Option<&String>` - Current pre-release identifier
/// - `&str` - Target pre-release type (alpha, beta, rc)
///
/// # Returns
///
/// - `String` - The new pre-release identifier
pub(crate) fn get_next_prerelease(current: Option<&String>, target_type: &str) -> String {
    match current {
        Some(pre) => {
            let (pre_type, number): (&str, u64) = parse_prerelease(pre);
            if pre_type == target_type && number > 0 {
                return format!("{}.{}", target_type, number + 1);
            }
            format!("{target_type}.1")
        }
        None => target_type.to_string(),
    }
}

/// Convert Version back to string representation
///
/// # Arguments
///
/// - `&Version` - The Version struct to convert
///
/// # Returns
///
/// - `String` - Version string (e.g. 0.1.0 or 0.1.0-alpha)
pub(crate) fn version_to_string(version: &Version) -> String {
    let base: String = format!("{}.{}.{}", version.major, version.minor, version.patch);
    match &version.prerelease {
        Some(pre) => format!("{base}-{pre}"),
        None => base,
    }
}

/// Apply version bump according to the specified type
///
/// # Arguments
///
/// - `&Version` - The current version
/// - `&BumpVersionType` - The type of version bump to apply
///
/// # Returns
///
/// - `Version` - The new version after bumping
pub(crate) fn bump_version(version: &Version, bump_type: &BumpVersionType) -> Version {
    match bump_type {
        BumpVersionType::Patch => Version {
            major: version.major,
            minor: version.minor,
            patch: version.patch + 1,
            prerelease: None,
        },
        BumpVersionType::Minor => Version {
            major: version.major,
            minor: version.minor + 1,
            patch: 0,
            prerelease: None,
        },
        BumpVersionType::Major => Version {
            major: version.major + 1,
            minor: 0,
            patch: 0,
            prerelease: None,
        },
        BumpVersionType::Release => Version {
            major: version.major,
            minor: version.minor,
            patch: version.patch,
            prerelease: None,
        },
        BumpVersionType::Alpha => {
            let prerelease: String =
                get_next_prerelease(version.prerelease.as_ref(), PRERELEASE_ALPHA);
            Version {
                major: version.major,
                minor: version.minor,
                patch: version.patch,
                prerelease: Some(prerelease),
            }
        }
        BumpVersionType::Beta => {
            let prerelease: String =
                get_next_prerelease(version.prerelease.as_ref(), PRERELEASE_BETA);
            Version {
                major: version.major,
                minor: version.minor,
                patch: version.patch,
                prerelease: Some(prerelease),
            }
        }
        BumpVersionType::Rc => {
            let prerelease: String = get_next_prerelease(version.prerelease.as_ref(), "rc");
            Version {
                major: version.major,
                minor: version.minor,
                patch: version.patch,
                prerelease: Some(prerelease),
            }
        }
    }
}

/// Parse, bump and re-render a version string in one step
///
/// # Arguments
///
/// - `&str` - Current version string (e.g. 0.1.0 or 0.1.0-alpha.1)
/// - `&BumpVersionType` - The type of version bump to apply
///
/// # Returns
///
/// - `Option<String>` - New version string, or None if parsing fails
pub(crate) fn bump_version_str(version_str: &str, bump_type: &BumpVersionType) -> Option<String> {
    let version: Version = parse_version(version_str)?;
    Some(version_to_string(&bump_version(&version, bump_type)))
}

/// Expand one `[workspace.members]` entry into member directories
///
/// Plain relative paths resolve against the workspace root; a trailing
/// `/*` glob expands to every immediate subdirectory that contains a
/// Cargo.toml, sorted by path for deterministic behavior.
///
/// # Arguments
///
/// - `&Path` - Workspace root directory
/// - `&str` - Raw members entry (e.g. core or crates/*)
///
/// # Returns
///
/// - `Vec<PathBuf>` - Resolved member directories
pub(crate) fn expand_member_entry(root_dir: &Path, entry: &str) -> Vec<PathBuf> {
    match entry.strip_suffix("/*") {
        Some(prefix) => {
            let mut dirs: Vec<PathBuf> = Vec::new();
            if let Ok(entries) = fs::read_dir(root_dir.join(prefix)) {
                for entry in entries.flatten() {
                    let path: PathBuf = entry.path();
                    if path.is_dir() && path.join(CARGO_TOML).exists() {
                        dirs.push(path);
                    }
                }
            }
            dirs.sort();
            dirs
        }
        None => vec![root_dir.join(entry)],
    }
}

/// Realign the `version` field of every local path dependency in a
/// dependency table with freshly bumped member versions
///
/// Only entries whose `path` resolves to a bumped member directory and
/// that already carry a `version` field are rewritten; path-only entries
/// (deliberate dev-dependency style) are left untouched.
///
/// # Arguments
///
/// - `&mut dyn TableLike` - Dependency table to scan
/// - `&Path` - Base directory that relative `path` values resolve against
/// - `&HashMap<PathBuf, String>` - Map of bumped member canonical directories to new versions
///
/// # Returns
///
/// - `bool` - True if at least one entry was rewritten
pub(crate) fn realign_dep_versions(
    deps: &mut dyn TableLike,
    base_dir: &Path,
    bumped: &HashMap<PathBuf, String>,
) -> bool {
    let mut changed: bool = false;
    for (_alias, entry) in deps.iter_mut() {
        let Some(dep_path) = entry
            .get(TOML_PATH)
            .and_then(|path_item: &Item| path_item.as_str())
        else {
            continue;
        };
        let Ok(canonical) = base_dir.join(dep_path).canonicalize() else {
            continue;
        };
        let Some(new_version) = bumped.get(&canonical) else {
            continue;
        };
        let Some(version_slot) = entry
            .as_table_like_mut()
            .and_then(|table: &mut dyn TableLike| table.get_mut(TOML_VERSION))
        else {
            continue;
        };
        if version_slot.as_str() == Some(new_version.as_str()) {
            continue;
        }
        set_item_string_preserving_decor(version_slot, new_version);
        changed = true;
    }
    changed
}

/// Parses a manifest document and reports its display path on TOML parse failure.
///
/// # Arguments
///
/// - `&Path` - Path to the manifest being parsed.
/// - `&str` - Raw manifest contents.
///
/// # Returns
///
/// - `Result<DocumentMut, Box<dyn error::Error>>` - Parsed document or formatted parse error.
pub(crate) fn parse_manifest_doc(
    path: &Path,
    content: &str,
) -> Result<DocumentMut, Box<dyn error::Error>> {
    content
        .parse()
        .map_err(|e: TomlError| format!("failed to parse {}: {}", path.display(), e).into())
}

/// Realign member-to-member path dependency versions inside one member
/// manifest, across `[dependencies]` / `[dev-dependencies]` /
/// `[build-dependencies]` and their `[target.*]` variants
///
/// # Arguments
///
/// - `&Path` - Member directory that relative dep paths resolve against
/// - `&Path` - Member Cargo.toml path
/// - `&HashMap<PathBuf, String>` - Map of bumped member canonical directories to new versions
///
/// # Returns
///
/// - `Result<(), Box<dyn error::Error>>` - Success or error
pub(crate) async fn realign_member_manifest(
    member_dir: &Path,
    member_manifest_path: &Path,
    bumped: &HashMap<PathBuf, String>,
) -> Result<(), Box<dyn error::Error>> {
    let member_content: String = read_to_string(member_manifest_path).await?;
    let mut member_doc: DocumentMut = parse_manifest_doc(member_manifest_path, &member_content)?;
    let mut changed: bool = false;
    for section in [
        TOML_DEPENDENCIES,
        TOML_DEV_DEPENDENCIES,
        TOML_BUILD_DEPENDENCIES,
    ] {
        if let Some(deps) = member_doc
            .get_mut(section)
            .and_then(|deps_item: &mut Item| deps_item.as_table_like_mut())
        {
            changed |= realign_dep_versions(deps, member_dir, bumped);
        }
    }
    if let Some(targets) = member_doc
        .get_mut(TOML_TARGET)
        .and_then(|target_item: &mut Item| target_item.as_table_like_mut())
    {
        let target_keys: Vec<String> = targets
            .iter()
            .map(|(key, _target_value): (&str, &Item)| key.to_string())
            .collect();
        for target_key in target_keys {
            let Some(target_table) = targets
                .get_mut(&target_key)
                .and_then(|target_item: &mut Item| target_item.as_table_like_mut())
            else {
                continue;
            };
            for section in [
                TOML_DEPENDENCIES,
                TOML_DEV_DEPENDENCIES,
                TOML_BUILD_DEPENDENCIES,
            ] {
                if let Some(deps) = target_table
                    .get_mut(section)
                    .and_then(|deps_item: &mut Item| deps_item.as_table_like_mut())
                {
                    changed |= realign_dep_versions(deps, member_dir, bumped);
                }
            }
        }
    }
    if changed {
        write(member_manifest_path, member_doc.to_string()).await?;
    }
    Ok(())
}

/// Bump every workspace member's own `[package].version` and realign all
/// local path dependency versions with the results
///
/// Used for virtual-workspace repositories where members carry
/// independent versions (no `[workspace.package].version` and no root
/// `[package]`). Members using `version.workspace = true` are skipped.
///
/// # Arguments
///
/// - `&Path` - Workspace root Cargo.toml path
/// - `&mut DocumentMut` - Parsed root manifest, updated and written when a
///   `[workspace.dependencies]` entry needs realigning
/// - `&BumpVersionType` - Type of version bump to apply to each member
///
/// # Returns
///
/// - `Result<String, Box<dyn error::Error>>` - Summary string
pub(crate) async fn bump_workspace_members(
    root_path: &Path,
    doc: &mut DocumentMut,
    bump_type: &BumpVersionType,
) -> Result<String, Box<dyn error::Error>> {
    let root_dir: &Path = root_path.parent().unwrap_or(Path::new("."));
    let member_entries: Vec<String> = doc
        .get(TOML_WORKSPACE)
        .and_then(|workspace: &Item| workspace.get(TOML_MEMBERS))
        .and_then(|members_item: &Item| members_item.as_array())
        .map(|members: &Array| {
            members
                .iter()
                .filter_map(|member: &toml_edit::Value| {
                    member.as_str().map(|s: &str| s.to_string())
                })
                .collect()
        })
        .unwrap_or_default();
    let mut member_dirs: Vec<PathBuf> = Vec::new();
    for entry in &member_entries {
        member_dirs.extend(expand_member_entry(root_dir, entry));
    }
    member_dirs.sort();
    member_dirs.dedup();
    let mut bumped: HashMap<PathBuf, String> = HashMap::with_capacity(member_dirs.len());
    for dir in &member_dirs {
        let member_manifest_path: PathBuf = dir.join(CARGO_TOML);
        if !member_manifest_path.exists() {
            return Err(format!(
                "member manifest not found: {}",
                member_manifest_path.display()
            )
            .into());
        }
        let member_content: String = read_to_string(&member_manifest_path).await?;
        let mut member_doc: DocumentMut =
            parse_manifest_doc(&member_manifest_path, &member_content)?;
        let version_slot: &mut Item = member_doc
            .get_mut(TOML_PACKAGE)
            .and_then(|package: &mut Item| package.as_table_like_mut())
            .and_then(|package: &mut dyn TableLike| package.get_mut(TOML_VERSION))
            .ok_or_else(|| -> Box<dyn error::Error> {
                format!(
                    "package.version not found in {}",
                    member_manifest_path.display()
                )
                .into()
            })?;
        let Some(old_version) = version_slot.as_str().map(|s: &str| s.to_string()) else {
            continue;
        };
        let new_version: String =
            bump_version_str(&old_version, bump_type).ok_or_else(|| -> Box<dyn error::Error> {
                format!("failed to parse version: {}", old_version).into()
            })?;
        set_item_string_preserving_decor(version_slot, &new_version);
        write(&member_manifest_path, member_doc.to_string()).await?;
        log::info!(
            "bump: {} -> {}",
            member_manifest_path.display(),
            new_version
        );
        bumped.insert(dir.canonicalize()?, new_version);
    }
    if bumped.is_empty() {
        return Ok(REPORT_ZERO_WORKSPACE_MEMBERS.to_string());
    }
    let root_changed: bool = doc
        .get_mut(TOML_WORKSPACE)
        .and_then(|workspace: &mut Item| workspace.get_mut(TOML_DEPENDENCIES))
        .and_then(|deps_item: &mut Item| deps_item.as_table_like_mut())
        .is_some_and(|deps: &mut dyn TableLike| realign_dep_versions(deps, root_dir, &bumped));
    if root_changed {
        write(root_path, doc.to_string()).await?;
    }
    for dir in &member_dirs {
        realign_member_manifest(dir, &dir.join(CARGO_TOML), &bumped).await?;
    }
    Ok(format!("{} workspace members", bumped.len()))
}
