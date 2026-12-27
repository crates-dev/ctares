/// Bit position of the 2-bit state code inside `state_word`.
pub(crate) const STATE_SHIFT: u32 = 62;

/// Encoded state tag for `CircuitState::Closed`.
pub(crate) const STATE_CLOSED: u64 = 0;

/// Encoded state tag for `CircuitState::Open`.
pub(crate) const STATE_OPEN: u64 = 1;

/// Encoded state tag for `CircuitState::HalfOpen`.
pub(crate) const STATE_HALF_OPEN: u64 = 2;

/// Bit position of the 30-bit monotonic generation counter inside `state_word`.
pub(crate) const GEN_SHIFT: u32 = 32;

/// Bitmask extracting the 30-bit generation counter.
pub(crate) const GEN_MASK: u64 = (1u64 << 30) - 1;

/// Bit position of the upper 16-bit auxiliary counter (`consecutive_failures` or `dispatched_probes`).
pub(crate) const HI_AUX_SHIFT: u32 = 16;

/// Bitmask extracting a 16-bit auxiliary counter.
pub(crate) const AUX_MASK: u64 = 0xFFFF;

/// Number of generation-indexed open-timestamp slots preventing cross-cycle timestamp races.
pub(crate) const OPENED_AT_SLOTS: usize = 8;

/// Bitmask indexing into `opened_at_slots`.
pub(crate) const OPENED_AT_SLOT_MASK: usize = OPENED_AT_SLOTS - 1;

/// Right-shift coarsening an `Open` deadline (`opened_at + cooldown_ns`) into 1024ns units.
pub(crate) const COARSE_DEADLINE_SHIFT: u32 = 10;

/// Bitmask extracting the 32-bit coarse open deadline packed in the lower half of `state_word`.
pub(crate) const COARSE_DEADLINE_MASK: u64 = 0xFFFF_FFFF;

/// Maximum exact nanosecond deadline representable as a 32-bit coarse deadline (`~4.398s * 1024`).
pub(crate) const COARSE_DEADLINE_MAX_NS: u64 = COARSE_DEADLINE_MASK << COARSE_DEADLINE_SHIFT;

/// Bit position of the 30-bit generation tag inside ARM64 `open_tick_guard`.
#[cfg(target_arch = "aarch64")]
pub(crate) const OPEN_TICK_GEN_SHIFT: u32 = 34;

/// Right-shift coarsening ARM64 open tick deadlines into 16-tick (`~667ns` at 24MHz) units.
#[cfg(target_arch = "aarch64")]
pub(crate) const OPEN_TICK_SHIFT: u32 = 4;

/// Bitmask extracting the 34-bit coarse tick deadline inside ARM64 `open_tick_guard`.
#[cfg(target_arch = "aarch64")]
pub(crate) const OPEN_TICK_MASK: u64 = (1u64 << OPEN_TICK_GEN_SHIFT) - 1;
