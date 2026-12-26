use super::*;

/// Zero-cost raw pointer casting and unaligned memory access methods for [`RawCast`].
impl RawCast {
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

    /// Reads an unaligned little-endian `u16` at byte `offset` from `base`.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Base pointer to the byte buffer.
    /// - `usize` - Byte offset from `base`.
    ///
    /// # Returns
    ///
    /// - `u16` - The decoded little-endian integer.
    ///
    /// # Safety
    ///
    /// - `base.add(offset)` must be valid for reading 2 bytes.
    #[inline(always)]
    pub unsafe fn read_le_u16_unaligned(base: *const u8, offset: usize) -> u16 {
        u16::from_le(unsafe { Self::read_unaligned_at::<u16>(base, offset) })
    }

    /// Reads an unaligned little-endian `u32` at byte `offset` from `base`.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Base pointer to the byte buffer.
    /// - `usize` - Byte offset from `base`.
    ///
    /// # Returns
    ///
    /// - `u32` - The decoded little-endian integer.
    ///
    /// # Safety
    ///
    /// - `base.add(offset)` must be valid for reading 4 bytes.
    #[inline(always)]
    pub unsafe fn read_le_u32_unaligned(base: *const u8, offset: usize) -> u32 {
        u32::from_le(unsafe { Self::read_unaligned_at::<u32>(base, offset) })
    }

    /// Reads an unaligned little-endian `u64` at byte `offset` from `base`.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Base pointer to the byte buffer.
    /// - `usize` - Byte offset from `base`.
    ///
    /// # Returns
    ///
    /// - `u64` - The decoded little-endian integer.
    ///
    /// # Safety
    ///
    /// - `base.add(offset)` must be valid for reading 8 bytes.
    #[inline(always)]
    pub unsafe fn read_le_u64_unaligned(base: *const u8, offset: usize) -> u64 {
        u64::from_le(unsafe { Self::read_unaligned_at::<u64>(base, offset) })
    }

    /// Reads an unaligned big-endian `u16` at byte `offset` from `base`.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Base pointer to the byte buffer.
    /// - `usize` - Byte offset from `base`.
    ///
    /// # Returns
    ///
    /// - `u16` - The decoded big-endian integer.
    ///
    /// # Safety
    ///
    /// - `base.add(offset)` must be valid for reading 2 bytes.
    #[inline(always)]
    pub unsafe fn read_be_u16_unaligned(base: *const u8, offset: usize) -> u16 {
        u16::from_be(unsafe { Self::read_unaligned_at::<u16>(base, offset) })
    }

    /// Reads an unaligned big-endian `u32` at byte `offset` from `base`.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Base pointer to the byte buffer.
    /// - `usize` - Byte offset from `base`.
    ///
    /// # Returns
    ///
    /// - `u32` - The decoded big-endian integer.
    ///
    /// # Safety
    ///
    /// - `base.add(offset)` must be valid for reading 4 bytes.
    #[inline(always)]
    pub unsafe fn read_be_u32_unaligned(base: *const u8, offset: usize) -> u32 {
        u32::from_be(unsafe { Self::read_unaligned_at::<u32>(base, offset) })
    }

    /// Reads an unaligned big-endian `u64` at byte `offset` from `base`.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Base pointer to the byte buffer.
    /// - `usize` - Byte offset from `base`.
    ///
    /// # Returns
    ///
    /// - `u64` - The decoded big-endian integer.
    ///
    /// # Safety
    ///
    /// - `base.add(offset)` must be valid for reading 8 bytes.
    #[inline(always)]
    pub unsafe fn read_be_u64_unaligned(base: *const u8, offset: usize) -> u64 {
        u64::from_be(unsafe { Self::read_unaligned_at::<u64>(base, offset) })
    }

    /// Writes an unaligned little-endian `u16` at byte `offset` from `base`.
    ///
    /// # Arguments
    ///
    /// - `*mut u8` - Base pointer to the writable byte buffer.
    /// - `usize` - Byte offset from `base`.
    /// - `u16` - Value to encode in little-endian byte order.
    ///
    /// # Safety
    ///
    /// - `base.add(offset)` must be valid for writing 2 bytes.
    #[inline(always)]
    pub unsafe fn write_le_u16_unaligned(base: *mut u8, offset: usize, value: u16) {
        unsafe {
            Self::write_unaligned_at::<u16>(base, offset, value.to_le());
        }
    }

    /// Writes an unaligned big-endian `u16` at byte `offset` from `base`.
    ///
    /// # Arguments
    ///
    /// - `*mut u8` - Base pointer to the writable byte buffer.
    /// - `usize` - Byte offset from `base`.
    /// - `u16` - Value to encode in big-endian byte order.
    ///
    /// # Safety
    ///
    /// - `base.add(offset)` must be valid for writing 2 bytes.
    #[inline(always)]
    pub unsafe fn write_be_u16_unaligned(base: *mut u8, offset: usize, value: u16) {
        unsafe {
            Self::write_unaligned_at::<u16>(base, offset, value.to_be());
        }
    }

    /// Copies `len` non-overlapping bytes directly from `src` to `dst`.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Source byte pointer.
    /// - `*mut u8` - Non-overlapping destination byte pointer.
    /// - `usize` - Exact number of bytes to copy.
    ///
    /// # Safety
    ///
    /// - `src` must be valid for reads of `len` bytes, `dst` must be valid for writes of `len` bytes,
    ///   and the two memory regions must not overlap.
    #[inline(always)]
    pub unsafe fn copy_nonoverlapping_bytes(src: *const u8, dst: *mut u8, len: usize) {
        unsafe {
            ptr::copy_nonoverlapping(src, dst, len);
        }
    }

    /// Zeroes `len` bytes starting at `dst` without element-wise loops.
    ///
    /// # Arguments
    ///
    /// - `*mut u8` - Writable destination byte pointer.
    /// - `usize` - Exact number of bytes to zero.
    ///
    /// # Safety
    ///
    /// - `dst` must be valid for writes of `len` bytes.
    #[inline(always)]
    pub unsafe fn zero_bytes(dst: *mut u8, len: usize) {
        unsafe {
            ptr::write_bytes(dst, 0u8, len);
        }
    }

    /// Writes an unaligned little-endian `u32` at byte `offset` from `base`.
    ///
    /// # Arguments
    ///
    /// - `*mut u8` - Base pointer to the writable byte buffer.
    /// - `usize` - Byte offset from `base`.
    /// - `u32` - Value to encode in little-endian byte order.
    ///
    /// # Safety
    ///
    /// - `base.add(offset)` must be valid for writing 4 bytes.
    #[inline(always)]
    pub unsafe fn write_le_u32_unaligned(base: *mut u8, offset: usize, value: u32) {
        unsafe {
            Self::write_unaligned_at::<u32>(base, offset, value.to_le());
        }
    }

    /// Writes an unaligned little-endian `u64` at byte `offset` from `base`.
    ///
    /// # Arguments
    ///
    /// - `*mut u8` - Base pointer to the writable byte buffer.
    /// - `usize` - Byte offset from `base`.
    /// - `u64` - Value to encode in little-endian byte order.
    ///
    /// # Safety
    ///
    /// - `base.add(offset)` must be valid for writing 8 bytes.
    #[inline(always)]
    pub unsafe fn write_le_u64_unaligned(base: *mut u8, offset: usize, value: u64) {
        unsafe {
            Self::write_unaligned_at::<u64>(base, offset, value.to_le());
        }
    }

    /// Writes an unaligned big-endian `u32` at byte `offset` from `base`.
    ///
    /// # Arguments
    ///
    /// - `*mut u8` - Base pointer to the writable byte buffer.
    /// - `usize` - Byte offset from `base`.
    /// - `u32` - Value to encode in big-endian byte order.
    ///
    /// # Safety
    ///
    /// - `base.add(offset)` must be valid for writing 4 bytes.
    #[inline(always)]
    pub unsafe fn write_be_u32_unaligned(base: *mut u8, offset: usize, value: u32) {
        unsafe {
            Self::write_unaligned_at::<u32>(base, offset, value.to_be());
        }
    }

    /// Writes an unaligned big-endian `u64` at byte `offset` from `base`.
    ///
    /// # Arguments
    ///
    /// - `*mut u8` - Base pointer to the writable byte buffer.
    /// - `usize` - Byte offset from `base`.
    /// - `u64` - Value to encode in big-endian byte order.
    ///
    /// # Safety
    ///
    /// - `base.add(offset)` must be valid for writing 8 bytes.
    #[inline(always)]
    pub unsafe fn write_be_u64_unaligned(base: *mut u8, offset: usize, value: u64) {
        unsafe {
            Self::write_unaligned_at::<u64>(base, offset, value.to_be());
        }
    }

    /// Computes the byte offset between `base` and `target` within the same allocation.
    ///
    /// # Arguments
    ///
    /// - `*const T` - Base pointer at the start of the region.
    /// - `*const T` - Target pointer at or after `base`.
    ///
    /// # Returns
    ///
    /// - `usize` - Byte difference `target - base`.
    #[inline(always)]
    pub fn ptr_byte_offset<T>(base: *const T, target: *const T) -> usize {
        (target as usize).wrapping_sub(base as usize)
    }

    /// Views the leading `len` initialized elements of a `MaybeUninit<T>` slice as `&[T]`.
    ///
    /// # Arguments
    ///
    /// - `&[MaybeUninit<T>]` - Slice whose first `len` elements are initialized.
    /// - `usize` - Number of initialized leading elements.
    ///
    /// # Returns
    ///
    /// - `&[T]` - Shared view over the initialized prefix.
    ///
    /// # Safety
    ///
    /// - `len <= slice.len()` and every element in `slice[..len]` must be initialized.
    #[inline(always)]
    pub unsafe fn uninit_slice_assume_init<T>(slice: &[MaybeUninit<T>], len: usize) -> &[T] {
        debug_assert!(len <= slice.len());
        unsafe { slice::from_raw_parts(slice.as_ptr().cast::<T>(), len) }
    }

    /// Views the leading `len` initialized elements of a `MaybeUninit<T>` slice as `&mut [T]`.
    ///
    /// # Arguments
    ///
    /// - `&mut [MaybeUninit<T>]` - Mutable slice whose first `len` elements are initialized.
    /// - `usize` - Number of initialized leading elements.
    ///
    /// # Returns
    ///
    /// - `&mut [T]` - Mutable view over the initialized prefix.
    ///
    /// # Safety
    ///
    /// - `len <= slice.len()` and every element in `slice[..len]` must be initialized.
    #[inline(always)]
    pub unsafe fn uninit_slice_assume_init_mut<T>(
        slice: &mut [MaybeUninit<T>],
        len: usize,
    ) -> &mut [T] {
        debug_assert!(len <= slice.len());
        unsafe { slice::from_raw_parts_mut(slice.as_mut_ptr().cast::<T>(), len) }
    }

    /// Reads an unaligned little-endian `u128` at byte `offset` from `base`.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Base pointer to the byte buffer.
    /// - `usize` - Byte offset from `base`.
    ///
    /// # Returns
    ///
    /// - `u128` - The decoded little-endian 128-bit integer.
    ///
    /// # Safety
    ///
    /// - `base.add(offset)` must be valid for reading 16 bytes.
    #[inline(always)]
    pub unsafe fn read_le_u128_unaligned(base: *const u8, offset: usize) -> u128 {
        u128::from_le(unsafe { Self::read_unaligned_at::<u128>(base, offset) })
    }

    /// Reads an unaligned big-endian `u128` at byte `offset` from `base`.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Base pointer to the byte buffer.
    /// - `usize` - Byte offset from `base`.
    ///
    /// # Returns
    ///
    /// - `u128` - The decoded big-endian 128-bit integer.
    ///
    /// # Safety
    ///
    /// - `base.add(offset)` must be valid for reading 16 bytes.
    #[inline(always)]
    pub unsafe fn read_be_u128_unaligned(base: *const u8, offset: usize) -> u128 {
        u128::from_be(unsafe { Self::read_unaligned_at::<u128>(base, offset) })
    }

    /// Writes an unaligned little-endian `u128` at byte `offset` from `base`.
    ///
    /// # Arguments
    ///
    /// - `*mut u8` - Base pointer to the writable byte buffer.
    /// - `usize` - Byte offset from `base`.
    /// - `u128` - Value to encode in little-endian byte order.
    ///
    /// # Safety
    ///
    /// - `base.add(offset)` must be valid for writing 16 bytes.
    #[inline(always)]
    pub unsafe fn write_le_u128_unaligned(base: *mut u8, offset: usize, value: u128) {
        unsafe {
            Self::write_unaligned_at::<u128>(base, offset, value.to_le());
        }
    }

    /// Writes an unaligned big-endian `u128` at byte `offset` from `base`.
    ///
    /// # Arguments
    ///
    /// - `*mut u8` - Base pointer to the writable byte buffer.
    /// - `usize` - Byte offset from `base`.
    /// - `u128` - Value to encode in big-endian byte order.
    ///
    /// # Safety
    ///
    /// - `base.add(offset)` must be valid for writing 16 bytes.
    #[inline(always)]
    pub unsafe fn write_be_u128_unaligned(base: *mut u8, offset: usize, value: u128) {
        unsafe {
            Self::write_unaligned_at::<u128>(base, offset, value.to_be());
        }
    }

    /// Returns `true` when `ptr` satisfies power-of-two byte alignment `align`.
    ///
    /// # Arguments
    ///
    /// - `*const T` - Pointer whose address is inspected.
    /// - `usize` - Power-of-two alignment in bytes.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if `(ptr as usize) & (align - 1) == 0`.
    #[inline(always)]
    pub fn is_aligned_to<T>(ptr: *const T, align: usize) -> bool {
        debug_assert!(align.is_power_of_two());
        ((ptr as usize) & (align - 1)) == 0
    }

    /// Rounds `addr` up to the next multiple of power-of-two `align` in branchless arithmetic.
    ///
    /// # Arguments
    ///
    /// - `usize` - Raw byte address or offset.
    /// - `usize` - Power-of-two alignment in bytes.
    ///
    /// # Returns
    ///
    /// - `usize` - Smallest multiple of `align` greater than or equal to `addr`.
    #[inline(always)]
    pub const fn align_up_addr(addr: usize, align: usize) -> usize {
        debug_assert!(align.is_power_of_two());
        addr.wrapping_add(align - 1) & !(align - 1)
    }

    /// Copies all `Copy` elements of `src` into the leading slots of `dst` in one bulk copy.
    ///
    /// # Arguments
    ///
    /// - `&[T]` - Source slice of initialized `Copy` elements.
    /// - `&mut [MaybeUninit<T>]` - Destination buffer with length `>= src.len()`.
    ///
    /// # Safety
    ///
    /// - `dst.len() >= src.len()`.
    #[inline(always)]
    pub unsafe fn copy_slice_nonoverlapping<T>(src: &[T], dst: &mut [MaybeUninit<T>])
    where
        T: Copy,
    {
        debug_assert!(dst.len() >= src.len());
        unsafe {
            ptr::copy_nonoverlapping(src.as_ptr(), dst.as_mut_ptr().cast::<T>(), src.len());
        }
    }

    /// Reinterprets a mutable initialized slice `&mut [T]` as `&mut [MaybeUninit<T>]`.
    ///
    /// # Arguments
    ///
    /// - `&mut [T]` - Source mutable initialized slice.
    ///
    /// # Returns
    ///
    /// - `&mut [MaybeUninit<T>]` - Mutable `MaybeUninit` view of identical length.
    ///
    /// # Safety
    ///
    /// - Callers must not write uninitialized bytes into the returned slice if the original
    ///   slice will subsequently be read as initialized `T`.
    #[inline(always)]
    pub unsafe fn slice_as_uninit_mut<T>(slice: &mut [T]) -> &mut [MaybeUninit<T>] {
        unsafe {
            slice::from_raw_parts_mut(slice.as_mut_ptr().cast::<MaybeUninit<T>>(), slice.len())
        }
    }
}
