use super::*;

/// Aligned, uninitialized inline byte storage sized in `usize` words.
///
/// Designed for zero-allocation type-erased futures and small structs that fall
/// back to heap allocation only when size or alignment exceeds inline bounds.
#[repr(C)]
pub struct InlineStorage<const WORDS: usize> {
    /// Uninitialized word-aligned inline backing buffer.
    pub(crate) storage: MaybeUninit<[usize; WORDS]>,
}

/// Panic-safe drop guard owning an initialized value stored in [`InlineStorage`].
///
/// Drops the pointed-to value in place unless explicitly disarmed via
/// [`InlineDropGuard::disarm`].
pub struct InlineDropGuard<T> {
    /// Typed raw pointer to the initialized value.
    pub(crate) ptr: RawPtr<T>,
}
