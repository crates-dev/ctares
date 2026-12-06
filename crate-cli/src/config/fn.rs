use super::*;

/// Consumes a `--flag=value` inline suffix or advances the index for `--flag value`.
///
/// # Arguments
///
/// - `&str` - Current argument token.
/// - `&str` - Expected flag prefix (without `=`).
/// - `&[String]` - Complete argument slice.
/// - `&mut usize` - Mutable argument cursor.
///
/// # Returns
///
/// - `Option<String>` - Extracted flag value if present.
fn take_flag_value(arg: &str, flag: &str, raw_args: &[String], idx: &mut usize) -> Option<String> {
    if let Some(rest) = arg.strip_prefix(flag) {
        if let Some(inline_val) = rest.strip_prefix('=') {
            return Some(inline_val.to_owned());
        }
        if rest.is_empty() {
            *idx += 1;
            if *idx < raw_args.len() {
                return Some(raw_args[*idx].clone());
            }
        }
    }
    None
}

/// Parses an optional numeric `--flag`, `--flag=N`, or `--flag N` (where `N` is a `usize`).
///
/// Leaves subsequent non-numeric flag tokens untouched when used as a bare flag.
///
/// # Arguments
///
/// - `&str` - Current argument token.
/// - `&str` - Expected flag name.
/// - `&[String]` - Complete argument slice.
/// - `&mut usize` - Mutable argument cursor.
/// - `usize` - Default value when passed as a bare flag.
///
/// # Returns
///
/// - `Option<usize>` - Parsed or default count when matched, otherwise `None`.
fn take_optional_usize_flag(
    arg: &str,
    flag: &str,
    raw_args: &[String],
    idx: &mut usize,
    default_val: usize,
) -> Option<usize> {
    let rest: &str = arg.strip_prefix(flag)?;
    if let Some(inline_val) = rest.strip_prefix('=') {
        return inline_val.parse::<usize>().ok().or(Some(default_val));
    }
    if rest.is_empty() {
        if *idx + 1 < raw_args.len()
            && let Ok(parsed) = raw_args[*idx + 1].parse::<usize>()
        {
            *idx += 1;
            return Some(parsed);
        }
        return Some(default_val);
    }
    None
}

/// Parses command line arguments from an explicit iterator of string tokens.
///
/// Supports `fmt`, `bump`, `publish`, `sync`, and `coverage` (including optional metric threshold
/// gates, `cargo llvm-cov` flag forwarding, and `-- <test_args...>` passthrough arguments).
///
/// # Arguments
///
/// - `I` - Iterator yielding raw CLI tokens (including `argv[0]`).
///
/// # Returns
///
/// - `Args` - Parsed command-line arguments.
pub fn parse_args_from<I, S>(iter: I) -> Args
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let raw_args: Vec<String> = iter.into_iter().map(Into::into).collect();
    let mut command: CommandType = CommandType::Help;
    let mut check: bool = false;
    let mut manifest_path: Option<String> = None;
    let mut bump_type: Option<BumpVersionType> = None;
    let mut max_retries: u32 = 8;
    let mut coverage: CoverageOptions = CoverageOptions::default();
    let mut cargo_args: Vec<String> = Vec::new();
    let mut test_args: Vec<String> = Vec::new();
    let mut packages: Vec<String> = Vec::new();
    let mut excludes: Vec<String> = Vec::new();
    let mut i: usize = 1;
    while i < raw_args.len() {
        let arg: &str = raw_args[i].as_str();
        if arg == CLI_PASSTHROUGH_SEP {
            test_args.extend(raw_args[i + 1..].iter().cloned());
            break;
        }
        let is_default_cmd: bool = command == CommandType::Help || command == CommandType::Version;
        if arg == CLI_SHORT_HELP || arg == CLI_FLAG_HELP {
            command = CommandType::Help;
            i += 1;
            continue;
        }
        if (arg == CLI_SHORT_VERSION || arg == CLI_FLAG_VERSION) && is_default_cmd {
            command = CommandType::Version;
            i += 1;
            continue;
        }
        if is_default_cmd {
            match arg {
                CLI_FMT => {
                    command = CommandType::Fmt;
                    i += 1;
                    continue;
                }
                CLI_BUMP => {
                    command = CommandType::Bump;
                    i += 1;
                    continue;
                }
                CLI_PUBLISH => {
                    command = CommandType::Publish;
                    i += 1;
                    continue;
                }
                CLI_SYNC => {
                    command = CommandType::Sync;
                    i += 1;
                    continue;
                }
                CLI_COVERAGE | CLI_COV_ALIAS => {
                    command = CommandType::Coverage;
                    i += 1;
                    continue;
                }
                _ => {}
            }
        }
        if let Some(val) = take_flag_value(arg, CLI_FLAG_MANIFEST_PATH, &raw_args, &mut i) {
            manifest_path = Some(val.clone());
            coverage.set_manifest_path(val);
            i += 1;
            continue;
        }
        if let Some(val) = take_flag_value(arg, CLI_FLAG_MAX_RETRIES, &raw_args, &mut i) {
            if let Ok(n) = val.parse::<u32>() {
                max_retries = n;
            }
            i += 1;
            continue;
        }
        if command == CommandType::Coverage {
            if let Some(val) = take_flag_value(arg, CLI_FLAG_LINE_THRESHOLD, &raw_args, &mut i) {
                if let Ok(v) = val.parse::<f64>() {
                    coverage.set_line_threshold(Some(v));
                }
                i += 1;
                continue;
            }
            if let Some(val) = take_flag_value(arg, CLI_FLAG_BRANCH_THRESHOLD, &raw_args, &mut i) {
                if let Ok(v) = val.parse::<f64>() {
                    coverage.set_branch_threshold(Some(v));
                }
                i += 1;
                continue;
            }
            if let Some(val) = take_flag_value(arg, CLI_FLAG_REGION_THRESHOLD, &raw_args, &mut i) {
                if let Ok(v) = val.parse::<f64>() {
                    coverage.set_region_threshold(Some(v));
                }
                i += 1;
                continue;
            }
            if let Some(val) = take_flag_value(arg, CLI_FLAG_FUNCTION_THRESHOLD, &raw_args, &mut i)
            {
                if let Ok(v) = val.parse::<f64>() {
                    coverage.set_function_threshold(Some(v));
                }
                i += 1;
                continue;
            }
            if let Some(val) =
                take_flag_value(arg, CLI_FLAG_INSTANTIATION_THRESHOLD, &raw_args, &mut i)
            {
                if let Ok(v) = val.parse::<f64>() {
                    coverage.set_instantiation_threshold(Some(v));
                }
                i += 1;
                continue;
            }
            if let Some(val) = take_flag_value(arg, CLI_FLAG_INC_LINE_THRESHOLD, &raw_args, &mut i)
            {
                if let Ok(v) = val.parse::<f64>() {
                    coverage.set_inc_line_threshold(Some(v));
                }
                i += 1;
                continue;
            }
            if let Some(val) =
                take_flag_value(arg, CLI_FLAG_INC_BRANCH_THRESHOLD, &raw_args, &mut i)
            {
                if let Ok(v) = val.parse::<f64>() {
                    coverage.set_inc_branch_threshold(Some(v));
                }
                i += 1;
                continue;
            }
            if let Some(val) =
                take_flag_value(arg, CLI_FLAG_INC_REGION_THRESHOLD, &raw_args, &mut i)
            {
                if let Ok(v) = val.parse::<f64>() {
                    coverage.set_inc_region_threshold(Some(v));
                }
                i += 1;
                continue;
            }
            if let Some(val) =
                take_flag_value(arg, CLI_FLAG_INC_FUNCTION_THRESHOLD, &raw_args, &mut i)
            {
                if let Ok(v) = val.parse::<f64>() {
                    coverage.set_inc_function_threshold(Some(v));
                }
                i += 1;
                continue;
            }
            if let Some(val) = take_flag_value(arg, CLI_FLAG_BASE_REF, &raw_args, &mut i) {
                coverage.set_base_ref(val);
                i += 1;
                continue;
            }
            if let Some(val) = take_flag_value(arg, CLI_FLAG_TOOLCHAIN, &raw_args, &mut i) {
                coverage.set_toolchain(Some(val));
                i += 1;
                continue;
            }
            if let Some(val) = take_flag_value(arg, CLI_FLAG_TARGET_DIR, &raw_args, &mut i) {
                coverage.set_target_dir(Some(PathBuf::from(val)));
                i += 1;
                continue;
            }
            if let Some(val) = take_flag_value(arg, CLI_FLAG_PACKAGE, &raw_args, &mut i) {
                packages.push(val);
                i += 1;
                continue;
            }
            if arg == CLI_SHORT_PACKAGE {
                i += 1;
                if i < raw_args.len() {
                    packages.push(raw_args[i].clone());
                }
                i += 1;
                continue;
            }
            if let Some(val) = take_flag_value(arg, CLI_FLAG_EXCLUDE, &raw_args, &mut i) {
                excludes.push(val);
                i += 1;
                continue;
            }
            if let Some(n) = take_optional_usize_flag(
                arg,
                CLI_FLAG_SHOW_MISSED,
                &raw_args,
                &mut i,
                DEFAULT_SHOW_MISSED_FILES,
            ) {
                coverage.set_show_missed(Some(n));
                i += 1;
                continue;
            }
            if let Some(val) = take_flag_value(arg, CLI_FLAG_JSON_OUT, &raw_args, &mut i) {
                coverage.set_json_out(Some(PathBuf::from(val)));
                i += 1;
                continue;
            }
            if let Some(val) = take_flag_value(arg, CLI_FLAG_RAW_JSON_OUT, &raw_args, &mut i) {
                coverage.set_raw_json_out(Some(PathBuf::from(val)));
                i += 1;
                continue;
            }
            if let Some(val) = take_flag_value(arg, CLI_FLAG_INPUT_JSON, &raw_args, &mut i) {
                coverage.set_input_json(Some(PathBuf::from(val)));
                i += 1;
                continue;
            }
            if let Some(val) = take_flag_value(arg, CLI_FLAG_CARGO_ARG, &raw_args, &mut i) {
                cargo_args.push(val);
                i += 1;
                continue;
            }
            match arg {
                CLI_FLAG_NO_ALL_FEATURES => {
                    coverage.set_all_features(false);
                }
                CLI_FLAG_KEEP_PROFRAW => {
                    coverage.set_keep_profraw(true);
                }
                CLI_FLAG_BRANCH => {
                    coverage.set_branch(true);
                }
                other => {
                    cargo_args.push(other.to_owned());
                }
            }
            i += 1;
            continue;
        }
        match arg {
            CLI_FLAG_PATCH => {
                bump_type = Some(BumpVersionType::Patch);
            }
            CLI_FLAG_MINOR => {
                bump_type = Some(BumpVersionType::Minor);
            }
            CLI_FLAG_MAJOR => {
                bump_type = Some(BumpVersionType::Major);
            }
            CLI_FLAG_RELEASE => {
                bump_type = Some(BumpVersionType::Release);
            }
            CLI_FLAG_ALPHA => {
                bump_type = Some(BumpVersionType::Alpha);
            }
            CLI_FLAG_BETA => {
                bump_type = Some(BumpVersionType::Beta);
            }
            CLI_FLAG_RC => {
                bump_type = Some(BumpVersionType::Rc);
            }
            CLI_FLAG_CHECK => {
                check = true;
            }
            _ => {}
        }
        i += 1;
    }
    coverage.set_packages(packages);
    coverage.set_excludes(excludes);
    coverage.set_cargo_args(cargo_args);
    coverage.set_test_args(test_args);
    Args {
        command,
        check,
        manifest_path,
        bump_type,
        max_retries,
        coverage,
    }
}

/// Parse command line arguments from `std::env::args()`.
///
/// # Returns
///
/// - `Args` - Parsed arguments
pub fn parse_args() -> Args {
    parse_args_from(args())
}
