use super::*;

/// Process-wide calibrated monotonic clock anchor for fast `current_unix_ms` lookups.
pub(crate) static CLOCK_ANCHOR: OnceLock<ClockAnchor> = OnceLock::new();

/// Monotonic non-zero fallback thread identifier generator for non-macOS targets.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
pub(crate) static NEXT_SNOWFLAKE_THREAD_ID: AtomicU64 = AtomicU64::new(1);

#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
thread_local! {
    /// Cached per-thread non-zero token used to claim single-owner ID generator fast paths.
    pub(crate) static FALLBACK_THREAD_TOKEN: Cell<u64> = const { Cell::new(0) };
}
