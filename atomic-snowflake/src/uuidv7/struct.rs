use super::*;

/// An RFC 9562 time-ordered 128-bit UUIDv7 identifier.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[repr(transparent)]
pub struct UuidV7 {
    /// Raw big-endian 128-bit UUID value.
    pub(crate) raw: u128,
}

/// Lock-free monotonic RFC 9562 UUIDv7 generator with contention-free per-thread batch leasing.
#[derive(Debug)]
pub struct UuidV7Generator {
    /// Immutable per-generator 64-bit entropy salt.
    pub(crate) seed: u64,
    /// Unique non-zero generator identity keying thread-local contention-free batch leases.
    pub(crate) instance_id: u64,
    /// Shared cache-line-isolated `(last_ms_48 << 12) | seq_12` atomic state.
    pub(crate) state: PaddedAtomicU64,
}
