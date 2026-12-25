use super::*;

/// Inherent implementation of [`StackFmtBuf`].
impl StackFmtBuf {
    /// Creates an empty stack formatting buffer.
    ///
    /// # Returns
    ///
    /// - `Self` - An empty [`StackFmtBuf`].
    #[inline(always)]
    pub(crate) fn new() -> Self {
        Self {
            buf: [0u8; 128],
            len: 0,
            overflow: false,
        }
    }

    /// Returns the buffered UTF-8 string slice when no overflow occurred.
    ///
    /// # Returns
    ///
    /// - `Option<&str>` - The formatted slice on the stack, or `None` if capacity was exceeded.
    #[inline(always)]
    pub(crate) fn as_str(&self) -> Option<&str> {
        let Self { buf, len, overflow } = self;
        if *overflow {
            return None;
        }
        Some(unsafe { from_utf8_unchecked(&buf[..*len]) })
    }
}

/// Implements [`Write`] for [`StackFmtBuf`].
impl Write for StackFmtBuf {
    /// Appends a UTF-8 string slice into the fixed stack buffer, marking overflow if it does not fit.
    ///
    /// # Arguments
    ///
    /// - `&str` - The UTF-8 text fragment to append.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Always returns `Ok(())`; callers inspect [`StackFmtBuf::as_str`] for overflow.
    #[inline(always)]
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let Self { buf, len, overflow } = self;
        if *overflow {
            return Ok(());
        }
        let bytes: &[u8] = s.as_bytes();
        let next_len: usize = *len + bytes.len();
        if next_len > buf.len() {
            *overflow = true;
            return Ok(());
        }
        buf[*len..next_len].copy_from_slice(bytes);
        *len = next_len;
        Ok(())
    }
}
