use super::*;

/// Overlap count between a query SDR and an indexed record identifier.
#[derive(Clone, Copy, Debug, Default, Eq, Getter, Hash, New, Ord, PartialEq, PartialOrd)]
pub struct BitOverlap {
    /// Identifier of the indexed record.
    #[get(type(copy))]
    pub(crate) id: u32,
    /// Number of active bits shared with the query SDR.
    #[get(type(copy))]
    pub(crate) overlap: u32,
}

/// Inverted posting-list index mapping active bit indices to sorted record identifiers.
#[derive(Clone, Debug, Default, Eq, Getter, GetterMut)]
pub struct InvertedBitIndex {
    /// Fixed SDR width accepted by this index.
    #[get(type(copy))]
    #[get_mut(skip)]
    pub(crate) width: u16,
    /// Sorted unique identifier posting list per bit index.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) postings: Vec<Vec<u32>>,
    /// Monotonically wrapping mutation counter used by accelerators to check corpus residency.
    #[get(type(copy))]
    #[get_mut(pub(crate))]
    pub(crate) revision: u64,
    /// Active posting-list degree per indexed record identifier, tracking distinct non-empty IDs accurately.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) item_degrees: BTreeMap<u32, u16>,
}
