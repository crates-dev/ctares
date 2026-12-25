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

/// Lock-free monotonic 128-bit ULID generator with zero-RMW single-owner lane and shared fallback.
#[derive(Debug)]
pub struct UlidGenerator {
    /// Non-zero thread token owning exclusive write access to `owner_hi`/`owner_lo`/`owner_seed`.
    pub(crate) owner_tid: AtomicU64,
    /// Owner-thread `(last_ms_48 << 16) | rand_hi_15` (`bit 15 = 0`).
    pub(crate) owner_hi: AtomicU64,
    /// Owner-thread low 64-bit monotonic random payload.
    pub(crate) owner_lo: AtomicU64,
    /// Owner-thread SplitMix64 rolling entropy state.
    pub(crate) owner_seed: AtomicU64,
    /// Shared non-owner `(last_ms_48 << 16) | 0x8000 | rand_hi_15` (`bit 15 = 1`).
    pub(crate) hi_state: PaddedAtomicU64,
    /// Shared non-owner low 64-bit monotonic counter.
    pub(crate) lo_state: PaddedAtomicU64,
    /// Shared non-owner entropy seed.
    pub(crate) seed: AtomicU64,
    /// Lightweight atomic spin guard serializing `(hi_state, lo_state)` pair updates on contended threads.
    pub(crate) shared_lock: AtomicBool,
}
