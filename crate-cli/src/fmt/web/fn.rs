use super::*;

/// Formats JavaScript with an explicit file path so `.cjs` CommonJS semantics are preserved.
///
/// # Arguments
///
/// - `&str` - Raw JavaScript source text.
/// - `&Path` - Source file path hint.
///
/// # Returns
///
/// - `String` - Formatted JavaScript text, or unchanged input on syntax error.
pub(crate) fn format_javascript_with_path(input: &str, path: &Path) -> String {
    let opts: &'static Options = vscode_tidy_options_ref();
    let path_str: Cow<'_, str> = path.to_string_lossy();
    let mut embed: Verbatim = Verbatim;
    tidy::format(
        input,
        Language::Js(tidy::js::Dialect::Js),
        opts,
        Some(path_str.as_ref()),
        &mut embed,
    )
    .unwrap_or_else(|_: tidy::Error| input.to_string())
}

/// Formats TypeScript with an explicit file path so `.cts` and `.d.ts` semantics are preserved.
///
/// # Arguments
///
/// - `&str` - Raw TypeScript source text.
/// - `&Path` - Source file path hint.
///
/// # Returns
///
/// - `String` - Formatted TypeScript text, or unchanged input on syntax error.
pub(crate) fn format_typescript_with_path(input: &str, path: &Path) -> String {
    let opts: &'static Options = vscode_tidy_options_ref();
    let path_str: Cow<'_, str> = path.to_string_lossy();
    let mut embed: Verbatim = Verbatim;
    tidy::format(
        input,
        Language::Js(tidy::js::Dialect::Ts),
        opts,
        Some(path_str.as_ref()),
        &mut embed,
    )
    .unwrap_or_else(|_: tidy::Error| input.to_string())
}

/// Formats TSX with an explicit file path so JSX-in-TypeScript parsing is enabled.
///
/// # Arguments
///
/// - `&str` - Raw TSX source text.
/// - `&Path` - Source file path hint.
///
/// # Returns
///
/// - `String` - Formatted TSX text, or unchanged input on syntax error.
pub(crate) fn format_tsx_with_path(input: &str, path: &Path) -> String {
    let opts: &'static Options = vscode_tidy_options_ref();
    let path_str: Cow<'_, str> = path.to_string_lossy();
    let mut embed: Verbatim = Verbatim;
    tidy::format(
        input,
        Language::Js(tidy::js::Dialect::Ts),
        opts,
        Some(path_str.as_ref()),
        &mut embed,
    )
    .unwrap_or_else(|_: tidy::Error| input.to_string())
}

/// Formats HTML with an explicit file path so HTML5 `<!doctype html>` casing matches Prettier 3.7.4.
///
/// # Arguments
///
/// - `&str` - Raw HTML document text.
/// - `&Path` - Source file path hint.
///
/// # Returns
///
/// - `String` - Formatted HTML text, or unchanged input on syntax error.
pub(crate) fn format_html_with_path(input: &str, path: &Path) -> String {
    let opts: &'static Options = vscode_tidy_options_ref();
    let path_str: Cow<'_, str> = path.to_string_lossy();
    tidy::format(
        input,
        Language::Html,
        opts,
        Some(path_str.as_ref()),
        &mut |req: Request<'_>| format_markup_embedded(req, opts),
    )
    .unwrap_or_else(|_: tidy::Error| input.to_string())
}

/// Formats Vue SFC with an explicit file path and embedded CSS/JS Prettier parity.
///
/// # Arguments
///
/// - `&str` - Raw Vue SFC source text.
/// - `&Path` - Source file path hint.
///
/// # Returns
///
/// - `String` - Formatted Vue SFC text, or unchanged input on syntax error.
pub(crate) fn format_vue_with_path(input: &str, path: &Path) -> String {
    let opts: &'static Options = vscode_tidy_options_ref();
    let path_str: Cow<'_, str> = path.to_string_lossy();
    tidy::format(
        input,
        Language::Vue,
        opts,
        Some(path_str.as_ref()),
        &mut |req: Request<'_>| format_markup_embedded(req, opts),
    )
    .unwrap_or_else(|_: tidy::Error| input.to_string())
}

/// Formats a stylesheet in the requested `Dialect` with VS Code Prettier 3.7.4 options.
///
/// # Arguments
///
/// - `&str` - Raw stylesheet source text.
/// - `Dialect` - Target stylesheet dialect (`Css`, `Scss`, or `Less`).
///
/// # Returns
///
/// - `String` - Formatted stylesheet text, or unchanged input on syntax error.
pub(crate) fn format_stylesheet(input: &str, dialect: Dialect) -> String {
    let opts: &'static Options = vscode_tidy_options_ref();
    tidy::format(
        input,
        Language::Css(dialect),
        opts,
        None,
        &mut |req: Request<'_>| format_markup_embedded(req, opts),
    )
    .unwrap_or_else(|_: tidy::Error| input.to_string())
}
