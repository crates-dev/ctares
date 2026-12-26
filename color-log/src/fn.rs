use super::*;

/// Writes a two-digit decimal integer (`00`..=`99`) into `buf` starting at `pos`.
///
/// # Arguments
///
/// - `&mut [u8]` - Destination ASCII byte buffer.
/// - `usize` - Starting write index.
/// - `u64` - Value in `0..=99` to format.
#[inline(always)]
fn write_two_digits(buf: &mut [u8], pos: usize, value: u64) {
    let idx: usize = (value as usize) * 2;
    buf[pos] = DIGIT_PAIRS[idx];
    buf[pos + 1] = DIGIT_PAIRS[idx + 1];
}

/// Writes a four-digit decimal integer (`0000`..=`9999`) into `buf` starting at `pos`.
///
/// # Arguments
///
/// - `&mut [u8]` - Destination ASCII byte buffer.
/// - `usize` - Starting write index.
/// - `u64` - Value in `0..=9999` to format.
#[inline(always)]
fn write_four_digits(buf: &mut [u8], pos: usize, value: u64) {
    write_two_digits(buf, pos, value / 100);
    write_two_digits(buf, pos + 2, value % 100);
}

/// Appends a base-10 `usize` directly into `buf` without `core::fmt` overhead.
///
/// # Arguments
///
/// - `&mut String` - Destination string buffer.
/// - `usize` - Integer value to append.
#[inline(always)]
fn push_usize_ascii(buf: &mut String, mut value: usize) {
    let mut tmp: [u8; 20] = [0u8; 20];
    let mut pos: usize = 20;
    loop {
        pos -= 1;
        tmp[pos] = ASCII_ZERO + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    let digits: &str = unsafe { from_utf8_unchecked(&tmp[pos..]) };
    buf.push_str(digits);
}

/// Appends a formatted log file suffix (`/<date>.<idx>.log`) directly into `buf`.
///
/// # Arguments
///
/// - `&mut String` - Destination path buffer.
/// - `&str` - Pre-formatted current date (`YYYY-MM-DD`).
/// - `usize` - Rotation index number.
#[inline(always)]
fn append_log_file_name(buf: &mut String, date_str: &str, idx: usize) {
    buf.push_str(ROOT_PATH);
    buf.push_str(date_str);
    buf.push_str(POINT);
    push_usize_ascii(buf, idx);
    buf.push_str(POINT);
    buf.push_str(LOG_EXTENSION);
}

/// Extracts the second element (index number) from log filenames in a directory.
///
/// # Arguments
///
/// - `&str` - The directory path to scan for log files.
///
/// # Returns
///
/// - `usize` - The extracted index number or default start index.
pub(crate) fn get_second_element_from_filename(dir_path: &str) -> usize {
    let mut res_idx: usize = DEFAULT_LOG_FILE_START_IDX;
    if let Ok(entries) = read_dir(dir_path) {
        for entry in entries.filter_map(Result::ok) {
            let os_name: OsString = entry.file_name();
            let bytes: &[u8] = os_name.as_encoded_bytes();
            let mut pos: usize = 0;
            let len: usize = bytes.len();
            while pos < len && bytes[pos] != POINT_BYTE {
                pos += 1;
            }
            if pos >= len {
                continue;
            }
            pos += 1;
            let mut val: usize = 0;
            let mut valid: bool = false;
            while pos < len && bytes[pos] != POINT_BYTE {
                let digit: u8 = bytes[pos].wrapping_sub(ASCII_ZERO);
                if digit > 9 {
                    valid = false;
                    break;
                }
                val = match val
                    .checked_mul(10)
                    .and_then(|v: usize| v.checked_add(digit as usize))
                {
                    Some(next) => next,
                    None => {
                        valid = false;
                        break;
                    }
                };
                valid = true;
                pos += 1;
            }
            if valid {
                res_idx = val.max(res_idx);
            }
        }
    }
    res_idx.max(DEFAULT_LOG_FILE_START_IDX)
}

/// Populates `date_buf` with cached `YYYY-MM-DD` for `day_num`.
///
/// # Arguments
///
/// - `u64` - Whole UTC days since Unix epoch.
/// - `&mut [u8; 10]` - Destination 10-byte ASCII date buffer.
#[inline(always)]
fn fill_cached_date(day_num: u64, date_buf: &mut [u8; 10]) {
    LOG_TIME_CACHE.with(|cell: &UnsafeCell<LogTimeCache>| {
        let cache: &mut LogTimeCache = unsafe { &mut *cell.get() };
        if cache.day == day_num {
            *date_buf = cache.date_buf;
            return;
        }
        let (year, month, day): (u64, u64, u64) = SystemClock::compute_date(day_num);
        let clamped_year: u64 = year.min(MAX_FOUR_DIGIT_YEAR);
        write_four_digits(&mut cache.date_buf, 0, clamped_year);
        cache.date_buf[4] = DATE_DASH;
        write_two_digits(&mut cache.date_buf, 5, month);
        cache.date_buf[7] = DATE_DASH;
        write_two_digits(&mut cache.date_buf, 8, day);
        cache.day = day_num;
        *date_buf = cache.date_buf;
    });
}

/// Builds the full log file path and parent directory length for a `(system_dir, base_path, date_str, idx)` tuple.
///
/// # Arguments
///
/// - `&str` - The level subdirectory path.
/// - `&str` - The base directory path for logs.
/// - `&str` - Formatted `YYYY-MM-DD` date string.
/// - `usize` - Rotation index number.
///
/// # Returns
///
/// - `(String, usize)` - Complete path to the target log file and parent directory prefix length.
#[inline(always)]
fn build_log_file_path(
    system_dir: &str,
    base_path: &str,
    date_str: &str,
    idx: usize,
) -> (String, usize) {
    let base_trimmed: &str = base_path.trim_end_matches(ROOT_PATH);
    let dir_trimmed: &str = system_dir
        .trim_start_matches(ROOT_PATH)
        .trim_end_matches(ROOT_PATH);
    let capacity: usize = base_trimmed.len() + dir_trimmed.len() + date_str.len() * 2 + 24;
    let mut combined_path: String = String::with_capacity(capacity);
    combined_path.push_str(base_trimmed);
    if !system_dir.starts_with(ROOT_PATH) {
        combined_path.push_str(ROOT_PATH);
    }
    combined_path.push_str(dir_trimmed);
    combined_path.push_str(ROOT_PATH);
    combined_path.push_str(date_str);
    let dir_prefix_len: usize = combined_path.len();
    append_log_file_name(&mut combined_path, date_str, idx);
    (combined_path, dir_prefix_len)
}

/// Opens a log file in append mode, creating `dir_path` lazily if missing.
///
/// # Arguments
///
/// - `&str` - Target log file path.
/// - `&str` - Parent directory path to create on `NotFound`.
///
/// # Returns
///
/// - `Result<File, Error>` - Opened append-mode file handle or I/O error.
#[inline(always)]
fn open_append_file(path: &str, dir_path: &str) -> Result<File, Error> {
    let open_result: Result<File, Error> = OpenOptions::new().create(true).append(true).open(path);
    match open_result {
        Ok(file) => Ok(file),
        Err(err) if err.kind() == ErrorKind::NotFound => {
            let _: Result<(), Error> = create_dir_all(dir_path);
            OpenOptions::new().create(true).append(true).open(path)
        }
        Err(err) => Err(err),
    }
}

/// Resolves log file path, parent directory length, active index, and existing file byte size for a directory and day.
///
/// # Arguments
///
/// - `&str` - Subdirectory for the log level.
/// - `&str` - Base log directory path.
/// - `&str` - Formatted date string.
/// - `usize` - Maximum file size limit in bytes.
///
/// # Returns
///
/// - `(String, usize, usize, usize)` - Tuple of `(file_path, dir_prefix_len, rotation_idx, current_file_size)`.
fn resolve_log_path_and_meta(
    system_dir: &str,
    base_path: &str,
    date_str: &str,
    limit_file_size: usize,
) -> (String, usize, usize, usize) {
    let base_trimmed: &str = base_path.trim_end_matches(ROOT_PATH);
    let dir_trimmed: &str = system_dir
        .trim_start_matches(ROOT_PATH)
        .trim_end_matches(ROOT_PATH);
    let capacity: usize = base_trimmed.len() + dir_trimmed.len() + date_str.len() * 2 + 24;
    let mut combined_path: String = String::with_capacity(capacity);
    combined_path.push_str(base_trimmed);
    if !system_dir.starts_with(ROOT_PATH) {
        combined_path.push_str(ROOT_PATH);
    }
    combined_path.push_str(dir_trimmed);
    combined_path.push_str(ROOT_PATH);
    combined_path.push_str(date_str);
    let dir_prefix_len: usize = combined_path.len();
    let idx: usize = get_second_element_from_filename(&combined_path);
    append_log_file_name(&mut combined_path, date_str, idx);
    let file_size: usize = metadata(&combined_path)
        .map(|info: Metadata| info.len())
        .unwrap_or_default() as usize;
    if file_size <= limit_file_size {
        return (combined_path, dir_prefix_len, idx, file_size);
    }
    combined_path.truncate(dir_prefix_len);
    let next_idx: usize = idx + 1;
    append_log_file_name(&mut combined_path, date_str, next_idx);
    (combined_path, dir_prefix_len, next_idx, 0)
}

/// Reads the ARMv8 virtual counter (`cntvct_el0`) in userspace without entering the kernel.
///
/// # Returns
///
/// - `u64` - Current monotonic hardware counter tick value.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
fn read_hw_counter() -> u64 {
    let cnt: u64;
    // SAFETY: `cntvct_el0` is an unprivileged read-only architectural counter on aarch64.
    unsafe {
        asm!("mrs {}, cntvct_el0", out(reg) cnt, options(nomem, nostack, preserves_flags));
    }
    cnt
}

/// Reads the ARMv8 counter frequency (`cntfrq_el0`) in ticks per second.
///
/// # Returns
///
/// - `u64` - Counter frequency in Hz.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
fn read_hw_freq() -> u64 {
    let freq: u64;
    // SAFETY: `cntfrq_el0` is an unprivileged read-only architectural register on aarch64.
    unsafe {
        asm!("mrs {}, cntfrq_el0", out(reg) freq, options(nomem, nostack, preserves_flags));
    }
    freq
}

/// Re-anchors the per-thread UTC day cache against `SystemTime::now()` on the cold calibration path.
///
/// # Arguments
///
/// - `&mut LogTimeCache` - Thread-local time cache to refresh.
/// - `u64` - Hardware counter reading at calibration time.
///
/// # Returns
///
/// - `u64` - Current whole UTC days since `UNIX_EPOCH`.
#[cfg(target_arch = "aarch64")]
#[cold]
#[inline(never)]
fn reanchor_utc_day_slow(cache: &mut LogTimeCache, ticks: u64) -> u64 {
    let freq: u64 = read_hw_freq();
    let base_ns: u64 = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64;
    let total_sec: u64 = base_ns / NANOS_PER_SEC;
    let day_num: u64 = total_sec / SECONDS_PER_DAY;
    let sec_in_day: u64 = total_sec - day_num * SECONDS_PER_DAY;
    let subsec_ns: u64 = base_ns - total_sec * NANOS_PER_SEC;
    let rem_ns_to_day: u64 =
        (SECONDS_PER_DAY - 1 - sec_in_day) * NANOS_PER_SEC + (NANOS_PER_SEC - subsec_ns);
    let max_resync: u64 = (freq / 1_000).max(1);
    let ticks_to_day: u64 =
        (((rem_ns_to_day as u128) * (freq as u128)) / (NANOS_PER_SEC as u128)) as u64;
    cache.anchor_ticks = ticks;
    cache.resync_ticks = max_resync.min(ticks_to_day);
    cache.utc_day = day_num;
    day_num
}

/// Returns the current whole UTC day index since `UNIX_EPOCH` using a 1ms-calibrated monotonic clock on `aarch64`.
///
/// # Returns
///
/// - `u64` - Whole UTC days since `UNIX_EPOCH`.
#[inline(always)]
fn cached_utc_day() -> u64 {
    #[cfg(target_arch = "aarch64")]
    {
        let ticks: u64 = read_hw_counter();
        LOG_TIME_CACHE.with(|cell: &UnsafeCell<LogTimeCache>| {
            // SAFETY: `LOG_TIME_CACHE` is thread-local and never re-entrantly borrowed.
            let cache: &mut LogTimeCache = unsafe { &mut *cell.get() };
            if ticks.wrapping_sub(cache.anchor_ticks) < cache.resync_ticks {
                return cache.utc_day;
            }
            reanchor_utc_day_slow(cache, ticks)
        })
    }
    #[cfg(not(target_arch = "aarch64"))]
    {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
            / SECONDS_PER_DAY
    }
}

/// Checks whether `bytes` contains an ASCII newline (`\n`), accelerated with 32B unrolled NEON/SSE2 SIMD.
///
/// # Arguments
///
/// - `&[u8]` - Byte slice to inspect.
///
/// # Returns
///
/// - `bool` - `true` iff `\n` appears in `bytes`.
#[inline(always)]
fn contains_newline_fast(bytes: &[u8]) -> bool {
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    {
        let len: usize = bytes.len();
        if len >= 16 {
            let ptr: *const u8 = bytes.as_ptr();
            // SAFETY: `len >= 16` guarantees all 16-byte loads within `0..len` are in bounds.
            unsafe {
                let nl: uint8x16_t = vdupq_n_u8(BR_BYTE);
                let mut acc: uint8x16_t = vceqq_u8(vld1q_u8(ptr.add(len - 16)), nl);
                let mut off: usize = 0;
                while off + 32 < len {
                    let e0: uint8x16_t = vceqq_u8(vld1q_u8(ptr.add(off)), nl);
                    let e1: uint8x16_t = vceqq_u8(vld1q_u8(ptr.add(off + 16)), nl);
                    acc = vorrq_u8(acc, vorrq_u8(e0, e1));
                    off += 32;
                }
                while off + 16 < len {
                    acc = vorrq_u8(acc, vceqq_u8(vld1q_u8(ptr.add(off)), nl));
                    off += 16;
                }
                return vmaxvq_u8(acc) != 0;
            }
        }
    }
    #[cfg(target_arch = "x86_64")]
    {
        let len: usize = bytes.len();
        if len >= 16 {
            let ptr: *const u8 = bytes.as_ptr();
            // SAFETY: `len >= 16` guarantees all 16-byte loads within `0..len` are in bounds.
            unsafe {
                let nl: __m128i = _mm_set1_epi8(BR_BYTE as i8);
                let mut acc: __m128i =
                    _mm_cmpeq_epi8(_mm_loadu_si128(ptr.add(len - 16).cast::<__m128i>()), nl);
                let mut off: usize = 0;
                while off + 32 < len {
                    let e0: __m128i =
                        _mm_cmpeq_epi8(_mm_loadu_si128(ptr.add(off).cast::<__m128i>()), nl);
                    let e1: __m128i =
                        _mm_cmpeq_epi8(_mm_loadu_si128(ptr.add(off + 16).cast::<__m128i>()), nl);
                    acc = _mm_or_si128(acc, _mm_or_si128(e0, e1));
                    off += 32;
                }
                while off + 16 < len {
                    acc = _mm_or_si128(
                        acc,
                        _mm_cmpeq_epi8(_mm_loadu_si128(ptr.add(off).cast::<__m128i>()), nl),
                    );
                    off += 16;
                }
                return _mm_movemask_epi8(acc) != 0;
            }
        }
    }
    bytes.contains(&BR_BYTE)
}

/// Refreshes the cached `"YYYY-MM-DD HH:MM:SS "` prefix for `local_seconds` on the cold 1-second miss path.
///
/// # Arguments
///
/// - `&mut LogTimeCache` - Thread-local time cache to update.
/// - `u64` - Current local Unix timestamp in seconds.
#[cold]
#[inline(never)]
fn refresh_ts_cache(cache: &mut LogTimeCache, local_seconds: u64) {
    let (year, month, day, hour, minute, second, _, _): (u64, u64, u64, u64, u64, u64, u64, u64) =
        SystemClock::calculate_time();
    let clamped_year: u64 = year.min(MAX_FOUR_DIGIT_YEAR);
    write_four_digits(&mut cache.ts_buf, 0, clamped_year);
    cache.ts_buf[4] = DATE_DASH;
    write_two_digits(&mut cache.ts_buf, 5, month);
    cache.ts_buf[7] = DATE_DASH;
    write_two_digits(&mut cache.ts_buf, 8, day);
    cache.ts_buf[10] = SPACE_BYTE;
    write_two_digits(&mut cache.ts_buf, 11, hour);
    cache.ts_buf[13] = TIME_COLON;
    write_two_digits(&mut cache.ts_buf, 14, minute);
    cache.ts_buf[16] = TIME_COLON;
    write_two_digits(&mut cache.ts_buf, 17, second);
    cache.ts_buf[19] = SPACE_BYTE;
    cache.sec = local_seconds;
}

/// Computes a fast shard index in `0..LOG_CACHE_SHARDS` for `(dir, base_path)`.
///
/// # Arguments
///
/// - `&str` - Level subdirectory name.
/// - `&str` - Base log directory path.
///
/// # Returns
///
/// - `usize` - Target shard index.
#[inline(always)]
fn shard_index_for(dir: &str, base_path: &str) -> usize {
    let mut h: u64 = FNV_OFFSET_BASIS;
    for &b in dir.as_bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(FNV_PRIME);
    }
    h ^= 0xff;
    h = h.wrapping_mul(FNV_PRIME);
    for &b in base_path.as_bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(FNV_PRIME);
    }
    ((h ^ (h >> 32)) as usize) & (LOG_CACHE_SHARDS - 1)
}

/// Opens (creating parent directories lazily on `NotFound`) and appends log bytes to disk.
///
/// # Arguments
///
/// - `&str` - Subdirectory for the log level.
/// - `&str` - Base log directory path.
/// - `usize` - Maximum file size limit in bytes.
/// - `&[u8]` - Pre-formatted log bytes to append.
pub(crate) fn write_log_bytes(dir: &str, base_path: &str, limit_file_size: usize, out: &[u8]) {
    let day_num: u64 = cached_utc_day();
    let shards: &[LogFileCacheShard; LOG_CACHE_SHARDS] = LOG_FILE_CACHE.get_or_init(|| {
        Box::new(array::from_fn(|_: usize| LogFileCacheShard {
            entries: Mutex::new(Vec::with_capacity(MAX_SHARD_LOG_FILES)),
        }))
    });
    let shard_idx: usize = shard_index_for(dir, base_path);
    let mut cache: MutexGuard<'_, Vec<CachedLogFile>> = shards[shard_idx]
        .entries
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let existing_pos: Option<usize> = cache.iter().position(|entry: &CachedLogFile| {
        (entry.day, entry.dir.as_str(), entry.base_path.as_str()) == (day_num, dir, base_path)
    });
    if let Some(pos) = existing_pos {
        if pos > 0 {
            cache.swap(0, pos);
        }
        let entry: &mut CachedLogFile = &mut cache[0];
        if entry.file_size <= limit_file_size {
            let _: Result<(), Error> = Write::write_all(&mut entry.file, out);
            entry.file_size = entry.file_size.saturating_add(out.len());
            return;
        }
        let mut date_buf: [u8; 10] = [0u8; 10];
        fill_cached_date(day_num, &mut date_buf);
        let date_str: &str = unsafe { from_utf8_unchecked(&date_buf) };
        let next_idx: usize = entry.idx + 1;
        let (next_path, next_dir_len): (String, usize) =
            build_log_file_path(dir, base_path, date_str, next_idx);
        if let Ok(mut file) = open_append_file(&next_path, &next_path[..next_dir_len]) {
            let _: Result<(), Error> = Write::write_all(&mut file, out);
            entry.idx = next_idx;
            entry.file_size = out.len();
            entry.file = file;
            return;
        }
        let (path, dir_len, idx, file_size): (String, usize, usize, usize) =
            resolve_log_path_and_meta(dir, base_path, date_str, limit_file_size);
        if let Ok(mut file) = open_append_file(&path, &path[..dir_len]) {
            let _: Result<(), Error> = Write::write_all(&mut file, out);
            entry.day = day_num;
            entry.idx = idx;
            entry.file_size = file_size.saturating_add(out.len());
            entry.file = file;
        } else {
            let _: CachedLogFile = cache.swap_remove(0);
        }
        return;
    }
    let mut date_buf: [u8; 10] = [0u8; 10];
    fill_cached_date(day_num, &mut date_buf);
    let date_str: &str = unsafe { from_utf8_unchecked(&date_buf) };
    let (path, dir_len, idx, file_size): (String, usize, usize, usize) =
        resolve_log_path_and_meta(dir, base_path, date_str, limit_file_size);
    if let Ok(mut file) = open_append_file(&path, &path[..dir_len]) {
        let _: Result<(), Error> = Write::write_all(&mut file, out);
        if cache.len() >= MAX_SHARD_LOG_FILES {
            let _: Option<CachedLogFile> = cache.pop();
        }
        let new_idx: usize = cache.len();
        cache.push(CachedLogFile {
            base_path: base_path.to_owned(),
            dir: dir.to_owned(),
            day: day_num,
            idx,
            file_size: file_size.saturating_add(out.len()),
            file,
        });
        if new_idx > 0 {
            cache.swap(0, new_idx);
        }
    }
}

/// Formats a single-line log payload directly from the thread-local cached timestamp.
///
/// # Arguments
///
/// - `&[u8]` - Trimmed single-line message bytes without `\r` or `\n`.
///
/// # Returns
///
/// - `String` - Formatted timestamped line ending with `\n`.
#[inline(always)]
fn format_single_line_fast(trimmed: &[u8]) -> String {
    let local_seconds: u64 = SystemClock::timestamp();
    LOG_TIME_CACHE.with(|cell: &UnsafeCell<LogTimeCache>| {
        // SAFETY: `LOG_TIME_CACHE` is thread-local and never re-entrantly borrowed.
        let cache: &mut LogTimeCache = unsafe { &mut *cell.get() };
        if cache.sec != local_seconds {
            refresh_ts_cache(cache, local_seconds);
        }
        let msg_len: usize = trimmed.len();
        let total_len: usize = 20 + msg_len + 1;
        let mut out: Vec<u8> = Vec::with_capacity(total_len);
        let dst: *mut u8 = out.as_mut_ptr();
        // SAFETY: `out` has capacity `total_len`; all writes are valid UTF-8 within `0..total_len`.
        unsafe {
            copy_nonoverlapping(cache.ts_buf.as_ptr(), dst, 20);
            copy_nonoverlapping(trimmed.as_ptr(), dst.add(20), msg_len);
            *dst.add(20 + msg_len) = BR_BYTE;
            out.set_len(total_len);
            String::from_utf8_unchecked(out)
        }
    })
}

/// Populates `ts_buf` with cached `"YYYY-MM-DD HH:MM:SS "` for the current Unix second.
///
/// # Arguments
///
/// - `&mut [u8; 20]` - Destination 20-byte ASCII timestamp prefix buffer.
#[inline(always)]
fn fill_cached_timestamp(ts_buf: &mut [u8; 20]) {
    let local_seconds: u64 = SystemClock::timestamp();
    LOG_TIME_CACHE.with(|cell: &UnsafeCell<LogTimeCache>| {
        // SAFETY: `LOG_TIME_CACHE` is thread-local and never re-entrantly borrowed.
        let cache: &mut LogTimeCache = unsafe { &mut *cell.get() };
        if cache.sec != local_seconds {
            refresh_ts_cache(cache, local_seconds);
        }
        *ts_buf = cache.ts_buf;
    });
}

/// Counts ASCII newline (`\n`) bytes in `bytes` using 32-byte unrolled NEON/SSE2 SIMD.
///
/// # Arguments
///
/// - `&[u8]` - Input byte slice to scan.
///
/// # Returns
///
/// - `usize` - Number of `\n` bytes in `bytes`.
#[inline(always)]
fn count_newlines_simd(bytes: &[u8]) -> usize {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    let mut off: usize = 0;
    let mut total: usize = 0;
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    unsafe {
        let nl: uint8x16_t = vdupq_n_u8(BR_BYTE);
        let one: uint8x16_t = vdupq_n_u8(1);
        while off + 32 <= len {
            let c0: uint8x16_t = vandq_u8(vceqq_u8(vld1q_u8(ptr.add(off)), nl), one);
            let c1: uint8x16_t = vandq_u8(vceqq_u8(vld1q_u8(ptr.add(off + 16)), nl), one);
            total += usize::from(vaddlvq_u8(vaddq_u8(c0, c1)));
            off += 32;
        }
        while off + 16 <= len {
            let c0: uint8x16_t = vandq_u8(vceqq_u8(vld1q_u8(ptr.add(off)), nl), one);
            total += usize::from(vaddlvq_u8(c0));
            off += 16;
        }
    }
    #[cfg(target_arch = "x86_64")]
    unsafe {
        let nl: __m128i = _mm_set1_epi8(BR_BYTE as i8);
        while off + 32 <= len {
            let m0: u32 = _mm_movemask_epi8(_mm_cmpeq_epi8(
                _mm_loadu_si128(ptr.add(off).cast::<__m128i>()),
                nl,
            )) as u32;
            let m1: u32 = _mm_movemask_epi8(_mm_cmpeq_epi8(
                _mm_loadu_si128(ptr.add(off + 16).cast::<__m128i>()),
                nl,
            )) as u32;
            total += (m0.count_ones() + m1.count_ones()) as usize;
            off += 32;
        }
        while off + 16 <= len {
            let m0: u32 = _mm_movemask_epi8(_mm_cmpeq_epi8(
                _mm_loadu_si128(ptr.add(off).cast::<__m128i>()),
                nl,
            )) as u32;
            total += m0.count_ones() as usize;
            off += 16;
        }
    }
    while off < len {
        total += usize::from(unsafe { *ptr.add(off) } == BR_BYTE);
        off += 1;
    }
    total
}

/// Finds the next ASCII newline (`\n`) at or after `start` using 16-byte NEON/SSE2 SIMD.
///
/// # Arguments
///
/// - `&[u8]` - Input byte slice.
/// - `usize` - Starting scan offset.
///
/// # Returns
///
/// - `usize` - Offset of the next `\n`, or `bytes.len()` when none remains.
#[inline(always)]
fn find_newline_simd(bytes: &[u8], start: usize) -> usize {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    let mut off: usize = start;
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    unsafe {
        let nl: uint8x16_t = vdupq_n_u8(BR_BYTE);
        while off + 16 <= len {
            let eq: uint8x16_t = vceqq_u8(vld1q_u8(ptr.add(off)), nl);
            let mask: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                vreinterpretq_u16_u8(eq),
            )));
            if mask != 0 {
                return off + ((mask.trailing_zeros() as usize) >> 2);
            }
            off += 16;
        }
    }
    #[cfg(target_arch = "x86_64")]
    unsafe {
        let nl: __m128i = _mm_set1_epi8(BR_BYTE as i8);
        while off + 16 <= len {
            let m: i32 = _mm_movemask_epi8(_mm_cmpeq_epi8(
                _mm_loadu_si128(ptr.add(off).cast::<__m128i>()),
                nl,
            ));
            if m != 0 {
                return off + (m.trailing_zeros() as usize);
            }
            off += 16;
        }
    }
    while off < len {
        if unsafe { *ptr.add(off) } == BR_BYTE {
            return off;
        }
        off += 1;
    }
    len
}

/// Formats log data with timestamps directly into a reusable caller-owned `String`.
///
/// # Arguments
///
/// - `&str` - Input log text slice to format.
/// - `&mut String` - Reusable destination buffer cleared before writing.
#[inline(always)]
pub(crate) fn common_log_into_str(input: &str, out_str: &mut String) {
    out_str.clear();
    let input_bytes: &[u8] = input.as_bytes();
    if input_bytes.is_empty() {
        return;
    }
    if !contains_newline_fast(input_bytes) {
        let trimmed: &[u8] = match input_bytes.strip_suffix(b"\r") {
            Some(rest) => rest,
            None => input_bytes,
        };
        let local_seconds: u64 = SystemClock::timestamp();
        LOG_TIME_CACHE.with(|cell: &UnsafeCell<LogTimeCache>| {
            // SAFETY: `LOG_TIME_CACHE` is thread-local and never re-entrantly borrowed.
            let cache: &mut LogTimeCache = unsafe { &mut *cell.get() };
            if cache.sec != local_seconds {
                refresh_ts_cache(cache, local_seconds);
            }
            let msg_len: usize = trimmed.len();
            let total_len: usize = 20 + msg_len + 1;
            let out: &mut Vec<u8> = unsafe { out_str.as_mut_vec() };
            if out.capacity() < total_len {
                out.reserve_exact(total_len);
            }
            let dst: *mut u8 = out.as_mut_ptr();
            // SAFETY: `out` has capacity `>= total_len` and all written bytes form valid UTF-8.
            unsafe {
                copy_nonoverlapping(cache.ts_buf.as_ptr(), dst, 20);
                copy_nonoverlapping(trimmed.as_ptr(), dst.add(20), msg_len);
                *dst.add(20 + msg_len) = BR_BYTE;
                out.set_len(total_len);
            }
        });
        return;
    }
    let mut ts_buf: [u8; 20] = [0u8; 20];
    fill_cached_timestamp(&mut ts_buf);
    let line_count: usize = count_newlines_simd(input_bytes) + 1;
    let max_cap: usize = input_bytes.len() + line_count * (ts_buf.len() + 1);
    let out: &mut Vec<u8> = unsafe { out_str.as_mut_vec() };
    if out.capacity() < max_cap {
        out.reserve(max_cap);
    }
    let dst_base: *mut u8 = out.as_mut_ptr();
    let total_in: usize = input_bytes.len();
    let mut written: usize = 0;
    let mut pos: usize = 0;
    while pos < total_in {
        let nl_pos: usize = find_newline_simd(input_bytes, pos);
        let mut line_end: usize = nl_pos;
        if line_end > pos && unsafe { *input_bytes.get_unchecked(line_end - 1) } == b'\r' {
            line_end -= 1;
        }
        let line_len: usize = line_end - pos;
        unsafe {
            copy_nonoverlapping(ts_buf.as_ptr(), dst_base.add(written), 20);
            written += 20;
            copy_nonoverlapping(
                input_bytes.as_ptr().add(pos),
                dst_base.add(written),
                line_len,
            );
            written += line_len;
            *dst_base.add(written) = BR_BYTE;
            written += 1;
        }
        pos = nl_pos + 1;
    }
    unsafe {
        out.set_len(written);
    }
}

/// Non-generic core implementation for formatting log data with timestamps.
///
/// # Arguments
///
/// - `&str` - The input log text slice to format.
///
/// # Returns
///
/// - `String` - The formatted log string with timestamps.
#[inline(always)]
pub(crate) fn common_log_str(input: &str) -> String {
    let input_bytes: &[u8] = input.as_bytes();
    if input_bytes.is_empty() {
        return String::new();
    }
    if !contains_newline_fast(input_bytes) {
        let trimmed: &[u8] = match input_bytes.strip_suffix(b"\r") {
            Some(rest) => rest,
            None => input_bytes,
        };
        return format_single_line_fast(trimmed);
    }
    let mut out: String = String::new();
    common_log_into_str(input, &mut out);
    out
}
