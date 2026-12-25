use super::*;

/// Precomputed-midstate HMAC-SHA256 key avoiding per-message ipad/opad block compression.
#[derive(Clone, Debug)]
pub struct HmacSha256Key {
    /// Pre-compressed inner `SHA256(key ^ ipad)` 8-word state.
    pub(crate) inner_state: [u32; 8],
    /// Pre-compressed outer `SHA256(key ^ opad)` 8-word state.
    pub(crate) outer_state: [u32; 8],
}

/// Streaming incremental HMAC-SHA256 signer and verifier backed by a precomputed key midstate.
#[derive(Clone, Debug)]
pub struct HmacSha256 {
    /// Incremental inner SHA-256 hasher initialized from `key ^ ipad`.
    pub(crate) inner: Sha256,
    /// Pre-compressed outer `SHA256(key ^ opad)` 8-word state.
    pub(crate) outer_state: [u32; 8],
}
