use super::*;

/// Scans top-level fields of a single-line TOML inline dependency table `{ ... }`.
///
/// Returns `(has_path, has_workspace_true, has_version)` or `None` if nested braces/escapes require full TOML parsing.
///
/// # Arguments
///
/// - `&str` - Trimmed content between `{` and `}` of an inline dependency table.
///
/// # Returns
///
/// - `Option<(bool, bool, bool)>` - `(has_path, has_workspace_true, has_version)` on fast-path hit.
fn scan_inline_dep_flags(inner: &str) -> Option<(bool, bool, bool)> {
    let bytes: &[u8] = inner.as_bytes();
    let len: usize = bytes.len();
    let mut has_path: bool = false;
    let mut has_workspace: bool = false;
    let mut has_version: bool = false;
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
                    has_path = true;
                } else if key == TOML_WORKSPACE {
                    has_workspace = val == TOML_TRUE;
                } else if key == TOML_VERSION {
                    has_version = true;
                }
            }
            start = i + 1;
        }
        i += 1;
    }
    if in_quotes || bracket_depth != 0 {
        return None;
    }
    Some((has_path, has_workspace, has_version))
}

/// Byte-level zero-TOML-DOM fast parser extracting [`Package`] metadata from a standard `Cargo.toml`.
///
/// Returns `None` whenever multiline strings, subtables (`[dependencies.foo]`), or non-boolean `publish`
/// values appear so callers fall back transparently to `toml::from_str`.
///
/// # Arguments
///
/// - `&str` - Raw package `Cargo.toml` text.
/// - `&Path` - Path to the package `Cargo.toml`.
/// - `Option<&str>` - Workspace root `[workspace.package].version`, if any.
///
/// # Returns
///
/// - `Option<Package>` - Parsed package metadata on fast-path hit, else `None`.
fn fast_parse_package_manifest(
    content: &str,
    manifest_path: &Path,
    workspace_version: Option<&str>,
) -> Option<Package> {
    let mut section: u8 = 0;
    let mut name: Option<String> = None;
    let mut version: Option<String> = None;
    let mut publish: bool = true;
    let mut local_dependencies: Vec<String> = Vec::new();
    for raw_line in content.lines() {
        let trimmed: &str = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if has_unclosed_multiline_quote(trimmed) {
            return None;
        }
        if trimmed.starts_with('[') {
            if trimmed == TOML_SEC_PACKAGE {
                section = 1;
            } else if trimmed == TOML_SEC_DEPS || trimmed == TOML_SEC_BUILD_DEPS {
                section = 2;
            } else if trimmed == TOML_SEC_DEV_DEPS {
                section = 3;
            } else if trimmed.starts_with(TOML_PREFIX_PACKAGE_SUB)
                || trimmed.starts_with(TOML_PREFIX_DEPS_SUB)
                || trimmed.starts_with(TOML_PREFIX_BUILD_DEPS_SUB)
                || trimmed.starts_with(TOML_PREFIX_DEV_DEPS_SUB)
                || trimmed.starts_with(TOML_PREFIX_TARGET_SUB)
            {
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
            if section == 1 {
                continue;
            }
            return None;
        };
        let key: &str = lhs.trim();
        let val: &str = rhs.trim();
        if section == 1 {
            if key == TOML_NAME {
                name = Some(parse_simple_toml_quoted(val)?.to_string());
            } else if key == TOML_VERSION {
                if let Some(lit) = parse_simple_toml_quoted(val) {
                    version = Some(lit.to_string());
                } else if let Some(inner) = val
                    .strip_prefix('{')
                    .and_then(|s: &str| s.strip_suffix('}'))
                    && let Some((_, true, _)) = scan_inline_dep_flags(inner)
                {
                    version = Some(workspace_version?.to_string());
                } else {
                    return None;
                }
            } else if let Some(base_key) = key.strip_suffix(TOML_DOT_WORKSPACE)
                && base_key.trim() == TOML_VERSION
                && val == TOML_TRUE
            {
                version = Some(workspace_version?.to_string());
            } else if key == TOML_PUBLISH_KEY {
                if val == TOML_TRUE {
                    publish = true;
                } else if val == TOML_FALSE {
                    publish = false;
                } else {
                    return None;
                }
            }
        } else if let Some(inner) = val
            .strip_prefix('{')
            .and_then(|s: &str| s.strip_suffix('}'))
        {
            let (has_path, has_workspace, has_version): (bool, bool, bool) =
                scan_inline_dep_flags(inner)?;
            if (has_path || has_workspace) && (section != 3 || has_version) {
                local_dependencies.push(key.to_string());
            }
        } else if let Some(dep_base) = key.strip_suffix(TOML_DOT_WORKSPACE) {
            if val == TOML_TRUE && section != 3 {
                local_dependencies.push(dep_base.trim().to_string());
            }
        } else if parse_simple_toml_quoted(val).is_none() {
            return None;
        }
    }
    let resolved_name: String = name?;
    let resolved_version: String = match version {
        Some(v) => v,
        None => workspace_version?.to_string(),
    };
    let path: PathBuf = manifest_path
        .parent()
        .filter(|p: &&Path| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .to_path_buf();
    Some(Package {
        name: resolved_name,
        version: resolved_version,
        path,
        local_dependencies,
        publish,
    })
}

/// Reads and parses a single package manifest synchronously using the byte-level fast path with `toml::from_str` fallback.
///
/// # Arguments
///
/// - `&Path` - Path to package `Cargo.toml`.
/// - `Option<&str>` - Workspace root `[workspace.package].version`, if any.
///
/// # Returns
///
/// - `Result<Option<Package>, PublishError>` - Parsed package metadata, `None` if missing, or error.
fn read_package_manifest_sync(
    manifest_path: &Path,
    workspace_version: Option<&str>,
) -> Result<Option<Package>, PublishError> {
    let content: String = match fs::read_to_string(manifest_path) {
        Ok(text) => text,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(PublishError::IoError(err)),
    };
    if let Some(pkg) = fast_parse_package_manifest(&content, manifest_path, workspace_version) {
        return Ok(Some(pkg));
    }
    let doc: Value = toml::from_str(&content)
        .map_err(|_error: toml::de::Error| PublishError::ManifestParseError)?;
    let package_table: &Value = doc
        .get(TOML_PACKAGE)
        .ok_or(PublishError::ManifestParseError)?;
    let name: String = package_table
        .get(TOML_NAME)
        .and_then(|n: &Value| n.as_str())
        .ok_or(PublishError::ManifestParseError)?
        .to_string();
    let version: String = match package_table.get(TOML_VERSION) {
        Some(version_value) => {
            if let Some(version_str) = version_value.as_str() {
                version_str.to_string()
            } else if version_value
                .get(TOML_WORKSPACE)
                .and_then(|workspace_value: &Value| workspace_value.as_bool())
                .unwrap_or(false)
            {
                workspace_version
                    .ok_or(PublishError::ManifestParseError)?
                    .to_string()
            } else {
                return Err(PublishError::ManifestParseError);
            }
        }
        None => workspace_version
            .ok_or(PublishError::ManifestParseError)?
            .to_string(),
    };
    let publish: bool = package_table
        .get(TOML_PUBLISH_KEY)
        .and_then(|publish_value: &Value| publish_value.as_bool())
        .unwrap_or(true);
    let path: PathBuf = manifest_path
        .parent()
        .filter(|p: &&Path| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .to_path_buf();
    let local_dependencies: Vec<String> = extract_local_dependencies(&doc, manifest_path)?;
    Ok(Some(Package {
        name,
        version,
        path,
        local_dependencies,
        publish,
    }))
}

/// Collects concrete member `Cargo.toml` paths for one `[workspace.members]` pattern in deterministic order.
///
/// # Arguments
///
/// - `&Path` - Workspace base directory.
/// - `&str` - Member path or wildcard pattern.
/// - `&mut Vec<PathBuf>` - Output manifest path list.
///
/// # Returns
///
/// - `Result<(), PublishError>` - Discovery result.
fn collect_pattern_manifests(
    base_path: &Path,
    pattern: &str,
    manifests: &mut Vec<PathBuf>,
) -> Result<(), PublishError> {
    if pattern.contains('*') {
        let parent: &Path = Path::new(pattern).parent().unwrap_or(Path::new("."));
        let full_parent: PathBuf = base_path.join(parent);
        if full_parent.is_dir() {
            let mut dir_paths: Vec<PathBuf> = Vec::new();
            for entry_res in fs::read_dir(&full_parent)? {
                let entry: DirEntry = entry_res?;
                let path: PathBuf = entry.path();
                if path.is_dir() {
                    dir_paths.push(path);
                }
            }
            dir_paths.sort();
            for path in dir_paths {
                manifests.push(path.join(CARGO_TOML));
            }
        }
    } else {
        manifests.push(base_path.join(pattern).join(CARGO_TOML));
    }
    Ok(())
}

/// Discover all packages in the workspace: every `[workspace.members]`
/// entry in declaration order, with the root package (when the workspace
/// root manifest also declares `[package]`) appended last.
///
/// # Arguments
///
/// - `&Path` - Path to workspace root Cargo.toml
///
/// # Returns
///
/// - `Result<(Vec<Package>, bool), PublishError>` - Packages and whether a
///   root package was appended
pub(crate) async fn discover_packages(
    workspace_manifest: &Path,
) -> Result<(Vec<Package>, bool), PublishError> {
    let content: String = fs::read_to_string(workspace_manifest)?;
    let base_path: &Path = workspace_manifest.parent().unwrap_or(workspace_manifest);
    let (workspace_version, member_patterns, has_root_package): (
        Option<String>,
        Vec<String>,
        bool,
    ) = if let Some(fast_root) = fast_scan_root_workspace_manifest(&content, false)
        && (fast_root.saw_members || fast_root.has_root_package)
    {
        (
            fast_root.workspace_version,
            fast_root.members,
            fast_root.has_root_package,
        )
    } else {
        let doc: Value = toml::from_str(&content)
            .map_err(|_error: toml::de::Error| PublishError::ManifestParseError)?;
        let ws_ver: Option<String> = doc
            .get(TOML_WORKSPACE)
            .and_then(|workspace: &Value| workspace.get(TOML_PACKAGE))
            .and_then(|package: &Value| package.get(TOML_VERSION))
            .and_then(|version: &Value| version.as_str())
            .map(|version: &str| version.to_string());
        let mut patterns: Vec<String> = Vec::new();
        if let Some(workspace) = doc.get(TOML_WORKSPACE)
            && let Some(members) = workspace
                .get(TOML_MEMBERS)
                .and_then(|members_value: &Value| members_value.as_array())
        {
            for member in members {
                if let Some(pattern) = member.as_str() {
                    patterns.push(pattern.to_string());
                }
            }
        }
        let has_root: bool = doc.get(TOML_PACKAGE).is_some();
        (ws_ver, patterns, has_root)
    };
    let mut manifests: Vec<PathBuf> = Vec::with_capacity(member_patterns.len() + 1);
    for pattern in &member_patterns {
        collect_pattern_manifests(base_path, pattern, &mut manifests)?;
    }
    if has_root_package {
        manifests.push(workspace_manifest.to_path_buf());
    }
    let ws_ver_ref: Option<&str> = workspace_version.as_deref();
    let mut packages: Vec<Package> = Vec::with_capacity(manifests.len());
    for manifest in &manifests {
        if let Some(pkg) = read_package_manifest_sync(manifest, ws_ver_ref)? {
            packages.push(pkg);
        }
    }
    Ok((packages, has_root_package))
}

/// Extract local workspace dependencies that constrain publish order
///
/// `[dependencies]` and `[build-dependencies]` entries with `path` or
/// `workspace = true` always constrain. `[dev-dependencies]` are stripped
/// from the published manifest, so they constrain only when they carry a
/// `version` field (cargo publish registry-checks versioned dev-deps);
/// path-only dev-deps skip the registry and impose no order constraint.
///
/// # Arguments
///
/// - `&Value` - Parsed manifest
/// - `&Path` - Path to manifest for resolving relative paths
///
/// # Returns
///
/// - `Result<Vec<String>, PublishError>` - List of local dependency names
pub(crate) fn extract_local_dependencies(
    doc: &Value,
    _manifest_path: &Path,
) -> Result<Vec<String>, PublishError> {
    let mut deps: Vec<String> = Vec::new();
    let dep_sections: [&str; 3] = [
        TOML_DEPENDENCIES,
        TOML_BUILD_DEPENDENCIES,
        TOML_DEV_DEPENDENCIES,
    ];
    for section in &dep_sections {
        if let Some(table) = doc
            .get(section)
            .and_then(|section_value: &Value| section_value.as_table())
        {
            for (dep_name, dep_value) in table {
                let is_local: bool = match dep_value {
                    Value::Table(t) => {
                        let has_path_or_workspace: bool = t.get(TOML_PATH).is_some()
                            || t.get(TOML_WORKSPACE)
                                .and_then(|workspace_value: &Value| workspace_value.as_bool())
                                .unwrap_or(false);
                        let versioned: bool = t.get(TOML_VERSION).is_some();
                        has_path_or_workspace && (*section != TOML_DEV_DEPENDENCIES || versioned)
                    }
                    _ => false,
                };
                if is_local {
                    deps.push(dep_name.clone());
                }
            }
        }
    }
    Ok(deps)
}

/// Validate that the publish order satisfies every package's local
/// dependency constraints: a package must never appear before a
/// workspace-local dependency of its own.
///
/// # Arguments
///
/// - `&[Package]` - Packages in intended publish order
///
/// # Returns
///
/// - `Result<(), PublishError>` - `InvalidPublishOrder` naming the first
///   offending pair when the order violates a local dependency.
pub(crate) fn validate_publish_order(packages: &[Package]) -> Result<(), PublishError> {
    let position: HashMap<String, usize> = packages
        .iter()
        .enumerate()
        .map(|(index, package): (usize, &Package)| (package.name.clone(), index))
        .collect();
    for (package_position, package) in packages.iter().enumerate() {
        for dep in &package.local_dependencies {
            if let Some(dep_position) = position.get(dep)
                && *dep_position > package_position
            {
                return Err(PublishError::InvalidPublishOrder(format!(
                    "{} depends on {} but is listed before it in [workspace.members]",
                    package.name, dep
                )));
            }
        }
    }
    Ok(())
}

/// Move the root package (appended last by `discover_packages`) to its
/// topological position when workspace members depend on it
///
/// When no member depends on the root package the root stays last (the
/// conventional facade-last layout). When members do depend on the root
/// (e.g. `ui` / `engine` crates depending on a root facade crate), the
/// root is inserted right before the earliest such member, provided all
/// of the root's own local dependencies appear earlier in the members
/// order; otherwise the members order cannot satisfy both constraints
/// and `InvalidPublishOrder` is returned.
///
/// # Arguments
///
/// - `&mut Vec<Package>` - Packages with the root package as last element
///
/// # Returns
///
/// - `Result<(), PublishError>` - Success or `InvalidPublishOrder`
pub(crate) fn position_root_package(packages: &mut Vec<Package>) -> Result<(), PublishError> {
    let root: Package = packages.pop().ok_or(PublishError::ManifestParseError)?;
    let earliest_dependent: Option<usize> = packages
        .iter()
        .enumerate()
        .filter(|(_index, package): &(usize, &Package)| {
            package.local_dependencies.contains(&root.name)
        })
        .map(|(index, _item): (usize, &Package)| index)
        .min();
    let Some(earliest) = earliest_dependent else {
        packages.push(root);
        return Ok(());
    };
    let member_positions: HashMap<&str, usize> = packages
        .iter()
        .enumerate()
        .map(|(index, package): (usize, &Package)| (package.name.as_str(), index))
        .collect();
    if let Some(max_dep) = root
        .local_dependencies
        .iter()
        .filter_map(|dep: &String| member_positions.get(dep.as_str()))
        .max()
        && max_dep >= &earliest
    {
        return Err(PublishError::InvalidPublishOrder(format!(
            "{} must publish after its dependency at members position {} but before dependent at position {}; reorder [workspace.members]",
            root.name, max_dep, earliest
        )));
    }
    packages.insert(earliest, root);
    Ok(())
}

/// Convert a civil date to a day count since 1970-01-01.
///
/// Counts from 0000-03-01 so that a leap day lands at the end of a year
/// and the month positions become a fixed-length stride.
///
/// # Arguments
///
/// - `i64` - Proleptic Gregorian year
/// - `i64` - Month, 1 through 12
/// - `i64` - Day of month
///
/// # Returns
///
/// - `i64` - Days since the Unix epoch
pub(crate) fn civil_to_days(year: i64, month: i64, day: i64) -> i64 {
    let shifted_year: i64 = if month <= 2 { year - 1 } else { year };
    let era: i64 = shifted_year.div_euclid(ERA_YEARS);
    let year_of_era: i64 = shifted_year.rem_euclid(ERA_YEARS);
    let month_position: i64 = (month + 9) % 12;
    let day_of_year: i64 =
        (MONTH_POSITION_SCALE * month_position + MONTH_POSITION_ROUNDING) / MONTH_POSITION_DIVISOR;
    let day_of_era: i64 = year_of_era * DAYS_PER_YEAR + year_of_era.div_euclid(LEAP_CYCLE_YEARS)
        - year_of_era.div_euclid(CENTURY_YEARS)
        + day_of_year
        + day
        - 1;
    era * ERA_DAYS + day_of_era - CIVIL_EPOCH_OFFSET_DAYS
}

/// Seconds to wait before retrying a refused publish.
///
/// # Arguments
///
/// - `&str` - cargo publish stderr output
///
/// # Returns
///
/// - `u64` - Wait bounded by the registry deadline when it carried one
pub(crate) fn rate_limit_wait_secs(stderr: &str) -> u64 {
    PublishRunner::parse_rate_limit_wait_secs(stderr)
        .unwrap_or(RATE_LIMIT_FLOOR_SECS + RATE_LIMIT_SKEW_SECS)
}

/// Publish a single package with retry logic
///
/// A registry rate limit is not a fault: the registry named a deadline, and
/// retrying before it only spends the budget to be refused again. Those
/// refusals wait out the deadline the registry itself reported and are not
/// charged against `max_retries`, because the budget exists to survive
/// transient errors — a metered limit is neither transient nor shorter than
/// any backoff this loop could choose. Every other failure keeps the original
/// exponential backoff and still counts.
///
/// # Arguments
///
/// - `&Package` - Package to publish
/// - `u32` - Maximum retry attempts
///
/// # Returns
///
/// - `PublishResult` - Result with success status and retry count
pub(crate) async fn publish_package_with_retry(
    package: &Package,
    max_retries: u32,
) -> PublishResult {
    let mut attempt: u32 = 0;
    let mut last_error: String;
    let mut rate_limited_attempts: u32 = 0;
    loop {
        match publish_single_package(package).await {
            Ok(()) => {
                return PublishResult {
                    package_name: package.name.clone(),
                    success: true,
                    error: None,
                    retries: attempt + rate_limited_attempts,
                };
            }
            Err(error) => {
                let stderr: String = error.to_string();
                if PublishRunner::is_rate_limited(&stderr)
                    && rate_limited_attempts < RATE_LIMIT_MAX_WAITS
                {
                    let wait: u64 = rate_limit_wait_secs(&stderr);
                    log::info!(
                        "{}: rate limited by the registry, waiting {}s for the deadline it reported",
                        package.name,
                        wait
                    );
                    rate_limited_attempts += 1;
                    sleep(Duration::from_secs(wait)).await;
                    continue;
                }
                attempt += 1;
                last_error = stderr;
                if attempt <= max_retries {
                    sleep(Duration::from_secs(2_u64.saturating_pow(attempt))).await;
                    continue;
                }
                break;
            }
        }
    }
    PublishResult {
        package_name: package.name.clone(),
        success: false,
        error: Some(last_error),
        retries: attempt + rate_limited_attempts,
    }
}

/// Execute cargo publish command for a single package
///
/// # Arguments
///
/// - `&Package` - Package to publish
///
/// # Returns
///
/// - `Result<(), Box<dyn error::Error>>` - Success or error
pub(crate) async fn publish_single_package(package: &Package) -> Result<(), Box<dyn error::Error>> {
    let output: Output = Command::new(CARGO)
        .arg(CARGO_PUBLISH)
        .arg(CLI_FLAG_ALLOW_DIRTY)
        .arg(CLI_FLAG_NO_VERIFY)
        .current_dir(&package.path)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await?;
    if output.status.success() {
        return Ok(());
    }
    let stderr: String = String::from_utf8_lossy(&output.stderr).to_string();
    if PublishRunner::is_already_published(&stderr) {
        log::info!("{} is already published, treating as success", package.name);
        return Ok(());
    }
    Err(stderr.into())
}
