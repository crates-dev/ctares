/// Manifest file name every Cargo package root is looked up under.
pub const CARGO_TOML: &str = "Cargo.toml";

/// `[workspace]` table key in a Cargo manifest.
pub(crate) const TOML_WORKSPACE: &str = "workspace";

/// `[package]` table key in a Cargo manifest.
pub(crate) const TOML_PACKAGE: &str = "package";

/// `[package].version` key in a Cargo manifest.
pub(crate) const TOML_VERSION: &str = "version";

/// `[package].name` key in a Cargo manifest.
pub(crate) const TOML_NAME: &str = "name";

/// `[workspace.members]` array key in a Cargo manifest.
pub(crate) const TOML_MEMBERS: &str = "members";

/// `[package].publish` key in a Cargo manifest.
pub(crate) const TOML_PUBLISH_KEY: &str = "publish";

/// `[dependencies]` table key in a Cargo manifest.
pub(crate) const TOML_DEPENDENCIES: &str = "dependencies";

/// `[dev-dependencies]` table key in a Cargo manifest.
pub(crate) const TOML_DEV_DEPENDENCIES: &str = "dev-dependencies";

/// `[build-dependencies]` table key in a Cargo manifest.
pub(crate) const TOML_BUILD_DEPENDENCIES: &str = "build-dependencies";

/// `[target]` table key in a Cargo manifest.
pub(crate) const TOML_TARGET: &str = "target";

/// `path` key of a local dependency entry in a Cargo manifest.
pub(crate) const TOML_PATH: &str = "path";

/// `edition` key in a Cargo package or workspace package table.
pub(crate) const TOML_EDITION: &str = "edition";

/// `build` script path key in a Cargo package table.
pub(crate) const TOML_BUILD: &str = "build";

/// `[lib]` target table key in a Cargo manifest.
pub(crate) const TOML_LIB: &str = "lib";

/// `[[bin]]` target array key in a Cargo manifest.
pub(crate) const TOML_BIN: &str = "bin";

/// `[[test]]` target array key in a Cargo manifest.
pub(crate) const TOML_TEST: &str = "test";

/// `[[bench]]` target array key in a Cargo manifest.
pub(crate) const TOML_BENCH: &str = "bench";

/// `[[example]]` target array key in a Cargo manifest.
pub(crate) const TOML_EXAMPLE: &str = "example";

/// Cargo manifest target array keys whose explicit `path` entries are formatted alongside auto-discovered files.
pub(crate) const CARGO_ARRAY_TARGET_KEYS: &[&str] =
    &[TOML_BIN, TOML_TEST, TOML_BENCH, TOML_EXAMPLE];

/// `[workspace]` section header literal.
pub(crate) const TOML_SEC_WORKSPACE: &str = "[workspace]";

/// `[workspace.package]` section header literal.
pub(crate) const TOML_SEC_WORKSPACE_PKG: &str = "[workspace.package]";

/// `[workspace.dependencies]` section header literal.
pub(crate) const TOML_SEC_WORKSPACE_DEPS: &str = "[workspace.dependencies]";

/// Prefix for `[workspace.dependencies.*]` subtable headers.
pub(crate) const TOML_PREFIX_WORKSPACE_DEPS_SUB: &str = "[workspace.dependencies.";

/// `[package]` section header literal.
pub(crate) const TOML_SEC_PACKAGE: &str = "[package]";

/// `[dependencies]` section header literal.
pub(crate) const TOML_SEC_DEPS: &str = "[dependencies]";

/// `[build-dependencies]` section header literal.
pub(crate) const TOML_SEC_BUILD_DEPS: &str = "[build-dependencies]";

/// `[dev-dependencies]` section header literal.
pub(crate) const TOML_SEC_DEV_DEPS: &str = "[dev-dependencies]";

/// Prefix for `[package.*]` subtable headers.
pub(crate) const TOML_PREFIX_PACKAGE_SUB: &str = "[package.";

/// Prefix for `[dependencies.*]` subtable headers.
pub(crate) const TOML_PREFIX_DEPS_SUB: &str = "[dependencies.";

/// Prefix for `[build-dependencies.*]` subtable headers.
pub(crate) const TOML_PREFIX_BUILD_DEPS_SUB: &str = "[build-dependencies.";

/// Prefix for `[dev-dependencies.*]` subtable headers.
pub(crate) const TOML_PREFIX_DEV_DEPS_SUB: &str = "[dev-dependencies.";

/// Prefix for `[target.*]` platform-specific dependency section headers.
pub(crate) const TOML_PREFIX_TARGET_SUB: &str = "[target.";

/// TOML triple double-quote delimiter triggering full parser fallback.
pub(crate) const TOML_TRIPLE_DQUOTE: &str = "\"\"\"";

/// TOML triple single-quote delimiter triggering full parser fallback.
pub(crate) const TOML_TRIPLE_SQUOTE: &str = "'''";

/// TOML boolean `true` literal.
pub(crate) const TOML_TRUE: &str = "true";

/// TOML boolean `false` literal.
pub(crate) const TOML_FALSE: &str = "false";

/// TOML dotted workspace inheritance suffix `.workspace`.
pub(crate) const TOML_DOT_WORKSPACE: &str = ".workspace";

/// `[lib]` section header literal.
pub(crate) const TOML_SEC_LIB: &str = "[lib]";

/// `[[bin]]` array-of-tables header literal.
pub(crate) const TOML_SEC_BIN: &str = "[[bin]]";

/// `[[test]]` array-of-tables header literal.
pub(crate) const TOML_SEC_TEST: &str = "[[test]]";

/// `[[bench]]` array-of-tables header literal.
pub(crate) const TOML_SEC_BENCH: &str = "[[bench]]";

/// `[[example]]` array-of-tables header literal.
pub(crate) const TOML_SEC_EXAMPLE: &str = "[[example]]";

/// TOML dotted workspace inheritance assignment `.workspace = true`.
pub(crate) const TOML_DOT_WORKSPACE_TRUE: &str = ".workspace = true";
