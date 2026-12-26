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
        if bytes.len() != LOCALE_BYTE_LEN || &bytes[5..] != UTF8_LOCALE_SUFFIX {
            return None;
        }
        let prefix: [u8; 5] = [bytes[0], bytes[1], bytes[2], bytes[3], bytes[4]];
        match &prefix {
            LANG_EN_US_PREFIX => Some(Lang::EnUsUtf8),
            LANG_ZH_CN_PREFIX => Some(Lang::ZhCnUtf8),
            LANG_FR_FR_PREFIX => Some(Lang::FrFrUtf8),
            LANG_DE_DE_PREFIX => Some(Lang::DeDeUtf8),
            LANG_ES_ES_PREFIX => Some(Lang::EsEsUtf8),
            LANG_IT_IT_PREFIX => Some(Lang::ItItUtf8),
            LANG_JA_JP_PREFIX => Some(Lang::JaJpUtf8),
            LANG_KO_KR_PREFIX => Some(Lang::KoKrUtf8),
            LANG_PT_PT_PREFIX => Some(Lang::PtPtUtf8),
            LANG_RU_RU_PREFIX => Some(Lang::RuRuUtf8),
            LANG_AR_SA_PREFIX => Some(Lang::ArSaUtf8),
            LANG_HI_IN_PREFIX => Some(Lang::HiInUtf8),
            LANG_TH_TH_PREFIX => Some(Lang::ThThUtf8),
            LANG_VI_VN_PREFIX => Some(Lang::ViVnUtf8),
            LANG_NL_NL_PREFIX => Some(Lang::NlNlUtf8),
            LANG_SV_SE_PREFIX => Some(Lang::SvSeUtf8),
            LANG_FI_FI_PREFIX => Some(Lang::FiFiUtf8),
            _ => None,
        }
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
        (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
    }

    /// Gets the current time, including the date and time.
    ///
    /// # Returns
    ///
    /// - `String` - The formatted time as `YYYY-MM-DD HH:MM:SS`
    #[inline]
    pub fn time() -> String {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let _: u64 = cached_unix_sec(cache);
            unsafe { alloc_ascii_string(cache.datetime_dot_buf.as_ptr(), DATETIME_BUF_LEN) }
        })
    }

    /// Gets the current date and time as a zero-allocation 19-byte ASCII array (`YYYY-MM-DD HH:MM:SS`).
    ///
    /// # Returns
    ///
    /// - `[u8; 19]` - Fixed-width ASCII timestamp bytes.
    #[inline]
    pub fn time_bytes() -> [u8; 19] {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let _: u64 = cached_unix_sec(cache);
            let mut out: MaybeUninit<[u8; DATETIME_BUF_LEN]> = MaybeUninit::uninit();
            unsafe {
                copy_nonoverlapping(
                    cache.datetime_dot_buf.as_ptr(),
                    out.as_mut_ptr().cast::<u8>(),
                    DATETIME_BUF_LEN,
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
    #[inline]
    pub fn date() -> String {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let _: u64 = cached_unix_sec(cache);
            unsafe { alloc_ascii_string(cache.date_buf.as_ptr(), DATE_BUF_LEN) }
        })
    }

    /// Gets the current date as a zero-allocation 10-byte ASCII array (`YYYY-MM-DD`).
    ///
    /// # Returns
    ///
    /// - `[u8; 10]` - Fixed-width ASCII date bytes.
    #[inline]
    pub fn date_bytes() -> [u8; 10] {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let _: u64 = cached_unix_sec(cache);
            cache.date_buf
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
    #[inline]
    pub fn compute_date(days_since_epoch: u64) -> (u64, u64, u64) {
        let z: u64 = days_since_epoch.saturating_add(HINNANT_EPOCH_OFFSET);
        let era: u64 = z / DAYS_PER_ERA;
        let doe: u32 = (z - era * DAYS_PER_ERA) as u32;
        let n1: u32 = 4 * doe + 3;
        let century: u32 = n1 / DAYS_PER_ERA_U32;
        let day_of_century: u32 = (n1 - century * DAYS_PER_ERA_U32) >> 2;
        let n2: u32 = 4 * day_of_century + 3;
        let year_of_century: u32 = ((EAF_YEAR_OF_CENTURY_MUL * (n2 as u64)) >> 32) as u32;
        let doy: u32 = day_of_century - ((DAYS_PER_4_YEARS_PLUS_1 * year_of_century) >> 2);
        let n3: u32 = EAF_MONTH_MUL * doy + EAF_MONTH_BIAS;
        let raw_month: u32 = n3 >> 16;
        let day: u64 = ((n3 & 0xFFFF) / EAF_MONTH_MUL + 1) as u64;
        let is_jan_feb: u32 = u32::from(raw_month >= 13);
        let month: u64 = (raw_month - 12 * is_jan_feb) as u64;
        let year: u64 = era * YEARS_PER_ERA
            + (century as u64) * YEARS_PER_CENTURY
            + (year_of_century as u64)
            + (is_jan_feb as u64);
        (year, month, day)
    }

    /// Gets the current date and time in GMT format.
    ///
    /// # Returns
    ///
    /// - `String` - The current date and time in GMT format.
    #[inline]
    pub fn gmt() -> String {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let _: u64 = cached_unix_sec(cache);
            unsafe { alloc_ascii_string(cache.gmt_buf.as_ptr(), GMT_BUF_LEN) }
        })
    }

    /// Writes the current date and time (`YYYY-MM-DD HH:MM:SS`) directly into `dst` with zero allocation.
    ///
    /// # Arguments
    ///
    /// - `&mut [u8; 19]` - Destination ASCII byte buffer.
    #[inline]
    pub fn write_time_into(dst: &mut [u8; 19]) {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let _: u64 = cached_unix_sec(cache);
            unsafe {
                copy_nonoverlapping(
                    cache.datetime_dot_buf.as_ptr(),
                    dst.as_mut_ptr(),
                    DATETIME_BUF_LEN,
                );
            }
        })
    }

    /// Writes the current date (`YYYY-MM-DD`) directly into `dst` with zero allocation.
    ///
    /// # Arguments
    ///
    /// - `&mut [u8; 10]` - Destination ASCII byte buffer.
    #[inline]
    pub fn write_date_into(dst: &mut [u8; 10]) {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let _: u64 = cached_unix_sec(cache);
            *dst = cache.date_buf;
        })
    }

    /// Gets the current RFC 1123 GMT timestamp as a zero-allocation 29-byte ASCII array.
    ///
    /// # Returns
    ///
    /// - `[u8; 29]` - Fixed-width RFC 1123 GMT ASCII bytes.
    #[inline]
    pub fn gmt_bytes() -> [u8; 29] {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let _: u64 = cached_unix_sec(cache);
            cache.gmt_buf
        })
    }

    /// Writes the current RFC 1123 GMT timestamp directly into `dst` with zero allocation.
    ///
    /// # Arguments
    ///
    /// - `&mut [u8; 29]` - Destination ASCII byte buffer for zero-copy HTTP `Date` headers.
    #[inline]
    pub fn write_gmt_into(dst: &mut [u8; 29]) {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let _: u64 = cached_unix_sec(cache);
            *dst = cache.gmt_buf;
        })
    }

    /// Gets the current UTC timestamp in RFC 3339 format (`YYYY-MM-DDTHH:MM:SSZ`).
    ///
    /// # Returns
    ///
    /// - `String` - The formatted RFC 3339 UTC timestamp.
    #[inline]
    pub fn rfc3339() -> String {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let _: u64 = cached_unix_sec(cache);
            unsafe { alloc_ascii_string(cache.rfc3339_buf.as_ptr(), RFC3339_BUF_LEN) }
        })
    }

    /// Gets the current UTC RFC 3339 timestamp as a zero-allocation 20-byte ASCII array (`YYYY-MM-DDTHH:MM:SSZ`).
    ///
    /// # Returns
    ///
    /// - `[u8; 20]` - Fixed-width RFC 3339 UTC ASCII bytes.
    #[inline]
    pub fn rfc3339_bytes() -> [u8; 20] {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let _: u64 = cached_unix_sec(cache);
            cache.rfc3339_buf
        })
    }

    /// Writes the current UTC RFC 3339 timestamp (`YYYY-MM-DDTHH:MM:SSZ`) directly into `dst` with zero allocation.
    ///
    /// # Arguments
    ///
    /// - `&mut [u8; 20]` - Destination ASCII byte buffer.
    #[inline]
    pub fn write_rfc3339_into(dst: &mut [u8; 20]) {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let _: u64 = cached_unix_sec(cache);
            *dst = cache.rfc3339_buf;
        })
    }

    /// Gets the current UTC RFC 3339 timestamp with microseconds as a zero-allocation 27-byte ASCII array (`YYYY-MM-DDTHH:MM:SS.ssssssZ`).
    ///
    /// # Returns
    ///
    /// - `[u8; 27]` - Fixed-width RFC 3339 UTC microsecond ASCII bytes.
    #[inline]
    pub fn rfc3339_micros_bytes() -> [u8; 27] {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let (_, microseconds): (u64, u64) = cached_sec_and_subsec_us(cache);
            let mut out: MaybeUninit<[u8; RFC3339_MICROS_BUF_LEN]> = MaybeUninit::uninit();
            let dst: *mut u8 = out.as_mut_ptr().cast::<u8>();
            unsafe {
                copy_nonoverlapping(cache.rfc3339_buf.as_ptr(), dst, DATETIME_BUF_LEN);
                write_rfc3339_micros_tail_ptr(dst.add(DATETIME_BUF_LEN), microseconds);
                out.assume_init()
            }
        })
    }

    /// Writes the current UTC RFC 3339 timestamp with microseconds (`YYYY-MM-DDTHH:MM:SS.ssssssZ`) directly into `dst`.
    ///
    /// # Arguments
    ///
    /// - `&mut [u8; 27]` - Destination ASCII byte buffer.
    #[inline]
    pub fn write_rfc3339_micros_into(dst: &mut [u8; 27]) {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let (_, microseconds): (u64, u64) = cached_sec_and_subsec_us(cache);
            let dst_ptr: *mut u8 = dst.as_mut_ptr();
            unsafe {
                copy_nonoverlapping(cache.rfc3339_buf.as_ptr(), dst_ptr, DATETIME_BUF_LEN);
                write_rfc3339_micros_tail_ptr(dst_ptr.add(DATETIME_BUF_LEN), microseconds);
            }
        })
    }

    /// Gets the current UTC RFC 3339 timestamp with microseconds (`YYYY-MM-DDTHH:MM:SS.ssssssZ`).
    ///
    /// # Returns
    ///
    /// - `String` - The formatted RFC 3339 UTC microsecond timestamp.
    #[inline]
    pub fn rfc3339_micros() -> String {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let (_, microseconds): (u64, u64) = cached_sec_and_subsec_us(cache);
            let mut vec: Vec<u8> = Vec::with_capacity(RFC3339_MICROS_BUF_LEN);
            let dst: *mut u8 = vec.as_mut_ptr();
            unsafe {
                copy_nonoverlapping(cache.rfc3339_buf.as_ptr(), dst, DATETIME_BUF_LEN);
                write_rfc3339_micros_tail_ptr(dst.add(DATETIME_BUF_LEN), microseconds);
                vec.set_len(RFC3339_MICROS_BUF_LEN);
                String::from_utf8_unchecked(vec)
            }
        })
    }

    /// Gets the current year.
    ///
    /// # Returns
    ///
    /// - `u64` - The current year
    #[inline]
    pub fn year() -> u64 {
        now_cached_ymd().0
    }

    /// Gets the current month.
    ///
    /// # Returns
    ///
    /// - `u64` - The current month (1-12)
    #[inline]
    pub fn month() -> u64 {
        now_cached_ymd().1
    }

    /// Gets the current day.
    ///
    /// # Returns
    ///
    /// - `u64` - The current day of the month
    #[inline]
    pub fn day() -> u64 {
        now_cached_ymd().2
    }

    /// Gets the current hour.
    ///
    /// # Returns
    ///
    /// - `u64` - The current hour (0-23)
    #[inline]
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
    #[inline]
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
    #[inline]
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
    #[inline]
    pub fn millis() -> u64 {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            (cached_sec_and_subsec_ns(cache).1 * DIV_MILLI_MUL) >> DIV_MILLI_SHIFT
        })
    }

    /// Gets the current sub-second microseconds.
    ///
    /// # Returns
    ///
    /// - `u64` - Microseconds in current second (`0..=999_999`)
    #[inline]
    pub fn micros() -> u64 {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            cached_sec_and_subsec_us(cache).1
        })
    }

    /// Calculates the current year, month, day, hour, minute, second, millisecond and microsecond.
    ///
    /// # Returns
    ///
    /// - `(u64, u64, u64, u64, u64, u64, u64, u64)` - Calendar and sub-second components.
    #[inline]
    pub fn calculate_time() -> (u64, u64, u64, u64, u64, u64, u64, u64) {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let (_, nanoseconds): (u64, u64) = cached_sec_and_subsec_ns(cache);
            let milliseconds: u64 = (nanoseconds * DIV_MILLI_MUL) >> DIV_MILLI_SHIFT;
            let microseconds: u64 = (nanoseconds * DIV_MICRO_MUL) >> DIV_MICRO_SHIFT;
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
    #[inline]
    pub fn time_millis_bytes() -> [u8; 23] {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let (_, subsec_ns): (u64, u64) = cached_sec_and_subsec_ns(cache);
            let millisecond: u64 = (subsec_ns * DIV_MILLI_MUL) >> DIV_MILLI_SHIFT;
            let mut out: MaybeUninit<[u8; DATETIME_MILLIS_BUF_LEN]> = MaybeUninit::uninit();
            let dst: *mut u8 = out.as_mut_ptr().cast::<u8>();
            unsafe {
                copy_nonoverlapping(cache.datetime_dot_buf.as_ptr(), dst, DATETIME_DOT_BUF_LEN);
                write_three_digits_ptr(dst.add(DATETIME_DOT_BUF_LEN), millisecond);
                out.assume_init()
            }
        })
    }

    /// Gets the current time with milliseconds, including the date and time.
    ///
    /// # Returns
    ///
    /// - `String` - The formatted time as `YYYY-MM-DD HH:MM:SS.sss`
    #[inline]
    pub fn time_millis() -> String {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let (_, subsec_ns): (u64, u64) = cached_sec_and_subsec_ns(cache);
            let millisecond: u64 = (subsec_ns * DIV_MILLI_MUL) >> DIV_MILLI_SHIFT;
            let mut vec: Vec<u8> = Vec::with_capacity(DATETIME_MILLIS_BUF_LEN);
            let dst: *mut u8 = vec.as_mut_ptr();
            unsafe {
                copy_nonoverlapping(cache.datetime_dot_buf.as_ptr(), dst, DATETIME_DOT_BUF_LEN);
                write_three_digits_ptr(dst.add(DATETIME_DOT_BUF_LEN), millisecond);
                vec.set_len(DATETIME_MILLIS_BUF_LEN);
                String::from_utf8_unchecked(vec)
            }
        })
    }

    /// Writes the current time with milliseconds (`YYYY-MM-DD HH:MM:SS.sss`) directly into `dst` with zero allocation.
    ///
    /// # Arguments
    ///
    /// - `&mut [u8; 23]` - Destination ASCII byte buffer.
    #[inline]
    pub fn write_time_millis_into(dst: &mut [u8; 23]) {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let (_, subsec_ns): (u64, u64) = cached_sec_and_subsec_ns(cache);
            let millisecond: u64 = (subsec_ns * DIV_MILLI_MUL) >> DIV_MILLI_SHIFT;
            let dst_ptr: *mut u8 = dst.as_mut_ptr();
            unsafe {
                copy_nonoverlapping(
                    cache.datetime_dot_buf.as_ptr(),
                    dst_ptr,
                    DATETIME_DOT_BUF_LEN,
                );
                write_three_digits_ptr(dst_ptr.add(DATETIME_DOT_BUF_LEN), millisecond);
            }
        })
    }

    /// Gets the current time with microseconds as a zero-allocation 26-byte ASCII array (`YYYY-MM-DD HH:MM:SS.ssssss`).
    ///
    /// # Returns
    ///
    /// - `[u8; 26]` - Fixed-width microsecond timestamp bytes.
    #[inline]
    pub fn time_micros_bytes() -> [u8; 26] {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let (_, microseconds): (u64, u64) = cached_sec_and_subsec_us(cache);
            let mut out: MaybeUninit<[u8; DATETIME_MICROS_BUF_LEN]> = MaybeUninit::uninit();
            let dst: *mut u8 = out.as_mut_ptr().cast::<u8>();
            unsafe {
                copy_nonoverlapping(cache.datetime_dot_buf.as_ptr(), dst, DATETIME_DOT_BUF_LEN);
                write_six_digits_ptr(dst.add(DATETIME_DOT_BUF_LEN), microseconds);
                out.assume_init()
            }
        })
    }

    /// Writes the current time with microseconds (`YYYY-MM-DD HH:MM:SS.ssssss`) directly into `dst` with zero allocation.
    ///
    /// # Arguments
    ///
    /// - `&mut [u8; 26]` - Destination ASCII byte buffer.
    #[inline]
    pub fn write_time_micros_into(dst: &mut [u8; 26]) {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let (_, microseconds): (u64, u64) = cached_sec_and_subsec_us(cache);
            let dst_ptr: *mut u8 = dst.as_mut_ptr();
            unsafe {
                copy_nonoverlapping(
                    cache.datetime_dot_buf.as_ptr(),
                    dst_ptr,
                    DATETIME_DOT_BUF_LEN,
                );
                write_six_digits_ptr(dst_ptr.add(DATETIME_DOT_BUF_LEN), microseconds);
            }
        })
    }

    /// Gets the current time with microseconds, including the date and time.
    ///
    /// # Returns
    ///
    /// - `String` - The formatted time as `YYYY-MM-DD HH:MM:SS.ssssss`
    #[inline]
    pub fn time_micros() -> String {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let (_, microseconds): (u64, u64) = cached_sec_and_subsec_us(cache);
            let mut vec: Vec<u8> = Vec::with_capacity(DATETIME_MICROS_BUF_LEN);
            let dst: *mut u8 = vec.as_mut_ptr();
            unsafe {
                copy_nonoverlapping(cache.datetime_dot_buf.as_ptr(), dst, DATETIME_DOT_BUF_LEN);
                write_six_digits_ptr(dst.add(DATETIME_DOT_BUF_LEN), microseconds);
                vec.set_len(DATETIME_MICROS_BUF_LEN);
                String::from_utf8_unchecked(vec)
            }
        })
    }

    /// Gets the current timestamp in seconds since Unix epoch.
    ///
    /// # Returns
    ///
    /// - `u64` - The current timestamp in seconds
    #[inline]
    pub fn timestamp() -> u64 {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let secs: u64 = cached_unix_sec(cache);
            secs.saturating_add(cache.tz_offset)
        })
    }

    /// Gets the current timestamp in milliseconds since Unix epoch.
    ///
    /// # Returns
    ///
    /// - `u64` - The current timestamp in milliseconds
    #[inline]
    pub fn timestamp_millis() -> u64 {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let (secs, subsec_ns): (u64, u64) = cached_sec_and_subsec_ns(cache);
            let ms: u64 = (subsec_ns * DIV_MILLI_MUL) >> DIV_MILLI_SHIFT;
            secs.saturating_add(cache.tz_offset) * 1_000 + ms
        })
    }

    /// Gets the current timestamp in microseconds since Unix epoch.
    ///
    /// # Returns
    ///
    /// - `u64` - The current timestamp in microseconds
    #[inline]
    pub fn timestamp_micros() -> u64 {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let (secs, us): (u64, u64) = cached_sec_and_subsec_us(cache);
            secs.saturating_add(cache.tz_offset) * 1_000_000 + us
        })
    }

    /// Gets the current UTC Unix timestamp in whole seconds using the cached hardware tick anchor.
    ///
    /// # Returns
    ///
    /// - `u64` - Whole UTC seconds since `UNIX_EPOCH`.
    #[inline]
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
    #[inline]
    pub fn unix_millis() -> u64 {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let (secs, subsec_ns): (u64, u64) = cached_sec_and_subsec_ns(cache);
            secs * 1_000 + ((subsec_ns * DIV_MILLI_MUL) >> DIV_MILLI_SHIFT)
        })
    }

    /// Gets the current UTC Unix timestamp in microseconds using the fused Q32.32 hardware tick path.
    ///
    /// # Returns
    ///
    /// - `u64` - UTC microseconds since `UNIX_EPOCH`.
    #[inline]
    pub fn unix_micros() -> u64 {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let (secs, us): (u64, u64) = cached_sec_and_subsec_us(cache);
            secs * 1_000_000 + us
        })
    }

    /// Gets the current UTC Unix timestamp in nanoseconds using the cached hardware tick anchor.
    ///
    /// # Returns
    ///
    /// - `u64` - UTC nanoseconds since `UNIX_EPOCH`.
    #[inline]
    pub fn unix_nanos() -> u64 {
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            let (secs, subsec_ns): (u64, u64) = cached_sec_and_subsec_ns(cache);
            secs * NANOS_PER_SEC + subsec_ns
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
