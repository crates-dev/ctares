use super::*;

/// Inherent implementation of [`InlineStorage`].
impl<const WORDS: usize> InlineStorage<WORDS> {
    /// Creates an uninitialized inline storage slot without zeroing memory.
    ///
    /// # Returns
    ///
    /// - `Self` - An uninitialized inline storage slot.
    #[inline(always)]
    pub const fn uninit() -> Self {
        Self {
            storage: MaybeUninit::uninit(),
        }
    }

    /// Returns the total inline byte capacity of this slot.
    ///
    /// # Returns
    ///
    /// - `usize` - Capacity in bytes.
    #[inline(always)]
    pub const fn capacity_bytes() -> usize {
        mem::size_of::<[usize; WORDS]>()
    }

    /// Reports whether type `T` fits within this storage's size and `usize` alignment.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `T` can be stored directly inside this slot.
    #[inline(always)]
    pub const fn fits<T>() -> bool {
        mem::size_of::<T>() <= Self::capacity_bytes()
            && mem::align_of::<T>() <= mem::align_of::<usize>()
    }

    /// Returns a writable raw byte pointer to the base of this inline storage.
    ///
    /// # Returns
    ///
    /// - `*mut u8` - Aligned base pointer of the inline storage slot.
    #[inline(always)]
    pub fn as_mut_bytes_ptr(&mut self) -> *mut u8 {
        let Self { storage } = self;
        storage.as_mut_ptr().cast::<u8>()
    }

    /// Checks whether type `T` fits inside an arbitrary caller-provided `usize`-aligned byte slot.
    ///
    /// # Arguments
    ///
    /// - `usize` - Byte capacity of the caller-provided slot.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `T` fits in `slot_len` bytes with `usize` alignment.
    #[inline(always)]
    pub const fn fits_in_bytes<T>(slot_len: usize) -> bool {
        mem::size_of::<T>() <= slot_len && mem::align_of::<T>() <= mem::align_of::<usize>()
    }

    /// Writes `value` directly into this inline storage and returns its typed pointer.
    ///
    /// # Arguments
    ///
    /// - `T` - The value to move into inline storage.
    ///
    /// # Returns
    ///
    /// - `RawPtr<T>` - Typed raw pointer to the newly initialized value.
    ///
    /// # Safety
    ///
    /// - `Self::fits::<T>()` must be `true`, and the slot must not hold an active undropped value.
    #[inline(always)]
    pub unsafe fn write_in_place<T>(&mut self, value: T) -> RawPtr<T> {
        debug_assert!(Self::fits::<T>());
        let ptr: RawPtr<T> = RawPtr::from_ptr(self.as_mut_bytes_ptr().cast::<T>());
        unsafe {
            ptr.write(value);
        }
        ptr
    }

    /// Polls a pinned future `F` stored at an aligned raw byte pointer `ptr`.
    ///
    /// # Arguments
    ///
    /// - `*mut u8` - Base pointer to the pinned initialized future `F`.
    /// - `&mut Context<'_>` - The current task waker context.
    ///
    /// # Returns
    ///
    /// - `Poll<F::Output>` - The poll result of the concrete future.
    ///
    /// # Safety
    ///
    /// - `ptr` must point to a valid, pinned, initialized instance of `F`.
    #[inline(always)]
    pub unsafe fn poll_in_place<F>(ptr: *mut u8, cx: &mut Context<'_>) -> Poll<F::Output>
    where
        F: Future,
    {
        let future_ptr: RawPtr<F> = RawPtr::from_ptr(ptr.cast::<F>());
        let future_ref: &mut F = unsafe { future_ptr.as_mut() };
        let pinned: Pin<&mut F> = unsafe { Pin::new_unchecked(future_ref) };
        pinned.poll(cx)
    }

    /// Drops an initialized value `T` stored at an aligned raw byte pointer `ptr`.
    ///
    /// # Arguments
    ///
    /// - `*mut u8` - Base pointer to the initialized value `T`.
    ///
    /// # Safety
    ///
    /// - `ptr` must point to a valid, initialized `T` that will not be used or dropped again.
    #[inline(always)]
    pub unsafe fn drop_in_place<T>(ptr: *mut u8) {
        let value_ptr: RawPtr<T> = RawPtr::from_ptr(ptr.cast::<T>());
        unsafe {
            value_ptr.drop_in_place();
        }
    }
}

/// Inherent implementation of [`InlineDropGuard`].
impl<T> InlineDropGuard<T> {
    /// Wraps a pointer to an initialized value so it is dropped on scope exit or unwind.
    ///
    /// # Arguments
    ///
    /// - `RawPtr<T>` - Pointer to the initialized value.
    ///
    /// # Returns
    ///
    /// - `Self` - Active drop guard.
    ///
    /// # Safety
    ///
    /// - `ptr` must point to a valid, properly aligned, initialized, exclusively owned `T`
    ///   that remains live until this guard is dropped or disarmed, and must not be dropped elsewhere.
    #[inline(always)]
    pub const unsafe fn new(ptr: RawPtr<T>) -> Self {
        Self { ptr }
    }

    /// Returns the guarded typed raw pointer.
    ///
    /// # Returns
    ///
    /// - `RawPtr<T>` - The guarded pointer.
    #[inline(always)]
    pub const fn as_ptr(&self) -> RawPtr<T> {
        let Self { ptr } = *self;
        ptr
    }

    /// Disarms the guard without dropping the pointed-to value.
    #[inline(always)]
    pub fn disarm(self) {
        mem::forget(self);
    }
}

/// Drops the guarded inline value on scope exit or unwind.
impl<T> Drop for InlineDropGuard<T> {
    /// Drops the pointed-to value in place.
    #[inline(always)]
    fn drop(&mut self) {
        let Self { ptr } = *self;
        unsafe {
            ptr.drop_in_place();
        }
    }
}

/// Safe owning construction, borrowing, extraction, and drop for [`InlineValue`].
impl<T, const WORDS: usize> InlineValue<T, WORDS> {
    /// Stores `value` inline if size and alignment fit within `WORDS`, returning `Err(value)` otherwise.
    ///
    /// # Arguments
    ///
    /// - `T` - Value to move into inline storage.
    ///
    /// # Returns
    ///
    /// - `Result<Self, T>` - Owning inline wrapper, or `Err(value)` when `T` does not fit.
    #[inline(always)]
    pub fn try_new(value: T) -> Result<Self, T> {
        if !InlineStorage::<WORDS>::fits::<T>() {
            return Err(value);
        }
        let mut storage: InlineStorage<WORDS> = InlineStorage::uninit();
        let _: RawPtr<T> = unsafe { storage.write_in_place(value) };
        Ok(Self {
            storage,
            _marker: PhantomData,
        })
    }

    /// Moves the owned value out of inline storage without running [`Drop`] on the vacated slot.
    ///
    /// # Returns
    ///
    /// - `T` - Extracted owned value.
    #[inline(always)]
    pub fn into_inner(self) -> T {
        let value: T = {
            let Self { storage, .. } = &self;
            unsafe { ptr::read(storage.storage.as_ptr().cast::<T>()) }
        };
        mem::forget(self);
        value
    }
}

/// Shared reference access for [`InlineValue`].
impl<T, const WORDS: usize> AsRef<T> for InlineValue<T, WORDS> {
    /// Returns a shared reference to the stored inline value.
    ///
    /// # Returns
    ///
    /// - `&T` - Borrowed reference to the contained value.
    #[inline(always)]
    fn as_ref(&self) -> &T {
        let Self { storage, .. } = self;
        unsafe { &*storage.storage.as_ptr().cast::<T>() }
    }
}

/// Mutable reference access for [`InlineValue`].
impl<T, const WORDS: usize> AsMut<T> for InlineValue<T, WORDS> {
    /// Returns a mutable reference to the stored inline value.
    ///
    /// # Returns
    ///
    /// - `&mut T` - Mutable reference to the contained value.
    #[inline(always)]
    fn as_mut(&mut self) -> &mut T {
        let Self { storage, .. } = self;
        unsafe { &mut *storage.storage.as_mut_ptr().cast::<T>() }
    }
}

/// Drops the owned inline value when [`InlineValue`] leaves scope.
impl<T, const WORDS: usize> Drop for InlineValue<T, WORDS> {
    /// Drops the stored `T` in place.
    #[inline(always)]
    fn drop(&mut self) {
        let Self { storage, .. } = self;
        unsafe {
            ptr::drop_in_place(storage.storage.as_mut_ptr().cast::<T>());
        }
    }
}
