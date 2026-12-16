use super::*;

#[test]
fn test_args_default_values() {
    let args: Args = Args::new(CommandType::Help, false, None, None, 8);
    assert!(!args.get_check());
    assert_eq!(args.get_max_retries(), 8);
    assert!(args.try_get_manifest_path().is_none());
    assert!(args.try_get_bump_type().is_none());
}

#[test]
fn test_args_with_values() {
    let args: Args = Args::new(
        CommandType::Bump,
        true,
        Some("./test/Cargo.toml".to_string()),
        Some(BumpVersionType::Minor),
        5,
    );
    assert!(args.get_check());
    assert_eq!(args.get_max_retries(), 5);
    assert_eq!(
        args.try_get_manifest_path().as_deref(),
        Some("./test/Cargo.toml")
    );
    assert_eq!(args.try_get_bump_type(), &Some(BumpVersionType::Minor));
}

#[test]
fn test_command_type_enum_values() {
    let _: CommandType = CommandType::Fmt;
    let _: CommandType = CommandType::Bump;
    let _: CommandType = CommandType::Publish;
    let _: CommandType = CommandType::Sync;
    let _: CommandType = CommandType::Help;
    let _: CommandType = CommandType::Version;
}

#[test]
fn test_args_clone() {
    let args: Args = Args::new(
        CommandType::Bump,
        true,
        Some("./test/Cargo.toml".to_string()),
        Some(BumpVersionType::Minor),
        5,
    );
    let cloned: Args = args.clone();
    assert_eq!(cloned.get_check(), args.get_check());
    assert_eq!(cloned.get_max_retries(), args.get_max_retries());
    assert_eq!(cloned.try_get_manifest_path(), args.try_get_manifest_path());
    assert_eq!(cloned.try_get_bump_type(), args.try_get_bump_type());
}

#[test]
fn test_parse_args_from_all_commands_flags_and_edge_cases() {
    let help_short: Args = Args::parse_args_from(["crate", "-h"]);
    assert_eq!(help_short.get_command(), CommandType::Help);
    let help_long: Args = Args::parse_args_from(["crate", "--help"]);
    assert_eq!(help_long.get_command(), CommandType::Help);
    let ver_short: Args = Args::parse_args_from(["crate", "-v"]);
    assert_eq!(ver_short.get_command(), CommandType::Version);
    let ver_long: Args = Args::parse_args_from(["crate", "--version"]);
    assert_eq!(ver_long.get_command(), CommandType::Version);
    let fmt_args: Args = Args::parse_args_from([
        "crate",
        "fmt",
        "--check",
        "-v",
        "--version",
        "--manifest-path=Cargo.toml",
        "--manifest-path-extra",
        "--unknown-flag",
    ]);
    assert_eq!(fmt_args.get_command(), CommandType::Fmt);
    assert!(fmt_args.get_check());
    assert_eq!(
        fmt_args.try_get_manifest_path().as_deref(),
        Some("Cargo.toml")
    );
    let bump_flags: [(&str, BumpVersionType); 7] = [
        ("--patch", BumpVersionType::Patch),
        ("--minor", BumpVersionType::Minor),
        ("--major", BumpVersionType::Major),
        ("--release", BumpVersionType::Release),
        ("--alpha", BumpVersionType::Alpha),
        ("--beta", BumpVersionType::Beta),
        ("--rc", BumpVersionType::Rc),
    ];
    for (flag, expected) in bump_flags {
        let parsed: Args = Args::parse_args_from(["crate", "bump", flag]);
        assert_eq!(parsed.get_command(), CommandType::Bump);
        assert_eq!(parsed.try_get_bump_type(), &Some(expected));
    }
    let pub_args: Args = Args::parse_args_from(["crate", "publish", "--max-retries", "3"]);
    assert_eq!(pub_args.get_command(), CommandType::Publish);
    assert_eq!(pub_args.get_max_retries(), 3);
    let pub_bad_retries: Args =
        Args::parse_args_from(["crate", "publish", "--max-retries=notanumber"]);
    assert_eq!(pub_bad_retries.get_max_retries(), 8);
    let sync_args: Args = Args::parse_args_from(["crate", "sync", "--manifest-path"]);
    assert_eq!(sync_args.get_command(), CommandType::Sync);
    assert!(sync_args.try_get_manifest_path().is_none());
    let unknown_default: Args = Args::parse_args_from(["crate", "not-a-command"]);
    assert_eq!(unknown_default.get_command(), CommandType::Help);
    let cov_invalid_nums: Args = Args::parse_args_from([
        "crate",
        "coverage",
        "--line-threshold=bad",
        "--branch-threshold=bad",
        "--region-threshold=bad",
        "--function-threshold=bad",
        "--instantiation-threshold=bad",
        "--inc-line-threshold=bad",
        "--inc-branch-threshold=bad",
        "--inc-region-threshold=bad",
        "--inc-function-threshold=bad",
        "--show-missed=bad",
        "--show-missed-extra",
        "--show-missed",
        "--not-a-num",
        "-p",
    ]);
    assert_eq!(cov_invalid_nums.get_command(), CommandType::Coverage);
    assert_eq!(
        cov_invalid_nums.get_coverage().try_get_show_missed(),
        Some(DEFAULT_SHOW_MISSED_FILES)
    );
    assert!(cov_invalid_nums.get_coverage().get_packages().is_empty());
    assert!(
        cov_invalid_nums
            .get_coverage()
            .get_cargo_args()
            .contains(&"--show-missed-extra".to_owned())
    );
}
