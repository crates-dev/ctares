use super::*;

/// Stateless `.env` document parsing methods for [`DotenvParser`].
impl DotenvParser {
    /// Parses a `.env` document into an ordered map of key-value pairs.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw `.env` text content.
    ///
    /// # Returns
    ///
    /// - `Result<BTreeMap<String, String>, EnvError>` - Parsed key-value map or syntax error.
    pub fn parse_dotenv(content: &str) -> Result<BTreeMap<String, String>, EnvError> {
        let cfg: EnvConfig = EnvConfig::from_dotenv_str(content)?;
        Ok(cfg.to_btree_map())
    }
}
