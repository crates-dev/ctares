/// Days per month in a non-leap year indexed by `1..=12`.
pub(crate) const DAYS_IN_MONTH_COMMON: [u8; 13] =
    [0, 31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

/// Cumulative days before each month `1..=12` in a non-leap year.
pub(crate) const DAYS_BEFORE_MONTH_COMMON: [u16; 13] =
    [0, 0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];

/// Cumulative days before each March-based month `0..=11` (`Mar=0 .. Feb=11`).
pub(crate) const DAYS_BEFORE_MARCH_MONTH: [u16; 12] =
    [0, 31, 61, 92, 122, 153, 184, 214, 245, 275, 306, 337];

/// Maximum days since `1970-01-01` for the fast `1970..=2099` Gregorian path (`2099-12-31`).
pub(crate) const FAST_MAX_DAYS_2099: i64 = 47_481;

/// Maximum Unix timestamp in seconds for the fast `1970..=2099` Gregorian path (`2099-12-31T23:59:59Z`).
pub(crate) const FAST_MAX_SECS_2099: u64 = 4_102_444_799;

/// Precomputed two-digit little-endian packed ASCII `u16` lookup table for `00..=99`.
pub(crate) const DIGIT_PAIRS_U16: [u16; 100] = {
    let mut table: [u16; 100] = [0u16; 100];
    let mut i: usize = 0;
    while i < 100 {
        let hi: u8 = b'0' + (i / 10) as u8;
        let lo: u8 = b'0' + (i % 10) as u8;
        table[i] = u16::from_le_bytes([hi, lo]);
        i += 1;
    }
    table
};
