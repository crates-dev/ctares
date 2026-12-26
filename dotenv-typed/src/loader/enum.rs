use super::*;

/// Compact entry list stored inline for up to 12 entries and spilled to heap above.
#[derive(Clone, Debug)]
pub(crate) enum EntryStore {
    /// Fixed-size inline entry buffer active up to 12 entries without heap allocation.
    Inline {
        /// Inline entry slots (`0..len` valid).
        items: [EnvEntry; INLINE_ENTRY_CAP],
        /// Active inline entry count (`0..=12`).
        len: usize,
    },
    /// Dynamically grown heap vector active above 12 entries (avoids zero-initializing inline buffer).
    Heap(Vec<EnvEntry>),
}

/// Compact lookup index using 16-way SIMD/SWAR tag scan up to 32 entries and open-addressing heap table above.
#[derive(Clone, Debug)]
pub(crate) enum BucketTable {
    /// Zero-allocation 32-byte fingerprint array (`0` = empty, `tag | 0x80` = occupied) for `<= 32` entries.
    InlineTags([u8; INLINE_TAG_CAP]),
    /// Dynamically grown power-of-two open-addressing heap hash table (`0` = empty, `idx + 1` = entry).
    Heap(Vec<u32>),
}

/// Small-string-optimized prefix storage avoiding retained heap buffers for prefixes up to 24 bytes.
#[derive(Clone, Debug)]
pub(crate) enum KeyPrefix {
    /// Inline UTF-8 bytes (`buf[..len as usize]`) for short prefixes.
    Inline {
        /// Raw UTF-8 prefix bytes.
        buf: [u8; INLINE_PREFIX_CAP],
        /// Valid prefix length in bytes (`0..=24`).
        len: u8,
    },
    /// Heap-allocated fallback for prefixes longer than 24 bytes.
    Heap(String),
}
