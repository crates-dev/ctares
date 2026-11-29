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
            let file_name: Cow<'_, str> = os_name.to_string_lossy();
            let mut parts: Split<'_, &str> = file_name.split(POINT);
            let _: Option<&str> = parts.next();
            if let Some(second_part) = parts.next()
                && let Ok(second_element) = second_part.parse::<usize>()
            {
                res_idx = second_element.max(res_idx);
            }
        }
    }
    res_idx.max(DEFAULT_LOG_FILE_START_IDX)
}

/// Constructs appropriate log file path considering size limits.
///
/// # Arguments
///
/// - `&str` - The system directory path.
/// - `&str` - The base path for logs.
/// - `&usize` - The maximum allowed file size in bytes.
///
/// # Returns
///
/// - `String` - The full path to appropriate log file.
pub(crate) fn get_log_path(system_dir: &str, base_path: &str, limit_file_size: &usize) -> String {
    let total_seconds: u64 = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let (year, month, day): (u64, u64, u64) = compute_date(total_seconds / SECONDS_PER_DAY);
    let mut date_buf: [u8; 10] = [0u8; 10];
    let fallback_date: String;
    let date_str: &str = if year <= MAX_FOUR_DIGIT_YEAR {
        write_four_digits(&mut date_buf, 0, year);
        date_buf[4] = DATE_DASH;
        write_two_digits(&mut date_buf, 5, month);
        date_buf[7] = DATE_DASH;
        write_two_digits(&mut date_buf, 8, day);
        unsafe { from_utf8_unchecked(&date_buf) }
    } else {
        fallback_date = date();
        &fallback_date
    };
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
    if file_size <= *limit_file_size {
        return combined_path;
    }
    combined_path.truncate(dir_prefix_len);
    append_log_file_name(&mut combined_path, date_str, idx + 1);
    combined_path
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
    let path: String = get_log_path(dir, base_path, &limit_file_size);
    let open_result: Result<File, Error> = OpenOptions::new().create(true).append(true).open(&path);
    let file_result: Result<File, Error> = match open_result {
        Ok(file) => Ok(file),
        Err(err) if err.kind() == ErrorKind::NotFound => {
            if let Some(parent_dir) = Path::new(&path).parent() {
                let _: Result<(), Error> = create_dir_all(parent_dir);
            }
            OpenOptions::new().create(true).append(true).open(&path)
        }
        Err(err) => Err(err),
    };
    if let Ok(mut file) = file_result {
        let _: Result<(), Error> = Write::write_all(&mut file, out);
    }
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
    let mut lines: Lines<'_> = input.lines();
    let Some(first_line) = lines.next() else {
        return String::new();
    };
    let (year, month, day, hour, minute, second, _, _): (u64, u64, u64, u64, u64, u64, u64, u64) =
        calculate_time();
    let mut ts_buf: [u8; 20] = [0u8; 20];
    let fallback_ts: String;
    let ts_prefix: &str = if year <= MAX_FOUR_DIGIT_YEAR {
        write_four_digits(&mut ts_buf, 0, year);
        ts_buf[4] = DATE_DASH;
        write_two_digits(&mut ts_buf, 5, month);
        ts_buf[7] = DATE_DASH;
        write_two_digits(&mut ts_buf, 8, day);
        ts_buf[10] = SPACE_BYTE;
        write_two_digits(&mut ts_buf, 11, hour);
        ts_buf[13] = TIME_COLON;
        write_two_digits(&mut ts_buf, 14, minute);
        ts_buf[16] = TIME_COLON;
        write_two_digits(&mut ts_buf, 17, second);
        ts_buf[19] = SPACE_BYTE;
        unsafe { from_utf8_unchecked(&ts_buf) }
    } else {
        let mut s: String = time();
        s.push(SPACE_CHAR);
        fallback_ts = s;
        &fallback_ts
    };
    let line_count: usize = input
        .as_bytes()
        .iter()
        .filter(|&&byte: &&u8| byte == BR_BYTE)
        .count()
        + 1;
    let mut log_string: String =
        String::with_capacity(input.len() + line_count * (ts_prefix.len() + 1));
    log_string.push_str(ts_prefix);
    log_string.push_str(first_line);
    log_string.push(BR_CHAR);
    for line in lines {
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
