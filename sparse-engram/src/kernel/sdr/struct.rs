use super::*;

/// Weighted sparse bit entry stored inside neocortical concept support sets.
#[derive(Clone, Copy, Data, Debug, Default, Eq, Hash, New, Ord, PartialEq, PartialOrd)]
pub struct BitWeight {
    /// Zero-based bit index within the SDR width.
    #[get(type(copy))]
    pub(crate) bit: u16,
    /// Quantized unsigned support weight for this bit.
    #[get(type(copy))]
    pub(crate) weight: u8,
}

/// Sparse distributed representation stored as strictly sorted, deduplicated active bit indices.
#[derive(Clone, Debug, Default, Eq, Getter, Hash, Ord, PartialEq, PartialOrd)]
pub struct Sdr {
    /// Total address space width `N` of the representation.
    #[get(type(copy))]
    pub(crate) width: u16,
    /// Strictly ascending, unique active bit indices in `0..width`.
    pub(crate) bits: Vec<u16>,
}
