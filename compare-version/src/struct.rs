/// Represents a semantic version with packed `(major, minor)`, `patch`, and pre-release components.
///
/// Follows semantic versioning specification (SemVer).
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct Version<'a> {
    /// Packed `(major << 32) | minor` for single-register 64-bit ordering.
    pub(crate) maj_min: u64,
    /// Patch component.
    pub(crate) patch: u32,
    /// Optional pre-release identifier.
    pub(crate) pre_release: Option<&'a str>,
}

/// Utility for comparing version strings.
///
/// Provides methods for version comparison and range matching.
#[derive(Clone, Copy, Debug, Default)]
pub struct CompareVersion;
