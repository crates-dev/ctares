use super::*;

/// Indexed formatting outcome returned by each parallel text-formatting worker.
pub(crate) type IndexedFmtOutcome = (usize, Result<String, io::Error>);

/// Per-worker discovered text file list paired with any directory traversal error.
pub(crate) type DiscoveredFilesResult = Result<Vec<(PathBuf, FileFormatKind)>, io::Error>;

/// Resolved Rust edition paired with sized `.rs` file paths for one workspace package.
pub(crate) type PackageRustTargets = (String, Vec<(u64, PathBuf)>);

/// Optional batch of package Rust target lists returned by one parallel discovery worker.
pub(crate) type PackageRustTargetsBatch = Option<Vec<PackageRustTargets>>;

/// Per-edition `(edition, shards, spawned_children)` batch tracked by [`RustfmtPendingRun`].
pub(crate) type RustfmtEditionBatch = (String, Vec<Vec<PathBuf>>, Vec<(usize, Child)>);
