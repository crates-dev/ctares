use super::*;

/// Zero-DOM serde visitor decoding boolean or numeric LLVM segment flags.
impl<'de> Visitor<'de> for LlvmFlagVisitor {
    type Value = LlvmFlag;

    /// Formats the expected value description for deserialization errors.
    ///
    /// # Arguments
    ///
    /// - `&mut Formatter<'_>` - Destination formatter.
    ///
    /// # Returns
    ///
    /// - `Result<(), Error>` - Formatting outcome.
    fn expecting(&self, formatter: &mut Formatter<'_>) -> Result<(), Error> {
        formatter.write_str(LLVM_FLAG_EXPECTING_MSG)
    }

    /// Decodes a JSON boolean flag directly.
    ///
    /// # Arguments
    ///
    /// - `bool` - Boolean JSON token.
    ///
    /// # Returns
    ///
    /// - `Result<Self::Value, E>` - Wrapped flag value.
    fn visit_bool<E>(self, value: bool) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(LlvmFlag(value))
    }

    /// Decodes an unsigned integer flag (`0` = false, non-zero = true).
    ///
    /// # Arguments
    ///
    /// - `u64` - Unsigned integer JSON token.
    ///
    /// # Returns
    ///
    /// - `Result<Self::Value, E>` - Wrapped flag value.
    fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(LlvmFlag(value != 0))
    }
}

/// Deserializes [`LlvmFlag`] directly from a JSON boolean or integer without heap allocation.
impl<'de> Deserialize<'de> for LlvmFlag {
    /// Delegates flag decoding to [`LlvmFlagVisitor`].
    ///
    /// # Arguments
    ///
    /// - `D` - Serde deserializer.
    ///
    /// # Returns
    ///
    /// - `Result<Self, D::Error>` - Decoded flag.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(LlvmFlagVisitor)
    }
}

/// Zero-DOM serde visitor decoding [`LlvmSegmentRow`] tuples.
impl<'de> Visitor<'de> for LlvmSegmentRowVisitor {
    type Value = LlvmSegmentRow;

    /// Formats the expected value description for deserialization errors.
    ///
    /// # Arguments
    ///
    /// - `&mut Formatter<'_>` - Destination formatter.
    ///
    /// # Returns
    ///
    /// - `Result<(), Error>` - Formatting outcome.
    fn expecting(&self, formatter: &mut Formatter<'_>) -> Result<(), Error> {
        formatter.write_str(LLVM_ROW_EXPECTING_MSG)
    }

    /// Ignores non-sequence string placeholders inside malformed segment arrays.
    ///
    /// # Arguments
    ///
    /// - `&str` - Ignored string value.
    ///
    /// # Returns
    ///
    /// - `Result<Self::Value, E>` - Empty marker row (`tuple_len == 0`).
    fn visit_str<E>(self, _value: &str) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(LlvmSegmentRow::default())
    }

    /// Streams segment tuple fields directly into a compact [`LlvmSegmentRow`].
    ///
    /// # Arguments
    ///
    /// - `A` - JSON array element accessor.
    ///
    /// # Returns
    ///
    /// - `Result<Self::Value, A::Error>` - Decoded segment row.
    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut row: LlvmSegmentRow = LlvmSegmentRow::default();
        let Some(line) = seq.next_element::<usize>()? else {
            return Ok(row);
        };
        row.line = line;
        row.tuple_len = 1;
        let Some(col) = seq.next_element::<usize>()? else {
            return Ok(row);
        };
        row.col = col;
        row.tuple_len = 2;
        let Some(count) = seq.next_element::<usize>()? else {
            return Ok(row);
        };
        row.count = count;
        row.tuple_len = 3;
        let Some(has_count) = seq.next_element::<LlvmFlag>()? else {
            return Ok(row);
        };
        row.has_count = has_count.0;
        row.tuple_len = 4;
        let Some(is_entry) = seq.next_element::<LlvmFlag>()? else {
            return Ok(row);
        };
        row.is_entry = is_entry.0;
        row.tuple_len = 5;
        if let Some(is_gap) = seq.next_element::<LlvmFlag>()? {
            row.is_gap = is_gap.0;
            row.tuple_len = 6;
            while seq.next_element::<IgnoredAny>()?.is_some() {}
        }
        Ok(row)
    }
}

/// Deserializes [`LlvmSegmentRow`] directly from JSON without `serde_json::Value` allocation.
impl<'de> Deserialize<'de> for LlvmSegmentRow {
    /// Delegates segment row decoding to [`LlvmSegmentRowVisitor`].
    ///
    /// # Arguments
    ///
    /// - `D` - Serde deserializer.
    ///
    /// # Returns
    ///
    /// - `Result<Self, D::Error>` - Decoded segment row.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(LlvmSegmentRowVisitor)
    }
}

/// Zero-DOM serde visitor decoding [`LlvmBranchRow`] tuples.
impl<'de> Visitor<'de> for LlvmBranchRowVisitor {
    type Value = LlvmBranchRow;

    /// Formats the expected value description for deserialization errors.
    ///
    /// # Arguments
    ///
    /// - `&mut Formatter<'_>` - Destination formatter.
    ///
    /// # Returns
    ///
    /// - `Result<(), Error>` - Formatting outcome.
    fn expecting(&self, formatter: &mut Formatter<'_>) -> Result<(), Error> {
        formatter.write_str(LLVM_ROW_EXPECTING_MSG)
    }

    /// Ignores non-sequence string placeholders inside malformed branch arrays.
    ///
    /// # Arguments
    ///
    /// - `&str` - Ignored string value.
    ///
    /// # Returns
    ///
    /// - `Result<Self::Value, E>` - Invalid marker row (`valid == false`).
    fn visit_str<E>(self, _value: &str) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(LlvmBranchRow::default())
    }

    /// Streams branch tuple fields directly into a compact [`LlvmBranchRow`].
    ///
    /// # Arguments
    ///
    /// - `A` - JSON array element accessor.
    ///
    /// # Returns
    ///
    /// - `Result<Self::Value, A::Error>` - Decoded branch row.
    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut vals: [usize; 6] = [0usize; 6];
        let mut count: usize = 0;
        while count < 6 {
            let Some(val) = seq.next_element::<usize>()? else {
                return Ok(LlvmBranchRow::default());
            };
            vals[count] = val;
            count += 1;
        }
        while seq.next_element::<IgnoredAny>()?.is_some() {}
        Ok(LlvmBranchRow {
            l_start: vals[0],
            c_start: vals[1],
            l_end: vals[2],
            c_end: vals[3],
            true_cnt: vals[4],
            false_cnt: vals[5],
            valid: true,
        })
    }
}

/// Deserializes [`LlvmBranchRow`] directly from JSON without `serde_json::Value` allocation.
impl<'de> Deserialize<'de> for LlvmBranchRow {
    /// Delegates branch row decoding to [`LlvmBranchRowVisitor`].
    ///
    /// # Arguments
    ///
    /// - `D` - Serde deserializer.
    ///
    /// # Returns
    ///
    /// - `Result<Self, D::Error>` - Decoded branch row.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(LlvmBranchRowVisitor)
    }
}

/// Zero-DOM serde visitor decoding [`LlvmRegionRow`] tuples.
impl<'de> Visitor<'de> for LlvmRegionRowVisitor {
    type Value = LlvmRegionRow;

    /// Formats the expected value description for deserialization errors.
    ///
    /// # Arguments
    ///
    /// - `&mut Formatter<'_>` - Destination formatter.
    ///
    /// # Returns
    ///
    /// - `Result<(), Error>` - Formatting outcome.
    fn expecting(&self, formatter: &mut Formatter<'_>) -> Result<(), Error> {
        formatter.write_str(LLVM_ROW_EXPECTING_MSG)
    }

    /// Ignores non-sequence string placeholders inside malformed region arrays.
    ///
    /// # Arguments
    ///
    /// - `&str` - Ignored string value.
    ///
    /// # Returns
    ///
    /// - `Result<Self::Value, E>` - Invalid marker row (`valid == false`).
    fn visit_str<E>(self, _value: &str) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(LlvmRegionRow::default())
    }

    /// Streams region tuple fields directly into a compact [`LlvmRegionRow`].
    ///
    /// # Arguments
    ///
    /// - `A` - JSON array element accessor.
    ///
    /// # Returns
    ///
    /// - `Result<Self::Value, A::Error>` - Decoded region row.
    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut vals: [u64; 8] = [0u64; 8];
        let mut count: usize = 0;
        while count < 8 {
            let Some(val) = seq.next_element::<u64>()? else {
                return Ok(LlvmRegionRow::default());
            };
            vals[count] = val;
            count += 1;
        }
        while seq.next_element::<IgnoredAny>()?.is_some() {}
        Ok(LlvmRegionRow {
            l_start: vals[0] as usize,
            c_start: vals[1] as usize,
            l_end: vals[2] as usize,
            c_end: vals[3] as usize,
            count: vals[4] as usize,
            file_id: vals[5] as usize,
            kind: vals[7],
            valid: true,
        })
    }
}

/// Deserializes [`LlvmRegionRow`] directly from JSON without `serde_json::Value` allocation.
impl<'de> Deserialize<'de> for LlvmRegionRow {
    /// Delegates region row decoding to [`LlvmRegionRowVisitor`].
    ///
    /// # Arguments
    ///
    /// - `D` - Serde deserializer.
    ///
    /// # Returns
    ///
    /// - `Result<Self, D::Error>` - Decoded region row.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(LlvmRegionRowVisitor)
    }
}

/// Default ungated coverage options leaving every threshold unset until explicitly configured.
impl Default for CoverageOptions {
    /// Constructs default coverage options with every threshold set to `None` (no gating).
    ///
    /// # Returns
    ///
    /// - `Self` - Default ungated coverage configuration.
    fn default() -> Self {
        Self {
            manifest_path: CARGO_TOML.to_owned(),
            line_threshold: None,
            branch_threshold: None,
            region_threshold: None,
            function_threshold: None,
            instantiation_threshold: None,
            inc_line_threshold: None,
            inc_branch_threshold: None,
            inc_region_threshold: None,
            inc_function_threshold: None,
            base_ref: DEFAULT_COVERAGE_BASE_REF.to_owned(),
            toolchain: None,
            target_dir: None,
            packages: Vec::new(),
            excludes: Vec::new(),
            all_features: true,
            keep_profraw: false,
            branch: false,
            show_missed: None,
            json_out: None,
            raw_json_out: None,
            input_json: None,
            cargo_args: Vec::new(),
            test_args: Vec::new(),
            cargo_bin: CARGO.to_owned(),
            git_bin: COV_GIT_BIN.to_owned(),
        }
    }
}

/// Human-readable formatting for [`CoverageError`].
impl Display for CoverageError {
    /// Formats the coverage error message.
    ///
    /// # Arguments
    ///
    /// - `&mut Formatter<'_>` - Output formatter.
    ///
    /// # Returns
    ///
    /// - `Result<(), Error>` - Formatting outcome.
    fn fmt(&self, f: &mut Formatter<'_>) -> Result<(), Error> {
        match self {
            Self::Io(err) => write!(f, "coverage I/O error: {err}"),
            Self::MissingCoverageTool(msg) => {
                write!(
                    f,
                    "missing cargo-llvm-cov (install with `cargo install cargo-llvm-cov`): {msg}"
                )
            }
            Self::CargoCoverageFailed(msg) => {
                write!(f, "cargo llvm-cov failed during coverage: {msg}")
            }
            Self::GitDiffFailed(msg) => {
                write!(
                    f,
                    "git diff failed while computing incremental coverage: {msg}"
                )
            }
            Self::ReportParseFailed(msg) => write!(f, "failed to parse coverage report: {msg}"),
            Self::ThresholdNotMet(rep) => write!(
                f,
                "coverage gate failed: {}",
                rep.get_failed_gates().join("; "),
            ),
        }
    }
}

/// Standard [`error::Error`] implementation for [`CoverageError`].
impl error::Error for CoverageError {}

/// Converts `io::Error` into [`CoverageError`].
impl From<io::Error> for CoverageError {
    /// Wraps an `io::Error` into `CoverageError::Io`.
    ///
    /// # Arguments
    ///
    /// - `io::Error` - Source I/O error.
    ///
    /// # Returns
    ///
    /// - `Self` - Wrapped coverage error.
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

/// Static methods for [`CoverageRunner`].
impl CoverageRunner {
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
            Some(threshold) => CoverageRunner::check_metric_threshold(covered, total, threshold),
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
                let (start_str, count_opt): (&str, Option<&str>) = match range_token.split_once(',')
                {
                    Some((s, c)) => (s, Some(c)),
                    None => (range_token, None),
                };
                if let Ok(start_line) = start_str.parse::<usize>() {
                    let count: usize = match count_opt {
                        Some(c_str) => c_str.parse::<usize>().unwrap_or(0),
                        None => 1,
                    };
                    if count > 0 {
                        let set: &mut HashSet<usize> =
                            changed.entry(file_path.clone()).or_default();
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
        let parsed: LlvmExportRoot<'_> = serde_json::from_str(raw_json).map_err(map_serde_err)?;
        let mut raw_path_cache: HashMap<&str, Option<usize>> = HashMap::new();
        let mut rel_to_slot: HashMap<String, usize> = HashMap::new();
        let mut merged_files: Vec<MergedFileAccum> = Vec::new();
        let mut inst_covered: usize = 0;
        let mut inst_total: usize = 0;
        let excludes: &[String] = options.get_excludes();
        for data_entry in &parsed.data {
            for f_entry in &data_entry.files {
                let Some(slot_idx) = resolve_file_slot(
                    f_entry.filename.as_ref(),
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
                for br in &f_entry.branches {
                    if br.valid {
                        let key: CoverageSpanKey = (br.l_start, br.c_start, br.l_end, br.c_end);
                        let slot: &mut (usize, usize) = entry.branches.entry(key).or_insert((0, 0));
                        slot.0 = slot.0.saturating_add(br.true_cnt);
                        slot.1 = slot.1.saturating_add(br.false_cnt);
                    }
                }
            }
            for func_entry in &data_entry.functions {
                let Some(primary_name) = func_entry.filenames.first() else {
                    continue;
                };
                let Some(primary_slot) = resolve_file_slot(
                    primary_name.as_ref(),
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
                for reg in &func_entry.regions {
                    if !reg.valid || reg.kind != 0 {
                        continue;
                    }
                    let Some(reg_fname) = func_entry.filenames.get(reg.file_id) else {
                        continue;
                    };
                    let Some(reg_slot) = resolve_file_slot(
                        reg_fname.as_ref(),
                        repo_root,
                        excludes,
                        &mut raw_path_cache,
                        &mut rel_to_slot,
                        &mut merged_files,
                    ) else {
                        continue;
                    };
                    let coords: CoverageSpanKey = (reg.l_start, reg.c_start, reg.l_end, reg.c_end);
                    if reg.file_id == 0 && fn_span.is_none() {
                        fn_span = Some(coords);
                    }
                    let r_slot: &mut usize =
                        merged_files[reg_slot].regions.entry(coords).or_insert(0);
                    if reg.count > *r_slot {
                        *r_slot = reg.count;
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
            lines: line_counts,
            branches: folded_branches,
            regions: folded_regions,
            functions: folded_functions,
        } in merged_files
        {
            let mut f_lc: usize = 0;
            let mut f_lcov: usize = 0;
            let mut missed_lines: Vec<usize> = Vec::new();
            for (ln, &cnt) in line_counts.iter().enumerate() {
                if cnt != LINE_COUNT_UNSET {
                    f_lc += 1;
                    if cnt > 0 {
                        f_lcov += 1;
                    } else {
                        missed_lines.push(ln);
                    }
                }
            }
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
            let mut missed_branches: Vec<[usize; 4]> = folded_branches
                .iter()
                .filter_map(
                    |(&(ls, cs, _, _), &(tc, fc)): (
                        &(usize, usize, usize, usize),
                        &(usize, usize),
                    )| {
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
                for &ln in &sorted_diff {
                    if let Some(&cnt) = line_counts.get(ln)
                        && cnt != LINE_COUNT_UNSET
                    {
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
            let serialized: String =
                serde_json::to_string_pretty(&report).map_err(map_serde_err)?;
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

    /// Executes `cargo llvm-cov --json` (or loads `--input-json`), parses multi-metric results, and enforces optional gates.
    ///
    /// # Arguments
    ///
    /// - `&CoverageOptions` - Coverage execution, passthrough, and optional gate configuration.
    ///
    /// # Returns
    ///
    /// - `Result<CoverageReport, CoverageError>` - Verified coverage report or execution/gate error.
    pub async fn execute_coverage(
        options: &CoverageOptions,
    ) -> Result<CoverageReport, CoverageError> {
        let raw_manifest: PathBuf = PathBuf::from(options.get_manifest_path());
        let manifest_path: PathBuf = fs::canonicalize(&raw_manifest)?;
        let repo_root: PathBuf = manifest_path
            .parent()
            .unwrap_or(Path::new("."))
            .to_path_buf();
        let raw_json: String = if let Some(input_path) = options.try_get_input_json() {
            fs::read_to_string(input_path)?
        } else {
            let (raw_json_path, remove_raw_after): (PathBuf, bool) =
                match options.try_get_raw_json_out() {
                    Some(custom) => (custom.clone(), false),
                    None => {
                        match extract_cargo_flag_value(
                            options.get_cargo_args(),
                            LLVM_COV_FLAG_OUTPUT_PATH,
                        ) {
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
            let cov_args: Vec<String> = CoverageRunner::build_cargo_llvm_cov_args(
                &manifest_path,
                &repo_root,
                &raw_json_path,
                options,
            );
            let mut cov_cmd: Command = Command::new(options.get_cargo_bin());
            cov_cmd.args(&cov_args);
            if let Some(target_dir) = options.try_get_target_dir() {
                cov_cmd
                    .env(ENV_CARGO_TARGET_DIR, target_dir)
                    .env(ENV_CARGO_LLVM_COV_TARGET_DIR, target_dir);
            }
            if CoverageRunner::should_apply_dev_profile_overrides(options) {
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
                if combined.contains(CARGO_NO_SUCH_COMMAND)
                    && combined.contains(CARGO_SUBCMD_LLVM_COV)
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
                CoverageRunner::parse_unified_diff_lines(&repo_root, &diff_text)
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
        CoverageRunner::evaluate_llvm_cov_export(&repo_root, &raw_json, &changed_lines, options)
    }
}
