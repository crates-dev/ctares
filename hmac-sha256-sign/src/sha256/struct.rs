use super::*;

/// Streaming FIPS 180-4 SHA-256 hasher with cloneable midstate for HMAC precomputation.
#[derive(Clone, Debug)]
pub struct Sha256 {
    /// Current 256-bit internal hash state words.
    pub(crate) state: [u32; 8],
    /// Partial 64-byte input block buffer.
    pub(crate) buffer: [u8; SHA256_BLOCK_LEN],
    /// Valid bytes currently buffered (`0..64`).
    pub(crate) buffer_len: usize,
    /// Total input length processed in bytes.
    pub(crate) total_bytes: u64,
}
