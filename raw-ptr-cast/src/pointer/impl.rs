use super::*;

/// Inherent implementation of [`RawPtr`].
impl<T> RawPtr<T> {
    /// Creates a null [`RawPtr`].
    ///
    /// # Returns
    ///
    /// - `Self` - A null raw pointer wrapper.
    #[inline(always)]
    pub const fn null() -> Self {
        Self(ptr::null_mut())
    }

    /// Wraps an existing raw mutable pointer.
    ///
    /// # Arguments
    ///
    /// - `*mut T` - The raw mutable pointer to wrap.
    ///
    /// # Returns
    ///
    /// - `Self` - The wrapped pointer.
    #[inline(always)]
    pub const fn from_ptr(ptr: *mut T) -> Self {
        Self(ptr)
    }

    /// Captures a mutable pointer from a shared reference.
    ///
    /// # Arguments
    ///
    /// - `&T` - The shared reference to point to.
    ///
    /// # Returns
    ///
    /// - `Self` - A wrapped pointer referencing `value`.
    #[inline(always)]
    pub const fn from_ref(value: &T) -> Self {
        Self((value as *const T).cast_mut())
    }

    /// Captures a mutable pointer from a mutable reference.
    ///
    /// # Arguments
    ///
    /// - `&mut T` - The mutable reference to point to.
    ///
    /// # Returns
    ///
    /// - `Self` - A wrapped pointer referencing `value`.
    #[inline(always)]
    pub const fn from_mut(value: &mut T) -> Self {
        Self(value as *mut T)
    }

    /// Reconstructs a [`RawPtr`] from a `usize` memory address.
    ///
    /// # Arguments
    ///
    /// - `usize` - The raw memory address.
    ///
    /// # Returns
    ///
    /// - `Self` - The wrapped pointer.
    #[inline(always)]
    pub const fn from_addr(address: usize) -> Self {
        Self(address as *mut T)
    }

    /// Returns the raw `usize` address of this pointer.
    ///
    /// # Returns
    ///
    /// - `usize` - The numeric memory address.
    #[inline(always)]
    pub fn addr(self) -> usize {
        let Self(ptr) = self;
        ptr as usize
    }

    /// Returns `true` if the inner pointer is null.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether the pointer is null.
    #[inline(always)]
    pub fn is_null(self) -> bool {
        let Self(ptr) = self;
        ptr.is_null()
    }

    /// Returns `true` if the inner pointer is non-null and aligned for `T`.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether the pointer is non-null and properly aligned.
    #[inline(always)]
    pub fn is_aligned(self) -> bool {
        RawAddr::new(self.addr()).is_aligned_for::<T>()
    }

    /// Returns the underlying `*const T`.
    ///
    /// # Returns
    ///
    /// - `*const T` - The raw const pointer.
    #[inline(always)]
    pub const fn as_ptr(self) -> *const T {
        let Self(ptr) = self;
        ptr.cast_const()
    }

    /// Returns the underlying `*mut T`.
    ///
    /// # Returns
    ///
    /// - `*mut T` - The raw mutable pointer.
    #[inline(always)]
    pub const fn as_mut_ptr(self) -> *mut T {
        let Self(ptr) = self;
        ptr
    }

    /// Casts this pointer to another target type `U`.
    ///
    /// # Returns
    ///
    /// - `RawPtr<U>` - The retyped pointer wrapper.
    #[inline(always)]
    pub const fn cast<U>(self) -> RawPtr<U> {
        let Self(ptr) = self;
        RawPtr::from_ptr(ptr.cast::<U>())
    }

    /// Dereferences the pointer as a shared reference.
    ///
    /// # Returns
    ///
    /// - `&'a T` - Shared reference to the pointed-to value.
    ///
    /// # Safety
    ///
    /// - The pointer must be non-null, aligned, and point to a valid `T` for `'a`.
    #[inline(always)]
    pub unsafe fn as_ref<'a>(self) -> &'a T {
        debug_assert!(self.is_aligned());
        let Self(ptr) = self;
        unsafe { &*ptr }
    }

    /// Dereferences the pointer as a mutable reference.
    ///
    /// # Returns
    ///
    /// - `&'a mut T` - Mutable reference to the pointed-to value.
    ///
    /// # Safety
    ///
    /// - The pointer must be non-null, aligned, and exclusively valid for `'a`.
    #[inline(always)]
    pub unsafe fn as_mut<'a>(self) -> &'a mut T {
        debug_assert!(self.is_aligned());
        let Self(ptr) = self;
        unsafe { &mut *ptr }
    }

    /// Dereferences as a shared reference after validating non-null and alignment.
    ///
    /// # Returns
    ///
    /// - `Option<&'a T>` - `Some(&T)` when non-null and aligned, otherwise `None`.
    ///
    /// # Safety
    ///
    /// - When non-null and aligned, the pointer must refer to a valid `T` for `'a`.
    #[inline(always)]
    pub unsafe fn try_as_ref<'a>(self) -> Option<&'a T> {
        if !self.is_aligned() {
            return None;
        }
        Some(unsafe { self.as_ref() })
    }

    /// Dereferences as a mutable reference after validating non-null and alignment.
    ///
    /// # Returns
    ///
    /// - `Option<&'a mut T>` - `Some(&mut T)` when non-null and aligned, otherwise `None`.
    ///
    /// # Safety
    ///
    /// - When non-null and aligned, the pointer must refer to an exclusively valid `T` for `'a`.
    #[inline(always)]
    pub unsafe fn try_as_mut<'a>(self) -> Option<&'a mut T> {
        if !self.is_aligned() {
            return None;
        }
        Some(unsafe { self.as_mut() })
    }

    /// Writes `value` into uninitialized or overwritten memory without dropping the old value.
    ///
    /// # Arguments
    ///
    /// - `T` - The value to write.
    ///
    /// # Safety
    ///
    /// - The pointer must be valid for writes and properly aligned for `T`.
    #[inline(always)]
    pub unsafe fn write(self, value: T) {
        let Self(ptr) = self;
        unsafe {
            ptr::write(ptr, value);
        }
    }

    /// Reads a `Copy` value without requiring alignment.
    ///
    /// # Returns
    ///
    /// - `T` - The read value.
    ///
    /// # Safety
    ///
    /// - The pointer must be valid for reads of `size_of::<T>()` bytes.
    #[inline(always)]
    pub unsafe fn read_unaligned(self) -> T
    where
        T: Copy,
    {
        let Self(ptr) = self;
        unsafe { ptr::read_unaligned(ptr) }
    }

    /// Writes a value without requiring alignment.
    ///
    /// # Arguments
    ///
    /// - `T` - The value to write.
    ///
    /// # Safety
    ///
    /// - The pointer must be valid for writes of `size_of::<T>()` bytes.
    #[inline(always)]
    pub unsafe fn write_unaligned(self, value: T) {
        let Self(ptr) = self;
        unsafe {
            ptr::write_unaligned(ptr, value);
        }
    }

    /// Drops the pointed-to value in place.
    ///
    /// # Safety
    ///
    /// - The pointer must point to a valid, initialized `T` that is dropped at most once.
    #[inline(always)]
    pub unsafe fn drop_in_place(self) {
        let Self(ptr) = self;
        unsafe {
            ptr::drop_in_place(ptr);
        }
    }
}

/// Implements [`Clone`] unconditionally for [`RawPtr`].
impl<T> Clone for RawPtr<T> {
    /// Copies the raw pointer handle.
    ///
    /// # Returns
    ///
    /// - `Self` - The copied pointer wrapper.
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

/// Implements [`Copy`] unconditionally for [`RawPtr`].
impl<T> Copy for RawPtr<T> {}

/// Implements [`fmt::Debug`] for [`RawPtr`].
impl<T> fmt::Debug for RawPtr<T> {
    /// Formats the underlying pointer address.
    ///
    /// # Arguments
    ///
    /// - `&mut fmt::Formatter<'_>` - The destination formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting outcome.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self(ptr) = *self;
        fmt::Pointer::fmt(&ptr, f)
    }
}

/// Implements [`PartialEq`] for [`RawPtr`].
impl<T> PartialEq for RawPtr<T> {
    /// Compares two pointers by address equality.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The other pointer wrapper.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether both pointers hold the same address.
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        self.addr() == other.addr()
    }
}

/// Implements [`Eq`] for [`RawPtr`].
impl<T> Eq for RawPtr<T> {}

/// Implements [`Hash`] for [`RawPtr`].
impl<T> Hash for RawPtr<T> {
    /// Hashes the pointer's numeric address.
    ///
    /// # Arguments
    ///
    /// - `&mut H` - The destination hasher.
    #[inline(always)]
    fn hash<H>(&self, state: &mut H)
    where
        H: Hasher,
    {
        self.addr().hash(state);
    }
}
