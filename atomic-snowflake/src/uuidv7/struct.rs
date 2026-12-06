use super::*;

/// An RFC 9562 time-ordered 128-bit UUIDv7 identifier.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct UuidV7 {
    /// Raw big-endian 128-bit UUID value.
    pub(crate) raw: u128,
}

/// Lock-free monotonic RFC 9562 UUIDv7 generator with zero-RMW owner lane and disjoint shared lane.
#[derive(Debug)]
pub struct UuidV7Generator {
    /// Immutable per-generator 64-bit entropy salt.
    pub(crate) seed: u64,
    /// Non-zero thread token owning `owner_state` (`0` = unclaimed).
    pub(crate) owner_tid: AtomicU64,
    /// Owner-thread `(last_ms_48 << 12) | seq_12` updated via `Relaxed` load/store.
    pub(crate) owner_state: AtomicU64,
    /// Shared non-owner `(last_ms_48 << 12) | seq_12` atomic state (`rand_b` bit 61 = `1`).
    pub(crate) state: PaddedAtomicU64,
}
