use super::*;

/// Inherent implementation of [`RawAddr`].
impl RawAddr {
    /// Creates a [`RawAddr`] from a raw integer address.
    ///
    /// # Arguments
    ///
    /// - `usize` - The raw memory address.
    ///
    /// # Returns
    ///
    /// - `Self` - The wrapped address.
    #[inline(always)]
    pub const fn new(address: usize) -> Self {
        Self(address)
    }

    /// Captures the memory address of a shared reference without allocation.
    ///
    /// # Arguments
    ///
    /// - `&T` - The shared reference whose data address is captured.
    ///
    /// # Returns
    ///
    /// - `Self` - The wrapped memory address.
    #[inline(always)]
    pub fn from_ref<T>(value: &T) -> Self
    where
        T: ?Sized,
    {
        Self((value as *const T).cast::<()>() as usize)
    }

    /// Captures the memory address of a mutable reference without allocation.
    ///
    /// # Arguments
    ///
    /// - `&mut T` - The mutable reference whose data address is captured.
    ///
    /// # Returns
    ///
    /// - `Self` - The wrapped memory address.
    #[inline(always)]
    pub fn from_mut<T>(value: &mut T) -> Self
    where
        T: ?Sized,
    {
        Self((value as *mut T).cast::<()>() as usize)
    }

    /// Captures the memory address of a raw const pointer.
    ///
    /// # Arguments
    ///
    /// - `*const T` - The raw pointer whose data address is captured.
    ///
    /// # Returns
    ///
    /// - `Self` - The wrapped memory address.
    #[inline(always)]
    pub fn from_ptr<T>(ptr: *const T) -> Self
    where
        T: ?Sized,
    {
        Self(ptr.cast::<()>() as usize)
    }

    /// Captures the memory address of a raw mutable pointer.
    ///
    /// # Arguments
    ///
    /// - `*mut T` - The raw mutable pointer whose data address is captured.
    ///
    /// # Returns
    ///
    /// - `Self` - The wrapped memory address.
    #[inline(always)]
    pub fn from_mut_ptr<T>(ptr: *mut T) -> Self
    where
        T: ?Sized,
    {
        Self(ptr.cast::<()>() as usize)
    }

    /// Captures the thin data pointer address of an [`Arc`] allocation.
    ///
    /// # Arguments
    ///
    /// - `&Arc<T>` - The shared `Arc` whose payload address is captured.
    ///
    /// # Returns
    ///
    /// - `Self` - The wrapped payload address.
    #[inline(always)]
    pub fn from_arc<T>(arc: &Arc<T>) -> Self
    where
        T: ?Sized,
    {
        Self(Arc::as_ptr(arc).cast::<()>() as usize)
    }

    /// Returns the underlying `usize` address.
    ///
    /// # Returns
    ///
    /// - `usize` - The raw memory address.
    #[inline(always)]
    pub const fn as_usize(self) -> usize {
        let Self(address) = self;
        address
    }

    /// Returns `true` when the address is zero.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether the address is null.
    #[inline(always)]
    pub const fn is_null(self) -> bool {
        let Self(address) = self;
        address == 0
    }

    /// Checks whether the address is non-null and properly aligned for `T`.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether the address satisfies `T`'s alignment and non-null preconditions.
    #[inline(always)]
    pub const fn is_aligned_for<T>(self) -> bool {
        let Self(address) = self;
        let align: usize = mem::align_of::<T>();
        address != 0 && (address & (align - 1)) == 0
    }

    /// Converts this address into a typed raw const pointer.
    ///
    /// # Returns
    ///
    /// - `*const T` - The typed raw const pointer.
    #[inline(always)]
    pub const fn as_const_ptr<T>(self) -> *const T {
        let Self(address) = self;
        address as *const T
    }

    /// Converts this address into a typed raw mutable pointer.
    ///
    /// # Returns
    ///
    /// - `*mut T` - The typed raw mutable pointer.
    #[inline(always)]
    pub const fn as_mut_ptr<T>(self) -> *mut T {
        let Self(address) = self;
        address as *mut T
    }

    /// Reconstructs a shared reference to `T` from this address.
    ///
    /// # Returns
    ///
    /// - `&'a T` - A shared reference to the value at this address.
    ///
    /// # Safety
    ///
    /// - The address must be non-null, aligned for `T`, and point to a valid `T`
    ///   that lives at least as long as `'a` with no conflicting mutable aliases.
    #[inline(always)]
    pub unsafe fn as_ref<'a, T>(self) -> &'a T {
        debug_assert!(Self::is_aligned_for::<T>(self));
        let ptr: *const T = Self::as_const_ptr::<T>(self);
        unsafe { &*ptr }
    }

    /// Reconstructs a mutable reference to `T` from this address.
    ///
    /// # Returns
    ///
    /// - `&'a mut T` - A mutable reference to the value at this address.
    ///
    /// # Safety
    ///
    /// - The address must be non-null, aligned for `T`, and point to an exclusively
    ///   accessible valid `T` that lives at least as long as `'a`.
    #[inline(always)]
    pub unsafe fn as_mut<'a, T>(self) -> &'a mut T {
        debug_assert!(Self::is_aligned_for::<T>(self));
        let ptr: *mut T = Self::as_mut_ptr::<T>(self);
        unsafe { &mut *ptr }
    }

    /// Reconstructs a shared reference to `T` after checking non-null and alignment.
    ///
    /// # Returns
    ///
    /// - `Option<&'a T>` - `Some(&T)` when non-null and aligned, otherwise `None`.
    ///
    /// # Safety
    ///
    /// - When non-null and aligned, the address must point to a valid `T`
    ///   that lives at least as long as `'a` with no conflicting mutable aliases.
    #[inline(always)]
    pub unsafe fn try_as_ref<'a, T>(self) -> Option<&'a T> {
        if !Self::is_aligned_for::<T>(self) {
            return None;
        }
        Some(unsafe { Self::as_ref::<T>(self) })
    }

    /// Reconstructs a mutable reference to `T` after checking non-null and alignment.
    ///
    /// # Returns
    ///
    /// - `Option<&'a mut T>` - `Some(&mut T)` when non-null and aligned, otherwise `None`.
    ///
    /// # Safety
    ///
    /// - When non-null and aligned, the address must point to an exclusively
    ///   accessible valid `T` that lives at least as long as `'a`.
    #[inline(always)]
    pub unsafe fn try_as_mut<'a, T>(self) -> Option<&'a mut T> {
        if !Self::is_aligned_for::<T>(self) {
            return None;
        }
        Some(unsafe { Self::as_mut::<T>(self) })
    }

    /// Clones a `T` stored at this address.
    ///
    /// # Returns
    ///
    /// - `T` - A cloned copy of the value at this address.
    ///
    /// # Safety
    ///
    /// - The address must be non-null, aligned for `T`, and point to a valid `T`
    ///   with no conflicting mutable aliases during the clone.
    #[inline(always)]
    pub unsafe fn clone_value<T>(self) -> T
    where
        T: Clone,
    {
        let reference: &T = unsafe { Self::as_ref::<T>(self) };
        reference.clone()
    }

    /// Captures the raw `usize` address of a shared reference.
    ///
    /// # Arguments
    ///
    /// - `&T` - The shared reference whose address is captured.
    ///
    /// # Returns
    ///
    /// - `usize` - The raw memory address.
    #[inline(always)]
    pub fn addr_from_ref<T>(value: &T) -> usize
    where
        T: ?Sized,
    {
        Self::from_ref(value).as_usize()
    }

    /// Captures the raw `usize` address of a mutable reference.
    ///
    /// # Arguments
    ///
    /// - `&mut T` - The mutable reference whose address is captured.
    ///
    /// # Returns
    ///
    /// - `usize` - The raw memory address.
    #[inline(always)]
    pub fn addr_from_mut<T>(value: &mut T) -> usize
    where
        T: ?Sized,
    {
        Self::from_mut(value).as_usize()
    }

    /// Captures the thin payload address of an [`Arc`].
    ///
    /// # Arguments
    ///
    /// - `&Arc<T>` - The `Arc` whose payload address is captured.
    ///
    /// # Returns
    ///
    /// - `usize` - The raw memory address.
    #[inline(always)]
    pub fn addr_from_arc<T>(arc: &Arc<T>) -> usize
    where
        T: ?Sized,
    {
        Self::from_arc(arc).as_usize()
    }

    /// Reconstructs a shared reference to `T` from a raw `usize` address.
    ///
    /// # Arguments
    ///
    /// - `usize` - The raw memory address of a valid `T`.
    ///
    /// # Returns
    ///
    /// - `&'a T` - A shared reference to the value at `address`.
    ///
    /// # Safety
    ///
    /// - `address` must be non-null, aligned for `T`, and point to a valid `T`
    ///   outliving `'a` with no conflicting mutable aliases.
    #[inline(always)]
    pub unsafe fn ref_from_addr<'a, T>(address: usize) -> &'a T {
        unsafe { Self::new(address).as_ref::<T>() }
    }

    /// Reconstructs a mutable reference to `T` from a raw `usize` address.
    ///
    /// # Arguments
    ///
    /// - `usize` - The raw memory address of a valid `T`.
    ///
    /// # Returns
    ///
    /// - `&'a mut T` - A mutable reference to the value at `address`.
    ///
    /// # Safety
    ///
    /// - `address` must be non-null, aligned for `T`, and point to an exclusively
    ///   accessible valid `T` outliving `'a`.
    #[inline(always)]
    pub unsafe fn mut_from_addr<'a, T>(address: usize) -> &'a mut T {
        unsafe { Self::new(address).as_mut::<T>() }
    }

    /// Reconstructs a shared reference to `T` after checking non-null and alignment.
    ///
    /// # Arguments
    ///
    /// - `usize` - Candidate raw memory address.
    ///
    /// # Returns
    ///
    /// - `Option<&'a T>` - `Some(&T)` when non-null and aligned, otherwise `None`.
    ///
    /// # Safety
    ///
    /// - When non-null and aligned, `address` must point to a valid `T` outliving `'a`.
    #[inline(always)]
    pub unsafe fn try_ref_from_addr<'a, T>(address: usize) -> Option<&'a T> {
        unsafe { Self::new(address).try_as_ref::<T>() }
    }

    /// Reconstructs a mutable reference to `T` after checking non-null and alignment.
    ///
    /// # Arguments
    ///
    /// - `usize` - Candidate raw memory address.
    ///
    /// # Returns
    ///
    /// - `Option<&'a mut T>` - `Some(&mut T)` when non-null and aligned, otherwise `None`.
    ///
    /// # Safety
    ///
    /// - When non-null and aligned, `address` must point to an exclusively accessible valid `T` outliving `'a`.
    #[inline(always)]
    pub unsafe fn try_mut_from_addr<'a, T>(address: usize) -> Option<&'a mut T> {
        unsafe { Self::new(address).try_as_mut::<T>() }
    }

    /// Clones a `T` stored at a raw `usize` address.
    ///
    /// # Arguments
    ///
    /// - `usize` - The raw memory address of a valid `T`.
    ///
    /// # Returns
    ///
    /// - `T` - A cloned copy of the value.
    ///
    /// # Safety
    ///
    /// - `address` must be non-null, aligned for `T`, and point to a valid `T`.
    #[inline(always)]
    pub unsafe fn clone_from_addr<T>(address: usize) -> T
    where
        T: Clone,
    {
        unsafe { Self::new(address).clone_value::<T>() }
    }

    /// Extends the lifetime of a shared reference.
    ///
    /// # Arguments
    ///
    /// - `&T` - The input shared reference.
    ///
    /// # Returns
    ///
    /// - `&'a T` - A shared reference with caller-chosen lifetime `'a`.
    ///
    /// # Safety
    ///
    /// - The pointed-to value must remain valid and unmutated for the full lifetime `'a`.
    #[inline(always)]
    pub unsafe fn extend_lifetime<'a, T>(value: &T) -> &'a T
    where
        T: ?Sized,
    {
        let ptr: *const T = value as *const T;
        unsafe { &*ptr }
    }

    /// Extends the lifetime of a mutable reference.
    ///
    /// # Arguments
    ///
    /// - `&mut T` - The input mutable reference.
    ///
    /// # Returns
    ///
    /// - `&'a mut T` - A mutable reference with caller-chosen lifetime `'a`.
    ///
    /// # Safety
    ///
    /// - The pointed-to value must remain valid and exclusively accessible for `'a`.
    #[inline(always)]
    pub unsafe fn extend_lifetime_mut<'a, T>(value: &mut T) -> &'a mut T
    where
        T: ?Sized,
    {
        let ptr: *mut T = value as *mut T;
        unsafe { &mut *ptr }
    }

    /// Extends a shared reference into a mutable reference with caller-chosen lifetime.
    ///
    /// # Arguments
    ///
    /// - `&T` - The input reference to a runtime-owned exclusively accessible value.
    ///
    /// # Returns
    ///
    /// - `&'a mut T` - A mutable reference with caller-chosen lifetime `'a`.
    ///
    /// # Safety
    ///
    /// - The caller must guarantee exclusive mutable provenance and that the value outlives `'a`.
    #[inline(always)]
    pub unsafe fn extend_lifetime_mut_from_ref<'a, T>(value: &T) -> &'a mut T {
        let address: usize = Self::addr_from_ref(value);
        unsafe { Self::mut_from_addr::<'a, T>(address) }
    }
}

/// Converts a raw `usize` into a [`RawAddr`].
impl From<usize> for RawAddr {
    /// Wraps a `usize` address as [`RawAddr`].
    ///
    /// # Arguments
    ///
    /// - `usize` - The raw memory address.
    ///
    /// # Returns
    ///
    /// - `Self` - The wrapped address.
    #[inline(always)]
    fn from(address: usize) -> Self {
        Self(address)
    }
}

/// Converts a [`RawAddr`] back into its raw `usize` representation.
impl From<RawAddr> for usize {
    /// Unwraps a [`RawAddr`] into `usize`.
    ///
    /// # Arguments
    ///
    /// - `RawAddr` - The wrapped address.
    ///
    /// # Returns
    ///
    /// - `Self` - The raw `usize` address.
    #[inline(always)]
    fn from(addr: RawAddr) -> Self {
        let RawAddr(address) = addr;
        address
    }
}
