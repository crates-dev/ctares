use super::*;

/// Timestamped colored terminal printing methods for [`ColorPrinter`].
impl ColorPrinter {
    /// Prints a colored, timestamped block to the terminal.
    ///
    /// # Arguments
    ///
    /// - `ColorType` - The foreground color applied to every line of the block.
    /// - `ColorType` - The background color applied to every line of the block.
    /// - `&str` - The text to print, one output entry per line.
    pub fn println_text(color: ColorType, bg_color: ColorType, text: &str) {
        let mut lines: Lines<'_> = text.lines();
        let Some(first_line) = lines.next() else {
            return;
        };
        let (year, month, day, hour, minute, second, _, _): (
            u64,
            u64,
            u64,
            u64,
            u64,
            u64,
            u64,
            u64,
        ) = SystemClock::calculate_time();
        let clamped_year: u64 = year.min(MAX_FOUR_DIGIT_YEAR);
        let mut time_buf: [u8; 21] = [0u8; 21];
        time_buf[0] = OPEN_BRACKET_BYTE;
        write_two_digits(&mut time_buf, 1, clamped_year / 100);
        write_two_digits(&mut time_buf, 3, clamped_year % 100);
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
        let time_tag: &str = unsafe { from_utf8_unchecked(&time_buf) };
        with_output_scratch(|output_buf: &mut String| {
            write_styled_segment(output_buf, time_tag, &color, &bg_color, true, false);
            let time_seg_len: usize = output_buf.len();
            output_buf.push_str(DEFAULT_BOLD_PREFIX);
            output_buf.push_str(first_line);
            output_buf.push_str(SGR_RESET);
            output_buf.push(LINE_FEED);
            for line in lines {
                unsafe {
                    output_buf.as_mut_vec().extend_from_within(0..time_seg_len);
                }
                output_buf.push_str(DEFAULT_BOLD_PREFIX);
                output_buf.push_str(line);
                output_buf.push_str(SGR_RESET);
                output_buf.push(LINE_FEED);
            }
        });
    }

    /// Strips ANSI CSI escape sequences (`\x1b[...<final>`) from `input`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input text possibly containing ANSI CSI escape sequences.
    ///
    /// # Returns
    ///
    /// - `String` - Plain text with all CSI sequences removed.
    #[inline]
    pub fn strip_ansi(input: &str) -> String {
        let bytes: &[u8] = input.as_bytes();
        let len: usize = bytes.len();
        let mut out: Vec<u8> = Vec::with_capacity(len);
        let mut i: usize = 0;
        while i < len {
            if bytes[i] == ESC_BYTE && i + 1 < len && bytes[i + 1] == CSI_LBRACKET_BYTE {
                i += 2;
                while i < len {
                    let b: u8 = bytes[i];
                    i += 1;
                    if (0x40..=0x7E).contains(&b) {
                        break;
                    }
                }
                continue;
            }
            out.push(bytes[i]);
            i += 1;
        }
        unsafe { String::from_utf8_unchecked(out) }
    }
}
