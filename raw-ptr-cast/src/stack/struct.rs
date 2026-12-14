use super::*;

/// Stack-allocated fixed-capacity buffer backed by `[MaybeUninit<T>; N]`.
///
/// Avoids heap allocations and zero-initialization overhead while safely dropping
/// initialized elements when dropped or cleared.
pub struct StackBuf<T, const N: usize> {
    /// Uninitialized element storage.
    pub(crate) buf: [MaybeUninit<T>; N],
    /// Number of initialized elements in `buf[..len]`.
    pub(crate) len: usize,
}
