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

/// Prints a colored, timestamped block to the terminal.
///
/// # Arguments
///
/// - `ColorType` - The foreground color applied to every line of the block.
/// - `ColorType` - The background color applied to every line of the block.
/// - `&str` - The text to print, one output entry per line.
pub fn __println_text(color: ColorType, bg_color: ColorType, text: &str) {
    let mut lines: Lines<'_> = text.lines();
    let Some(first_line) = lines.next() else {
        return;
    };
    let (year, month, day, hour, minute, second, _, _): (u64, u64, u64, u64, u64, u64, u64, u64) =
        calculate_time();
    let mut time_buf: [u8; 21] = [0u8; 21];
    let fallback_tag: String;
    let time_tag: &str = if year <= MAX_FOUR_DIGIT_YEAR {
        time_buf[0] = OPEN_BRACKET_BYTE;
        write_two_digits(&mut time_buf, 1, year / 100);
        write_two_digits(&mut time_buf, 3, year % 100);
        time_buf[5] = DATE_DASH_BYTE;
        write_two_digits(&mut time_buf, 6, month);
        time_buf[8] = DATE_DASH_BYTE;
        write_two_digits(&mut time_buf, 9, day);
        time_buf[11] = SPACE_BYTE;
        write_two_digits(&mut time_buf, 12, hour);
        time_buf[14] = TIME_COLON_BYTE;
        write_two_digits(&mut time_buf, 15, minute);
        time_buf[17] = TIME_COLON_BYTE;
        write_two_digits(&mut time_buf, 18, second);
        time_buf[20] = CLOSE_BRACKET_BYTE;
        unsafe { from_utf8_unchecked(&time_buf) }
    } else {
        let now: String = time();
        let mut s: String = String::with_capacity(now.len() + 2);
        s.push(OPEN_BRACKET);
        s.push_str(&now);
        s.push(CLOSE_BRACKET);
        fallback_tag = s;
        &fallback_tag
    };
    let line_count: usize = text
        .as_bytes()
        .iter()
        .filter(|&&byte: &&u8| byte == LINE_FEED_BYTE)
        .count()
        + 1;
    let default_color: ColorType = ColorType::default();
    let mut output_buf: String = String::with_capacity(text.len() + line_count * 96);
    write_styled_segment(&mut output_buf, time_tag, &color, &bg_color, true, false);
    let time_seg_len: usize = output_buf.len();
    write_styled_segment(
        &mut output_buf,
        first_line,
        &default_color,
        &default_color,
        true,
        true,
    );
    for line in lines {
        unsafe {
            output_buf.as_mut_vec().extend_from_within(0..time_seg_len);
        }
        write_styled_segment(
            &mut output_buf,
            line,
            &default_color,
            &default_color,
            true,
            true,
        );
    }
    print!("{output_buf}");
    let _: io::Result<()> = stdout().flush();
}
