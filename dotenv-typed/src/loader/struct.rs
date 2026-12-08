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

/// Compact entry list stored inline for up to 16 entries and spilled to heap above.
#[derive(Clone, Debug)]
pub(crate) struct EntryStore {
    /// Fixed-size inline entry buffer active while `heap` is empty.
    pub(crate) items: [EnvEntry; INLINE_ENTRY_CAP],
    /// Active inline entry count (`0..=16`) when `heap` is empty.
    pub(crate) inline_len: usize,
    /// Dynamically grown heap vector active once entry count exceeds 16.
    pub(crate) heap: Vec<EnvEntry>,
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
