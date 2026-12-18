/// Estimated per-entry B-tree metadata overhead in bytes.
pub(crate) const INDEX_ENTRY_OVERHEAD: usize = 32;

/// Error message returned when a `(mode, text)` key appears more than once.
pub(crate) const ERR_DUPLICATE_LEXICON: &str = "duplicate lexicon (mode, text) entry";

/// Error message returned when lexicon entry identifiers are not contiguous `0..len`.
pub(crate) const ERR_NON_CONTIGUOUS_ID: &str = "lexicon entry ids must be contiguous";
