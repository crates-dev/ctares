/// Zero-cost `#[repr(transparent)]` wrapper around a typed raw mutable pointer `*mut T`.
///
/// Centralizes pointer creation, alignment validation, retyping, and unaligned
/// memory access without adding runtime overhead or introducing reference aliasing.
#[repr(transparent)]
pub struct RawPtr<T>(pub(crate) *mut T);
