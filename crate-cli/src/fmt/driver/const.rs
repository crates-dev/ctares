/// Directory names skipped during recursive workspace text formatting.
pub(crate) const FMT_SKIP_DIRS: &[&str] = &[
    ".git",
    ".worktrees",
    ".codegraph",
    ".cache",
    "target",
    "node_modules",
    "dist",
    "tmp",
    "results",
    "results2",
    "data",
    "logs",
    "uploads",
    "debug",
    "pkg",
];

/// Workspace ignore filename honored alongside `FMT_SKIP_DIRS` (matching VS Code Prettier).
pub(crate) const FMT_PRETTIER_IGNORE_FILE: &str = ".prettierignore";

/// File extension for Rust source files.
pub(crate) const FMT_EXT_RUST: &str = "rs";

/// File extensions formatted as Markdown (VS Code Prettier 3.7.4).
pub(crate) const FMT_EXT_MARKDOWN: &[&str] = &["md", "markdown", "mdx"];

/// File extensions formatted as YAML (VS Code Prettier 3.7.4).
pub(crate) const FMT_EXT_YAML: &[&str] = &["yml", "yaml"];

/// Exact filenames formatted via Prettier's YAML/JSON auto-detecting RC parser.
pub(crate) const FMT_NAME_YAML: &[&str] = &[".prettierrc"];

/// Exact filename for `composer.json` (`json-stringify` fast check).
pub(crate) const FMT_NAME_COMPOSER_JSON: &str = "composer.json";

/// Exact filename for git `commit-msg` hook (`PlainText` fast check).
pub(crate) const FMT_NAME_COMMIT_MSG: &str = "commit-msg";

/// Exact filename for git `pre-commit` hook (`PlainText` fast check).
pub(crate) const FMT_NAME_PRE_COMMIT: &str = "pre-commit";

/// Exact filename for git `pre-push` hook (`PlainText` fast check).
pub(crate) const FMT_NAME_PRE_PUSH: &str = "pre-push";

/// Exact filenames formatted with Prettier's `json-stringify` parser.
pub(crate) const FMT_NAME_JSON_STRINGIFY: &[&str] =
    &["package.json", "package-lock.json", "composer.json"];

/// File extensions formatted with Prettier's `json` parser.
pub(crate) const FMT_EXT_JSON: &[&str] = &["json"];

/// File extensions formatted with Prettier's `jsonc` parser.
pub(crate) const FMT_EXT_JSONC: &[&str] = &["jsonc", "cjson"];

/// File extensions formatted as TOML (VS Code `tamasfe.even-better-toml` / Taplo 0.7.0).
pub(crate) const FMT_EXT_TOML: &[&str] = &["toml"];

/// File extensions formatted as JavaScript (VS Code Prettier 3.7.4).
pub(crate) const FMT_EXT_JAVASCRIPT: &[&str] = &["js", "mjs", "cjs", "wxs"];

/// File extensions formatted as TypeScript (VS Code Prettier 3.7.4).
pub(crate) const FMT_EXT_TYPESCRIPT: &[&str] = &["ts", "mts", "cts"];

/// File extensions formatted as TypeScript JSX (VS Code Prettier 3.7.4).
pub(crate) const FMT_EXT_TSX: &[&str] = &["tsx"];

/// File extensions formatted as CSS (VS Code Prettier 3.7.4).
pub(crate) const FMT_EXT_CSS: &[&str] = &["css", "wxss"];

/// File extensions formatted as SCSS (VS Code Prettier 3.7.4).
pub(crate) const FMT_EXT_SCSS: &[&str] = &["scss"];

/// File extensions formatted as Less (VS Code Prettier 3.7.4).
pub(crate) const FMT_EXT_LESS: &[&str] = &["less"];

/// File extensions formatted as HTML (VS Code Prettier 3.7.4).
pub(crate) const FMT_EXT_HTML: &[&str] = &["html", "htm"];

/// File extensions formatted as Vue SFC (VS Code Prettier 3.7.4).
pub(crate) const FMT_EXT_VUE: &[&str] = &["vue"];

/// File extensions classified as plain UTF-8 text (VS Code save no-op).
pub(crate) const FMT_EXT_PLAIN_TEXT: &[&str] = &[
    "sh",
    "bash",
    "zsh",
    "txt",
    "mk",
    "dockerfile",
    "env",
    "gitignore",
    "dockerignore",
    "editorconfig",
    "conf",
    "cfg",
    "ini",
    "properties",
    "xml",
    "svg",
];

/// Exact filenames classified as plain text with significant leading tabs (VS Code save no-op).
pub(crate) const FMT_NAME_PRESERVE_TABS: &[&str] = &["Makefile", "makefile", ".gitattributes"];

/// Exact extensionless or dotfile names classified as plain text (VS Code save no-op).
pub(crate) const FMT_NAME_PLAIN_TEXT: &[&str] = &[
    "Dockerfile",
    "LICENSE",
    ".gitignore",
    ".dockerignore",
    ".npmignore",
    ".prettierignore",
    ".eslintignore",
    ".vscodeignore",
    ".editorconfig",
    ".gitconfig",
    ".npmrc",
    ".env",
    ".env.example",
    ".bashrc",
    ".zshrc",
    "pre-commit",
    "commit-msg",
    "pre-push",
];

/// Filename prefix matching multi-dot Dockerfile variants (`Dockerfile.dev`, `Dockerfile.perf`).
pub(crate) const FMT_PREFIX_DOCKERFILE: &str = "Dockerfile.";

/// Filename prefix matching multi-dot environment files (`.env.local`, `.env.production`).
pub(crate) const FMT_PREFIX_DOTENV: &str = ".env.";

/// Error message emitted when `--check` detects unformatted text files.
pub(crate) const ERROR_TEXT_FMT_CHECK_FAILED: &str = "unformatted text files detected";

/// Maximum byte length of a file extension supported by `detect_format_kind`.
pub(crate) const FMT_EXT_MAX_LEN: usize = 16;

/// Minimum file count before `format_workspace_text_files` fans work across worker threads.
pub(crate) const FMT_PARALLEL_THRESHOLD: usize = 4;

/// Target files per worker thread to balance thread spawn overhead against multi-core throughput.
pub(crate) const FMT_FILES_PER_WORKER: usize = 4;

/// Leading dot byte for dotfile filename dispatch.
pub(crate) const FMT_BYTE_DOT: u8 = b'.';

/// Leading uppercase `D` byte for `Dockerfile*` filename dispatch.
pub(crate) const FMT_BYTE_UPPER_D: u8 = b'D';

/// Leading uppercase `L` byte for `LICENSE` filename dispatch.
pub(crate) const FMT_BYTE_UPPER_L: u8 = b'L';

/// Leading uppercase `M` byte for `Makefile` filename dispatch.
pub(crate) const FMT_BYTE_UPPER_M: u8 = b'M';

/// Lowercase ASCII `c` byte for filename and extension dispatch.
pub(crate) const FMT_BYTE_LOWER_C: u8 = b'c';

/// Lowercase ASCII `h` byte for extension dispatch.
pub(crate) const FMT_BYTE_LOWER_H: u8 = b'h';

/// Lowercase ASCII `j` byte for extension dispatch.
pub(crate) const FMT_BYTE_LOWER_J: u8 = b'j';

/// Lowercase ASCII `l` byte for extension dispatch.
pub(crate) const FMT_BYTE_LOWER_L: u8 = b'l';

/// Lowercase ASCII `m` byte for filename and extension dispatch.
pub(crate) const FMT_BYTE_LOWER_M: u8 = b'm';

/// Lowercase ASCII `p` byte for filename and extension dispatch.
pub(crate) const FMT_BYTE_LOWER_P: u8 = b'p';

/// Lowercase ASCII `r` byte for extension dispatch.
pub(crate) const FMT_BYTE_LOWER_R: u8 = b'r';

/// Lowercase ASCII `s` byte for extension dispatch.
pub(crate) const FMT_BYTE_LOWER_S: u8 = b's';

/// Lowercase ASCII `t` byte for extension dispatch.
pub(crate) const FMT_BYTE_LOWER_T: u8 = b't';

/// Lowercase ASCII `v` byte for extension dispatch.
pub(crate) const FMT_BYTE_LOWER_V: u8 = b'v';

/// Lowercase ASCII `w` byte for extension dispatch.
pub(crate) const FMT_BYTE_LOWER_W: u8 = b'w';

/// Lowercase ASCII `y` byte for extension dispatch.
pub(crate) const FMT_BYTE_LOWER_Y: u8 = b'y';

/// First bytes of extensions that can only map to `FileFormatKind::PlainText`.
pub(crate) const FMT_PLAIN_TEXT_ONLY_FIRST_BYTES: &[u8] = b"bdegipxz";

/// Path separator byte used in glob matching.
pub(crate) const FMT_GLOB_SLASH: u8 = b'/';

/// Wildcard star byte used in glob matching.
pub(crate) const FMT_GLOB_STAR: u8 = b'*';

/// Single-character wildcard question byte used in glob matching.
pub(crate) const FMT_GLOB_QUESTION: u8 = b'?';

/// ASCII closing parenthesis byte (`)`) delimiting `#[derive(...)]` trait lists.
pub(crate) const FMT_BYTE_RPAREN: u8 = b')';

/// ASCII closing bracket byte (`]`) delimiting `#[derive(...)]` attributes.
pub(crate) const FMT_BYTE_RBRACKET: u8 = b']';

/// ASCII line feed byte (`\n`) for scanning source lines.
pub(crate) const FMT_BYTE_LF: u8 = b'\n';

/// ASCII carriage return byte (`\r`) for trimming CRLF line endings.
pub(crate) const FMT_BYTE_CR: u8 = b'\r';

/// `--edition` flag passed directly to sharded `rustfmt` workers.
pub(crate) const RUSTFMT_FLAG_EDITION: &str = "--edition";

/// `--config` flag passed directly to sharded `rustfmt` workers.
pub(crate) const RUSTFMT_FLAG_CONFIG: &str = "--config";

/// `skip_children=true` config option letting each parallel `rustfmt` worker format disjoint `.rs` files.
pub(crate) const RUSTFMT_CONFIG_SKIP_CHILDREN: &str = "skip_children=true";

/// Default Rust edition used when `[package].edition = { workspace = true }` has no workspace edition.
pub(crate) const RUSTFMT_DEFAULT_EDITION: &str = "2021";

/// Legacy Rust edition used by Cargo when `[package].edition` is omitted.
pub(crate) const RUSTFMT_LEGACY_EDITION: &str = "2015";

/// Default Cargo build script filename.
pub(crate) const CARGO_BUILD_RS: &str = "build.rs";

/// Standard Cargo package source directories scanned for `.rs` files.
pub(crate) const CARGO_TARGET_DIRS: &[&str] = &["src", "tests", "benches", "examples"];

/// File suffix identifying Rust source files.
pub(crate) const FMT_RUST_SUFFIX: &str = ".rs";

/// Canonical comma-space byte separator inside `#[derive(...)]` lists.
pub(crate) const FMT_DERIVE_SEP_BYTES: &[u8] = b", ";

/// Environment variable overriding the active rustup toolchain.
pub(crate) const ENV_RUSTUP_TOOLCHAIN: &str = "RUSTUP_TOOLCHAIN";

/// Cargo home directory name used to detect rustup proxy shims under `.cargo/bin`.
pub(crate) const CARGO_DIR_NAME: &str = ".cargo";

/// Rustup home directory name sibling to `.cargo`.
pub(crate) const RUSTUP_DIR_NAME: &str = ".rustup";

/// Subdirectory name holding toolchain binaries.
pub(crate) const RUSTUP_BIN_DIR: &str = "bin";

/// Subdirectory name holding installed rustup toolchains.
pub(crate) const RUSTUP_TOOLCHAINS_DIR: &str = "toolchains";

/// Rustup configuration filename declaring `default_toolchain` and `[overrides]`.
pub(crate) const RUSTUP_SETTINGS_FILE: &str = "settings.toml";

/// Key name in rustup `settings.toml` specifying the default toolchain.
pub(crate) const RUSTUP_DEFAULT_TOOLCHAIN_KEY: &str = "default_toolchain";

/// Section header in rustup `settings.toml` listing per-directory toolchain overrides.
pub(crate) const RUSTUP_OVERRIDES_HEADER: &str = "[overrides]";

/// Legacy directory-level rustup toolchain pin filename.
pub(crate) const RUST_TOOLCHAIN_FILE: &str = "rust-toolchain";

/// TOML directory-level rustup toolchain pin filename.
pub(crate) const RUST_TOOLCHAIN_TOML_FILE: &str = "rust-toolchain.toml";

/// Per-file LPT scheduling weight bias in bytes modeling `rustfmt` per-file open and parse overhead.
pub(crate) const RUSTFMT_FILE_WEIGHT_BIAS: u64 = 4_096;
