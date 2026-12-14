use super::*;

/// Reads a `Copy` target struct `U` from the memory representation of `&T`.
///
/// Useful for FFI union/storage reinterpretation such as `sockaddr_storage` to
/// `sockaddr_in` or `sockaddr_in6`.
///
/// # Arguments
///
/// - `&T` - Source struct reference whose leading bytes contain a valid `U`.
///
/// # Returns
///
/// - `U` - The copied target struct.
///
/// # Safety
///
/// - `size_of::<U>() <= size_of::<T>()` and the bytes of `value` must form a valid `U`.
#[inline(always)]
pub unsafe fn read_cast<T, U>(value: &T) -> U
where
    U: Copy,
{
    debug_assert!(mem::size_of::<U>() <= mem::size_of::<T>());
    let ptr: *const U = (value as *const T).cast::<U>();
    unsafe { ptr::read_unaligned(ptr) }
}

/// Casts a shared struct reference into a `*const c_void` for FFI calls.
///
/// # Arguments
///
/// - `&T` - The source struct reference.
///
/// # Returns
///
/// - `*const c_void` - The erased const FFI pointer.
#[inline(always)]
pub const fn as_c_void_ptr<T>(value: &T) -> *const c_void {
    (value as *const T).cast::<c_void>()
}

/// Casts a mutable struct reference into a `*mut c_void` for FFI calls.
///
/// # Arguments
///
/// - `&mut T` - The source mutable struct reference.
///
/// # Returns
///
/// - `*mut c_void` - The erased mutable FFI pointer.
#[inline(always)]
pub const fn as_c_void_mut_ptr<T>(value: &mut T) -> *mut c_void {
    (value as *mut T).cast::<c_void>()
}

/// Casts a shared reference `&T` into a typed raw const pointer `*const U`.
///
/// # Arguments
///
/// - `&T` - The source reference.
///
/// # Returns
///
/// - `*const U` - The retyped raw const pointer.
#[inline(always)]
pub const fn cast_const_ptr<T, U>(value: &T) -> *const U {
    (value as *const T).cast::<U>()
}

/// Casts a mutable reference `&mut T` into a typed raw mutable pointer `*mut U`.
///
/// # Arguments
///
/// - `&mut T` - The source mutable reference.
///
/// # Returns
///
/// - `*mut U` - The retyped raw mutable pointer.
#[inline(always)]
pub const fn cast_mut_ptr<T, U>(value: &mut T) -> *mut U {
    (value as *mut T).cast::<U>()
}

/// Reads an unaligned `Copy` value of type `T` at byte `offset` from `base`.
///
/// # Arguments
///
/// - `*const u8` - Base pointer to the byte buffer.
/// - `usize` - Byte offset from `base`.
///
/// # Returns
///
/// - `T` - The value read without alignment requirements.
///
/// # Safety
///
/// - `base.add(offset)` must be valid for reading `size_of::<T>()` bytes.
#[inline(always)]
pub unsafe fn read_unaligned_at<T>(base: *const u8, offset: usize) -> T
where
    T: Copy,
{
    unsafe { ptr::read_unaligned(base.add(offset).cast::<T>()) }
}

/// Writes an unaligned `Copy` value of type `T` at byte `offset` from `base`.
///
/// # Arguments
///
/// - `*mut u8` - Base pointer to the writable byte buffer.
/// - `usize` - Byte offset from `base`.
/// - `T` - The value to write.
///
/// # Safety
///
/// - `base.add(offset)` must be valid for writing `size_of::<T>()` bytes.
#[inline(always)]
pub unsafe fn write_unaligned_at<T>(base: *mut u8, offset: usize, value: T)
where
    T: Copy,
{
    unsafe {
        ptr::write_unaligned(base.add(offset).cast::<T>(), value);
    }
}
