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
    if value >= 100 {
        let hundreds: u8 = value / 100;
        let rem: usize = (value % 100) as usize * 2;
        buf[pos] = ASCII_ZERO + hundreds;
        buf[pos + 1] = DIGIT_PAIRS[rem];
        buf[pos + 2] = DIGIT_PAIRS[rem + 1];
        3
    } else if value >= 10 {
        let idx: usize = (value as usize) * 2;
        buf[pos] = DIGIT_PAIRS[idx];
        buf[pos + 1] = DIGIT_PAIRS[idx + 1];
        2
    } else {
        buf[pos] = ASCII_ZERO + value;
        1
    }
}

/// Writes the ANSI SGR color parameter for `color_type` into a stack byte buffer.
///
/// # Arguments
///
/// - `&mut [u8]` - Destination ASCII byte buffer with at least 17 bytes remaining.
/// - `usize` - Starting write index.
/// - `&ColorType` - Color specification to format.
/// - `DisplayType` - Whether foreground or background SGR codes are emitted.
///
/// # Returns
///
/// - `usize` - Number of ASCII bytes written.
#[inline(always)]
fn write_color_type_to_bytes(
    buf: &mut [u8],
    mut pos: usize,
    color_type: &ColorType,
    display_type: DisplayType,
) -> usize {
    let start: usize = pos;
    match color_type {
        ColorType::Use(color) => {
            let bytes: &[u8] = color.as_str(display_type).as_bytes();
            let len: usize = bytes.len();
            buf[pos..pos + len].copy_from_slice(bytes);
            pos += len;
        }
        ColorType::Rgb(r, g, b) => {
            let prefix: &[u8] = match display_type {
                DisplayType::Text => RGB_FG_PREFIX.as_bytes(),
                DisplayType::Background => RGB_BG_PREFIX.as_bytes(),
            };
            let len: usize = prefix.len();
            buf[pos..pos + len].copy_from_slice(prefix);
            pos += len;
            pos += write_u8_to_bytes(buf, pos, *r);
            buf[pos] = SEMICOLON_BYTE;
            pos += 1;
            pos += write_u8_to_bytes(buf, pos, *g);
            buf[pos] = SEMICOLON_BYTE;
            pos += 1;
            pos += write_u8_to_bytes(buf, pos, *b);
        }
        ColorType::Color256(code) => {
            if *code > MAX_HEX_COLOR {
                return 0;
            }
            let prefix: &[u8] = match display_type {
                DisplayType::Text => COLOR256_FG_PREFIX.as_bytes(),
                DisplayType::Background => COLOR256_BG_PREFIX.as_bytes(),
            };
            let red: u8 = ((code >> 16) & 0xFF) as u8;
            let green: u8 = ((code >> 8) & 0xFF) as u8;
            let blue: u8 = (code & 0xFF) as u8;
            let color_index: u8 = rgb_to_256_color_index(red, green, blue) as u8;
            let len: usize = prefix.len();
            buf[pos..pos + len].copy_from_slice(prefix);
            pos += len;
            pos += write_u8_to_bytes(buf, pos, color_index);
        }
    }
    pos - start
}

/// Formats the complete ANSI CSI opening prefix into a stack buffer.
///
/// # Arguments
///
/// - `&mut [u8; 48]` - Destination stack byte buffer.
/// - `&ColorType` - Text color specification.
/// - `&ColorType` - Background color specification.
/// - `bool` - Whether bold styling is applied.
///
/// # Returns
///
/// - `usize` - Number of ASCII bytes written to `prefix`.
#[inline(always)]
fn build_styled_prefix(
    prefix: &mut [u8; 48],
    color: &ColorType,
    bg_color: &ColorType,
    bold: bool,
) -> usize {
    let adjusted_color: ColorType = if matches!(*color, ColorType::Use(Color::Default)) {
        ColorContrast::ensure_sufficient_contrast(color, bg_color)
    } else {
        *color
    };
    let csi: &[u8] = CSI.as_bytes();
    let mut pos: usize = csi.len();
    prefix[..pos].copy_from_slice(csi);
    if bold {
        let bold_bytes: &[u8] = SGR_BOLD.as_bytes();
        prefix[pos..pos + bold_bytes.len()].copy_from_slice(bold_bytes);
        pos += bold_bytes.len();
        prefix[pos] = SEMICOLON_BYTE;
        pos += 1;
    }
    pos += write_color_type_to_bytes(prefix, pos, bg_color, DisplayType::Background);
    prefix[pos] = SEMICOLON_BYTE;
    pos += 1;
    pos += write_color_type_to_bytes(prefix, pos, &adjusted_color, DisplayType::Text);
    prefix[pos] = SGR_BYTE;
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
    let mut prefix: [u8; 48] = [0u8; 48];
    let prefix_len: usize = build_styled_prefix(&mut prefix, color, bg_color, bold);
    let total_add: usize = prefix_len + text.len() + SGR_RESET.len() + usize::from(endl);
    buf.reserve(total_add);
    let prefix_str: &str = unsafe { from_utf8_unchecked(&prefix[..prefix_len]) };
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
    let mut prefix: [u8; 48] = [0u8; 48];
    let prefix_len: usize = build_styled_prefix(&mut prefix, color, bg_color, bold);
    let reset: &[u8] = SGR_RESET.as_bytes();
    let total_len: usize = prefix_len + text.len() + reset.len() + usize::from(endl);
    let mut out: Vec<u8> = Vec::with_capacity(total_len);
    out.extend_from_slice(&prefix[..prefix_len]);
    out.extend_from_slice(text.as_bytes());
    out.extend_from_slice(reset);
    if endl {
        out.push(LINE_FEED_BYTE);
    }
    unsafe { String::from_utf8_unchecked(out) }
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
    let color_index: u8 = rgb_to_256_color_index(red, green, blue) as u8;
    let mut buf: [u8; 8] = [0u8; 8];
    let prefix: &[u8] = COLOR256_FG_PREFIX.as_bytes();
    let mut pos: usize = prefix.len();
    buf[..pos].copy_from_slice(prefix);
    pos += write_u8_to_bytes(&mut buf, pos, color_index);
    unsafe { String::from_utf8_unchecked(buf[..pos].to_vec()) }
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
    let color_index: u8 = rgb_to_256_color_index(red, green, blue) as u8;
    let mut buf: [u8; 8] = [0u8; 8];
    let prefix: &[u8] = COLOR256_BG_PREFIX.as_bytes();
    let mut pos: usize = prefix.len();
    buf[..pos].copy_from_slice(prefix);
    pos += write_u8_to_bytes(&mut buf, pos, color_index);
    unsafe { String::from_utf8_unchecked(buf[..pos].to_vec()) }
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
    let mut buf: [u8; 16] = [0u8; 16];
    let prefix: &[u8] = RGB_FG_PREFIX.as_bytes();
    let mut pos: usize = prefix.len();
    buf[..pos].copy_from_slice(prefix);
    pos += write_u8_to_bytes(&mut buf, pos, r);
    buf[pos] = SEMICOLON_BYTE;
    pos += 1;
    pos += write_u8_to_bytes(&mut buf, pos, g);
    buf[pos] = SEMICOLON_BYTE;
    pos += 1;
    pos += write_u8_to_bytes(&mut buf, pos, b);
    unsafe { String::from_utf8_unchecked(buf[..pos].to_vec()) }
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
    let mut buf: [u8; 16] = [0u8; 16];
    let prefix: &[u8] = RGB_BG_PREFIX.as_bytes();
    let mut pos: usize = prefix.len();
    buf[..pos].copy_from_slice(prefix);
    pos += write_u8_to_bytes(&mut buf, pos, r);
    buf[pos] = SEMICOLON_BYTE;
    pos += 1;
    pos += write_u8_to_bytes(&mut buf, pos, g);
    buf[pos] = SEMICOLON_BYTE;
    pos += 1;
    pos += write_u8_to_bytes(&mut buf, pos, b);
    unsafe { String::from_utf8_unchecked(buf[..pos].to_vec()) }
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
        if r < 8 {
            return 16;
        }
        if r > 248 {
            return 231;
        }
        return 232 + ((r as u32 - 8) * 24 / 248);
    }
    let r_index: u32 = COLOR256_CUBE_INDEX[r as usize] as u32;
    let g_index: u32 = COLOR256_CUBE_INDEX[g as usize] as u32;
    let b_index: u32 = COLOR256_CUBE_INDEX[b as usize] as u32;
    16 + 36 * r_index + 6 * g_index + b_index
}

/// Executes the output operation with the given formatting.
///
/// # Arguments
///
/// - `ColorOutput` - The output configuration
pub fn output(output: ColorOutput) {
    OUTPUT_SCRATCH.with(|cell: &RefCell<String>| {
        let mut buf: RefMut<'_, String> = cell.borrow_mut();
        buf.clear();
        write_styled_segment(
            &mut buf,
            output.text,
            &output.color,
            &output.bg_color,
            output.bold,
            output.endl,
        );
        write_stdout_bytes(buf.as_bytes());
        if buf.capacity() > MAX_SCRATCH_CAPACITY {
            buf.clear();
            buf.shrink_to(256);
        }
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
    OUTPUT_SCRATCH.with(|cell: &RefCell<String>| {
        let mut buf: RefMut<'_, String> = cell.borrow_mut();
        buf.clear();
        for item in output_list {
            write_styled_segment(
                &mut buf,
                item.text,
                &item.color,
                &item.bg_color,
                item.bold,
                item.endl,
            );
        }
        write_stdout_bytes(buf.as_bytes());
        if buf.capacity() > MAX_SCRATCH_CAPACITY {
            buf.clear();
            buf.shrink_to(256);
        }
    });
}
