use super::*;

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
    let opts: &'static Options = vscode_tidy_options_ref();
    tidy::yaml::format(input, &opts.yaml).unwrap_or_else(|_: tidy::Error| input.to_string())
}

/// Formats YAML content with an explicit file path so `.prettierrc` files are formatted as JSON when valid JSON or YAML otherwise.
///
/// # Arguments
///
/// - `&str` - Raw YAML or RC file content.
/// - `&Path` - Source file path hint.
///
/// # Returns
///
/// - `String` - Formatted YAML or JSON text, or unchanged input if syntax errors occur.
#[inline]
pub(crate) fn format_yaml_with_path(input: &str, path: &Path) -> String {
    let opts: &'static Options = vscode_tidy_options_ref();
    let needs_rc_path: bool = path
        .file_name()
        .and_then(OsStr::to_str)
        .is_some_and(|name: &str| FMT_NAME_YAML.contains(&name));
    if !needs_rc_path {
        return tidy::yaml::format(input, &opts.yaml)
            .unwrap_or_else(|_: tidy::Error| input.to_string());
    }
    let mut yaml_opts: tidy::yaml::Options = opts.yaml.clone();
    yaml_opts.filepath = Some(path.to_string_lossy().into_owned());
    tidy::yaml::format(input, &yaml_opts).unwrap_or_else(|_: tidy::Error| input.to_string())
}
