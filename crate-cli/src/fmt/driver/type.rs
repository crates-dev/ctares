use super::*;

/// Indexed formatting outcome returned by each parallel text-formatting worker.
pub(crate) type IndexedFmtOutcome = (usize, Result<String, io::Error>);

/// Per-worker discovered text file list paired with any directory traversal error.
pub(crate) type DiscoveredFilesResult = Result<Vec<(PathBuf, FileFormatKind)>, io::Error>;
