/// Special value indicating no size limit for log files.
pub const DISABLE_LOG_FILE_SIZE: usize = 0;

/// Subdirectory name for trace logs.
pub const TRACE_DIR: &str = "trace";

/// Subdirectory name for debug logs.
pub const DEBUG_DIR: &str = "debug";

/// Subdirectory name for info logs.
pub const INFO_DIR: &str = "info";

/// Subdirectory name for warn logs.
pub const WARN_DIR: &str = "warn";

/// Subdirectory name for error logs.
pub const ERROR_DIR: &str = "error";

/// Default directory path for storing log files.
pub(crate) const DEFAULT_LOG_DIR: &str = "./logs";

/// File extension for log files.
pub(crate) const LOG_EXTENSION: &str = "log";

/// Default starting index number for log files.
pub(crate) const DEFAULT_LOG_FILE_START_IDX: usize = 1;

/// Default maximum size limit for log files in bytes.
pub(crate) const DEFAULT_LOG_FILE_SIZE: usize = 1_024_000_000;

/// Root path symbol.
pub(crate) const ROOT_PATH: &str = "/";

/// Dot symbol.
pub(crate) const POINT: &str = ".";

/// Dot ASCII byte used when scanning log filenames.
pub(crate) const POINT_BYTE: u8 = b'.';

/// Number of cache-line-isolated shards partitioning open append log file descriptors.
pub(crate) const LOG_CACHE_SHARDS: usize = 16;

/// Page-aligned capacity (8 KiB) of the per-thread ring buffer batching log writes.
pub(crate) const TLS_LOG_RING_CAPACITY: usize = 8192;

/// Maximum number of cached open append log file handles kept per shard.
pub(crate) const MAX_SHARD_LOG_FILES: usize = 4;

/// 64-bit FNV-1a offset basis used to map `(dir, base_path)` to a cache shard.
pub(crate) const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;

/// 64-bit FNV-1a prime multiplier for shard hashing.
pub(crate) const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// Line break byte.
pub(crate) const BR_BYTE: u8 = b'\n';

/// Carriage return byte.
pub(crate) const CR_BYTE: u8 = b'\r';

/// Carriage return trailing slice for single-line suffix stripping.
pub(crate) const CR_SUFFIX: &[u8] = b"\r";

/// ASCII digit zero byte.
pub(crate) const ASCII_ZERO: u8 = b'0';

/// ASCII dash separator used in formatted dates.
pub(crate) const DATE_DASH: u8 = b'-';

/// ASCII space separator used between formatted date and time.
pub(crate) const SPACE_BYTE: u8 = b' ';

/// Number of seconds in one calendar day.
pub(crate) const SECONDS_PER_DAY: u64 = 86_400;

/// Number of nanoseconds in one second for monotonic clock calibration.
#[cfg(target_arch = "aarch64")]
pub(crate) const NANOS_PER_SEC: u64 = 1_000_000_000;

/// Maximum year formatted in the fixed 4-digit stack buffer path.
pub(crate) const MAX_FOUR_DIGIT_YEAR: u64 = 9999;

/// Per-lane bitmask used to pack 64 NEON comparison bytes into one 64-bit bitmask.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const NEON_BIT_MASK: [u8; 16] =
    [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];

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
