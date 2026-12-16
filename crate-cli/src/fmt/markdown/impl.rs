use super::*;

/// Static methods for [`MarkdownFormatter`].
impl MarkdownFormatter {
    /// Formats Markdown (`.md` / `.markdown` / `.mdx`) matching VS Code `esbenp.prettier-vscode` (Prettier 3.7.4: `tabWidth: 2`, `singleQuote: true`, `semi: true`, `printWidth: 80`, `proseWrap: "preserve"`, `embeddedLanguageFormatting: "auto"`, LF).
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw Markdown source text.
    ///
    /// # Returns
    ///
    /// - `String` - Formatted Markdown document matching Prettier 3.7.4.
    pub fn format_markdown(input: &str) -> String {
        if let Some(fast) = try_format_markdown_fast(input) {
            return fast;
        }
        format_markdown_inner(input, PRETTIER_PRINT_WIDTH, 0)
    }
}
