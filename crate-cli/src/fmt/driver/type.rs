use super::*;

/// Indexed formatting outcome returned by each parallel text-formatting worker.
pub(crate) type IndexedFmtOutcome = (usize, Result<Option<String>, io::Error>);
