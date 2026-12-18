use super::*;

/// Format parsing and canonical naming methods for [`DataFormat`].
impl DataFormat {
    /// Parses a format from its ASCII case-insensitive name (`tsv` or `jsonl`).
    ///
    /// # Arguments
    ///
    /// - `&str` - Candidate format name.
    ///
    /// # Returns
    ///
    /// - `EngramResult<Self>` - Matching format or [`EngramError::InvalidConfig`].
    pub fn from_name(name: &str) -> EngramResult<Self> {
        if name.eq_ignore_ascii_case(FORMAT_TSV) {
            return Ok(Self::Tsv);
        }
        if name.eq_ignore_ascii_case(FORMAT_JSONL) {
            return Ok(Self::Jsonl);
        }
        Err(EngramError::InvalidConfig(ERR_UNKNOWN_FORMAT.to_string()))
    }

    /// Infers a format from the file extension of `path` (`.tsv` or `.jsonl`).
    ///
    /// # Arguments
    ///
    /// - `P` - Filesystem path whose extension selects the format.
    ///
    /// # Returns
    ///
    /// - `EngramResult<Self>` - Matching format or [`EngramError::InvalidConfig`].
    pub fn from_path<P>(path: P) -> EngramResult<Self>
    where
        P: AsRef<Path>,
    {
        let extension: &str = path
            .as_ref()
            .extension()
            .and_then(|ext: &OsStr| ext.to_str())
            .ok_or_else(|| EngramError::InvalidConfig(ERR_MISSING_EXTENSION.to_string()))?;
        Self::from_name(extension)
    }

    /// Returns the canonical lowercase string identifier for this format.
    ///
    /// # Returns
    ///
    /// - `&'static str` - Either `"tsv"` or `"jsonl"`.
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Tsv => FORMAT_TSV,
            Self::Jsonl => FORMAT_JSONL,
        }
    }
}
