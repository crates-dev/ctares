use super::*;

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
            if len == 2 {
                unsafe {
                    *dst.add(pos) = *bytes.get_unchecked(0);
                    *dst.add(pos + 1) = *bytes.get_unchecked(1);
                }
                pos += 2;
            }
        }
        ColorType::Rgb(r, g, b) => {
            let prefix_u32: u32 = match display_type {
                DisplayType::Text => RGB_FG_PREFIX_U32,
                DisplayType::Background => RGB_BG_PREFIX_U32,
            };
            let rl: usize = U8_DEC_LEN[*r as usize] as usize;
            let gl: usize = U8_DEC_LEN[*g as usize] as usize;
            let bl: usize = U8_DEC_LEN[*b as usize] as usize;
            unsafe {
                write_unaligned(dst.add(pos).cast::<u32>(), prefix_u32);
                *dst.add(pos + 4) = SEMICOLON_BYTE;
                pos += 5;
                write_unaligned(dst.add(pos).cast::<u32>(), U8_DEC_SEMI_U32[*r as usize]);
                pos += rl + 1;
                write_unaligned(dst.add(pos).cast::<u32>(), U8_DEC_SEMI_U32[*g as usize]);
                pos += gl + 1;
                write_unaligned(dst.add(pos).cast::<u32>(), U8_DEC_SEMI_U32[*b as usize]);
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
            let word: u64 = match display_type {
                DisplayType::Text => COLOR256_FG_U64[color_index],
                DisplayType::Background => COLOR256_BG_U64[color_index],
            };
            let len: usize = COLOR256_STR_LEN[color_index] as usize;
            unsafe {
                write_unaligned(dst.add(pos).cast::<u64>(), word);
            }
            pos += len;
        }
    }
    pos - start
}

/// Blasts a precomputed ANSI CSI prefix for `(ColorType::Use(fg), ColorType::Use(bg), bold)` into `dst`.
///
/// Uses 1 SIMD store for standard colors (`len <= 16`) and 2 SIMD stores for contrast-adjusted `Default`
/// RGB prefixes (`len <= 24`), bypassing runtime WCAG contrast math and branchy byte formatting.
///
/// # Arguments
///
/// - `Color` - Foreground built-in color.
/// - `Color` - Background built-in color.
/// - `bool` - Whether bold styling is applied.
/// - `*mut u8` - Destination pointer with at least 32 writable bytes of slack.
///
/// # Returns
///
/// - `usize` - Exact byte length of the emitted ANSI CSI opening sequence.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn store_use_prefix_simd(fg: Color, bg: Color, bold: bool, dst: *mut u8) -> usize {
    let idx: usize = ((fg as usize) * 9 + (bg as usize)) * 2 + usize::from(bold);
    let (buf, len_u8): &([u8; 32], u8) = unsafe { USE_PREFIX_LUT.get_unchecked(idx) };
    let len: usize = *len_u8 as usize;
    let src: *const u8 = buf.as_ptr();
    unsafe {
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            vst1q_u8(dst, vld1q_u8(src));
            if len > 16 {
                vst1q_u8(dst.add(16), vld1q_u8(src.add(16)));
            }
        }
        #[cfg(target_arch = "x86_64")]
        {
            _mm_storeu_si128(
                dst.cast::<__m128i>(),
                _mm_loadu_si128(src.cast::<__m128i>()),
            );
            if len > 16 {
                _mm_storeu_si128(
                    dst.add(16).cast::<__m128i>(),
                    _mm_loadu_si128(src.add(16).cast::<__m128i>()),
                );
            }
        }
        #[cfg(not(target_arch = "x86_64"))]
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        {
            copy_nonoverlapping(src, dst, len);
        }
    }
    len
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
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn build_styled_prefix_ptr(
    dst: *mut u8,
    color: &ColorType,
    bg_color: &ColorType,
    bold: bool,
) -> usize {
    if let (ColorType::Use(fg), ColorType::Use(bg)) = (*color, *bg_color) {
        return unsafe { store_use_prefix_simd(fg, bg, bold, dst) };
    }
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

/// Copies `len` bytes from `src` to `dst` inline using SIMD/word loads for `len <= 64`, avoiding `memcpy` PLT overhead.
///
/// # Arguments
///
/// - `*const u8` - Source pointer with `len` readable bytes.
/// - `*mut u8` - Destination pointer with `len` writable bytes.
/// - `usize` - Exact byte count to copy.
#[inline(always)]
unsafe fn copy_text_fast(src: *const u8, dst: *mut u8, len: usize) {
    unsafe {
        if len <= 64 {
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            if len >= 32 {
                let v0: uint8x16_t = vld1q_u8(src);
                let v1: uint8x16_t = vld1q_u8(src.add(16));
                let v2: uint8x16_t = vld1q_u8(src.add(len - 32));
                let v3: uint8x16_t = vld1q_u8(src.add(len - 16));
                vst1q_u8(dst, v0);
                vst1q_u8(dst.add(16), v1);
                vst1q_u8(dst.add(len - 32), v2);
                vst1q_u8(dst.add(len - 16), v3);
                return;
            } else if len >= 16 {
                let v0: uint8x16_t = vld1q_u8(src);
                let v1: uint8x16_t = vld1q_u8(src.add(len - 16));
                vst1q_u8(dst, v0);
                vst1q_u8(dst.add(len - 16), v1);
                return;
            }
            #[cfg(target_arch = "x86_64")]
            if len >= 32 {
                let v0: __m128i = _mm_loadu_si128(src.cast::<__m128i>());
                let v1: __m128i = _mm_loadu_si128(src.add(16).cast::<__m128i>());
                let v2: __m128i = _mm_loadu_si128(src.add(len - 32).cast::<__m128i>());
                let v3: __m128i = _mm_loadu_si128(src.add(len - 16).cast::<__m128i>());
                _mm_storeu_si128(dst.cast::<__m128i>(), v0);
                _mm_storeu_si128(dst.add(16).cast::<__m128i>(), v1);
                _mm_storeu_si128(dst.add(len - 32).cast::<__m128i>(), v2);
                _mm_storeu_si128(dst.add(len - 16).cast::<__m128i>(), v3);
                return;
            } else if len >= 16 {
                let v0: __m128i = _mm_loadu_si128(src.cast::<__m128i>());
                let v1: __m128i = _mm_loadu_si128(src.add(len - 16).cast::<__m128i>());
                _mm_storeu_si128(dst.cast::<__m128i>(), v0);
                _mm_storeu_si128(dst.add(len - 16).cast::<__m128i>(), v1);
                return;
            }
            if len >= 8 {
                write_unaligned(dst.cast::<u64>(), read_unaligned(src.cast::<u64>()));
                write_unaligned(
                    dst.add(len - 8).cast::<u64>(),
                    read_unaligned(src.add(len - 8).cast::<u64>()),
                );
                return;
            }
            if len >= 4 {
                write_unaligned(dst.cast::<u32>(), read_unaligned(src.cast::<u32>()));
                write_unaligned(
                    dst.add(len - 4).cast::<u32>(),
                    read_unaligned(src.add(len - 4).cast::<u32>()),
                );
                return;
            }
            if len > 0 {
                *dst = *src;
                *dst.add(len >> 1) = *src.add(len >> 1);
                *dst.add(len - 1) = *src.add(len - 1);
            }
            return;
        }
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        if len <= 512 {
            let mut off: usize = 0;
            while off + 64 <= len {
                let v0: uint8x16_t = vld1q_u8(src.add(off));
                let v1: uint8x16_t = vld1q_u8(src.add(off + 16));
                let v2: uint8x16_t = vld1q_u8(src.add(off + 32));
                let v3: uint8x16_t = vld1q_u8(src.add(off + 48));
                vst1q_u8(dst.add(off), v0);
                vst1q_u8(dst.add(off + 16), v1);
                vst1q_u8(dst.add(off + 32), v2);
                vst1q_u8(dst.add(off + 48), v3);
                off += 64;
            }
            while off + 16 <= len {
                vst1q_u8(dst.add(off), vld1q_u8(src.add(off)));
                off += 16;
            }
            if off < len {
                vst1q_u8(dst.add(len - 16), vld1q_u8(src.add(len - 16)));
            }
            return;
        }
        #[cfg(target_arch = "x86_64")]
        if len <= 512 {
            let mut off: usize = 0;
            while off + 64 <= len {
                let v0: __m128i = _mm_loadu_si128(src.add(off).cast::<__m128i>());
                let v1: __m128i = _mm_loadu_si128(src.add(off + 16).cast::<__m128i>());
                let v2: __m128i = _mm_loadu_si128(src.add(off + 32).cast::<__m128i>());
                let v3: __m128i = _mm_loadu_si128(src.add(off + 48).cast::<__m128i>());
                _mm_storeu_si128(dst.add(off).cast::<__m128i>(), v0);
                _mm_storeu_si128(dst.add(off + 16).cast::<__m128i>(), v1);
                _mm_storeu_si128(dst.add(off + 32).cast::<__m128i>(), v2);
                _mm_storeu_si128(dst.add(off + 48).cast::<__m128i>(), v3);
                off += 64;
            }
            while off + 16 <= len {
                _mm_storeu_si128(
                    dst.add(off).cast::<__m128i>(),
                    _mm_loadu_si128(src.add(off).cast::<__m128i>()),
                );
                off += 16;
            }
            if off < len {
                _mm_storeu_si128(
                    dst.add(len - 16).cast::<__m128i>(),
                    _mm_loadu_si128(src.add(len - 16).cast::<__m128i>()),
                );
            }
            return;
        }
        copy_nonoverlapping(src, dst, len);
    }
}

/// Copies a cached ANSI CSI prefix (`len <= 44`, padded to 48B) into `dst` (which has `>= 48B` slack) via 1-3 SIMD stores.
///
/// # Arguments
///
/// - `*const u8` - Pointer to cached 48-byte ANSI prefix buffer.
/// - `*mut u8` - Destination pointer with at least 48 writable bytes of slack.
/// - `usize` - Exact byte length of the prefix (`<= 44`).
#[inline(always)]
unsafe fn store_cached_prefix_simd(src: *const u8, dst: *mut u8, len: usize) {
    unsafe {
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            vst1q_u8(dst, vld1q_u8(src));
            if len > 16 {
                vst1q_u8(dst.add(16), vld1q_u8(src.add(16)));
                if len > 32 {
                    vst1q_u8(dst.add(32), vld1q_u8(src.add(32)));
                }
            }
        }
        #[cfg(target_arch = "x86_64")]
        {
            _mm_storeu_si128(
                dst.cast::<__m128i>(),
                _mm_loadu_si128(src.cast::<__m128i>()),
            );
            if len > 16 {
                _mm_storeu_si128(
                    dst.add(16).cast::<__m128i>(),
                    _mm_loadu_si128(src.add(16).cast::<__m128i>()),
                );
                if len > 32 {
                    _mm_storeu_si128(
                        dst.add(32).cast::<__m128i>(),
                        _mm_loadu_si128(src.add(32).cast::<__m128i>()),
                    );
                }
            }
        }
        #[cfg(not(target_arch = "x86_64"))]
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        {
            copy_nonoverlapping(src, dst, len);
        }
    }
}

/// Writes one complete styled segment directly into `dst` without intermediate stack copies.
///
/// # Arguments
///
/// - `*mut u8` - Destination pointer with at least `text.len() + MAX_STYLED_OVERHEAD` writable bytes.
/// - `&str` - Raw text payload.
/// - `&ColorType` - Text color specification.
/// - `&ColorType` - Background color specification.
/// - `bool` - Whether bold styling is applied.
/// - `bool` - Whether to append a trailing newline.
///
/// # Returns
///
/// - `usize` - Exact number of UTF-8 bytes written at `dst`.
#[inline(always)]
unsafe fn write_styled_segment_ptr(
    dst: *mut u8,
    text: &str,
    color: &ColorType,
    bg_color: &ColorType,
    bold: bool,
    endl: bool,
) -> usize {
    let text_bytes: &[u8] = text.as_bytes();
    let text_len: usize = text_bytes.len();
    // SAFETY: Caller guarantees at least `text_len + MAX_STYLED_OVERHEAD` writable bytes at `dst`.
    unsafe {
        let mut pos: usize = build_styled_prefix_ptr(dst, color, bg_color, bold);
        copy_text_fast(text_bytes.as_ptr(), dst.add(pos), text_len);
        pos += text_len;
        write_unaligned(dst.add(pos).cast::<u64>(), SGR_RESET_NL_U64);
        pos + 4 + usize::from(endl)
    }
}

/// Writes a styled text segment directly into `buf`'s spare capacity without intermediate allocations.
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
    let need: usize = text.len() + MAX_STYLED_OVERHEAD;
    unsafe {
        let vec: &mut Vec<u8> = buf.as_mut_vec();
        let old_len: usize = vec.len();
        vec.reserve(need);
        let written: usize = write_styled_segment_ptr(
            vec.as_mut_ptr().add(old_len),
            text,
            color,
            bg_color,
            bold,
            endl,
        );
        vec.set_len(old_len + written);
    }
}

/// Appends an entire slice of [`ColorOutput`] segments into `buf` in a single SIMD-batched pass.
///
/// Caches up to two recently encoded ANSI CSI prefixes on the stack and blasts repeated/alternating
/// style escapes with 1-3 SIMD stores alongside inline short-text SIMD copies.
///
/// # Arguments
///
/// - `&mut String` - Destination output buffer.
/// - `&[ColorOutput<'_>]` - Ordered styled segments to append.
#[inline(always)]
pub(crate) fn write_styled_list(buf: &mut String, items: &[ColorOutput<'_>]) {
    if items.is_empty() {
        return;
    }
    let mut need: usize = MAX_STYLED_OVERHEAD;
    for item in items {
        let ColorOutput { text, .. } = item;
        need += text.len() + MAX_STYLED_OVERHEAD;
    }
    let mut slot0_valid: bool = false;
    let mut slot0_key: (ColorType, ColorType, bool) =
        (ColorType::default(), ColorType::default(), false);
    let mut slot0_buf: [u8; 48] = [0u8; 48];
    let mut slot0_len: usize = 0;
    let mut slot1_valid: bool = false;
    let mut slot1_key: (ColorType, ColorType, bool) =
        (ColorType::default(), ColorType::default(), false);
    let mut slot1_buf: [u8; 48] = [0u8; 48];
    let mut slot1_len: usize = 0;
    let mut next_slot: u8 = 0;
    unsafe {
        let vec: &mut Vec<u8> = buf.as_mut_vec();
        let old_len: usize = vec.len();
        vec.reserve(need);
        let base_ptr: *mut u8 = vec.as_mut_ptr().add(old_len);
        let mut written: usize = 0;
        for item in items {
            let ColorOutput {
                text,
                color,
                bg_color,
                bold,
                endl,
            } = item;
            let cur_dst: *mut u8 = base_ptr.add(written);
            let pref_len: usize =
                if let (ColorType::Use(fg), ColorType::Use(bg)) = (*color, *bg_color) {
                    store_use_prefix_simd(fg, bg, *bold, cur_dst)
                } else {
                    let key: (ColorType, ColorType, bool) = (*color, *bg_color, *bold);
                    if slot0_valid && slot0_key == key {
                        store_cached_prefix_simd(slot0_buf.as_ptr(), cur_dst, slot0_len);
                        slot0_len
                    } else if slot1_valid && slot1_key == key {
                        store_cached_prefix_simd(slot1_buf.as_ptr(), cur_dst, slot1_len);
                        slot1_len
                    } else if next_slot == 0 {
                        let len: usize =
                            build_styled_prefix_ptr(slot0_buf.as_mut_ptr(), color, bg_color, *bold);
                        slot0_key = key;
                        slot0_len = len;
                        slot0_valid = true;
                        next_slot = 1;
                        store_cached_prefix_simd(slot0_buf.as_ptr(), cur_dst, len);
                        len
                    } else {
                        let len: usize =
                            build_styled_prefix_ptr(slot1_buf.as_mut_ptr(), color, bg_color, *bold);
                        slot1_key = key;
                        slot1_len = len;
                        slot1_valid = true;
                        next_slot = 0;
                        store_cached_prefix_simd(slot1_buf.as_ptr(), cur_dst, len);
                        len
                    }
                };
            let text_bytes: &[u8] = text.as_bytes();
            let text_len: usize = text_bytes.len();
            copy_text_fast(text_bytes.as_ptr(), cur_dst.add(pref_len), text_len);
            let pos: usize = pref_len + text_len;
            write_unaligned(cur_dst.add(pos).cast::<u64>(), SGR_RESET_NL_U64);
            written += pos + 4 + usize::from(*endl);
        }
        vec.set_len(old_len + written);
    }
}

/// Builds an owned `String` for a single styled text segment via direct spare-capacity writes.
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
/// - `String` - Formatted ANSI string allocated once.
#[inline(always)]
pub(crate) fn write_styled_segment_owned(
    text: &str,
    color: &ColorType,
    bg_color: &ColorType,
    bold: bool,
    endl: bool,
) -> String {
    let mut out: Vec<u8> = Vec::with_capacity(text.len() + MAX_STYLED_OVERHEAD);
    unsafe {
        let written: usize =
            write_styled_segment_ptr(out.as_mut_ptr(), text, color, bg_color, bold, endl);
        out.set_len(written);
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
pub(crate) fn format_rgb_sgr(prefix: &[u8], r: u8, g: u8, b: u8) -> String {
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
