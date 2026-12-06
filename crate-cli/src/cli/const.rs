/// `bump` subcommand name accepted by the command-line interface.
pub(crate) const CLI_BUMP: &str = "bump";

/// `fmt` subcommand name accepted by the command-line interface.
pub(crate) const CLI_FMT: &str = "fmt";

/// `publish` subcommand name accepted by the command-line interface.
pub(crate) const CLI_PUBLISH: &str = "publish";

/// `sync` subcommand name accepted by the command-line interface.
pub(crate) const CLI_SYNC: &str = "sync";

/// `coverage` subcommand name accepted by the command-line interface.
pub(crate) const CLI_COVERAGE: &str = "coverage";

/// `cov` short subcommand alias for coverage.
pub(crate) const CLI_COV_ALIAS: &str = "cov";

/// `-h` short help flag.
pub(crate) const CLI_SHORT_HELP: &str = "-h";

/// `-v` short version flag.
pub(crate) const CLI_SHORT_VERSION: &str = "-v";

/// `-p` short package selection flag.
pub(crate) const CLI_SHORT_PACKAGE: &str = "-p";

/// `--` passthrough argument separator.
pub(crate) const CLI_PASSTHROUGH_SEP: &str = "--";

/// `-h` / `--help` flag of the command-line interface.
pub(crate) const CLI_FLAG_HELP: &str = "--help";

/// `-v` / `--version` flag of the command-line interface.
pub(crate) const CLI_FLAG_VERSION: &str = "--version";

/// `--patch` flag selecting a patch version bump.
pub(crate) const CLI_FLAG_PATCH: &str = "--patch";

/// `--minor` flag selecting a minor version bump.
pub(crate) const CLI_FLAG_MINOR: &str = "--minor";

/// `--major` flag selecting a major version bump.
pub(crate) const CLI_FLAG_MAJOR: &str = "--major";

/// `--release` flag dropping any pre-release identifier.
pub(crate) const CLI_FLAG_RELEASE: &str = "--release";

/// `--alpha` flag selecting an `alpha` pre-release bump.
pub(crate) const CLI_FLAG_ALPHA: &str = "--alpha";

/// `--beta` flag selecting a `beta` pre-release bump.
pub(crate) const CLI_FLAG_BETA: &str = "--beta";

/// `--rc` flag selecting an `rc` pre-release bump.
pub(crate) const CLI_FLAG_RC: &str = "--rc";

/// `--check` flag switching a subcommand into check-only mode.
pub(crate) const CLI_FLAG_CHECK: &str = "--check";

/// `--manifest-path` flag naming the manifest to operate on.
pub(crate) const CLI_FLAG_MANIFEST_PATH: &str = "--manifest-path";

/// `--max-retries` flag bounding publish retry attempts.
pub(crate) const CLI_FLAG_MAX_RETRIES: &str = "--max-retries";

/// `--line-threshold` flag setting minimum full line coverage percentage.
pub(crate) const CLI_FLAG_LINE_THRESHOLD: &str = "--line-threshold";

/// `--branch-threshold` flag setting minimum full branch coverage percentage.
pub(crate) const CLI_FLAG_BRANCH_THRESHOLD: &str = "--branch-threshold";

/// `--region-threshold` flag setting minimum full region coverage percentage.
pub(crate) const CLI_FLAG_REGION_THRESHOLD: &str = "--region-threshold";

/// `--function-threshold` flag setting minimum full function coverage percentage.
pub(crate) const CLI_FLAG_FUNCTION_THRESHOLD: &str = "--function-threshold";

/// `--instantiation-threshold` flag setting minimum full instantiation coverage percentage.
pub(crate) const CLI_FLAG_INSTANTIATION_THRESHOLD: &str = "--instantiation-threshold";

/// `--inc-line-threshold` flag setting minimum incremental line coverage percentage.
pub(crate) const CLI_FLAG_INC_LINE_THRESHOLD: &str = "--inc-line-threshold";

/// `--inc-branch-threshold` flag setting minimum incremental branch coverage percentage.
pub(crate) const CLI_FLAG_INC_BRANCH_THRESHOLD: &str = "--inc-branch-threshold";

/// `--inc-region-threshold` flag setting minimum incremental region coverage percentage.
pub(crate) const CLI_FLAG_INC_REGION_THRESHOLD: &str = "--inc-region-threshold";

/// `--inc-function-threshold` flag setting minimum incremental function coverage percentage.
pub(crate) const CLI_FLAG_INC_FUNCTION_THRESHOLD: &str = "--inc-function-threshold";

/// `--base-ref` flag setting git base reference for incremental diff coverage.
pub(crate) const CLI_FLAG_BASE_REF: &str = "--base-ref";

/// `--toolchain` flag selecting the rustup toolchain for coverage instrumentation.
pub(crate) const CLI_FLAG_TOOLCHAIN: &str = "--toolchain";

/// `--target-dir` flag selecting the directory for instrumented coverage artifacts.
pub(crate) const CLI_FLAG_TARGET_DIR: &str = "--target-dir";

/// `--package` flag selecting a workspace package for coverage.
pub(crate) const CLI_FLAG_PACKAGE: &str = "--package";

/// `--exclude` flag excluding a package or directory prefix from coverage.
pub(crate) const CLI_FLAG_EXCLUDE: &str = "--exclude";

/// `--no-all-features` flag disabling default `--all-features` in coverage test runs.
pub(crate) const CLI_FLAG_NO_ALL_FEATURES: &str = "--no-all-features";

/// `--keep-profraw` flag forwarding `--no-clean` to `cargo llvm-cov`.
pub(crate) const CLI_FLAG_KEEP_PROFRAW: &str = "--keep-profraw";

/// `--branch` flag enabling unstable nightly branch coverage collection.
pub(crate) const CLI_FLAG_BRANCH: &str = "--branch";

/// `--show-missed` flag limiting printed uncovered file entries.
pub(crate) const CLI_FLAG_SHOW_MISSED: &str = "--show-missed";

/// `--json-out` flag writing a structured JSON coverage report.
pub(crate) const CLI_FLAG_JSON_OUT: &str = "--json-out";

/// `--raw-json-out` flag selecting where raw `cargo llvm-cov --json` output is stored.
pub(crate) const CLI_FLAG_RAW_JSON_OUT: &str = "--raw-json-out";

/// `--input-json` flag evaluating an existing `cargo llvm-cov --json` file without re-running tests.
pub(crate) const CLI_FLAG_INPUT_JSON: &str = "--input-json";

/// `--cargo-arg` flag forwarding a single pre-separator argument to `cargo llvm-cov`.
pub(crate) const CLI_FLAG_CARGO_ARG: &str = "--cargo-arg";

/// `--fix` flag passed to `cargo clippy`.
pub(crate) const CLI_FLAG_FIX: &str = "--fix";

/// `--workspace` flag passed to `cargo clippy`.
pub(crate) const CLI_FLAG_WORKSPACE: &str = "--workspace";

/// `--all-targets` flag passed to `cargo clippy`.
pub(crate) const CLI_FLAG_ALL_TARGETS: &str = "--all-targets";

/// `--allow-dirty` flag passed to `cargo clippy` and `cargo publish`.
pub(crate) const CLI_FLAG_ALLOW_DIRTY: &str = "--allow-dirty";

/// `--no-verify` flag passed to `cargo publish`.
pub(crate) const CLI_FLAG_NO_VERIFY: &str = "--no-verify";
