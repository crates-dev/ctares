use super::*;

/// Zero-sized namespace providing canonical zigzag signed-integer encoding helpers.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct VarintCodec;

/// Growable byte writer emitting canonical little-endian, LEB128, and delta-varint fields.
#[derive(Clone, Debug, Default, Eq, Getter, GetterMut, PartialEq)]
pub struct CodecWriter {
    /// Accumulated encoded bytes.
    #[get_mut(pub(crate))]
    pub(crate) buffer: Vec<u8>,
}

/// Bounded read cursor decoding canonical little-endian, LEB128, and delta-varint fields.
#[derive(Clone, Copy, Data, Debug, Eq, New, PartialEq)]
pub struct CodecReader<'a> {
    /// Underlying borrowed input byte slice.
    #[get(pub(crate))]
    #[get_mut(skip)]
    #[set(skip)]
    pub(crate) data: &'a [u8],
    /// Current zero-based read cursor offset within `data`.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    #[new(skip)]
    pub(crate) offset: usize,
}
