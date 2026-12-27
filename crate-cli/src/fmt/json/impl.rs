use super::*;

/// Static methods for [`JsonFormatter`].
impl JsonFormatter {
    /// Formats JSON (`.json`, `tsconfig.json`, `.vscode/*.json`) matching VS Code Prettier 3.7.4 `json` parser (`tabWidth: 2`, `printWidth: 80`, `objectWrap: "preserve"`, allows comments, strips trailing commas).
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw JSON source text.
    ///
    /// # Returns
    ///
    /// - `Result<String, io::Error>` - Formatted JSON text, or an invalid-data I/O error on syntax failure.
    #[inline]
    pub fn format_json(input: &str) -> Result<String, io::Error> {
        if let Some(fast) = try_format_json_fast(input, false, false) {
            return Ok(fast);
        }
        tidy::json::format(input, &VSCODE_JSON_OPTIONS).map_err(|_: tidy::Error| {
            io::Error::new(ErrorKind::InvalidData, ERROR_JSON_PARSE_FAILED)
        })
    }

    /// Formats JSON manifests (`package.json`, `package-lock.json`, `composer.json`) matching VS Code Prettier 3.7.4 `json-stringify` parser.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw JSON manifest text.
    ///
    /// # Returns
    ///
    /// - `Result<String, io::Error>` - Expanded JSON text, or an invalid-data I/O error on syntax failure.
    #[inline]
    pub fn format_json_stringify(input: &str) -> Result<String, io::Error> {
        if let Some(fast) = try_format_json_fast(input, true, false) {
            return Ok(fast);
        }
        tidy::json::format(input, &VSCODE_JSON_STRINGIFY_OPTIONS).map_err(|_: tidy::Error| {
            io::Error::new(ErrorKind::InvalidData, ERROR_JSON_PARSE_FAILED)
        })
    }

    /// Formats JSONC (`.jsonc`, `.cjson`) matching VS Code Prettier 3.7.4 `jsonc` parser (preserving comments and `trailingComma: "all"`).
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw JSONC source text.
    ///
    /// # Returns
    ///
    /// - `String` - Formatted JSONC text, or unchanged input if syntax errors occur.
    #[inline]
    pub fn format_jsonc(input: &str) -> String {
        if let Some(fast) = try_format_json_fast(input, false, true) {
            return fast;
        }
        tidy::json::format(input, &VSCODE_JSONC_OPTIONS)
            .unwrap_or_else(|_: tidy::Error| input.to_string())
    }
}
