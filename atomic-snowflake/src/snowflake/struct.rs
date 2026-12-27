use super::*;

/// A 64-bit time-ordered Snowflake identifier (`[0 | 41-bit ts | 10-bit node | 12-bit seq]`).
#[repr(transparent)]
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
    /// Hardware counter ticks elapsed per millisecond (`freq / 1_000`).
    #[cfg(target_arch = "aarch64")]
    pub(crate) ticks_per_ms: u64,
    /// First Granlund-Montgomery right shift count (`0` for power-of-two, `1` otherwise).
    #[cfg(target_arch = "aarch64")]
    pub(crate) div_sh1: u32,
    /// Final Granlund-Montgomery right shift count.
    #[cfg(target_arch = "aarch64")]
    pub(crate) div_sh2: u32,
}

/// Per-thread unified clock deadline and 2-slot generator lease cache avoiding dual TLS lookups.
#[repr(C)]
pub(crate) struct ThreadIdCache {
    /// ARM64 virtual-counter tick deadline for `clock_unix_ms`.
    #[cfg(target_arch = "aarch64")]
    pub(crate) clock_deadline_ticks: u64,
    /// Cached Unix wall-clock timestamp in milliseconds.
    #[cfg(target_arch = "aarch64")]
    pub(crate) clock_unix_ms: u64,
    /// Hot primary ULID lease slot `(gen_id, packed_hi, cur_lo, remaining)` co-located on cache line 0.
    pub(crate) ul_slot0: (u64, u64, u64, u32),
    /// Hot primary Snowflake lease slot `(gen_id, cur_id, end_id, valid_unix_ms)` co-located on cache line 0.
    pub(crate) sf_slot0: (u64, u64, u64, u64),
    /// Hot primary UUIDv7 lease slot `(gen_id, cur_hi, end_hi, valid_ts_48)` co-located on cache line 0.
    pub(crate) uv_slot0: (u64, u64, u64, u64),
    /// Secondary Snowflake lease slot for interleaved dual-generator calls.
    pub(crate) sf_slot1: (u64, u64, u64, u64),
    /// Secondary UUIDv7 lease slot for interleaved dual-generator calls.
    pub(crate) uv_slot1: (u64, u64, u64, u64),
    /// Secondary ULID lease slot for interleaved dual-generator calls.
    pub(crate) ul_slot1: (u64, u64, u64, u32),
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
    /// Unique non-zero generator identity keying thread-local contention-free batch leases.
    pub(crate) instance_id: u64,
    /// Cache-line-isolated packed `(last_relative_ms << 12) | last_sequence` atomic state.
    pub(crate) state: PaddedAtomicU64,
}
