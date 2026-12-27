use super::*;

/// Reads the ARMv8 userspace virtual counter register in one instruction.
///
/// # Returns
///
/// - `u64` - Monotonic hardware counter ticks.
#[cfg(target_arch = "aarch64")]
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

/// Calibrates the one-time hardware counter anchor against `SystemTime::now()`.
///
/// # Returns
///
/// - `ClockAnchor` - Calibrated Unix-millisecond clock anchor.
#[cfg(target_arch = "aarch64")]
#[cold]
#[inline(never)]
fn init_clock_anchor() -> ClockAnchor {
    let ticks: u64 = read_cntvct();
    let freq_raw: u64;
    unsafe {
        asm!(
            "mrs {}, cntfrq_el0",
            out(reg) freq_raw,
            options(nomem, nostack, preserves_flags),
        );
    }
    let freq: u64 = freq_raw.max(2_000);
    let dur: Duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let base_unix_ms: u64 = dur
        .as_secs()
        .saturating_mul(1_000)
        .saturating_add(u64::from(dur.subsec_millis()));
    let sub_ms_ns: u64 = u64::from(dur.subsec_nanos() % 1_000_000);
    let sub_ms_ticks: u64 = (((sub_ms_ns as u128) * (freq as u128)) / 1_000_000_000u128) as u64;
    let base_ticks: u64 = ticks.wrapping_sub(sub_ms_ticks);
    let d: u64 = freq / 1_000;
    let l: u32 = 64 - (d - 1).leading_zeros();
    let num: u128 = (1u128 << 64) * ((1u128 << l) - (d as u128));
    let div_mul: u64 = ((num / (d as u128)) as u64) + 1;
    ClockAnchor {
        base_ticks,
        base_unix_ms,
        div_mul,
        ticks_per_ms: d,
        div_sh1: 1,
        div_sh2: l - 1,
    }
}

/// Cold millisecond tick-deadline refill invoked once per millisecond per thread on `aarch64`.
///
/// # Arguments
///
/// - `u64` - Current observed ARMv8 virtual counter ticks.
/// - `&mut ThreadIdCache` - Unified thread-local clock and lease cache to refresh.
///
/// # Returns
///
/// - `u64` - Current Unix wall-clock timestamp in milliseconds.
#[cfg(target_arch = "aarch64")]
#[cold]
#[inline(never)]
fn current_unix_ms_slow(ticks: u64, cache: &mut ThreadIdCache) -> u64 {
    let anchor: &ClockAnchor = CLOCK_ANCHOR.get_or_init(init_clock_anchor);
    let delta: u64 = ticks.wrapping_sub(anchor.base_ticks);
    let t1: u64 = (((delta as u128).wrapping_mul(anchor.div_mul as u128)) >> 64) as u64;
    let elapsed_ms: u64 =
        (((delta.wrapping_sub(t1)) >> anchor.div_sh1).wrapping_add(t1)) >> anchor.div_sh2;
    let unix_ms: u64 = anchor.base_unix_ms.saturating_add(elapsed_ms);
    let next_ms_offset: u64 = elapsed_ms
        .saturating_add(1)
        .saturating_mul(anchor.ticks_per_ms);
    let deadline: u64 = anchor.base_ticks.checked_add(next_ms_offset).unwrap_or(0);
    cache.clock_deadline_ticks = deadline;
    cache.clock_unix_ms = unix_ms;
    unix_ms
}

/// Calibrates the one-time monotonic `Instant` anchor against `SystemTime::now()`.
///
/// # Returns
///
/// - `ClockAnchor` - Calibrated Unix-millisecond clock anchor.
#[cfg(not(target_arch = "aarch64"))]
#[cold]
#[inline(never)]
fn init_clock_anchor() -> ClockAnchor {
    let base_instant: Instant = Instant::now();
    let dur: Duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let base_unix_ms: u64 = dur
        .as_secs()
        .saturating_mul(1_000)
        .saturating_add(u64::from(dur.subsec_millis()));
    ClockAnchor {
        base_instant,
        base_unix_ms,
    }
}

/// Returns the current Unix wall-clock timestamp in milliseconds using an already-borrowed `ThreadIdCache`.
///
/// # Arguments
///
/// - `&mut ThreadIdCache` - Active thread-local clock and lease cache.
///
/// # Returns
///
/// - `u64` - Milliseconds since Unix epoch (`0` if system clock precedes 1970).
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) fn current_unix_ms_in_cache(cache: &mut ThreadIdCache) -> u64 {
    #[cfg(target_arch = "aarch64")]
    {
        let ticks: u64 = read_cntvct();
        if ticks < cache.clock_deadline_ticks {
            return cache.clock_unix_ms;
        }
        current_unix_ms_slow(ticks, cache)
    }
    #[cfg(not(target_arch = "aarch64"))]
    {
        let _: &mut ThreadIdCache = cache;
        let anchor: &ClockAnchor = match CLOCK_ANCHOR.get() {
            Some(cached) => cached,
            None => CLOCK_ANCHOR.get_or_init(init_clock_anchor),
        };
        let elapsed_ms: u64 = anchor.base_instant.elapsed().as_millis() as u64;
        anchor.base_unix_ms.saturating_add(elapsed_ms)
    }
}

/// Returns the current Unix wall-clock timestamp in milliseconds via the calibrated monotonic anchor.
///
/// # Returns
///
/// - `u64` - Milliseconds since Unix epoch (`0` if system clock precedes 1970).
#[inline(always)]
pub(crate) fn current_unix_ms() -> u64 {
    THREAD_ID_CACHE.with(|cell: &UnsafeCell<ThreadIdCache>| {
        let cache: &mut ThreadIdCache = unsafe { &mut *cell.get() };
        current_unix_ms_in_cache(cache)
    })
}

/// Mixes a 64-bit state word using SplitMix64 for fast non-cryptographic entropy.
///
/// # Arguments
///
/// - `u64` - Input state word.
///
/// # Returns
///
/// - `u64` - Well-distributed 64-bit output word.
#[inline(always)]
pub(crate) fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// Computes a 128-bit folded WyHash multiplication mix in two instructions (`mul` + `umulh`).
///
/// # Arguments
///
/// - `u64` - First 64-bit input word.
/// - `u64` - Second 64-bit input word.
///
/// # Returns
///
/// - `u64` - Folded 64-bit mixed entropy word.
#[inline(always)]
pub(crate) fn wymix64(a: u64, b: u64) -> u64 {
    let prod: u128 = (a as u128).wrapping_mul(b as u128);
    (prod as u64) ^ ((prod >> 64) as u64)
}
