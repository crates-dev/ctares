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

/// Streaming zero-DOM byte cursor scanning `cargo llvm-cov --json` payloads without intermediate row allocations.
pub(crate) struct JsonCursor<'a> {
    /// Raw UTF-8 JSON byte slice.
    pub(crate) bytes: &'a [u8],
    /// Current byte offset inside `bytes`.
    pub(crate) pos: usize,
}

/// Chunked `BufReader`-backed streaming JSON reader extracting `files[]` and `functions[]` objects with bounded memory.
pub(crate) struct ChunkedJsonReader<R>
where
    R: Read,
{
    /// Underlying `64 KiB` buffered byte stream.
    pub(crate) reader: BufReader<R>,
}

/// Reusable per-worker or streaming accumulator shared across `files[]` and `functions[]` span parsers.
#[derive(Default)]
pub(crate) struct StreamAccum {
    /// Cache mapping raw LLVM filenames to tracked accumulator slot indices (`None` for excluded/external paths).
    pub(crate) raw_path_cache: HashMap<String, Option<usize>>,
    /// Map from normalized workspace-relative POSIX path to slot index in `merged_files`.
    pub(crate) rel_to_slot: HashMap<String, usize>,
    /// Dense per-file coverage accumulators.
    pub(crate) merged_files: Vec<MergedFileAccum>,
    /// Covered function instantiation count.
    pub(crate) inst_covered: usize,
    /// Total function instantiation count.
    pub(crate) inst_total: usize,
}

/// Compact stack-allocated segment row used for 1-element lookahead line-coverage streaming.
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

/// Thread-local coverage accumulation batch produced by a parallel JSON parsing worker.
#[derive(Default)]
pub(crate) struct WorkerAccumResult {
    /// Per-file coverage accumulators collected by this worker.
    pub(crate) merged_files: Vec<MergedFileAccum>,
    /// Covered function instantiation count observed by this worker.
    pub(crate) inst_covered: usize,
    /// Total function instantiation count observed by this worker.
    pub(crate) inst_total: usize,
}

/// Fast non-cryptographic `Hasher` specialized for `(usize, usize, usize, usize)` coverage coordinate keys.
#[derive(Default)]
pub(crate) struct SpanHasher {
    /// Rolling 64-bit hash accumulator.
    pub(crate) state: u64,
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
    pub(crate) branches: SpanHashMap<(usize, usize)>,
    /// Maximum execution count keyed by code region coordinate span.
    pub(crate) regions: SpanHashMap<usize>,
    /// Maximum entry execution count keyed by deduplicated function span.
    pub(crate) functions: SpanHashMap<usize>,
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
