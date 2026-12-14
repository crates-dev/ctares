/// Zero-cost wrapper around a raw memory address represented as `usize`.
///
/// Preserves register-sized layout via `#[repr(transparent)]` while centralizing
/// alignment checks and typed pointer/reference reconstruction.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct RawAddr(pub(crate) usize);
