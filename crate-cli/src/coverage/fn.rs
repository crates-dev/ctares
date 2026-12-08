use super::*;

/// Evaluates whether a measured `(covered, total)` metric satisfies `threshold_pct`.
///
/// When `threshold_pct >= 100.0`, exact equality `covered == total` is required so
/// fractional misses such as `9999/10000` never pass via floating-point rounding.
///
/// # Arguments
///
/// - `usize` - Covered item count.
/// - `usize` - Total item count.
/// - `f64` - Minimum required percentage (`0.0..=100.0`).
///
/// # Returns
///
/// - `(f64, bool)` - Tuple of `(computed_percent, threshold_satisfied)`.
pub fn check_metric_threshold(covered: usize, total: usize, threshold_pct: f64) -> (f64, bool) {
    let pct: f64 = if total == 0 {
        100.0
    } else {
        (covered as f64) * 100.0 / (total as f64)
    };
    let ok: bool = if threshold_pct >= 100.0 {
        covered == total
    } else {
        pct + 1e-9 >= threshold_pct
    };
    (pct, ok)
}

/// Evaluates an optional coverage threshold, always passing when `threshold_pct` is `None`.
///
/// # Arguments
///
/// - `usize` - Covered item count.
/// - `usize` - Total item count.
/// - `Option<f64>` - Optional minimum required percentage; `None` disables gating.
///
/// # Returns
///
/// - `(f64, bool)` - Tuple of `(computed_percent, gate_passed)`.
pub fn check_optional_threshold(
    covered: usize,
    total: usize,
    threshold_pct: Option<f64>,
) -> (f64, bool) {
    match threshold_pct {
        Some(threshold) => check_metric_threshold(covered, total, threshold),
        None => {
            let pct: f64 = if total == 0 {
                100.0
            } else {
                (covered as f64) * 100.0 / (total as f64)
            };
            (pct, true)
        }
    }
}

/// Parses `git diff --unified=0` output into a map of canonical file paths to modified 1-based line numbers.
///
/// # Arguments
///
/// - `&Path` - Canonical repository root directory.
/// - `&str` - Raw unified-zero diff text.
///
/// # Returns
///
/// - `HashMap<PathBuf, HashSet<usize>>` - Changed 1-based line sets keyed by canonical file path.
pub fn parse_unified_diff_lines(
    repo_root: &Path,
    diff_text: &str,
) -> HashMap<PathBuf, HashSet<usize>> {
    let mut changed: HashMap<PathBuf, HashSet<usize>> = HashMap::new();
    let mut current_file: Option<PathBuf> = None;
    for line in diff_text.lines() {
        if let Some(rel) = line.strip_prefix(DIFF_PLUS_HEADER) {
            let candidate: PathBuf = repo_root.join(rel.trim());
            let resolved: PathBuf = fs::canonicalize(&candidate).unwrap_or(candidate);
            current_file = Some(resolved);
        } else if let Some(after_at) = line.strip_prefix(DIFF_HUNK_PREFIX)
            && let Some(ref file_path) = current_file
            && let Some((_, plus_part)) = after_at.split_once('+')
        {
            let range_token: &str = plus_part.split_whitespace().next().unwrap_or_default();
            let (start_str, count_opt): (&str, Option<&str>) = match range_token.split_once(',') {
                Some((s, c)) => (s, Some(c)),
                None => (range_token, None),
            };
            if let Ok(start_line) = start_str.parse::<usize>() {
                let count: usize = match count_opt {
                    Some(c_str) => c_str.parse::<usize>().unwrap_or(0),
                    None => 1,
                };
                if count > 0 {
                    let set: &mut HashSet<usize> = changed.entry(file_path.clone()).or_default();
                    for ln in start_line..start_line + count {
                        set.insert(ln);
                    }
                }
            }
        }
    }
    changed
}

/// Returns whether dev/test profile environment overrides should be applied for instrumentation.
///
/// Returns `false` when the caller explicitly requested `--release` or `--profile`.
///
/// # Arguments
///
/// - `&CoverageOptions` - Coverage options including passthrough `cargo_args`.
///
/// # Returns
///
/// - `bool` - `true` when unoptimized debuginfo overrides should be applied.
pub fn should_apply_dev_profile_overrides(options: &CoverageOptions) -> bool {
    !options.get_cargo_args().iter().any(|arg: &String| {
        arg == CARGO_FLAG_RELEASE
            || arg == CARGO_FLAG_PROFILE
            || arg.starts_with(&format!("{CARGO_FLAG_PROFILE}="))
    })
}

/// Checks whether a source file belongs to tracked workspace production Rust code.
///
/// # Arguments
///
/// - `&Path` - Candidate source file path.
/// - `&Path` - Canonical workspace root directory.
/// - `&[String]` - Excluded package or relative directory prefixes.
///
/// # Returns
///
/// - `Option<(String, PathBuf)>` - Normalized workspace-relative POSIX path and resolved path if tracked, or `None`.
fn classify_tracked_source(
    file_path: &Path,
    repo_root: &Path,
    excludes: &[String],
) -> Option<(String, PathBuf)> {
    let resolved: PathBuf =
        fs::canonicalize(file_path).unwrap_or_else(|_: io::Error| file_path.to_path_buf());
    let rel_path: &Path = resolved.strip_prefix(repo_root).ok()?;
    let rel_str: String = rel_path.to_string_lossy().replace('\\', "/");
    if !rel_str.ends_with(EXT_RS_SUFFIX)
        || rel_str.starts_with(PATH_PREFIX_TESTS)
        || rel_str.contains(PATH_SEG_TESTS)
        || rel_str.ends_with(PATH_SUFFIX_TESTS_RS)
        || rel_str.starts_with(PATH_PREFIX_TARGET)
        || rel_str.contains(PATH_SEG_TARGET)
    {
        return None;
    }
    for ex in excludes {
        let trimmed: &str = ex.trim_end_matches('/');
        if let Some(rest) = rel_str.strip_prefix(trimmed)
            && (rest.is_empty() || rest.starts_with('/'))
        {
            return None;
        }
    }
    Some((rel_str, resolved))
}

/// Accumulates per-line execution counts from `llvm-cov` segment tuples into `line_counts`.
///
/// # Arguments
///
/// - `&[serde_json::Value]` - Raw segment array from an `llvm-cov` JSON file entry.
/// - `&mut HashMap<usize, usize>` - Destination map from executable 1-based line number to max execution count.
fn accumulate_segment_line_counts(
    segments: &[serde_json::Value],
    line_counts: &mut HashMap<usize, usize>,
) {
    let len: usize = segments.len();
    let mut idx: usize = 0;
    while idx < len {
        if let Some(arr) = segments[idx].as_array()
            && arr.len() >= 5
        {
            let line: usize = arr[0].as_u64().unwrap_or(0) as usize;
            let count: usize = arr[2].as_u64().unwrap_or(0) as usize;
            let has_count: bool = arr[3]
                .as_u64()
                .map_or(arr[3].as_bool().unwrap_or(false), |v: u64| v != 0);
            let is_entry: bool = arr[4]
                .as_u64()
                .map_or(arr[4].as_bool().unwrap_or(false), |v: u64| v != 0);
            let is_gap: bool = if arr.len() > 5 {
                arr[5]
                    .as_u64()
                    .map_or(arr[5].as_bool().unwrap_or(false), |v: u64| v != 0)
            } else {
                false
            };
            if has_count && !is_gap {
                if is_entry {
                    let entry_ref: &mut usize = line_counts.entry(line).or_insert(0);
                    if count > *entry_ref {
                        *entry_ref = count;
                    }
                }
                if idx + 1 < len
                    && let Some(next_arr) = segments[idx + 1].as_array()
                    && next_arr.len() >= 2
                {
                    let next_line: usize = next_arr[0].as_u64().unwrap_or(0) as usize;
                    let next_col: usize = next_arr[1].as_u64().unwrap_or(0) as usize;
                    let end_line: usize = if next_col > 1 {
                        next_line
                    } else {
                        next_line.saturating_sub(1)
                    };
                    if end_line >= line {
                        for ln in line..=end_line {
                            let entry_ref: &mut usize = line_counts.entry(ln).or_insert(0);
                            if count > *entry_ref {
                                *entry_ref = count;
                            }
                        }
                    }
                }
            }
        }
        idx += 1;
    }
}

/// Formats an optional threshold label for summary logging.
///
/// # Arguments
///
/// - `Option<f64>` - Optional threshold value.
///
/// # Returns
///
/// - `String` - Formatted threshold text or `ungated`.
fn format_threshold_label(threshold: Option<f64>) -> String {
    match threshold {
        Some(val) => format!(">= {val:.2}%"),
        None => THRESHOLD_UNGATED_LABEL.to_owned(),
    }
}

/// Maps a `serde_json::Error` into `CoverageError::ReportParseFailed`.
///
/// # Arguments
///
/// - `serde_json::Error` - JSON serialization or deserialization error.
///
/// # Returns
///
/// - `CoverageError` - Wrapped parse/serialization error.
fn map_serde_err(err: serde_json::Error) -> CoverageError {
    CoverageError::ReportParseFailed(err.to_string())
}

/// Resolves a raw filename from LLVM export into a cached accumulator slot index.
///
/// # Arguments
///
/// - `&'a str` - Raw filename string from the LLVM JSON payload.
/// - `&Path` - Canonical workspace root directory.
/// - `&[String]` - Excluded package or directory prefixes.
/// - `&mut HashMap<&'a str, Option<usize>>` - Per-run cache mapping raw filenames to slot indices.
/// - `&mut HashMap<String, usize>` - Map from normalized workspace-relative path to slot index.
/// - `&mut Vec<MergedFileAccum>` - Dense list of per-file coverage accumulators.
///
/// # Returns
///
/// - `Option<usize>` - Accumulator slot index when the file is tracked, otherwise `None`.
fn resolve_file_slot<'a>(
    raw_filename: &'a str,
    repo_root: &Path,
    excludes: &[String],
    raw_path_cache: &mut HashMap<&'a str, Option<usize>>,
    rel_to_slot: &mut HashMap<String, usize>,
    merged_files: &mut Vec<MergedFileAccum>,
) -> Option<usize> {
    if let Some(&cached) = raw_path_cache.get(raw_filename) {
        return cached;
    }
    let slot: Option<usize> = classify_tracked_source(Path::new(raw_filename), repo_root, excludes)
        .map(|(rel_name, resolved_file): (String, PathBuf)| {
            if let Some(&existing) = rel_to_slot.get(&rel_name) {
                existing
            } else {
                let idx: usize = merged_files.len();
                rel_to_slot.insert(rel_name.clone(), idx);
                merged_files.push(MergedFileAccum {
                    rel_name,
                    resolved_file,
                    lines: HashMap::new(),
                    branches: HashMap::new(),
                    regions: HashMap::new(),
                    functions: HashMap::new(),
                });
                idx
            }
        });
    raw_path_cache.insert(raw_filename, slot);
    slot
}

/// Checks whether a sorted line slice contains at least one line within `[start, end]`.
///
/// # Arguments
///
/// - `&[usize]` - Ascending sorted changed 1-based line numbers.
/// - `usize` - Inclusive range start line.
/// - `usize` - Inclusive range end line.
///
/// # Returns
///
/// - `bool` - `true` if any changed line lies inside `[start, end]`.
#[inline]
fn range_intersects_sorted(sorted_lines: &[usize], start: usize, end: usize) -> bool {
    let idx: usize = sorted_lines.partition_point(|&ln: &usize| ln < start);
    idx < sorted_lines.len() && sorted_lines[idx] <= end
}

/// Evaluates one metric against an optional threshold and records any gate failure.
///
/// # Arguments
///
/// - `&str` - Metric identifier.
/// - `usize` - Covered item count.
/// - `usize` - Total item count.
/// - `Option<f64>` - Optional required percentage threshold.
/// - `&mut Vec<String>` - Accumulator for failed gate descriptions.
///
/// # Returns
///
/// - `MetricCoverage` - Computed coverage metric summary.
fn evaluate_metric(
    label: &str,
    covered: usize,
    total: usize,
    threshold: Option<f64>,
    failed_gates: &mut Vec<String>,
) -> MetricCoverage {
    let (percent, ok): (f64, bool) = check_optional_threshold(covered, total, threshold);
    if !ok {
        let req: f64 = threshold.unwrap_or(100.0);
        failed_gates.push(format!(
            "{label}: {covered}/{total} ({percent:.2}% < {req:.2}%)"
        ));
    }
    MetricCoverage::new(covered, total, percent)
}

/// Evaluates a `cargo llvm-cov --json` payload against all optionally configured metric thresholds.
///
/// Generic monomorphizations and repeated file entries are folded by exact source coordinates before
/// computing file and workspace totals so covered generic code is never penalized by empty test targets.
/// Any metric whose threshold is `None` is measured and reported without gating.
///
/// # Arguments
///
/// - `&Path` - Canonical workspace root directory.
/// - `&str` - Raw JSON produced by `cargo llvm-cov --json`.
/// - `&HashMap<PathBuf, HashSet<usize>>` - Changed 1-based lines per canonical file path.
/// - `&CoverageOptions` - Thresholds and exclusion filters.
///
/// # Returns
///
/// - `Result<CoverageReport, CoverageError>` - Passing report or `ThresholdNotMet` / parse error.
pub fn evaluate_llvm_cov_export(
    repo_root: &Path,
    raw_json: &str,
    changed_lines: &HashMap<PathBuf, HashSet<usize>>,
    options: &CoverageOptions,
) -> Result<CoverageReport, CoverageError> {
    let parsed: LlvmExportRoot = serde_json::from_str(raw_json).map_err(map_serde_err)?;
    let mut raw_path_cache: HashMap<&str, Option<usize>> = HashMap::new();
    let mut rel_to_slot: HashMap<String, usize> = HashMap::new();
    let mut merged_files: Vec<MergedFileAccum> = Vec::new();
    let mut inst_covered: usize = 0;
    let mut inst_total: usize = 0;
    let excludes: &[String] = options.get_excludes();
    for data_entry in &parsed.data {
        for f_entry in &data_entry.files {
            let Some(slot_idx) = resolve_file_slot(
                &f_entry.filename,
                repo_root,
                excludes,
                &mut raw_path_cache,
                &mut rel_to_slot,
                &mut merged_files,
            ) else {
                continue;
            };
            let entry: &mut MergedFileAccum = &mut merged_files[slot_idx];
            accumulate_segment_line_counts(&f_entry.segments, &mut entry.lines);
            for br_val in &f_entry.branches {
                if let Some(arr) = br_val.as_array()
                    && arr.len() >= 6
                {
                    let key: CoverageSpanKey = (
                        arr[0].as_u64().unwrap_or(0) as usize,
                        arr[1].as_u64().unwrap_or(0) as usize,
                        arr[2].as_u64().unwrap_or(0) as usize,
                        arr[3].as_u64().unwrap_or(0) as usize,
                    );
                    let t_cnt: usize = arr[4].as_u64().unwrap_or(0) as usize;
                    let f_cnt: usize = arr[5].as_u64().unwrap_or(0) as usize;
                    let slot: &mut (usize, usize) = entry.branches.entry(key).or_insert((0, 0));
                    slot.0 = slot.0.saturating_add(t_cnt);
                    slot.1 = slot.1.saturating_add(f_cnt);
                }
            }
        }
        for func_entry in &data_entry.functions {
            let Some(primary_name) = func_entry.filenames.first() else {
                continue;
            };
            let Some(primary_slot) = resolve_file_slot(
                primary_name,
                repo_root,
                excludes,
                &mut raw_path_cache,
                &mut rel_to_slot,
                &mut merged_files,
            ) else {
                continue;
            };
            inst_total += 1;
            if func_entry.count > 0 {
                inst_covered += 1;
            }
            let mut fn_span: Option<CoverageSpanKey> = None;
            for reg_val in &func_entry.regions {
                let Some(arr) = reg_val.as_array() else {
                    continue;
                };
                if arr.len() < 8 {
                    continue;
                }
                let kind: u64 = arr[7].as_u64().unwrap_or(u64::MAX);
                if kind != 0 {
                    continue;
                }
                let file_id: usize = arr[5].as_u64().unwrap_or(0) as usize;
                let Some(reg_fname) = func_entry.filenames.get(file_id) else {
                    continue;
                };
                let Some(reg_slot) = resolve_file_slot(
                    reg_fname,
                    repo_root,
                    excludes,
                    &mut raw_path_cache,
                    &mut rel_to_slot,
                    &mut merged_files,
                ) else {
                    continue;
                };
                let l_start: usize = arr[0].as_u64().unwrap_or(0) as usize;
                let c_start: usize = arr[1].as_u64().unwrap_or(0) as usize;
                let l_end: usize = arr[2].as_u64().unwrap_or(0) as usize;
                let c_end: usize = arr[3].as_u64().unwrap_or(0) as usize;
                let reg_cnt: usize = arr[4].as_u64().unwrap_or(0) as usize;
                let coords: CoverageSpanKey = (l_start, c_start, l_end, c_end);
                if file_id == 0 && fn_span.is_none() {
                    fn_span = Some(coords);
                }
                let r_slot: &mut usize = merged_files[reg_slot].regions.entry(coords).or_insert(0);
                if reg_cnt > *r_slot {
                    *r_slot = reg_cnt;
                }
            }
            if let Some(span_key) = fn_span {
                let f_slot: &mut usize = merged_files[primary_slot]
                    .functions
                    .entry(span_key)
                    .or_insert(0);
                if func_entry.count > *f_slot {
                    *f_slot = func_entry.count;
                }
            }
        }
    }
    let mut lines_covered: usize = 0;
    let mut lines_total: usize = 0;
    let mut branches_covered: usize = 0;
    let mut branches_total: usize = 0;
    let mut regions_covered: usize = 0;
    let mut regions_total: usize = 0;
    let mut functions_covered: usize = 0;
    let mut functions_total: usize = 0;
    let mut inc_lines_covered: usize = 0;
    let mut inc_lines_total: usize = 0;
    let mut inc_branches_covered: usize = 0;
    let mut inc_branches_total: usize = 0;
    let mut inc_regions_covered: usize = 0;
    let mut inc_regions_total: usize = 0;
    let mut inc_functions_covered: usize = 0;
    let mut inc_functions_total: usize = 0;
    let mut files: Vec<FileCoverageStat> = Vec::with_capacity(merged_files.len());
    for MergedFileAccum {
        rel_name,
        resolved_file,
        lines: line_map,
        branches: folded_branches,
        regions: folded_regions,
        functions: folded_functions,
    } in merged_files
    {
        let f_lc: usize = line_map.len();
        let f_lcov: usize = line_map.values().filter(|&&cnt: &&usize| cnt > 0).count();
        let f_bc: usize = folded_branches.len() * 2;
        let f_bcov: usize = folded_branches
            .values()
            .map(|&(tc, fc): &(usize, usize)| usize::from(tc > 0) + usize::from(fc > 0))
            .sum();
        let f_rc: usize = folded_regions.len();
        let f_rcov: usize = folded_regions
            .values()
            .filter(|&&cnt: &&usize| cnt > 0)
            .count();
        let f_fc: usize = folded_functions.len();
        let f_fcov: usize = folded_functions
            .values()
            .filter(|&&cnt: &&usize| cnt > 0)
            .count();
        lines_total += f_lc;
        lines_covered += f_lcov;
        branches_total += f_bc;
        branches_covered += f_bcov;
        regions_total += f_rc;
        regions_covered += f_rcov;
        functions_total += f_fc;
        functions_covered += f_fcov;
        let mut missed_lines: Vec<usize> = line_map
            .iter()
            .filter_map(|(&ln, &cnt): (&usize, &usize)| if cnt == 0 { Some(ln) } else { None })
            .collect();
        missed_lines.sort_unstable();
        let mut missed_branches: Vec<[usize; 4]> = folded_branches
            .iter()
            .filter_map(
                |(&(ls, cs, _, _), &(tc, fc)): (&(usize, usize, usize, usize), &(usize, usize))| {
                    if tc == 0 || fc == 0 {
                        Some([ls, cs, tc, fc])
                    } else {
                        None
                    }
                },
            )
            .collect();
        missed_branches.sort_unstable();
        if let Some(diff_set) = changed_lines.get(&resolved_file) {
            let mut sorted_diff: Vec<usize> = diff_set.iter().copied().collect();
            sorted_diff.sort_unstable();
            for (&ln, &cnt) in &line_map {
                if diff_set.contains(&ln) {
                    inc_lines_total += 1;
                    if cnt > 0 {
                        inc_lines_covered += 1;
                    }
                }
            }
            for (&(ls, _, _, _), &(tc, fc)) in &folded_branches {
                if diff_set.contains(&ls) {
                    inc_branches_total += 2;
                    if tc > 0 {
                        inc_branches_covered += 1;
                    }
                    if fc > 0 {
                        inc_branches_covered += 1;
                    }
                }
            }
            for (&(ls, _, le, _), &cnt) in &folded_regions {
                if range_intersects_sorted(&sorted_diff, ls, le) {
                    inc_regions_total += 1;
                    if cnt > 0 {
                        inc_regions_covered += 1;
                    }
                }
            }
            for (&(ls, _, le, _), &cnt) in &folded_functions {
                if range_intersects_sorted(&sorted_diff, ls, le) {
                    inc_functions_total += 1;
                    if cnt > 0 {
                        inc_functions_covered += 1;
                    }
                }
            }
        }
        files.push(FileCoverageStat {
            path: rel_name,
            lines_covered: f_lcov,
            lines_total: f_lc,
            branches_covered: f_bcov,
            branches_total: f_bc,
            regions_covered: f_rcov,
            regions_total: f_rc,
            functions_covered: f_fcov,
            functions_total: f_fc,
            missed_lines,
            missed_branches,
        });
    }
    files.sort_by(|a: &FileCoverageStat, b: &FileCoverageStat| a.get_path().cmp(b.get_path()));
    let mut failed_gates: Vec<String> = Vec::new();
    let full_lines: MetricCoverage = evaluate_metric(
        METRIC_FULL_LINES,
        lines_covered,
        lines_total,
        options.try_get_line_threshold(),
        &mut failed_gates,
    );
    let full_branches: MetricCoverage = evaluate_metric(
        METRIC_FULL_BRANCHES,
        branches_covered,
        branches_total,
        options.try_get_branch_threshold(),
        &mut failed_gates,
    );
    let full_regions: MetricCoverage = evaluate_metric(
        METRIC_FULL_REGIONS,
        regions_covered,
        regions_total,
        options.try_get_region_threshold(),
        &mut failed_gates,
    );
    let full_functions: MetricCoverage = evaluate_metric(
        METRIC_FULL_FUNCTIONS,
        functions_covered,
        functions_total,
        options.try_get_function_threshold(),
        &mut failed_gates,
    );
    let full_instantiations: MetricCoverage = evaluate_metric(
        METRIC_FULL_INSTANTIATIONS,
        inst_covered,
        inst_total,
        options.try_get_instantiation_threshold(),
        &mut failed_gates,
    );
    let inc_lines: MetricCoverage = evaluate_metric(
        METRIC_INC_LINES,
        inc_lines_covered,
        inc_lines_total,
        options.try_get_inc_line_threshold(),
        &mut failed_gates,
    );
    let inc_branches: MetricCoverage = evaluate_metric(
        METRIC_INC_BRANCHES,
        inc_branches_covered,
        inc_branches_total,
        options.try_get_inc_branch_threshold(),
        &mut failed_gates,
    );
    let inc_regions: MetricCoverage = evaluate_metric(
        METRIC_INC_REGIONS,
        inc_regions_covered,
        inc_regions_total,
        options.try_get_inc_region_threshold(),
        &mut failed_gates,
    );
    let inc_functions: MetricCoverage = evaluate_metric(
        METRIC_INC_FUNCTIONS,
        inc_functions_covered,
        inc_functions_total,
        options.try_get_inc_function_threshold(),
        &mut failed_gates,
    );
    let passed: bool = failed_gates.is_empty();
    let report: CoverageReport = CoverageReport {
        full_lines,
        full_branches,
        full_regions,
        full_functions,
        full_instantiations,
        inc_lines,
        inc_branches,
        inc_regions,
        inc_functions,
        failed_gates,
        passed,
        files,
    };
    if let Some(json_path) = options.try_get_json_out() {
        let parent: &Path = json_path.parent().unwrap_or(Path::new(""));
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
        let serialized: String = serde_json::to_string_pretty(&report).map_err(map_serde_err)?;
        fs::write(json_path, serialized)?;
    }
    log::info!(
        "Coverage Full: lines {}/{} ({:.2}%, {}), branches {}/{} ({:.2}%, {}), regions {}/{} ({:.2}%, {}), functions {}/{} ({:.2}%, {}), instantiations {}/{} ({:.2}%, {})",
        report.get_full_lines().get_covered(),
        report.get_full_lines().get_total(),
        report.get_full_lines().get_percent(),
        format_threshold_label(options.try_get_line_threshold()),
        report.get_full_branches().get_covered(),
        report.get_full_branches().get_total(),
        report.get_full_branches().get_percent(),
        format_threshold_label(options.try_get_branch_threshold()),
        report.get_full_regions().get_covered(),
        report.get_full_regions().get_total(),
        report.get_full_regions().get_percent(),
        format_threshold_label(options.try_get_region_threshold()),
        report.get_full_functions().get_covered(),
        report.get_full_functions().get_total(),
        report.get_full_functions().get_percent(),
        format_threshold_label(options.try_get_function_threshold()),
        report.get_full_instantiations().get_covered(),
        report.get_full_instantiations().get_total(),
        report.get_full_instantiations().get_percent(),
        format_threshold_label(options.try_get_instantiation_threshold()),
    );
    log::info!(
        "Coverage Incremental ({}): lines {}/{} ({:.2}%, {}), branches {}/{} ({:.2}%, {}), regions {}/{} ({:.2}%, {}), functions {}/{} ({:.2}%, {})",
        options.get_base_ref(),
        report.get_inc_lines().get_covered(),
        report.get_inc_lines().get_total(),
        report.get_inc_lines().get_percent(),
        format_threshold_label(options.try_get_inc_line_threshold()),
        report.get_inc_branches().get_covered(),
        report.get_inc_branches().get_total(),
        report.get_inc_branches().get_percent(),
        format_threshold_label(options.try_get_inc_branch_threshold()),
        report.get_inc_regions().get_covered(),
        report.get_inc_regions().get_total(),
        report.get_inc_regions().get_percent(),
        format_threshold_label(options.try_get_inc_region_threshold()),
        report.get_inc_functions().get_covered(),
        report.get_inc_functions().get_total(),
        report.get_inc_functions().get_percent(),
        format_threshold_label(options.try_get_inc_function_threshold()),
    );
    let missed_limit: usize = match options.try_get_show_missed() {
        Some(limit) => limit,
        None if !passed => DEFAULT_SHOW_MISSED_FILES,
        None => 0,
    };
    if missed_limit > 0 {
        let mut uncovered: Vec<&FileCoverageStat> = report
            .get_files()
            .iter()
            .filter(|st: &&FileCoverageStat| {
                st.get_lines_covered() < st.get_lines_total()
                    || st.get_branches_covered() < st.get_branches_total()
            })
            .collect();
        uncovered.sort_by_key(|st: &&FileCoverageStat| {
            cmp::Reverse(
                (st.get_lines_total() - st.get_lines_covered())
                    + (st.get_branches_total() - st.get_branches_covered()),
            )
        });
        for st in uncovered.into_iter().take(missed_limit) {
            log::info!(
                "  {}: lines {}/{}, branches {}/{}, missed_lines={:?}, missed_branches={:?}",
                st.get_path(),
                st.get_lines_covered(),
                st.get_lines_total(),
                st.get_branches_covered(),
                st.get_branches_total(),
                st.get_missed_lines(),
                st.get_missed_branches(),
            );
        }
    }
    if !passed {
        return Err(CoverageError::ThresholdNotMet(Box::new(report)));
    }
    Ok(report)
}

/// Resolves excluded Cargo package names by matching directory prefixes or direct package names.
///
/// # Arguments
///
/// - `&Path` - Canonical workspace root directory.
/// - `&[String]` - Raw `--exclude` specifications.
///
/// # Returns
///
/// - `Vec<String>` - Package names to pass to `cargo llvm-cov --exclude`.
fn resolve_excluded_package_names(repo_root: &Path, excludes: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(excludes.len());
    for ex in excludes {
        let trimmed: &str = ex.trim_end_matches('/');
        let sub_manifest: PathBuf = repo_root.join(trimmed).join(CARGO_TOML);
        if let Ok(content) = fs::read_to_string(&sub_manifest)
            && let Ok(parsed) = from_str::<Value>(&content)
            && let Some(pkg_name) = parsed
                .get(TOML_PACKAGE)
                .and_then(|p: &Value| p.get(TOML_NAME))
                .and_then(Value::as_str)
        {
            out.push(pkg_name.to_owned());
            continue;
        }
        out.push(trimmed.to_owned());
    }
    out
}

/// Checks whether custom `cargo_args` already specify an explicit Cargo target-selection flag.
///
/// # Arguments
///
/// - `&[String]` - Extra `cargo llvm-cov` flags supplied by the caller.
///
/// # Returns
///
/// - `bool` - `true` when an explicit target selector is already present.
fn has_explicit_target_selector(cargo_args: &[String]) -> bool {
    cargo_args.iter().any(|arg: &String| {
        matches!(
            arg.as_str(),
            CARGO_FLAG_LIB
                | CARGO_FLAG_BINS
                | CARGO_FLAG_BIN
                | CARGO_FLAG_TEST_TARGET
                | CARGO_FLAG_TESTS
                | CARGO_FLAG_DOC
                | CARGO_FLAG_DOCTESTS
                | CARGO_FLAG_EXAMPLES
                | CARGO_FLAG_BENCHES
                | CARGO_FLAG_ALL_TARGETS
        )
    })
}

/// Extracts the value of a passthrough `--flag <VAL>` or `--flag=<VAL>` from `cargo_args`.
///
/// # Arguments
///
/// - `&[String]` - Extra `cargo llvm-cov` flags supplied by the caller.
/// - `&str` - Flag name to locate.
///
/// # Returns
///
/// - `Option<String>` - Extracted flag value if present.
fn extract_cargo_flag_value(cargo_args: &[String], flag: &str) -> Option<String> {
    let mut idx: usize = 0;
    while idx < cargo_args.len() {
        let arg: &str = cargo_args[idx].as_str();
        if arg == flag {
            return cargo_args.get(idx + 1).cloned();
        }
        if let Some(rest) = arg.strip_prefix(flag)
            && let Some(inline_val) = rest.strip_prefix('=')
        {
            return Some(inline_val.to_owned());
        }
        idx += 1;
    }
    None
}

/// Checks whether custom `cargo_args` already contain a specific flag (exact or `--flag=...`).
///
/// # Arguments
///
/// - `&[String]` - Extra `cargo llvm-cov` flags supplied by the caller.
/// - `&str` - Flag name to detect.
///
/// # Returns
///
/// - `bool` - `true` when `flag` is already present.
fn has_flag(cargo_args: &[String], flag: &str) -> bool {
    cargo_args.iter().any(|arg: &String| {
        arg == flag
            || arg
                .strip_prefix(flag)
                .is_some_and(|rest: &str| rest.starts_with('='))
    })
}

/// Builds the full argument vector passed to `cargo` to execute `cargo llvm-cov --json`.
///
/// # Arguments
///
/// - `&Path` - Resolved manifest path.
/// - `&Path` - Canonical workspace root directory.
/// - `&Path` - Output file path for raw `cargo llvm-cov --json` export.
/// - `&CoverageOptions` - Coverage options and passthrough arguments.
///
/// # Returns
///
/// - `Vec<String>` - Complete `cargo` invocation arguments.
pub fn build_cargo_llvm_cov_args(
    manifest_path: &Path,
    repo_root: &Path,
    raw_json_path: &Path,
    options: &CoverageOptions,
) -> Vec<String> {
    let cargo_args: &[String] = options.get_cargo_args();
    let wants_branch: bool = options.get_branch()
        || options.try_get_branch_threshold().is_some()
        || options.try_get_inc_branch_threshold().is_some()
        || has_flag(cargo_args, LLVM_COV_FLAG_BRANCH);
    let mut args: Vec<String> = Vec::new();
    match options.try_get_toolchain() {
        Some(tc) if !tc.is_empty() => {
            args.push(format!("+{tc}"));
        }
        Some(_) => {}
        None if wants_branch => {
            args.push(format!("+{DEFAULT_COVERAGE_TOOLCHAIN}"));
        }
        None => {}
    }
    args.push(CARGO_SUBCMD_LLVM_COV.to_owned());
    if !has_flag(cargo_args, LLVM_COV_FLAG_JSON) {
        args.push(LLVM_COV_FLAG_JSON.to_owned());
    }
    if !has_flag(cargo_args, LLVM_COV_FLAG_OUTPUT_PATH) {
        args.push(LLVM_COV_FLAG_OUTPUT_PATH.to_owned());
        args.push(raw_json_path.to_string_lossy().into_owned());
    }
    if wants_branch && !has_flag(cargo_args, LLVM_COV_FLAG_BRANCH) {
        args.push(LLVM_COV_FLAG_BRANCH.to_owned());
    }
    if !has_flag(cargo_args, CLI_FLAG_MANIFEST_PATH) {
        args.push(CLI_FLAG_MANIFEST_PATH.to_owned());
        args.push(manifest_path.to_string_lossy().into_owned());
    }
    if !has_explicit_target_selector(cargo_args) {
        args.push(CARGO_FLAG_TESTS.to_owned());
    }
    if options.get_all_features() && !has_flag(cargo_args, CARGO_FLAG_ALL_FEATURES) {
        args.push(CARGO_FLAG_ALL_FEATURES.to_owned());
    }
    if options.get_keep_profraw() && !has_flag(cargo_args, LLVM_COV_FLAG_NO_CLEAN) {
        args.push(LLVM_COV_FLAG_NO_CLEAN.to_owned());
    }
    if options.get_packages().is_empty() {
        let has_short_pkg: bool = cargo_args.iter().any(|a: &String| a == CLI_SHORT_PACKAGE);
        let has_pkg_scope: bool = has_flag(cargo_args, CLI_FLAG_WORKSPACE)
            || has_flag(cargo_args, CLI_FLAG_PACKAGE)
            || has_short_pkg;
        if !has_pkg_scope {
            args.push(CLI_FLAG_WORKSPACE.to_owned());
            let excluded_pkgs: Vec<String> =
                resolve_excluded_package_names(repo_root, options.get_excludes());
            for pkg in excluded_pkgs {
                args.push(CLI_FLAG_EXCLUDE.to_owned());
                args.push(pkg);
            }
        }
    } else {
        for pkg in options.get_packages() {
            args.push(CLI_SHORT_PACKAGE.to_owned());
            args.push(pkg.clone());
        }
    }
    args.extend(cargo_args.iter().cloned());
    if !options.get_test_args().is_empty() {
        args.push(CLI_PASSTHROUGH_SEP.to_owned());
        args.extend(options.get_test_args().iter().cloned());
    }
    args
}

/// Applies unoptimized debuginfo profile overrides to ensure accurate instrumentation even when
/// a workspace manifest customizes `[profile.dev]` for speed or stripping.
///
/// # Arguments
///
/// - `&mut Command` - Target Cargo command.
fn apply_profile_overrides(cmd: &mut Command) {
    cmd.env(ENV_CARGO_INCREMENTAL, ENV_VAL_ZERO)
        .env(ENV_DEV_OPT_LEVEL, ENV_VAL_ZERO)
        .env(ENV_DEV_LTO, ENV_VAL_OFF)
        .env(ENV_DEV_DEBUG, ENV_VAL_TWO)
        .env(ENV_DEV_STRIP, ENV_VAL_NONE)
        .env(ENV_DEV_OVERFLOW_CHECKS, ENV_VAL_FALSE)
        .env(ENV_TEST_OPT_LEVEL, ENV_VAL_ZERO)
        .env(ENV_TEST_LTO, ENV_VAL_OFF)
        .env(ENV_TEST_DEBUG, ENV_VAL_TWO)
        .env(ENV_TEST_STRIP, ENV_VAL_NONE)
        .env(ENV_TEST_OVERFLOW_CHECKS, ENV_VAL_FALSE);
}

/// Returns whether any incremental coverage threshold is explicitly enabled.
///
/// # Arguments
///
/// - `&CoverageOptions` - Coverage options.
///
/// # Returns
///
/// - `bool` - `true` if at least one incremental metric gate is set.
fn has_incremental_gate(options: &CoverageOptions) -> bool {
    options.try_get_inc_line_threshold().is_some()
        || options.try_get_inc_branch_threshold().is_some()
        || options.try_get_inc_region_threshold().is_some()
        || options.try_get_inc_function_threshold().is_some()
}

/// Executes `cargo llvm-cov --json` (or loads `--input-json`), parses multi-metric results, and enforces optional gates.
///
/// # Arguments
///
/// - `&CoverageOptions` - Coverage execution, passthrough, and optional gate configuration.
///
/// # Returns
///
/// - `Result<CoverageReport, CoverageError>` - Verified coverage report or execution/gate error.
pub async fn execute_coverage(options: &CoverageOptions) -> Result<CoverageReport, CoverageError> {
    let raw_manifest: PathBuf = PathBuf::from(options.get_manifest_path());
    let manifest_path: PathBuf = fs::canonicalize(&raw_manifest)?;
    let repo_root: PathBuf = manifest_path
        .parent()
        .unwrap_or(Path::new("."))
        .to_path_buf();
    let raw_json: String = if let Some(input_path) = options.try_get_input_json() {
        fs::read_to_string(input_path)?
    } else {
        let (raw_json_path, remove_raw_after): (PathBuf, bool) = match options
            .try_get_raw_json_out()
        {
            Some(custom) => (custom.clone(), false),
            None => {
                match extract_cargo_flag_value(options.get_cargo_args(), LLVM_COV_FLAG_OUTPUT_PATH)
                {
                    Some(passthrough_out) => (PathBuf::from(passthrough_out), false),
                    None => {
                        let seq: usize = COVERAGE_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
                        (
                            temp_dir().join(format!(
                                "crate-cov-{}-{seq}-{COV_RAW_JSON_FILE}",
                                process::id()
                            )),
                            true,
                        )
                    }
                }
            }
        };
        let parent: &Path = raw_json_path.parent().unwrap_or(Path::new(""));
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
        let cov_args: Vec<String> =
            build_cargo_llvm_cov_args(&manifest_path, &repo_root, &raw_json_path, options);
        let mut cov_cmd: Command = Command::new(options.get_cargo_bin());
        cov_cmd.args(&cov_args);
        if let Some(target_dir) = options.try_get_target_dir() {
            cov_cmd
                .env(ENV_CARGO_TARGET_DIR, target_dir)
                .env(ENV_CARGO_LLVM_COV_TARGET_DIR, target_dir);
        }
        if should_apply_dev_profile_overrides(options) {
            apply_profile_overrides(&mut cov_cmd);
        }
        let cov_out: Output = cov_cmd.output().await?;
        if !cov_out.status.success() {
            if remove_raw_after {
                let _: Result<(), io::Error> = fs::remove_file(&raw_json_path);
            }
            let stderr: String = String::from_utf8_lossy(&cov_out.stderr).into_owned();
            let stdout: String = String::from_utf8_lossy(&cov_out.stdout).into_owned();
            let combined: String = if stderr.trim().is_empty() {
                stdout
            } else {
                stderr
            };
            if combined.contains(CARGO_NO_SUCH_COMMAND) && combined.contains(CARGO_SUBCMD_LLVM_COV)
            {
                return Err(CoverageError::MissingCoverageTool(combined));
            }
            return Err(CoverageError::CargoCoverageFailed(combined));
        }
        let loaded: String = fs::read_to_string(&raw_json_path)?;
        if remove_raw_after {
            let _: Result<(), io::Error> = fs::remove_file(&raw_json_path);
        }
        loaded
    };
    let mut diff_cmd: Command = Command::new(options.get_git_bin());
    diff_cmd
        .arg(GIT_FLAG_DIR)
        .arg(&repo_root)
        .arg(GIT_SUBCMD_DIFF)
        .arg(GIT_FLAG_UNIFIED_ZERO)
        .arg(options.get_base_ref())
        .arg(CLI_PASSTHROUGH_SEP)
        .arg(GIT_RS_PATHSPEC);
    let changed_lines: HashMap<PathBuf, HashSet<usize>> = match diff_cmd.output().await {
        Ok(diff_out) if diff_out.status.success() => {
            let diff_text: String = String::from_utf8_lossy(&diff_out.stdout).into_owned();
            parse_unified_diff_lines(&repo_root, &diff_text)
        }
        Ok(diff_out) => {
            if has_incremental_gate(options) {
                let stderr: String = String::from_utf8_lossy(&diff_out.stderr).into_owned();
                return Err(CoverageError::GitDiffFailed(stderr));
            }
            HashMap::new()
        }
        Err(err) => {
            if has_incremental_gate(options) {
                return Err(CoverageError::Io(err));
            }
            HashMap::new()
        }
    };
    evaluate_llvm_cov_export(&repo_root, &raw_json, &changed_lines, options)
}
