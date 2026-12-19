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
    /// - `Result<Self, EngramError>` - Matching format or [`EngramError::InvalidConfig`].
    pub fn from_name(name: &str) -> Result<Self, EngramError> {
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
    /// - `Result<Self, EngramError>` - Matching format or [`EngramError::InvalidConfig`].
    pub fn from_path<P>(path: P) -> Result<Self, EngramError>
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
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Tsv => FORMAT_TSV,
            Self::Jsonl => FORMAT_JSONL,
        }
    }
}

/// Formats a [`DataFormat`] using its canonical lowercase identifier.
impl Display for DataFormat {
    /// Writes `"tsv"` or `"jsonl"` to the supplied formatter.
    ///
    /// # Arguments
    ///
    /// - `&mut Formatter<'_>` - Target output formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting outcome.
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Parses a [`DataFormat`] from its ASCII case-insensitive name via [`FromStr`].
impl FromStr for DataFormat {
    type Err = EngramError;

    /// Parses `"tsv"` or `"jsonl"` (ASCII case-insensitive) into a [`DataFormat`].
    ///
    /// # Arguments
    ///
    /// - `&str` - Candidate format name.
    ///
    /// # Returns
    ///
    /// - `Result<Self, Self::Err>` - Matching format or [`EngramError::InvalidConfig`].
    #[inline(always)]
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_name(s)
    }
}
