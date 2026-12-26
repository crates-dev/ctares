use super::*;

/// Compact UTF-8 key storing short channel names inline to eliminate heap indirection on hot lookups.
#[derive(Clone, Debug)]
pub(crate) enum SmallKey {
    /// Inline UTF-8 byte buffer for keys up to `SMALL_KEY_CAP` bytes.
    Inline {
        /// Active byte length within `bytes`.
        len: u8,
        /// Inline UTF-8 payload bytes.
        bytes: [u8; SMALL_KEY_CAP],
    },
    /// Heap-allocated fallback for keys longer than `SMALL_KEY_CAP` bytes.
    Heap(String),
}
