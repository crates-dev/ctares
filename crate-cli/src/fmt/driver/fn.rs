use super::*;

/// Resolves the unified formatting strategy for a filename matching VS Code `settings.json`.
///
/// # Arguments
///
/// - `&str` - UTF-8 filename component.
///
/// # Returns
///
/// - `FileFormatKind` - Matched formatting strategy or `FileFormatKind::Unsupported`.
#[inline]
pub(crate) fn detect_format_kind_name(name: &str) -> FileFormatKind {
    match name.as_bytes().first().copied().unwrap_or(0) {
        FMT_BYTE_DOT => {
            if FMT_NAME_YAML.contains(&name) {
                return FileFormatKind::Yaml;
            }
            if FMT_NAME_PRESERVE_TABS.contains(&name) {
                return FileFormatKind::PlainTextPreserveTabs;
            }
            if FMT_NAME_PLAIN_TEXT.contains(&name) || name.starts_with(FMT_PREFIX_DOTENV) {
                return FileFormatKind::PlainText;
            }
        }
        FMT_BYTE_UPPER_D => {
            if FMT_NAME_PLAIN_TEXT.contains(&name) || name.starts_with(FMT_PREFIX_DOCKERFILE) {
                return FileFormatKind::PlainText;
            }
        }
        FMT_BYTE_UPPER_L => {
            if FMT_NAME_PLAIN_TEXT.contains(&name) {
                return FileFormatKind::PlainText;
            }
        }
        FMT_BYTE_UPPER_M | FMT_BYTE_LOWER_M => {
            if FMT_NAME_PRESERVE_TABS.contains(&name) {
                return FileFormatKind::PlainTextPreserveTabs;
            }
        }
        FMT_BYTE_LOWER_C => {
            if name == FMT_NAME_COMPOSER_JSON {
                return FileFormatKind::JsonStringify;
            }
            if name == FMT_NAME_COMMIT_MSG {
                return FileFormatKind::PlainText;
            }
        }
        FMT_BYTE_LOWER_P => {
            if FMT_NAME_JSON_STRINGIFY.contains(&name) {
                return FileFormatKind::JsonStringify;
            }
            if name == FMT_NAME_PRE_COMMIT || name == FMT_NAME_PRE_PUSH {
                return FileFormatKind::PlainText;
            }
        }
        _ => {}
    }
    let raw_ext: &str = match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => ext,
        _ => return FileFormatKind::Unsupported,
    };
    let ext_bytes: &[u8] = raw_ext.as_bytes();
    if ext_bytes.is_empty() || ext_bytes.len() > FMT_EXT_MAX_LEN {
        return FileFormatKind::Unsupported;
    }
    let mut stack_buf: [u8; FMT_EXT_MAX_LEN] = [0u8; FMT_EXT_MAX_LEN];
    let ext_len: usize = ext_bytes.len();
    for (dst, &src) in stack_buf[..ext_len].iter_mut().zip(ext_bytes.iter()) {
        *dst = src.to_ascii_lowercase();
    }
    let ext: &str = from_utf8(&stack_buf[..ext_len]).unwrap_or_default();
    match stack_buf[0] {
        FMT_BYTE_LOWER_R if ext == FMT_EXT_RUST => FileFormatKind::Rust,
        FMT_BYTE_LOWER_M => {
            if FMT_EXT_MARKDOWN.contains(&ext) {
                FileFormatKind::Markdown
            } else if FMT_EXT_JAVASCRIPT.contains(&ext) {
                FileFormatKind::JavaScript
            } else if FMT_EXT_TYPESCRIPT.contains(&ext) {
                FileFormatKind::TypeScript
            } else if FMT_EXT_PLAIN_TEXT.contains(&ext) {
                FileFormatKind::PlainText
            } else {
                FileFormatKind::Unsupported
            }
        }
        FMT_BYTE_LOWER_T => {
            if FMT_EXT_TOML.contains(&ext) {
                FileFormatKind::Toml
            } else if FMT_EXT_TYPESCRIPT.contains(&ext) {
                FileFormatKind::TypeScript
            } else if FMT_EXT_TSX.contains(&ext) {
                FileFormatKind::TypeScriptReact
            } else if FMT_EXT_PLAIN_TEXT.contains(&ext) {
                FileFormatKind::PlainText
            } else {
                FileFormatKind::Unsupported
            }
        }
        FMT_BYTE_LOWER_Y if FMT_EXT_YAML.contains(&ext) => FileFormatKind::Yaml,
        FMT_BYTE_LOWER_J => {
            if FMT_EXT_JSON.contains(&ext) {
                FileFormatKind::Json
            } else if FMT_EXT_JSONC.contains(&ext) {
                FileFormatKind::Jsonc
            } else if FMT_EXT_JAVASCRIPT.contains(&ext) {
                FileFormatKind::JavaScript
            } else {
                FileFormatKind::Unsupported
            }
        }
        FMT_BYTE_LOWER_C => {
            if FMT_EXT_CSS.contains(&ext) {
                FileFormatKind::Css
            } else if FMT_EXT_JAVASCRIPT.contains(&ext) {
                FileFormatKind::JavaScript
            } else if FMT_EXT_TYPESCRIPT.contains(&ext) {
                FileFormatKind::TypeScript
            } else if FMT_EXT_JSONC.contains(&ext) {
                FileFormatKind::Jsonc
            } else if FMT_EXT_PLAIN_TEXT.contains(&ext) {
                FileFormatKind::PlainText
            } else {
                FileFormatKind::Unsupported
            }
        }
        FMT_BYTE_LOWER_S => {
            if FMT_EXT_SCSS.contains(&ext) {
                FileFormatKind::Scss
            } else if FMT_EXT_PLAIN_TEXT.contains(&ext) {
                FileFormatKind::PlainText
            } else {
                FileFormatKind::Unsupported
            }
        }
        FMT_BYTE_LOWER_L if FMT_EXT_LESS.contains(&ext) => FileFormatKind::Less,
        FMT_BYTE_LOWER_H if FMT_EXT_HTML.contains(&ext) => FileFormatKind::Html,
        FMT_BYTE_LOWER_V if FMT_EXT_VUE.contains(&ext) => FileFormatKind::Vue,
        FMT_BYTE_LOWER_W => {
            if FMT_EXT_JAVASCRIPT.contains(&ext) {
                FileFormatKind::JavaScript
            } else if FMT_EXT_CSS.contains(&ext) {
                FileFormatKind::Css
            } else {
                FileFormatKind::Unsupported
            }
        }
        _ => {
            if FMT_PLAIN_TEXT_ONLY_FIRST_BYTES.contains(&stack_buf[0])
                && FMT_EXT_PLAIN_TEXT.contains(&ext)
            {
                FileFormatKind::PlainText
            } else {
                FileFormatKind::Unsupported
            }
        }
    }
}

/// Formats text content in memory using a pre-classified `FileFormatKind`.
///
/// # Arguments
///
/// - `FileFormatKind` - Pre-classified formatting strategy.
/// - `&Path` - Source file path hint.
/// - `&str` - Raw UTF-8 file content.
///
/// # Returns
///
/// - `String` - Formatted text content.
#[inline]
pub(crate) fn format_text_by_kind(kind: FileFormatKind, path: &Path, input: &str) -> String {
    match kind {
        FileFormatKind::Markdown => MarkdownFormatter::format_markdown(input),
        FileFormatKind::Yaml => format_yaml_with_path(input, path),
        FileFormatKind::Json => {
            JsonFormatter::format_json(input).unwrap_or_else(|_: io::Error| input.to_string())
        }
        FileFormatKind::JsonStringify => JsonFormatter::format_json_stringify(input)
            .unwrap_or_else(|_: io::Error| input.to_string()),
        FileFormatKind::Jsonc => JsonFormatter::format_jsonc(input),
        FileFormatKind::Toml => TomlFormatter::format_toml(input),
        FileFormatKind::JavaScript => format_javascript_with_path(input, path),
        FileFormatKind::TypeScript => format_typescript_with_path(input, path),
        FileFormatKind::TypeScriptReact => format_tsx_with_path(input, path),
        FileFormatKind::Css => WebFormatter::format_css(input),
        FileFormatKind::Scss => WebFormatter::format_scss(input),
        FileFormatKind::Less => WebFormatter::format_less(input),
        FileFormatKind::Html => format_html_with_path(input, path),
        FileFormatKind::Vue => format_vue_with_path(input, path),
        FileFormatKind::PlainText
        | FileFormatKind::PlainTextPreserveTabs
        | FileFormatKind::Rust
        | FileFormatKind::Unsupported => input.to_string(),
    }
}

/// Formats text content in memory using a pre-classified `FileFormatKind`, returning `Cow::Borrowed` when a fast path confirms canonical formatting with zero allocation.
///
/// # Arguments
///
/// - `FileFormatKind` - Pre-classified formatting strategy.
/// - `&Path` - Source file path hint.
/// - `&'a str` - Raw UTF-8 file content.
///
/// # Returns
///
/// - `Cow<'a, str>` - Borrowed unchanged text on canonical fast-path hit, or owned formatted text.
#[inline]
pub(crate) fn format_text_by_kind_cow<'a>(
    kind: FileFormatKind,
    path: &Path,
    input: &'a str,
) -> Cow<'a, str> {
    match kind {
        FileFormatKind::Markdown => {
            if let Some(fast) = try_format_markdown_fast_cow(input) {
                return fast;
            }
            Cow::Owned(format_markdown_inner(input, PRETTIER_PRINT_WIDTH, 0))
        }
        FileFormatKind::Yaml => {
            let needs_rc_path: bool = path
                .file_name()
                .and_then(OsStr::to_str)
                .is_some_and(|name: &str| FMT_NAME_YAML.contains(&name));
            if !needs_rc_path && let Some(fast) = try_format_yaml_fast_cow(input) {
                return fast;
            }
            Cow::Owned(format_yaml_with_path(input, path))
        }
        FileFormatKind::Json => {
            if let Some(fast) = try_format_json_fast_cow(input, false, false) {
                return fast;
            }
            Cow::Owned(format_text_by_kind(kind, path, input))
        }
        FileFormatKind::JsonStringify => {
            if let Some(fast) = try_format_json_fast_cow(input, true, false) {
                return fast;
            }
            Cow::Owned(format_text_by_kind(kind, path, input))
        }
        FileFormatKind::Jsonc => {
            if let Some(fast) = try_format_json_fast_cow(input, false, true) {
                return fast;
            }
            Cow::Owned(format_text_by_kind(kind, path, input))
        }
        FileFormatKind::Toml => {
            if let Some(fast) = try_format_toml_fast_cow(input) {
                return fast;
            }
            Cow::Owned(format_text_by_kind(kind, path, input))
        }
        _ => Cow::Owned(format_text_by_kind(kind, path, input)),
    }
}

/// Formats a single file on disk (or checks it in `--check` mode) reusing `read_buf` across files.
///
/// # Arguments
///
/// - `&Path` - Target file path.
/// - `FileFormatKind` - Pre-classified format kind.
/// - `bool` - When `true`, skips writing changes to disk.
/// - `&mut String` - Reusable per-worker UTF-8 read buffer.
///
/// # Returns
///
/// - `Result<Option<String>, io::Error>` - Changed display path if formatting differed, `None` if unchanged or unreadable as UTF-8, or write error.
pub(crate) fn format_single_text_file(
    file_path: &Path,
    kind: FileFormatKind,
    check: bool,
    read_buf: &mut String,
) -> Result<Option<String>, io::Error> {
    read_buf.clear();
    if File::open(file_path)
        .and_then(|mut file: File| file.read_to_string(read_buf))
        .is_err()
    {
        return Ok(None);
    }
    let formatted: Cow<'_, str> = format_text_by_kind_cow(kind, file_path, read_buf);
    if let Cow::Owned(owned) = formatted
        && owned != *read_buf
    {
        if !check {
            fs::write(file_path, owned)?;
        }
        return Ok(Some(file_path.display().to_string()));
    }
    Ok(None)
}

/// Returns `true` when `kind` has an active non-Rust formatter in VS Code and should be scanned and formatted.
///
/// # Arguments
///
/// - `FileFormatKind` - Classified file format kind.
///
/// # Returns
///
/// - `bool` - Whether the file is actively formatted by `format_workspace_text_files`.
#[cfg_attr(not(debug_assertions), inline(always))]
pub(crate) fn is_active_text_format(kind: FileFormatKind) -> bool {
    !matches!(
        kind,
        FileFormatKind::Rust
            | FileFormatKind::PlainText
            | FileFormatKind::PlainTextPreserveTabs
            | FileFormatKind::Unsupported
    )
}

/// Entry point collecting actively formatted non-Rust text files beneath `path` with a worker cap.
///
/// # Arguments
///
/// - `&Path` - Workspace root used to compute relative paths for `.prettierignore`.
/// - `&Path` - Target file or root directory.
/// - `&[PrettierIgnoreRule]` - Parsed `.prettierignore` rules from the workspace root.
/// - `bool` - Whether any `.prettierignore` rule uses `!` negation.
/// - `usize` - Maximum worker threads (`1` for single-threaded traversal).
/// - `&mut Vec<(PathBuf, FileFormatKind)>` - Output accumulator.
///
/// # Returns
///
/// - `Result<(), io::Error>` - Traversal status.
pub(crate) fn collect_text_files(
    root: &Path,
    path: &Path,
    ignore_rules: &[PrettierIgnoreRule],
    has_negated_rules: bool,
    max_workers: usize,
    out: &mut Vec<(PathBuf, FileFormatKind)>,
) -> Result<(), io::Error> {
    if path.is_file() {
        let kind: FileFormatKind = WorkspaceFormatter::detect_format_kind(path);
        if is_active_text_format(kind) {
            out.push((path.to_path_buf(), kind));
        }
        return Ok(());
    }
    if !path.is_dir() {
        return Ok(());
    }
    collect_text_files_root(
        root,
        path,
        ignore_rules,
        has_negated_rules,
        max_workers,
        out,
    )
}

/// Walks the root directory, fanning out top-level subdirectories across up to `max_workers` CPU cores.
///
/// # Arguments
///
/// - `&Path` - Workspace root used to compute relative paths for `.prettierignore`.
/// - `&Path` - Root directory to scan.
/// - `&[PrettierIgnoreRule]` - Parsed `.prettierignore` rules from the workspace root.
/// - `bool` - Whether any `.prettierignore` rule uses `!` negation.
/// - `usize` - Maximum worker threads (`1` for single-threaded traversal).
/// - `&mut Vec<(PathBuf, FileFormatKind)>` - Output accumulator.
///
/// # Returns
///
/// - `Result<(), io::Error>` - Traversal status.
pub(crate) fn collect_text_files_root(
    root: &Path,
    dir: &Path,
    ignore_rules: &[PrettierIgnoreRule],
    has_negated_rules: bool,
    max_workers: usize,
    out: &mut Vec<(PathBuf, FileFormatKind)>,
) -> Result<(), io::Error> {
    let has_ignore: bool = !ignore_rules.is_empty();
    let mut subdirs: Vec<PathBuf> = Vec::new();
    for entry_res in fs::read_dir(dir)? {
        let entry: DirEntry = entry_res?;
        let file_type: FileType = entry.file_type()?;
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            let name_os: OsString = entry.file_name();
            let name: &str = name_os.to_str().unwrap_or_default();
            if FMT_SKIP_DIRS.contains(&name) {
                continue;
            }
            let child: PathBuf = entry.path();
            if has_ignore {
                let rel_posix: Cow<'_, str> = to_relative_posix(root, &child);
                if is_prettier_ignored(&rel_posix, true, ignore_rules, has_negated_rules) {
                    continue;
                }
            }
            subdirs.push(child);
        } else if file_type.is_file() {
            let name_os: OsString = entry.file_name();
            let name: &str = name_os.to_str().unwrap_or_default();
            let kind: FileFormatKind = detect_format_kind_name(name);
            if !is_active_text_format(kind) {
                continue;
            }
            let child: PathBuf = entry.path();
            if has_ignore {
                let rel_posix: Cow<'_, str> = to_relative_posix(root, &child);
                if is_prettier_ignored(&rel_posix, false, ignore_rules, has_negated_rules) {
                    continue;
                }
            }
            out.push((child, kind));
        }
    }
    let worker_count: usize = if max_workers <= 1 || subdirs.len() < FMT_PARALLEL_THRESHOLD {
        1
    } else {
        max_workers.min(subdirs.len())
    };
    if worker_count <= 1 {
        for sub in &subdirs {
            collect_text_files_in_dir(root, sub, ignore_rules, has_negated_rules, out)?;
        }
        return Ok(());
    }
    let next_idx: AtomicUsize = AtomicUsize::new(0);
    let results: Vec<DiscoveredFilesResult> = scope(|s: &Scope<'_, '_>| {
        let mut handles: Vec<ScopedJoinHandle<'_, DiscoveredFilesResult>> =
            Vec::with_capacity(worker_count);
        for _ in 0..worker_count {
            let dirs_ref: &[PathBuf] = &subdirs;
            let next_ref: &AtomicUsize = &next_idx;
            handles.push(s.spawn(move || {
                let mut local: Vec<(PathBuf, FileFormatKind)> = Vec::new();
                loop {
                    let idx: usize = next_ref.fetch_add(1, Ordering::Relaxed);
                    if idx >= dirs_ref.len() {
                        break;
                    }
                    collect_text_files_in_dir(
                        root,
                        &dirs_ref[idx],
                        ignore_rules,
                        has_negated_rules,
                        &mut local,
                    )?;
                }
                Ok(local)
            }));
        }
        let mut collected: Vec<DiscoveredFilesResult> = Vec::with_capacity(worker_count);
        for handle in handles {
            collected.push(handle.join().unwrap_or_else(|_| Ok(Vec::new())));
        }
        collected
    });
    for part in results {
        out.extend(part?);
    }
    Ok(())
}

/// Recursively walks a known directory classifying filenames before allocating `PathBuf`s.
///
/// # Arguments
///
/// - `&Path` - Workspace root used to compute relative paths for `.prettierignore`.
/// - `&Path` - Current directory to scan.
/// - `&[PrettierIgnoreRule]` - Parsed `.prettierignore` rules from the workspace root.
/// - `bool` - Whether any `.prettierignore` rule uses `!` negation.
/// - `&mut Vec<(PathBuf, FileFormatKind)>` - Output accumulator.
///
/// # Returns
///
/// - `Result<(), io::Error>` - Traversal status.
pub(crate) fn collect_text_files_in_dir(
    root: &Path,
    dir: &Path,
    ignore_rules: &[PrettierIgnoreRule],
    has_negated_rules: bool,
    out: &mut Vec<(PathBuf, FileFormatKind)>,
) -> Result<(), io::Error> {
    let has_ignore: bool = !ignore_rules.is_empty();
    for entry_res in fs::read_dir(dir)? {
        let entry: DirEntry = entry_res?;
        let file_type: FileType = entry.file_type()?;
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            let name_os: OsString = entry.file_name();
            let name: &str = name_os.to_str().unwrap_or_default();
            if FMT_SKIP_DIRS.contains(&name) {
                continue;
            }
            let child: PathBuf = entry.path();
            if has_ignore {
                let rel_posix: Cow<'_, str> = to_relative_posix(root, &child);
                if is_prettier_ignored(&rel_posix, true, ignore_rules, has_negated_rules) {
                    continue;
                }
            }
            collect_text_files_in_dir(root, &child, ignore_rules, has_negated_rules, out)?;
        } else {
            let name_os: OsString = entry.file_name();
            let name: &str = name_os.to_str().unwrap_or_default();
            let kind: FileFormatKind = detect_format_kind_name(name);
            if !is_active_text_format(kind) {
                continue;
            }
            let child: PathBuf = entry.path();
            if has_ignore {
                let rel_posix: Cow<'_, str> = to_relative_posix(root, &child);
                if is_prettier_ignored(&rel_posix, false, ignore_rules, has_negated_rules) {
                    continue;
                }
            }
            out.push((child, kind));
        }
    }
    Ok(())
}

/// Parses `.prettierignore` at `root` if present into gitignore-style matching rules.
///
/// # Arguments
///
/// - `&Path` - Workspace root directory.
///
/// # Returns
///
/// - `Vec<PrettierIgnoreRule>` - Ordered list of parsed ignore rules.
pub(crate) fn load_prettier_ignore(root: &Path) -> Vec<PrettierIgnoreRule> {
    let ignore_path: PathBuf = root.join(FMT_PRETTIER_IGNORE_FILE);
    let content: String = match fs::read_to_string(&ignore_path) {
        Ok(text) => text,
        Err(_) => return Vec::new(),
    };
    let mut rules: Vec<PrettierIgnoreRule> = Vec::new();
    for raw_line in TextFormatter::normalize_line_endings(&content).split(TEXT_LF) {
        let trimmed: &str = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let (negated, after_bang): (bool, &str) = match trimmed.strip_prefix('!') {
            Some(rest) => (true, rest),
            None => (false, trimmed),
        };
        let (dir_only, after_slash): (bool, &str) = match after_bang.strip_suffix('/') {
            Some(rest) => (true, rest),
            None => (false, after_bang),
        };
        let (leading_slash, body): (bool, &str) = match after_slash.strip_prefix('/') {
            Some(rest) => (true, rest),
            None => (false, after_slash),
        };
        if body.is_empty() {
            continue;
        }
        let anchored: bool = leading_slash || body.contains('/');
        rules.push(PrettierIgnoreRule::new(
            body.to_string(),
            negated,
            dir_only,
            anchored,
        ));
    }
    rules
}

/// Converts `child` into a forward-slash relative path string rooted at `root` without allocating on Unix UTF-8 paths.
///
/// # Arguments
///
/// - `&Path` - Base directory path.
/// - `&'a Path` - Descendant path.
///
/// # Returns
///
/// - `Cow<'a, str>` - Forward-slash relative path.
#[cfg_attr(not(debug_assertions), inline(always))]
pub(crate) fn to_relative_posix<'a>(root: &Path, child: &'a Path) -> Cow<'a, str> {
    let rel: &'a Path = child.strip_prefix(root).unwrap_or(child);
    let lossy: Cow<'a, str> = rel.to_string_lossy();
    if lossy.contains('\\') {
        Cow::Owned(lossy.replace('\\', "/"))
    } else {
        lossy
    }
}

/// Evaluates `.prettierignore` rules in order for a relative POSIX path.
///
/// # Arguments
///
/// - `&str` - Forward-slash relative path from workspace root.
/// - `bool` - Whether the path refers to a directory.
/// - `&[PrettierIgnoreRule]` - Ordered ignore rules.
/// - `bool` - Whether any rule is negated (requiring ancestor re-checks).
///
/// # Returns
///
/// - `bool` - `true` when the path should be skipped.
pub(crate) fn is_prettier_ignored(
    rel_path: &str,
    is_dir: bool,
    rules: &[PrettierIgnoreRule],
    check_ancestors: bool,
) -> bool {
    if !check_ancestors {
        for rule in rules {
            if (!rule.get_dir_only() || is_dir)
                && match_pattern_against(rule.get_pattern(), rule.get_anchored(), rel_path)
            {
                return true;
            }
        }
        return false;
    }
    let mut ignored: bool = false;
    for rule in rules {
        if rule_matches_path(rule, rel_path, is_dir) {
            ignored = !rule.get_negated();
        }
    }
    ignored
}

/// Tests whether a single `.prettierignore` rule matches `rel_path` (checking ancestor directories only for non-negated rules).
///
/// # Arguments
///
/// - `&PrettierIgnoreRule` - Ignore rule to test.
/// - `&str` - Forward-slash relative path.
/// - `bool` - Whether `rel_path` itself is a directory.
///
/// # Returns
///
/// - `bool` - Whether the rule matches.
pub(crate) fn rule_matches_path(rule: &PrettierIgnoreRule, rel_path: &str, is_dir: bool) -> bool {
    let pattern: &str = rule.get_pattern();
    let anchored: bool = rule.get_anchored();
    if rule.get_negated() {
        if rule.get_dir_only() && !is_dir {
            return false;
        }
        return match_pattern_against(pattern, anchored, rel_path);
    }
    if (!rule.get_dir_only() || is_dir) && match_pattern_against(pattern, anchored, rel_path) {
        return true;
    }
    let mut cursor: usize = 0;
    while let Some(pos) = rel_path[cursor..].find('/') {
        let dir_prefix: &str = &rel_path[..(cursor + pos)];
        if match_pattern_against(pattern, anchored, dir_prefix) {
            return true;
        }
        cursor += pos + 1;
    }
    false
}

/// Matches a normalized glob pattern against either the full path (if anchored) or the final path segment.
///
/// # Arguments
///
/// - `&str` - Normalized glob pattern.
/// - `bool` - Whether the pattern is anchored to the workspace root.
/// - `&str` - Relative POSIX path candidate.
///
/// # Returns
///
/// - `bool` - Whether the glob matches.
#[cfg_attr(not(debug_assertions), inline(always))]
pub(crate) fn match_pattern_against(pattern: &str, anchored: bool, rel_path: &str) -> bool {
    if anchored {
        return glob_match_path(pattern.as_bytes(), rel_path.as_bytes());
    }
    let base: &str = rel_path.rsplit('/').next().unwrap_or(rel_path);
    glob_match_path(pattern.as_bytes(), base.as_bytes())
}

/// Zero-allocation linear-time glob matcher supporting `*` (non-slash), segment-bounded `**/`, `**` (cross-slash), and `?` (single non-slash byte).
///
/// # Arguments
///
/// - `&[u8]` - Pattern bytes.
/// - `&[u8]` - Candidate path bytes.
///
/// # Returns
///
/// - `bool` - `true` when the entire candidate matches the pattern.
pub(crate) fn glob_match_path(pat: &[u8], text: &[u8]) -> bool {
    let plen: usize = pat.len();
    let tlen: usize = text.len();
    let mut pi: usize = 0;
    let mut ti: usize = 0;
    let mut star_pi: usize = usize::MAX;
    let mut star_ti: usize = 0;
    let mut ds_pi: usize = usize::MAX;
    let mut ds_ti: usize = 0;
    let mut ds_slash_bounded: bool = false;
    loop {
        if pi < plen {
            let p: u8 = pat[pi];
            if p == FMT_GLOB_STAR {
                if pi + 1 < plen && pat[pi + 1] == FMT_GLOB_STAR {
                    let slash_bounded: bool = (pi == 0 || pat[pi - 1] == FMT_GLOB_SLASH)
                        && pi + 2 < plen
                        && pat[pi + 2] == FMT_GLOB_SLASH;
                    pi += if slash_bounded { 3 } else { 2 };
                    ds_pi = pi;
                    ds_ti = ti;
                    ds_slash_bounded = slash_bounded;
                    star_pi = usize::MAX;
                    continue;
                }
                pi += 1;
                star_pi = pi;
                star_ti = ti;
                continue;
            }
            if ti < tlen
                && ((p == FMT_GLOB_QUESTION && text[ti] != FMT_GLOB_SLASH) || p == text[ti])
            {
                pi += 1;
                ti += 1;
                continue;
            }
        } else if ti == tlen {
            return true;
        }
        if star_pi != usize::MAX && star_ti < tlen && text[star_ti] != FMT_GLOB_SLASH {
            star_ti += 1;
            ti = star_ti;
            pi = star_pi;
            continue;
        }
        star_pi = usize::MAX;
        if ds_pi != usize::MAX {
            if ds_slash_bounded {
                let mut scan: usize = ds_ti;
                while scan < tlen && text[scan] != FMT_GLOB_SLASH {
                    scan += 1;
                }
                if scan < tlen {
                    ds_ti = scan + 1;
                    ti = ds_ti;
                    pi = ds_pi;
                    continue;
                }
            } else if ds_ti < tlen {
                ds_ti += 1;
                ti = ds_ti;
                pi = ds_pi;
                continue;
            }
        }
        return false;
    }
}

/// Compares two trait names by lowercase Unicode ordering without heap allocation.
///
/// # Arguments
///
/// - `&str` - First trait name.
/// - `&str` - Second trait name.
///
/// # Returns
///
/// - `cmp::Ordering` - Lexicographical ordering of their lowercased forms.
#[cfg_attr(not(debug_assertions), inline(always))]
pub(crate) fn cmp_trait_lowercase(a: &str, b: &str) -> cmp::Ordering {
    if a.is_ascii() && b.is_ascii() {
        let ab: &[u8] = a.as_bytes();
        let bb: &[u8] = b.as_bytes();
        let min_len: usize = ab.len().min(bb.len());
        for i in 0..min_len {
            let ord: cmp::Ordering = ab[i].to_ascii_lowercase().cmp(&bb[i].to_ascii_lowercase());
            if ord != cmp::Ordering::Equal {
                return ord;
            }
        }
        return ab.len().cmp(&bb.len());
    }
    a.chars()
        .flat_map(char::to_lowercase)
        .cmp(b.chars().flat_map(char::to_lowercase))
}

/// Locates the inner trait list byte span of `#[derive(...)]` without invoking a regex engine.
///
/// # Arguments
///
/// - `&str` - Source line to inspect.
///
/// # Returns
///
/// - `Option<(usize, usize)>` - Half-open byte range `(start, end)` of the non-empty trait list.
#[inline]
pub(crate) fn find_derive_content_span(line: &str) -> Option<(usize, usize)> {
    let bytes: &[u8] = line.as_bytes();
    let len: usize = bytes.len();
    let mut search_from: usize = 0;
    while let Some(rel) = line[search_from..].find(DERIVE_PREFIX) {
        let content_start: usize = search_from + rel + DERIVE_PREFIX.len();
        let mut close: usize = content_start;
        while close < len && bytes[close] != FMT_BYTE_RPAREN {
            close += 1;
        }
        if close > content_start && close + 1 < len && bytes[close + 1] == FMT_BYTE_RBRACKET {
            return Some((content_start, close));
        }
        search_from = content_start;
    }
    None
}

/// Sort derive traits in a single line without regex or redundant allocations when already sorted.
///
/// # Arguments
///
/// - `&str` - The line containing derive attribute
///
/// # Returns
///
/// - `Option<String>` - Sorted line if derive found and changed, None otherwise
pub(crate) fn sort_derive_in_line(line: &str) -> Option<String> {
    let (content_start, content_end): (usize, usize) = find_derive_content_span(line)?;
    let derive_content: &str = &line[content_start..content_end];
    let mut stack_traits: [&str; 16] = [""; 16];
    let mut stack_len: usize = 0;
    let mut overflow: Vec<&str> = Vec::new();
    let mut already_canonical: bool = true;
    let mut expected_pos: usize = 0;
    let mut prev_trait: Option<&str> = None;
    for raw in derive_content.split(',') {
        let trimmed: &str = raw.trim();
        if trimmed.is_empty() {
            already_canonical = false;
            continue;
        }
        if let Some(prev) = prev_trait
            && cmp_trait_lowercase(prev, trimmed) == cmp::Ordering::Greater
        {
            already_canonical = false;
        }
        if already_canonical {
            let is_first: bool = prev_trait.is_none();
            let seg_len: usize = if is_first {
                trimmed.len()
            } else {
                2 + trimmed.len()
            };
            let matches_canonical: bool = if is_first {
                derive_content.as_bytes().get(..trimmed.len()) == Some(trimmed.as_bytes())
            } else {
                derive_content
                    .as_bytes()
                    .get(expected_pos..expected_pos + 2)
                    == Some(FMT_DERIVE_SEP_BYTES)
                    && derive_content
                        .as_bytes()
                        .get(expected_pos + 2..expected_pos + seg_len)
                        == Some(trimmed.as_bytes())
            };
            if !matches_canonical {
                already_canonical = false;
            }
            expected_pos += seg_len;
        }
        prev_trait = Some(trimmed);
        if overflow.is_empty() && stack_len < stack_traits.len() {
            stack_traits[stack_len] = trimmed;
            stack_len += 1;
        } else {
            if overflow.is_empty() {
                overflow.reserve(stack_len + 8);
                overflow.extend_from_slice(&stack_traits[..stack_len]);
            }
            overflow.push(trimmed);
        }
    }
    if already_canonical && expected_pos == derive_content.len() {
        return None;
    }
    let traits_slice: &mut [&str] = if overflow.is_empty() {
        &mut stack_traits[..stack_len]
    } else {
        overflow.as_mut_slice()
    };
    traits_slice.sort_by(|a: &&str, b: &&str| cmp_trait_lowercase(a, b));
    let mut result: String = String::with_capacity(line.len() + 16);
    result.push_str(&line[..content_start]);
    for (idx, tr) in traits_slice.iter().enumerate() {
        if idx > 0 {
            result.push_str(", ");
        }
        result.push_str(tr);
    }
    result.push_str(&line[content_end..]);
    Some(result)
}

/// Format derive attributes in a file synchronously using a caller-owned reusable read buffer.
///
/// # Arguments
///
/// - `&Path` - Path to the Rust file
/// - `&mut String` - Reusable scratch buffer cleared and populated with file contents
///
/// # Returns
///
/// - `Result<bool, io::Error>` - True if file was modified, false otherwise
pub(crate) fn format_derive_in_file_sync(
    file_path: &Path,
    read_buf: &mut String,
) -> Result<bool, io::Error> {
    read_buf.clear();
    let mut file: File = File::open(file_path)?;
    let _: usize = file.read_to_string(read_buf)?;
    let content: &str = read_buf.as_str();
    let bytes: &[u8] = content.as_bytes();
    let total_len: usize = bytes.len();
    let mut new_content: Option<String> = None;
    let mut copied_up_to: usize = 0;
    let mut cursor: usize = 0;
    while let Some(rel) = content[cursor..].find(DERIVE_PREFIX) {
        let match_pos: usize = cursor + rel;
        let mut line_start: usize = match_pos;
        while line_start > 0 && bytes[line_start - 1] != FMT_BYTE_LF {
            line_start -= 1;
        }
        let mut line_end: usize = match_pos + DERIVE_PREFIX.len();
        while line_end < total_len && bytes[line_end] != FMT_BYTE_LF {
            line_end += 1;
        }
        let clean_end: usize = if bytes[line_end - 1] == FMT_BYTE_CR {
            line_end - 1
        } else {
            line_end
        };
        let line: &str = &content[line_start..clean_end];
        let trimmed: &str = line.trim();
        let next_cursor: usize = if line_end < total_len {
            line_end + 1
        } else {
            total_len
        };
        if trimmed.starts_with(DERIVE_PREFIX)
            && let Some(sorted) = sort_derive_in_line(line)
        {
            let buf: &mut String =
                new_content.get_or_insert_with(|| String::with_capacity(total_len + 16));
            buf.push_str(&content[copied_up_to..line_start]);
            buf.push_str(&sorted);
            buf.push(TEXT_LF);
            copied_up_to = next_cursor;
        }
        cursor = next_cursor;
    }
    if let Some(mut updated) = new_content {
        updated.push_str(&content[copied_up_to..]);
        if !updated.ends_with(TEXT_LF) {
            updated.push(TEXT_LF);
        }
        fs::write(file_path, updated)?;
        return Ok(true);
    }
    Ok(false)
}

/// Find all Rust files in workspace synchronously.
///
/// # Arguments
///
/// - `&Path` - Path to Cargo.toml
///
/// # Returns
///
/// - `Result<Vec<PathBuf>, io::Error>` - List of Rust file paths
pub(crate) fn find_rust_files_sync(manifest_path: &Path) -> Result<Vec<PathBuf>, io::Error> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    let workspace_root: &Path = manifest_path.parent().unwrap_or(Path::new("."));
    let src_dir: PathBuf = workspace_root.join("src");
    if src_dir.exists() {
        dirs.push(src_dir);
    }
    let content: String = fs::read_to_string(manifest_path)?;
    if let Some(fast_root) = fast_scan_root_workspace_manifest(&content, false) {
        for pattern in &fast_root.members {
            let member_src: PathBuf = workspace_root.join(pattern).join("src");
            if member_src.exists() {
                dirs.push(member_src);
            }
        }
    } else if let Ok(doc) = from_str::<Value>(&content)
        && let Some(workspace) = doc.get(TOML_WORKSPACE)
        && let Some(members) = workspace
            .get(TOML_MEMBERS)
            .and_then(|m: &Value| m.as_array())
    {
        for member in members {
            if let Some(pattern) = member.as_str() {
                let member_src: PathBuf = workspace_root.join(pattern).join("src");
                if member_src.exists() {
                    dirs.push(member_src);
                }
            }
        }
    }
    let mut files: Vec<PathBuf> = Vec::new();
    let worker_count: usize = if dirs.len() < FMT_PARALLEL_THRESHOLD {
        1
    } else {
        available_parallelism()
            .map(|n: NonZeroUsize| n.get())
            .unwrap_or(1)
            .min(dirs.len())
    };
    if worker_count <= 1 {
        for dir in &dirs {
            find_rust_files_in_dir_sync(dir, &mut files)?;
        }
        return Ok(files);
    }
    let next_idx: AtomicUsize = AtomicUsize::new(0);
    let results: Vec<Result<Vec<PathBuf>, io::Error>> = scope(|s: &Scope<'_, '_>| {
        let mut handles: Vec<ScopedJoinHandle<'_, Result<Vec<PathBuf>, io::Error>>> =
            Vec::with_capacity(worker_count);
        for _ in 0..worker_count {
            let dirs_ref: &[PathBuf] = &dirs;
            let next_ref: &AtomicUsize = &next_idx;
            handles.push(s.spawn(move || {
                let mut local: Vec<PathBuf> = Vec::new();
                loop {
                    let idx: usize = next_ref.fetch_add(1, Ordering::Relaxed);
                    if idx >= dirs_ref.len() {
                        break;
                    }
                    find_rust_files_in_dir_sync(&dirs_ref[idx], &mut local)?;
                }
                Ok(local)
            }));
        }
        let mut collected: Vec<Result<Vec<PathBuf>, io::Error>> = Vec::with_capacity(worker_count);
        for handle in handles {
            collected.push(handle.join().unwrap_or_else(|_| Ok(Vec::new())));
        }
        collected
    });
    for part in results {
        files.extend(part?);
    }
    Ok(files)
}

/// Recursively find Rust files in directory synchronously without allocating paths for non-Rust files.
///
/// # Arguments
///
/// - `&Path` - Directory to search
/// - `&mut Vec<PathBuf>` - Vector to collect file paths
///
/// # Returns
///
/// - `Result<(), io::Error>` - Success or error
pub(crate) fn find_rust_files_in_dir_sync(
    dir: &Path,
    files: &mut Vec<PathBuf>,
) -> Result<(), io::Error> {
    for entry_res in fs::read_dir(dir)? {
        let entry: DirEntry = entry_res?;
        let file_type: FileType = entry.file_type()?;
        if file_type.is_file() {
            let name_os: OsString = entry.file_name();
            if name_os.to_str().unwrap_or_default().ends_with(".rs") {
                files.push(entry.path());
            }
        } else if file_type.is_dir() {
            find_rust_files_in_dir_sync(&entry.path(), files)?;
        }
    }
    Ok(())
}

/// Format derive attributes in all workspace files synchronously using bounded worker threads.
///
/// # Arguments
///
/// - `&str` - Path to Cargo.toml
///
/// # Returns
///
/// - `Result<(), io::Error>` - Success or error
pub(crate) fn format_derive_attributes_sync(manifest_path: &str) -> Result<(), io::Error> {
    let path: &Path = Path::new(manifest_path);
    let files: Vec<PathBuf> = find_rust_files_sync(path)?;
    let total_files: usize = files.len();
    if total_files == 0 {
        return Ok(());
    }
    let worker_count: usize = if total_files < FMT_PARALLEL_THRESHOLD {
        1
    } else {
        let scaled: usize = (total_files / FMT_FILES_PER_WORKER).max(1);
        available_parallelism()
            .map(|n: NonZeroUsize| n.get())
            .unwrap_or(1)
            .min(scaled)
            .min(total_files)
    };
    let modified_count: usize = if worker_count <= 1 {
        let mut count: usize = 0;
        let mut read_buf: String = String::with_capacity(4096);
        for file in &files {
            if format_derive_in_file_sync(file, &mut read_buf)? {
                count += 1;
            }
        }
        count
    } else {
        let next_idx: AtomicUsize = AtomicUsize::new(0);
        let counter: AtomicUsize = AtomicUsize::new(0);
        let first_err: Option<io::Error> = scope(|s: &Scope<'_, '_>| {
            let mut handles: Vec<ScopedJoinHandle<'_, Result<(), io::Error>>> =
                Vec::with_capacity(worker_count);
            for _ in 0..worker_count {
                let files_ref: &[PathBuf] = &files;
                let next_ref: &AtomicUsize = &next_idx;
                let count_ref: &AtomicUsize = &counter;
                handles.push(s.spawn(move || {
                    let mut read_buf: String = String::with_capacity(4096);
                    loop {
                        let idx: usize = next_ref.fetch_add(1, Ordering::Relaxed);
                        if idx >= files_ref.len() {
                            break;
                        }
                        if format_derive_in_file_sync(&files_ref[idx], &mut read_buf)? {
                            count_ref.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                    Ok(())
                }));
            }
            let mut captured: Option<io::Error> = None;
            for handle in handles {
                if let Ok(Err(err)) = handle.join() {
                    let _: &mut io::Error = captured.get_or_insert(err);
                }
            }
            captured
        });
        if let Some(err) = first_err {
            return Err(err);
        }
        counter.load(Ordering::Relaxed)
    };
    if modified_count > 0 {
        log::info!("Sorted derive attributes in {modified_count} files");
    }
    Ok(())
}

/// Logs non-empty stdout and stderr lines from an external formatting or linting subprocess.
///
/// # Arguments
///
/// - `&Output` - Captured child process output.
pub(crate) fn log_command_output(output: &Output) {
    let stdout: String = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr: String = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if !stdout.is_empty() {
        for line in stdout.lines() {
            log::info!("{line}");
        }
    }
    if !stderr.is_empty() {
        let succeeded: bool = output.status.success();
        for line in stderr.lines() {
            if line.is_empty() {
                continue;
            }
            if succeeded {
                log::info!("{line}");
            } else {
                log::error!("{line}");
            }
        }
    }
}

/// Recursively collects `.rs` files with byte sizes under `dir` while skipping ignored build directories.
///
/// # Arguments
///
/// - `&Path` - Directory to traverse.
/// - `&mut HashSet<PathBuf>` - Deduplication set of collected file paths.
/// - `&mut Vec<(u64, PathBuf)>` - Output list of `(byte_size, path)` entries.
///
/// # Returns
///
/// - `Result<(), io::Error>` - Success or filesystem error.
fn collect_rust_files_sized_in_dir(
    dir: &Path,
    seen: &mut HashSet<PathBuf>,
    out: &mut Vec<(u64, PathBuf)>,
) -> Result<(), io::Error> {
    for entry_res in fs::read_dir(dir)? {
        let entry: DirEntry = entry_res?;
        let file_type: FileType = entry.file_type()?;
        let name_os: OsString = entry.file_name();
        let name: &str = name_os.to_str().unwrap_or_default();
        if file_type.is_dir() {
            if !FMT_SKIP_DIRS.contains(&name) {
                collect_rust_files_sized_in_dir(&entry.path(), seen, out)?;
            }
        } else if name.ends_with(FMT_RUST_SUFFIX) {
            push_single_rust_file(entry.path(), seen, out);
        }
    }
    Ok(())
}

/// Appends a single existing `.rs` file with its byte size if not already recorded.
///
/// # Arguments
///
/// - `PathBuf` - Candidate Rust file path.
/// - `&mut HashSet<PathBuf>` - Deduplication set.
/// - `&mut Vec<(u64, PathBuf)>` - Output list of `(byte_size, path)` entries.
fn push_single_rust_file(
    path: PathBuf,
    seen: &mut HashSet<PathBuf>,
    out: &mut Vec<(u64, PathBuf)>,
) {
    if let Ok(meta) = fs::metadata(&path)
        && meta.is_file()
        && seen.insert(path.clone())
    {
        out.push((meta.len(), path));
    }
}

/// Resolves the Rust edition string for a package manifest given an optional workspace default edition.
///
/// # Arguments
///
/// - `&Value` - Parsed package `Cargo.toml` value.
/// - `Option<&str>` - Workspace `[workspace.package].edition`, if defined.
///
/// # Returns
///
/// - `String` - Resolved edition identifier (`"2024"`, `"2021"`, `"2015"`, etc.).
fn resolve_package_edition(pkg_doc: &Value, ws_edition: Option<&str>) -> String {
    match pkg_doc
        .get(TOML_PACKAGE)
        .and_then(|pkg: &Value| pkg.get(TOML_EDITION))
    {
        Some(Value::String(ed)) => ed.clone(),
        Some(Value::Table(tbl))
            if tbl.get(TOML_WORKSPACE).and_then(Value::as_bool) == Some(true) =>
        {
            ws_edition.unwrap_or(RUSTFMT_DEFAULT_EDITION).to_string()
        }
        _ => RUSTFMT_LEGACY_EDITION.to_string(),
    }
}

/// Reads `default_toolchain` from rustup `settings.toml`, returning `None` if directory `[overrides]` are present.
///
/// # Arguments
///
/// - `&Path` - Path to rustup `settings.toml`.
///
/// # Returns
///
/// - `Option<String>` - Default toolchain identifier when unambiguous.
fn read_default_rustup_toolchain(settings_path: &Path) -> Option<String> {
    let content: String = fs::read_to_string(settings_path).ok()?;
    let mut default_tc: Option<String> = None;
    let mut in_overrides: bool = false;
    for line in content.lines() {
        let trimmed: &str = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with('[') {
            in_overrides = trimmed == RUSTUP_OVERRIDES_HEADER;
            continue;
        }
        if in_overrides {
            return None;
        }
        if let Some(rest) = trimmed.strip_prefix(RUSTUP_DEFAULT_TOOLCHAIN_KEY)
            && let Some(rhs) = rest.trim().strip_prefix('=')
            && let Some(unquoted) = rhs
                .trim()
                .strip_prefix('"')
                .and_then(|s: &str| s.strip_suffix('"'))
            && !unquoted.is_empty()
        {
            default_tc = Some(unquoted.to_string());
        }
    }
    default_tc
}

/// Resolves the underlying toolchain `rustfmt` executable when `found` is a `.cargo/bin` rustup proxy shim.
///
/// Falls back to `found` whenever `found` is not a rustup proxy, a directory toolchain override exists,
/// or the direct toolchain binary cannot be confirmed on disk.
///
/// # Arguments
///
/// - `&Path` - Path returned by `which("rustfmt")`.
/// - `&Path` - Workspace root directory checked for `rust-toolchain` overrides.
/// - `Option<&str>` - Optional active `RUSTUP_TOOLCHAIN` override.
///
/// # Returns
///
/// - `Option<PathBuf>` - Direct toolchain `rustfmt` executable if resolved, otherwise `None`.
pub(crate) fn resolve_direct_rustfmt(
    found: &Path,
    workspace_root: &Path,
    toolchain_override: Option<&str>,
) -> Option<PathBuf> {
    let bin_dir: &Path = found.parent()?;
    let cargo_dir: &Path = bin_dir.parent()?;
    let home_dir: &Path = cargo_dir.parent()?;
    let is_cargo_bin: bool = bin_dir.file_name() == Some(OsStr::new(RUSTUP_BIN_DIR))
        && cargo_dir.file_name() == Some(OsStr::new(CARGO_DIR_NAME));
    if !is_cargo_bin
        || workspace_root.join(RUST_TOOLCHAIN_FILE).exists()
        || workspace_root.join(RUST_TOOLCHAIN_TOML_FILE).exists()
    {
        return None;
    }
    let rustup_dir: PathBuf = home_dir.join(RUSTUP_DIR_NAME);
    let toolchain: String = match toolchain_override {
        Some(tc) if !tc.is_empty() => tc.to_string(),
        _ => read_default_rustup_toolchain(&rustup_dir.join(RUSTUP_SETTINGS_FILE))?,
    };
    let file_name: &OsStr = found.file_name()?;
    let candidate: PathBuf = rustup_dir
        .join(RUSTUP_TOOLCHAINS_DIR)
        .join(toolchain)
        .join(RUSTUP_BIN_DIR)
        .join(file_name);
    if candidate.is_file() {
        Some(candidate)
    } else {
        None
    }
}

/// Recursively collects `.rs` files and byte sizes without deduplication overhead when no custom targets exist.
///
/// # Arguments
///
/// - `&Path` - Directory to walk recursively.
/// - `&mut Vec<(u64, PathBuf)>` - Output list of `(byte_size, path)` entries.
///
/// # Returns
///
/// - `Result<(), io::Error>` - Success or filesystem error.
fn collect_rust_files_sized_in_dir_direct(
    dir: &Path,
    out: &mut Vec<(u64, PathBuf)>,
) -> Result<(), io::Error> {
    for entry_res in fs::read_dir(dir)? {
        let entry: DirEntry = entry_res?;
        let file_type: FileType = entry.file_type()?;
        let name_os: OsString = entry.file_name();
        let name: &str = name_os.to_str().unwrap_or_default();
        if file_type.is_dir() {
            if !FMT_SKIP_DIRS.contains(&name) {
                collect_rust_files_sized_in_dir_direct(&entry.path(), out)?;
            }
        } else if name.ends_with(FMT_RUST_SUFFIX) {
            out.push((entry.metadata()?.len(), entry.path()));
        }
    }
    Ok(())
}

/// Fast single-pass scanner extracting edition, optional `build` path, and explicit target paths without a TOML DOM.
///
/// Returns `None` whenever multiline strings, inline edition tables, or non-string `build` entries appear
/// so the caller falls back transparently to `toml::from_str`.
///
/// # Arguments
///
/// - `&str` - Raw package `Cargo.toml` contents.
/// - `Option<&str>` - Workspace `[workspace.package].edition`, if defined.
///
/// # Returns
///
/// - `Option<FastPackageRustTargets>` - Scanned package target metadata on fast-path hit, else `None`.
fn fast_scan_package_rust_targets(
    content: &str,
    ws_edition: Option<&str>,
) -> Option<FastPackageRustTargets> {
    let mut section: u8 = 0;
    let mut saw_package: bool = false;
    let mut edition: Option<String> = None;
    let mut custom_build: Option<String> = None;
    let mut extra_paths: Vec<String> = Vec::new();
    for raw_line in content.lines() {
        let trimmed: &str = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if has_unclosed_multiline_quote(trimmed) {
            return None;
        }
        if trimmed.starts_with('[') {
            let header: &str = strip_toml_line_comment(trimmed);
            if header == TOML_SEC_PACKAGE {
                section = 1;
                saw_package = true;
            } else if header == TOML_SEC_LIB
                || header == TOML_SEC_BIN
                || header == TOML_SEC_TEST
                || header == TOML_SEC_BENCH
                || header == TOML_SEC_EXAMPLE
            {
                section = 2;
            } else {
                section = 0;
            }
            continue;
        }
        if section == 0 {
            continue;
        }
        let line: &str = strip_toml_line_comment(trimmed);
        if section == 1 {
            if let Some(rest) = line.strip_prefix(TOML_EDITION) {
                let trimmed_rest: &str = rest.trim_start();
                if let Some(rhs) = trimmed_rest.strip_prefix('=') {
                    edition = Some(parse_simple_toml_quoted(rhs)?.to_string());
                } else if trimmed_rest == TOML_DOT_WORKSPACE_TRUE {
                    edition = Some(ws_edition.unwrap_or(RUSTFMT_DEFAULT_EDITION).to_string());
                } else {
                    return None;
                }
            } else if let Some(rest) = line.strip_prefix(TOML_BUILD)
                && let Some(rhs) = rest.trim_start().strip_prefix('=')
            {
                custom_build = Some(parse_simple_toml_quoted(rhs)?.to_string());
            }
        } else if let Some(rest) = line.strip_prefix(TOML_PATH)
            && let Some(rhs) = rest.trim_start().strip_prefix('=')
        {
            extra_paths.push(parse_simple_toml_quoted(rhs)?.to_string());
        }
    }
    if !saw_package {
        return None;
    }
    Some(FastPackageRustTargets {
        edition: edition.unwrap_or_else(|| RUSTFMT_LEGACY_EDITION.to_string()),
        custom_build,
        extra_paths,
    })
}

/// Collects all Rust source files and resolved edition for a single package directory.
///
/// # Arguments
///
/// - `&Path` - Package directory containing `Cargo.toml`.
/// - `Option<&str>` - Workspace `[workspace.package].edition`, if defined.
///
/// # Returns
///
/// - `Option<(String, Vec<(u64, PathBuf)>)>` - Resolved edition and `(byte_size, path)` entries.
fn collect_package_rust_targets(
    pkg_dir: &Path,
    ws_edition: Option<&str>,
) -> Option<(String, Vec<(u64, PathBuf)>)> {
    let pkg_manifest: PathBuf = pkg_dir.join(CARGO_TOML);
    let pkg_content: String = fs::read_to_string(&pkg_manifest).ok()?;
    if let Some(fast) = fast_scan_package_rust_targets(&pkg_content, ws_edition) {
        if fast.custom_build.is_none() && fast.extra_paths.is_empty() {
            let mut bucket: Vec<(u64, PathBuf)> = Vec::new();
            let default_build: PathBuf = pkg_dir.join(CARGO_BUILD_RS);
            if let Ok(meta) = fs::metadata(&default_build) {
                bucket.push((meta.len(), default_build));
            }
            for sub_dir in CARGO_TARGET_DIRS {
                let dir_path: PathBuf = pkg_dir.join(sub_dir);
                if dir_path.is_dir() {
                    collect_rust_files_sized_in_dir_direct(&dir_path, &mut bucket).ok()?;
                }
            }
            return Some((fast.edition, bucket));
        }
        let mut seen: HashSet<PathBuf> = HashSet::new();
        let mut bucket: Vec<(u64, PathBuf)> = Vec::new();
        if let Some(ref build_rel) = fast.custom_build {
            push_single_rust_file(pkg_dir.join(build_rel), &mut seen, &mut bucket);
        } else {
            push_single_rust_file(pkg_dir.join(CARGO_BUILD_RS), &mut seen, &mut bucket);
        }
        for extra_rel in &fast.extra_paths {
            push_single_rust_file(pkg_dir.join(extra_rel), &mut seen, &mut bucket);
        }
        for sub_dir in CARGO_TARGET_DIRS {
            let dir_path: PathBuf = pkg_dir.join(sub_dir);
            if dir_path.is_dir() {
                collect_rust_files_sized_in_dir(&dir_path, &mut seen, &mut bucket).ok()?;
            }
        }
        return Some((fast.edition, bucket));
    }
    let pkg_doc: Value = from_str::<Value>(&pkg_content).ok()?;
    let edition: String = resolve_package_edition(&pkg_doc, ws_edition);
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut bucket: Vec<(u64, PathBuf)> = Vec::new();
    if let Some(build_rel) = pkg_doc
        .get(TOML_PACKAGE)
        .and_then(|pkg: &Value| pkg.get(TOML_BUILD))
        .and_then(Value::as_str)
    {
        push_single_rust_file(pkg_dir.join(build_rel), &mut seen, &mut bucket);
    } else {
        push_single_rust_file(pkg_dir.join(CARGO_BUILD_RS), &mut seen, &mut bucket);
    }
    if let Some(lib_path) = pkg_doc
        .get(TOML_LIB)
        .and_then(|lib: &Value| lib.get(TOML_PATH))
        .and_then(Value::as_str)
    {
        push_single_rust_file(pkg_dir.join(lib_path), &mut seen, &mut bucket);
    }
    for target_key in CARGO_ARRAY_TARGET_KEYS {
        if let Some(targets) = pkg_doc.get(*target_key).and_then(Value::as_array) {
            for target in targets {
                if let Some(target_path) = target.get(TOML_PATH).and_then(Value::as_str) {
                    push_single_rust_file(pkg_dir.join(target_path), &mut seen, &mut bucket);
                }
            }
        }
    }
    for sub_dir in CARGO_TARGET_DIRS {
        let dir_path: PathBuf = pkg_dir.join(sub_dir);
        if dir_path.is_dir() {
            collect_rust_files_sized_in_dir(&dir_path, &mut seen, &mut bucket).ok()?;
        }
    }
    Some((edition, bucket))
}

/// Walks ancestor directories of `start_dir` to resolve `[workspace.package].edition` for a member manifest.
///
/// Stops at the nearest ancestor `Cargo.toml` declaring a `[workspace]` table so edition inheritance
/// never crosses an enclosing Cargo workspace boundary.
///
/// # Arguments
///
/// - `&Path` - Canonical directory containing a package manifest without its own `[workspace]` table.
///
/// # Returns
///
/// - `Option<String>` - Inherited workspace edition identifier, or `None` when none is declared.
fn find_ancestor_workspace_edition(start_dir: &Path) -> Option<String> {
    let mut current: Option<&Path> = start_dir.parent();
    while let Some(dir) = current {
        let candidate: PathBuf = dir.join(CARGO_TOML);
        if let Ok(text) = fs::read_to_string(&candidate) {
            if let Some(fast) = fast_scan_root_workspace_manifest(&text, false) {
                if fast.saw_workspace {
                    return fast.workspace_edition;
                }
            } else if let Ok(doc) = from_str::<Value>(&text)
                && let Some(ws) = doc.get(TOML_WORKSPACE)
            {
                return ws
                    .get(TOML_PACKAGE)
                    .and_then(|pkg: &Value| pkg.get(TOML_EDITION))
                    .and_then(Value::as_str)
                    .map(str::to_string);
            }
        }
        current = dir.parent();
    }
    None
}

/// Collects all Rust source files belonging to a Cargo workspace or single-package manifest, grouped by edition.
///
/// Returns `None` when the manifest is missing, unparseable, or uses glob workspace members so the caller
/// transparently falls back to `cargo fmt`.
///
/// # Arguments
///
/// - `&Path` - Path to root `Cargo.toml`.
///
/// # Returns
///
/// - `Option<HashMap<String, Vec<(u64, PathBuf)>>>` - Edition-keyed lists of `(byte_size, path)` entries.
pub(crate) fn collect_workspace_rust_targets(
    manifest_path: &Path,
) -> Option<HashMap<String, Vec<(u64, PathBuf)>>> {
    let content: String = fs::read_to_string(manifest_path).ok()?;
    let workspace_root: &Path = manifest_path
        .parent()
        .filter(|p: &&Path| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let (saw_workspace, mut ws_edition_owned, pkg_dirs): (bool, Option<String>, Vec<PathBuf>) =
        if let Some(fast_root) = fast_scan_root_workspace_manifest(&content, false)
            && (fast_root.saw_members || fast_root.has_root_package)
        {
            let mut dirs: Vec<PathBuf> = Vec::with_capacity(fast_root.members.len() + 1);
            for member_str in &fast_root.members {
                if member_str.contains('*') || member_str.contains('?') || member_str.contains('[')
                {
                    return None;
                }
                dirs.push(workspace_root.join(member_str));
            }
            if fast_root.has_root_package {
                dirs.push(workspace_root.to_path_buf());
            }
            (fast_root.saw_workspace, fast_root.workspace_edition, dirs)
        } else {
            let doc: Value = from_str::<Value>(&content).ok()?;
            let ws_table: Option<&Value> = doc.get(TOML_WORKSPACE);
            let ws_ed: Option<String> = ws_table
                .and_then(|ws: &Value| ws.get(TOML_PACKAGE))
                .and_then(|pkg: &Value| pkg.get(TOML_EDITION))
                .and_then(Value::as_str)
                .map(str::to_string);
            let mut dirs: Vec<PathBuf> = Vec::new();
            if let Some(members) = ws_table
                .and_then(|ws: &Value| ws.get(TOML_MEMBERS))
                .and_then(Value::as_array)
            {
                for member in members {
                    let member_str: &str = member.as_str()?;
                    if member_str.contains('*')
                        || member_str.contains('?')
                        || member_str.contains('[')
                    {
                        return None;
                    }
                    dirs.push(workspace_root.join(member_str));
                }
            }
            if doc.get(TOML_PACKAGE).is_some() {
                dirs.push(workspace_root.to_path_buf());
            }
            (ws_table.is_some(), ws_ed, dirs)
        };
    if !saw_workspace {
        let resolved_root: PathBuf = fs::canonicalize(workspace_root)
            .ok()
            .unwrap_or(workspace_root.to_path_buf());
        ws_edition_owned = find_ancestor_workspace_edition(&resolved_root);
    }
    let ws_edition: Option<&str> = ws_edition_owned.as_deref();
    if pkg_dirs.is_empty() {
        return None;
    }
    let worker_count: usize = if pkg_dirs.len() < FMT_PARALLEL_THRESHOLD {
        1
    } else {
        available_parallelism()
            .map(|n: NonZeroUsize| n.get())
            .unwrap_or(1)
            .min(pkg_dirs.len())
    };
    let mut by_edition: HashMap<String, Vec<(u64, PathBuf)>> = HashMap::new();
    if worker_count <= 1 {
        for pkg_dir in &pkg_dirs {
            let (edition, files): (String, Vec<(u64, PathBuf)>) =
                collect_package_rust_targets(pkg_dir, ws_edition)?;
            by_edition.entry(edition).or_default().extend(files);
        }
        return Some(by_edition);
    }
    let next_idx: AtomicUsize = AtomicUsize::new(0);
    let pkg_results: Vec<PackageRustTargetsBatch> = scope(|s: &Scope<'_, '_>| {
        let mut handles: Vec<ScopedJoinHandle<'_, PackageRustTargetsBatch>> =
            Vec::with_capacity(worker_count);
        for _ in 0..worker_count {
            let dirs_ref: &[PathBuf] = &pkg_dirs;
            let next_ref: &AtomicUsize = &next_idx;
            handles.push(s.spawn(move || {
                let mut local: Vec<PackageRustTargets> = Vec::new();
                loop {
                    let idx: usize = next_ref.fetch_add(1, Ordering::Relaxed);
                    if idx >= dirs_ref.len() {
                        break;
                    }
                    let pair: PackageRustTargets =
                        collect_package_rust_targets(&dirs_ref[idx], ws_edition)?;
                    local.push(pair);
                }
                Some(local)
            }));
        }
        let mut collected: Vec<PackageRustTargetsBatch> = Vec::with_capacity(worker_count);
        for handle in handles {
            collected.push(handle.join().ok().flatten());
        }
        collected
    });
    for part in pkg_results {
        for (edition, files) in part? {
            by_edition.entry(edition).or_default().extend(files);
        }
    }
    Some(by_edition)
}

/// Spawns `rustfmt` directly across LPT-balanced shards for all discovered edition buckets without waiter threads.
///
/// # Arguments
///
/// - `PathBuf` - Resolved `rustfmt` binary path to execute.
/// - `HashMap<String, Vec<(u64, PathBuf)>>` - Edition-grouped `(byte_size, path)` entries.
/// - `bool` - Whether to pass `--check`.
///
/// # Returns
///
/// - `Result<RustfmtPendingRun, io::Error>` - Spawned child handles ready for [`wait_parallel_rustfmt`].
fn spawn_rustfmt_shards(
    rustfmt_bin: PathBuf,
    by_edition: HashMap<String, Vec<(u64, PathBuf)>>,
    check: bool,
) -> Result<RustfmtPendingRun, io::Error> {
    let max_workers: usize = available_parallelism()
        .map(|n: NonZeroUsize| n.get())
        .unwrap_or(1);
    let mut editions: Vec<(String, Vec<(u64, PathBuf)>)> = by_edition.into_iter().collect();
    editions.sort_by(
        |a: &(String, Vec<(u64, PathBuf)>), b: &(String, Vec<(u64, PathBuf)>)| a.0.cmp(&b.0),
    );
    let mut pending_editions: Vec<RustfmtEditionBatch> = Vec::with_capacity(editions.len());
    for (edition, mut files) in editions {
        if files.is_empty() {
            continue;
        }
        files.sort_by(|a: &(u64, PathBuf), b: &(u64, PathBuf)| {
            b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1))
        });
        let worker_count: usize = max_workers.min(files.len());
        let mut shards: Vec<Vec<PathBuf>> = (0..worker_count).map(|_: usize| Vec::new()).collect();
        let mut loads: Vec<u64> = vec![0; worker_count];
        for (size, path) in files {
            let mut best_idx: usize = 0;
            let mut best_load: u64 = loads[0];
            let mut idx: usize = 1;
            while idx < worker_count {
                if loads[idx] < best_load {
                    best_load = loads[idx];
                    best_idx = idx;
                }
                idx += 1;
            }
            loads[best_idx] =
                loads[best_idx].saturating_add(size.saturating_add(RUSTFMT_FILE_WEIGHT_BIAS));
            shards[best_idx].push(path);
        }
        let mut shard_order: Vec<usize> = (0..worker_count).collect();
        shard_order
            .sort_by(|a: &usize, b: &usize| loads[*b].cmp(&loads[*a]).then_with(|| a.cmp(b)));
        let mut children: Vec<(usize, Child)> = Vec::with_capacity(worker_count);
        for shard_idx in shard_order {
            let mut cmd: process::Command = process::Command::new(&rustfmt_bin);
            cmd.arg(RUSTFMT_FLAG_EDITION)
                .arg(edition.as_str())
                .arg(RUSTFMT_FLAG_CONFIG)
                .arg(RUSTFMT_CONFIG_SKIP_CHILDREN);
            if check {
                cmd.arg(CLI_FLAG_CHECK);
            }
            let child: Child = cmd
                .args(&shards[shard_idx])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()?;
            children.push((shard_idx, child));
        }
        pending_editions.push((edition, shards, children));
    }
    Ok(RustfmtPendingRun {
        rustfmt_bin,
        check,
        editions: pending_editions,
    })
}

/// Waits for all spawned `rustfmt` shard processes and replays diagnostics for any failing shard.
///
/// # Arguments
///
/// - `RustfmtPendingRun` - Spawned shard handles from [`spawn_parallel_rustfmt`].
///
/// # Returns
///
/// - `Result<(), io::Error>` - Formatting outcome across all shards.
pub(crate) fn wait_parallel_rustfmt(pending: RustfmtPendingRun) -> Result<(), io::Error> {
    let RustfmtPendingRun {
        rustfmt_bin,
        check,
        editions,
    }: RustfmtPendingRun = pending;
    for (edition, shards, children) in editions {
        let mut failed_shards: Vec<usize> = Vec::new();
        for (shard_idx, mut child) in children {
            let status: ExitStatus = child.wait()?;
            if !status.success() {
                failed_shards.push(shard_idx);
            }
        }
        if !failed_shards.is_empty() {
            for shard_idx in failed_shards {
                let mut diag: process::Command = process::Command::new(&rustfmt_bin);
                diag.arg(RUSTFMT_FLAG_EDITION)
                    .arg(edition.as_str())
                    .arg(RUSTFMT_FLAG_CONFIG)
                    .arg(RUSTFMT_CONFIG_SKIP_CHILDREN);
                if check {
                    diag.arg(CLI_FLAG_CHECK);
                }
                let output: Output = diag
                    .args(&shards[shard_idx])
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .output()?;
                log_command_output(&output);
            }
            return Err(io::Error::other(ERROR_FMT_FAILED));
        }
    }
    Ok(())
}

/// Discovers Rust targets and spawns `rustfmt` shards immediately without blocking on completion.
///
/// Returns `None` when `rustfmt` is unavailable or workspace discovery falls back to `cargo fmt`.
///
/// # Arguments
///
/// - `&Path` - Path to root `Cargo.toml`.
/// - `bool` - Whether to pass `--check`.
///
/// # Returns
///
/// - `Option<Result<RustfmtPendingRun, io::Error>>` - Pending run handle, or `None` for fallback.
pub(crate) fn spawn_parallel_rustfmt(
    manifest_path: &Path,
    check: bool,
) -> Option<Result<RustfmtPendingRun, io::Error>> {
    let found: PathBuf = which(RUSTFMT).ok()?;
    let workspace_root: &Path = manifest_path
        .parent()
        .filter(|p: &&Path| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let env_tc: Option<String> = var(ENV_RUSTUP_TOOLCHAIN).ok();
    let rustfmt_bin: PathBuf =
        WorkspaceFormatter::resolve_rustfmt_binary(&found, workspace_root, env_tc.as_deref());
    let by_edition: HashMap<String, Vec<(u64, PathBuf)>> =
        collect_workspace_rust_targets(manifest_path)?;
    Some(spawn_rustfmt_shards(rustfmt_bin, by_edition, check))
}

/// Runs `rustfmt --edition <ed> --config skip_children=true` across LPT-balanced parallel shards.
///
/// Returns `None` when `rustfmt` is unavailable or workspace discovery falls back to `cargo fmt`.
///
/// # Arguments
///
/// - `&Path` - Path to root `Cargo.toml`.
/// - `bool` - Whether to pass `--check`.
///
/// # Returns
///
/// - `Option<Result<(), io::Error>>` - Formatting outcome, or `None` to fall back to `cargo fmt`.
pub(crate) fn run_parallel_rustfmt(
    manifest_path: &Path,
    check: bool,
) -> Option<Result<(), io::Error>> {
    let spawned: Result<RustfmtPendingRun, io::Error> =
        spawn_parallel_rustfmt(manifest_path, check)?;
    Some(spawned.and_then(wait_parallel_rustfmt))
}

/// Runs `rustfmt` in parallel across sharded workspace files, falling back to `cargo fmt` when needed.
///
/// # Arguments
///
/// - `Option<&str>` - Optional `--manifest-path` argument.
/// - `bool` - Whether to pass `--check`.
///
/// # Returns
///
/// - `Result<(), io::Error>` - Success or error if formatting fails.
pub(crate) async fn run_cargo_fmt(
    manifest_path: Option<&str>,
    check: bool,
) -> Result<(), io::Error> {
    let manifest: &Path = Path::new(manifest_path.unwrap_or(CARGO_TOML));
    if let Some(parallel_res) = run_parallel_rustfmt(manifest, check) {
        return parallel_res;
    }
    let mut cmd: Command = Command::new(CARGO);
    cmd.arg(CARGO_FMT);
    if check {
        cmd.arg(CLI_FLAG_CHECK);
    }
    if let Some(manifest) = manifest_path {
        cmd.arg(CLI_FLAG_MANIFEST_PATH).arg(manifest);
    }
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let output: Output = cmd.output().await?;
    log_command_output(&output);
    if !output.status.success() {
        return Err(io::Error::other(ERROR_FMT_FAILED));
    }
    Ok(())
}

/// Check if cargo-clippy is installed
///
/// # Returns
///
/// - `bool` - True if cargo-clippy is available
pub(crate) fn is_cargo_clippy_installed() -> bool {
    which(CARGO_CLIPPY).is_ok()
}

/// Install cargo-clippy using rustup
///
/// # Returns
///
/// - `Result<(), io::Error>` - Success or error
pub(crate) async fn install_cargo_clippy() -> Result<(), io::Error> {
    log::warn!("cargo-clippy not found, installing...");
    let output: Output = Command::new(RUSTUP)
        .arg(RUSTUP_COMPONENT)
        .arg("add")
        .arg(CLIPPY)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await?;
    log_command_output(&output);
    if !output.status.success() {
        return Err(io::Error::other(ERROR_CLIPPY_INSTALL_FAILED));
    }
    Ok(())
}

/// Execute clippy fix command
///
/// # Arguments
///
/// - `&Args` - The parsed arguments
///
/// # Returns
///
/// - `Result<(), io::Error>` - Success or error
pub(crate) async fn execute_clippy_fix(args: &Args) -> Result<(), io::Error> {
    if !is_cargo_clippy_installed() {
        install_cargo_clippy().await?;
    }
    let mut cmd: Command = Command::new(CARGO);
    cmd.arg(CLIPPY)
        .arg(CLI_FLAG_FIX)
        .arg(CLI_FLAG_WORKSPACE)
        .arg(CLI_FLAG_ALL_TARGETS)
        .arg(CLI_FLAG_ALLOW_DIRTY);
    if let Some(ref manifest_path) = args.manifest_path {
        cmd.arg(CLI_FLAG_MANIFEST_PATH).arg(manifest_path);
    }
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let output: Output = cmd.output().await?;
    log_command_output(&output);
    if !output.status.success() {
        return Err(io::Error::other(ERROR_CLIPPY_FIX_FAILED));
    }
    Ok(())
}
