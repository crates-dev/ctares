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

/// Acquires the sharded cached log file handle (rotating lazily when `file_size > limit_file_size`)
/// and invokes `writer` to append `byte_len` bytes.
///
/// # Arguments
///
/// - `&str` - Subdirectory for the log level.
/// - `&str` - Base log directory path.
/// - `usize` - Maximum file size limit in bytes.
/// - `usize` - Number of bytes `writer` will append.
/// - `F` - Closure writing the payload into the opened `&mut File`.
fn with_log_file<F>(dir: &str, base_path: &str, limit_file_size: usize, byte_len: usize, writer: F)
where
    F: FnOnce(&mut File),
{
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
            writer(&mut entry.file);
            entry.file_size = entry.file_size.saturating_add(byte_len);
            return;
        }
        let mut date_buf: [u8; 10] = [0u8; 10];
        fill_cached_date(day_num, &mut date_buf);
        let date_str: &str = unsafe { from_utf8_unchecked(&date_buf) };
        let next_idx: usize = entry.idx + 1;
        let (next_path, next_dir_len): (String, usize) =
            build_log_file_path(dir, base_path, date_str, next_idx);
        if let Ok(mut file) = open_append_file(&next_path, &next_path[..next_dir_len]) {
            writer(&mut file);
            entry.idx = next_idx;
            entry.file_size = byte_len;
            entry.file = file;
            return;
        }
        let (path, dir_len, idx, file_size): (String, usize, usize, usize) =
            resolve_log_path_and_meta(dir, base_path, date_str, limit_file_size);
        if let Ok(mut file) = open_append_file(&path, &path[..dir_len]) {
            writer(&mut file);
            entry.day = day_num;
            entry.idx = idx;
            entry.file_size = file_size.saturating_add(byte_len);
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
        writer(&mut file);
        if cache.len() >= MAX_SHARD_LOG_FILES {
            let _: Option<CachedLogFile> = cache.pop();
        }
        let new_idx: usize = cache.len();
        cache.push(CachedLogFile {
            base_path: base_path.to_owned(),
            dir: dir.to_owned(),
            day: day_num,
            idx,
            file_size: file_size.saturating_add(byte_len),
            file,
        });
        if new_idx > 0 {
            cache.swap(0, new_idx);
        }
    }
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
    with_log_file(
        dir,
        base_path,
        limit_file_size,
        out.len(),
        |file: &mut File| {
            let _: Result<(), Error> = Write::write_all(file, out);
        },
    );
}

/// Flushes a thread-local ring buffer to disk and resets its staged byte length to zero.
///
/// # Arguments
///
/// - `&mut ThreadLogRingBuffer` - Thread-local ring buffer to drain.
#[cold]
#[inline(never)]
fn flush_ring_inner(ring: &mut ThreadLogRingBuffer) {
    if ring.len > 0 {
        let flush_len: usize = ring.len;
        ring.len = 0;
        write_log_bytes(
            &ring.dir,
            &ring.base_path,
            ring.limit_file_size,
            &ring.buf[..flush_len],
        );
    }
}

/// Stages `data` into the calling thread's page-aligned ring buffer, flushing on capacity or target change.
///
/// # Arguments
///
/// - `&str` - Subdirectory for the log level.
/// - `&str` - Base log directory path.
/// - `usize` - Maximum file size limit in bytes.
/// - `&[u8]` - Pre-formatted log bytes to append.
#[inline]
pub(crate) fn write_log_buffered(dir: &str, base_path: &str, limit_file_size: usize, data: &[u8]) {
    THREAD_LOG_RING.with(|cell: &UnsafeCell<ThreadLogRingBuffer>| {
        // SAFETY: `THREAD_LOG_RING` is thread-local and never re-entrantly borrowed.
        let ring: &mut ThreadLogRingBuffer = unsafe { &mut *cell.get() };
        let same_target: bool = ring.limit_file_size == limit_file_size
            && ring.dir.as_str() == dir
            && ring.base_path.as_str() == base_path;
        if !same_target {
            flush_ring_inner(ring);
            ring.dir.clear();
            ring.dir.push_str(dir);
            ring.base_path.clear();
            ring.base_path.push_str(base_path);
            ring.limit_file_size = limit_file_size;
        }
        let data_len: usize = data.len();
        if data_len >= TLS_LOG_RING_CAPACITY {
            flush_ring_inner(ring);
            write_log_bytes(dir, base_path, limit_file_size, data);
            return;
        }
        if ring.len + data_len > TLS_LOG_RING_CAPACITY {
            flush_ring_inner(ring);
        }
        let dst_off: usize = ring.len;
        unsafe {
            copy_nonoverlapping(data.as_ptr(), ring.buf.as_mut_ptr().add(dst_off), data_len);
        }
        ring.len = dst_off + data_len;
    });
}

/// Flushes any staged bytes in the calling thread's page-aligned log ring buffer to disk.
#[inline]
pub(crate) fn flush_thread_log_ring() {
    THREAD_LOG_RING.with(|cell: &UnsafeCell<ThreadLogRingBuffer>| {
        // SAFETY: `THREAD_LOG_RING` is thread-local and never re-entrantly borrowed.
        let ring: &mut ThreadLogRingBuffer = unsafe { &mut *cell.get() };
        if ring.len > 0 {
            flush_ring_inner(ring);
        }
    });
}

/// Appends multiple pre-formatted byte slices to disk using stack-backed `IoSlice` vectored writes.
///
/// Acquires the sharded file cache once and issues batched `writev` calls with up to 64 `IoSlice`
/// descriptors per syscall, avoiding intermediate concatenation buffers.
///
/// # Arguments
///
/// - `&str` - Subdirectory for the log level.
/// - `&str` - Base log directory path.
/// - `usize` - Maximum file size limit in bytes.
/// - `&[&[u8]]` - Slice of pre-formatted byte buffers to flush in order.
pub(crate) fn write_log_vectored(
    dir: &str,
    base_path: &str,
    limit_file_size: usize,
    chunks: &[&[u8]],
) {
    let mut total_len: usize = 0;
    for &chunk in chunks {
        total_len += chunk.len();
    }
    if total_len == 0 {
        return;
    }
    with_log_file(
        dir,
        base_path,
        limit_file_size,
        total_len,
        |file: &mut File| {
            let mut slices: [IoSlice<'_>; 64] = [IoSlice::new(&[]); 64];
            let mut cnt: usize = 0;
            for &chunk in chunks {
                if chunk.is_empty() {
                    continue;
                }
                slices[cnt] = IoSlice::new(chunk);
                cnt += 1;
                if cnt == 64 {
                    let _: Result<usize, Error> = Write::write_vectored(file, &slices[..cnt]);
                    cnt = 0;
                }
            }
            if cnt > 0 {
                let _: Result<usize, Error> = Write::write_vectored(file, &slices[..cnt]);
            }
        },
    );
}

/// Formats a single-line log payload directly from the cached timestamp prefix.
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
    let ts_parts: (u128, u32) = cached_timestamp_parts();
    let msg_len: usize = trimmed.len();
    let total_len: usize = 20 + msg_len + 1;
    let mut out: Vec<u8> = Vec::with_capacity(total_len);
    let dst: *mut u8 = out.as_mut_ptr();
    // SAFETY: `out` has capacity `total_len`; all writes are valid UTF-8 within `0..total_len`.
    unsafe {
        let end_dst: *mut u8 =
            write_timestamped_line_unchecked(dst, ts_parts, (trimmed.as_ptr(), 0, msg_len));
        out.set_len(end_dst.offset_from(dst) as usize);
        String::from_utf8_unchecked(out)
    }
}

/// Loads the register-resident `(u128, u32)` parts of the cached `"YYYY-MM-DD HH:MM:SS "` prefix
/// directly from `SystemClock::time_bytes` in a single thread-local lookup.
///
/// # Returns
///
/// - `(u128, u32)` - Low 16 bytes and high 4 bytes of the cached ASCII timestamp prefix.
#[inline(always)]
fn cached_timestamp_parts() -> (u128, u32) {
    let mut ts: [u8; 20] = [SPACE_BYTE; 20];
    // SAFETY: First 19 bytes of `ts` are a valid `&mut [u8; 19]`.
    let head19: &mut [u8; 19] = unsafe { &mut *ts.as_mut_ptr().cast::<[u8; 19]>() };
    SystemClock::write_time_into(head19);
    unsafe {
        (
            ts.as_ptr().cast::<u128>().read_unaligned(),
            ts.as_ptr().add(16).cast::<u32>().read_unaligned(),
        )
    }
}

/// Out-of-line growth helper for the single-pass speculative-reserve formatter.
///
/// # Arguments
///
/// - `&mut Vec<u8>` - Backing output byte buffer.
/// - `*mut u8` - Base pointer before reallocation.
/// - `*mut u8` - Current write cursor before reallocation.
/// - `usize` - Minimum additional bytes required beyond `dst`.
///
/// # Returns
///
/// - `(*mut u8, *mut u8, *mut u8)` - Updated `(base_dst, dst, end_cap)` pointers.
#[cold]
#[inline(never)]
unsafe fn grow_log_buf(
    out: &mut Vec<u8>,
    base_dst: *mut u8,
    dst: *mut u8,
    min_extra: usize,
) -> (*mut u8, *mut u8, *mut u8) {
    let written: usize = unsafe { dst.offset_from(base_dst) as usize };
    unsafe {
        out.set_len(written);
    }
    out.reserve(min_extra);
    let new_base: *mut u8 = out.as_mut_ptr();
    let new_dst: *mut u8 = unsafe { new_base.add(written) };
    let new_end: *mut u8 = unsafe { new_base.add(out.capacity()) };
    (new_base, new_dst, new_end)
}

/// Writes one timestamped line (`ts + line + '\n'`) directly to `dst` using inline unaligned vector copies.
///
/// # Arguments
///
/// - `*mut u8` - Destination write cursor with capacity for at least `21 + (nl_pos - pos)` bytes.
/// - `(u128, u32)` - Register-resident 20-byte `"YYYY-MM-DD HH:MM:SS "` prefix parts.
/// - `(*const u8, usize, usize)` - `(input_ptr, line_start, nl_pos)`.
///
/// # Returns
///
/// - `*mut u8` - Advanced write cursor immediately after the appended `\n`.
#[inline(always)]
unsafe fn write_timestamped_line_unchecked(
    dst: *mut u8,
    ts_parts: (u128, u32),
    src_span: (*const u8, usize, usize),
) -> *mut u8 {
    let (ts_lo, ts_hi): (u128, u32) = ts_parts;
    let (in_ptr, pos, nl_pos): (*const u8, usize, usize) = src_span;
    unsafe {
        let mut line_end: usize = nl_pos;
        if line_end > pos && *in_ptr.add(line_end - 1) == CR_BYTE {
            line_end -= 1;
        }
        let line_len: usize = line_end - pos;
        dst.cast::<u128>().write_unaligned(ts_lo);
        dst.add(16).cast::<u32>().write_unaligned(ts_hi);
        let body: *mut u8 = dst.add(20);
        let src: *const u8 = in_ptr.add(pos);
        if line_len <= 64 {
            if line_len >= 32 {
                let v0: u128 = src.cast::<u128>().read_unaligned();
                let v1: u128 = src.add(16).cast::<u128>().read_unaligned();
                let v2: u128 = src.add(line_len - 32).cast::<u128>().read_unaligned();
                let v3: u128 = src.add(line_len - 16).cast::<u128>().read_unaligned();
                body.cast::<u128>().write_unaligned(v0);
                body.add(16).cast::<u128>().write_unaligned(v1);
                body.add(line_len - 32).cast::<u128>().write_unaligned(v2);
                body.add(line_len - 16).cast::<u128>().write_unaligned(v3);
            } else if line_len >= 16 {
                let v0: u128 = src.cast::<u128>().read_unaligned();
                let v1: u128 = src.add(line_len - 16).cast::<u128>().read_unaligned();
                body.cast::<u128>().write_unaligned(v0);
                body.add(line_len - 16).cast::<u128>().write_unaligned(v1);
            } else if line_len >= 8 {
                let v0: u64 = src.cast::<u64>().read_unaligned();
                let v1: u64 = src.add(line_len - 8).cast::<u64>().read_unaligned();
                body.cast::<u64>().write_unaligned(v0);
                body.add(line_len - 8).cast::<u64>().write_unaligned(v1);
            } else if line_len >= 4 {
                let v0: u32 = src.cast::<u32>().read_unaligned();
                let v1: u32 = src.add(line_len - 4).cast::<u32>().read_unaligned();
                body.cast::<u32>().write_unaligned(v0);
                body.add(line_len - 4).cast::<u32>().write_unaligned(v1);
            } else if line_len > 0 {
                *body = *src;
                *body.add(line_len >> 1) = *src.add(line_len >> 1);
                *body.add(line_len - 1) = *src.add(line_len - 1);
            }
        } else {
            copy_nonoverlapping(src, body, line_len);
        }
        *body.add(line_len) = BR_BYTE;
        body.add(line_len + 1)
    }
}

/// Packs four 16-byte NEON comparison masks (`0xFF`/`0x00`) into a single 64-bit bitmask.
///
/// # Arguments
///
/// - `uint8x16_t` - Comparison mask for bytes `0..16`.
/// - `uint8x16_t` - Comparison mask for bytes `16..32`.
/// - `uint8x16_t` - Comparison mask for bytes `32..48`.
/// - `uint8x16_t` - Comparison mask for bytes `48..64`.
/// - `uint8x16_t` - Preloaded `NEON_BIT_MASK` lane vector.
///
/// # Returns
///
/// - `u64` - Bit `k` is set iff byte `k` in the 64-byte block matched.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
unsafe fn neon_movemask_64(
    e0: uint8x16_t,
    e1: uint8x16_t,
    e2: uint8x16_t,
    e3: uint8x16_t,
    bit_mask: uint8x16_t,
) -> u64 {
    unsafe {
        let p0: uint8x16_t = vpaddq_u8(vandq_u8(e0, bit_mask), vandq_u8(e1, bit_mask));
        let p1: uint8x16_t = vpaddq_u8(vandq_u8(e2, bit_mask), vandq_u8(e3, bit_mask));
        let q0: uint8x16_t = vpaddq_u8(p0, p1);
        let q1: uint8x16_t = vpaddq_u8(q0, q0);
        vgetq_lane_u64::<0>(vreinterpretq_u64_u8(q1))
    }
}

/// Finds the next ASCII newline (`\n`) at or after `start` using 32-byte unrolled NEON/SSE2 SIMD.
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
        while off + 32 <= len {
            let e0: uint8x16_t = vceqq_u8(vld1q_u8(ptr.add(off)), nl);
            let e1: uint8x16_t = vceqq_u8(vld1q_u8(ptr.add(off + 16)), nl);
            if vmaxvq_u8(vorrq_u8(e0, e1)) != 0 {
                let m0: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                    vreinterpretq_u16_u8(e0),
                )));
                if m0 != 0 {
                    return off + ((m0.trailing_zeros() as usize) >> 2);
                }
                let m1: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                    vreinterpretq_u16_u8(e1),
                )));
                return off + 16 + ((m1.trailing_zeros() as usize) >> 2);
            }
            off += 32;
        }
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
        while off + 32 <= len {
            let m0: i32 = _mm_movemask_epi8(_mm_cmpeq_epi8(
                _mm_loadu_si128(ptr.add(off).cast::<__m128i>()),
                nl,
            ));
            if m0 != 0 {
                return off + (m0.trailing_zeros() as usize);
            }
            let m1: i32 = _mm_movemask_epi8(_mm_cmpeq_epi8(
                _mm_loadu_si128(ptr.add(off + 16).cast::<__m128i>()),
                nl,
            ));
            if m1 != 0 {
                return off + 16 + (m1.trailing_zeros() as usize);
            }
            off += 32;
        }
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

/// Emits one LF-only (`no \r`) line of length `<= 43` using 3 NEON loads and 4 clean 16-byte fused stores.
///
/// # Arguments
///
/// - `*mut u8` - Destination write cursor with at least `64` writable bytes.
/// - `uint8x16_t` - Low 16 bytes of the cached timestamp prefix.
/// - `uint8x16_t` - High 4 bytes of the cached timestamp prefix positioned at lanes `12..16`.
/// - `*const u8` - Source pointer to line start with at least `48` readable bytes (including trailing `\n`).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn copy_ts_and_44b_fused_neon(
    dst: *mut u8,
    ts_v: uint8x16_t,
    ts_hi_v: uint8x16_t,
    src: *const u8,
) {
    unsafe {
        let v0: uint8x16_t = vld1q_u8(src);
        let v1: uint8x16_t = vld1q_u8(src.add(12));
        let v2: uint8x16_t = vld1q_u8(src.add(28));
        vst1q_u8(dst, ts_v);
        vst1q_u8(dst.add(16), vextq_u8::<12>(ts_hi_v, v0));
        vst1q_u8(dst.add(32), v1);
        vst1q_u8(dst.add(48), v2);
    }
}

/// Emits one LF-only (`no \r`) line of length `<= 27` using 2 NEON loads and 3 clean 16-byte fused stores.
///
/// # Arguments
///
/// - `*mut u8` - Destination write cursor with at least `48` writable bytes.
/// - `uint8x16_t` - Low 16 bytes of the cached timestamp prefix.
/// - `uint8x16_t` - High 4 bytes of the cached timestamp prefix positioned at lanes `12..16`.
/// - `*const u8` - Source pointer to line start with at least `32` readable bytes (including trailing `\n`).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn copy_ts_and_28b_fused_neon(
    dst: *mut u8,
    ts_v: uint8x16_t,
    ts_hi_v: uint8x16_t,
    src: *const u8,
) {
    unsafe {
        let v0: uint8x16_t = vld1q_u8(src);
        let v1: uint8x16_t = vld1q_u8(src.add(12));
        vst1q_u8(dst, ts_v);
        vst1q_u8(dst.add(16), vextq_u8::<12>(ts_hi_v, v0));
        vst1q_u8(dst.add(32), v1);
    }
}

/// Emits one LF-only (`no \r`) line of length `<= 63` using a NEON timestamp store and four 16-byte vector copies.
///
/// # Arguments
///
/// - `*mut u8` - Destination write cursor with at least `84` writable bytes.
/// - `uint8x16_t` - Low 16 bytes of the cached timestamp prefix.
/// - `u32` - High 4 bytes of the cached timestamp prefix.
/// - `*const u8` - Source pointer to line start with at least `64` readable bytes.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
unsafe fn copy_ts_and_64b_neon(dst: *mut u8, ts_v: uint8x16_t, ts_hi: u32, src: *const u8) {
    unsafe {
        let v0: uint8x16_t = vld1q_u8(src);
        let v1: uint8x16_t = vld1q_u8(src.add(16));
        let v2: uint8x16_t = vld1q_u8(src.add(32));
        let v3: uint8x16_t = vld1q_u8(src.add(48));
        vst1q_u8(dst, ts_v);
        dst.add(16).cast::<u32>().write_unaligned(ts_hi);
        let body: *mut u8 = dst.add(20);
        vst1q_u8(body, v0);
        vst1q_u8(body.add(16), v1);
        vst1q_u8(body.add(32), v2);
        vst1q_u8(body.add(48), v3);
    }
}

/// Emits one LF-only (`no \r`) line of length `<= 91` using 6 NEON loads and 7 clean 16-byte fused stores.
///
/// # Arguments
///
/// - `*mut u8` - Destination write cursor with at least `112` writable bytes.
/// - `uint8x16_t` - Low 16 bytes of the cached timestamp prefix.
/// - `uint8x16_t` - High 4 bytes of the cached timestamp prefix positioned at lanes `12..16`.
/// - `*const u8` - Source pointer to line start with at least `92` readable bytes.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn copy_ts_and_92b_fused_neon(
    dst: *mut u8,
    ts_v: uint8x16_t,
    ts_hi_v: uint8x16_t,
    src: *const u8,
) {
    unsafe {
        let v0: uint8x16_t = vld1q_u8(src);
        let v1: uint8x16_t = vld1q_u8(src.add(12));
        let v2: uint8x16_t = vld1q_u8(src.add(28));
        let v3: uint8x16_t = vld1q_u8(src.add(44));
        let v4: uint8x16_t = vld1q_u8(src.add(60));
        let v5: uint8x16_t = vld1q_u8(src.add(76));
        vst1q_u8(dst, ts_v);
        vst1q_u8(dst.add(16), vextq_u8::<12>(ts_hi_v, v0));
        vst1q_u8(dst.add(32), v1);
        vst1q_u8(dst.add(48), v2);
        vst1q_u8(dst.add(64), v3);
        vst1q_u8(dst.add(80), v4);
        vst1q_u8(dst.add(96), v5);
    }
}

/// Emits one LF-only (`no \r`) line of length `<= 91` using SSE2 vector loads and stores.
///
/// # Arguments
///
/// - `*mut u8` - Destination write cursor with at least `116` writable bytes.
/// - `__m128i` - Low 16 bytes of the cached timestamp prefix.
/// - `u32` - High 4 bytes of the cached timestamp prefix.
/// - `*const u8` - Source pointer to line start with at least `96` readable bytes.
#[cfg(target_arch = "x86_64")]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn copy_ts_and_96b_sse2(dst: *mut u8, ts_v: __m128i, ts_hi: u32, src: *const u8) {
    unsafe {
        let v0: __m128i = _mm_loadu_si128(src.cast::<__m128i>());
        let v1: __m128i = _mm_loadu_si128(src.add(16).cast::<__m128i>());
        let v2: __m128i = _mm_loadu_si128(src.add(32).cast::<__m128i>());
        let v3: __m128i = _mm_loadu_si128(src.add(48).cast::<__m128i>());
        let v4: __m128i = _mm_loadu_si128(src.add(64).cast::<__m128i>());
        let v5: __m128i = _mm_loadu_si128(src.add(80).cast::<__m128i>());
        _mm_storeu_si128(dst.cast::<__m128i>(), ts_v);
        dst.add(16).cast::<u32>().write_unaligned(ts_hi);
        let body: *mut u8 = dst.add(20);
        _mm_storeu_si128(body.cast::<__m128i>(), v0);
        _mm_storeu_si128(body.add(16).cast::<__m128i>(), v1);
        _mm_storeu_si128(body.add(32).cast::<__m128i>(), v2);
        _mm_storeu_si128(body.add(48).cast::<__m128i>(), v3);
        _mm_storeu_si128(body.add(64).cast::<__m128i>(), v4);
        _mm_storeu_si128(body.add(80).cast::<__m128i>(), v5);
    }
}

/// Emits one LF-only (`no \r`) line of length `<= 63` using SSE2 vector loads and stores.
///
/// # Arguments
///
/// - `*mut u8` - Destination write cursor with at least `84` writable bytes.
/// - `__m128i` - Low 16 bytes of the cached timestamp prefix.
/// - `u32` - High 4 bytes of the cached timestamp prefix.
/// - `*const u8` - Source pointer to line start with at least `64` readable bytes.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn copy_ts_and_64b_sse2(dst: *mut u8, ts_v: __m128i, ts_hi: u32, src: *const u8) {
    unsafe {
        let v0: __m128i = _mm_loadu_si128(src.cast::<__m128i>());
        let v1: __m128i = _mm_loadu_si128(src.add(16).cast::<__m128i>());
        let v2: __m128i = _mm_loadu_si128(src.add(32).cast::<__m128i>());
        let v3: __m128i = _mm_loadu_si128(src.add(48).cast::<__m128i>());
        _mm_storeu_si128(dst.cast::<__m128i>(), ts_v);
        dst.add(16).cast::<u32>().write_unaligned(ts_hi);
        let body: *mut u8 = dst.add(20);
        _mm_storeu_si128(body.cast::<__m128i>(), v0);
        _mm_storeu_si128(body.add(16).cast::<__m128i>(), v1);
        _mm_storeu_si128(body.add(32).cast::<__m128i>(), v2);
        _mm_storeu_si128(body.add(48).cast::<__m128i>(), v3);
    }
}

/// Drains a general 64-byte newline mask (multi-newline, long line, CRLF, or growth) on the cold path.
///
/// # Arguments
///
/// - `&mut Vec<u8>` - Backing output byte buffer.
/// - `(*mut u8, *mut u8, *mut u8)` - `(base_dst, dst, end_cap)` cursors.
/// - `(u128, u32)` - Cached 20-byte timestamp prefix parts.
/// - `(*const u8, usize, usize, usize, u64)` - `(ptr, pos, scan, total_in, mask)`.
///
/// # Returns
///
/// - `(*mut u8, *mut u8, *mut u8, usize)` - Updated `(base_dst, dst, end_cap, pos)`.
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[cfg(target_endian = "little")]
#[cold]
#[inline(never)]
unsafe fn drain_mask_64_slow(
    out: &mut Vec<u8>,
    cursors: (*mut u8, *mut u8, *mut u8),
    ts_parts: (u128, u32),
    state: (*const u8, usize, usize, usize, u64),
) -> (*mut u8, *mut u8, *mut u8, usize) {
    let (mut base_dst, mut dst, mut end_cap): (*mut u8, *mut u8, *mut u8) = cursors;
    let (ptr, mut pos, scan, total_in, mut rem_m): (*const u8, usize, usize, usize, u64) = state;
    let exact_need: usize = (scan + 64 - pos) + (rem_m.count_ones() as usize) * 21;
    if (end_cap as usize) - (dst as usize) < exact_need {
        let (b, d, e): (*mut u8, *mut u8, *mut u8) =
            unsafe { grow_log_buf(out, base_dst, dst, exact_need + (total_in - scan)) };
        base_dst = b;
        dst = d;
        end_cap = e;
    }
    while rem_m != 0 {
        let lane: usize = rem_m.trailing_zeros() as usize;
        rem_m &= rem_m - 1;
        let nl_pos: usize = scan + lane;
        dst = unsafe { write_timestamped_line_unchecked(dst, ts_parts, (ptr, pos, nl_pos)) };
        pos = nl_pos + 1;
    }
    (base_dst, dst, end_cap, pos)
}

/// Formats log data with timestamps directly into a reusable caller-owned `String` in one SIMD pass.
///
/// Uses a decoupled 64-byte SIMD newline scanner (`neon_movemask_64` on `aarch64`, 4x SSE2 on
/// `x86_64`) starting at offset 0 without an upfront first-line pre-scan, emitting lines `<= 63`
/// bytes via vector-register timestamp stores and fixed non-overlapping 64-byte vector copies.
///
/// # Arguments
///
/// - `&str` - Input log text slice to format.
/// - `&mut String` - Reusable destination buffer cleared before writing.
#[inline(always)]
pub(crate) fn common_log_into_str(input: &str, out_str: &mut String) {
    out_str.clear();
    let input_bytes: &[u8] = input.as_bytes();
    let total_in: usize = input_bytes.len();
    if total_in == 0 {
        return;
    }
    let ts_parts: (u128, u32) = cached_timestamp_parts();
    let (ts_lo, ts_hi): (u128, u32) = ts_parts;
    let ptr: *const u8 = input_bytes.as_ptr();
    let out: &mut Vec<u8> = unsafe { out_str.as_mut_vec() };
    if total_in < 64 {
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        if total_in >= 16 {
            unsafe {
                let nl: uint8x16_t = vdupq_n_u8(BR_BYTE);
                let has_nl: bool = if total_in >= 48 {
                    let v0: uint8x16_t = vld1q_u8(ptr);
                    let v1: uint8x16_t = vld1q_u8(ptr.add(16));
                    let v2: uint8x16_t = vld1q_u8(ptr.add(32));
                    let v3: uint8x16_t = vld1q_u8(ptr.add(total_in - 16));
                    let eq: uint8x16_t = vorrq_u8(
                        vorrq_u8(vceqq_u8(v0, nl), vceqq_u8(v1, nl)),
                        vorrq_u8(vceqq_u8(v2, nl), vceqq_u8(v3, nl)),
                    );
                    if vmaxvq_u8(eq) == 0 && *ptr.add(total_in - 1) != CR_BYTE {
                        let total_len: usize = total_in + 21;
                        if out.capacity() < total_len {
                            out.reserve_exact(total_len);
                        }
                        let ts_bytes: [u8; 16] = ts_lo.to_ne_bytes();
                        let ts_v: uint8x16_t = vld1q_u8(ts_bytes.as_ptr());
                        let ts_hi_v: uint8x16_t =
                            vreinterpretq_u8_u32(vsetq_lane_u32::<3>(ts_hi, vdupq_n_u32(0)));
                        let dst: *mut u8 = out.as_mut_ptr();
                        let a1: uint8x16_t = vld1q_u8(ptr.add(12));
                        let a2: uint8x16_t = vld1q_u8(ptr.add(28));
                        vst1q_u8(dst, ts_v);
                        vst1q_u8(dst.add(16), vextq_u8::<12>(ts_hi_v, v0));
                        vst1q_u8(dst.add(32), a1);
                        vst1q_u8(dst.add(48), a2);
                        if total_in >= 60 {
                            let a3: uint8x16_t = vld1q_u8(ptr.add(44));
                            vst1q_u8(dst.add(64), a3);
                        }
                        vst1q_u8(dst.add(total_in + 5), vextq_u8::<1>(v3, nl));
                        out.set_len(total_len);
                        return;
                    }
                    true
                } else if total_in >= 32 {
                    let v0: uint8x16_t = vld1q_u8(ptr);
                    let v1: uint8x16_t = vld1q_u8(ptr.add(16));
                    let v2: uint8x16_t = vld1q_u8(ptr.add(total_in - 16));
                    let eq: uint8x16_t = vorrq_u8(
                        vorrq_u8(vceqq_u8(v0, nl), vceqq_u8(v1, nl)),
                        vceqq_u8(v2, nl),
                    );
                    if vmaxvq_u8(eq) == 0 && *ptr.add(total_in - 1) != CR_BYTE {
                        let total_len: usize = total_in + 21;
                        if out.capacity() < total_len {
                            out.reserve_exact(total_len);
                        }
                        let ts_bytes: [u8; 16] = ts_lo.to_ne_bytes();
                        let ts_v: uint8x16_t = vld1q_u8(ts_bytes.as_ptr());
                        let ts_hi_v: uint8x16_t =
                            vreinterpretq_u8_u32(vsetq_lane_u32::<3>(ts_hi, vdupq_n_u32(0)));
                        let dst: *mut u8 = out.as_mut_ptr();
                        let a1: uint8x16_t = vld1q_u8(ptr.add(12));
                        vst1q_u8(dst, ts_v);
                        vst1q_u8(dst.add(16), vextq_u8::<12>(ts_hi_v, v0));
                        vst1q_u8(dst.add(32), a1);
                        if total_in >= 44 {
                            let a2: uint8x16_t = vld1q_u8(ptr.add(28));
                            vst1q_u8(dst.add(48), a2);
                        }
                        vst1q_u8(dst.add(total_in + 5), vextq_u8::<1>(v2, nl));
                        out.set_len(total_len);
                        return;
                    }
                    true
                } else {
                    let v0: uint8x16_t = vld1q_u8(ptr);
                    let v1: uint8x16_t = vld1q_u8(ptr.add(total_in - 16));
                    let eq: uint8x16_t = vorrq_u8(vceqq_u8(v0, nl), vceqq_u8(v1, nl));
                    if vmaxvq_u8(eq) == 0 && *ptr.add(total_in - 1) != CR_BYTE {
                        let total_len: usize = total_in + 21;
                        if out.capacity() < total_len {
                            out.reserve_exact(total_len);
                        }
                        let ts_bytes: [u8; 16] = ts_lo.to_ne_bytes();
                        let ts_v: uint8x16_t = vld1q_u8(ts_bytes.as_ptr());
                        let ts_hi_v: uint8x16_t =
                            vreinterpretq_u8_u32(vsetq_lane_u32::<3>(ts_hi, vdupq_n_u32(0)));
                        let dst: *mut u8 = out.as_mut_ptr();
                        vst1q_u8(dst, ts_v);
                        vst1q_u8(dst.add(16), vextq_u8::<12>(ts_hi_v, v0));
                        if total_in >= 28 {
                            let a1: uint8x16_t = vld1q_u8(ptr.add(12));
                            vst1q_u8(dst.add(32), a1);
                        }
                        vst1q_u8(dst.add(total_in + 5), vextq_u8::<1>(v1, nl));
                        out.set_len(total_len);
                        return;
                    }
                    true
                };
                let _: bool = has_nl;
            }
        }
        let first_nl: usize = find_newline_simd(input_bytes, 0);
        if first_nl == total_in {
            let total_len: usize = 20 + total_in + 1;
            if out.capacity() < total_len {
                out.reserve_exact(total_len);
            }
            let dst: *mut u8 = out.as_mut_ptr();
            unsafe {
                let end_dst: *mut u8 =
                    write_timestamped_line_unchecked(dst, ts_parts, (ptr, 0, total_in));
                out.set_len(end_dst.offset_from(dst) as usize);
            }
            return;
        }
        let max_tail: usize = total_in * 22 + 21;
        if out.capacity() < max_tail {
            out.reserve(max_tail);
        }
        let base_dst: *mut u8 = out.as_mut_ptr();
        let mut dst: *mut u8 =
            unsafe { write_timestamped_line_unchecked(base_dst, ts_parts, (ptr, 0, first_nl)) };
        let mut pos: usize = first_nl + 1;
        while pos < total_in {
            let nl_pos: usize = find_newline_simd(input_bytes, pos);
            dst = unsafe { write_timestamped_line_unchecked(dst, ts_parts, (ptr, pos, nl_pos)) };
            pos = nl_pos + 1;
        }
        unsafe {
            out.set_len(dst.offset_from(base_dst) as usize);
        }
        return;
    }
    let min_init: usize = total_in + 138;
    if out.capacity() < min_init {
        let est_out: usize = total_in + ((total_in >> 4) + 7) * 21;
        out.reserve(est_out);
    }
    let mut base_dst: *mut u8 = out.as_mut_ptr();
    let mut end_cap: *mut u8 = unsafe { base_dst.add(out.capacity()) };
    let mut end_safe: *mut u8 = unsafe { end_cap.sub(116) };
    let mut dst: *mut u8 = base_dst;
    let mut pos: usize = 0;
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    #[cfg(target_endian = "little")]
    {
        let mut scan: usize = 0;
        let ts_bytes: [u8; 16] = ts_lo.to_ne_bytes();
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        let (nl, bit_mask, ts_v, ts_hi_v): (
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
        ) = unsafe {
            (
                vdupq_n_u8(BR_BYTE),
                vld1q_u8(NEON_BIT_MASK.as_ptr()),
                vld1q_u8(ts_bytes.as_ptr()),
                vreinterpretq_u8_u32(vsetq_lane_u32::<3>(ts_hi, vdupq_n_u32(0))),
            )
        };
        #[cfg(target_arch = "x86_64")]
        let (nl, ts_v): (__m128i, __m128i) = unsafe {
            (
                _mm_set1_epi8(BR_BYTE as i8),
                _mm_loadu_si128(ts_bytes.as_ptr().cast::<__m128i>()),
            )
        };
        while scan + 64 <= total_in {
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            let mask: u64 = unsafe {
                let s_ptr: *const u8 = ptr.add(scan);
                neon_movemask_64(
                    vceqq_u8(vld1q_u8(s_ptr), nl),
                    vceqq_u8(vld1q_u8(s_ptr.add(16)), nl),
                    vceqq_u8(vld1q_u8(s_ptr.add(32)), nl),
                    vceqq_u8(vld1q_u8(s_ptr.add(48)), nl),
                    bit_mask,
                )
            };
            #[cfg(target_arch = "x86_64")]
            let mask: u64 = unsafe {
                let s_ptr: *const u8 = ptr.add(scan);
                let m0: u64 =
                    _mm_movemask_epi8(_mm_cmpeq_epi8(_mm_loadu_si128(s_ptr.cast::<__m128i>()), nl))
                        as u32 as u64;
                let m1: u64 = _mm_movemask_epi8(_mm_cmpeq_epi8(
                    _mm_loadu_si128(s_ptr.add(16).cast::<__m128i>()),
                    nl,
                )) as u32 as u64;
                let m2: u64 = _mm_movemask_epi8(_mm_cmpeq_epi8(
                    _mm_loadu_si128(s_ptr.add(32).cast::<__m128i>()),
                    nl,
                )) as u32 as u64;
                let m3: u64 = _mm_movemask_epi8(_mm_cmpeq_epi8(
                    _mm_loadu_si128(s_ptr.add(48).cast::<__m128i>()),
                    nl,
                )) as u32 as u64;
                m0 | (m1 << 16) | (m2 << 32) | (m3 << 48)
            };
            if mask != 0 {
                let mut rem_m: u64 = mask;
                while rem_m != 0 {
                    let nl_pos: usize = scan + (rem_m.trailing_zeros() as usize);
                    let raw_len: usize = nl_pos - pos;
                    if raw_len <= 63
                        && pos + 64 <= total_in
                        && dst <= end_safe
                        && (nl_pos == 0 || unsafe { *ptr.add(nl_pos - 1) } != CR_BYTE)
                    {
                        unsafe {
                            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
                            if raw_len <= 27 {
                                copy_ts_and_28b_fused_neon(dst, ts_v, ts_hi_v, ptr.add(pos));
                            } else if raw_len <= 43 {
                                copy_ts_and_44b_fused_neon(dst, ts_v, ts_hi_v, ptr.add(pos));
                            } else {
                                copy_ts_and_64b_neon(dst, ts_v, ts_hi, ptr.add(pos));
                            }
                            #[cfg(target_arch = "x86_64")]
                            copy_ts_and_64b_sse2(dst, ts_v, ts_hi, ptr.add(pos));
                            dst = dst.add(raw_len + 21);
                        }
                        pos = nl_pos + 1;
                        rem_m &= rem_m - 1;
                    } else if raw_len <= 91
                        && (rem_m & (rem_m - 1)) == 0
                        && pos + 96 <= total_in
                        && dst <= end_safe
                        && unsafe { *ptr.add(nl_pos - 1) } != CR_BYTE
                    {
                        unsafe {
                            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
                            copy_ts_and_92b_fused_neon(dst, ts_v, ts_hi_v, ptr.add(pos));
                            #[cfg(target_arch = "x86_64")]
                            copy_ts_and_96b_sse2(dst, ts_v, ts_hi, ptr.add(pos));
                            dst = dst.add(raw_len + 21);
                        }
                        pos = nl_pos + 1;
                        break;
                    } else {
                        let (b, d, e, p): (*mut u8, *mut u8, *mut u8, usize) = unsafe {
                            drain_mask_64_slow(
                                out,
                                (base_dst, dst, end_cap),
                                ts_parts,
                                (ptr, pos, scan, total_in, rem_m),
                            )
                        };
                        base_dst = b;
                        dst = d;
                        end_cap = e;
                        end_safe = unsafe { end_cap.sub(116) };
                        pos = p;
                        break;
                    }
                }
            }
            scan += 64;
        }
        let tail_need: usize = (total_in - pos) + ((total_in - scan) + 1) * 21;
        if (end_cap as usize) - (dst as usize) < tail_need {
            let (b, d, _): (*mut u8, *mut u8, *mut u8) =
                unsafe { grow_log_buf(out, base_dst, dst, tail_need) };
            base_dst = b;
            dst = d;
        }
        while scan < total_in {
            if unsafe { *ptr.add(scan) } == BR_BYTE {
                dst = unsafe { write_timestamped_line_unchecked(dst, ts_parts, (ptr, pos, scan)) };
                pos = scan + 1;
            }
            scan += 1;
        }
        if pos < total_in {
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            {
                dst = unsafe {
                    write_presplit_line_neon(
                        dst,
                        ts_v,
                        ts_hi_v,
                        ts_hi,
                        nl,
                        ptr.add(pos),
                        total_in - pos,
                    )
                };
            }
            #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
            {
                dst = unsafe {
                    write_timestamped_line_unchecked(dst, ts_parts, (ptr, pos, total_in))
                };
            }
        }
    }
    #[cfg(not(target_arch = "x86_64"))]
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    {
        let _: *mut u8 = end_safe;
        while pos < total_in {
            let nl_pos: usize = find_newline_simd(input_bytes, pos);
            let need: usize = (nl_pos - pos) + 21;
            if (end_cap as usize) - (dst as usize) < need {
                let (b, d, e): (*mut u8, *mut u8, *mut u8) =
                    unsafe { grow_log_buf(out, base_dst, dst, need + (total_in - pos)) };
                base_dst = b;
                dst = d;
                end_cap = e;
            }
            dst = unsafe { write_timestamped_line_unchecked(dst, ts_parts, (ptr, pos, nl_pos)) };
            pos = nl_pos + 1;
        }
    }
    unsafe {
        out.set_len(dst.offset_from(base_dst) as usize);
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
    let total_in: usize = input_bytes.len();
    if total_in == 0 {
        return String::new();
    }
    let first_nl: usize = find_newline_simd(input_bytes, 0);
    if first_nl == total_in {
        let trimmed: &[u8] = match input_bytes.strip_suffix(CR_SUFFIX) {
            Some(rest) => rest,
            None => input_bytes,
        };
        return format_single_line_fast(trimmed);
    }
    if total_in < 64 {
        let ptr: *const u8 = input_bytes.as_ptr();
        let mut extra_nls: usize = 0;
        let mut scan: usize = first_nl + 1;
        while scan < total_in {
            extra_nls += usize::from(unsafe { *ptr.add(scan) } == BR_BYTE);
            scan += 1;
        }
        let lines_cap: usize = extra_nls + 2;
        let exact_cap: usize = total_in + lines_cap * 21;
        let ts_parts: (u128, u32) = cached_timestamp_parts();
        let mut out: Vec<u8> = Vec::with_capacity(exact_cap);
        let base_dst: *mut u8 = out.as_mut_ptr();
        let mut dst: *mut u8 =
            unsafe { write_timestamped_line_unchecked(base_dst, ts_parts, (ptr, 0, first_nl)) };
        let mut pos: usize = first_nl + 1;
        while pos < total_in {
            let nl_pos: usize = find_newline_simd(input_bytes, pos);
            dst = unsafe { write_timestamped_line_unchecked(dst, ts_parts, (ptr, pos, nl_pos)) };
            pos = nl_pos + 1;
        }
        unsafe {
            out.set_len(dst.offset_from(base_dst) as usize);
            return String::from_utf8_unchecked(out);
        }
    }
    let mut out: String = String::new();
    common_log_into_str(input, &mut out);
    out
}

/// Emits one pre-split log line with hoisted NEON timestamp registers and fused `vextq_u8` stores.
///
/// # Arguments
///
/// - `*mut u8` - Destination write cursor with at least `raw_len + 21` writable bytes.
/// - `uint8x16_t` - Hoisted low 16 bytes of the cached timestamp prefix.
/// - `uint8x16_t` - Hoisted high 4 bytes of the cached timestamp prefix positioned at lanes `12..16`.
/// - `u32` - High 4 bytes of the cached timestamp prefix.
/// - `uint8x16_t` - Hoisted broadcast `'\n'` vector.
/// - `*const u8` - Source pointer to line start.
/// - `usize` - Line byte length.
///
/// # Returns
///
/// - `*mut u8` - Advanced write cursor immediately after the appended `\n`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
unsafe fn write_presplit_line_neon(
    dst: *mut u8,
    ts_v: uint8x16_t,
    ts_hi_v: uint8x16_t,
    ts_hi: u32,
    v_nl: uint8x16_t,
    src: *const u8,
    raw_len: usize,
) -> *mut u8 {
    unsafe {
        let mut line_len: usize = raw_len;
        if line_len > 0 && *src.add(line_len - 1) == CR_BYTE {
            line_len -= 1;
        }
        if line_len >= 16 {
            if line_len <= 27 {
                write_line_16_27_fused_neon(dst, ts_v, ts_hi_v, v_nl, src, line_len);
            } else if line_len <= 43 {
                write_line_32_43_fused_neon(dst, ts_v, ts_hi_v, v_nl, src, line_len);
            } else if line_len <= 59 {
                write_line_44_59_fused_neon(dst, ts_v, ts_hi_v, v_nl, src, line_len);
            } else if line_len <= 75 {
                write_line_60_75_fused_neon(dst, ts_v, ts_hi_v, v_nl, src, line_len);
            } else if line_len <= 91 {
                write_line_76_91_fused_neon(dst, ts_v, ts_hi_v, v_nl, src, line_len);
            } else {
                write_line_wide_fused_neon(dst, ts_v, ts_hi_v, v_nl, src, line_len);
            }
            return dst.add(line_len + 21);
        }
        vst1q_u8(dst, ts_v);
        dst.add(16).cast::<u32>().write_unaligned(ts_hi);
        let body: *mut u8 = dst.add(20);
        if line_len >= 8 {
            body.cast::<u64>()
                .write_unaligned(src.cast::<u64>().read_unaligned());
            body.add(line_len - 8)
                .cast::<u64>()
                .write_unaligned(src.add(line_len - 8).cast::<u64>().read_unaligned());
        } else if line_len >= 4 {
            body.cast::<u32>()
                .write_unaligned(src.cast::<u32>().read_unaligned());
            body.add(line_len - 4)
                .cast::<u32>()
                .write_unaligned(src.add(line_len - 4).cast::<u32>().read_unaligned());
        } else if line_len > 0 {
            *body = *src;
            *body.add(line_len >> 1) = *src.add(line_len >> 1);
            *body.add(line_len - 1) = *src.add(line_len - 1);
        }
        *body.add(line_len) = BR_BYTE;
        body.add(line_len + 1)
    }
}

/// Emits one LF-only pre-split line of length `16..=27` using 2 NEON loads and 3 fused 16-byte stores.
///
/// # Arguments
///
/// - `*mut u8` - Destination write cursor with at least `raw_len + 21` writable bytes.
/// - `uint8x16_t` - Hoisted low 16 bytes of the cached timestamp prefix.
/// - `uint8x16_t` - Hoisted high 4 bytes of the cached timestamp prefix positioned at bytes `12..16`.
/// - `uint8x16_t` - Hoisted broadcast `'\n'` vector.
/// - `*const u8` - Source pointer to line start with `raw_len` readable bytes (`16..=27`).
/// - `usize` - Line byte length in `16..=27`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn write_line_16_27_fused_neon(
    dst: *mut u8,
    ts_v: uint8x16_t,
    ts_hi_v: uint8x16_t,
    v_nl: uint8x16_t,
    src: *const u8,
    raw_len: usize,
) {
    unsafe {
        let a0: uint8x16_t = vld1q_u8(src);
        let a_end: uint8x16_t = vld1q_u8(src.add(raw_len - 16));
        vst1q_u8(dst, ts_v);
        vst1q_u8(dst.add(16), vextq_u8::<12>(ts_hi_v, a0));
        vst1q_u8(dst.add(raw_len + 5), vextq_u8::<1>(a_end, v_nl));
    }
}

/// Emits one LF-only pre-split line of length `28..=43` using 3 NEON loads and 4 fused 16-byte stores.
///
/// # Arguments
///
/// - `*mut u8` - Destination write cursor with at least `raw_len + 21` writable bytes.
/// - `uint8x16_t` - Hoisted low 16 bytes of the cached timestamp prefix.
/// - `uint8x16_t` - Hoisted high 4 bytes of the cached timestamp prefix positioned at bytes `12..16`.
/// - `uint8x16_t` - Hoisted broadcast `'\n'` vector.
/// - `*const u8` - Source pointer to line start with `raw_len` readable bytes (`28..=43`).
/// - `usize` - Line byte length in `28..=43`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn write_line_32_43_fused_neon(
    dst: *mut u8,
    ts_v: uint8x16_t,
    ts_hi_v: uint8x16_t,
    v_nl: uint8x16_t,
    src: *const u8,
    raw_len: usize,
) {
    unsafe {
        let a0: uint8x16_t = vld1q_u8(src);
        let a1: uint8x16_t = vld1q_u8(src.add(12));
        let a_end: uint8x16_t = vld1q_u8(src.add(raw_len - 16));
        vst1q_u8(dst, ts_v);
        vst1q_u8(dst.add(16), vextq_u8::<12>(ts_hi_v, a0));
        vst1q_u8(dst.add(32), a1);
        vst1q_u8(dst.add(raw_len + 5), vextq_u8::<1>(a_end, v_nl));
    }
}

/// Emits one LF-only pre-split line of length `44..=59` using 4 NEON loads and 5 fused 16-byte stores.
///
/// # Arguments
///
/// - `*mut u8` - Destination write cursor with at least `raw_len + 21` writable bytes.
/// - `uint8x16_t` - Hoisted low 16 bytes of the cached timestamp prefix.
/// - `uint8x16_t` - Hoisted high 4 bytes of the cached timestamp prefix positioned at bytes `12..16`.
/// - `uint8x16_t` - Hoisted broadcast `'\n'` vector.
/// - `*const u8` - Source pointer to line start with `raw_len` readable bytes (`44..=59`).
/// - `usize` - Line byte length in `44..=59`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn write_line_44_59_fused_neon(
    dst: *mut u8,
    ts_v: uint8x16_t,
    ts_hi_v: uint8x16_t,
    v_nl: uint8x16_t,
    src: *const u8,
    raw_len: usize,
) {
    unsafe {
        let a0: uint8x16_t = vld1q_u8(src);
        let a1: uint8x16_t = vld1q_u8(src.add(12));
        let a2: uint8x16_t = vld1q_u8(src.add(28));
        let a_end: uint8x16_t = vld1q_u8(src.add(raw_len - 16));
        vst1q_u8(dst, ts_v);
        vst1q_u8(dst.add(16), vextq_u8::<12>(ts_hi_v, a0));
        vst1q_u8(dst.add(32), a1);
        vst1q_u8(dst.add(48), a2);
        vst1q_u8(dst.add(raw_len + 5), vextq_u8::<1>(a_end, v_nl));
    }
}

/// Emits one LF-only pre-split line of length `60..=75` using 5 NEON loads and 6 fused 16-byte stores.
///
/// # Arguments
///
/// - `*mut u8` - Destination write cursor with at least `raw_len + 21` writable bytes.
/// - `uint8x16_t` - Hoisted low 16 bytes of the cached timestamp prefix.
/// - `uint8x16_t` - Hoisted high 4 bytes of the cached timestamp prefix positioned at bytes `12..16`.
/// - `uint8x16_t` - Hoisted broadcast `'\n'` vector.
/// - `*const u8` - Source pointer to line start with `raw_len` readable bytes (`60..=75`).
/// - `usize` - Line byte length in `60..=75`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn write_line_60_75_fused_neon(
    dst: *mut u8,
    ts_v: uint8x16_t,
    ts_hi_v: uint8x16_t,
    v_nl: uint8x16_t,
    src: *const u8,
    raw_len: usize,
) {
    unsafe {
        let a0: uint8x16_t = vld1q_u8(src);
        let a1: uint8x16_t = vld1q_u8(src.add(12));
        let a2: uint8x16_t = vld1q_u8(src.add(28));
        let a3: uint8x16_t = vld1q_u8(src.add(44));
        let a_end: uint8x16_t = vld1q_u8(src.add(raw_len - 16));
        vst1q_u8(dst, ts_v);
        vst1q_u8(dst.add(16), vextq_u8::<12>(ts_hi_v, a0));
        vst1q_u8(dst.add(32), a1);
        vst1q_u8(dst.add(48), a2);
        vst1q_u8(dst.add(64), a3);
        vst1q_u8(dst.add(raw_len + 5), vextq_u8::<1>(a_end, v_nl));
    }
}

/// Emits one LF-only pre-split line of length `76..=91` using 6 NEON loads and 7 fused 16-byte stores.
///
/// # Arguments
///
/// - `*mut u8` - Destination write cursor with at least `raw_len + 21` writable bytes.
/// - `uint8x16_t` - Hoisted low 16 bytes of the cached timestamp prefix.
/// - `uint8x16_t` - Hoisted high 4 bytes of the cached timestamp prefix positioned at bytes `12..16`.
/// - `uint8x16_t` - Hoisted broadcast `'\n'` vector.
/// - `*const u8` - Source pointer to line start with `raw_len` readable bytes (`76..=91`).
/// - `usize` - Line byte length in `76..=91`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn write_line_76_91_fused_neon(
    dst: *mut u8,
    ts_v: uint8x16_t,
    ts_hi_v: uint8x16_t,
    v_nl: uint8x16_t,
    src: *const u8,
    raw_len: usize,
) {
    unsafe {
        let a0: uint8x16_t = vld1q_u8(src);
        let a1: uint8x16_t = vld1q_u8(src.add(12));
        let a2: uint8x16_t = vld1q_u8(src.add(28));
        let a3: uint8x16_t = vld1q_u8(src.add(44));
        let a4: uint8x16_t = vld1q_u8(src.add(60));
        let a_end: uint8x16_t = vld1q_u8(src.add(raw_len - 16));
        vst1q_u8(dst, ts_v);
        vst1q_u8(dst.add(16), vextq_u8::<12>(ts_hi_v, a0));
        vst1q_u8(dst.add(32), a1);
        vst1q_u8(dst.add(48), a2);
        vst1q_u8(dst.add(64), a3);
        vst1q_u8(dst.add(80), a4);
        vst1q_u8(dst.add(raw_len + 5), vextq_u8::<1>(a_end, v_nl));
    }
}

/// Emits one LF-only pre-split line of length `>= 92` using fused timestamp/newline NEON stores and 64-byte unrolled body streaming.
///
/// # Arguments
///
/// - `*mut u8` - Destination write cursor with at least `raw_len + 21` writable bytes.
/// - `uint8x16_t` - Hoisted low 16 bytes of the cached timestamp prefix.
/// - `uint8x16_t` - Hoisted high 4 bytes of the cached timestamp prefix positioned at lanes `12..16`.
/// - `uint8x16_t` - Hoisted broadcast `'\n'` vector.
/// - `*const u8` - Source pointer to line start with `raw_len` readable bytes (`>= 92`).
/// - `usize` - Line byte length (`>= 92`).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn write_line_wide_fused_neon(
    dst: *mut u8,
    ts_v: uint8x16_t,
    ts_hi_v: uint8x16_t,
    v_nl: uint8x16_t,
    src: *const u8,
    raw_len: usize,
) {
    unsafe {
        let a0: uint8x16_t = vld1q_u8(src);
        vst1q_u8(dst, ts_v);
        vst1q_u8(dst.add(16), vextq_u8::<12>(ts_hi_v, a0));
        let mut s_off: usize = 12;
        let mut d_off: usize = 32;
        let limit: usize = raw_len - 15;
        while s_off + 64 <= limit {
            let v0: uint8x16_t = vld1q_u8(src.add(s_off));
            let v1: uint8x16_t = vld1q_u8(src.add(s_off + 16));
            let v2: uint8x16_t = vld1q_u8(src.add(s_off + 32));
            let v3: uint8x16_t = vld1q_u8(src.add(s_off + 48));
            vst1q_u8(dst.add(d_off), v0);
            vst1q_u8(dst.add(d_off + 16), v1);
            vst1q_u8(dst.add(d_off + 32), v2);
            vst1q_u8(dst.add(d_off + 48), v3);
            s_off += 64;
            d_off += 64;
        }
        while s_off + 16 <= limit {
            vst1q_u8(dst.add(d_off), vld1q_u8(src.add(s_off)));
            s_off += 16;
            d_off += 16;
        }
        if s_off < limit {
            vst1q_u8(dst.add(raw_len - 11), vld1q_u8(src.add(raw_len - 31)));
        }
        let a_end: uint8x16_t = vld1q_u8(src.add(raw_len - 16));
        vst1q_u8(dst.add(raw_len + 5), vextq_u8::<1>(a_end, v_nl));
    }
}

/// Emits one LF-only pre-split line of length `>= 92` using SSE2 64-byte unrolled body streaming.
///
/// # Arguments
///
/// - `*mut u8` - Destination write cursor with at least `raw_len + 21` writable bytes.
/// - `__m128i` - Hoisted low 16 bytes of the cached timestamp prefix.
/// - `u32` - High 4 bytes of the cached timestamp prefix.
/// - `*const u8` - Source pointer to line start with `raw_len` readable bytes (`>= 92`).
/// - `usize` - Line byte length (`>= 92`).
#[cfg(target_arch = "x86_64")]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn write_line_wide_sse2(
    dst: *mut u8,
    ts_v: __m128i,
    ts_hi: u32,
    src: *const u8,
    raw_len: usize,
) {
    unsafe {
        _mm_storeu_si128(dst.cast::<__m128i>(), ts_v);
        dst.add(16).cast::<u32>().write_unaligned(ts_hi);
        let body: *mut u8 = dst.add(20);
        let mut off: usize = 0;
        while off + 64 <= raw_len {
            let v0: __m128i = _mm_loadu_si128(src.add(off).cast::<__m128i>());
            let v1: __m128i = _mm_loadu_si128(src.add(off + 16).cast::<__m128i>());
            let v2: __m128i = _mm_loadu_si128(src.add(off + 32).cast::<__m128i>());
            let v3: __m128i = _mm_loadu_si128(src.add(off + 48).cast::<__m128i>());
            _mm_storeu_si128(body.add(off).cast::<__m128i>(), v0);
            _mm_storeu_si128(body.add(off + 16).cast::<__m128i>(), v1);
            _mm_storeu_si128(body.add(off + 32).cast::<__m128i>(), v2);
            _mm_storeu_si128(body.add(off + 48).cast::<__m128i>(), v3);
            off += 64;
        }
        while off + 16 <= raw_len {
            _mm_storeu_si128(
                body.add(off).cast::<__m128i>(),
                _mm_loadu_si128(src.add(off).cast::<__m128i>()),
            );
            off += 16;
        }
        if off < raw_len {
            _mm_storeu_si128(
                body.add(raw_len - 16).cast::<__m128i>(),
                _mm_loadu_si128(src.add(raw_len - 16).cast::<__m128i>()),
            );
        }
        *body.add(raw_len) = BR_BYTE;
    }
}

/// Formats pre-split log lines directly into `out_str` with exact pre-sizing and zero newline scanning.
///
/// # Arguments
///
/// - `&[&str]` - Pre-split log records without embedded newlines.
/// - `&mut String` - Reusable destination buffer cleared before writing.
#[inline(always)]
pub(crate) fn common_log_lines_into_slice(lines: &[&str], out_str: &mut String) {
    out_str.clear();
    let count: usize = lines.len();
    if count == 0 {
        return;
    }
    let ts_parts: (u128, u32) = cached_timestamp_parts();
    let mut total_out: usize = count * 21;
    let mut i: usize = 0;
    while i + 4 <= count {
        total_out += unsafe { lines.get_unchecked(i) }.len()
            + unsafe { lines.get_unchecked(i + 1) }.len()
            + unsafe { lines.get_unchecked(i + 2) }.len()
            + unsafe { lines.get_unchecked(i + 3) }.len();
        i += 4;
    }
    while i < count {
        total_out += unsafe { lines.get_unchecked(i) }.len();
        i += 1;
    }
    let out: &mut Vec<u8> = unsafe { out_str.as_mut_vec() };
    if out.capacity() < total_out {
        out.reserve(total_out);
    }
    let base_dst: *mut u8 = out.as_mut_ptr();
    let mut dst: *mut u8 = base_dst;
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    {
        let (ts_lo, ts_hi): (u128, u32) = ts_parts;
        let ts_bytes: [u8; 16] = ts_lo.to_ne_bytes();
        let ts_v: uint8x16_t = unsafe { vld1q_u8(ts_bytes.as_ptr()) };
        let ts_hi_v: uint8x16_t =
            unsafe { vreinterpretq_u8_u32(vsetq_lane_u32::<3>(ts_hi, vdupq_n_u32(0))) };
        let v_nl: uint8x16_t = unsafe { vdupq_n_u8(BR_BYTE) };
        let mut j: usize = 0;
        while j + 2 <= count {
            let line0: &[u8] = unsafe { lines.get_unchecked(j) }.as_bytes();
            let line1: &[u8] = unsafe { lines.get_unchecked(j + 1) }.as_bytes();
            let l0: usize = line0.len();
            let l1: usize = line1.len();
            let p0: *const u8 = line0.as_ptr();
            let p1: *const u8 = line1.as_ptr();
            dst = unsafe { write_presplit_line_neon(dst, ts_v, ts_hi_v, ts_hi, v_nl, p0, l0) };
            dst = unsafe { write_presplit_line_neon(dst, ts_v, ts_hi_v, ts_hi, v_nl, p1, l1) };
            j += 2;
        }
        if j < count {
            let line: &[u8] = unsafe { lines.get_unchecked(j) }.as_bytes();
            dst = unsafe {
                write_presplit_line_neon(dst, ts_v, ts_hi_v, ts_hi, v_nl, line.as_ptr(), line.len())
            };
        }
    }
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    {
        let mut j: usize = 0;
        while j < count {
            let line: &[u8] = unsafe { lines.get_unchecked(j) }.as_bytes();
            dst = unsafe {
                write_timestamped_line_unchecked(dst, ts_parts, (line.as_ptr(), 0, line.len()))
            };
            j += 1;
        }
    }
    unsafe {
        out.set_len(dst.offset_from(base_dst) as usize);
    }
}

/// Formats fixed-width pre-split log lines directly into `out_str` with O(1) sizing and 4-way constant-stride SIMD.
///
/// Falls back cleanly to [`common_log_lines_into_slice`] if any line differs in byte length from `lines[0]`
/// or ends with `\r`.
///
/// # Arguments
///
/// - `&[&str]` - Pre-split log records expected to share uniform byte width.
/// - `&mut String` - Reusable destination buffer cleared before writing.
#[inline]
pub(crate) fn common_log_lines_fixed_width_into_slice(lines: &[&str], out_str: &mut String) {
    out_str.clear();
    let count: usize = lines.len();
    if count == 0 {
        return;
    }
    let width: usize = unsafe { lines.get_unchecked(0) }.len();
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    if width.wrapping_sub(1) <= 6 {
        let stride: usize = width + 21;
        let total_out: usize = count * stride;
        let out: &mut Vec<u8> = unsafe { out_str.as_mut_vec() };
        if out.capacity() < total_out {
            out.reserve(total_out);
        }
        let (ts_lo, ts_hi): (u128, u32) = cached_timestamp_parts();
        let ts_bytes: [u8; 16] = ts_lo.to_ne_bytes();
        let ts_v: uint8x16_t = unsafe { vld1q_u8(ts_bytes.as_ptr()) };
        let base_dst: *mut u8 = out.as_mut_ptr();
        let mut dst: *mut u8 = base_dst;
        let stride2: usize = stride * 2;
        let stride3: usize = stride * 3;
        let stride4: usize = stride * 4;
        let nl_off: usize = width + 20;
        let mut j: usize = 0;
        while j + 4 <= count {
            let s0: &[u8] = unsafe { lines.get_unchecked(j) }.as_bytes();
            let s1: &[u8] = unsafe { lines.get_unchecked(j + 1) }.as_bytes();
            let s2: &[u8] = unsafe { lines.get_unchecked(j + 2) }.as_bytes();
            let s3: &[u8] = unsafe { lines.get_unchecked(j + 3) }.as_bytes();
            let p0: *const u8 = s0.as_ptr();
            let p1: *const u8 = s1.as_ptr();
            let p2: *const u8 = s2.as_ptr();
            let p3: *const u8 = s3.as_ptr();
            let same_w: bool = (s0.len() == width)
                & (s1.len() == width)
                & (s2.len() == width)
                & (s3.len() == width);
            if !same_w
                || unsafe { *p0.add(width - 1) } == CR_BYTE
                || unsafe { *p1.add(width - 1) } == CR_BYTE
                || unsafe { *p2.add(width - 1) } == CR_BYTE
                || unsafe { *p3.add(width - 1) } == CR_BYTE
            {
                common_log_lines_into_slice(lines, out_str);
                return;
            }
            unsafe {
                let d0: *mut u8 = dst;
                let d1: *mut u8 = dst.add(stride);
                let d2: *mut u8 = dst.add(stride2);
                let d3: *mut u8 = dst.add(stride3);
                vst1q_u8(d0, ts_v);
                d0.add(16).cast::<u32>().write_unaligned(ts_hi);
                vst1q_u8(d1, ts_v);
                d1.add(16).cast::<u32>().write_unaligned(ts_hi);
                vst1q_u8(d2, ts_v);
                d2.add(16).cast::<u32>().write_unaligned(ts_hi);
                vst1q_u8(d3, ts_v);
                d3.add(16).cast::<u32>().write_unaligned(ts_hi);
                if width >= 4 {
                    let tail: usize = width - 4;
                    let a0: u32 = p0.cast::<u32>().read_unaligned();
                    let a1: u32 = p0.add(tail).cast::<u32>().read_unaligned();
                    let b0: u32 = p1.cast::<u32>().read_unaligned();
                    let b1: u32 = p1.add(tail).cast::<u32>().read_unaligned();
                    let c0: u32 = p2.cast::<u32>().read_unaligned();
                    let c1: u32 = p2.add(tail).cast::<u32>().read_unaligned();
                    let e0: u32 = p3.cast::<u32>().read_unaligned();
                    let e1: u32 = p3.add(tail).cast::<u32>().read_unaligned();
                    d0.add(20).cast::<u32>().write_unaligned(a0);
                    d0.add(20 + tail).cast::<u32>().write_unaligned(a1);
                    d1.add(20).cast::<u32>().write_unaligned(b0);
                    d1.add(20 + tail).cast::<u32>().write_unaligned(b1);
                    d2.add(20).cast::<u32>().write_unaligned(c0);
                    d2.add(20 + tail).cast::<u32>().write_unaligned(c1);
                    d3.add(20).cast::<u32>().write_unaligned(e0);
                    d3.add(20 + tail).cast::<u32>().write_unaligned(e1);
                } else {
                    let mid: usize = width >> 1;
                    let last: usize = width - 1;
                    *d0.add(20) = *p0;
                    *d0.add(20 + mid) = *p0.add(mid);
                    *d0.add(20 + last) = *p0.add(last);
                    *d1.add(20) = *p1;
                    *d1.add(20 + mid) = *p1.add(mid);
                    *d1.add(20 + last) = *p1.add(last);
                    *d2.add(20) = *p2;
                    *d2.add(20 + mid) = *p2.add(mid);
                    *d2.add(20 + last) = *p2.add(last);
                    *d3.add(20) = *p3;
                    *d3.add(20 + mid) = *p3.add(mid);
                    *d3.add(20 + last) = *p3.add(last);
                }
                *d0.add(nl_off) = BR_BYTE;
                *d1.add(nl_off) = BR_BYTE;
                *d2.add(nl_off) = BR_BYTE;
                *d3.add(nl_off) = BR_BYTE;
                dst = dst.add(stride4);
            }
            j += 4;
        }
        while j < count {
            let s: &[u8] = unsafe { lines.get_unchecked(j) }.as_bytes();
            let p: *const u8 = s.as_ptr();
            if s.len() != width || unsafe { *p.add(width - 1) } == CR_BYTE {
                common_log_lines_into_slice(lines, out_str);
                return;
            }
            unsafe {
                vst1q_u8(dst, ts_v);
                dst.add(16).cast::<u32>().write_unaligned(ts_hi);
                if width >= 4 {
                    let tail: usize = width - 4;
                    dst.add(20)
                        .cast::<u32>()
                        .write_unaligned(p.cast::<u32>().read_unaligned());
                    dst.add(20 + tail)
                        .cast::<u32>()
                        .write_unaligned(p.add(tail).cast::<u32>().read_unaligned());
                } else {
                    let mid: usize = width >> 1;
                    let last: usize = width - 1;
                    *dst.add(20) = *p;
                    *dst.add(20 + mid) = *p.add(mid);
                    *dst.add(20 + last) = *p.add(last);
                }
                *dst.add(nl_off) = BR_BYTE;
                dst = dst.add(stride);
            }
            j += 1;
        }
        unsafe {
            out.set_len(total_out);
        }
        return;
    }
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    if width.wrapping_sub(8) <= 7 {
        let stride: usize = width + 21;
        let total_out: usize = count * stride;
        let out: &mut Vec<u8> = unsafe { out_str.as_mut_vec() };
        if out.capacity() < total_out {
            out.reserve(total_out);
        }
        let (ts_lo, ts_hi): (u128, u32) = cached_timestamp_parts();
        let ts_bytes: [u8; 16] = ts_lo.to_ne_bytes();
        let ts_v: uint8x16_t = unsafe { vld1q_u8(ts_bytes.as_ptr()) };
        let base_dst: *mut u8 = out.as_mut_ptr();
        let mut dst: *mut u8 = base_dst;
        let stride2: usize = stride * 2;
        let stride3: usize = stride * 3;
        let stride4: usize = stride * 4;
        let ts_hi_64: u64 = u64::from(ts_hi);
        let nl_hi_64: u64 = u64::from(BR_BYTE) << 56;
        let tail_src: usize = width - 8;
        let tail_nl_dst: usize = width + 13;
        let need_mid: bool = width > 11;
        let mut j: usize = 0;
        while j + 4 <= count {
            let s0: &[u8] = unsafe { lines.get_unchecked(j) }.as_bytes();
            let s1: &[u8] = unsafe { lines.get_unchecked(j + 1) }.as_bytes();
            let s2: &[u8] = unsafe { lines.get_unchecked(j + 2) }.as_bytes();
            let s3: &[u8] = unsafe { lines.get_unchecked(j + 3) }.as_bytes();
            let p0: *const u8 = s0.as_ptr();
            let p1: *const u8 = s1.as_ptr();
            let p2: *const u8 = s2.as_ptr();
            let p3: *const u8 = s3.as_ptr();
            let same_w: bool = (s0.len() == width)
                & (s1.len() == width)
                & (s2.len() == width)
                & (s3.len() == width);
            if !same_w
                || unsafe { *p0.add(width - 1) } == CR_BYTE
                || unsafe { *p1.add(width - 1) } == CR_BYTE
                || unsafe { *p2.add(width - 1) } == CR_BYTE
                || unsafe { *p3.add(width - 1) } == CR_BYTE
            {
                common_log_lines_into_slice(lines, out_str);
                return;
            }
            unsafe {
                let d0: *mut u8 = dst;
                let d1: *mut u8 = dst.add(stride);
                let d2: *mut u8 = dst.add(stride2);
                let d3: *mut u8 = dst.add(stride3);
                let a0: u64 = p0.cast::<u64>().read_unaligned();
                let a1: u64 = p0.add(tail_src).cast::<u64>().read_unaligned();
                let b0: u64 = p1.cast::<u64>().read_unaligned();
                let b1: u64 = p1.add(tail_src).cast::<u64>().read_unaligned();
                vst1q_u8(d0, ts_v);
                d0.add(16)
                    .cast::<u64>()
                    .write_unaligned(ts_hi_64 | (a0 << 32));
                if need_mid {
                    d0.add(20).cast::<u64>().write_unaligned(a0);
                }
                d0.add(tail_nl_dst)
                    .cast::<u64>()
                    .write_unaligned((a1 >> 8) | nl_hi_64);
                vst1q_u8(d1, ts_v);
                d1.add(16)
                    .cast::<u64>()
                    .write_unaligned(ts_hi_64 | (b0 << 32));
                if need_mid {
                    d1.add(20).cast::<u64>().write_unaligned(b0);
                }
                d1.add(tail_nl_dst)
                    .cast::<u64>()
                    .write_unaligned((b1 >> 8) | nl_hi_64);
                let c0: u64 = p2.cast::<u64>().read_unaligned();
                let c1: u64 = p2.add(tail_src).cast::<u64>().read_unaligned();
                let e0: u64 = p3.cast::<u64>().read_unaligned();
                let e1: u64 = p3.add(tail_src).cast::<u64>().read_unaligned();
                vst1q_u8(d2, ts_v);
                d2.add(16)
                    .cast::<u64>()
                    .write_unaligned(ts_hi_64 | (c0 << 32));
                if need_mid {
                    d2.add(20).cast::<u64>().write_unaligned(c0);
                }
                d2.add(tail_nl_dst)
                    .cast::<u64>()
                    .write_unaligned((c1 >> 8) | nl_hi_64);
                vst1q_u8(d3, ts_v);
                d3.add(16)
                    .cast::<u64>()
                    .write_unaligned(ts_hi_64 | (e0 << 32));
                if need_mid {
                    d3.add(20).cast::<u64>().write_unaligned(e0);
                }
                d3.add(tail_nl_dst)
                    .cast::<u64>()
                    .write_unaligned((e1 >> 8) | nl_hi_64);
                dst = dst.add(stride4);
            }
            j += 4;
        }
        while j < count {
            let s: &[u8] = unsafe { lines.get_unchecked(j) }.as_bytes();
            if s.len() != width || unsafe { *s.as_ptr().add(width - 1) } == CR_BYTE {
                common_log_lines_into_slice(lines, out_str);
                return;
            }
            unsafe {
                let p: *const u8 = s.as_ptr();
                let a0: u64 = p.cast::<u64>().read_unaligned();
                let a1: u64 = p.add(tail_src).cast::<u64>().read_unaligned();
                vst1q_u8(dst, ts_v);
                dst.add(16)
                    .cast::<u64>()
                    .write_unaligned(ts_hi_64 | (a0 << 32));
                if need_mid {
                    dst.add(20).cast::<u64>().write_unaligned(a0);
                }
                dst.add(tail_nl_dst)
                    .cast::<u64>()
                    .write_unaligned((a1 >> 8) | nl_hi_64);
                dst = dst.add(stride);
            }
            j += 1;
        }
        unsafe {
            out.set_len(total_out);
        }
        return;
    }
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    if width.wrapping_sub(16) <= 11 {
        let stride: usize = width + 21;
        let total_out: usize = count * stride;
        let out: &mut Vec<u8> = unsafe { out_str.as_mut_vec() };
        if out.capacity() < total_out {
            out.reserve(total_out);
        }
        let (ts_lo, ts_hi): (u128, u32) = cached_timestamp_parts();
        let ts_bytes: [u8; 16] = ts_lo.to_ne_bytes();
        let ts_v: uint8x16_t = unsafe { vld1q_u8(ts_bytes.as_ptr()) };
        let ts_hi_v: uint8x16_t =
            unsafe { vreinterpretq_u8_u32(vsetq_lane_u32::<3>(ts_hi, vdupq_n_u32(0))) };
        let v_nl: uint8x16_t = unsafe { vdupq_n_u8(BR_BYTE) };
        let base_dst: *mut u8 = out.as_mut_ptr();
        let mut dst: *mut u8 = base_dst;
        let stride2: usize = stride * 2;
        let stride3: usize = stride * 3;
        let stride4: usize = stride * 4;
        let tail_off: usize = width - 16;
        let end_off: usize = width + 5;
        let mut j: usize = 0;
        while j + 4 <= count {
            let s0: &[u8] = unsafe { lines.get_unchecked(j) }.as_bytes();
            let s1: &[u8] = unsafe { lines.get_unchecked(j + 1) }.as_bytes();
            let s2: &[u8] = unsafe { lines.get_unchecked(j + 2) }.as_bytes();
            let s3: &[u8] = unsafe { lines.get_unchecked(j + 3) }.as_bytes();
            let p0: *const u8 = s0.as_ptr();
            let p1: *const u8 = s1.as_ptr();
            let p2: *const u8 = s2.as_ptr();
            let p3: *const u8 = s3.as_ptr();
            let same_w: bool = (s0.len() == width)
                & (s1.len() == width)
                & (s2.len() == width)
                & (s3.len() == width);
            if !same_w
                || unsafe { *p0.add(width - 1) } == CR_BYTE
                || unsafe { *p1.add(width - 1) } == CR_BYTE
                || unsafe { *p2.add(width - 1) } == CR_BYTE
                || unsafe { *p3.add(width - 1) } == CR_BYTE
            {
                common_log_lines_into_slice(lines, out_str);
                return;
            }
            unsafe {
                let d0: *mut u8 = dst;
                let d1: *mut u8 = dst.add(stride);
                let d2: *mut u8 = dst.add(stride2);
                let d3: *mut u8 = dst.add(stride3);
                let a0: uint8x16_t = vld1q_u8(p0);
                let a1: uint8x16_t = vld1q_u8(p0.add(tail_off));
                let b0: uint8x16_t = vld1q_u8(p1);
                let b1: uint8x16_t = vld1q_u8(p1.add(tail_off));
                vst1q_u8(d0, ts_v);
                vst1q_u8(d0.add(16), vextq_u8::<12>(ts_hi_v, a0));
                vst1q_u8(d0.add(end_off), vextq_u8::<1>(a1, v_nl));
                vst1q_u8(d1, ts_v);
                vst1q_u8(d1.add(16), vextq_u8::<12>(ts_hi_v, b0));
                vst1q_u8(d1.add(end_off), vextq_u8::<1>(b1, v_nl));
                let c0: uint8x16_t = vld1q_u8(p2);
                let c1: uint8x16_t = vld1q_u8(p2.add(tail_off));
                let e0: uint8x16_t = vld1q_u8(p3);
                let e1: uint8x16_t = vld1q_u8(p3.add(tail_off));
                vst1q_u8(d2, ts_v);
                vst1q_u8(d2.add(16), vextq_u8::<12>(ts_hi_v, c0));
                vst1q_u8(d2.add(end_off), vextq_u8::<1>(c1, v_nl));
                vst1q_u8(d3, ts_v);
                vst1q_u8(d3.add(16), vextq_u8::<12>(ts_hi_v, e0));
                vst1q_u8(d3.add(end_off), vextq_u8::<1>(e1, v_nl));
                dst = dst.add(stride4);
            }
            j += 4;
        }
        while j < count {
            let s: &[u8] = unsafe { lines.get_unchecked(j) }.as_bytes();
            if s.len() != width || unsafe { *s.as_ptr().add(width - 1) } == CR_BYTE {
                common_log_lines_into_slice(lines, out_str);
                return;
            }
            unsafe {
                write_line_16_27_fused_neon(dst, ts_v, ts_hi_v, v_nl, s.as_ptr(), width);
                dst = dst.add(stride);
            }
            j += 1;
        }
        unsafe {
            out.set_len(total_out);
        }
        return;
    }
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    if width.wrapping_sub(28) <= 15 {
        let stride: usize = width + 21;
        let total_out: usize = count * stride;
        let out: &mut Vec<u8> = unsafe { out_str.as_mut_vec() };
        if out.capacity() < total_out {
            out.reserve(total_out);
        }
        let (ts_lo, ts_hi): (u128, u32) = cached_timestamp_parts();
        let ts_bytes: [u8; 16] = ts_lo.to_ne_bytes();
        let ts_v: uint8x16_t = unsafe { vld1q_u8(ts_bytes.as_ptr()) };
        let ts_hi_v: uint8x16_t =
            unsafe { vreinterpretq_u8_u32(vsetq_lane_u32::<3>(ts_hi, vdupq_n_u32(0))) };
        let v_nl: uint8x16_t = unsafe { vdupq_n_u8(BR_BYTE) };
        let base_dst: *mut u8 = out.as_mut_ptr();
        let mut dst: *mut u8 = base_dst;
        let stride2: usize = stride * 2;
        let stride3: usize = stride * 3;
        let stride4: usize = stride * 4;
        let tail_off: usize = width - 16;
        let end_off: usize = width + 5;
        let mut j: usize = 0;
        while j + 4 <= count {
            let s0: &[u8] = unsafe { lines.get_unchecked(j) }.as_bytes();
            let s1: &[u8] = unsafe { lines.get_unchecked(j + 1) }.as_bytes();
            let s2: &[u8] = unsafe { lines.get_unchecked(j + 2) }.as_bytes();
            let s3: &[u8] = unsafe { lines.get_unchecked(j + 3) }.as_bytes();
            let p0: *const u8 = s0.as_ptr();
            let p1: *const u8 = s1.as_ptr();
            let p2: *const u8 = s2.as_ptr();
            let p3: *const u8 = s3.as_ptr();
            let same_w: bool = (s0.len() == width)
                & (s1.len() == width)
                & (s2.len() == width)
                & (s3.len() == width);
            if !same_w
                || unsafe { *p0.add(width - 1) } == CR_BYTE
                || unsafe { *p1.add(width - 1) } == CR_BYTE
                || unsafe { *p2.add(width - 1) } == CR_BYTE
                || unsafe { *p3.add(width - 1) } == CR_BYTE
            {
                common_log_lines_into_slice(lines, out_str);
                return;
            }
            unsafe {
                let d0: *mut u8 = dst;
                let d1: *mut u8 = dst.add(stride);
                let d2: *mut u8 = dst.add(stride2);
                let d3: *mut u8 = dst.add(stride3);
                let a0: uint8x16_t = vld1q_u8(p0);
                let a1: uint8x16_t = vld1q_u8(p0.add(12));
                let a2: uint8x16_t = vld1q_u8(p0.add(tail_off));
                let b0: uint8x16_t = vld1q_u8(p1);
                let b1: uint8x16_t = vld1q_u8(p1.add(12));
                let b2: uint8x16_t = vld1q_u8(p1.add(tail_off));
                vst1q_u8(d0, ts_v);
                vst1q_u8(d0.add(16), vextq_u8::<12>(ts_hi_v, a0));
                vst1q_u8(d0.add(32), a1);
                vst1q_u8(d0.add(end_off), vextq_u8::<1>(a2, v_nl));
                vst1q_u8(d1, ts_v);
                vst1q_u8(d1.add(16), vextq_u8::<12>(ts_hi_v, b0));
                vst1q_u8(d1.add(32), b1);
                vst1q_u8(d1.add(end_off), vextq_u8::<1>(b2, v_nl));
                let c0: uint8x16_t = vld1q_u8(p2);
                let c1: uint8x16_t = vld1q_u8(p2.add(12));
                let c2: uint8x16_t = vld1q_u8(p2.add(tail_off));
                let e0: uint8x16_t = vld1q_u8(p3);
                let e1: uint8x16_t = vld1q_u8(p3.add(12));
                let e2: uint8x16_t = vld1q_u8(p3.add(tail_off));
                vst1q_u8(d2, ts_v);
                vst1q_u8(d2.add(16), vextq_u8::<12>(ts_hi_v, c0));
                vst1q_u8(d2.add(32), c1);
                vst1q_u8(d2.add(end_off), vextq_u8::<1>(c2, v_nl));
                vst1q_u8(d3, ts_v);
                vst1q_u8(d3.add(16), vextq_u8::<12>(ts_hi_v, e0));
                vst1q_u8(d3.add(32), e1);
                vst1q_u8(d3.add(end_off), vextq_u8::<1>(e2, v_nl));
                dst = dst.add(stride4);
            }
            j += 4;
        }
        while j < count {
            let s: &[u8] = unsafe { lines.get_unchecked(j) }.as_bytes();
            if s.len() != width || unsafe { *s.as_ptr().add(width - 1) } == CR_BYTE {
                common_log_lines_into_slice(lines, out_str);
                return;
            }
            unsafe {
                write_line_32_43_fused_neon(dst, ts_v, ts_hi_v, v_nl, s.as_ptr(), width);
                dst = dst.add(stride);
            }
            j += 1;
        }
        unsafe {
            out.set_len(total_out);
        }
        return;
    }
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    if width.wrapping_sub(44) <= 15 {
        let stride: usize = width + 21;
        let total_out: usize = count * stride;
        let out: &mut Vec<u8> = unsafe { out_str.as_mut_vec() };
        if out.capacity() < total_out {
            out.reserve(total_out);
        }
        let (ts_lo, ts_hi): (u128, u32) = cached_timestamp_parts();
        let ts_bytes: [u8; 16] = ts_lo.to_ne_bytes();
        let ts_v: uint8x16_t = unsafe { vld1q_u8(ts_bytes.as_ptr()) };
        let ts_hi_v: uint8x16_t =
            unsafe { vreinterpretq_u8_u32(vsetq_lane_u32::<3>(ts_hi, vdupq_n_u32(0))) };
        let v_nl: uint8x16_t = unsafe { vdupq_n_u8(BR_BYTE) };
        let base_dst: *mut u8 = out.as_mut_ptr();
        let mut dst: *mut u8 = base_dst;
        let stride2: usize = stride * 2;
        let stride3: usize = stride * 3;
        let stride4: usize = stride * 4;
        let tail_off: usize = width - 16;
        let end_off: usize = width + 5;
        let mut j: usize = 0;
        while j + 4 <= count {
            let s0: &[u8] = unsafe { lines.get_unchecked(j) }.as_bytes();
            let s1: &[u8] = unsafe { lines.get_unchecked(j + 1) }.as_bytes();
            let s2: &[u8] = unsafe { lines.get_unchecked(j + 2) }.as_bytes();
            let s3: &[u8] = unsafe { lines.get_unchecked(j + 3) }.as_bytes();
            let p0: *const u8 = s0.as_ptr();
            let p1: *const u8 = s1.as_ptr();
            let p2: *const u8 = s2.as_ptr();
            let p3: *const u8 = s3.as_ptr();
            let same_w: bool = (s0.len() == width)
                & (s1.len() == width)
                & (s2.len() == width)
                & (s3.len() == width);
            if !same_w
                || unsafe { *p0.add(width - 1) } == CR_BYTE
                || unsafe { *p1.add(width - 1) } == CR_BYTE
                || unsafe { *p2.add(width - 1) } == CR_BYTE
                || unsafe { *p3.add(width - 1) } == CR_BYTE
            {
                common_log_lines_into_slice(lines, out_str);
                return;
            }
            unsafe {
                let d0: *mut u8 = dst;
                let d1: *mut u8 = dst.add(stride);
                let d2: *mut u8 = dst.add(stride2);
                let d3: *mut u8 = dst.add(stride3);
                let a0: uint8x16_t = vld1q_u8(p0);
                let a1: uint8x16_t = vld1q_u8(p0.add(12));
                let a2: uint8x16_t = vld1q_u8(p0.add(28));
                let a3: uint8x16_t = vld1q_u8(p0.add(tail_off));
                let b0: uint8x16_t = vld1q_u8(p1);
                let b1: uint8x16_t = vld1q_u8(p1.add(12));
                let b2: uint8x16_t = vld1q_u8(p1.add(28));
                let b3: uint8x16_t = vld1q_u8(p1.add(tail_off));
                vst1q_u8(d0, ts_v);
                vst1q_u8(d0.add(16), vextq_u8::<12>(ts_hi_v, a0));
                vst1q_u8(d0.add(32), a1);
                vst1q_u8(d0.add(48), a2);
                vst1q_u8(d0.add(end_off), vextq_u8::<1>(a3, v_nl));
                vst1q_u8(d1, ts_v);
                vst1q_u8(d1.add(16), vextq_u8::<12>(ts_hi_v, b0));
                vst1q_u8(d1.add(32), b1);
                vst1q_u8(d1.add(48), b2);
                vst1q_u8(d1.add(end_off), vextq_u8::<1>(b3, v_nl));
                let c0: uint8x16_t = vld1q_u8(p2);
                let c1: uint8x16_t = vld1q_u8(p2.add(12));
                let c2: uint8x16_t = vld1q_u8(p2.add(28));
                let c3: uint8x16_t = vld1q_u8(p2.add(tail_off));
                let e0: uint8x16_t = vld1q_u8(p3);
                let e1: uint8x16_t = vld1q_u8(p3.add(12));
                let e2: uint8x16_t = vld1q_u8(p3.add(28));
                let e3: uint8x16_t = vld1q_u8(p3.add(tail_off));
                vst1q_u8(d2, ts_v);
                vst1q_u8(d2.add(16), vextq_u8::<12>(ts_hi_v, c0));
                vst1q_u8(d2.add(32), c1);
                vst1q_u8(d2.add(48), c2);
                vst1q_u8(d2.add(end_off), vextq_u8::<1>(c3, v_nl));
                vst1q_u8(d3, ts_v);
                vst1q_u8(d3.add(16), vextq_u8::<12>(ts_hi_v, e0));
                vst1q_u8(d3.add(32), e1);
                vst1q_u8(d3.add(48), e2);
                vst1q_u8(d3.add(end_off), vextq_u8::<1>(e3, v_nl));
                dst = dst.add(stride4);
            }
            j += 4;
        }
        while j < count {
            let s: &[u8] = unsafe { lines.get_unchecked(j) }.as_bytes();
            if s.len() != width || unsafe { *s.as_ptr().add(width - 1) } == CR_BYTE {
                common_log_lines_into_slice(lines, out_str);
                return;
            }
            unsafe {
                write_line_44_59_fused_neon(dst, ts_v, ts_hi_v, v_nl, s.as_ptr(), width);
                dst = dst.add(stride);
            }
            j += 1;
        }
        unsafe {
            out.set_len(total_out);
        }
        return;
    }
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    if width.wrapping_sub(60) <= 31 {
        let stride: usize = width + 21;
        let total_out: usize = count * stride;
        let out: &mut Vec<u8> = unsafe { out_str.as_mut_vec() };
        if out.capacity() < total_out {
            out.reserve(total_out);
        }
        let (ts_lo, ts_hi): (u128, u32) = cached_timestamp_parts();
        let ts_bytes: [u8; 16] = ts_lo.to_ne_bytes();
        let ts_v: uint8x16_t = unsafe { vld1q_u8(ts_bytes.as_ptr()) };
        let ts_hi_v: uint8x16_t =
            unsafe { vreinterpretq_u8_u32(vsetq_lane_u32::<3>(ts_hi, vdupq_n_u32(0))) };
        let v_nl: uint8x16_t = unsafe { vdupq_n_u8(BR_BYTE) };
        let base_dst: *mut u8 = out.as_mut_ptr();
        let mut dst: *mut u8 = base_dst;
        let stride2: usize = stride * 2;
        let stride3: usize = stride * 3;
        let stride4: usize = stride * 4;
        let is_wide: bool = width >= 76;
        let mut j: usize = 0;
        while j + 4 <= count {
            let s0: &[u8] = unsafe { lines.get_unchecked(j) }.as_bytes();
            let s1: &[u8] = unsafe { lines.get_unchecked(j + 1) }.as_bytes();
            let s2: &[u8] = unsafe { lines.get_unchecked(j + 2) }.as_bytes();
            let s3: &[u8] = unsafe { lines.get_unchecked(j + 3) }.as_bytes();
            let p0: *const u8 = s0.as_ptr();
            let p1: *const u8 = s1.as_ptr();
            let p2: *const u8 = s2.as_ptr();
            let p3: *const u8 = s3.as_ptr();
            let same_w: bool = (s0.len() == width)
                & (s1.len() == width)
                & (s2.len() == width)
                & (s3.len() == width);
            if !same_w
                || unsafe { *p0.add(width - 1) } == CR_BYTE
                || unsafe { *p1.add(width - 1) } == CR_BYTE
                || unsafe { *p2.add(width - 1) } == CR_BYTE
                || unsafe { *p3.add(width - 1) } == CR_BYTE
            {
                common_log_lines_into_slice(lines, out_str);
                return;
            }
            unsafe {
                if is_wide {
                    write_line_76_91_fused_neon(dst, ts_v, ts_hi_v, v_nl, p0, width);
                    write_line_76_91_fused_neon(dst.add(stride), ts_v, ts_hi_v, v_nl, p1, width);
                    write_line_76_91_fused_neon(dst.add(stride2), ts_v, ts_hi_v, v_nl, p2, width);
                    write_line_76_91_fused_neon(dst.add(stride3), ts_v, ts_hi_v, v_nl, p3, width);
                } else {
                    write_line_60_75_fused_neon(dst, ts_v, ts_hi_v, v_nl, p0, width);
                    write_line_60_75_fused_neon(dst.add(stride), ts_v, ts_hi_v, v_nl, p1, width);
                    write_line_60_75_fused_neon(dst.add(stride2), ts_v, ts_hi_v, v_nl, p2, width);
                    write_line_60_75_fused_neon(dst.add(stride3), ts_v, ts_hi_v, v_nl, p3, width);
                }
                dst = dst.add(stride4);
            }
            j += 4;
        }
        while j < count {
            let s: &[u8] = unsafe { lines.get_unchecked(j) }.as_bytes();
            if s.len() != width || unsafe { *s.as_ptr().add(width - 1) } == CR_BYTE {
                common_log_lines_into_slice(lines, out_str);
                return;
            }
            unsafe {
                if is_wide {
                    write_line_76_91_fused_neon(dst, ts_v, ts_hi_v, v_nl, s.as_ptr(), width);
                } else {
                    write_line_60_75_fused_neon(dst, ts_v, ts_hi_v, v_nl, s.as_ptr(), width);
                }
                dst = dst.add(stride);
            }
            j += 1;
        }
        unsafe {
            out.set_len(total_out);
        }
        return;
    }
    #[cfg(target_arch = "x86_64")]
    if width.wrapping_sub(60) <= 31 {
        let stride: usize = width + 21;
        let total_out: usize = count * stride;
        let out: &mut Vec<u8> = unsafe { out_str.as_mut_vec() };
        if out.capacity() < total_out {
            out.reserve(total_out);
        }
        let (ts_lo, ts_hi): (u128, u32) = cached_timestamp_parts();
        let ts_bytes: [u8; 16] = ts_lo.to_ne_bytes();
        let ts_v: __m128i = unsafe { _mm_loadu_si128(ts_bytes.as_ptr().cast::<__m128i>()) };
        let base_dst: *mut u8 = out.as_mut_ptr();
        let mut dst: *mut u8 = base_dst;
        let tail_off: usize = width - 16;
        let mid_off: usize = width - 32;
        let mut j: usize = 0;
        while j < count {
            let s: &[u8] = unsafe { lines.get_unchecked(j) }.as_bytes();
            let p: *const u8 = s.as_ptr();
            if s.len() != width || unsafe { *p.add(width - 1) } == CR_BYTE {
                common_log_lines_into_slice(lines, out_str);
                return;
            }
            unsafe {
                let a0: __m128i = _mm_loadu_si128(p.cast::<__m128i>());
                let a1: __m128i = _mm_loadu_si128(p.add(16).cast::<__m128i>());
                let a2: __m128i = _mm_loadu_si128(p.add(32).cast::<__m128i>());
                let a3: __m128i = _mm_loadu_si128(p.add(48).cast::<__m128i>());
                let a4: __m128i = _mm_loadu_si128(p.add(mid_off).cast::<__m128i>());
                let a5: __m128i = _mm_loadu_si128(p.add(tail_off).cast::<__m128i>());
                _mm_storeu_si128(dst.cast::<__m128i>(), ts_v);
                dst.add(16).cast::<u32>().write_unaligned(ts_hi);
                let body: *mut u8 = dst.add(20);
                _mm_storeu_si128(body.cast::<__m128i>(), a0);
                _mm_storeu_si128(body.add(16).cast::<__m128i>(), a1);
                _mm_storeu_si128(body.add(32).cast::<__m128i>(), a2);
                _mm_storeu_si128(body.add(48).cast::<__m128i>(), a3);
                _mm_storeu_si128(body.add(mid_off).cast::<__m128i>(), a4);
                _mm_storeu_si128(body.add(tail_off).cast::<__m128i>(), a5);
                *body.add(width) = BR_BYTE;
                dst = dst.add(stride);
            }
            j += 1;
        }
        unsafe {
            out.set_len(total_out);
        }
        return;
    }
    #[cfg(target_arch = "x86_64")]
    if width.wrapping_sub(32) <= 27 {
        let stride: usize = width + 21;
        let total_out: usize = count * stride;
        let out: &mut Vec<u8> = unsafe { out_str.as_mut_vec() };
        if out.capacity() < total_out {
            out.reserve(total_out);
        }
        let (ts_lo, ts_hi): (u128, u32) = cached_timestamp_parts();
        let ts_bytes: [u8; 16] = ts_lo.to_ne_bytes();
        let ts_v: __m128i = unsafe { _mm_loadu_si128(ts_bytes.as_ptr().cast::<__m128i>()) };
        let base_dst: *mut u8 = out.as_mut_ptr();
        let mut dst: *mut u8 = base_dst;
        let tail_off: usize = width - 16;
        let mid_off: usize = width - 32;
        let mut j: usize = 0;
        while j < count {
            let s: &[u8] = unsafe { lines.get_unchecked(j) }.as_bytes();
            let p: *const u8 = s.as_ptr();
            if s.len() != width || unsafe { *p.add(width - 1) } == CR_BYTE {
                common_log_lines_into_slice(lines, out_str);
                return;
            }
            unsafe {
                let a0: __m128i = _mm_loadu_si128(p.cast::<__m128i>());
                let a1: __m128i = _mm_loadu_si128(p.add(16).cast::<__m128i>());
                let a2: __m128i = _mm_loadu_si128(p.add(mid_off).cast::<__m128i>());
                let a3: __m128i = _mm_loadu_si128(p.add(tail_off).cast::<__m128i>());
                _mm_storeu_si128(dst.cast::<__m128i>(), ts_v);
                dst.add(16).cast::<u32>().write_unaligned(ts_hi);
                let body: *mut u8 = dst.add(20);
                _mm_storeu_si128(body.cast::<__m128i>(), a0);
                _mm_storeu_si128(body.add(16).cast::<__m128i>(), a1);
                _mm_storeu_si128(body.add(mid_off).cast::<__m128i>(), a2);
                _mm_storeu_si128(body.add(tail_off).cast::<__m128i>(), a3);
                *body.add(width) = BR_BYTE;
                dst = dst.add(stride);
            }
            j += 1;
        }
        unsafe {
            out.set_len(total_out);
        }
        return;
    }
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    if width >= 92 {
        let stride: usize = width + 21;
        let total_out: usize = count * stride;
        let out: &mut Vec<u8> = unsafe { out_str.as_mut_vec() };
        if out.capacity() < total_out {
            out.reserve(total_out);
        }
        let (ts_lo, ts_hi): (u128, u32) = cached_timestamp_parts();
        let ts_bytes: [u8; 16] = ts_lo.to_ne_bytes();
        let ts_v: uint8x16_t = unsafe { vld1q_u8(ts_bytes.as_ptr()) };
        let ts_hi_v: uint8x16_t =
            unsafe { vreinterpretq_u8_u32(vsetq_lane_u32::<3>(ts_hi, vdupq_n_u32(0))) };
        let v_nl: uint8x16_t = unsafe { vdupq_n_u8(BR_BYTE) };
        let base_dst: *mut u8 = out.as_mut_ptr();
        let mut dst: *mut u8 = base_dst;
        let stride2: usize = stride * 2;
        let mut j: usize = 0;
        while j + 2 <= count {
            let s0: &[u8] = unsafe { lines.get_unchecked(j) }.as_bytes();
            let s1: &[u8] = unsafe { lines.get_unchecked(j + 1) }.as_bytes();
            let p0: *const u8 = s0.as_ptr();
            let p1: *const u8 = s1.as_ptr();
            if ((s0.len() != width) | (s1.len() != width))
                || unsafe { *p0.add(width - 1) } == CR_BYTE
                || unsafe { *p1.add(width - 1) } == CR_BYTE
            {
                common_log_lines_into_slice(lines, out_str);
                return;
            }
            unsafe {
                write_line_wide_fused_neon(dst, ts_v, ts_hi_v, v_nl, p0, width);
                write_line_wide_fused_neon(dst.add(stride), ts_v, ts_hi_v, v_nl, p1, width);
                dst = dst.add(stride2);
            }
            j += 2;
        }
        if j < count {
            let s: &[u8] = unsafe { lines.get_unchecked(j) }.as_bytes();
            if s.len() != width || unsafe { *s.as_ptr().add(width - 1) } == CR_BYTE {
                common_log_lines_into_slice(lines, out_str);
                return;
            }
            unsafe {
                write_line_wide_fused_neon(dst, ts_v, ts_hi_v, v_nl, s.as_ptr(), width);
            }
        }
        unsafe {
            out.set_len(total_out);
        }
        return;
    }
    #[cfg(target_arch = "x86_64")]
    if width >= 92 {
        let stride: usize = width + 21;
        let total_out: usize = count * stride;
        let out: &mut Vec<u8> = unsafe { out_str.as_mut_vec() };
        if out.capacity() < total_out {
            out.reserve(total_out);
        }
        let (ts_lo, ts_hi): (u128, u32) = cached_timestamp_parts();
        let ts_bytes: [u8; 16] = ts_lo.to_ne_bytes();
        let ts_v: __m128i = unsafe { _mm_loadu_si128(ts_bytes.as_ptr().cast::<__m128i>()) };
        let base_dst: *mut u8 = out.as_mut_ptr();
        let mut dst: *mut u8 = base_dst;
        let mut j: usize = 0;
        while j < count {
            let s: &[u8] = unsafe { lines.get_unchecked(j) }.as_bytes();
            let p: *const u8 = s.as_ptr();
            if s.len() != width || unsafe { *p.add(width - 1) } == CR_BYTE {
                common_log_lines_into_slice(lines, out_str);
                return;
            }
            unsafe {
                write_line_wide_sse2(dst, ts_v, ts_hi, p, width);
                dst = dst.add(stride);
            }
            j += 1;
        }
        unsafe {
            out.set_len(total_out);
        }
        return;
    }
    let _: usize = width;
    common_log_lines_into_slice(lines, out_str);
}
