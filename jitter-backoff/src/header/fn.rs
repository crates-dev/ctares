use super::*;

/// Reads the ARMv8 virtual timer count register in one userspace instruction.
///
/// # Returns
///
/// - `u64` - Monotonic hardware counter value.
#[cfg(target_arch = "aarch64")]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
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

/// Re-anchors the per-thread ARM64 wall-clock second cache against `SystemTime::now()`.
///
/// # Arguments
///
/// - `&mut HttpDateClockCache` - Thread-local Unix second cache.
/// - `u64` - Observed hardware counter ticks.
///
/// # Returns
///
/// - `u64` - Current whole Unix seconds.
#[cfg(target_arch = "aarch64")]
#[cold]
#[inline(never)]
fn reanchor_http_date_clock(cache: &mut HttpDateClockCache, ticks: u64) -> u64 {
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
    let sec: u64 = base_ns / 1_000_000_000;
    let subsec_ns: u64 = base_ns - sec * 1_000_000_000;
    let max_resync: u64 = (freq / 1_000).max(1);
    let rem_ns_to_sec: u64 = 1_000_000_000 - subsec_ns;
    let ticks_to_sec: u64 = (((rem_ns_to_sec as u128) * (freq as u128)) / 1_000_000_000u128) as u64;
    let resync_ticks: u64 = max_resync.min(ticks_to_sec);
    cache.resync_deadline_ticks = ticks.wrapping_add(resync_ticks);
    cache.anchor_sec = sec;
    sec
}

/// Returns the current whole Unix timestamp in seconds using a 1ms-anchored per-thread cache.
///
/// # Returns
///
/// - `u64` - Whole UTC seconds since `UNIX_EPOCH`.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) fn cached_now_unix_secs() -> u64 {
    HTTP_DATE_CLOCK_CACHE.with(|cell: &UnsafeCell<HttpDateClockCache>| {
        let cache: &mut HttpDateClockCache = unsafe { &mut *cell.get() };
        #[cfg(target_arch = "aarch64")]
        {
            let ticks: u64 = read_hw_counter();
            if ticks < cache.resync_deadline_ticks {
                return cache.anchor_sec;
            }
            reanchor_http_date_clock(cache, ticks)
        }
        #[cfg(not(target_arch = "aarch64"))]
        {
            let now_inst: Instant = Instant::now();
            if let Some(origin) = cache.clock_origin {
                let elapsed_ns: u64 = now_inst.duration_since(origin).as_nanos() as u64;
                if elapsed_ns < cache.resync_ns {
                    return cache.anchor_sec;
                }
            }
            let base_ns: u64 = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos() as u64;
            let sec: u64 = base_ns / 1_000_000_000;
            let subsec_ns: u64 = base_ns - sec * 1_000_000_000;
            cache.clock_origin = Some(now_inst);
            cache.resync_ns = 1_000_000u64.min(1_000_000_000 - subsec_ns);
            cache.anchor_sec = sec;
            sec
        }
    })
}

/// Trims leading and trailing Unicode whitespace with an O(1) fast path for trimmed ASCII inputs.
///
/// # Arguments
///
/// - `&str` - Input string slice.
///
/// # Returns
///
/// - `&[u8]` - Trimmed UTF-8 byte slice.
#[inline(always)]
pub(crate) fn trim_fast(value: &str) -> &[u8] {
    let bytes: &[u8] = value.as_bytes();
    let len: usize = bytes.len();
    if len == 0 {
        return bytes;
    }
    let first: u8 = bytes[0];
    let last: u8 = bytes[len - 1];
    if first.wrapping_sub(0x21).max(last.wrapping_sub(0x21)) < 0x5f {
        return bytes;
    }
    value.trim().as_bytes()
}

/// Parses an unsigned ASCII decimal integer into `u64` without locale or generic overhead.
///
/// # Arguments
///
/// - `&[u8]` - Non-empty ASCII byte slice starting with an ASCII digit.
///
/// # Returns
///
/// - `Option<u64>` - Parsed value or `None` on non-digit or overflow.
#[inline(always)]
pub(crate) fn parse_u64_ascii(bytes: &[u8]) -> Option<u64> {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    if len <= 3 {
        let b0: u8 = unsafe { *ptr }.wrapping_sub(b'0');
        let b1: u8 = unsafe { *ptr.add(len >> 1) }.wrapping_sub(b'0');
        let b2: u8 = unsafe { *ptr.add(len - 1) }.wrapping_sub(b'0');
        let mut bad: u8 = b1 | b1.wrapping_add(0x76);
        bad |= b2 | b2.wrapping_add(0x76);
        if (bad & 0x80) != 0 {
            return None;
        }
        let d0: u64 = u64::from(b0);
        let d1: u64 = u64::from(b1);
        let d2: u64 = u64::from(b2);
        let acc: u64 = if len == 3 {
            d0 * 100 + d1 * 10 + d2
        } else if len == 2 {
            d0 * 10 + d2
        } else {
            d0
        };
        return Some(acc);
    }
    if len < 8 {
        let chunk0: u32 = u32::from_le(unsafe { ptr.cast::<u32>().read_unaligned() });
        let dig0: u32 = chunk0.wrapping_sub(0x3030_3030);
        if ((dig0 | chunk0.wrapping_add(0x4646_4646)) & 0x8080_8080) != 0 {
            return None;
        }
        let pairs0: u32 = (dig0.wrapping_mul(2561) >> 8) & 0x00FF_00FF;
        let acc: u64 = u64::from((pairs0.wrapping_mul(6_553_601) >> 16) & 0xFFFF);
        let rem: usize = len - 4;
        if rem == 0 {
            return Some(acc);
        }
        let chunk1: u32 = u32::from_le(unsafe { ptr.add(rem).cast::<u32>().read_unaligned() });
        let dig1: u32 = chunk1.wrapping_sub(0x3030_3030);
        if ((dig1 | chunk1.wrapping_add(0x4646_4646)) & 0x8080_8080) != 0 {
            return None;
        }
        let shift: u32 = ((4 - rem) << 3) as u32;
        let masked: u32 = dig1 & (!0u32 << shift);
        let pairs1: u32 = (masked.wrapping_mul(2561) >> 8) & 0x00FF_00FF;
        let tail: u64 = u64::from((pairs1.wrapping_mul(6_553_601) >> 16) & 0xFFFF);
        let pow: u64 = unsafe { *POW10_SWAR.get_unchecked(rem) };
        return Some(acc * pow + tail);
    }
    if len <= 19 {
        let chunk0: u64 = u64::from_le(unsafe { ptr.cast::<u64>().read_unaligned() });
        let dig0: u64 = chunk0.wrapping_sub(0x3030_3030_3030_3030);
        if ((dig0 | chunk0.wrapping_add(0x4646_4646_4646_4646)) & 0x8080_8080_8080_8080) != 0 {
            return None;
        }
        let pairs0: u64 = (dig0.wrapping_mul(2_561) >> 8) & 0x00FF_00FF_00FF_00FF;
        let quads0: u64 = (pairs0.wrapping_mul(6_553_601) >> 16) & 0x0000_FFFF_0000_FFFF;
        let mut acc: u64 = quads0.wrapping_mul((10_000u64 << 32) | 1) >> 32;
        if len == 8 {
            return Some(acc);
        }
        if len <= 16 {
            let rem: usize = len - 8;
            let chunk1: u64 = u64::from_le(unsafe { ptr.add(rem).cast::<u64>().read_unaligned() });
            let dig1: u64 = chunk1.wrapping_sub(0x3030_3030_3030_3030);
            if ((dig1 | chunk1.wrapping_add(0x4646_4646_4646_4646)) & 0x8080_8080_8080_8080) != 0 {
                return None;
            }
            let shift: u32 = ((8 - rem) << 3) as u32;
            let masked: u64 = dig1 & (!0u64 << shift);
            let pairs1: u64 = (masked.wrapping_mul(2_561) >> 8) & 0x00FF_00FF_00FF_00FF;
            let quads1: u64 = (pairs1.wrapping_mul(6_553_601) >> 16) & 0x0000_FFFF_0000_FFFF;
            let tail: u64 = quads1.wrapping_mul((10_000u64 << 32) | 1) >> 32;
            let pow: u64 = unsafe { *POW10_SWAR.get_unchecked(rem) };
            return Some(acc * pow + tail);
        }
        let chunk1: u64 = u64::from_le(unsafe { ptr.add(8).cast::<u64>().read_unaligned() });
        let dig1: u64 = chunk1.wrapping_sub(0x3030_3030_3030_3030);
        if ((dig1 | chunk1.wrapping_add(0x4646_4646_4646_4646)) & 0x8080_8080_8080_8080) != 0 {
            return None;
        }
        let pairs1: u64 = (dig1.wrapping_mul(2_561) >> 8) & 0x00FF_00FF_00FF_00FF;
        let quads1: u64 = (pairs1.wrapping_mul(6_553_601) >> 16) & 0x0000_FFFF_0000_FFFF;
        let oct1: u64 = quads1.wrapping_mul((10_000u64 << 32) | 1) >> 32;
        acc = acc * 100_000_000 + oct1;
        let rem: usize = len - 16;
        let chunk2: u32 = u32::from_le(unsafe { ptr.add(len - 4).cast::<u32>().read_unaligned() });
        let dig2: u32 = chunk2.wrapping_sub(0x3030_3030);
        if ((dig2 | chunk2.wrapping_add(0x4646_4646)) & 0x8080_8080) != 0 {
            return None;
        }
        let shift: u32 = ((4 - rem) << 3) as u32;
        let masked: u32 = dig2 & (!0u32 << shift);
        let pairs2: u32 = (masked.wrapping_mul(2561) >> 8) & 0x00FF_00FF;
        let tail: u64 = u64::from((pairs2.wrapping_mul(6_553_601) >> 16) & 0xFFFF);
        let pow: u64 = unsafe { *POW10_SWAR.get_unchecked(rem) };
        return Some(acc * pow + tail);
    }
    if len == 20 {
        let chunk0: u64 = u64::from_le(unsafe { ptr.cast::<u64>().read_unaligned() });
        let dig0: u64 = chunk0.wrapping_sub(0x3030_3030_3030_3030);
        let bad0: u64 = (dig0 | chunk0.wrapping_add(0x4646_4646_4646_4646)) & 0x8080_8080_8080_8080;
        let chunk1: u64 = u64::from_le(unsafe { ptr.add(8).cast::<u64>().read_unaligned() });
        let dig1: u64 = chunk1.wrapping_sub(0x3030_3030_3030_3030);
        let bad1: u64 = (dig1 | chunk1.wrapping_add(0x4646_4646_4646_4646)) & 0x8080_8080_8080_8080;
        let chunk2: u32 = u32::from_le(unsafe { ptr.add(16).cast::<u32>().read_unaligned() });
        let dig2: u32 = chunk2.wrapping_sub(0x3030_3030);
        let bad2: u32 = (dig2 | chunk2.wrapping_add(0x4646_4646)) & 0x8080_8080;
        if ((bad0 | bad1) | u64::from(bad2)) != 0 {
            return None;
        }
        let pairs0: u64 = (dig0.wrapping_mul(2_561) >> 8) & 0x00FF_00FF_00FF_00FF;
        let quads0: u64 = (pairs0.wrapping_mul(6_553_601) >> 16) & 0x0000_FFFF_0000_FFFF;
        let oct0: u64 = quads0.wrapping_mul((10_000u64 << 32) | 1) >> 32;
        let pairs1: u64 = (dig1.wrapping_mul(2_561) >> 8) & 0x00FF_00FF_00FF_00FF;
        let quads1: u64 = (pairs1.wrapping_mul(6_553_601) >> 16) & 0x0000_FFFF_0000_FFFF;
        let oct1: u64 = quads1.wrapping_mul((10_000u64 << 32) | 1) >> 32;
        let pairs2: u32 = (dig2.wrapping_mul(2561) >> 8) & 0x00FF_00FF;
        let tail4: u64 = u64::from((pairs2.wrapping_mul(6_553_601) >> 16) & 0xFFFF);
        let hi16: u64 = oct0 * 100_000_000 + oct1;
        if hi16 >= 1_844_674_407_370_955 && (hi16 > 1_844_674_407_370_955 || tail4 > 1_615) {
            return None;
        }
        return Some(hi16.wrapping_mul(10_000).wrapping_add(tail4));
    }
    parse_u64_ascii_slow(bytes)
}

/// Overflow-checked ASCII decimal parser for 20+ digit inputs.
///
/// # Arguments
///
/// - `&[u8]` - ASCII byte slice of length `>= 20`.
///
/// # Returns
///
/// - `Option<u64>` - Parsed `u64` value or `None` on invalid byte or overflow.
#[cold]
#[inline(never)]
fn parse_u64_ascii_slow(bytes: &[u8]) -> Option<u64> {
    let mut acc: u64 = 0;
    for &b in bytes {
        let d: u8 = b.wrapping_sub(b'0');
        if d > 9 {
            return None;
        }
        acc = acc.checked_mul(10)?.checked_add(u64::from(d))?;
    }
    Some(acc)
}

/// Parses a fixed-width small ASCII integer (`1..=4` digits).
///
/// # Arguments
///
/// - `&[u8]` - Input byte slice.
///
/// # Returns
///
/// - `Option<u64>` - Parsed integer or `None` if invalid.
#[inline(always)]
fn parse_small_u64_ascii(bytes: &[u8]) -> Option<u64> {
    if bytes.is_empty() || bytes.len() > 4 {
        return None;
    }
    let mut acc: u64 = 0;
    for &b in bytes {
        let d: u8 = b.wrapping_sub(b'0');
        if d > 9 {
            return None;
        }
        acc = acc * 10 + u64::from(d);
    }
    Some(acc)
}

/// Parses a trimmed IMF-fixdate byte slice using a SWAR 29-byte fast path with slow fallback.
///
/// # Arguments
///
/// - `&[u8]` - Trimmed UTF-8 HTTP-date byte slice.
///
/// # Returns
///
/// - `Option<u64>` - Unix epoch seconds or `None` on malformed input.
#[inline(always)]
pub(crate) fn parse_imf_fixdate_bytes(bytes: &[u8]) -> Option<u64> {
    if let Ok(b) = <&[u8; 29]>::try_from(bytes) {
        let p: *const u8 = b.as_ptr();
        let w0: u64 = u64::from_le(unsafe { p.cast::<u64>().read_unaligned() });
        let w1: u64 = u64::from_le(unsafe { p.add(8).cast::<u64>().read_unaligned() });
        let w2: u64 = u64::from_le(unsafe { p.add(16).cast::<u64>().read_unaligned() });
        let w3: u64 = u64::from_le(unsafe { p.add(21).cast::<u64>().read_unaligned() });
        let mut sep_err: u64 = (w0 & 0xFF00_00FF_FF00_0000) ^ 0x2000_0020_2C00_0000;
        sep_err |= (w2 & 0x00FF_0000_FF00_00FF) ^ 0x003A_0000_3A00_0020;
        sep_err |= (w3 & 0xDFDF_DFFF_0000_0000) ^ 0x544D_4720_0000_0000;
        let wd: u32 = (w0 as u32) ^ 0x002C_2C2C;
        let has_wd_comma: u32 = wd.wrapping_sub(0x0101_0101) & !wd & 0x0080_8080;
        if sep_err == 0 && has_wd_comma == 0 {
            let key: u32 = w1 as u32;
            let idx: usize = ((((w1 >> 8) as u8).wrapping_add((w1 >> 16) as u8)) & 31) as usize;
            let meta: u64 = MONTH_TABLE[idx];
            let y_raw: u32 = (w1 >> 32) as u32;
            let y_dig: u32 = y_raw.wrapping_sub(0x3030_3030);
            let bad_y: u32 = (y_dig | y_raw.wrapping_add(0x4646_4646)) & 0x8080_8080;
            let mut dhms_raw: u64 = (w0 >> 40) & 0xFFFF;
            dhms_raw |= ((w2 >> 8) & 0xFFFF) << 16;
            dhms_raw |= ((w2 >> 32) & 0xFFFF) << 32;
            dhms_raw |= ((w3 >> 16) & 0xFFFF) << 48;
            let dhms_dig: u64 = dhms_raw.wrapping_sub(0x3030_3030_3030_3030);
            let bad_dhms: u64 =
                (dhms_dig | dhms_raw.wrapping_add(0x4646_4646_4646_4646)) & 0x8080_8080_8080_8080;
            let mut err_mask: u64 = u64::from((meta as u32) ^ key);
            err_mask |= u64::from(bad_y);
            err_mask |= bad_dhms;
            if err_mask != 0 {
                return None;
            }
            let y_pairs: u32 = (y_dig.wrapping_mul(2561) >> 8) & 0x00FF_00FF;
            let year: u32 = y_pairs.wrapping_mul(6_553_601) >> 16;
            let dhms_vals: u64 = (dhms_dig.wrapping_mul(2561) >> 8) & 0x00FF_00FF_00FF_00FF;
            let adj: u64 = dhms_vals.wrapping_sub(1);
            let bad_range: u64 =
                (adj | adj.wrapping_add(0x7FC3_7FC4_7FE8_7FE1)) & 0x8000_8000_8000_8000;
            if bad_range != 0 || year < 1970 {
                return None;
            }
            let day: u32 = (dhms_vals & 0xFF) as u32;
            let hour: u32 = ((dhms_vals >> 16) & 0xFF) as u32;
            let minute: u32 = ((dhms_vals >> 32) & 0xFF) as u32;
            let second: u32 = (dhms_vals >> 48) as u32;
            let y: u32 = year - ((meta >> 32) as u32 & 1);
            let doy: u32 = ((meta >> 33) as u32) + day;
            let c: u32 = (y * 5_243) >> 19;
            let days: u64 = u64::from(((y * 1461) >> 2) - c + (c >> 2) + doy - 719_469);
            return Some(
                (days * 86_400 + u64::from(hour) * 3600)
                    + (u64::from(minute) * 60 + u64::from(second)),
            );
        }
    }
    parse_imf_fixdate_slow(bytes)
}

/// General fallback IMF-fixdate parser handling non-canonical whitespace or single-digit fields.
///
/// # Arguments
///
/// - `&[u8]` - Trimmed UTF-8 HTTP-date byte slice.
///
/// # Returns
///
/// - `Option<u64>` - Unix epoch seconds or `None` on malformed input.
#[cold]
#[inline(never)]
fn parse_imf_fixdate_slow(bytes: &[u8]) -> Option<u64> {
    let input: &str = from_utf8(bytes).ok()?;
    let (_, rest): (&str, &str) = input.split_once(',')?;
    let mut parts: SplitAsciiWhitespace<'_> = rest.split_ascii_whitespace();
    let day: u32 = parse_small_u64_ascii(parts.next()?.as_bytes())? as u32;
    let mon_str: &str = parts.next()?;
    let year: u64 = parse_small_u64_ascii(parts.next()?.as_bytes())?;
    let time_str: &str = parts.next()?;
    let tz: &str = parts.next()?;
    if parts.next().is_some() || !tz.eq_ignore_ascii_case(HTTP_DATE_TZ_GMT) {
        return None;
    }
    let mon_bytes: &[u8] = mon_str.as_bytes();
    let month_idx: usize = MONTH_NAMES
        .iter()
        .position(|name: &&[u8]| *name == mon_bytes)?;
    let month: u32 = (month_idx as u32) + 1;
    let mut tparts: Split<'_, char> = time_str.split(':');
    let hour: u64 = parse_small_u64_ascii(tparts.next()?.as_bytes())?;
    let minute: u64 = parse_small_u64_ascii(tparts.next()?.as_bytes())?;
    let second: u64 = parse_small_u64_ascii(tparts.next()?.as_bytes())?;
    if tparts.next().is_some()
        || !(1..=31).contains(&day)
        || year < 1970
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    let days: u64 = days_from_civil(year, month, day);
    Some(days * 86_400 + hour * 3600 + minute * 60 + second)
}

/// Converts a proleptic Gregorian `(year, month, day)` (`year >= 1970`) to days since `1970-01-01` (Howard Hinnant).
///
/// # Arguments
///
/// - `u64` - Full year (`>= 1970`, e.g. `2026`).
/// - `u32` - Month `1..=12`.
/// - `u32` - Day of month `1..=31`.
///
/// # Returns
///
/// - `u64` - Unsigned days since Unix epoch.
#[inline(always)]
fn days_from_civil(year: u64, month: u32, day: u32) -> u64 {
    let y: u64 = if month <= 2 { year - 1 } else { year };
    let era: u64 = y / 400;
    let yoe: u32 = (y - era * 400) as u32;
    let m_adj: u32 = if month > 2 { month - 3 } else { month + 9 };
    let doy: u32 = (153 * m_adj + 2) / 5 + day - 1;
    let doe: u32 = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + u64::from(doe) - 719_468
}
