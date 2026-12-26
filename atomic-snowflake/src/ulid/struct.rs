use super::*;

/// A 128-bit lexicographically sortable ULID (`48-bit ms timestamp | 80-bit entropy`).
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[repr(transparent)]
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

/// Lock-free monotonic 128-bit ULID generator with contention-free per-thread batch leasing.
#[derive(Debug)]
pub struct UlidGenerator {
    /// Immutable per-generator 64-bit entropy salt.
    pub(crate) seed: u64,
    /// Unique non-zero generator identity keying thread-local contention-free batch leases.
    pub(crate) instance_id: u64,
    /// Shared cache-line-isolated `(last_ms_48 << 16) | hi_seq_16` atomic state.
    pub(crate) state: PaddedAtomicU64,
}
