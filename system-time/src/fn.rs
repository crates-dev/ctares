use super::*;

/// Reads the ARMv8 virtual timer count register in a single userspace instruction.
///
/// # Returns
///
/// - `u64` - Monotonic hardware counter value.
#[cfg(target_arch = "aarch64")]
#[cfg_attr(not(debug_assertions), inline(always))]
fn read_hw_counter() -> u64 {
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

/// Re-anchors the per-thread hardware counter calibration against `SystemTime::now()`.
///
/// # Arguments
///
/// - `&mut TimeFormatCache` - Thread-local timestamp cache.
/// - `u64` - Observed hardware counter ticks.
///
/// # Returns
///
/// - `(u64, u64)` - Tuple of `(total_seconds, subsec_nanos)`.
#[cfg(target_arch = "aarch64")]
#[cold]
#[inline(never)]
fn reanchor_hw_clock(cache: &mut TimeFormatCache, ticks: u64) -> (u64, u64) {
    let freq_raw: u64;
    unsafe {
        asm!(
            "mrs {}, cntfrq_el0",
            out(reg) freq_raw,
            options(nomem, nostack, preserves_flags),
        );
    }
    let freq: u64 = freq_raw.max(1_000);
    let base_ns: u64 = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64;
    let sec: u64 = base_ns / NANOS_PER_SEC;
    let subsec_ns: u64 = base_ns - sec * NANOS_PER_SEC;
    let max_resync: u64 = (freq / 1_000).max(1);
    let rem_ns_to_sec: u64 = NANOS_PER_SEC - subsec_ns;
    let ticks_to_sec: u64 =
        (((rem_ns_to_sec as u128) * (freq as u128)) / (NANOS_PER_SEC as u128)) as u64;
    let resync_ticks: u64 = max_resync.min(ticks_to_sec);
    cache.anchor_ticks = ticks;
    cache.resync_ticks = resync_ticks;
    cache.resync_deadline_ticks = ticks.checked_add(resync_ticks).unwrap_or(0);
    cache.ticks_to_ns_mul = (((NANOS_PER_SEC as u128) << 32) / (freq as u128)) as u64;
    cache.ns_bias_q32 = 0u64.wrapping_sub(ticks.wrapping_mul(cache.ticks_to_ns_mul));
    cache.ticks_to_ms_mul = (((MILLIS_PER_SEC as u128) << 32) / (freq as u128)) as u64;
    cache.anchor_subsec_ms_q32 = (((subsec_ns as u128) << 32) / 1_000_000u128) as u64;
    cache.ms_bias_q32 = cache
        .anchor_subsec_ms_q32
        .wrapping_sub(ticks.wrapping_mul(cache.ticks_to_ms_mul));
    cache.ticks_to_us_mul = (((MICROS_PER_SEC as u128) << 32) / (freq as u128)) as u64;
    cache.anchor_subsec_us_q32 = (((subsec_ns as u128) << 32) / 1_000u128) as u64;
    cache.us_bias_q32 = cache
        .anchor_subsec_us_q32
        .wrapping_sub(ticks.wrapping_mul(cache.ticks_to_us_mul));
    cache.ms_to_ticks_q32 = (((freq as u128) << 32) / (MILLIS_PER_SEC as u128)) as u64;
    cache.us_to_ticks_q32 = (((freq as u128) << 32) / (MICROS_PER_SEC as u128)) as u64;
    cache.anchor_sec = sec;
    cache.anchor_subsec_ns = subsec_ns;
    cache.anchor_unix_ns = base_ns;
    cache.anchor_unix_ms = sec * 1_000;
    cache.anchor_unix_us = sec * 1_000_000;
    if cache.formatted_sec != sec {
        populate_formatted_buffers(cache, sec);
    }
    let local_sec: u64 = sec.saturating_add(cache.tz_offset);
    cache.anchor_local_sec = local_sec;
    cache.anchor_local_ms = local_sec * 1_000;
    cache.anchor_local_us = local_sec * 1_000_000;
    (sec, subsec_ns)
}

/// Reads the x86_64 timestamp counter in a single userspace instruction.
///
/// # Returns
///
/// - `u64` - Monotonic hardware TSC ticks.
#[cfg(target_arch = "x86_64")]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
fn read_hw_counter() -> u64 {
    unsafe { _rdtsc() }
}

/// Re-anchors the per-thread x86_64 TSC calibration against `SystemTime::now()` and `Instant::now()`.
///
/// # Arguments
///
/// - `&mut TimeFormatCache` - Thread-local timestamp cache.
/// - `u64` - Observed TSC ticks.
///
/// # Returns
///
/// - `(u64, u64)` - Tuple of `(total_seconds, subsec_nanos)`.
#[cfg(target_arch = "x86_64")]
#[cold]
#[inline(never)]
fn reanchor_hw_clock(cache: &mut TimeFormatCache, ticks: u64) -> (u64, u64) {
    let now_inst: Instant = Instant::now();
    let mut freq: u64 = X86_TSC_FREQ_HZ.load(Ordering::Relaxed);
    if freq == 0
        && let Some(prev_inst) = cache.clock_origin
    {
        let inst_ns: u64 = now_inst.duration_since(prev_inst).as_nanos() as u64;
        if inst_ns >= X86_TSC_CALIB_MIN_NS {
            let tick_delta: u64 = ticks.wrapping_sub(cache.anchor_ticks);
            let measured: u64 = (((tick_delta as u128) * (NANOS_PER_SEC as u128))
                / (inst_ns as u128))
                .max(1_000) as u64;
            X86_TSC_FREQ_HZ.store(measured, Ordering::Relaxed);
            freq = measured;
        }
    }
    let base_ns: u64 = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64;
    let sec: u64 = base_ns / NANOS_PER_SEC;
    let subsec_ns: u64 = base_ns - sec * NANOS_PER_SEC;
    if freq != 0 {
        let max_resync: u64 =
            (((CLOCK_RESYNC_NS as u128) * (freq as u128)) / (NANOS_PER_SEC as u128)).max(1) as u64;
        let rem_ns_to_sec: u64 = NANOS_PER_SEC - subsec_ns;
        let ticks_to_sec: u64 =
            (((rem_ns_to_sec as u128) * (freq as u128)) / (NANOS_PER_SEC as u128)) as u64;
        let resync_ticks: u64 = max_resync.min(ticks_to_sec);
        cache.anchor_ticks = ticks;
        cache.resync_ticks = resync_ticks;
        cache.resync_deadline_ticks = ticks.checked_add(resync_ticks).unwrap_or(0);
        cache.ticks_to_ns_mul = (((NANOS_PER_SEC as u128) << 32) / (freq as u128)) as u64;
        cache.ticks_to_ms_mul = (((MILLIS_PER_SEC as u128) << 32) / (freq as u128)) as u64;
        cache.ticks_to_us_mul = (((MICROS_PER_SEC as u128) << 32) / (freq as u128)) as u64;
        cache.ms_to_ticks_q32 = (((freq as u128) << 32) / (MILLIS_PER_SEC as u128)) as u64;
        cache.us_to_ticks_q32 = (((freq as u128) << 32) / (MICROS_PER_SEC as u128)) as u64;
    } else if cache.clock_origin.is_none() {
        cache.clock_origin = Some(now_inst);
        cache.anchor_ticks = ticks;
        cache.resync_ticks = 0;
        cache.resync_deadline_ticks = 0;
    }
    cache.anchor_subsec_ms_q32 = (((subsec_ns as u128) << 32) / 1_000_000u128) as u64;
    cache.anchor_subsec_us_q32 = (((subsec_ns as u128) << 32) / 1_000u128) as u64;
    cache.anchor_sec = sec;
    cache.anchor_subsec_ns = subsec_ns;
    cache.anchor_unix_ns = base_ns;
    cache.anchor_unix_ms = sec * 1_000;
    cache.anchor_unix_us = sec * 1_000_000;
    if cache.formatted_sec != sec {
        populate_formatted_buffers(cache, sec);
    }
    let local_sec: u64 = sec.saturating_add(cache.tz_offset);
    cache.anchor_local_sec = local_sec;
    cache.anchor_local_ms = local_sec * 1_000;
    cache.anchor_local_us = local_sec * 1_000_000;
    (sec, subsec_ns)
}

/// Returns `(total_seconds, subsec_nanos)` using a 1ms-calibrated monotonic clock.
///
/// # Arguments
///
/// - `&mut TimeFormatCache` - Thread-local timestamp cache.
///
/// # Returns
///
/// - `(u64, u64)` - Whole Unix seconds and sub-second nanoseconds (`0..999_999_999`).
#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
#[inline]
pub(crate) fn cached_sec_and_subsec_ns(cache: &mut TimeFormatCache) -> (u64, u64) {
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    {
        let ticks: u64 = read_hw_counter();
        let delta: u64 = ticks.wrapping_sub(cache.anchor_ticks);
        if delta < cache.resync_ticks {
            let elapsed_ns: u64 = delta.wrapping_mul(cache.ticks_to_ns_mul) >> 32;
            return (cache.anchor_sec, cache.anchor_subsec_ns + elapsed_ns);
        }
        reanchor_hw_clock(cache, ticks)
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    {
        let now_inst: Instant = Instant::now();
        if let Some(origin) = cache.clock_origin {
            let elapsed_ns: u64 = now_inst.duration_since(origin).as_nanos() as u64;
            if elapsed_ns < cache.resync_ns {
                return (cache.anchor_sec, cache.anchor_subsec_ns + elapsed_ns);
            }
        }
        let base_ns: u64 = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        let sec: u64 = base_ns / NANOS_PER_SEC;
        let subsec_ns: u64 = base_ns - sec * NANOS_PER_SEC;
        cache.clock_origin = Some(now_inst);
        cache.resync_ns = CLOCK_RESYNC_NS.min(NANOS_PER_SEC - subsec_ns);
        cache.anchor_sec = sec;
        cache.anchor_subsec_ns = subsec_ns;
        cache.anchor_unix_ns = base_ns;
        cache.anchor_unix_ms = sec * 1_000;
        cache.anchor_unix_us = sec * 1_000_000;
        if cache.formatted_sec != sec {
            populate_formatted_buffers(cache, sec);
        }
        let local_sec: u64 = sec.saturating_add(cache.tz_offset);
        cache.anchor_local_sec = local_sec;
        cache.anchor_local_ms = local_sec * 1_000;
        cache.anchor_local_us = local_sec * 1_000_000;
        (sec, subsec_ns)
    }
}

/// Returns the current UTC Unix timestamp in nanoseconds in one multiply-shift from `anchor_unix_ns`.
///
/// # Arguments
///
/// - `&mut TimeFormatCache` - Thread-local timestamp cache.
///
/// # Returns
///
/// - `u64` - UTC nanoseconds since `UNIX_EPOCH`.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) fn cached_unix_ns(cache: &mut TimeFormatCache) -> u64 {
    #[cfg(target_arch = "aarch64")]
    {
        let ticks: u64 = read_hw_counter();
        if ticks < cache.resync_deadline_ticks {
            let elapsed_ns: u64 = ticks
                .wrapping_mul(cache.ticks_to_ns_mul)
                .wrapping_add(cache.ns_bias_q32)
                >> 32;
            return cache.anchor_unix_ns + elapsed_ns;
        }
        let _: (u64, u64) = reanchor_hw_clock(cache, ticks);
        cache.anchor_unix_ns
    }
    #[cfg(target_arch = "x86_64")]
    {
        let ticks: u64 = read_hw_counter();
        let delta: u64 = ticks.wrapping_sub(cache.anchor_ticks);
        if delta < cache.resync_ticks {
            let elapsed_ns: u64 = delta.wrapping_mul(cache.ticks_to_ns_mul) >> 32;
            return cache.anchor_unix_ns + elapsed_ns;
        }
        let _: (u64, u64) = reanchor_hw_clock(cache, ticks);
        cache.anchor_unix_ns
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    {
        let (sec, subsec_ns): (u64, u64) = cached_sec_and_subsec_ns(cache);
        sec * NANOS_PER_SEC + subsec_ns
    }
}

/// Returns sub-second milliseconds (`0..=999`) from an observed hardware tick counter `ticks`.
///
/// # Arguments
///
/// - `&mut TimeFormatCache` - Thread-local timestamp cache.
/// - `u64` - Observed hardware counter ticks.
///
/// # Returns
///
/// - `u64` - Sub-second milliseconds (`0..=999`).
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
fn cached_subsec_ms_at(cache: &mut TimeFormatCache, ticks: u64) -> u64 {
    #[cfg(target_arch = "aarch64")]
    {
        if ticks < cache.resync_deadline_ticks {
            return ticks
                .wrapping_mul(cache.ticks_to_ms_mul)
                .wrapping_add(cache.ms_bias_q32)
                >> 32;
        }
    }
    #[cfg(target_arch = "x86_64")]
    {
        let delta: u64 = ticks.wrapping_sub(cache.anchor_ticks);
        if delta < cache.resync_ticks {
            return cache
                .anchor_subsec_ms_q32
                .wrapping_add(delta.wrapping_mul(cache.ticks_to_ms_mul))
                >> 32;
        }
    }
    let (_, subsec_ns): (u64, u64) = reanchor_hw_clock(cache, ticks);
    (subsec_ns * DIV_MILLI_MUL) >> DIV_MILLI_SHIFT
}

/// Returns sub-second milliseconds (`0..=999`) in a single Q32.32 fused multiply-add on `aarch64`/`x86_64`.
///
/// # Arguments
///
/// - `&mut TimeFormatCache` - Thread-local timestamp cache.
///
/// # Returns
///
/// - `u64` - Sub-second milliseconds (`0..=999`).
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) fn cached_subsec_ms(cache: &mut TimeFormatCache) -> u64 {
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    {
        cached_subsec_ms_at(cache, read_hw_counter())
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    {
        let (_, subsec_ns): (u64, u64) = cached_sec_and_subsec_ns(cache);
        (subsec_ns * DIV_MILLI_MUL) >> DIV_MILLI_SHIFT
    }
}

/// Returns sub-second microseconds (`0..=999_999`) from an observed hardware tick counter `ticks`.
///
/// # Arguments
///
/// - `&mut TimeFormatCache` - Thread-local timestamp cache.
/// - `u64` - Observed hardware counter ticks.
///
/// # Returns
///
/// - `u64` - Sub-second microseconds (`0..=999_999`).
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
fn cached_subsec_us_at(cache: &mut TimeFormatCache, ticks: u64) -> u64 {
    #[cfg(target_arch = "aarch64")]
    {
        if ticks < cache.resync_deadline_ticks {
            return ticks
                .wrapping_mul(cache.ticks_to_us_mul)
                .wrapping_add(cache.us_bias_q32)
                >> 32;
        }
    }
    #[cfg(target_arch = "x86_64")]
    {
        let delta: u64 = ticks.wrapping_sub(cache.anchor_ticks);
        if delta < cache.resync_ticks {
            return cache
                .anchor_subsec_us_q32
                .wrapping_add(delta.wrapping_mul(cache.ticks_to_us_mul))
                >> 32;
        }
    }
    let (_, subsec_ns): (u64, u64) = reanchor_hw_clock(cache, ticks);
    (subsec_ns * DIV_MICRO_MUL) >> DIV_MICRO_SHIFT
}

/// Returns sub-second microseconds (`0..=999_999`) in a single Q32.32 fused multiply-add on `aarch64`/`x86_64`.
///
/// # Arguments
///
/// - `&mut TimeFormatCache` - Thread-local timestamp cache.
///
/// # Returns
///
/// - `u64` - Sub-second microseconds (`0..=999_999`).
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) fn cached_subsec_us(cache: &mut TimeFormatCache) -> u64 {
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    {
        cached_subsec_us_at(cache, read_hw_counter())
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    {
        let (_, subsec_ns): (u64, u64) = cached_sec_and_subsec_ns(cache);
        (subsec_ns * DIV_MICRO_MUL) >> DIV_MICRO_SHIFT
    }
}

/// Returns `(milliseconds, microseconds)` in parallel Q32.32 FMAs from one hardware tick read.
///
/// # Arguments
///
/// - `&mut TimeFormatCache` - Thread-local timestamp cache.
///
/// # Returns
///
/// - `(u64, u64)` - Tuple of sub-second `(milliseconds, microseconds)`.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) fn cached_subsec_ms_and_us(cache: &mut TimeFormatCache) -> (u64, u64) {
    #[cfg(target_arch = "aarch64")]
    {
        let ticks: u64 = read_hw_counter();
        if ticks < cache.resync_deadline_ticks {
            let ms: u64 = ticks
                .wrapping_mul(cache.ticks_to_ms_mul)
                .wrapping_add(cache.ms_bias_q32)
                >> 32;
            let us: u64 = ticks
                .wrapping_mul(cache.ticks_to_us_mul)
                .wrapping_add(cache.us_bias_q32)
                >> 32;
            return (ms, us);
        }
        let (_, subsec_ns): (u64, u64) = reanchor_hw_clock(cache, ticks);
        (
            (subsec_ns * DIV_MILLI_MUL) >> DIV_MILLI_SHIFT,
            (subsec_ns * DIV_MICRO_MUL) >> DIV_MICRO_SHIFT,
        )
    }
    #[cfg(target_arch = "x86_64")]
    {
        let ticks: u64 = read_hw_counter();
        let delta: u64 = ticks.wrapping_sub(cache.anchor_ticks);
        if delta < cache.resync_ticks {
            let ms: u64 = cache
                .anchor_subsec_ms_q32
                .wrapping_add(delta.wrapping_mul(cache.ticks_to_ms_mul))
                >> 32;
            let us: u64 = cache
                .anchor_subsec_us_q32
                .wrapping_add(delta.wrapping_mul(cache.ticks_to_us_mul))
                >> 32;
            return (ms, us);
        }
        let (_, subsec_ns): (u64, u64) = reanchor_hw_clock(cache, ticks);
        (
            (subsec_ns * DIV_MILLI_MUL) >> DIV_MILLI_SHIFT,
            (subsec_ns * DIV_MICRO_MUL) >> DIV_MICRO_SHIFT,
        )
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    {
        let (_, subsec_ns): (u64, u64) = cached_sec_and_subsec_ns(cache);
        (
            (subsec_ns * DIV_MILLI_MUL) >> DIV_MILLI_SHIFT,
            (subsec_ns * DIV_MICRO_MUL) >> DIV_MICRO_SHIFT,
        )
    }
}

/// Ensures the per-thread calibrated clock and formatted buffers are current for the active second.
///
/// # Arguments
///
/// - `&mut TimeFormatCache` - Thread-local timestamp cache.
///
/// # Returns
///
/// - `u64` - Whole Unix seconds since `UNIX_EPOCH`.
#[cfg_attr(not(debug_assertions), inline(always))]
pub(crate) fn cached_unix_sec(cache: &mut TimeFormatCache) -> u64 {
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    {
        let ticks: u64 = read_hw_counter();
        if ticks < cache.resync_deadline_ticks {
            return cache.anchor_sec;
        }
        reanchor_hw_clock(cache, ticks).0
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    {
        cached_sec_and_subsec_ns(cache).0
    }
}

/// Writes a two-digit decimal integer (`00`..=`99`) into `buf` starting at `pos`.
///
/// # Arguments
///
/// - `&mut [u8]` - The destination ASCII byte buffer.
/// - `usize` - The starting write index.
/// - `u64` - The value in `0..=99` to format.
#[inline]
fn write_two_digits(buf: &mut [u8], pos: usize, value: u64) {
    let idx: usize = (value as usize) * 2;
    buf[pos] = DIGIT_PAIRS[idx];
    buf[pos + 1] = DIGIT_PAIRS[idx + 1];
}

/// Formats `value` (`0..=999`) into the 3 millisecond digit slots of `cache.datetime_millis_buf`.
///
/// # Arguments
///
/// - `&mut TimeFormatCache` - Thread-local timestamp cache.
/// - `u64` - Sub-second milliseconds in `0..=999`.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
fn write_millis_digits(cache: &mut TimeFormatCache, value: u64) {
    let hundreds: u64 = (value * 41) >> 12;
    let rem: usize = (value - hundreds * 100) as usize;
    let dst: *mut u8 = cache.datetime_millis_buf.bytes.as_mut_ptr();
    unsafe {
        dst.add(DATETIME_DOT_BUF_LEN)
            .write(ASCII_ZERO + (hundreds as u8));
        dst.add(DATETIME_DOT_BUF_LEN + 1)
            .cast::<u16>()
            .write_unaligned(*DIGIT_PAIRS_U16.as_ptr().add(rem));
    }
}

/// Formats `value` (`0..=999_999`) into the 6 microsecond ASCII digit slots at `dst[20..26]`.
///
/// # Arguments
///
/// - `*mut u8` - Base pointer to a formatted microsecond timestamp buffer (`>= 26` bytes).
/// - `u64` - Sub-second microseconds in `0..=999_999`.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn write_micros_digits_at(dst: *mut u8, value: u64) {
    let d01: u64 = (value * DIV_10000_MUL) >> DIV_10000_SHIFT;
    let rem4: u64 = value - d01 * 10_000;
    let d23: u64 = (rem4 * DIV_100_MUL) >> DIV_100_SHIFT;
    let d45: u64 = rem4 - d23 * 100;
    let pairs: *const u16 = DIGIT_PAIRS_U16.as_ptr();
    unsafe {
        let w01: u16 = *pairs.add(d01 as usize);
        let w23: u16 = *pairs.add(d23 as usize);
        let w45: u16 = *pairs.add(d45 as usize);
        #[cfg(target_endian = "little")]
        let w03: u32 = u32::from(w01) | (u32::from(w23) << 16);
        #[cfg(target_endian = "big")]
        let w03: u32 = (u32::from(w01) << 16) | u32::from(w23);
        dst.add(DATETIME_DOT_BUF_LEN)
            .cast::<u32>()
            .write_unaligned(w03);
        dst.add(DATETIME_DOT_BUF_LEN + 4)
            .cast::<u16>()
            .write_unaligned(w45);
    }
}

/// Cold millisecond cache refresh updating formatted digits and the tick-boundary validity window.
///
/// # Arguments
///
/// - `&mut TimeFormatCache` - Thread-local timestamp cache.
/// - `u64` - Observed hardware counter ticks.
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cold]
#[inline(never)]
fn refresh_time_millis_slow(cache: &mut TimeFormatCache, ticks: u64) {
    let mut delta: u64 = ticks.wrapping_sub(cache.anchor_ticks);
    if delta >= cache.resync_ticks {
        let _: (u64, u64) = reanchor_hw_clock(cache, ticks);
        delta = 0;
    }
    let q32: u64 = cache
        .anchor_subsec_ms_q32
        .wrapping_add(delta.wrapping_mul(cache.ticks_to_ms_mul));
    write_millis_digits(cache, q32 >> 32);
    let rem_resync: u64 = cache.resync_ticks.saturating_sub(delta);
    let rem_q32: u64 = (1u64 << 32) - (q32 & 0xffff_ffff);
    let valid_ticks: u64 = (((rem_q32 as u128) * (cache.ms_to_ticks_q32 as u128)) >> 64)
        .min(rem_resync as u128) as u64;
    cache.ms_deadline_ticks = ticks.checked_add(valid_ticks).unwrap_or(0);
}

/// Cold microsecond cache refresh updating a single microsecond buffer and returning its exclusive tick deadline.
///
/// # Arguments
///
/// - `&mut TimeFormatCache` - Thread-local timestamp cache.
/// - `u64` - Observed hardware counter ticks.
/// - `bool` - When `true`, updates `rfc3339_micros_buf`; otherwise updates `datetime_micros_buf`.
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cold]
#[inline(never)]
fn refresh_micros_buf_slow(cache: &mut TimeFormatCache, ticks: u64, is_rfc3339: bool) {
    let mut delta: u64 = ticks.wrapping_sub(cache.anchor_ticks);
    if delta >= cache.resync_ticks {
        let _: (u64, u64) = reanchor_hw_clock(cache, ticks);
        delta = 0;
    }
    let q32: u64 = cache
        .anchor_subsec_us_q32
        .wrapping_add(delta.wrapping_mul(cache.ticks_to_us_mul));
    let dst: *mut u8 = if is_rfc3339 {
        cache.rfc3339_micros_buf.bytes.as_mut_ptr()
    } else {
        cache.datetime_micros_buf.bytes.as_mut_ptr()
    };
    unsafe {
        write_micros_digits_at(dst, q32 >> 32);
    }
    let rem_resync: u64 = cache.resync_ticks.saturating_sub(delta);
    let rem_q32: u64 = (1u64 << 32) - (q32 & 0xffff_ffff);
    let valid_ticks: u64 = (((rem_q32 as u128) * (cache.us_to_ticks_q32 as u128)) >> 64)
        .min(rem_resync as u128) as u64;
    let deadline: u64 = ticks.checked_add(valid_ticks).unwrap_or(0);
    if is_rfc3339 {
        cache.rfc3339_us_deadline_ticks = deadline;
    } else {
        cache.us_deadline_ticks = deadline;
    }
}

/// Ensures `cache.datetime_millis_buf` holds the current `YYYY-MM-DD HH:MM:SS.sss` ASCII bytes.
///
/// # Arguments
///
/// - `&mut TimeFormatCache` - Thread-local timestamp cache.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) fn refresh_time_millis_cache(cache: &mut TimeFormatCache) {
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    {
        let ticks: u64 = read_hw_counter();
        if ticks >= cache.ms_deadline_ticks {
            refresh_time_millis_slow(cache, ticks);
        }
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    {
        let millisecond: u64 = cached_subsec_ms(cache);
        if cache.cached_ms != millisecond {
            write_millis_digits(cache, millisecond);
            cache.cached_ms = millisecond;
        }
    }
}

/// Ensures `cache.datetime_micros_buf` holds the current `YYYY-MM-DD HH:MM:SS.ssssss` ASCII bytes.
///
/// # Arguments
///
/// - `&mut TimeFormatCache` - Thread-local timestamp cache.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) fn refresh_time_micros_cache(cache: &mut TimeFormatCache) {
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    {
        let ticks: u64 = read_hw_counter();
        if ticks >= cache.us_deadline_ticks {
            refresh_micros_buf_slow(cache, ticks, false);
        }
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    {
        let microsecond: u64 = cached_subsec_us(cache);
        if cache.cached_us != microsecond {
            unsafe {
                write_micros_digits_at(cache.datetime_micros_buf.bytes.as_mut_ptr(), microsecond);
            }
            cache.cached_us = microsecond;
        }
    }
}

/// Ensures `cache.rfc3339_micros_buf` holds the current `YYYY-MM-DDTHH:MM:SS.ssssssZ` ASCII bytes.
///
/// # Arguments
///
/// - `&mut TimeFormatCache` - Thread-local timestamp cache.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) fn refresh_rfc3339_micros_cache(cache: &mut TimeFormatCache) {
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    {
        let ticks: u64 = read_hw_counter();
        if ticks >= cache.rfc3339_us_deadline_ticks {
            refresh_micros_buf_slow(cache, ticks, true);
        }
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    {
        let microsecond: u64 = cached_subsec_us(cache);
        if cache.cached_rfc_us != microsecond {
            unsafe {
                write_micros_digits_at(cache.rfc3339_micros_buf.bytes.as_mut_ptr(), microsecond);
            }
            cache.cached_rfc_us = microsecond;
        }
    }
}

/// Writes a four-digit decimal integer (`0000`..=`9999`) into `buf` starting at `pos`.
///
/// # Arguments
///
/// - `&mut [u8]` - The destination ASCII byte buffer.
/// - `usize` - The starting write index.
/// - `u64` - The value in `0..=9999` to format.
#[inline]
fn write_four_digits(buf: &mut [u8], pos: usize, value: u64) {
    write_two_digits(buf, pos, value / 100);
    write_two_digits(buf, pos + 2, value % 100);
}

/// Writes `YYYY-MM-DD HH:MM:SS` into the first 19 bytes of `buf`.
///
/// # Arguments
///
/// - `&mut [u8]` - The destination ASCII byte buffer (at least 19 bytes).
/// - `u64` - The 4-digit year (`0..=9999`).
/// - `u64` - The month (`1..=12`).
/// - `u64` - The day (`1..=31`).
/// - `u64` - The hour (`0..=23`).
/// - `u64` - The minute (`0..=59`).
/// - `u64` - The second (`0..=59`).
#[inline]
fn write_datetime_prefix(
    buf: &mut [u8],
    year: u64,
    month: u64,
    day: u64,
    hour: u64,
    minute: u64,
    second: u64,
) {
    write_four_digits(buf, 0, year);
    buf[4] = DATE_DASH;
    write_two_digits(buf, 5, month);
    buf[7] = DATE_DASH;
    write_two_digits(buf, 8, day);
    buf[10] = DATE_TIME_SEP;
    write_two_digits(buf, 11, hour);
    buf[13] = TIME_COLON;
    write_two_digits(buf, 14, minute);
    buf[16] = TIME_COLON;
    write_two_digits(buf, 17, second);
}

/// Copies 10 bytes from 8-byte aligned `src` into `dst` using non-overlapping `u64` + `u16` writes.
///
/// # Arguments
///
/// - `*const u8` - 8-byte aligned source pointer (`>= 10` readable bytes).
/// - `*mut u8` - Destination pointer (`>= 10` writable bytes).
#[cfg_attr(not(debug_assertions), inline(always))]
pub(crate) unsafe fn copy_non_overlapping_10(src: *const u8, dst: *mut u8) {
    unsafe {
        let w0: u64 = src.cast::<u64>().read();
        let w1: u16 = src.add(8).cast::<u16>().read();
        dst.cast::<u64>().write_unaligned(w0);
        dst.add(8).cast::<u16>().write_unaligned(w1);
    }
}

/// Copies 19 bytes from 16-byte aligned `src` into `dst` using two overlapping `u128` + `u32` writes.
///
/// # Arguments
///
/// - `*const u8` - 16-byte aligned source pointer (`>= 19` readable bytes).
/// - `*mut u8` - Destination pointer (`>= 19` writable bytes).
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn copy_non_overlapping_19(src: *const u8, dst: *mut u8) {
    unsafe {
        let w0: u128 = src.cast::<u128>().read();
        let w1: u32 = src.add(15).cast::<u32>().read_unaligned();
        dst.cast::<u128>().write_unaligned(w0);
        dst.add(15).cast::<u32>().write_unaligned(w1);
    }
}

/// Copies 20 bytes from 16-byte aligned `src` into `dst` using non-overlapping `u128` + `u32` writes.
///
/// # Arguments
///
/// - `*const u8` - 16-byte aligned source pointer (`>= 20` readable bytes).
/// - `*mut u8` - Destination pointer (`>= 20` writable bytes).
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn copy_non_overlapping_20(src: *const u8, dst: *mut u8) {
    unsafe {
        let w0: u128 = src.cast::<u128>().read();
        let w1: u32 = src.add(16).cast::<u32>().read();
        dst.cast::<u128>().write_unaligned(w0);
        dst.add(16).cast::<u32>().write_unaligned(w1);
    }
}

/// Copies 23 bytes from 16-byte aligned `src` into `dst` using two overlapping `u128` + `u64` writes.
///
/// # Arguments
///
/// - `*const u8` - 16-byte aligned source pointer (`>= 23` readable bytes).
/// - `*mut u8` - Destination pointer (`>= 23` writable bytes).
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn copy_non_overlapping_23(src: *const u8, dst: *mut u8) {
    unsafe {
        let w0: u128 = src.cast::<u128>().read();
        let w1: u64 = src.add(15).cast::<u64>().read_unaligned();
        dst.cast::<u128>().write_unaligned(w0);
        dst.add(15).cast::<u64>().write_unaligned(w1);
    }
}

/// Copies 26 bytes from 16-byte aligned `src` into `dst` using two overlapping `u128` writes.
///
/// # Arguments
///
/// - `*const u8` - 16-byte aligned source pointer (`>= 26` readable bytes).
/// - `*mut u8` - Destination pointer (`>= 26` writable bytes).
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn copy_non_overlapping_26(src: *const u8, dst: *mut u8) {
    unsafe {
        let w0: u128 = src.cast::<u128>().read();
        let w1: u128 = src.add(10).cast::<u128>().read_unaligned();
        dst.cast::<u128>().write_unaligned(w0);
        dst.add(10).cast::<u128>().write_unaligned(w1);
    }
}

/// Copies 27 bytes from 16-byte aligned `src` into `dst` using two overlapping `u128` writes.
///
/// # Arguments
///
/// - `*const u8` - 16-byte aligned source pointer (`>= 27` readable bytes).
/// - `*mut u8` - Destination pointer (`>= 27` writable bytes).
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn copy_non_overlapping_27(src: *const u8, dst: *mut u8) {
    unsafe {
        let w0: u128 = src.cast::<u128>().read();
        let w1: u128 = src.add(11).cast::<u128>().read_unaligned();
        dst.cast::<u128>().write_unaligned(w0);
        dst.add(11).cast::<u128>().write_unaligned(w1);
    }
}

/// Copies 29 bytes from 16-byte aligned `src` into `dst` using two overlapping `u128` writes.
///
/// # Arguments
///
/// - `*const u8` - 16-byte aligned source pointer (`>= 29` readable bytes).
/// - `*mut u8` - Destination pointer (`>= 29` writable bytes).
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn copy_non_overlapping_29(src: *const u8, dst: *mut u8) {
    unsafe {
        let w0: u128 = src.cast::<u128>().read();
        let w1: u128 = src.add(13).cast::<u128>().read_unaligned();
        dst.cast::<u128>().write_unaligned(w0);
        dst.add(13).cast::<u128>().write_unaligned(w1);
    }
}

/// Allocates a 10-byte ASCII `String` via non-overlapping aligned `u64` + `u16` spare-capacity writes.
///
/// # Arguments
///
/// - `*const u8` - 8-byte aligned source ASCII bytes pointer (`>= 10` bytes).
///
/// # Returns
///
/// - `String` - Newly allocated 10-byte ASCII string.
#[cfg_attr(not(debug_assertions), inline(always))]
pub(crate) unsafe fn alloc_ascii_string_10(src: *const u8) -> String {
    let mut vec: Vec<u8> = Vec::with_capacity(DATE_BUF_LEN);
    unsafe {
        copy_non_overlapping_10(src, vec.as_mut_ptr());
        vec.set_len(DATE_BUF_LEN);
        String::from_utf8_unchecked(vec)
    }
}

/// Allocates a 19-byte ASCII `String` via non-overlapping aligned `u64` + `u64` + `u16` + `u8` writes.
///
/// # Arguments
///
/// - `*const u8` - 8-byte aligned source ASCII bytes pointer (`>= 19` bytes).
///
/// # Returns
///
/// - `String` - Newly allocated 19-byte ASCII string.
#[cfg_attr(not(debug_assertions), inline(always))]
pub(crate) unsafe fn alloc_ascii_string_19(src: *const u8) -> String {
    let mut vec: Vec<u8> = Vec::with_capacity(DATETIME_BUF_LEN);
    unsafe {
        copy_non_overlapping_19(src, vec.as_mut_ptr());
        vec.set_len(DATETIME_BUF_LEN);
        String::from_utf8_unchecked(vec)
    }
}

/// Allocates a 20-byte ASCII `String` via non-overlapping aligned `u64` + `u64` + `u32` writes.
///
/// # Arguments
///
/// - `*const u8` - 8-byte aligned source ASCII bytes pointer (`>= 20` bytes).
///
/// # Returns
///
/// - `String` - Newly allocated 20-byte ASCII string.
#[cfg_attr(not(debug_assertions), inline(always))]
pub(crate) unsafe fn alloc_ascii_string_20(src: *const u8) -> String {
    let mut vec: Vec<u8> = Vec::with_capacity(RFC3339_BUF_LEN);
    unsafe {
        copy_non_overlapping_20(src, vec.as_mut_ptr());
        vec.set_len(RFC3339_BUF_LEN);
        String::from_utf8_unchecked(vec)
    }
}

/// Allocates a 23-byte ASCII `String` via two overlapping `u128` + `u64` spare-capacity writes.
///
/// # Arguments
///
/// - `*const u8` - 16-byte aligned source ASCII bytes pointer (`>= 23` bytes).
///
/// # Returns
///
/// - `String` - Newly allocated 23-byte ASCII string.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn alloc_ascii_string_23(src: *const u8) -> String {
    let mut vec: Vec<u8> = Vec::with_capacity(DATETIME_MILLIS_BUF_LEN);
    unsafe {
        copy_non_overlapping_23(src, vec.as_mut_ptr());
        vec.set_len(DATETIME_MILLIS_BUF_LEN);
        String::from_utf8_unchecked(vec)
    }
}

/// Allocates a 26-byte ASCII `String` via two overlapping `u128` spare-capacity writes.
///
/// # Arguments
///
/// - `*const u8` - 16-byte aligned source ASCII bytes pointer (`>= 26` bytes).
///
/// # Returns
///
/// - `String` - Newly allocated 26-byte ASCII string.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn alloc_ascii_string_26(src: *const u8) -> String {
    let mut vec: Vec<u8> = Vec::with_capacity(DATETIME_MICROS_BUF_LEN);
    unsafe {
        copy_non_overlapping_26(src, vec.as_mut_ptr());
        vec.set_len(DATETIME_MICROS_BUF_LEN);
        String::from_utf8_unchecked(vec)
    }
}

/// Allocates a 27-byte ASCII `String` via two overlapping `u128` spare-capacity writes.
///
/// # Arguments
///
/// - `*const u8` - 16-byte aligned source ASCII bytes pointer (`>= 27` bytes).
///
/// # Returns
///
/// - `String` - Newly allocated 27-byte ASCII string.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn alloc_ascii_string_27(src: *const u8) -> String {
    let mut vec: Vec<u8> = Vec::with_capacity(RFC3339_MICROS_BUF_LEN);
    unsafe {
        copy_non_overlapping_27(src, vec.as_mut_ptr());
        vec.set_len(RFC3339_MICROS_BUF_LEN);
        String::from_utf8_unchecked(vec)
    }
}

/// Allocates a 29-byte ASCII `String` via two overlapping `u128` spare-capacity writes.
///
/// # Arguments
///
/// - `*const u8` - 16-byte aligned source ASCII bytes pointer (`>= 29` bytes).
///
/// # Returns
///
/// - `String` - Newly allocated 29-byte ASCII string.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn alloc_ascii_string_29(src: *const u8) -> String {
    let mut vec: Vec<u8> = Vec::with_capacity(GMT_BUF_LEN);
    unsafe {
        copy_non_overlapping_29(src, vec.as_mut_ptr());
        vec.set_len(GMT_BUF_LEN);
        String::from_utf8_unchecked(vec)
    }
}

/// Populates `ymd`, `datetime_dot_buf`, `rfc3339_buf`, and `gmt_buf` for `total_seconds`.
///
/// # Arguments
///
/// - `&mut TimeFormatCache` - Thread-local cache reference.
/// - `u64` - Whole Unix timestamp seconds.
#[cold]
#[inline(never)]
fn populate_formatted_buffers(cache: &mut TimeFormatCache, total_seconds: u64) {
    let days_since_epoch: u64 = total_seconds / SECONDS_PER_DAY;
    let (year, month, day): (u64, u64, u64) = SystemClock::compute_date(days_since_epoch);
    cache.ymd = (year, month, day);
    let clamped_year: u64 = year.min(MAX_FOUR_DIGIT_YEAR);
    let remaining_seconds: u64 = total_seconds - days_since_epoch * SECONDS_PER_DAY;
    let timezone_offset: u64 = Lang::from_env_var().value();
    let local_hour: u64 =
        ((remaining_seconds + timezone_offset) / SECONDS_PER_HOUR) % HOURS_PER_DAY;
    let utc_hour: u64 = remaining_seconds / SECONDS_PER_HOUR;
    let minute: u64 = (remaining_seconds % SECONDS_PER_HOUR) / SECONDS_PER_MINUTE;
    let second: u64 = remaining_seconds % SECONDS_PER_MINUTE;
    cache.formatted_sec = total_seconds;
    cache.tz_offset = timezone_offset;
    cache.local_hour = local_hour;
    cache.minute = minute;
    cache.second = second;
    write_datetime_prefix(
        &mut cache.datetime_dot_buf.bytes,
        clamped_year,
        month,
        day,
        local_hour,
        minute,
        second,
    );
    cache.datetime_dot_buf.bytes[DATETIME_BUF_LEN] = TIME_DOT;
    cache.datetime_millis_buf.bytes[..DATETIME_DOT_BUF_LEN]
        .copy_from_slice(&cache.datetime_dot_buf.bytes);
    cache.datetime_micros_buf.bytes[..DATETIME_DOT_BUF_LEN]
        .copy_from_slice(&cache.datetime_dot_buf.bytes);
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    {
        cache.ms_deadline_ticks = 0;
        cache.us_deadline_ticks = 0;
        cache.rfc3339_us_deadline_ticks = 0;
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    {
        cache.cached_ms = u64::MAX;
        cache.cached_us = u64::MAX;
        cache.cached_rfc_us = u64::MAX;
    }
    let rfc_buf: &mut [u8; RFC3339_BUF_LEN] = &mut cache.rfc3339_buf.bytes;
    rfc_buf[..DATE_BUF_LEN].copy_from_slice(&cache.datetime_dot_buf.bytes[..DATE_BUF_LEN]);
    rfc_buf[10] = RFC3339_T_SEP;
    write_two_digits(rfc_buf, 11, utc_hour);
    rfc_buf[13] = TIME_COLON;
    write_two_digits(rfc_buf, 14, minute);
    rfc_buf[16] = TIME_COLON;
    write_two_digits(rfc_buf, 17, second);
    rfc_buf[19] = RFC3339_Z_SUFFIX;
    cache.rfc3339_micros_buf.bytes[..DATETIME_BUF_LEN]
        .copy_from_slice(&cache.rfc3339_buf.bytes[..DATETIME_BUF_LEN]);
    cache.rfc3339_micros_buf.bytes[DATETIME_BUF_LEN] = TIME_DOT;
    cache.rfc3339_micros_buf.bytes[RFC3339_MICROS_BUF_LEN - 1] = RFC3339_Z_SUFFIX;
    let weekday: usize = ((days_since_epoch + 4) % 7) as usize;
    let day_name: &[u8; 3] = &DAYS[weekday];
    let month_name: &[u8; 3] = &MONTHS[month as usize - 1];
    let gmt_buf: &mut [u8; GMT_BUF_LEN] = &mut cache.gmt_buf.bytes;
    gmt_buf[0..3].copy_from_slice(day_name);
    gmt_buf[3] = GMT_COMMA;
    gmt_buf[4] = DATE_TIME_SEP;
    write_two_digits(gmt_buf, 5, day);
    gmt_buf[7] = DATE_TIME_SEP;
    gmt_buf[8..11].copy_from_slice(month_name);
    gmt_buf[11] = DATE_TIME_SEP;
    write_four_digits(gmt_buf, 12, clamped_year);
    gmt_buf[16] = DATE_TIME_SEP;
    write_two_digits(gmt_buf, 17, utc_hour);
    gmt_buf[19] = TIME_COLON;
    write_two_digits(gmt_buf, 20, minute);
    gmt_buf[22] = TIME_COLON;
    write_two_digits(gmt_buf, 23, second);
    gmt_buf[25..29].copy_from_slice(&GMT_SUFFIX);
}

/// Returns the cached civil `(year, month, day)` triple for the current calibrated day.
///
/// # Returns
///
/// - `(u64, u64, u64)` - Tuple containing year, month, and day.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) fn now_cached_ymd() -> (u64, u64, u64) {
    TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
        let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
        let _: u64 = cached_unix_sec(cache);
        cache.ymd
    })
}
