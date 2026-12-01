use super::*;

/// Stateless expiring HMAC-SHA256 token signer and verifier (`<payload_b64>.<exp_unix>.<sig_b64>`).
#[derive(Clone, Debug)]
pub struct SignedTokenCodec {
    /// Precomputed HMAC-SHA256 signing key.
    pub(crate) key: HmacSha256Key,
}
