use super::*;

/// Implementation of Display trait for Lang.
///
/// Provides a human-readable string representation for each language variant.
impl fmt::Display for Lang {
    /// Formats the language for display.
    ///
    /// # Arguments
    ///
    /// - `&mut fmt::Formatter` - The formatter to write to.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - The result of the formatting operation.
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let lang_str: &str = match self {
            Lang::EnUsUtf8 => LANG_EN_US_NAME,
            Lang::ZhCnUtf8 => LANG_ZH_CN_NAME,
            Lang::FrFrUtf8 => LANG_FR_FR_NAME,
            Lang::DeDeUtf8 => LANG_DE_DE_NAME,
            Lang::EsEsUtf8 => LANG_ES_ES_NAME,
            Lang::ItItUtf8 => LANG_IT_IT_NAME,
            Lang::JaJpUtf8 => LANG_JA_JP_NAME,
            Lang::KoKrUtf8 => LANG_KO_KR_NAME,
            Lang::PtPtUtf8 => LANG_PT_PT_NAME,
            Lang::RuRuUtf8 => LANG_RU_RU_NAME,
            Lang::ArSaUtf8 => LANG_AR_SA_NAME,
            Lang::HiInUtf8 => LANG_HI_IN_NAME,
            Lang::ThThUtf8 => LANG_TH_TH_NAME,
            Lang::ViVnUtf8 => LANG_VI_VN_NAME,
            Lang::NlNlUtf8 => LANG_NL_NL_NAME,
            Lang::SvSeUtf8 => LANG_SV_SE_NAME,
            Lang::FiFiUtf8 => LANG_FI_FI_NAME,
        };
        f.write_str(lang_str)
    }
}

/// Inherent implementation of [`Lang`].
impl Lang {
    /// Returns the UTC offset in seconds for the corresponding language.
    ///
    /// # Returns
    ///
    /// - `u64` - The UTC offset in seconds.
    #[inline]
    pub fn value(&self) -> u64 {
        LANG_OFFSETS[*self as usize]
    }

    /// Parses a POSIX UTF-8 locale byte slice into a `Lang` variant without allocation.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - The locale bytes to parse.
    ///
    /// # Returns
    ///
    /// - `Option<Self>` - The matched `Lang` variant, or `None` if unrecognized.
    #[inline]
    pub(crate) fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != LOCALE_BYTE_LEN {
            return None;
        }
        let ptr: *const u8 = bytes.as_ptr();
        let head: u64 = u64::from_le(unsafe { ptr.cast::<u64>().read_unaligned() });
        let tail: u32 = u32::from_le(unsafe { ptr.add(7).cast::<u32>().read_unaligned() });
        let slot: usize = ((((head as u32) & 0xFFFF).wrapping_mul(LANG_HASH_MUL) >> LANG_HASH_SHIFT)
            as usize)
            & LANG_HASH_MASK;
        let expected: u64 = LANG_PREFIX_HASH_TABLE[slot];
        if ((head ^ expected) | u64::from(tail ^ UTF8_LOCALE_TAIL_U32)) != 0 {
            return None;
        }
        Some(LANG_VARIANT_HASH_TABLE[slot])
    }

    /// Gets the time zone offset from the system environment variable.
    ///
    /// # Returns
    ///
    /// - `Lang` - The corresponding `Lang` value based on the `LANG` environment variable.
    #[inline]
    pub fn from_env_var() -> Lang {
        *CACHED_LANG.get_or_init(|| {
            env::var_os(LANG_ENV_VAR)
                .and_then(|value: OsString| Lang::from_bytes(value.as_encoded_bytes()))
                .unwrap_or_default()
        })
    }
}

/// Cached wall-clock formatting and Unix timestamp methods for [`SystemClock`].
impl SystemClock {
    /// Determines if a year is a leap year.
    ///
    /// # Arguments
    ///
    /// - `u64` - The year to check.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether the year is a leap year.
    #[inline]
    pub fn is_leap_year(year: u64) -> bool {
        let mask: u64 = if year.wrapping_mul(LEAP_INV_25) <= LEAP_MAX_DIV_25 {
            15
        } else {
            3
        };
        (year & mask) == 0
    }

    /// Gets the current time, including the date and time.
    ///
    /// # Returns
    ///
    /// - `String` - The formatted time as `YYYY-MM-DD HH:MM:SS`
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn time() -> String {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let _: u64 = cached_unix_sec(cache);
            unsafe { alloc_ascii_string_19(cache.datetime_dot_buf.bytes.as_ptr()) }
        })
    }

    /// Gets the current date and time as a zero-allocation 19-byte ASCII array (`YYYY-MM-DD HH:MM:SS`).
    ///
    /// # Returns
    ///
    /// - `[u8; 19]` - Fixed-width ASCII timestamp bytes.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn time_bytes() -> [u8; 19] {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let _: u64 = cached_unix_sec(cache);
            let mut out: MaybeUninit<[u8; DATETIME_BUF_LEN]> = MaybeUninit::uninit();
            unsafe {
                copy_non_overlapping_19(
                    cache.datetime_dot_buf.bytes.as_ptr(),
                    out.as_mut_ptr().cast::<u8>(),
                );
                out.assume_init()
            }
        })
    }

    /// Gets the current day, without the time.
    ///
    /// # Returns
    ///
    /// - `String` - The formatted date as `YYYY-MM-DD`
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn date() -> String {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let _: u64 = cached_unix_sec(cache);
            unsafe { alloc_ascii_string_10(cache.datetime_dot_buf.bytes.as_ptr()) }
        })
    }

    /// Gets the current date as a zero-allocation 10-byte ASCII array (`YYYY-MM-DD`).
    ///
    /// # Returns
    ///
    /// - `[u8; 10]` - Fixed-width ASCII date bytes.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn date_bytes() -> [u8; 10] {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let _: u64 = cached_unix_sec(cache);
            let mut out: MaybeUninit<[u8; DATE_BUF_LEN]> = MaybeUninit::uninit();
            unsafe {
                copy_non_overlapping_10(
                    cache.datetime_dot_buf.bytes.as_ptr(),
                    out.as_mut_ptr().cast::<u8>(),
                );
                out.assume_init()
            }
        })
    }

    /// Computes the year, month, and day from days since Unix epoch (1970-01-01).
    ///
    /// # Arguments
    ///
    /// - `u64` - Number of days since Unix epoch.
    ///
    /// # Returns
    ///
    /// - `(u64, u64, u64)` - Tuple containing year, month and day.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn compute_date(days_since_epoch: u64) -> (u64, u64, u64) {
        if days_since_epoch <= FAST_2100_MAX_DAYS {
            let prod: u64 = days_since_epoch
                .wrapping_mul(FAST_1968_STEP_Q32)
                .wrapping_add(FAST_1968_BIAS_Q32);
            let doy: u32 =
                ((u64::from(prod as u32) * u64::from(DAYS_PER_4_YEARS_PLUS_1)) >> 34) as u32;
            let md: u16 = unsafe { *DOY_MONTH_DAY_LUT.get_unchecked(doy as usize) };
            let year: u64 = (prod >> 32) + u64::from(doy >= EAF_JAN_FEB_DOY_THRESHOLD);
            let month: u64 = u64::from(md >> 8);
            let day: u64 = u64::from(md & 0xFF);
            return (year, month, day);
        }
        Self::compute_date_extended(days_since_epoch)
    }

    /// Extended civil-date conversion for `days_since_epoch > FAST_2100_MAX_DAYS`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Number of days since Unix epoch (`> 47_540`).
    ///
    /// # Returns
    ///
    /// - `(u64, u64, u64)` - Tuple containing year, month and day.
    #[cold]
    #[inline(never)]
    fn compute_date_extended(days_since_epoch: u64) -> (u64, u64, u64) {
        if days_since_epoch <= EAF_FAST_MAX_DAYS {
            let z: u64 = days_since_epoch + HINNANT_EPOCH_OFFSET;
            let n1: u64 = (z << 2) + 3;
            let century: u64 = n1.wrapping_mul(EAF_CENTURY_DIV_MUL) >> EAF_CENTURY_DIV_SHIFT;
            let day_of_century: u32 = ((n1 - century * DAYS_PER_ERA) >> 2) as u32;
            let n2: u32 = (day_of_century << 2) | 3;
            let prod: u64 = EAF_YEAR_OF_CENTURY_MUL * u64::from(n2);
            let year_of_century: u32 = (prod >> 32) as u32;
            let doy: u32 =
                ((u64::from(prod as u32) * u64::from(DAYS_PER_4_YEARS_PLUS_1)) >> 34) as u32;
            let md: u16 = unsafe { *DOY_MONTH_DAY_LUT.get_unchecked(doy as usize) };
            let month: u64 = u64::from(md >> 8);
            let day: u64 = u64::from(md & 0xFF);
            let year: u64 = century * YEARS_PER_CENTURY
                + u64::from(year_of_century)
                + u64::from(doy >= EAF_JAN_FEB_DOY_THRESHOLD);
            return (year, month, day);
        }
        Self::compute_date_large(days_since_epoch)
    }

    /// Cold fallback civil-date conversion for `days_since_epoch > EAF_FAST_MAX_DAYS`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Number of days since Unix epoch.
    ///
    /// # Returns
    ///
    /// - `(u64, u64, u64)` - Tuple containing year, month and day.
    #[cold]
    #[inline(never)]
    fn compute_date_large(days_since_epoch: u64) -> (u64, u64, u64) {
        let z: u64 = days_since_epoch.saturating_add(HINNANT_EPOCH_OFFSET);
        let era: u64 = z / DAYS_PER_ERA;
        let doe: u32 = (z - era * DAYS_PER_ERA) as u32;
        let n1: u32 = 4 * doe + 3;
        let century: u32 = n1 / DAYS_PER_ERA_U32;
        let day_of_century: u32 = (n1 - century * DAYS_PER_ERA_U32) >> 2;
        let n2: u32 = (day_of_century << 2) | 3;
        let prod: u64 = EAF_YEAR_OF_CENTURY_MUL * u64::from(n2);
        let year_of_century: u32 = (prod >> 32) as u32;
        let doy: u32 = ((u64::from(prod as u32) * u64::from(DAYS_PER_4_YEARS_PLUS_1)) >> 34) as u32;
        let md: u16 = unsafe { *DOY_MONTH_DAY_LUT.get_unchecked(doy as usize) };
        let month: u64 = u64::from(md >> 8);
        let day: u64 = u64::from(md & 0xFF);
        let year: u64 = era * YEARS_PER_ERA
            + u64::from(century) * YEARS_PER_CENTURY
            + u64::from(year_of_century)
            + u64::from(doy >= EAF_JAN_FEB_DOY_THRESHOLD);
        (year, month, day)
    }

    /// Gets the current date and time in GMT format.
    ///
    /// # Returns
    ///
    /// - `String` - The current date and time in GMT format.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn gmt() -> String {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let _: u64 = cached_unix_sec(cache);
            unsafe { alloc_ascii_string_29(cache.gmt_buf.bytes.as_ptr()) }
        })
    }

    /// Writes the current date and time (`YYYY-MM-DD HH:MM:SS`) directly into `dst` with zero allocation.
    ///
    /// # Arguments
    ///
    /// - `&mut [u8; 19]` - Destination ASCII byte buffer.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub fn write_time_into(dst: &mut [u8; 19]) {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let _: u64 = cached_unix_sec(cache);
            unsafe {
                copy_non_overlapping_19(cache.datetime_dot_buf.bytes.as_ptr(), dst.as_mut_ptr());
            }
        })
    }

    /// Writes the current date (`YYYY-MM-DD`) directly into `dst` with zero allocation.
    ///
    /// # Arguments
    ///
    /// - `&mut [u8; 10]` - Destination ASCII byte buffer.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub fn write_date_into(dst: &mut [u8; 10]) {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let _: u64 = cached_unix_sec(cache);
            unsafe {
                copy_non_overlapping_10(cache.datetime_dot_buf.bytes.as_ptr(), dst.as_mut_ptr());
            }
        })
    }

    /// Gets the current RFC 1123 GMT timestamp as a zero-allocation 29-byte ASCII array.
    ///
    /// # Returns
    ///
    /// - `[u8; 29]` - Fixed-width RFC 1123 GMT ASCII bytes.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn gmt_bytes() -> [u8; 29] {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let _: u64 = cached_unix_sec(cache);
            let mut out: MaybeUninit<[u8; GMT_BUF_LEN]> = MaybeUninit::uninit();
            unsafe {
                copy_non_overlapping_29(
                    cache.gmt_buf.bytes.as_ptr(),
                    out.as_mut_ptr().cast::<u8>(),
                );
                out.assume_init()
            }
        })
    }

    /// Writes the current RFC 1123 GMT timestamp directly into `dst` with zero allocation.
    ///
    /// # Arguments
    ///
    /// - `&mut [u8; 29]` - Destination ASCII byte buffer for zero-copy HTTP `Date` headers.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub fn write_gmt_into(dst: &mut [u8; 29]) {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let _: u64 = cached_unix_sec(cache);
            unsafe {
                copy_non_overlapping_29(cache.gmt_buf.bytes.as_ptr(), dst.as_mut_ptr());
            }
        })
    }

    /// Gets the current UTC timestamp in RFC 3339 format (`YYYY-MM-DDTHH:MM:SSZ`).
    ///
    /// # Returns
    ///
    /// - `String` - The formatted RFC 3339 UTC timestamp.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn rfc3339() -> String {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let _: u64 = cached_unix_sec(cache);
            unsafe { alloc_ascii_string_20(cache.rfc3339_buf.bytes.as_ptr()) }
        })
    }

    /// Gets the current UTC RFC 3339 timestamp as a zero-allocation 20-byte ASCII array (`YYYY-MM-DDTHH:MM:SSZ`).
    ///
    /// # Returns
    ///
    /// - `[u8; 20]` - Fixed-width RFC 3339 UTC ASCII bytes.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn rfc3339_bytes() -> [u8; 20] {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let _: u64 = cached_unix_sec(cache);
            let mut out: MaybeUninit<[u8; RFC3339_BUF_LEN]> = MaybeUninit::uninit();
            unsafe {
                copy_non_overlapping_20(
                    cache.rfc3339_buf.bytes.as_ptr(),
                    out.as_mut_ptr().cast::<u8>(),
                );
                out.assume_init()
            }
        })
    }

    /// Writes the current UTC RFC 3339 timestamp (`YYYY-MM-DDTHH:MM:SSZ`) directly into `dst` with zero allocation.
    ///
    /// # Arguments
    ///
    /// - `&mut [u8; 20]` - Destination ASCII byte buffer.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub fn write_rfc3339_into(dst: &mut [u8; 20]) {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let _: u64 = cached_unix_sec(cache);
            unsafe {
                copy_non_overlapping_20(cache.rfc3339_buf.bytes.as_ptr(), dst.as_mut_ptr());
            }
        })
    }

    /// Gets the current UTC RFC 3339 timestamp with microseconds as a zero-allocation 27-byte ASCII array (`YYYY-MM-DDTHH:MM:SS.ssssssZ`).
    ///
    /// # Returns
    ///
    /// - `[u8; 27]` - Fixed-width RFC 3339 UTC microsecond ASCII bytes.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn rfc3339_micros_bytes() -> [u8; 27] {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            refresh_rfc3339_micros_cache(cache);
            let mut out: MaybeUninit<[u8; RFC3339_MICROS_BUF_LEN]> = MaybeUninit::uninit();
            unsafe {
                copy_non_overlapping_27(
                    cache.rfc3339_micros_buf.bytes.as_ptr(),
                    out.as_mut_ptr().cast::<u8>(),
                );
                out.assume_init()
            }
        })
    }

    /// Writes the current UTC RFC 3339 timestamp with microseconds (`YYYY-MM-DDTHH:MM:SS.ssssssZ`) directly into `dst`.
    ///
    /// # Arguments
    ///
    /// - `&mut [u8; 27]` - Destination ASCII byte buffer.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn write_rfc3339_micros_into(dst: &mut [u8; 27]) {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            refresh_rfc3339_micros_cache(cache);
            unsafe {
                copy_non_overlapping_27(cache.rfc3339_micros_buf.bytes.as_ptr(), dst.as_mut_ptr());
            }
        })
    }

    /// Gets the current UTC RFC 3339 timestamp with microseconds (`YYYY-MM-DDTHH:MM:SS.ssssssZ`).
    ///
    /// # Returns
    ///
    /// - `String` - The formatted RFC 3339 UTC microsecond timestamp.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn rfc3339_micros() -> String {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            refresh_rfc3339_micros_cache(cache);
            unsafe { alloc_ascii_string_27(cache.rfc3339_micros_buf.bytes.as_ptr()) }
        })
    }

    /// Gets the current year.
    ///
    /// # Returns
    ///
    /// - `u64` - The current year
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub fn year() -> u64 {
        now_cached_ymd().0
    }

    /// Gets the current month.
    ///
    /// # Returns
    ///
    /// - `u64` - The current month (1-12)
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub fn month() -> u64 {
        now_cached_ymd().1
    }

    /// Gets the current day.
    ///
    /// # Returns
    ///
    /// - `u64` - The current day of the month
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub fn day() -> u64 {
        now_cached_ymd().2
    }

    /// Gets the current hour.
    ///
    /// # Returns
    ///
    /// - `u64` - The current hour (0-23)
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub fn hour() -> u64 {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let _: u64 = cached_unix_sec(cache);
            cache.local_hour
        })
    }

    /// Gets the current minute.
    ///
    /// # Returns
    ///
    /// - `u64` - The current minute (0-59)
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub fn minute() -> u64 {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let _: u64 = cached_unix_sec(cache);
            cache.minute
        })
    }

    /// Gets the current second.
    ///
    /// # Returns
    ///
    /// - `u64` - The current second (0-59)
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub fn second() -> u64 {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let _: u64 = cached_unix_sec(cache);
            cache.second
        })
    }

    /// Gets the current sub-second milliseconds.
    ///
    /// # Returns
    ///
    /// - `u64` - Milliseconds in current second (`0..=999`)
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn millis() -> u64 {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            cached_subsec_ms(cache)
        })
    }

    /// Gets the current sub-second microseconds.
    ///
    /// # Returns
    ///
    /// - `u64` - Microseconds in current second (`0..=999_999`)
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn micros() -> u64 {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            cached_subsec_us(cache)
        })
    }

    /// Calculates the current year, month, day, hour, minute, second, millisecond and microsecond.
    ///
    /// # Returns
    ///
    /// - `(u64, u64, u64, u64, u64, u64, u64, u64)` - Calendar and sub-second components.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn calculate_time() -> (u64, u64, u64, u64, u64, u64, u64, u64) {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let (milliseconds, microseconds): (u64, u64) = cached_subsec_ms_and_us(cache);
            let (year, month, day): (u64, u64, u64) = cache.ymd;
            (
                year,
                month,
                day,
                cache.local_hour,
                cache.minute,
                cache.second,
                milliseconds,
                microseconds,
            )
        })
    }

    /// Gets the current time with milliseconds as a zero-allocation 23-byte ASCII array (`YYYY-MM-DD HH:MM:SS.sss`).
    ///
    /// # Returns
    ///
    /// - `[u8; 23]` - Fixed-width millisecond timestamp bytes.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn time_millis_bytes() -> [u8; 23] {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            refresh_time_millis_cache(cache);
            let mut out: MaybeUninit<[u8; DATETIME_MILLIS_BUF_LEN]> = MaybeUninit::uninit();
            unsafe {
                copy_non_overlapping_23(
                    cache.datetime_millis_buf.bytes.as_ptr(),
                    out.as_mut_ptr().cast::<u8>(),
                );
                out.assume_init()
            }
        })
    }

    /// Gets the current time with milliseconds, including the date and time.
    ///
    /// # Returns
    ///
    /// - `String` - The formatted time as `YYYY-MM-DD HH:MM:SS.sss`
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn time_millis() -> String {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            refresh_time_millis_cache(cache);
            unsafe { alloc_ascii_string_23(cache.datetime_millis_buf.bytes.as_ptr()) }
        })
    }

    /// Writes the current time with milliseconds (`YYYY-MM-DD HH:MM:SS.sss`) directly into `dst` with zero allocation.
    ///
    /// # Arguments
    ///
    /// - `&mut [u8; 23]` - Destination ASCII byte buffer.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn write_time_millis_into(dst: &mut [u8; 23]) {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            refresh_time_millis_cache(cache);
            unsafe {
                copy_non_overlapping_23(cache.datetime_millis_buf.bytes.as_ptr(), dst.as_mut_ptr());
            }
        })
    }

    /// Gets the current time with microseconds as a zero-allocation 26-byte ASCII array (`YYYY-MM-DD HH:MM:SS.ssssss`).
    ///
    /// # Returns
    ///
    /// - `[u8; 26]` - Fixed-width microsecond timestamp bytes.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn time_micros_bytes() -> [u8; 26] {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            refresh_time_micros_cache(cache);
            let mut out: MaybeUninit<[u8; DATETIME_MICROS_BUF_LEN]> = MaybeUninit::uninit();
            unsafe {
                copy_non_overlapping_26(
                    cache.datetime_micros_buf.bytes.as_ptr(),
                    out.as_mut_ptr().cast::<u8>(),
                );
                out.assume_init()
            }
        })
    }

    /// Writes the current time with microseconds (`YYYY-MM-DD HH:MM:SS.ssssss`) directly into `dst` with zero allocation.
    ///
    /// # Arguments
    ///
    /// - `&mut [u8; 26]` - Destination ASCII byte buffer.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn write_time_micros_into(dst: &mut [u8; 26]) {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            refresh_time_micros_cache(cache);
            unsafe {
                copy_non_overlapping_26(cache.datetime_micros_buf.bytes.as_ptr(), dst.as_mut_ptr());
            }
        })
    }

    /// Gets the current time with microseconds, including the date and time.
    ///
    /// # Returns
    ///
    /// - `String` - The formatted time as `YYYY-MM-DD HH:MM:SS.ssssss`
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn time_micros() -> String {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            refresh_time_micros_cache(cache);
            unsafe { alloc_ascii_string_26(cache.datetime_micros_buf.bytes.as_ptr()) }
        })
    }

    /// Gets the current timestamp in seconds since Unix epoch.
    ///
    /// # Returns
    ///
    /// - `u64` - The current timestamp in seconds
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub fn timestamp() -> u64 {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let _: u64 = cached_unix_sec(cache);
            cache.anchor_local_sec
        })
    }

    /// Gets the current timestamp in milliseconds since Unix epoch.
    ///
    /// # Returns
    ///
    /// - `u64` - The current timestamp in milliseconds
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn timestamp_millis() -> u64 {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let ms: u64 = cached_subsec_ms(cache);
            cache.anchor_local_ms + ms
        })
    }

    /// Gets the current timestamp in microseconds since Unix epoch.
    ///
    /// # Returns
    ///
    /// - `u64` - The current timestamp in microseconds
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub fn timestamp_micros() -> u64 {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let us: u64 = cached_subsec_us(cache);
            cache.anchor_local_us + us
        })
    }

    /// Gets the current UTC Unix timestamp in whole seconds using the cached hardware tick anchor.
    ///
    /// # Returns
    ///
    /// - `u64` - Whole UTC seconds since `UNIX_EPOCH`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub fn unix_secs() -> u64 {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            cached_unix_sec(cache)
        })
    }

    /// Gets the current UTC Unix timestamp in milliseconds using the cached hardware tick anchor.
    ///
    /// # Returns
    ///
    /// - `u64` - UTC milliseconds since `UNIX_EPOCH`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn unix_millis() -> u64 {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let ms: u64 = cached_subsec_ms(cache);
            cache.anchor_unix_ms + ms
        })
    }

    /// Gets the current UTC Unix timestamp in microseconds using the fused Q32.32 hardware tick path.
    ///
    /// # Returns
    ///
    /// - `u64` - UTC microseconds since `UNIX_EPOCH`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn unix_micros() -> u64 {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let us: u64 = cached_subsec_us(cache);
            cache.anchor_unix_us + us
        })
    }

    /// Gets the current UTC Unix timestamp in nanoseconds using the cached hardware tick anchor.
    ///
    /// # Returns
    ///
    /// - `u64` - UTC nanoseconds since `UNIX_EPOCH`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn unix_nanos() -> u64 {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            cached_unix_ns(cache)
        })
    }
}

/// Implementation of FromStr trait for Lang.
impl FromStr for Lang {
    /// The error type for parsing operations.
    type Err = ();

    /// Parses a string into a Lang variant.
    ///
    /// # Arguments
    ///
    /// - `&str` - The string to parse.
    ///
    /// # Returns
    ///
    /// - `Result<Self, Self::Err>` - The parsed Lang variant or an error.
    #[inline]
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_bytes(s.as_bytes()).ok_or(())
    }
}
