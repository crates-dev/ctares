/// Removes trailing zero bytes from a byte vector using 8-byte word scanning.
///
/// This function truncates the vector at the last non-zero byte,
/// or clears it entirely if all bytes are zero.
///
/// # Arguments
///
/// - `&mut Vec<u8>` - The byte vector to process.
///
/// # Returns
///
/// - `Vec<u8>` - A clone of the modified vector.
#[inline]
pub fn remove_trailing_zeros(data: &mut Vec<u8>) -> Vec<u8> {
    let mut end: usize = data.len();
    while end >= 8 {
        let start: usize = end - 8;
        let word: u64 = u64::from_ne_bytes([
            data[start],
            data[start + 1],
            data[start + 2],
            data[start + 3],
            data[start + 4],
            data[start + 5],
            data[start + 6],
            data[start + 7],
        ]);
        if word != 0 {
            break;
        }
        end = start;
    }
    while end > 0 && data[end - 1] == 0 {
        end -= 1;
    }
    data.truncate(end);
    data.clone()
}
