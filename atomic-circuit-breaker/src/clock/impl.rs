use super::*;

/// Accessors and constructors for thread-local x86_64 TSC clock calibration state.
#[cfg(target_arch = "x86_64")]
/// Inherent implementation of [`X86ClockCache`].
impl X86ClockCache {
    /// Returns the anchor TSC tick value.
    ///
    /// # Returns
    ///
    /// - `u64` - Anchor TSC ticks.
    #[inline(always)]
    pub(crate) fn get_anchor_ticks(&self) -> u64 {
        self.anchor_ticks
    }

    /// Updates the anchor TSC tick value.
    ///
    /// # Arguments
    ///
    /// - `u64` - New anchor TSC ticks.
    #[inline(always)]
    pub(crate) fn set_anchor_ticks(&mut self, value: u64) {
        self.anchor_ticks = value;
    }

    /// Returns the maximum TSC tick delta before resynchronization.
    ///
    /// # Returns
    ///
    /// - `u64` - Resynchronization tick budget.
    #[inline(always)]
    pub(crate) fn get_resync_ticks(&self) -> u64 {
        self.resync_ticks
    }

    /// Updates the maximum TSC tick delta before resynchronization.
    ///
    /// # Arguments
    ///
    /// - `u64` - New resynchronization tick budget.
    #[inline(always)]
    pub(crate) fn set_resync_ticks(&mut self, value: u64) {
        self.resync_ticks = value;
    }

    /// Returns the process-relative monotonic nanosecond timestamp at the anchor point.
    ///
    /// # Returns
    ///
    /// - `u64` - Anchor monotonic nanoseconds.
    #[inline(always)]
    pub(crate) fn get_anchor_ns(&self) -> u64 {
        self.anchor_ns
    }

    /// Updates the anchor monotonic nanosecond timestamp.
    ///
    /// # Arguments
    ///
    /// - `u64` - New anchor monotonic nanoseconds.
    #[inline(always)]
    pub(crate) fn set_anchor_ns(&mut self, value: u64) {
        self.anchor_ns = value;
    }

    /// Returns the fixed-point Q32 nanosecond-per-tick multiplier.
    ///
    /// # Returns
    ///
    /// - `u64` - Q32 nanosecond multiplier.
    #[inline(always)]
    pub(crate) fn get_ticks_to_ns_mul(&self) -> u64 {
        self.ticks_to_ns_mul
    }

    /// Updates the fixed-point Q32 nanosecond-per-tick multiplier.
    ///
    /// # Arguments
    ///
    /// - `u64` - New Q32 nanosecond multiplier.
    #[inline(always)]
    pub(crate) fn set_ticks_to_ns_mul(&mut self, value: u64) {
        self.ticks_to_ns_mul = value;
    }

    /// Returns the initial calibration instant if recorded.
    ///
    /// # Returns
    ///
    /// - `Option<Instant>` - Recorded calibration origin instant.
    #[inline(always)]
    pub(crate) fn get_calib_origin(&self) -> Option<Instant> {
        self.calib_origin
    }

    /// Updates the initial calibration instant.
    ///
    /// # Arguments
    ///
    /// - `Option<Instant>` - New calibration origin instant.
    #[inline(always)]
    pub(crate) fn set_calib_origin(&mut self, value: Option<Instant>) {
        self.calib_origin = value;
    }
}

/// Default construction capturing the current monotonic instant.
impl Default for CircuitClock {
    /// Creates a `CircuitClock` anchored at `Instant::now()`.
    #[inline(always)]
    fn default() -> Self {
        Self::new()
    }
}

/// Core monotonic timing operations for `CircuitClock`.
impl CircuitClock {
    /// Reads the ARM64 virtual counter register `cntvct_el0` without syscall overhead.
    ///
    /// # Returns
    ///
    /// - `u64` - Current hardware virtual counter tick value.
    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    pub(crate) fn read_cntvct() -> u64 {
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
    #[cfg(target_arch = "aarch64")]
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

    /// Reads the x86_64 timestamp counter in a single userspace instruction.
    ///
    /// # Returns
    ///
    /// - `u64` - Current TSC tick value.
    #[cfg(target_arch = "x86_64")]
    #[inline(always)]
    pub(crate) fn read_tsc() -> u64 {
        unsafe { _rdtsc() }
    }

    /// Re-anchors `cache` against an explicit `now_inst` and frequency atomic slot.
    ///
    /// # Arguments
    ///
    /// - `&mut X86ClockCache` - Thread-local calibration state.
    /// - `u64` - Observed TSC tick count.
    /// - `Instant` - Monotonic instant paired with `ticks`.
    /// - `&AtomicU64` - Frequency storage slot updated once calibration completes.
    ///
    /// # Returns
    ///
    /// - `u64` - Process-relative monotonic nanoseconds.
    #[cfg(target_arch = "x86_64")]
    fn reanchor_x86_clock_at(
        cache: &mut X86ClockCache,
        ticks: u64,
        now_inst: Instant,
        freq_slot: &AtomicU64,
    ) -> u64 {
        let base: &Instant = PROCESS_CLOCK_ORIGIN.get_or_init(|| now_inst);
        let now_ns: u64 = now_inst.saturating_duration_since(*base).as_nanos() as u64;
        let mut freq: u64 = freq_slot.load(Ordering::Relaxed);
        if freq == 0 {
            if let Some(prev_inst) = cache.get_calib_origin() {
                let inst_ns: u64 = now_inst.saturating_duration_since(prev_inst).as_nanos() as u64;
                if inst_ns >= X86_TSC_CALIB_MIN_NS {
                    let tick_delta: u64 = ticks.wrapping_sub(cache.get_anchor_ticks());
                    let measured: u64 = (((u128::from(tick_delta) * u128::from(NANOS_PER_SEC))
                        / u128::from(inst_ns))
                    .max(1_000)) as u64;
                    freq_slot.store(measured, Ordering::Relaxed);
                    freq = measured;
                }
            } else {
                cache.set_calib_origin(Some(now_inst));
                cache.set_anchor_ticks(ticks);
                cache.set_resync_ticks(0);
            }
        }
        if freq != 0 {
            let resync: u64 = (((u128::from(CLOCK_RESYNC_NS) * u128::from(freq))
                / u128::from(NANOS_PER_SEC))
            .max(1)) as u64;
            cache.set_anchor_ticks(ticks);
            cache.set_resync_ticks(resync);
            cache.set_ticks_to_ns_mul(
                ((u128::from(NANOS_PER_SEC) << CLOCK_Q32_SHIFT) / u128::from(freq)) as u64,
            );
            cache.set_anchor_ns(now_ns);
        }
        now_ns
    }

    /// Re-anchors the per-thread x86_64 TSC calibration against `Instant::now()`.
    ///
    /// # Arguments
    ///
    /// - `&mut X86ClockCache` - Thread-local calibration state.
    /// - `u64` - Observed TSC tick count.
    ///
    /// # Returns
    ///
    /// - `u64` - Process-relative monotonic nanoseconds.
    #[cfg(target_arch = "x86_64")]
    #[cold]
    #[inline(never)]
    fn reanchor_x86_clock(cache: &mut X86ClockCache, ticks: u64) -> u64 {
        Self::reanchor_x86_clock_at(cache, ticks, Instant::now(), &X86_TSC_FREQ_HZ)
    }

    /// Reads process-relative monotonic nanoseconds using the 1ms-calibrated x86_64 TSC anchor.
    ///
    /// # Returns
    ///
    /// - `u64` - Process-relative monotonic nanoseconds.
    #[cfg(target_arch = "x86_64")]
    #[inline(always)]
    fn x86_now_ns() -> u64 {
        X86_CLOCK_CACHE.with(|cell: &UnsafeCell<X86ClockCache>| {
            let cache: &mut X86ClockCache = unsafe { &mut *cell.get() };
            let ticks: u64 = Self::read_tsc();
            let delta: u64 = ticks.wrapping_sub(cache.get_anchor_ticks());
            if delta < cache.get_resync_ticks() {
                let elapsed_ns: u64 =
                    delta.wrapping_mul(cache.get_ticks_to_ns_mul()) >> CLOCK_Q32_SHIFT;
                return cache.get_anchor_ns().saturating_add(elapsed_ns);
            }
            Self::reanchor_x86_clock(cache, ticks)
        })
    }

    /// Cold one-time initializer computing ARM64 Q32 tick-to-ns and ns-to-tick multipliers from `cntfrq_el0`.
    ///
    /// # Returns
    ///
    /// - `(u64, u64)` - Tuple of `(scale_q32, ns_to_ticks_q32)`.
    #[cfg(target_arch = "aarch64")]
    #[cold]
    #[inline(never)]
    fn init_arm64_scales() -> (u64, u64) {
        let freq: u64 = Self::read_cntfrq().max(1);
        let scale_q32: u64 = (((u128::from(NANOS_PER_SEC) << CLOCK_Q32_SHIFT)
            + u128::from(freq >> 1))
            / u128::from(freq)) as u64;
        let ns_to_ticks_q32: u64 =
            (((u128::from(freq) << CLOCK_Q32_SHIFT) / u128::from(NANOS_PER_SEC)).max(1)) as u64;
        ARM64_NS_TO_TICKS_Q32.store(ns_to_ticks_q32, Ordering::Relaxed);
        ARM64_SCALE_Q32.store(scale_q32, Ordering::Release);
        (scale_q32, ns_to_ticks_q32)
    }

    /// Returns the cached ARM64 Q32 `(scale_q32, ns_to_ticks_q32)` pair without repeating `cntfrq_el0` divisions.
    ///
    /// # Returns
    ///
    /// - `(u64, u64)` - Tuple of `(scale_q32, ns_to_ticks_q32)`.
    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    pub(crate) fn arm64_scales() -> (u64, u64) {
        let scale_q32: u64 = ARM64_SCALE_Q32.load(Ordering::Acquire);
        if scale_q32 != 0 {
            return (scale_q32, ARM64_NS_TO_TICKS_Q32.load(Ordering::Relaxed));
        }
        Self::init_arm64_scales()
    }

    /// Creates a new monotonic clock anchored at the current instant.
    #[inline(always)]
    pub fn new() -> Self {
        let origin: Instant = Instant::now();
        #[cfg(target_arch = "aarch64")]
        {
            let origin_ticks: u64 = Self::read_cntvct();
            let (scale_q32, _): (u64, u64) = Self::arm64_scales();
            Self {
                origin,
                origin_ticks,
                scale_q32,
            }
        }
        #[cfg(target_arch = "x86_64")]
        {
            let origin_ticks: u64 = Self::read_tsc();
            let origin_ns: u64 = Self::x86_now_ns();
            Self {
                origin,
                origin_ns,
                origin_ticks,
                use_hw_clock: true,
            }
        }
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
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
        #[cfg(target_arch = "aarch64")]
        {
            Self {
                origin,
                origin_ticks: 0,
                scale_q32: 0,
            }
        }
        #[cfg(target_arch = "x86_64")]
        {
            Self {
                origin,
                origin_ns: 0,
                origin_ticks: 0,
                use_hw_clock: false,
            }
        }
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        {
            Self { origin }
        }
    }

    /// Returns the monotonic origin instant.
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

    /// Returns the captured ARM64 `cntvct_el0` origin tick count.
    ///
    /// # Returns
    ///
    /// - `u64` - Origin hardware tick count.
    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    pub(crate) fn get_origin_ticks(&self) -> u64 {
        self.origin_ticks
    }

    /// Returns the ARM64 Q32 nanosecond scale factor (`0` for `Instant` fallback).
    ///
    /// # Returns
    ///
    /// - `u64` - Q32 multiplier.
    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    pub(crate) fn get_scale_q32(&self) -> u64 {
        self.scale_q32
    }

    /// Returns the x86_64 process-relative nanosecond origin timestamp.
    ///
    /// # Returns
    ///
    /// - `u64` - Process-relative origin nanoseconds.
    #[cfg(target_arch = "x86_64")]
    #[inline(always)]
    fn get_origin_ns(&self) -> u64 {
        self.origin_ns
    }

    /// Returns the captured x86_64 TSC origin tick count.
    ///
    /// # Returns
    ///
    /// - `u64` - Origin hardware TSC tick count.
    #[cfg(target_arch = "x86_64")]
    #[inline(always)]
    pub(crate) fn get_origin_ticks(&self) -> u64 {
        self.origin_ticks
    }

    /// Returns the calibrated x86_64 TSC frequency in Hz when hardware timing is enabled, or `0`.
    ///
    /// # Returns
    ///
    /// - `u64` - Calibrated TSC frequency in Hz, or `0` when uncalibrated or `from_instant`.
    #[cfg(target_arch = "x86_64")]
    #[inline(always)]
    pub(crate) fn tsc_freq_if_hw(&self) -> u64 {
        if self.get_use_hw_clock() {
            X86_TSC_FREQ_HZ.load(Ordering::Relaxed)
        } else {
            0
        }
    }

    /// Returns whether this x86_64 clock uses the 1ms-calibrated TSC fast path.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when constructed via `new()`.
    #[cfg(target_arch = "x86_64")]
    #[inline(always)]
    fn get_use_hw_clock(&self) -> bool {
        self.use_hw_clock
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
        #[cfg(target_arch = "aarch64")]
        if self.get_scale_q32() != 0 {
            let delta: u64 = Self::read_cntvct().saturating_sub(self.get_origin_ticks());
            return ((u128::from(delta) * u128::from(self.get_scale_q32())) >> CLOCK_Q32_SHIFT)
                as u64;
        }
        #[cfg(target_arch = "x86_64")]
        if self.get_use_hw_clock() {
            return Self::x86_now_ns().saturating_sub(self.get_origin_ns());
        }
        let elapsed: Duration = Instant::now().saturating_duration_since(self.get_origin());
        elapsed
            .as_secs()
            .saturating_mul(NANOS_PER_SEC)
            .saturating_add(u64::from(elapsed.subsec_nanos()))
    }
}

#[cfg(all(test, target_arch = "x86_64"))]
#[path = "../../tests/clock_calib/mod.rs"]
mod tests;
