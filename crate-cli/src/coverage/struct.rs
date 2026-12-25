use super::*;

/// Configuration controlling `cargo llvm-cov` execution, passthrough arguments, and optional metric gates.
///
/// Every metric threshold defaults to `None` so omitted metrics are reported without gating.
#[derive(Clone, Data, Debug, PartialEq)]
pub struct CoverageOptions {
    /// Path to root or crate `Cargo.toml`.
    pub(crate) manifest_path: String,
    /// Optional minimum full line coverage percentage (`0.0..=100.0`).
    #[get(type(copy))]
    pub(crate) line_threshold: Option<f64>,
    /// Optional minimum full branch coverage percentage (`0.0..=100.0`).
    #[get(type(copy))]
    pub(crate) branch_threshold: Option<f64>,
    /// Optional minimum full region coverage percentage (`0.0..=100.0`).
    #[get(type(copy))]
    pub(crate) region_threshold: Option<f64>,
    /// Optional minimum full function coverage percentage (`0.0..=100.0`).
    #[get(type(copy))]
    pub(crate) function_threshold: Option<f64>,
    /// Optional minimum full instantiation coverage percentage (`0.0..=100.0`).
    #[get(type(copy))]
    pub(crate) instantiation_threshold: Option<f64>,
    /// Optional minimum incremental line coverage percentage (`0.0..=100.0`).
    #[get(type(copy))]
    pub(crate) inc_line_threshold: Option<f64>,
    /// Optional minimum incremental branch coverage percentage (`0.0..=100.0`).
    #[get(type(copy))]
    pub(crate) inc_branch_threshold: Option<f64>,
    /// Optional minimum incremental region coverage percentage (`0.0..=100.0`).
    #[get(type(copy))]
    pub(crate) inc_region_threshold: Option<f64>,
    /// Optional minimum incremental function coverage percentage (`0.0..=100.0`).
    #[get(type(copy))]
    pub(crate) inc_function_threshold: Option<f64>,
    /// Git base reference used to compute incremental changed lines.
    pub(crate) base_ref: String,
    /// Optional rustup toolchain name (`None` auto-selects `nightly` when branch coverage is active).
    pub(crate) toolchain: Option<String>,
    /// Optional explicit directory forwarded to `cargo llvm-cov --target-dir`.
    pub(crate) target_dir: Option<PathBuf>,
    /// Optional `-p` / `--package` filters.
    pub(crate) packages: Vec<String>,
    /// Package names or relative directory prefixes excluded from workspace coverage.
    pub(crate) excludes: Vec<String>,
    /// Whether `--all-features` is passed to `cargo llvm-cov`.
    #[get(type(copy))]
    pub(crate) all_features: bool,
    /// Whether `--no-clean` is passed to `cargo llvm-cov` to retain prior profile artifacts.
    #[get(type(copy))]
    pub(crate) keep_profraw: bool,
    /// Whether `--branch` is explicitly requested even without branch threshold flags.
    #[get(type(copy))]
    pub(crate) branch: bool,
    /// Optional limit on uncovered files printed in summary output (`None` prints on gate failure only).
    #[get(type(copy))]
    pub(crate) show_missed: Option<usize>,
    /// Optional path where the structured JSON coverage report will be written.
    pub(crate) json_out: Option<PathBuf>,
    /// Optional path where raw `cargo llvm-cov --json` output will be saved.
    pub(crate) raw_json_out: Option<PathBuf>,
    /// Optional existing raw `cargo llvm-cov --json` file to evaluate without running Cargo.
    pub(crate) input_json: Option<PathBuf>,
    /// Extra flags forwarded directly to `cargo llvm-cov` before `--`.
    pub(crate) cargo_args: Vec<String>,
    /// Passthrough arguments forwarded after `--` to the test binaries.
    pub(crate) test_args: Vec<String>,
    /// Cargo executable path or name (`"cargo"` by default).
    pub(crate) cargo_bin: String,
    /// Git executable path or name (`"git"` by default).
    pub(crate) git_bin: String,
}

/// Per-file line, branch, region, and function coverage metrics with missed coordinates.
#[derive(Clone, Debug, Eq, Getter, PartialEq, Serialize)]
pub struct FileCoverageStat {
    /// Workspace-relative source file path.
    pub(crate) path: String,
    /// Covered executable line count.
    #[get(type(copy))]
    pub(crate) lines_covered: usize,
    /// Total executable line count.
    #[get(type(copy))]
    pub(crate) lines_total: usize,
    /// Covered branch outcome count.
    #[get(type(copy))]
    pub(crate) branches_covered: usize,
    /// Total branch outcome count.
    #[get(type(copy))]
    pub(crate) branches_total: usize,
    /// Covered code region count.
    #[get(type(copy))]
    pub(crate) regions_covered: usize,
    /// Total code region count.
    #[get(type(copy))]
    pub(crate) regions_total: usize,
    /// Covered function count.
    #[get(type(copy))]
    pub(crate) functions_covered: usize,
    /// Total function count.
    #[get(type(copy))]
    pub(crate) functions_total: usize,
    /// Sorted 1-based line numbers with zero executions.
    pub(crate) missed_lines: Vec<usize>,
    /// Missed branch tuples `[line, col, true_count, false_count]`.
    pub(crate) missed_branches: Vec<[usize; 4]>,
}

/// Coverage counter summary storing covered count, total count, and computed percentage.
#[derive(Clone, Copy, Debug, Getter, New, PartialEq, Serialize)]
pub struct MetricCoverage {
    /// Covered item count.
    #[get(type(copy))]
    pub(crate) covered: usize,
    /// Total instrumented item count.
    #[get(type(copy))]
    pub(crate) total: usize,
    /// Coverage percentage in `0.0..=100.0`.
    #[get(type(copy))]
    pub(crate) percent: f64,
}

/// Aggregated full and incremental multi-metric coverage report.
#[derive(Clone, Debug, Getter, PartialEq, Serialize)]
pub struct CoverageReport {
    /// Full workspace line coverage metric.
    #[get(type(copy))]
    pub(crate) full_lines: MetricCoverage,
    /// Full workspace branch coverage metric.
    #[get(type(copy))]
    pub(crate) full_branches: MetricCoverage,
    /// Full workspace code region coverage metric.
    #[get(type(copy))]
    pub(crate) full_regions: MetricCoverage,
    /// Full workspace deduplicated function coverage metric.
    #[get(type(copy))]
    pub(crate) full_functions: MetricCoverage,
    /// Full workspace raw instantiation coverage metric.
    #[get(type(copy))]
    pub(crate) full_instantiations: MetricCoverage,
    /// Incremental changed-line coverage metric.
    #[get(type(copy))]
    pub(crate) inc_lines: MetricCoverage,
    /// Incremental changed-branch coverage metric.
    #[get(type(copy))]
    pub(crate) inc_branches: MetricCoverage,
    /// Incremental changed-region coverage metric.
    #[get(type(copy))]
    pub(crate) inc_regions: MetricCoverage,
    /// Incremental changed-function coverage metric.
    #[get(type(copy))]
    pub(crate) inc_functions: MetricCoverage,
    /// List of failed metric threshold descriptions (empty when all requested gates passed).
    pub(crate) failed_gates: Vec<String>,
    /// Whether all explicitly configured coverage thresholds were satisfied.
    #[get(type(copy))]
    pub(crate) passed: bool,
    /// Per-file breakdown sorted by path.
    pub(crate) files: Vec<FileCoverageStat>,
}

/// Top-level `cargo llvm-cov --json` document borrowing raw filename slices directly from input JSON.
#[derive(Deserialize)]
pub(crate) struct LlvmExportRoot<'a> {
    /// Exported coverage data sets.
    #[serde(borrow, default)]
    pub(crate) data: Vec<LlvmExportData<'a>>,
}

/// Single coverage data entry in `cargo llvm-cov --json` output.
#[derive(Deserialize)]
pub(crate) struct LlvmExportData<'a> {
    /// Per-file coverage entries.
    #[serde(borrow, default)]
    pub(crate) files: Vec<LlvmFileEntry<'a>>,
    /// Per-function instantiation coverage entries.
    #[serde(borrow, default)]
    pub(crate) functions: Vec<LlvmFunctionEntry<'a>>,
}

/// Boolean or integer flag parsed directly from LLVM JSON coverage tuples.
#[derive(Clone, Copy, Default)]
pub(crate) struct LlvmFlag(pub(crate) bool);

/// Serde visitor decoding [`LlvmFlag`] without intermediate JSON DOM allocation.
pub(crate) struct LlvmFlagVisitor;

/// Compact zero-DOM segment row decoded from `llvm-cov --json` `files[].segments`.
#[derive(Clone, Copy, Default)]
pub(crate) struct LlvmSegmentRow {
    /// 1-based line number of the segment start.
    pub(crate) line: usize,
    /// 1-based column number of the segment start.
    pub(crate) col: usize,
    /// Execution count for this segment.
    pub(crate) count: usize,
    /// Whether this segment carries a valid execution count.
    pub(crate) has_count: bool,
    /// Whether this segment opens a new region entry.
    pub(crate) is_entry: bool,
    /// Whether this segment represents a gap region.
    pub(crate) is_gap: bool,
    /// Number of parsed elements in the source tuple (`0` for non-sequence entries).
    pub(crate) tuple_len: u8,
}

/// Serde visitor decoding [`LlvmSegmentRow`] without intermediate JSON DOM allocation.
pub(crate) struct LlvmSegmentRowVisitor;

/// Compact zero-DOM branch row decoded from `llvm-cov --json` `files[].branches`.
#[derive(Clone, Copy, Default)]
pub(crate) struct LlvmBranchRow {
    /// Branch start line.
    pub(crate) l_start: usize,
    /// Branch start column.
    pub(crate) c_start: usize,
    /// Branch end line.
    pub(crate) l_end: usize,
    /// Branch end column.
    pub(crate) c_end: usize,
    /// True-branch execution count.
    pub(crate) true_cnt: usize,
    /// False-branch execution count.
    pub(crate) false_cnt: usize,
    /// Whether the tuple contained at least 6 valid entries.
    pub(crate) valid: bool,
}

/// Serde visitor decoding [`LlvmBranchRow`] without intermediate JSON DOM allocation.
pub(crate) struct LlvmBranchRowVisitor;

/// Compact zero-DOM region row decoded from `llvm-cov --json` `functions[].regions`.
#[derive(Clone, Copy, Default)]
pub(crate) struct LlvmRegionRow {
    /// Region start line.
    pub(crate) l_start: usize,
    /// Region start column.
    pub(crate) c_start: usize,
    /// Region end line.
    pub(crate) l_end: usize,
    /// Region end column.
    pub(crate) c_end: usize,
    /// Region execution count.
    pub(crate) count: usize,
    /// File table index into `LlvmFunctionEntry.filenames`.
    pub(crate) file_id: usize,
    /// LLVM region kind discriminator (`0` = code region).
    pub(crate) kind: u64,
    /// Whether the tuple contained at least 8 valid entries.
    pub(crate) valid: bool,
}

/// Serde visitor decoding [`LlvmRegionRow`] without intermediate JSON DOM allocation.
pub(crate) struct LlvmRegionRowVisitor;

/// Per-file coverage record in `cargo llvm-cov --json`.
#[derive(Deserialize)]
pub(crate) struct LlvmFileEntry<'a> {
    /// Source file path recorded in debug/coverage mapping.
    #[serde(borrow, default)]
    pub(crate) filename: Cow<'a, str>,
    /// Compact coverage segments `[line, col, count, has_count, is_entry, is_gap]`.
    #[serde(default)]
    pub(crate) segments: Vec<LlvmSegmentRow>,
    /// Compact branch regions `[l_start, c_start, l_end, c_end, true_cnt, false_cnt, ...]`.
    #[serde(default)]
    pub(crate) branches: Vec<LlvmBranchRow>,
}

/// Per-function instantiation record in `cargo llvm-cov --json`.
#[derive(Deserialize)]
pub(crate) struct LlvmFunctionEntry<'a> {
    /// Execution count of the function entry block.
    #[serde(default)]
    pub(crate) count: usize,
    /// Filenames referenced by region `file_id` indices (`filenames[0]` is primary file).
    #[serde(borrow, default)]
    pub(crate) filenames: Vec<Cow<'a, str>>,
    /// Compact function regions `[l_start, c_start, l_end, c_end, count, file_id, expanded_file_id, kind]`.
    #[serde(default)]
    pub(crate) regions: Vec<LlvmRegionRow>,
}

/// Merged per-file coverage accumulators across all LLVM export entries and instantiations.
pub(crate) struct MergedFileAccum {
    /// Workspace-relative POSIX source path.
    pub(crate) rel_name: String,
    /// Canonical filesystem path of the tracked source file.
    pub(crate) resolved_file: PathBuf,
    /// Dense 1-based line execution counts (`LINE_COUNT_UNSET` for non-executable lines).
    pub(crate) lines: Vec<u64>,
    /// Accumulated `(true_count, false_count)` totals keyed by branch coordinate span.
    pub(crate) branches: HashMap<CoverageSpanKey, (usize, usize)>,
    /// Maximum execution count keyed by code region coordinate span.
    pub(crate) regions: HashMap<CoverageSpanKey, usize>,
    /// Maximum entry execution count keyed by deduplicated function span.
    pub(crate) functions: HashMap<CoverageSpanKey, usize>,
}

/// Partial coverage totals and per-file statistics produced by summarizing a slice of [`MergedFileAccum`].
#[derive(Default)]
pub(crate) struct FileSummaryBatch {
    /// Covered executable lines across summarized files.
    pub(crate) lines_covered: usize,
    /// Total executable lines across summarized files.
    pub(crate) lines_total: usize,
    /// Covered branch outcomes across summarized files.
    pub(crate) branches_covered: usize,
    /// Total branch outcomes across summarized files.
    pub(crate) branches_total: usize,
    /// Covered code regions across summarized files.
    pub(crate) regions_covered: usize,
    /// Total code regions across summarized files.
    pub(crate) regions_total: usize,
    /// Covered deduplicated functions across summarized files.
    pub(crate) functions_covered: usize,
    /// Total deduplicated functions across summarized files.
    pub(crate) functions_total: usize,
    /// Covered incremental changed lines across summarized files.
    pub(crate) inc_lines_covered: usize,
    /// Total incremental changed lines across summarized files.
    pub(crate) inc_lines_total: usize,
    /// Covered incremental changed branch outcomes across summarized files.
    pub(crate) inc_branches_covered: usize,
    /// Total incremental changed branch outcomes across summarized files.
    pub(crate) inc_branches_total: usize,
    /// Covered incremental changed code regions across summarized files.
    pub(crate) inc_regions_covered: usize,
    /// Total incremental changed code regions across summarized files.
    pub(crate) inc_regions_total: usize,
    /// Covered incremental changed functions across summarized files.
    pub(crate) inc_functions_covered: usize,
    /// Total incremental changed functions across summarized files.
    pub(crate) inc_functions_total: usize,
    /// Per-file statistics collected for this batch.
    pub(crate) files: Vec<FileCoverageStat>,
}

/// Namespace for LLVM coverage execution and threshold evaluation.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CoverageRunner;
