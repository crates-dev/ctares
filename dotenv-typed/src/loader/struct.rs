/// Packed byte-range entry pointing into `EnvConfig`'s contiguous string arena.
#[derive(Clone, Copy, Debug)]
pub(crate) struct EnvEntry {
    /// Start byte offset of key inside `arena`.
    pub(crate) key_start: usize,
    /// End byte offset of key inside `arena`.
    pub(crate) key_end: usize,
    /// Start byte offset of value inside `arena`.
    pub(crate) val_start: usize,
    /// End byte offset of value inside `arena`.
    pub(crate) val_end: usize,
    /// Precomputed FNV-1a 64-bit hash of the key bytes.
    pub(crate) hash: u64,
}

/// Layered environment configuration source combining `.env` files, explicit overrides, and OS env vars.
#[derive(Clone, Debug, Default)]
pub struct EnvConfig {
    /// Contiguous UTF-8 storage holding all keys and values in one allocation.
    pub(crate) arena: String,
    /// Unique stored entries indexing into `arena`.
    pub(crate) entries: Vec<EnvEntry>,
    /// Power-of-two open-addressing hash index (`0` = empty, `idx + 1` = index in `entries`).
    pub(crate) buckets: Vec<u32>,
    /// Optional key prefix automatically prepended to lookups (e.g. `APP_`).
    pub(crate) prefix: String,
}
