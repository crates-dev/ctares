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

/// Safe, owning inline storage wrapper holding an initialized `T` without heap allocation.
pub struct InlineValue<T, const WORDS: usize> {
    /// Aligned inline storage slot holding the initialized `T`.
    pub(crate) storage: InlineStorage<WORDS>,
    /// Type ownership marker ensuring proper drop check and variance for `T`.
    pub(crate) _marker: PhantomData<T>,
}
