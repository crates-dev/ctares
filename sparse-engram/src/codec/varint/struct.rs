use super::*;

/// Zero-sized namespace providing canonical zigzag signed-integer encoding helpers.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct VarintCodec;

/// Growable byte writer emitting canonical little-endian, LEB128, and delta-varint fields.
#[derive(Clone, Debug, Default, Eq, Getter, GetterMut, PartialEq)]
pub(crate) struct CodecWriter {
    /// Accumulated encoded bytes (unused when `count_only` is `true`).
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) buffer: Vec<u8>,
    /// Running encoded byte count accumulated when `count_only` is `true`.
    #[get(pub(crate), type(copy))]
    #[get_mut(pub(crate))]
    pub(crate) written: usize,
    /// When `true`, writes advance `written` without allocating or mutating `buffer`.
    #[get(pub(crate), type(copy))]
    #[get_mut(skip)]
    pub(crate) count_only: bool,
}

/// Bounded read cursor decoding canonical little-endian, LEB128, and delta-varint fields.
#[derive(Clone, Copy, Data, Debug, Eq, PartialEq)]
pub(crate) struct CodecReader<'a> {
    /// Underlying borrowed input byte slice.
    #[get(pub(crate))]
    #[get_mut(skip)]
    #[set(skip)]
    pub(crate) data: &'a [u8],
    /// Current zero-based read cursor offset within `data`.
    #[get(pub(crate), type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) offset: usize,
}
