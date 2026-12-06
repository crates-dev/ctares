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
        let (year, month, day): (u64, u64, u64) = compute_date(day_num);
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

/// Opens (creating parent directories lazily on `NotFound`) and appends log bytes to disk.
///
/// # Arguments
///
/// - `&str` - Subdirectory for the log level.
/// - `&str` - Base log directory path.
/// - `usize` - Maximum file size limit in bytes.
/// - `&[u8]` - Pre-formatted log bytes to append.
pub(crate) fn write_log_bytes(dir: &str, base_path: &str, limit_file_size: usize, out: &[u8]) {
    let total_seconds: u64 = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let day_num: u64 = total_seconds / SECONDS_PER_DAY;
    let mut date_buf: [u8; 10] = [0u8; 10];
    fill_cached_date(day_num, &mut date_buf);
    let date_str: &str = unsafe { from_utf8_unchecked(&date_buf) };
    let cache_mutex: &Mutex<Vec<CachedLogFile>> =
        LOG_FILE_CACHE.get_or_init(|| Mutex::new(Vec::with_capacity(8)));
    let mut cache: MutexGuard<'_, Vec<CachedLogFile>> =
        cache_mutex.lock().unwrap_or_else(PoisonError::into_inner);
    let existing_pos: Option<usize> = cache.iter().position(|entry: &CachedLogFile| {
        (entry.day, entry.base_path.as_str(), entry.dir.as_str()) == (day_num, base_path, dir)
    });
    if let Some(pos) = existing_pos {
        let entry: &mut CachedLogFile = &mut cache[pos];
        if entry.file_size <= limit_file_size {
            let _: Result<(), Error> = Write::write_all(&mut entry.file, out);
            entry.file_size = entry.file_size.saturating_add(out.len());
            return;
        }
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
            let _: CachedLogFile = cache.swap_remove(pos);
        }
        return;
    }
    let (path, dir_len, idx, file_size): (String, usize, usize, usize) =
        resolve_log_path_and_meta(dir, base_path, date_str, limit_file_size);
    if let Ok(mut file) = open_append_file(&path, &path[..dir_len]) {
        let _: Result<(), Error> = Write::write_all(&mut file, out);
        if cache.len() >= MAX_CACHED_LOG_FILES {
            let _: CachedLogFile = cache.remove(0);
        }
        cache.push(CachedLogFile {
            base_path: base_path.to_owned(),
            dir: dir.to_owned(),
            day: day_num,
            idx,
            file_size: file_size.saturating_add(out.len()),
            file,
        });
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
    let local_seconds: u64 = timestamp();
    LOG_TIME_CACHE.with(|cell: &UnsafeCell<LogTimeCache>| {
        let cache: &mut LogTimeCache = unsafe { &mut *cell.get() };
        if cache.sec != local_seconds {
            let (year, month, day, hour, minute, second, _, _): (
                u64,
                u64,
                u64,
                u64,
                u64,
                u64,
                u64,
                u64,
            ) = calculate_time();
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
        let msg_len: usize = trimmed.len();
        let total_len: usize = 20 + msg_len + 1;
        let mut out: Vec<u8> = Vec::with_capacity(total_len);
        let dst: *mut u8 = out.as_mut_ptr();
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
    let local_seconds: u64 = timestamp();
    LOG_TIME_CACHE.with(|cell: &UnsafeCell<LogTimeCache>| {
        let cache: &mut LogTimeCache = unsafe { &mut *cell.get() };
        if cache.sec == local_seconds {
            *ts_buf = cache.ts_buf;
            return;
        }
        let (year, month, day, hour, minute, second, _, _): (
            u64,
            u64,
            u64,
            u64,
            u64,
            u64,
            u64,
            u64,
        ) = calculate_time();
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
        *ts_buf = cache.ts_buf;
    });
}

/// Formats log data with timestamp for each line.
///
/// # Arguments
///
/// - `T` - The data to be logged, which will be converted to string slice.
///
/// # Returns
///
/// - `String` - The formatted log string with timestamps.
#[inline(always)]
pub fn common_log<T>(data: T) -> String
where
    T: AsRef<str>,
{
    let input: &str = data.as_ref();
    let input_bytes: &[u8] = input.as_bytes();
    if input_bytes.is_empty() {
        return String::new();
    }
    if !input_bytes.contains(&BR_BYTE) {
        let trimmed: &[u8] = match input_bytes.strip_suffix(b"\r") {
            Some(rest) => rest,
            None => input_bytes,
        };
        return format_single_line_fast(trimmed);
    }
    let mut ts_buf: [u8; 20] = [0u8; 20];
    fill_cached_timestamp(&mut ts_buf);
    let ts_prefix: &str = unsafe { from_utf8_unchecked(&ts_buf) };
    let line_count: usize = input_bytes
        .iter()
        .filter(|&&byte: &&u8| byte == BR_BYTE)
        .count()
        + 1;
    let mut log_string: String =
        String::with_capacity(input.len() + line_count * (ts_prefix.len() + 1));
    for line in input.lines() {
        log_string.push_str(ts_prefix);
        log_string.push_str(line);
        log_string.push(BR_CHAR);
    }
    log_string
}

/// Handles log data formatting by delegating to common_log.
///
/// # Arguments
///
/// - `T` - The data to be logged, which will be converted to string slice.
///
/// # Returns
///
/// - `String` - The formatted log string.
#[inline(always)]
pub fn log_handler<T>(log_data: T) -> String
where
    T: AsRef<str>,
{
    common_log(log_data)
}
