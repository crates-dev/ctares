use super::*;

/// A 64-bit time-ordered Snowflake identifier (`[0 | 41-bit ts | 10-bit node | 12-bit seq]`).
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct SnowflakeId {
    /// Raw 64-bit encoded Snowflake value.
    pub(crate) raw: u64,
}

/// One-time calibrated monotonic-to-Unix-millisecond clock anchor avoiding per-call syscalls.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ClockAnchor {
    /// Calibrated hardware counter reading aligned to a millisecond boundary.
    #[cfg(target_arch = "aarch64")]
    pub(crate) base_ticks: u64,
    /// Calibrated monotonic `Instant` origin on non-aarch64 targets.
    #[cfg(not(target_arch = "aarch64"))]
    pub(crate) base_instant: Instant,
    /// Unix wall-clock timestamp in milliseconds captured at calibration.
    pub(crate) base_unix_ms: u64,
    /// Granlund-Montgomery reciprocal multiplier for `ticks_per_ms`.
    #[cfg(target_arch = "aarch64")]
    pub(crate) div_mul: u64,
    /// First Granlund-Montgomery right shift count (`0` for power-of-two, `1` otherwise).
    #[cfg(target_arch = "aarch64")]
    pub(crate) div_sh1: u32,
    /// Final Granlund-Montgomery right shift count.
    #[cfg(target_arch = "aarch64")]
    pub(crate) div_sh2: u32,
}

/// Lock-free monotonic 64-bit Snowflake ID generator safe for multi-threaded sharing.
#[derive(Debug)]
pub struct SnowflakeGenerator {
    /// Custom Unix epoch in milliseconds subtracted from wall-clock time.
    pub(crate) epoch_ms: u64,
    /// Fixed 10-bit node identifier (`0..=1023`).
    pub(crate) node_id: u16,
    /// Pre-shifted `(node_id << 12)` bitfield avoiding per-call shift/mask.
    pub(crate) shifted_node: u64,
    /// Thread token owning the fast uncontended batch lane (`0` = unclaimed).
    pub(crate) owner_tid: AtomicU64,
    /// Next packed `(ts << 12) | seq` value in the owner's reserved batch.
    pub(crate) owner_cur: AtomicU64,
    /// Exclusive upper bound of the owner's reserved batch.
    pub(crate) owner_end: AtomicU64,
    /// Cache-line-isolated packed `(last_relative_ms << 12) | last_sequence` atomic state.
    pub(crate) state: PaddedAtomicU64,
}
