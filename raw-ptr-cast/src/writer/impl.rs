use super::*;

/// Inherent implementation of [`VecSpareWriter`].
impl<'a> VecSpareWriter<'a> {
    /// Reserves at least `additional` spare bytes in `vec` and returns a direct spare-capacity writer.
    ///
    /// # Arguments
    ///
    /// - `&'a mut Vec<u8>` - Destination byte vector.
    /// - `usize` - Exact or upper-bound number of bytes to write.
    ///
    /// # Returns
    ///
    /// - `Self` - Active spare-capacity writer.
    #[inline(always)]
    pub fn with_reserved(vec: &'a mut Vec<u8>, additional: usize) -> Self {
        let base_len: usize = vec.len();
        if vec.capacity() - base_len < additional {
            vec.reserve(additional);
        }
        let cursor: *mut u8 = unsafe { vec.as_mut_ptr().add(base_len) };
        Self {
            vec,
            base_len,
            cursor,
            written: 0,
            limit: additional,
        }
    }

    /// Safely appends a single byte if reserved capacity remains.
    ///
    /// # Arguments
    ///
    /// - `u8` - Byte to append.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when written, or `false` when the reserved limit was reached.
    #[inline(always)]
    pub fn try_write_byte(&mut self, byte: u8) -> bool {
        let Self {
            cursor,
            written,
            limit,
            ..
        } = self;
        if *written >= *limit {
            return false;
        }
        unsafe {
            (*cursor).write(byte);
            *cursor = (*cursor).add(1);
        }
        *written += 1;
        true
    }

    /// Safely copies a byte slice if reserved capacity remains.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Source byte slice to copy.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when written, or `false` when the reserved limit was insufficient.
    #[inline(always)]
    pub fn try_write_bytes(&mut self, bytes: &[u8]) -> bool {
        let len: usize = bytes.len();
        let Self {
            cursor,
            written,
            limit,
            ..
        } = self;
        if len > *limit - *written {
            return false;
        }
        if len > 0 {
            unsafe {
                ptr::copy_nonoverlapping(bytes.as_ptr(), *cursor, len);
                *cursor = (*cursor).add(len);
            }
            *written += len;
        }
        true
    }

    /// Appends a single byte without a runtime capacity check.
    ///
    /// # Arguments
    ///
    /// - `u8` - Byte to append.
    ///
    /// # Safety
    ///
    /// - `self.written() < limit` must hold.
    #[inline(always)]
    pub unsafe fn write_byte_unchecked(&mut self, byte: u8) {
        let Self {
            cursor,
            written,
            limit,
            ..
        } = self;
        debug_assert!(*written < *limit);
        unsafe {
            (*cursor).write(byte);
            *cursor = (*cursor).add(1);
        }
        *written += 1;
    }

    /// Copies a byte slice without a runtime capacity check.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Source byte slice to copy.
    ///
    /// # Safety
    ///
    /// - `self.written() + bytes.len() <= limit` must hold.
    #[inline(always)]
    pub unsafe fn write_bytes_unchecked(&mut self, bytes: &[u8]) {
        let len: usize = bytes.len();
        if len == 0 {
            return;
        }
        let Self {
            cursor,
            written,
            limit,
            ..
        } = self;
        debug_assert!(*written + len <= *limit);
        unsafe {
            ptr::copy_nonoverlapping(bytes.as_ptr(), *cursor, len);
            *cursor = (*cursor).add(len);
        }
        *written += len;
    }

    /// Safely copies a UTF-8 string slice if reserved capacity remains.
    ///
    /// # Arguments
    ///
    /// - `&str` - Source UTF-8 string slice to copy.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when written, or `false` when the reserved limit was insufficient.
    #[inline(always)]
    pub fn try_write_str(&mut self, text: &str) -> bool {
        self.try_write_bytes(text.as_bytes())
    }

    /// Copies a UTF-8 string slice without a runtime capacity check.
    ///
    /// # Arguments
    ///
    /// - `&str` - Source UTF-8 string slice to copy.
    ///
    /// # Safety
    ///
    /// - `self.written() + text.len() <= limit` must hold.
    #[inline(always)]
    pub unsafe fn write_str_unchecked(&mut self, text: &str) {
        unsafe {
            self.write_bytes_unchecked(text.as_bytes());
        }
    }

    /// Returns the number of remaining reserved bytes that may still be written.
    ///
    /// # Returns
    ///
    /// - `usize` - Remaining byte budget (`limit - written`).
    #[inline(always)]
    pub const fn remaining(&self) -> usize {
        let Self { written, limit, .. } = *self;
        limit - written
    }

    /// Returns the number of bytes written so far.
    ///
    /// # Returns
    ///
    /// - `usize` - Written byte count.
    #[inline(always)]
    pub const fn written(&self) -> usize {
        let Self { written, .. } = *self;
        written
    }

    /// Commits all written bytes to the underlying [`Vec<u8>`] and returns the written count.
    ///
    /// # Returns
    ///
    /// - `usize` - Total bytes committed.
    #[inline(always)]
    pub fn finish(self) -> usize {
        let Self { written, .. } = self;
        written
    }
}

/// Commits all written bytes to the underlying [`Vec<u8>`] when the writer finishes or unwinds.
impl Drop for VecSpareWriter<'_> {
    /// Advances `vec.len()` by the exact number of written bytes.
    #[inline(always)]
    fn drop(&mut self) {
        let Self {
            vec,
            base_len,
            written,
            ..
        } = self;
        unsafe {
            vec.set_len(*base_len + *written);
        }
    }
}
