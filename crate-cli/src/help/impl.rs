use super::*;

/// Static methods for [`HelpPrinter`].
impl HelpPrinter {
    /// Print help message
    pub fn print_help() {
        log::info!("crate [COMMAND] [OPTIONS]");
        log::info!("");
        log::info!("Commands:");
        log::info!(
            "  bump      Bump version (single crate, workspace root version, or all workspace members)"
        );
        log::info!(
            "  coverage  Run cargo llvm-cov unit test coverage with optional metric gates (alias: cov)"
        );
        log::info!(
            "  fmt       Format Rust, Markdown, YAML, JSON, TOML, and text files (VS Code Prettier-aligned)"
        );
        log::info!("  publish   Publish packages in [workspace.members] order");
        log::info!(
            "  sync      Sync [workspace.dependencies] versions/aliases to workspace.package.version"
        );
        log::info!("  -h, --help      Print this help message");
        log::info!("  -v, --version   Print version information");
        log::info!("");
        log::info!("Bump Options:");
        log::info!("  --patch         Bump patch version (0.1.0 -> 0.1.1) [default]");
        log::info!("  --minor         Bump minor version (0.1.0 -> 0.2.0)");
        log::info!("  --major         Bump major version (0.1.0 -> 1.0.0)");
        log::info!(
            "  --alpha         Add or bump alpha version (0.1.0 -> 0.1.0-alpha, 0.1.0-alpha -> 0.1.0-alpha.1)"
        );
        log::info!(
            "  --beta          Add or bump beta version (0.1.0 -> 0.1.0-beta, 0.1.0-alpha.2 -> 0.1.0-beta.1)"
        );
        log::info!(
            "  --rc            Add or bump rc version (0.1.0 -> 0.1.0-rc, 0.1.0-beta.1 -> 0.1.0-rc.1)"
        );
        log::info!("  --release       Remove pre-release identifier (0.1.0-alpha -> 0.1.0)");
        log::info!("  --manifest-path <PATH>  Path to Cargo.toml [default: Cargo.toml]");
        log::info!("");
        log::info!("Coverage Options (omitted metric thresholds are NOT gated by default):");
        log::info!(
            "  --line-threshold <PCT>           Minimum full line coverage [default: ungated]"
        );
        log::info!(
            "  --branch-threshold <PCT>         Minimum full branch coverage [default: ungated]"
        );
        log::info!(
            "  --region-threshold <PCT>         Minimum full region coverage [default: ungated]"
        );
        log::info!(
            "  --function-threshold <PCT>       Minimum full function coverage [default: ungated]"
        );
        log::info!(
            "  --instantiation-threshold <PCT>  Minimum full instantiation coverage [default: ungated]"
        );
        log::info!(
            "  --inc-line-threshold <PCT>       Minimum incremental line coverage [default: ungated]"
        );
        log::info!(
            "  --inc-branch-threshold <PCT>     Minimum incremental branch coverage [default: ungated]"
        );
        log::info!(
            "  --inc-region-threshold <PCT>     Minimum incremental region coverage [default: ungated]"
        );
        log::info!(
            "  --inc-function-threshold <PCT>   Minimum incremental function coverage [default: ungated]"
        );
        log::info!(
            "  --branch                         Enable nightly LLVM branch coverage collection"
        );
        log::info!(
            "  --base-ref <REF>                 Git base ref for incremental diff [default: HEAD]"
        );
        log::info!(
            "  --toolchain <NAME>               Rustup toolchain [auto: nightly for --branch]"
        );
        log::info!("  --target-dir <DIR>               Forwarded --target-dir for cargo llvm-cov");
        log::info!("  -p, --package <SPEC>             Package(s) to test (repeatable)");
        log::info!(
            "  --exclude <SPEC>                 Package/path prefix to exclude (repeatable)"
        );
        log::info!(
            "  --no-all-features                Do not pass --all-features to cargo llvm-cov"
        );
        log::info!("  --keep-profraw                   Forward --no-clean to cargo llvm-cov");
        log::info!(
            "  --show-missed [N]                Print up to N uncovered files [default: 50]"
        );
        log::info!("  --json-out <PATH>                Write structured JSON coverage report");
        log::info!(
            "  --raw-json-out <PATH>            Path to save raw cargo llvm-cov JSON export"
        );
        log::info!(
            "  --input-json <PATH>              Evaluate an existing cargo llvm-cov JSON export"
        );
        log::info!(
            "  --cargo-arg <ARG>                Extra cargo llvm-cov flag (unmatched flags forward too)"
        );
        log::info!(
            "  -- <TEST_ARGS>...                Passthrough arguments forwarded to test binaries"
        );
        log::info!("");
        log::info!("Fmt Options:");
        log::info!("  --check         Check formatting without making changes");
        log::info!("  --manifest-path <PATH>  Path to Cargo.toml");
        log::info!("");
        log::info!("Publish Options:");
        log::info!("  --manifest-path <PATH>  Path to workspace Cargo.toml [default: Cargo.toml]");
        log::info!("  --max-retries <N>       Maximum retry attempts per package [default: 8]");
        log::info!("");
        log::info!("Sync Options:");
        log::info!("  --manifest-path <PATH>  Path to workspace Cargo.toml [default: Cargo.toml]");
    }
}
