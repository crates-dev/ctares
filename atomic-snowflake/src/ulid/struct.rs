use super::*;

/// A 128-bit lexicographically sortable ULID (`48-bit ms timestamp | 80-bit entropy`).
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Ulid {
    /// Raw big-endian 128-bit ULID integer.
    pub(crate) raw: u128,
}

/// Cache-line-isolated atomic 64-bit word preventing cross-core false sharing.
#[derive(Debug)]
#[repr(align(128))]
pub(crate) struct PaddedAtomicU64 {
    /// Wrapped atomic counter.
    pub(crate) inner: AtomicU64,
}

/// Lock-free monotonic 128-bit ULID generator using atomic state and SplitMix64 entropy.
#[derive(Debug)]
pub struct UlidGenerator {
    /// Packed `(last_ms_48 << 16) | last_rand_hi_16` atomic word.
    pub(crate) hi_state: PaddedAtomicU64,
    /// Low 64 bits of the monotonic random suffix.
    pub(crate) lo_state: PaddedAtomicU64,
    /// Rolling SplitMix64 entropy seed.
    pub(crate) seed: AtomicU64,
}
