use super::*;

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
    RawAddr::from_ref(value).as_usize()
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
    RawAddr::from_mut(value).as_usize()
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
    RawAddr::from_arc(arc).as_usize()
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
    unsafe { RawAddr::new(address).as_ref::<T>() }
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
    unsafe { RawAddr::new(address).as_mut::<T>() }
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
    unsafe { RawAddr::new(address).try_as_ref::<T>() }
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
    unsafe { RawAddr::new(address).try_as_mut::<T>() }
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
    unsafe { RawAddr::new(address).clone_value::<T>() }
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
    let address: usize = addr_from_ref(value);
    unsafe { mut_from_addr::<'a, T>(address) }
}
