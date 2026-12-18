use super::*;

/// Default bounded import settings (TSV, 100,000 records, 65,536-byte lines, strict).
impl Default for ImportOptions {
    /// Creates default bounded import options.
    ///
    /// # Returns
    ///
    /// - `Self` - Default [`ImportOptions`] instance.
    fn default() -> Self {
        Self::new(
            DataFormat::Tsv,
            DEFAULT_MAX_RECORDS,
            DEFAULT_MAX_LINE_BYTES,
            false,
        )
    }
}

/// Default export settings (TSV, excluding hypotheses, including triples/texts/symbols/scalars).
impl Default for ExportOptions {
    /// Creates default deterministic export options.
    ///
    /// # Returns
    ///
    /// - `Self` - Default [`ExportOptions`] instance.
    fn default() -> Self {
        Self::new(DataFormat::Tsv, false, true, true, true, true)
    }
}
