use super::*;

/// Small-buffer-optimized binary response storing short datagrams inline inside the `Box<dyn ResponseTrait>` allocation.
#[derive(Clone, Debug)]
pub(crate) enum InlineResponse {
    /// Inline byte payload for responses up to `INLINE_RESPONSE_CAP` bytes.
    Inline {
        /// Active byte length within `buf`.
        len: u8,
        /// Inline response byte buffer.
        buf: [u8; INLINE_RESPONSE_CAP],
    },
    /// Heap-backed fallback for responses larger than `INLINE_RESPONSE_CAP` bytes.
    Heap(Vec<u8>),
}
