use super::*;

/// Formats a `u8` in base 10 into a stack buffer and returns the number of written ASCII bytes.
///
/// # Arguments
///
/// - `&mut [u8]` - Destination ASCII byte buffer (at least 3 bytes from `pos`).
/// - `usize` - Starting index in `buf`.
/// - `u8` - Byte value to format.
///
/// # Returns
///
/// - `usize` - Number of ASCII bytes written (1, 2, or 3).
#[inline(always)]
pub(crate) fn write_u8_to_bytes(buf: &mut [u8], pos: usize, value: u8) -> usize {
    let idx: usize = value as usize;
    let len: usize = U8_DEC_LEN[idx] as usize;
    let digits: &[u8; 4] = &U8_DEC_SEMI_BYTES[idx];
    unsafe {
        copy_nonoverlapping(digits.as_ptr(), buf.as_mut_ptr().add(pos), len);
    }
    len
}

/// Writes the ANSI SGR color parameter for `color_type` into a raw stack pointer with at least 20 bytes slack.
///
/// # Arguments
///
/// - `*mut u8` - Destination raw byte pointer.
/// - `usize` - Starting write offset.
/// - `&ColorType` - Color specification to format.
/// - `DisplayType` - Whether foreground or background SGR codes are emitted.
///
/// # Returns
///
/// - `usize` - Number of ASCII bytes written.
#[inline(always)]
unsafe fn write_color_type_ptr(
    dst: *mut u8,
    mut pos: usize,
    color_type: &ColorType,
    display_type: DisplayType,
) -> usize {
    let start: usize = pos;
    match color_type {
        ColorType::Use(color) => {
            let bytes: &[u8] = color.as_str(display_type).as_bytes();
            let len: usize = bytes.len();
            unsafe {
                copy_nonoverlapping(bytes.as_ptr(), dst.add(pos), len);
            }
            pos += len;
        }
        ColorType::Rgb(r, g, b) => {
            let prefix: &[u8] = match display_type {
                DisplayType::Text => RGB_FG_PREFIX.as_bytes(),
                DisplayType::Background => RGB_BG_PREFIX.as_bytes(),
            };
            let rl: usize = U8_DEC_LEN[*r as usize] as usize;
            let gl: usize = U8_DEC_LEN[*g as usize] as usize;
            let bl: usize = U8_DEC_LEN[*b as usize] as usize;
            unsafe {
                copy_nonoverlapping(prefix.as_ptr(), dst.add(pos), 5);
                pos += 5;
                copy_nonoverlapping(U8_DEC_SEMI_BYTES[*r as usize].as_ptr(), dst.add(pos), 4);
                pos += rl + 1;
                copy_nonoverlapping(U8_DEC_SEMI_BYTES[*g as usize].as_ptr(), dst.add(pos), 4);
                pos += gl + 1;
                copy_nonoverlapping(U8_DEC_SEMI_BYTES[*b as usize].as_ptr(), dst.add(pos), 4);
                pos += bl;
            }
        }
        ColorType::Color256(code) => {
            if *code > MAX_HEX_COLOR {
                return 0;
            }
            let red: u8 = ((code >> 16) & 0xFF) as u8;
            let green: u8 = ((code >> 8) & 0xFF) as u8;
            let blue: u8 = (code & 0xFF) as u8;
            let color_index: usize = rgb_to_256_color_index(red, green, blue) as usize;
            let table: &[[u8; 8]; 256] = match display_type {
                DisplayType::Text => &COLOR256_FG_BYTES,
                DisplayType::Background => &COLOR256_BG_BYTES,
            };
            let len: usize = COLOR256_STR_LEN[color_index] as usize;
            unsafe {
                copy_nonoverlapping(table[color_index].as_ptr(), dst.add(pos), 8);
            }
            pos += len;
        }
    }
    pos - start
}

/// Formats the complete ANSI CSI opening prefix into an uninitialized 48-byte stack buffer.
///
/// # Arguments
///
/// - `*mut u8` - Destination stack buffer pointer (at least 48 bytes).
/// - `&ColorType` - Text color specification.
/// - `&ColorType` - Background color specification.
/// - `bool` - Whether bold styling is applied.
///
/// # Returns
///
/// - `usize` - Number of ASCII bytes written to `dst`.
#[inline(always)]
unsafe fn build_styled_prefix_ptr(
    dst: *mut u8,
    color: &ColorType,
    bg_color: &ColorType,
    bold: bool,
) -> usize {
    let adjusted_color: ColorType = if matches!(*color, ColorType::Use(Color::Default)) {
        ColorContrast::ensure_sufficient_contrast(color, bg_color)
    } else {
        *color
    };
    let mut pos: usize = 2;
    unsafe {
        *dst = ESC_BYTE;
        *dst.add(1) = CSI_LBRACKET_BYTE;
        if bold {
            *dst.add(2) = SGR_BOLD_BYTE;
            *dst.add(3) = SEMICOLON_BYTE;
            pos = 4;
        }
        pos += write_color_type_ptr(dst, pos, bg_color, DisplayType::Background);
        *dst.add(pos) = SEMICOLON_BYTE;
        pos += 1;
        pos += write_color_type_ptr(dst, pos, &adjusted_color, DisplayType::Text);
        *dst.add(pos) = SGR_BYTE;
    }
    pos + 1
}

/// Writes bytes directly to locked stdout and flushes in a single lock acquisition.
///
/// # Arguments
///
/// - `&[u8]` - Pre-formatted UTF-8 bytes to emit.
#[inline(always)]
pub(crate) fn write_stdout_bytes(bytes: &[u8]) {
    let out: io::Stdout = stdout();
    let mut lock: StdoutLock<'_> = out.lock();
    let _: io::Result<()> = lock.write_all(bytes);
    let _: io::Result<()> = lock.flush();
}

/// Writes a styled text segment directly into `buf` without intermediate allocations.
///
/// # Arguments
///
/// - `&mut String` - Destination output buffer.
/// - `&str` - Raw text payload.
/// - `&ColorType` - Text color specification.
/// - `&ColorType` - Background color specification.
/// - `bool` - Whether bold styling is applied.
/// - `bool` - Whether to append a trailing newline.
#[inline(always)]
pub(crate) fn write_styled_segment(
    buf: &mut String,
    text: &str,
    color: &ColorType,
    bg_color: &ColorType,
    bold: bool,
    endl: bool,
) {
    let mut prefix: MaybeUninit<[u8; 48]> = MaybeUninit::uninit();
    let prefix_ptr: *mut u8 = prefix.as_mut_ptr().cast::<u8>();
    let prefix_len: usize = unsafe { build_styled_prefix_ptr(prefix_ptr, color, bg_color, bold) };
    let total_add: usize = prefix_len + text.len() + SGR_RESET.len() + usize::from(endl);
    buf.reserve(total_add);
    let prefix_str: &str = unsafe { from_utf8_unchecked(from_raw_parts(prefix_ptr, prefix_len)) };
    buf.push_str(prefix_str);
    buf.push_str(text);
    buf.push_str(SGR_RESET);
    if endl {
        buf.push(LINE_FEED);
    }
}

/// Builds an exact-sized owned `String` for a single styled text segment.
///
/// # Arguments
///
/// - `&str` - Raw text payload.
/// - `&ColorType` - Text color specification.
/// - `&ColorType` - Background color specification.
/// - `bool` - Whether bold styling is applied.
/// - `bool` - Whether to append a trailing newline.
///
/// # Returns
///
/// - `String` - Formatted ANSI string allocated once at exact length.
#[inline(always)]
pub(crate) fn write_styled_segment_owned(
    text: &str,
    color: &ColorType,
    bg_color: &ColorType,
    bold: bool,
    endl: bool,
) -> String {
    let text_bytes: &[u8] = text.as_bytes();
    let text_len: usize = text_bytes.len();
    let reset: &[u8] = SGR_RESET.as_bytes();
    let extra_nl: usize = usize::from(endl);
    let mut prefix: MaybeUninit<[u8; 48]> = MaybeUninit::uninit();
    let prefix_ptr: *mut u8 = prefix.as_mut_ptr().cast::<u8>();
    let prefix_len: usize = unsafe { build_styled_prefix_ptr(prefix_ptr, color, bg_color, bold) };
    let total_len: usize = prefix_len + text_len + reset.len() + extra_nl;
    let mut out: Vec<u8> = Vec::with_capacity(total_len);
    let dst: *mut u8 = out.as_mut_ptr();
    unsafe {
        copy_nonoverlapping(prefix_ptr, dst, prefix_len);
        copy_nonoverlapping(text_bytes.as_ptr(), dst.add(prefix_len), text_len);
        copy_nonoverlapping(reset.as_ptr(), dst.add(prefix_len + text_len), reset.len());
        if endl {
            *dst.add(prefix_len + text_len + reset.len()) = LINE_FEED_BYTE;
        }
        out.set_len(total_len);
        String::from_utf8_unchecked(out)
    }
}

/// Generates color code for foreground colors in 256 colors.
///
/// # Arguments
///
/// - `u32` - RGB color code in hexadecimal format (0x000000 to 0xFFFFFF)
///
/// # Returns
///
/// - `String` - Color code for the foreground color
#[inline(always)]
pub fn color256_fg_color(code: u32) -> String {
    if code > MAX_HEX_COLOR {
        return String::new();
    }
    let red: u8 = ((code >> 16) & 0xFF) as u8;
    let green: u8 = ((code >> 8) & 0xFF) as u8;
    let blue: u8 = (code & 0xFF) as u8;
    let color_index: usize = rgb_to_256_color_index(red, green, blue) as usize;
    let len: usize = COLOR256_STR_LEN[color_index] as usize;
    let mut out: Vec<u8> = Vec::with_capacity(8);
    unsafe {
        write_unaligned(out.as_mut_ptr().cast::<u64>(), COLOR256_FG_U64[color_index]);
        out.set_len(len);
        String::from_utf8_unchecked(out)
    }
}

/// Generates color code for background colors in 256 colors.
///
/// # Arguments
///
/// - `u32` - RGB color code in hexadecimal format (0x000000 to 0xFFFFFF)
///
/// # Returns
///
/// - `String` - Color code for the background color
#[inline(always)]
pub fn color256_bg_color(code: u32) -> String {
    if code > MAX_HEX_COLOR {
        return String::new();
    }
    let red: u8 = ((code >> 16) & 0xFF) as u8;
    let green: u8 = ((code >> 8) & 0xFF) as u8;
    let blue: u8 = (code & 0xFF) as u8;
    let color_index: usize = rgb_to_256_color_index(red, green, blue) as usize;
    let len: usize = COLOR256_STR_LEN[color_index] as usize;
    let mut out: Vec<u8> = Vec::with_capacity(8);
    unsafe {
        write_unaligned(out.as_mut_ptr().cast::<u64>(), COLOR256_BG_U64[color_index]);
        out.set_len(len);
        String::from_utf8_unchecked(out)
    }
}

/// Formats an RGB SGR sequence (`"38;2;R;G;B"` or `"48;2;R;G;B"`) via direct branchless LUT stores.
///
/// # Arguments
///
/// - `&[u8]` - 5-byte prefix (`RGB_FG_PREFIX` or `RGB_BG_PREFIX`).
/// - `u8` - Red channel (`0..=255`).
/// - `u8` - Green channel (`0..=255`).
/// - `u8` - Blue channel (`0..=255`).
///
/// # Returns
///
/// - `String` - Formatted RGB SGR parameter string.
#[inline(always)]
fn format_rgb_sgr(prefix: &[u8], r: u8, g: u8, b: u8) -> String {
    let rl: usize = U8_DEC_LEN[r as usize] as usize;
    let gl: usize = U8_DEC_LEN[g as usize] as usize;
    let bl: usize = U8_DEC_LEN[b as usize] as usize;
    let total_len: usize = 7 + rl + gl + bl;
    let b_arr: &[u8; 4] = &U8_DEC_SEMI_BYTES[b as usize];
    let mut out: Vec<u8> = Vec::with_capacity(16);
    let dst: *mut u8 = out.as_mut_ptr();
    unsafe {
        copy_nonoverlapping(prefix.as_ptr(), dst, 5);
        write_unaligned(dst.add(5).cast::<u32>(), U8_DEC_SEMI_U32[r as usize]);
        write_unaligned(dst.add(6 + rl).cast::<u32>(), U8_DEC_SEMI_U32[g as usize]);
        let b_dst: *mut u8 = dst.add(7 + rl + gl);
        *b_dst = b_arr[0];
        *b_dst.add(bl >> 1) = b_arr[bl >> 1];
        *b_dst.add(bl - 1) = b_arr[bl - 1];
        out.set_len(total_len);
        String::from_utf8_unchecked(out)
    }
}

/// Generates color code for true color foreground colors.
///
/// # Arguments
///
/// - `u8` - Red component (0-255)
/// - `u8` - Green component (0-255)
/// - `u8` - Blue component (0-255)
///
/// # Returns
///
/// - `String` - Color code for the true color foreground
#[inline(always)]
pub fn rgb_fg_color(r: u8, g: u8, b: u8) -> String {
    format_rgb_sgr(RGB_FG_PREFIX.as_bytes(), r, g, b)
}

/// Generates color code for true color background colors.
///
/// # Arguments
///
/// - `u8` - Red component (0-255)
/// - `u8` - Green component (0-255)
/// - `u8` - Blue component (0-255)
///
/// # Returns
///
/// - `String` - Color code for the true color background
#[inline(always)]
pub fn rgb_bg_color(r: u8, g: u8, b: u8) -> String {
    format_rgb_sgr(RGB_BG_PREFIX.as_bytes(), r, g, b)
}

/// Converts RGB values to 256-color palette index with high precision.
///
/// # Arguments
///
/// - `u8` - Red component (0-255)
/// - `u8` - Green component (0-255)
/// - `u8` - Blue component (0-255)
///
/// # Returns
///
/// - `u32` - 256-color palette index (16-231 for RGB colors, 0-15 for standard colors, 232-255 for grayscale)
#[inline(always)]
pub(crate) fn rgb_to_256_color_index(r: u8, g: u8, b: u8) -> u32 {
    if r == g && g == b {
        return u32::from(COLOR256_GRAYSCALE_INDEX[r as usize]);
    }
    let r_index: u32 = u32::from(COLOR256_CUBE_INDEX[r as usize]);
    let g_index: u32 = u32::from(COLOR256_CUBE_INDEX[g as usize]);
    let b_index: u32 = u32::from(COLOR256_CUBE_INDEX[b as usize]);
    16 + 36 * r_index + 6 * g_index + b_index
}

/// Executes `writer` with the thread-local stdout scratch buffer, flushes it to stdout,
/// and shrinks oversized scratch allocations back to a bounded baseline.
///
/// # Arguments
///
/// - `F` - Closure populating the cleared scratch buffer before flushing to stdout.
#[inline(always)]
pub(crate) fn with_output_scratch<F>(writer: F)
where
    F: FnOnce(&mut String),
{
    OUTPUT_SCRATCH.with(|cell: &UnsafeCell<String>| {
        let buf: &mut String = unsafe { &mut *cell.get() };
        buf.clear();
        writer(buf);
        write_stdout_bytes(buf.as_bytes());
        if buf.capacity() > MAX_SCRATCH_CAPACITY {
            buf.clear();
            buf.shrink_to(256);
        }
    });
}

/// Executes the output operation with the given formatting.
///
/// # Arguments
///
/// - `ColorOutput` - The output configuration
pub fn output(output: ColorOutput) {
    with_output_scratch(|buf: &mut String| {
        write_styled_segment(
            buf,
            output.text,
            &output.color,
            &output.bg_color,
            output.bold,
            output.endl,
        );
    });
}

/// Executes a sequence of output operations.
///
/// # Arguments
///
/// - `&Vec<ColorOutput>` - Collection of output configurations to execute
///
/// # Returns
///
/// - `()` - No return value
pub fn output_list(output_list: &Vec<ColorOutput>) {
    with_output_scratch(|buf: &mut String| {
        for item in output_list {
            write_styled_segment(
                buf,
                item.text,
                &item.color,
                &item.bg_color,
                item.bold,
                item.endl,
            );
        }
    });
}
