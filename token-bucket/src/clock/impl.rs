use super::*;

/// Default construction capturing the current monotonic instant.
impl Default for MonotonicClock {
    /// Creates a `MonotonicClock` anchored at `Instant::now()`.
    #[inline(always)]
    fn default() -> Self {
        Self::new()
    }
}

/// Core monotonic time measurement operations for `MonotonicClock`.
impl MonotonicClock {
    /// Reads the ARM64 virtual counter register `cntvct_el0` without syscall overhead.
    ///
    /// # Returns
    ///
    /// - `u64` - Current hardware virtual counter tick value.
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    #[inline(always)]
    fn read_cntvct() -> u64 {
        let ticks: u64;
        unsafe {
            asm!(
                "mrs {}, cntvct_el0",
                out(reg) ticks,
                options(nomem, nostack, preserves_flags),
            );
        }
        ticks
    }

    /// Reads the ARM64 hardware counter frequency register `cntfrq_el0`.
    ///
    /// # Returns
    ///
    /// - `u64` - Counter frequency in Hertz.
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    #[inline(always)]
    fn read_cntfrq() -> u64 {
        let freq: u64;
        unsafe {
            asm!(
                "mrs {}, cntfrq_el0",
                out(reg) freq,
                options(pure, nomem, nostack, preserves_flags),
            );
        }
        freq
    }

    /// Creates a new monotonic clock anchored at the current instant.
    #[inline(always)]
    pub fn new() -> Self {
        let origin: Instant = Instant::now();
        #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
        {
            let origin_ticks: u64 = Self::read_cntvct();
            let freq: u64 = Self::read_cntfrq().max(1);
            let scale_q32: u64 = (((u128::from(CLOCK_NANOS_PER_SEC) << CLOCK_Q32_SHIFT)
                + u128::from(freq >> 1))
                / u128::from(freq)) as u64;
            Self {
                origin,
                origin_ticks,
                scale_q32,
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        {
            Self { origin }
        }
    }

    /// Creates a monotonic clock anchored at a caller-supplied instant.
    ///
    /// # Arguments
    ///
    /// - `Instant` - The monotonic origin instant.
    #[inline(always)]
    pub fn from_instant(origin: Instant) -> Self {
        #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
        {
            Self {
                origin,
                origin_ticks: 0,
                scale_q32: 0,
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        {
            Self { origin }
        }
    }

    /// Returns the monotonic origin instant of this clock.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The monotonic clock.
    ///
    /// # Returns
    ///
    /// - `Instant` - The origin timestamp.
    #[inline(always)]
    pub fn get_origin(&self) -> Instant {
        self.origin
    }

    /// Returns the captured hardware tick origin on Apple Silicon macOS.
    ///
    /// # Returns
    ///
    /// - `u64` - Origin `cntvct_el0` tick count.
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    #[inline(always)]
    fn get_origin_ticks(&self) -> u64 {
        self.origin_ticks
    }

    /// Returns the Q32 nanosecond scale factor derived from `cntfrq_el0` on Apple Silicon macOS.
    ///
    /// # Returns
    ///
    /// - `u64` - Q32 multiplier, or `0` when `Instant` fallback is used.
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    #[inline(always)]
    fn get_scale_q32(&self) -> u64 {
        self.scale_q32
    }

    /// Returns elapsed nanoseconds since clock creation, saturating at `u64::MAX`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The monotonic clock.
    ///
    /// # Returns
    ///
    /// - `u64` - Elapsed monotonic nanoseconds.
    #[inline(always)]
    pub fn now_ns(&self) -> u64 {
        #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
        if self.get_scale_q32() != 0 {
            let delta: u64 = Self::read_cntvct().saturating_sub(self.get_origin_ticks());
            return ((u128::from(delta) * u128::from(self.get_scale_q32())) >> CLOCK_Q32_SHIFT)
                as u64;
        }
        let elapsed: Duration = Instant::now().saturating_duration_since(self.get_origin());
        elapsed
            .as_secs()
            .saturating_mul(CLOCK_NANOS_PER_SEC)
            .saturating_add(u64::from(elapsed.subsec_nanos()))
    }

    /// Converts an explicit `Instant` into elapsed nanoseconds since this clock's origin.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The monotonic clock.
    /// - `Instant` - The instant to convert.
    ///
    /// # Returns
    ///
    /// - `u64` - Elapsed monotonic nanoseconds, saturating at `0` and `u64::MAX`.
    #[inline(always)]
    pub fn elapsed_ns_at(&self, instant: Instant) -> u64 {
        let elapsed: Duration = instant.saturating_duration_since(self.get_origin());
        elapsed
            .as_secs()
            .saturating_mul(CLOCK_NANOS_PER_SEC)
            .saturating_add(u64::from(elapsed.subsec_nanos()))
    }
}
