use super::*;

/// Packed byte-range entry pointing into `EnvConfig`'s contiguous string arena.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct EnvEntry {
    /// Start byte offset of key inside `arena`.
    pub(crate) key_start: u32,
    /// End byte offset of key inside `arena`.
    pub(crate) key_end: u32,
    /// Start byte offset of value inside `arena`.
    pub(crate) val_start: u32,
    /// End byte offset of value inside `arena`.
    pub(crate) val_end: u32,
}

/// Layered environment configuration source combining `.env` files, explicit overrides, and OS env vars.
#[derive(Clone, Debug, Default)]
pub struct EnvConfig {
    /// Contiguous UTF-8 storage holding all keys and values in one allocation.
    pub(crate) arena: String,
    /// Unique stored entries indexing into `arena`.
    pub(crate) entries: EntryStore,
    /// SIMD/SWAR tag table (`<= 32` entries) or power-of-two open-addressing heap hash index.
    pub(crate) buckets: BucketTable,
    /// Optional key prefix automatically prepended to lookups (e.g. `APP_`).
    pub(crate) prefix: KeyPrefix,
}
