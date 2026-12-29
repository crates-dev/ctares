use super::*;

/// Result of a sync operation: which entries were rewritten.
#[derive(Clone, Debug, Eq, Getter, New, PartialEq)]
pub struct SyncReport {
    /// Workspace version that was applied to every member entry.
    pub(crate) workspace_version: String,
    /// Pair of (old dep LHS, new dep LHS) for entries whose dep alias
    /// was renamed to match the member's actual `[package].name`.
    pub(crate) renamed_entries: Vec<(String, String)>,
    /// Pair of (member path, new dep LHS) for entries whose version
    /// literal was rewritten to `workspace_version`.
    pub(crate) versioned_entries: Vec<(String, String)>,
    /// `true` if the workspace Cargo.toml was mutated by this run.
    #[get(type(copy))]
    pub(crate) file_changed: bool,
}

/// Namespace for Cargo workspace dependency synchronization.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SyncRunner;

/// Fast-scanned workspace root metadata extracted without building a TOML DOM.
pub(crate) struct FastWorkspaceRoot {
    /// Root version from `[workspace.package].version` or `[package].version`.
    pub(crate) workspace_version: Option<String>,
    /// Workspace default edition from `[workspace.package].edition`, if defined.
    pub(crate) workspace_edition: Option<String>,
    /// Declared `[workspace.members]` entries in order.
    pub(crate) members: Vec<String>,
    /// Whether any `[workspace]` table header appeared in the manifest.
    pub(crate) saw_workspace: bool,
    /// Whether `[workspace.members]` was present in the manifest.
    pub(crate) saw_members: bool,
    /// Whether the root manifest also declares `[package]`.
    pub(crate) has_root_package: bool,
    /// Indexed `[workspace.dependencies]` entries keyed by `path` -> `(alias, optional_version)`.
    pub(crate) dep_index: HashMap<String, (String, Option<String>)>,
}
