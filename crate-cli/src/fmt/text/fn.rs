use super::*;

/// Returns `true` when `code` falls inside East Asian Wide, Fullwidth, or wide Emoji Unicode ranges.
///
/// # Arguments
///
/// - `u32` - Unicode code point.
///
/// # Returns
///
/// - `bool` - Whether the character occupies two display columns.
#[cfg_attr(not(debug_assertions), inline(always))]
pub(crate) fn is_wide_codepoint(code: u32) -> bool {
    (0x1100..=0x115F).contains(&code)
        || (0x2329..=0x232A).contains(&code)
        || (0x2E80..=0x303E).contains(&code)
        || (0x3040..=0xA4CF).contains(&code)
        || (0xAC00..=0xD7A3).contains(&code)
        || (0xF900..=0xFAFF).contains(&code)
        || (0xFE10..=0xFE19).contains(&code)
        || (0xFE30..=0xFE6F).contains(&code)
        || (0xFF00..=0xFF60).contains(&code)
        || (0xFFE0..=0xFFE6).contains(&code)
        || (0x1F300..=0x1FAFF).contains(&code)
        || (0x20000..=0x2FFFD).contains(&code)
        || (0x30000..=0x3FFFD).contains(&code)
}

/// Repeats spaces `count` times into `out`.
///
/// # Arguments
///
/// - `&mut String` - Destination string buffer.
/// - `usize` - Number of ASCII space characters to append.
#[cfg_attr(not(debug_assertions), inline(always))]
pub(crate) fn push_spaces(out: &mut String, count: usize) {
    let mut remaining: usize = count;
    while remaining >= TEXT_SPACES_CHUNK.len() {
        out.push_str(TEXT_SPACES_CHUNK);
        remaining -= TEXT_SPACES_CHUNK.len();
    }
    if remaining > 0 {
        out.push_str(&TEXT_SPACES_CHUNK[..remaining]);
    }
}
