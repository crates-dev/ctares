use super::*;

/// Errors emitted while running Cargo coverage tooling or enforcing thresholds.
#[derive(Debug)]
pub enum CoverageError {
    /// Underlying filesystem or child-process I/O failure.
    Io(io::Error),
    /// Required Cargo coverage framework (`cargo-llvm-cov`) is not installed or unavailable.
    MissingCoverageTool(String),
    /// `cargo llvm-cov` compilation, test execution, or export exited with a non-zero status.
    CargoCoverageFailed(String),
    /// `git diff` failed while computing incremental coverage for a gated incremental metric.
    GitDiffFailed(String),
    /// Coverage JSON export could not be parsed or serialized.
    ReportParseFailed(String),
    /// One or more explicitly configured coverage metric thresholds were not satisfied.
    ThresholdNotMet(Box<CoverageReport>),
}
