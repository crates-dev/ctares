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

/// Precomputed two-digit ASCII lookup table for `00..=99`.
pub(crate) const DIGIT_PAIRS: &[u8; 200] = b"\
0001020304050607080910111213141516171819\
2021222324252627282930313233343536373839\
4041424344454647484950515253545556575859\
6061626364656667686970717273747576777879\
8081828384858687888990919293949596979899";
