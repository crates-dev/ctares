use super::*;

/// Precomputed-midstate HMAC-SHA256 key avoiding per-message ipad/opad block compression.
#[derive(Clone, Debug)]
pub struct HmacSha256Key {
    /// Pre-compressed inner `SHA256(key ^ ipad)` midstate.
    pub(crate) inner_midstate: Sha256,
    /// Pre-compressed outer `SHA256(key ^ opad)` midstate.
    pub(crate) outer_midstate: Sha256,
}
