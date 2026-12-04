use super::*;

/// An RFC 9562 time-ordered 128-bit UUIDv7 identifier.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct UuidV7 {
    /// Raw big-endian 128-bit UUID value.
    pub(crate) raw: u128,
}

/// Lock-free monotonic RFC 9562 UUIDv7 generator (`48-bit ts | ver=7 | 12-bit seq | var=10 | 62-bit rnd`).
#[derive(Debug)]
pub struct UuidV7Generator {
    /// Packed `(last_ms_48 << 12) | last_seq_12` atomic counter.
    pub(crate) state: AtomicU64,
    /// Immutable per-generator 64-bit entropy salt mixed with each unique `(ts, seq)` word.
    pub(crate) seed: u64,
}
