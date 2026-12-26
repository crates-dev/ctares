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

    /// Strips ANSI CSI escape sequences (`\x1b[...<final>`) from `input` into a reusable `String` buffer.
    ///
    /// Clears `out` and copies plain runs in bulk via SIMD `ESC` scanning with zero per-call heap allocation.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input text possibly containing ANSI CSI escape sequences.
    /// - `&mut String` - Reusable destination buffer cleared before writing.
    #[inline]
    pub fn strip_ansi_into(input: &str, out_str: &mut String) {
        out_str.clear();
        let bytes: &[u8] = input.as_bytes();
        let len: usize = bytes.len();
        if len == 0 {
            return;
        }
        let first_esc: usize = if unsafe { *bytes.get_unchecked(0) } == ESC_BYTE {
            0
        } else {
            find_esc_simd(bytes, 0)
        };
        if first_esc == len {
            out_str.push_str(input);
            return;
        }
        let out: &mut Vec<u8> = unsafe { out_str.as_mut_vec() };
        if out.capacity() < len {
            out.reserve_exact(len);
        }
        let src: *const u8 = bytes.as_ptr();
        let dst: *mut u8 = out.as_mut_ptr();
        let mut written: usize = first_esc;
        if first_esc > 0 {
            unsafe {
                copy_nonoverlapping(src, dst, first_esc);
            }
        }
        let mut i: usize = first_esc;
        while i < len {
            let b: u8 = unsafe { *src.add(i) };
            if b == ESC_BYTE {
                if i + 1 < len && unsafe { *src.add(i + 1) } == CSI_LBRACKET_BYTE {
                    i += 2;
                    while i < len {
                        let c: u8 = unsafe { *src.add(i) };
                        i += 1;
                        if c.wrapping_sub(0x40) <= 0x3E {
                            break;
                        }
                    }
                    continue;
                }
                unsafe {
                    *dst.add(written) = ESC_BYTE;
                }
                written += 1;
                i += 1;
                continue;
            }
            let scalar_end: usize = (i + 16).min(len);
            while i < scalar_end {
                let c: u8 = unsafe { *src.add(i) };
                if c == ESC_BYTE {
                    break;
                }
                unsafe {
                    *dst.add(written) = c;
                }
                written += 1;
                i += 1;
            }
            if i == scalar_end && i < len {
                let next_esc: usize = find_esc_simd(bytes, i);
                let run_len: usize = next_esc - i;
                if run_len > 0 {
                    unsafe {
                        copy_nonoverlapping(src.add(i), dst.add(written), run_len);
                    }
                    written += run_len;
                    i = next_esc;
                }
            }
        }
        unsafe {
            out.set_len(written);
        }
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
        let mut out: String = String::new();
        Self::strip_ansi_into(input, &mut out);
        out
    }
}
