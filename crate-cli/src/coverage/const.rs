/// Default git base reference used for incremental coverage diffs.
pub const DEFAULT_COVERAGE_BASE_REF: &str = "HEAD";

/// Default rustup toolchain auto-selected when branch coverage is enabled.
pub const DEFAULT_COVERAGE_TOOLCHAIN: &str = "nightly";

/// Default maximum number of uncovered files printed in diagnostics.
pub const DEFAULT_SHOW_MISSED_FILES: usize = 50;

/// Default `git` binary name.
pub(crate) const COV_GIT_BIN: &str = "git";

/// `target/` leading path prefix excluded from production source accounting.
pub(crate) const PATH_PREFIX_TARGET: &str = "target/";

/// `tests/` leading path prefix excluded from production source accounting.
pub(crate) const PATH_PREFIX_TESTS: &str = "tests/";

/// `/target/` path segment marker excluded from production source accounting.
pub(crate) const PATH_SEG_TARGET: &str = "/target/";

/// Default filename where `cargo llvm-cov --json` writes its raw export.
pub(crate) const COV_RAW_JSON_FILE: &str = "llvm-cov-export.json";

/// `llvm-cov` Cargo subcommand invoked for instrumentation and JSON export.
pub(crate) const CARGO_SUBCMD_LLVM_COV: &str = "llvm-cov";

/// `--json` flag requesting LLVM JSON coverage export from `cargo llvm-cov`.
pub(crate) const LLVM_COV_FLAG_JSON: &str = "--json";

/// `--output-path` flag specifying the raw JSON export path for `cargo llvm-cov`.
pub(crate) const LLVM_COV_FLAG_OUTPUT_PATH: &str = "--output-path";

/// `--branch` flag enabling LLVM branch coverage collection in `cargo llvm-cov`.
pub(crate) const LLVM_COV_FLAG_BRANCH: &str = "--branch";

/// `--no-clean` flag preserving existing profile data in `cargo llvm-cov`.
pub(crate) const LLVM_COV_FLAG_NO_CLEAN: &str = "--no-clean";

/// `--release` build profile flag.
pub(crate) const CARGO_FLAG_RELEASE: &str = "--release";

/// `--profile` build profile flag.
pub(crate) const CARGO_FLAG_PROFILE: &str = "--profile";

/// `--all-features` flag passed to `cargo llvm-cov`.
pub(crate) const CARGO_FLAG_ALL_FEATURES: &str = "--all-features";

/// `--tests` target selector flag.
pub(crate) const CARGO_FLAG_TESTS: &str = "--tests";

/// `--lib` target selector flag.
pub(crate) const CARGO_FLAG_LIB: &str = "--lib";

/// `--bins` target selector flag.
pub(crate) const CARGO_FLAG_BINS: &str = "--bins";

/// `--bin` target selector flag.
pub(crate) const CARGO_FLAG_BIN: &str = "--bin";

/// `--test` target selector flag.
pub(crate) const CARGO_FLAG_TEST_TARGET: &str = "--test";

/// `--doc` target selector flag.
pub(crate) const CARGO_FLAG_DOC: &str = "--doc";

/// `--doctests` target selector flag accepted by `cargo llvm-cov`.
pub(crate) const CARGO_FLAG_DOCTESTS: &str = "--doctests";

/// `--examples` target selector flag.
pub(crate) const CARGO_FLAG_EXAMPLES: &str = "--examples";

/// `--benches` target selector flag.
pub(crate) const CARGO_FLAG_BENCHES: &str = "--benches";

/// `--all-targets` target selector flag.
pub(crate) const CARGO_FLAG_ALL_TARGETS: &str = "--all-targets";

/// Substring emitted by Cargo when `cargo-llvm-cov` is not installed.
pub(crate) const CARGO_NO_SUCH_COMMAND: &str = "no such command";

/// Environment variable disabling incremental compilation during coverage.
pub(crate) const ENV_CARGO_INCREMENTAL: &str = "CARGO_INCREMENTAL";

/// Environment variable overriding Cargo target directory for isolated coverage runs.
pub(crate) const ENV_CARGO_TARGET_DIR: &str = "CARGO_TARGET_DIR";

/// Environment variable overriding `cargo-llvm-cov` target directory for isolated coverage runs.
pub(crate) const ENV_CARGO_LLVM_COV_TARGET_DIR: &str = "CARGO_LLVM_COV_TARGET_DIR";

/// Environment variable overriding `dev` profile optimization level.
pub(crate) const ENV_DEV_OPT_LEVEL: &str = "CARGO_PROFILE_DEV_OPT_LEVEL";

/// Environment variable overriding `dev` profile LTO mode.
pub(crate) const ENV_DEV_LTO: &str = "CARGO_PROFILE_DEV_LTO";

/// Environment variable overriding `dev` profile debuginfo level.
pub(crate) const ENV_DEV_DEBUG: &str = "CARGO_PROFILE_DEV_DEBUG";

/// Environment variable overriding `dev` profile symbol stripping.
pub(crate) const ENV_DEV_STRIP: &str = "CARGO_PROFILE_DEV_STRIP";

/// Environment variable overriding `dev` profile overflow checks.
pub(crate) const ENV_DEV_OVERFLOW_CHECKS: &str = "CARGO_PROFILE_DEV_OVERFLOW_CHECKS";

/// Environment variable overriding `test` profile optimization level.
pub(crate) const ENV_TEST_OPT_LEVEL: &str = "CARGO_PROFILE_TEST_OPT_LEVEL";

/// Environment variable overriding `test` profile LTO mode.
pub(crate) const ENV_TEST_LTO: &str = "CARGO_PROFILE_TEST_LTO";

/// Environment variable overriding `test` profile debuginfo level.
pub(crate) const ENV_TEST_DEBUG: &str = "CARGO_PROFILE_TEST_DEBUG";

/// Environment variable overriding `test` profile symbol stripping.
pub(crate) const ENV_TEST_STRIP: &str = "CARGO_PROFILE_TEST_STRIP";

/// Environment variable overriding `test` profile overflow checks.
pub(crate) const ENV_TEST_OVERFLOW_CHECKS: &str = "CARGO_PROFILE_TEST_OVERFLOW_CHECKS";

/// Zero literal string for environment configuration.
pub(crate) const ENV_VAL_ZERO: &str = "0";

/// Debug level two literal string for environment configuration.
pub(crate) const ENV_VAL_TWO: &str = "2";

/// `off` literal string for LTO configuration.
pub(crate) const ENV_VAL_OFF: &str = "off";

/// `none` literal string for strip configuration.
pub(crate) const ENV_VAL_NONE: &str = "none";

/// `false` literal string for overflow-checks configuration.
pub(crate) const ENV_VAL_FALSE: &str = "false";

/// `-C` directory flag passed to `git`.
pub(crate) const GIT_FLAG_DIR: &str = "-C";

/// `diff` subcommand passed to `git`.
pub(crate) const GIT_SUBCMD_DIFF: &str = "diff";

/// `--unified=0` zero-context hunk flag passed to `git diff`.
pub(crate) const GIT_FLAG_UNIFIED_ZERO: &str = "--unified=0";

/// `*.rs` pathspec filter passed to `git diff`.
pub(crate) const GIT_RS_PATHSPEC: &str = "*.rs";

/// `+++ b/` unified diff header prefix identifying modified target paths.
pub(crate) const DIFF_PLUS_HEADER: &str = "+++ b/";

/// `@@ ` unified diff hunk header prefix.
pub(crate) const DIFF_HUNK_PREFIX: &str = "@@ ";

/// `/tests/` path segment marker excluded from production source accounting.
pub(crate) const PATH_SEG_TESTS: &str = "/tests/";

/// `/tests.rs` trailing test module filename suffix excluded from production source accounting.
pub(crate) const PATH_SUFFIX_TESTS_RS: &str = "/tests.rs";

/// `.rs` Rust source filename suffix.
pub(crate) const EXT_RS_SUFFIX: &str = ".rs";

/// Metric label for full line coverage.
pub(crate) const METRIC_FULL_LINES: &str = "full_lines";

/// Metric label for full branch coverage.
pub(crate) const METRIC_FULL_BRANCHES: &str = "full_branches";

/// Metric label for full region coverage.
pub(crate) const METRIC_FULL_REGIONS: &str = "full_regions";

/// Metric label for full function coverage.
pub(crate) const METRIC_FULL_FUNCTIONS: &str = "full_functions";

/// Metric label for full instantiation coverage.
pub(crate) const METRIC_FULL_INSTANTIATIONS: &str = "full_instantiations";

/// Metric label for incremental line coverage.
pub(crate) const METRIC_INC_LINES: &str = "inc_lines";

/// Metric label for incremental branch coverage.
pub(crate) const METRIC_INC_BRANCHES: &str = "inc_branches";

/// Metric label for incremental region coverage.
pub(crate) const METRIC_INC_REGIONS: &str = "inc_regions";

/// Metric label for incremental function coverage.
pub(crate) const METRIC_INC_FUNCTIONS: &str = "inc_functions";

/// Placeholder text printed when a metric threshold is not configured.
pub(crate) const THRESHOLD_UNGATED_LABEL: &str = "ungated";

/// Sentinel stored in dense per-line execution count vectors for non-executable lines.
pub(crate) const LINE_COUNT_UNSET: u64 = u64::MAX;

/// Serde error expectation message for LLVM boolean/integer flag values.
pub(crate) const LLVM_FLAG_EXPECTING_MSG: &str = "a boolean or unsigned integer flag";

/// Serde error expectation message for LLVM coverage tuple rows.
pub(crate) const LLVM_ROW_EXPECTING_MSG: &str = "a sequence or ignored string marker";

/// Minimum number of merged source files required to fan out coverage summarization across threads.
pub(crate) const COV_PARALLEL_FILE_THRESHOLD: usize = 16;

/// Target number of merged source files assigned per worker thread during coverage summarization.
pub(crate) const COV_FILES_PER_WORKER: usize = 8;
