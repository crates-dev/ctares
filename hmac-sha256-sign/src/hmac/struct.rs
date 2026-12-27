use super::*;

/// Precomputed-midstate HMAC-SHA256 key avoiding per-message ipad/opad block compression.
#[derive(Clone, Debug)]
pub struct HmacSha256Key {
    /// Pre-compressed inner `SHA256(key ^ ipad)` 8-word state.
    pub(crate) inner_state: [u32; 8],
    /// Pre-compressed outer `SHA256(key ^ opad)` 8-word state.
    pub(crate) outer_state: [u32; 8],
}

/// Per-lane state for the 4-slot work-stealing multi-buffer ARMv8 SHA-2 batch HMAC engine.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[derive(Clone, Copy)]
pub(crate) struct HmacSha256Slot {
    /// Output index relative to the current batch slice.
    pub(crate) item_idx: usize,
    /// Pointer to raw message payload bytes.
    pub(crate) msg_ptr: *const u8,
    /// Byte length of the message payload.
    pub(crate) msg_len: usize,
    /// Next 64-byte inner block index to compress.
    pub(crate) blk_idx: usize,
    /// Number of full 64-byte inner blocks (`msg_len >> 6`).
    pub(crate) full_blocks: usize,
    /// Pipeline stage (`0` inactive, `1` inner/tail, `2` extra length pad, `3` outer, `4` ready).
    pub(crate) stage: u8,
}

/// Streaming incremental HMAC-SHA256 signer and verifier backed by a precomputed key midstate.
#[derive(Clone, Debug)]
pub struct HmacSha256 {
    /// Incremental inner SHA-256 hasher initialized from `key ^ ipad`.
    pub(crate) inner: Sha256,
    /// Pre-compressed outer `SHA256(key ^ opad)` 8-word state.
    pub(crate) outer_state: [u32; 8],
}
