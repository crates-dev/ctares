use super::*;

/// Bounded configuration controlling [`DataImporter`] parsing and ingestion.
#[derive(Clone, Copy, Data, Debug, Eq, Hash, New, Ord, PartialEq, PartialOrd)]
pub struct ImportOptions {
    /// Wire format expected from the input stream.
    #[get(type(copy))]
    pub(crate) format: DataFormat,
    /// Maximum number of valid records accepted before failing.
    #[get(type(copy))]
    pub(crate) max_records: usize,
    /// Maximum raw byte length permitted for any single input line.
    #[get(type(copy))]
    pub(crate) max_line_bytes: usize,
    /// When `true`, skips malformed data lines instead of aborting.
    #[get(type(copy))]
    pub(crate) skip_invalid: bool,
}

/// Configuration controlling [`DataExporter`] serialization and payload filtering.
#[derive(Clone, Copy, Data, Debug, Eq, Hash, New, Ord, PartialEq, PartialOrd)]
pub struct ExportOptions {
    /// Wire format emitted to the output stream.
    #[get(type(copy))]
    pub(crate) format: DataFormat,
    /// When `true`, includes neocortical facts tagged with [`FactStatus::Hypothesis`].
    #[get(type(copy))]
    pub(crate) include_hypotheses: bool,
    /// When `true`, exports neocortical relational triple facts.
    #[get(type(copy))]
    pub(crate) include_triples: bool,
    /// When `true`, exports hippocampal text episodes.
    #[get(type(copy))]
    pub(crate) include_texts: bool,
    /// When `true`, exports hippocampal symbol episodes.
    #[get(type(copy))]
    pub(crate) include_symbols: bool,
    /// When `true`, exports hippocampal scalar episodes.
    #[get(type(copy))]
    pub(crate) include_scalars: bool,
}

/// Per-kind ingestion counts produced by [`DataImporter::import_reader`] and [`DataImporter::import_file`].
#[derive(Clone, Copy, Data, Debug, Default, Eq, Hash, New, PartialEq)]
pub struct ImportReport {
    /// Number of imported triple records.
    #[get(type(copy))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) triples: usize,
    /// Number of imported text records.
    #[get(type(copy))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) texts: usize,
    /// Number of imported labelled text records.
    #[get(type(copy))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) labelled: usize,
    /// Number of imported symbol records.
    #[get(type(copy))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) symbols: usize,
    /// Number of imported scalar records.
    #[get(type(copy))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) scalars: usize,
    /// Number of skipped blank, comment, or (when configured) invalid lines.
    #[get(type(copy))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) skipped_lines: usize,
    /// Total number of records imported across all five kinds.
    #[get(type(copy))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) total_records: usize,
}

/// Per-kind emission counts produced by [`DataExporter::export_writer`] and [`DataExporter::export_file`].
#[derive(Clone, Copy, Debug, Default, Eq, Getter, Hash, New, PartialEq)]
pub struct ExportReport {
    /// Number of exported neocortical triple records.
    #[get(type(copy))]
    pub(crate) triples: usize,
    /// Number of exported hippocampal text records.
    #[get(type(copy))]
    pub(crate) texts: usize,
    /// Number of exported hippocampal symbol records.
    #[get(type(copy))]
    pub(crate) symbols: usize,
    /// Number of exported hippocampal scalar records.
    #[get(type(copy))]
    pub(crate) scalars: usize,
    /// Total number of records emitted across all exported kinds.
    #[get(type(copy))]
    pub(crate) total_records: usize,
}
