use super::*;

/// Abbreviated English weekday names as 3-byte ASCII arrays, indexed by weekday number.
pub(crate) const DAYS: [[u8; 3]; 7] = [
    *b"Sun", *b"Mon", *b"Tue", *b"Wed", *b"Thu", *b"Fri", *b"Sat",
];

/// Abbreviated English month names as 3-byte ASCII arrays, indexed by month number minus one.
pub(crate) const MONTHS: [[u8; 3]; 12] = [
    *b"Jan", *b"Feb", *b"Mar", *b"Apr", *b"May", *b"Jun", *b"Jul", *b"Aug", *b"Sep", *b"Oct",
    *b"Nov", *b"Dec",
];

/// Precomputed two-digit ASCII decimal pairs from `00` to `99`.
pub(crate) const DIGIT_PAIRS: &[u8; 200] = b"00010203040506070809\
10111213141516171819\
20212223242526272829\
30313233343536373839\
40414243444546474849\
50515253545556575859\
60616263646566676869\
70717273747576777879\
80818283848586878889\
90919293949596979899";

/// Precomputed two-digit ASCII decimal pairs (`00`..=`99`) packed as native-endian `u16`.
pub(crate) const DIGIT_PAIRS_U16: [u16; 100] = {
    let mut pairs: [u16; 100] = [0u16; 100];
    let mut i: usize = 0;
    while i < 100 {
        pairs[i] = u16::from_ne_bytes([DIGIT_PAIRS[i * 2], DIGIT_PAIRS[i * 2 + 1]]);
        i += 1;
    }
    pairs
};

/// ASCII digit zero byte.
pub(crate) const ASCII_ZERO: u8 = b'0';

/// ASCII dash byte separating date components.
pub(crate) const DATE_DASH: u8 = b'-';

/// ASCII space byte separating date and time components.
pub(crate) const DATE_TIME_SEP: u8 = b' ';

/// ASCII colon byte separating time components.
pub(crate) const TIME_COLON: u8 = b':';

/// ASCII dot byte separating seconds and fractional seconds.
pub(crate) const TIME_DOT: u8 = b'.';

/// ASCII comma byte used in RFC 1123 GMT formatting.
pub(crate) const GMT_COMMA: u8 = b',';

/// ASCII `'T'` separator used in RFC 3339 UTC timestamps.
pub(crate) const RFC3339_T_SEP: u8 = b'T';

/// ASCII `'Z'` UTC designator used in RFC 3339 timestamps.
pub(crate) const RFC3339_Z_SUFFIX: u8 = b'Z';

/// Trailing GMT zone suffix in RFC 1123 formatted timestamps.
pub(crate) const GMT_SUFFIX: [u8; 4] = *b" GMT";

/// Byte length of formatted `YYYY-MM-DD` buffers.
pub(crate) const DATE_BUF_LEN: usize = 10;

/// Byte length of formatted `YYYY-MM-DD HH:MM:SS` buffers.
pub(crate) const DATETIME_BUF_LEN: usize = 19;

/// Byte length of pre-dotted `YYYY-MM-DD HH:MM:SS.` prefix buffers.
pub(crate) const DATETIME_DOT_BUF_LEN: usize = 20;

/// Byte length of formatted RFC 3339 UTC `YYYY-MM-DDTHH:MM:SSZ` buffers.
pub(crate) const RFC3339_BUF_LEN: usize = 20;

/// Byte length of formatted RFC 1123 GMT buffers.
pub(crate) const GMT_BUF_LEN: usize = 29;

/// Byte length of formatted `YYYY-MM-DD HH:MM:SS.sss` buffers.
pub(crate) const DATETIME_MILLIS_BUF_LEN: usize = 23;

/// Byte length of formatted `YYYY-MM-DD HH:MM:SS.ssssss` buffers.
pub(crate) const DATETIME_MICROS_BUF_LEN: usize = 26;

/// Byte length of formatted RFC 3339 microsecond `YYYY-MM-DDTHH:MM:SS.ssssssZ` buffers.
pub(crate) const RFC3339_MICROS_BUF_LEN: usize = 27;

/// Number of milliseconds in one second.
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
pub(crate) const MILLIS_PER_SEC: u64 = 1_000;

/// Number of microseconds in one second.
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
pub(crate) const MICROS_PER_SEC: u64 = 1_000_000;

/// Exact fixed-point multiplier for `subsec_ns / 1_000_000` over `0..=999_999_999` (`>> 50`).
pub(crate) const DIV_MILLI_MUL: u64 = 1_125_899_907;

/// Right shift paired with `DIV_MILLI_MUL` for exact millisecond extraction.
pub(crate) const DIV_MILLI_SHIFT: u32 = 50;

/// Exact fixed-point multiplier for `n / 1_000` over `0..=999_999_999` (`>> 40`).
pub(crate) const DIV_MICRO_MUL: u64 = 1_099_511_628;

/// Right shift paired with `DIV_MICRO_MUL` for exact microsecond extraction.
pub(crate) const DIV_MICRO_SHIFT: u32 = 40;

/// Exact fixed-point multiplier for `us / 10_000` over `0..=999_999` (`>> 40`).
pub(crate) const DIV_10000_MUL: u64 = 109_951_163;

/// Right shift paired with `DIV_10000_MUL`.
pub(crate) const DIV_10000_SHIFT: u32 = 40;

/// Exact fixed-point multiplier for `n / 100` over `0..=9_999` (`>> 19`).
pub(crate) const DIV_100_MUL: u64 = 5_243;

/// Right shift paired with `DIV_100_MUL`.
pub(crate) const DIV_100_SHIFT: u32 = 19;

/// Exact Q64 reciprocal multiplier for `(subsec_ns << 32) / 1_000_000` (`>> 32`).
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
pub(crate) const NS_TO_MS_Q32_MUL: u128 = 18_446_744_073_710;

/// Exact Q64 reciprocal multiplier for `(subsec_ns << 32) / 1_000` (`>> 32`).
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
pub(crate) const NS_TO_US_Q32_MUL: u128 = 18_446_744_073_709_552;

/// Exact 32-bit reciprocal multiplier for `remaining_seconds / 3_600` over `0..=86_399` (`>> 28`).
pub(crate) const DIV_3600_MUL: u64 = 74_566;

/// Right shift paired with `DIV_3600_MUL`.
pub(crate) const DIV_3600_SHIFT: u32 = 28;

/// Exact 32-bit reciprocal multiplier for `n / 60` over `0..=3_599` (`>> 19`).
pub(crate) const DIV_60_MUL: u64 = 8_739;

/// Right shift paired with `DIV_60_MUL`.
pub(crate) const DIV_60_SHIFT: u32 = 19;

/// Number of seconds in one minute.
pub(crate) const SECONDS_PER_MINUTE: u64 = 60;

/// Number of seconds in one hour.
pub(crate) const SECONDS_PER_HOUR: u64 = 3_600;

/// Number of seconds in one day.
pub(crate) const SECONDS_PER_DAY: u64 = 86_400;

/// Number of hours in one day.
pub(crate) const HOURS_PER_DAY: u64 = 24;

/// Number of nanoseconds per second.
pub(crate) const NANOS_PER_SEC: u64 = 1_000_000_000;

/// Monotonic calibration window (`1ms`) before re-anchoring against `SystemTime::now()`.
pub(crate) const CLOCK_RESYNC_NS: u64 = 1_000_000;

/// Minimum elapsed wall-clock nanoseconds (`100us`) required to calibrate x86_64 TSC frequency.
#[cfg(target_arch = "x86_64")]
pub(crate) const X86_TSC_CALIB_MIN_NS: u64 = 100_000;

/// Maximum year formatted into fixed-width 4-digit buffers.
pub(crate) const MAX_FOUR_DIGIT_YEAR: u64 = 9_999;

/// Days offset between 0000-03-01 and 1970-01-01 in civil calendar arithmetic.
pub(crate) const HINNANT_EPOCH_OFFSET: u64 = 719_468;

/// Days in a 400-year Gregorian calendar era.
pub(crate) const DAYS_PER_ERA: u64 = 146_097;

/// Days in a 400-year Gregorian calendar era as `u32`.
pub(crate) const DAYS_PER_ERA_U32: u32 = 146_097;

/// Days in a 4-year cycle including one leap day.
pub(crate) const DAYS_PER_4_YEARS_PLUS_1: u32 = 1_461;

/// Fixed-point multiplier for dividing by `1461` in Neri-Schneider civil calendar arithmetic.
pub(crate) const EAF_YEAR_OF_CENTURY_MUL: u64 = 2_939_745;

/// Multiplier converting day-of-year to shifted month index in Neri-Schneider arithmetic.
pub(crate) const EAF_MONTH_MUL: u32 = 2_141;

/// Exact 32-bit fixed-point multiplier for dividing `0..=65535` by `EAF_MONTH_MUL` (`>> 26`).
pub(crate) const EAF_DAY_DIV_MUL: u32 = 31_345;

/// Right shift paired with `EAF_DAY_DIV_MUL` for exact day-of-month extraction.
pub(crate) const EAF_DAY_DIV_SHIFT: u32 = 26;

/// Maximum `days_since_epoch` supported by the single-step 64-bit division-free Neri-Schneider fast path.
pub(crate) const EAF_FAST_MAX_DAYS: u64 = 1_000_000_000;

/// Exact 64-bit fixed-point multiplier for `n1 / 146_097` (`>> 48`) over `days_since_epoch <= EAF_FAST_MAX_DAYS`.
pub(crate) const EAF_CENTURY_DIV_MUL: u64 = 1_926_630_778;

/// Right shift paired with `EAF_CENTURY_DIV_MUL`.
pub(crate) const EAF_CENTURY_DIV_SHIFT: u32 = 48;

/// Additive bias converting day-of-year to shifted month index in Neri-Schneider arithmetic.
pub(crate) const EAF_MONTH_BIAS: u32 = 197_913;

/// Shifted day-of-year threshold (`>= 306`) identifying January and February without waiting for `raw_month`.
pub(crate) const EAF_JAN_FEB_DOY_THRESHOLD: u32 = 306;

/// Folded Q32.32 per-day year-of-century slope (`4 * EAF_YEAR_OF_CENTURY_MUL`) for `1970..=2100-02-28`.
pub(crate) const FAST_1968_STEP_Q32: u64 = EAF_YEAR_OF_CENTURY_MUL * 4;

/// Folded Q32.32 epoch bias encoding `1968 << 32` plus `EAF_YEAR_OF_CENTURY_MUL * (4 * 671 + 3)`.
pub(crate) const FAST_1968_BIAS_Q32: u64 =
    (1_968u64 << 32) + EAF_YEAR_OF_CENTURY_MUL * (4 * 671 + 3);

/// Inclusive upper bound (`2100-02-28`) where every 4-year cycle from `1968-03-01` has exactly 1,461 days.
pub(crate) const FAST_2100_MAX_DAYS: u64 = 47_540;

/// Exact Ben Joffe 64-bit fixed-point year slope (`floor(2^66 / 1461) + 1`) for century-adjusted Julian days.
pub(crate) const JOFFE_YEAR_MUL: u64 = 50_504_432_782_230_121;

/// Exact Ben Joffe 64-bit fixed-point year bias (`floor(3 * 2^64 / 1461) + 1`).
pub(crate) const JOFFE_YEAR_BIAS: u64 = 37_878_324_586_672_591;

/// Precomputed `(month << 8) | day` lookup table indexed by shifted March-based day-of-year (`0..=365`).
pub(crate) const DOY_MONTH_DAY_LUT: [u16; 366] = {
    let mut table: [u16; 366] = [0u16; 366];
    let mut doy: u32 = 0;
    while doy < 366 {
        let n3: u32 = EAF_MONTH_MUL * doy + EAF_MONTH_BIAS;
        let raw_month: u32 = n3 >> 16;
        let day: u32 = (((n3 & 0xFFFF).wrapping_mul(EAF_DAY_DIV_MUL)) >> EAF_DAY_DIV_SHIFT) + 1;
        let is_jan_feb: u32 = if doy >= EAF_JAN_FEB_DOY_THRESHOLD {
            1
        } else {
            0
        };
        let month: u32 = raw_month - 12 * is_jan_feb;
        table[doy as usize] = ((month as u16) << 8) | (day as u16);
        doy += 1;
    }
    table
};

/// Odd modular multiplicative inverse of `25` modulo `2^64` for branchless divisibility checks.
pub(crate) const LEAP_INV_25: u64 = 0x8F5C_28F5_C28F_5C29;

/// Exact upper bound `u64::MAX / 25` paired with `LEAP_INV_25` for exact divisibility by `25`.
pub(crate) const LEAP_MAX_DIV_25: u64 = 0x0A3D_70A3_D70A_3D70;

/// Years in one Gregorian calendar era.
pub(crate) const YEARS_PER_ERA: u64 = 400;

/// Years in one Gregorian century.
pub(crate) const YEARS_PER_CENTURY: u64 = 100;

/// Byte length of all supported POSIX UTF-8 locale strings.
pub(crate) const LOCALE_BYTE_LEN: usize = 11;

/// Expected little-endian `u32` trailing four bytes (`"TF-8"`) of POSIX UTF-8 locale strings.
pub(crate) const UTF8_LOCALE_TAIL_U32: u32 = u32::from_le_bytes(*b"TF-8");

/// Multiply-shift perfect-hash factor mapping the first two locale bytes into `0..32`.
pub(crate) const LANG_HASH_MUL: u32 = 111;

/// Right shift paired with `LANG_HASH_MUL` for collision-free 32-slot locale hashing.
pub(crate) const LANG_HASH_SHIFT: u32 = 4;

/// Bitmask isolating the 5-bit slot index in `LANG_PREFIX_HASH_TABLE`.
pub(crate) const LANG_HASH_MASK: usize = 31;

/// Perfect-hash table of expected first 8 bytes (`"<ll>_<CC>.UT"`) for all 17 supported locales (`0` = empty).
pub(crate) const LANG_PREFIX_HASH_TABLE: [u64; 32] = [
    u64::from_le_bytes(*b"ar_SA.UT"),
    u64::from_le_bytes(*b"hi_IN.UT"),
    u64::from_le_bytes(*b"vi_VN.UT"),
    u64::from_le_bytes(*b"fr_FR.UT"),
    u64::from_le_bytes(*b"th_TH.UT"),
    u64::from_le_bytes(*b"de_DE.UT"),
    u64::from_le_bytes(*b"ru_RU.UT"),
    0,
    0,
    u64::from_le_bytes(*b"pt_PT.UT"),
    0,
    0,
    u64::from_le_bytes(*b"es_ES.UT"),
    0,
    u64::from_le_bytes(*b"zh_CN.UT"),
    u64::from_le_bytes(*b"ja_JP.UT"),
    0,
    0,
    0,
    u64::from_le_bytes(*b"fi_FI.UT"),
    0,
    0,
    u64::from_le_bytes(*b"ko_KR.UT"),
    0,
    u64::from_le_bytes(*b"it_IT.UT"),
    0,
    0,
    u64::from_le_bytes(*b"nl_NL.UT"),
    u64::from_le_bytes(*b"en_US.UT"),
    u64::from_le_bytes(*b"sv_SE.UT"),
    0,
    0,
];

/// Parallel table of [`Lang`] variants aligned with [`LANG_PREFIX_HASH_TABLE`].
pub(crate) const LANG_VARIANT_HASH_TABLE: [Lang; 32] = [
    Lang::ArSaUtf8,
    Lang::HiInUtf8,
    Lang::ViVnUtf8,
    Lang::FrFrUtf8,
    Lang::ThThUtf8,
    Lang::DeDeUtf8,
    Lang::RuRuUtf8,
    Lang::EnUsUtf8,
    Lang::EnUsUtf8,
    Lang::PtPtUtf8,
    Lang::EnUsUtf8,
    Lang::EnUsUtf8,
    Lang::EsEsUtf8,
    Lang::EnUsUtf8,
    Lang::ZhCnUtf8,
    Lang::JaJpUtf8,
    Lang::EnUsUtf8,
    Lang::EnUsUtf8,
    Lang::EnUsUtf8,
    Lang::FiFiUtf8,
    Lang::EnUsUtf8,
    Lang::EnUsUtf8,
    Lang::KoKrUtf8,
    Lang::EnUsUtf8,
    Lang::ItItUtf8,
    Lang::EnUsUtf8,
    Lang::EnUsUtf8,
    Lang::NlNlUtf8,
    Lang::EnUsUtf8,
    Lang::SvSeUtf8,
    Lang::EnUsUtf8,
    Lang::EnUsUtf8,
];

/// Environment variable holding the locale of the current session.
pub(crate) const LANG_ENV_VAR: &str = "LANG";

/// Human-readable name of the Arabic (Saudi Arabia) locale.
pub(crate) const LANG_AR_SA_NAME: &str = "العربية (السعودية)";

/// Human-readable name of the German (Germany) locale.
pub(crate) const LANG_DE_DE_NAME: &str = "Deutsch (Deutschland)";

/// Human-readable name of the English (United States) locale.
pub(crate) const LANG_EN_US_NAME: &str = "English (US)";

/// Human-readable name of the Spanish (Spain) locale.
pub(crate) const LANG_ES_ES_NAME: &str = "Español (España)";

/// Human-readable name of the Finnish (Finland) locale.
pub(crate) const LANG_FI_FI_NAME: &str = "Suomi (Suomi)";

/// Human-readable name of the French (France) locale.
pub(crate) const LANG_FR_FR_NAME: &str = "Français (France)";

/// Human-readable name of the Hindi (India) locale.
pub(crate) const LANG_HI_IN_NAME: &str = "हिन्दी (भारत)";

/// Human-readable name of the Italian (Italy) locale.
pub(crate) const LANG_IT_IT_NAME: &str = "Italiano (Italia)";

/// Human-readable name of the Japanese (Japan) locale.
pub(crate) const LANG_JA_JP_NAME: &str = "日本語 (日本)";

/// Human-readable name of the Korean (South Korea) locale.
pub(crate) const LANG_KO_KR_NAME: &str = "한국어 (한국)";

/// Human-readable name of the Dutch (Netherlands) locale.
pub(crate) const LANG_NL_NL_NAME: &str = "Nederlands (Nederland)";

/// Human-readable name of the Portuguese (Portugal) locale.
pub(crate) const LANG_PT_PT_NAME: &str = "Português (Portugal)";

/// Human-readable name of the Russian (Russia) locale.
pub(crate) const LANG_RU_RU_NAME: &str = "Русский (Россия)";

/// Human-readable name of the Swedish (Sweden) locale.
pub(crate) const LANG_SV_SE_NAME: &str = "Svenska (Sverige)";

/// Human-readable name of the Thai (Thailand) locale.
pub(crate) const LANG_TH_TH_NAME: &str = "ภาษาไทย (ประเทศไทย)";

/// Human-readable name of the Vietnamese (Vietnam) locale.
pub(crate) const LANG_VI_VN_NAME: &str = "Tiếng Việt (Việt Nam)";

/// Human-readable name of the Chinese (China) locale.
pub(crate) const LANG_ZH_CN_NAME: &str = "中文 (中国)";

/// Precomputed UTC offsets in seconds indexed by `Lang` discriminant.
pub(crate) const LANG_OFFSETS: [u64; 17] = [
    0, 28_800, 3_600, 3_600, 3_600, 3_600, 32_400, 32_400, 3_600, 10_800, 10_800, 19_800, 25_200,
    25_200, 3_600, 3_600, 3_600,
];
