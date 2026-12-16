use super::*;

/// Static methods for [`YamlFormatter`].
impl YamlFormatter {
    /// Formats YAML / YML content matching VS Code `esbenp.prettier-vscode` (Prettier 3.7.4: `tabWidth: 2`, `singleQuote: true`, `printWidth: 80`, `bracketSpacing: true`, `proseWrap: "preserve"`, LF).
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw YAML or YML document text.
    ///
    /// # Returns
    ///
    /// - `String` - Formatted YAML text, or unchanged input if syntax errors occur.
    #[inline]
    pub fn format_yaml(input: &str) -> String {
        if let Some(fast) = try_format_yaml_fast(input) {
            return fast;
        }
        let opts: &'static Options = vscode_tidy_options_ref();
        tidy::yaml::format(input, &opts.yaml).unwrap_or_else(|_: tidy::Error| input.to_string())
    }
}
