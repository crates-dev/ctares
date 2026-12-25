use super::*;

/// Inherent implementation of [`StackBuf`].
impl<T, const N: usize> StackBuf<T, N> {
    /// Creates an empty stack buffer without initializing element memory.
    ///
    /// # Returns
    ///
    /// - `Self` - An empty stack buffer with capacity `N`.
    #[inline(always)]
    pub const fn new() -> Self {
        Self {
            buf: [const { MaybeUninit::uninit() }; N],
            len: 0,
        }
    }

    /// Returns the number of initialized elements currently stored.
    ///
    /// # Returns
    ///
    /// - `usize` - Current length.
    #[inline(always)]
    pub const fn len(&self) -> usize {
        let Self { len, .. } = *self;
        len
    }

    /// Returns `true` when no elements are stored.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether the buffer is empty.
    #[inline(always)]
    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns the fixed compile-time capacity `N`.
    ///
    /// # Returns
    ///
    /// - `usize` - Maximum element count.
    #[inline(always)]
    pub const fn capacity(&self) -> usize {
        N
    }

    /// Returns the remaining unused element capacity (`N - self.len()`).
    ///
    /// # Returns
    ///
    /// - `usize` - Number of additional elements that can be pushed without overflow.
    #[inline(always)]
    pub const fn remaining(&self) -> usize {
        N - self.len()
    }

    /// Removes and returns the last initialized element, or `None` when empty.
    ///
    /// # Returns
    ///
    /// - `Option<T>` - The removed trailing element, or `None` if empty.
    #[inline(always)]
    pub fn pop(&mut self) -> Option<T> {
        let Self { buf, len } = self;
        if *len == 0 {
            return None;
        }
        *len -= 1;
        Some(unsafe { buf[*len].assume_init_read() })
    }

    /// Appends `value` if capacity permits, returning `Err(value)` when full.
    ///
    /// # Arguments
    ///
    /// - `T` - Element to append.
    ///
    /// # Returns
    ///
    /// - `Result<(), T>` - `Ok(())` on success, or `Err(value)` when full.
    #[inline(always)]
    pub fn try_push(&mut self, value: T) -> Result<(), T> {
        let Self { buf, len } = self;
        if *len >= N {
            return Err(value);
        }
        buf[*len].write(value);
        *len += 1;
        Ok(())
    }

    /// Appends all elements of `slice` if sufficient capacity remains.
    ///
    /// # Arguments
    ///
    /// - `&[T]` - Source slice of `Copy` elements.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when copied, or `false` if capacity was insufficient.
    #[inline(always)]
    pub fn try_extend_from_slice(&mut self, slice: &[T]) -> bool
    where
        T: Copy,
    {
        let Self { buf, len } = self;
        let add_len: usize = slice.len();
        if add_len > N - *len {
            return false;
        }
        if add_len > 0 {
            let dst: *mut T = unsafe { buf.as_mut_ptr().cast::<T>().add(*len) };
            unsafe {
                ptr::copy_nonoverlapping(slice.as_ptr(), dst, add_len);
            }
            *len += add_len;
        }
        true
    }

    /// Returns a shared slice of the initialized elements.
    ///
    /// # Returns
    ///
    /// - `&[T]` - Initialized slice.
    #[inline(always)]
    pub fn as_slice(&self) -> &[T] {
        let Self { buf, len } = self;
        unsafe { slice::from_raw_parts(buf.as_ptr().cast::<T>(), *len) }
    }

    /// Returns a mutable slice of the initialized elements.
    ///
    /// # Returns
    ///
    /// - `&mut [T]` - Mutable initialized slice.
    #[inline(always)]
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        let Self { buf, len } = self;
        unsafe { slice::from_raw_parts_mut(buf.as_mut_ptr().cast::<T>(), *len) }
    }

    /// Returns the entire underlying uninitialized backing array as a mutable slice.
    ///
    /// # Returns
    ///
    /// - `&mut [MaybeUninit<T>]` - Full backing storage slice of length `N`.
    #[inline(always)]
    pub fn as_uninit_slice_mut(&mut self) -> &mut [MaybeUninit<T>] {
        let Self { buf, .. } = self;
        buf.as_mut_slice()
    }

    /// Returns the remaining uninitialized tail slice starting at `self.len()`.
    ///
    /// # Returns
    ///
    /// - `&mut [MaybeUninit<T>]` - Uninitialized spare capacity slice.
    #[inline(always)]
    pub fn spare_capacity_mut(&mut self) -> &mut [MaybeUninit<T>] {
        let Self { buf, len } = self;
        &mut buf[*len..]
    }

    /// Sets the active initialized element count directly after manual writes.
    ///
    /// # Arguments
    ///
    /// - `usize` - New initialized length (`<= N`).
    ///
    /// # Safety
    ///
    /// - `new_len <= N` and all elements in `0..new_len` must be initialized.
    #[inline(always)]
    pub unsafe fn set_len(&mut self, new_len: usize) {
        debug_assert!(new_len <= N);
        let Self { len, .. } = self;
        *len = new_len;
    }

    /// Truncates the buffer to `new_len`, dropping any excess initialized elements.
    ///
    /// # Arguments
    ///
    /// - `usize` - Desired maximum length.
    #[inline(always)]
    pub fn truncate(&mut self, new_len: usize) {
        let Self { buf, len } = self;
        if new_len >= *len {
            return;
        }
        let drop_count: usize = *len - new_len;
        *len = new_len;
        let ptr: *mut [T] = ptr::slice_from_raw_parts_mut(
            unsafe { buf.as_mut_ptr().cast::<T>().add(new_len) },
            drop_count,
        );
        unsafe {
            ptr::drop_in_place(ptr);
        }
    }

    /// Drops all initialized elements and resets length to zero.
    #[inline(always)]
    pub fn clear(&mut self) {
        let Self { buf, len } = self;
        let count: usize = *len;
        *len = 0;
        let ptr: *mut [T] = ptr::slice_from_raw_parts_mut(buf.as_mut_ptr().cast::<T>(), count);
        unsafe {
            ptr::drop_in_place(ptr);
        }
    }
}

/// Implements [`Default`] for [`StackBuf`].
impl<T, const N: usize> Default for StackBuf<T, N> {
    /// Creates an empty [`StackBuf`].
    ///
    /// # Returns
    ///
    /// - `Self` - An empty stack buffer.
    #[inline(always)]
    fn default() -> Self {
        Self::new()
    }
}

/// Drops all initialized elements stored in [`StackBuf`].
impl<T, const N: usize> Drop for StackBuf<T, N> {
    /// Drops initialized elements in place.
    #[inline(always)]
    fn drop(&mut self) {
        self.clear();
    }
}
