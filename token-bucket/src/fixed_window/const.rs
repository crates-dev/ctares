/// Maximum per-window request limit supported by single-atomic packed fixed-window state.
pub const MAX_FIXED_WINDOW_LIMIT: u64 = u32::MAX as u64;

/// Total bit width of the packed atomic fixed-window state word.
pub(crate) const PACKED_STATE_BITS: u32 = 64;

/// Safety headroom ensuring wait-free `fetch_add(1)` on window 0 never overflows counter bits into window bits.
pub(crate) const FAST_ADD_HEADROOM: u64 = 4_096;
