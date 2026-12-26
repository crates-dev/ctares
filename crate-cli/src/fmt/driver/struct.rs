use super::*;

/// Structured summary returned by unified workspace text formatting.
#[derive(Clone, Data, Debug, Default, Eq, New, PartialEq)]
pub struct UnifiedFmtReport {
    /// Total number of supported text files scanned.
    #[get(type(copy))]
    #[set(pub(crate))]
    #[get_mut(skip)]
    pub(crate) files_scanned: usize,
    /// Number of files modified (or needing modification in `--check` mode).
    #[get(type(copy))]
    #[set(pub(crate))]
    #[get_mut(skip)]
    pub(crate) files_formatted: usize,
    /// Whether formatting ran in check-only mode.
    #[get(type(copy))]
    #[set(pub(crate))]
    #[get_mut(skip)]
    pub(crate) check_mode: bool,
    /// Relative or display paths of files that were changed or failed `--check`.
    #[set(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) changed_files: Vec<String>,
}

/// Single parsed rule from a workspace-root `.prettierignore` file.
#[derive(Clone, Debug, Eq, Getter, New, PartialEq)]
pub(crate) struct PrettierIgnoreRule {
    /// Raw normalized glob pattern (with leading `!`/`/` and trailing `/` stripped).
    #[get(pub(crate))]
    pub(crate) pattern: String,
    /// Whether this rule negates (`!`) an earlier ignore match.
    #[get(pub(crate), type(copy))]
    pub(crate) negated: bool,
    /// Whether this rule applies only to directories (trailing `/`).
    #[get(pub(crate), type(copy))]
    pub(crate) dir_only: bool,
    /// Whether this rule matches against the full relative path rather than a single segment.
    #[get(pub(crate), type(copy))]
    pub(crate) anchored: bool,
}

/// Spawned parallel `rustfmt` shard processes awaiting completion.
pub(crate) struct RustfmtPendingRun {
    /// Resolved `rustfmt` executable path used for diagnostic re-runs.
    pub(crate) rustfmt_bin: PathBuf,
    /// Whether `--check` mode was requested.
    pub(crate) check: bool,
    /// Per-edition `(edition, shards, spawned_children)` batches.
    pub(crate) editions: Vec<RustfmtEditionBatch>,
}

/// Fast-scanned package Rust target metadata extracted without building a TOML DOM.
pub(crate) struct FastPackageRustTargets {
    /// Resolved package Rust edition (`"2024"`, `"2021"`, `"2015"`, etc.).
    pub(crate) edition: String,
    /// Explicit `[package].build` script relative path, if declared.
    pub(crate) custom_build: Option<String>,
    /// Explicit `path = "..."` entries declared in `[lib]`, `[[bin]]`, `[[test]]`, `[[bench]]`, or `[[example]]`.
    pub(crate) extra_paths: Vec<String>,
}

/// Namespace for unified workspace text and Rust formatting.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct WorkspaceFormatter;
