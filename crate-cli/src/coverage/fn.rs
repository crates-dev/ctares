use super::*;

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
pub(crate) fn classify_tracked_source(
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

/// Records the maximum execution `count` observed for 1-based `line` into dense `line_counts`.
///
/// # Arguments
///
/// - `&mut Vec<u64>` - Dense 1-based line execution table (`LINE_COUNT_UNSET` for non-executable lines).
/// - `usize` - 1-based source line number.
/// - `usize` - Observed execution count.
#[inline(always)]
fn record_line_count(line_counts: &mut Vec<u64>, line: usize, count: usize) {
    if line >= line_counts.len() {
        line_counts.resize(line + 1, LINE_COUNT_UNSET);
    }
    let cnt: u64 = count as u64;
    let slot: &mut u64 = &mut line_counts[line];
    if *slot == LINE_COUNT_UNSET || cnt > *slot {
        *slot = cnt;
    }
}

/// Accumulates per-line execution counts from typed `llvm-cov` segment rows into dense `line_counts`.
///
/// # Arguments
///
/// - `&[LlvmSegmentRow]` - Decoded segment rows from an `llvm-cov` JSON file entry.
/// - `&mut Vec<u64>` - Destination dense table from 1-based line number to max execution count.
pub(crate) fn accumulate_segment_line_counts(
    segments: &[LlvmSegmentRow],
    line_counts: &mut Vec<u64>,
) {
    let len: usize = segments.len();
    let mut idx: usize = 0;
    while idx < len {
        let seg: LlvmSegmentRow = segments[idx];
        if seg.tuple_len >= 5 && seg.has_count && !seg.is_gap {
            if seg.is_entry {
                record_line_count(line_counts, seg.line, seg.count);
            }
            if idx + 1 < len {
                let next: LlvmSegmentRow = segments[idx + 1];
                if next.tuple_len >= 2 {
                    let end_line: usize = if next.col > 1 {
                        next.line
                    } else {
                        next.line.saturating_sub(1)
                    };
                    if end_line >= seg.line {
                        for ln in seg.line..=end_line {
                            record_line_count(line_counts, ln, seg.count);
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
pub(crate) fn format_threshold_label(threshold: Option<f64>) -> String {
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
pub(crate) fn map_serde_err(err: serde_json::Error) -> CoverageError {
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
pub(crate) fn resolve_file_slot<'a>(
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
                    lines: Vec::new(),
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
pub(crate) fn range_intersects_sorted(sorted_lines: &[usize], start: usize, end: usize) -> bool {
    let idx: usize = sorted_lines.partition_point(|&ln: &usize| ln < start);
    idx < sorted_lines.len() && sorted_lines[idx] <= end
}

/// Accumulates segment line counts and branch counters across a disjoint slice of file accumulators.
///
/// # Arguments
///
/// - `&mut [MergedFileAccum]` - Disjoint slice of per-file coverage accumulators.
/// - `&[Vec<&LlvmFileEntry<'_>>]` - Grouped LLVM file entries aligned 1:1 with `accums`.
pub(crate) fn accumulate_file_entries_slice(
    accums: &mut [MergedFileAccum],
    grouped_entries: &[Vec<&LlvmFileEntry<'_>>],
) {
    for (entry, file_rows) in accums.iter_mut().zip(grouped_entries.iter()) {
        for f_entry in file_rows {
            accumulate_segment_line_counts(&f_entry.segments, &mut entry.lines);
            for br in &f_entry.branches {
                if br.valid {
                    let key: CoverageSpanKey = (br.l_start, br.c_start, br.l_end, br.c_end);
                    let slot: &mut (usize, usize) = entry.branches.entry(key).or_insert((0, 0));
                    slot.0 = slot.0.saturating_add(br.true_cnt);
                    slot.1 = slot.1.saturating_add(br.false_cnt);
                }
            }
        }
    }
}

/// Computes the worker count for parallel coverage processing given `total_files`.
///
/// # Arguments
///
/// - `usize` - Number of tracked source files to process.
///
/// # Returns
///
/// - `usize` - Number of worker threads (`>= 1`).
#[inline(always)]
pub(crate) fn coverage_worker_count(total_files: usize) -> usize {
    if total_files < COV_PARALLEL_FILE_THRESHOLD {
        return 1;
    }
    let scaled: usize = (total_files / COV_FILES_PER_WORKER).max(1);
    available_parallelism()
        .map(|n: NonZeroUsize| n.get())
        .unwrap_or(1)
        .min(scaled)
        .min(total_files)
}

/// Summarizes a slice of merged per-file coverage accumulators into totals and per-file stats.
///
/// # Arguments
///
/// - `&[MergedFileAccum]` - Slice of per-file coverage accumulators.
/// - `&HashMap<PathBuf, HashSet<usize>>` - Changed 1-based lines per canonical file path.
///
/// # Returns
///
/// - `FileSummaryBatch` - Partial totals and per-file statistics for the slice.
pub(crate) fn summarize_merged_slice(
    slice: &[MergedFileAccum],
    changed_lines: &HashMap<PathBuf, HashSet<usize>>,
) -> FileSummaryBatch {
    let mut batch: FileSummaryBatch = FileSummaryBatch {
        files: Vec::with_capacity(slice.len()),
        ..FileSummaryBatch::default()
    };
    for accum in slice {
        let mut f_lc: usize = 0;
        let mut f_lcov: usize = 0;
        let mut missed_lines: Vec<usize> = Vec::new();
        for (ln, &cnt) in accum.lines.iter().enumerate() {
            if cnt != LINE_COUNT_UNSET {
                f_lc += 1;
                if cnt > 0 {
                    f_lcov += 1;
                } else {
                    missed_lines.push(ln);
                }
            }
        }
        let f_bc: usize = accum.branches.len() * 2;
        let f_bcov: usize = accum
            .branches
            .values()
            .map(|&(tc, fc): &(usize, usize)| usize::from(tc > 0) + usize::from(fc > 0))
            .sum();
        let f_rc: usize = accum.regions.len();
        let f_rcov: usize = accum
            .regions
            .values()
            .filter(|&&cnt: &&usize| cnt > 0)
            .count();
        let f_fc: usize = accum.functions.len();
        let f_fcov: usize = accum
            .functions
            .values()
            .filter(|&&cnt: &&usize| cnt > 0)
            .count();
        batch.lines_total += f_lc;
        batch.lines_covered += f_lcov;
        batch.branches_total += f_bc;
        batch.branches_covered += f_bcov;
        batch.regions_total += f_rc;
        batch.regions_covered += f_rcov;
        batch.functions_total += f_fc;
        batch.functions_covered += f_fcov;
        let mut missed_branches: Vec<[usize; 4]> = accum
            .branches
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
        if let Some(diff_set) = changed_lines.get(&accum.resolved_file) {
            let mut sorted_diff: Vec<usize> = diff_set.iter().copied().collect();
            sorted_diff.sort_unstable();
            for &ln in &sorted_diff {
                if let Some(&cnt) = accum.lines.get(ln)
                    && cnt != LINE_COUNT_UNSET
                {
                    batch.inc_lines_total += 1;
                    if cnt > 0 {
                        batch.inc_lines_covered += 1;
                    }
                }
            }
            for (&(ls, _, _, _), &(tc, fc)) in &accum.branches {
                if diff_set.contains(&ls) {
                    batch.inc_branches_total += 2;
                    if tc > 0 {
                        batch.inc_branches_covered += 1;
                    }
                    if fc > 0 {
                        batch.inc_branches_covered += 1;
                    }
                }
            }
            for (&(ls, _, le, _), &cnt) in &accum.regions {
                if range_intersects_sorted(&sorted_diff, ls, le) {
                    batch.inc_regions_total += 1;
                    if cnt > 0 {
                        batch.inc_regions_covered += 1;
                    }
                }
            }
            for (&(ls, _, le, _), &cnt) in &accum.functions {
                if range_intersects_sorted(&sorted_diff, ls, le) {
                    batch.inc_functions_total += 1;
                    if cnt > 0 {
                        batch.inc_functions_covered += 1;
                    }
                }
            }
        }
        batch.files.push(FileCoverageStat {
            path: accum.rel_name.clone(),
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
    batch
}

/// Merges partial [`FileSummaryBatch`] results produced by parallel workers into a single batch.
///
/// # Arguments
///
/// - `Vec<FileSummaryBatch>` - Worker batches to fold.
/// - `usize` - Total number of files across all batches for exact preallocation.
///
/// # Returns
///
/// - `FileSummaryBatch` - Combined totals and concatenated per-file statistics.
pub(crate) fn merge_summary_batches(
    batches: Vec<FileSummaryBatch>,
    total_files: usize,
) -> FileSummaryBatch {
    let mut merged: FileSummaryBatch = FileSummaryBatch {
        files: Vec::with_capacity(total_files),
        ..FileSummaryBatch::default()
    };
    for part in batches {
        merged.lines_covered += part.lines_covered;
        merged.lines_total += part.lines_total;
        merged.branches_covered += part.branches_covered;
        merged.branches_total += part.branches_total;
        merged.regions_covered += part.regions_covered;
        merged.regions_total += part.regions_total;
        merged.functions_covered += part.functions_covered;
        merged.functions_total += part.functions_total;
        merged.inc_lines_covered += part.inc_lines_covered;
        merged.inc_lines_total += part.inc_lines_total;
        merged.inc_branches_covered += part.inc_branches_covered;
        merged.inc_branches_total += part.inc_branches_total;
        merged.inc_regions_covered += part.inc_regions_covered;
        merged.inc_regions_total += part.inc_regions_total;
        merged.inc_functions_covered += part.inc_functions_covered;
        merged.inc_functions_total += part.inc_functions_total;
        merged.files.extend(part.files);
    }
    merged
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
pub(crate) fn evaluate_metric(
    label: &str,
    covered: usize,
    total: usize,
    threshold: Option<f64>,
    failed_gates: &mut Vec<String>,
) -> MetricCoverage {
    let (percent, ok): (f64, bool) =
        CoverageRunner::check_optional_threshold(covered, total, threshold);
    if !ok {
        let req: f64 = threshold.unwrap_or(100.0);
        failed_gates.push(format!(
            "{label}: {covered}/{total} ({percent:.2}% < {req:.2}%)"
        ));
    }
    MetricCoverage::new(covered, total, percent)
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
pub(crate) fn resolve_excluded_package_names(repo_root: &Path, excludes: &[String]) -> Vec<String> {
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
pub(crate) fn has_explicit_target_selector(cargo_args: &[String]) -> bool {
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
pub(crate) fn extract_cargo_flag_value(cargo_args: &[String], flag: &str) -> Option<String> {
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
pub(crate) fn has_flag(cargo_args: &[String], flag: &str) -> bool {
    cargo_args.iter().any(|arg: &String| {
        arg == flag
            || arg
                .strip_prefix(flag)
                .is_some_and(|rest: &str| rest.starts_with('='))
    })
}

/// Applies unoptimized debuginfo profile overrides to ensure accurate instrumentation even when
/// a workspace manifest customizes `[profile.dev]` for speed or stripping.
///
/// # Arguments
///
/// - `&mut Command` - Target Cargo command.
pub(crate) fn apply_profile_overrides(cmd: &mut Command) {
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
pub(crate) fn has_incremental_gate(options: &CoverageOptions) -> bool {
    options.try_get_inc_line_threshold().is_some()
        || options.try_get_inc_branch_threshold().is_some()
        || options.try_get_inc_region_threshold().is_some()
        || options.try_get_inc_function_threshold().is_some()
}
