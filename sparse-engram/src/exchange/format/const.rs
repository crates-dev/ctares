/// Canonical lowercase name and file extension for tab-separated values.
pub(crate) const FORMAT_TSV: &str = "tsv";

/// Canonical lowercase name and file extension for JSON Lines.
pub(crate) const FORMAT_JSONL: &str = "jsonl";

/// Error message returned when a format name or extension is unsupported.
pub(crate) const ERR_UNKNOWN_FORMAT: &str = "unsupported exchange format; expected tsv or jsonl";

/// Error message returned when a path lacks a valid UTF-8 file extension.
pub(crate) const ERR_MISSING_EXTENSION: &str = "missing or non-utf8 exchange file extension";
