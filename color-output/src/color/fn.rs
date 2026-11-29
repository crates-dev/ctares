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

/// Appends a base-10 `u8` directly into a `String` without `core::fmt` overhead.
///
/// # Arguments
///
/// - `&mut String` - Destination string buffer.
/// - `u8` - Byte value to append.
#[inline(always)]
pub(crate) fn push_u8_ascii(buf: &mut String, value: u8) {
    let mut tmp: [u8; 3] = [0u8; 3];
    let len: usize = write_u8_to_bytes(&mut tmp, 0, value);
    let s: &str = unsafe { from_utf8_unchecked(&tmp[..len]) };
    buf.push_str(s);
}

/// Appends the ANSI SGR color parameter for `color_type` directly into `buf`.
///
/// # Arguments
///
/// - `&mut String` - Destination string buffer.
/// - `&ColorType` - Color specification to format.
/// - `DisplayType` - Whether foreground or background SGR codes are emitted.
#[inline(always)]
pub(crate) fn write_color_type_code(
    buf: &mut String,
    color_type: &ColorType,
    display_type: DisplayType,
) {
    match color_type {
        ColorType::Use(color) => {
            buf.push_str(color.as_str(display_type));
        }
        ColorType::Rgb(r, g, b) => {
            let prefix: &str = match display_type {
                DisplayType::Text => RGB_FG_PREFIX,
                DisplayType::Background => RGB_BG_PREFIX,
            };
            buf.push_str(prefix);
            push_u8_ascii(buf, *r);
            buf.push(SEMICOLON);
            push_u8_ascii(buf, *g);
            buf.push(SEMICOLON);
            push_u8_ascii(buf, *b);
        }
        ColorType::Color256(code) => {
            if *code > MAX_HEX_COLOR {
                return;
            }
            let prefix: &str = match display_type {
                DisplayType::Text => COLOR256_FG_PREFIX,
                DisplayType::Background => COLOR256_BG_PREFIX,
            };
            let red: u8 = ((code >> 16) & 0xFF) as u8;
            let green: u8 = ((code >> 8) & 0xFF) as u8;
            let blue: u8 = (code & 0xFF) as u8;
            let color_index: u8 = rgb_to_256_color_index(red, green, blue) as u8;
            buf.push_str(prefix);
            push_u8_ascii(buf, color_index);
        }
    }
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
    let adjusted_color: ColorType = if matches!(*color, ColorType::Use(Color::Default)) {
        ColorContrast::ensure_sufficient_contrast(color, bg_color)
    } else {
        *color
    };
    buf.push_str(CSI);
    if bold {
        buf.push_str(SGR_BOLD);
        buf.push(SEMICOLON);
    }
    write_color_type_code(buf, bg_color, DisplayType::Background);
    buf.push(SEMICOLON);
    write_color_type_code(buf, &adjusted_color, DisplayType::Text);
    buf.push(SGR);
    buf.push_str(text);
    buf.push_str(SGR_RESET);
    if endl {
        buf.push(LINE_FEED);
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
    let color_index: u8 = rgb_to_256_color_index(red, green, blue) as u8;
    let mut out: String = String::with_capacity(8);
    out.push_str(COLOR256_FG_PREFIX);
    push_u8_ascii(&mut out, color_index);
    out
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
    let mut out: String = String::with_capacity(8);
    out.push_str(COLOR256_BG_PREFIX);
    push_u8_ascii(&mut out, color_index);
    out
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
    let mut out: String = String::with_capacity(16);
    out.push_str(RGB_FG_PREFIX);
    push_u8_ascii(&mut out, r);
    out.push(SEMICOLON);
    push_u8_ascii(&mut out, g);
    out.push(SEMICOLON);
    push_u8_ascii(&mut out, b);
    out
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
    let mut out: String = String::with_capacity(16);
    out.push_str(RGB_BG_PREFIX);
    push_u8_ascii(&mut out, r);
    out.push(SEMICOLON);
    push_u8_ascii(&mut out, g);
    out.push(SEMICOLON);
    push_u8_ascii(&mut out, b);
    out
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
    let mut buf: String = String::with_capacity(output.text.len() + 48);
    write_styled_segment(
        &mut buf,
        output.text,
        &output.color,
        &output.bg_color,
        output.bold,
        output.endl,
    );
    print!("{buf}");
    let _: io::Result<()> = stdout().flush();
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
    let mut capacity: usize = 0;
    for item in output_list {
        capacity += item.text.len() + 48;
    }
    let mut buf: String = String::with_capacity(capacity);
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
    print!("{buf}");
    let _: io::Result<()> = stdout().flush();
}
