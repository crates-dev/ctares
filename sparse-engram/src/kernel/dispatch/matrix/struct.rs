use super::*;

/// Transposed `[width][words_per_plane]` packed `u32` bit-plane snapshot of an [`InvertedBitIndex`].
#[derive(Clone, Debug, Default, Eq, Getter, Hash, PartialEq)]
pub struct BitPlaneMatrix {
    /// Fixed SDR width (number of bit-plane rows).
    #[get(type(copy))]
    pub(crate) width: u16,
    /// Number of record-ID bit slots covered per plane (`0` when empty, otherwise `max_id + 1`).
    #[get(type(copy))]
    pub(crate) item_capacity: usize,
    /// Number of `u32` words stored per bit-plane row (`ceil(item_capacity / 32)`).
    #[get(type(copy))]
    pub(crate) words_per_plane: usize,
    /// Snapshot of [`InvertedBitIndex::get_revision`] captured when this matrix was built.
    #[get(type(copy))]
    pub(crate) revision: u64,
    /// Flat row-major packed words (`width * words_per_plane`).
    pub(crate) words: Vec<u32>,
    /// Pre-packed tile-major `[tiles_256][width][8 u32]` L1D layout (`32B/plane`, empty when below packing thresholds).
    #[get(skip)]
    pub(crate) packed32: Vec<u32>,
}
