use super::*;

/// Byte-vector trimming methods for [`ListUtils`].
impl ListUtils {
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
        let rem_len: usize = end & 7;
        let (_, aligned): (&[u8], &[u8]) = data.split_at(rem_len);
        let (chunks, _): (&[[u8; 8]], &[u8]) = aligned.as_chunks::<8>();
        for chunk in chunks.iter().rev() {
            if u64::from_ne_bytes(*chunk) != 0 {
                break;
            }
            end -= 8;
        }
        while end > 0 && data[end - 1] == 0 {
            end -= 1;
        }
        data.truncate(end);
        data.clone()
    }
}
