use super::*;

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
    /// - `std::fmt::Result` - Formatting outcome.
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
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

/// Standard [`Error`] implementation for [`CoverageError`].
impl Error for CoverageError {}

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
