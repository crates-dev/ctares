/// Zero-overhead byte writer operating directly over a [`Vec<u8>`]'s reserved spare capacity.
///
/// Commits the exact number of written bytes with a single `set_len` upon
/// [`VecSpareWriter::finish`] or `Drop`, eliminating repeated bounds and capacity checks
/// on hot serialization paths.
pub struct VecSpareWriter<'a> {
    /// Target byte vector being extended.
    pub(crate) vec: &'a mut Vec<u8>,
    /// Starting length of `vec` before writes began.
    pub(crate) base_len: usize,
    /// Current writable cursor inside `vec`'s spare capacity.
    pub(crate) cursor: *mut u8,
    /// Number of bytes written so far.
    pub(crate) written: usize,
    /// Reserved byte budget available from `base_len`.
    pub(crate) limit: usize,
}
