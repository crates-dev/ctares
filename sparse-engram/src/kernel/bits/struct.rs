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

/// Reusable dense `u8` overlap accumulator paired with a touched-ID reset list for O(touched) batch clearing.
#[derive(Clone, Debug, Default)]
pub(crate) struct DenseScratch {
    /// Zero-restored dense overlap counter array covering `0..=max_id`.
    pub(crate) counts: Vec<u8>,
    /// Record identifiers incremented during the active query for sparse zeroing.
    pub(crate) touched: Vec<u32>,
}

/// Inverted posting-list index mapping active bit indices to sorted record identifiers.
#[derive(Debug, Eq, Getter, GetterMut)]
pub struct InvertedBitIndex {
    /// Process-unique monotonic instance identity preventing cross-index and ABA cache aliasing.
    #[get(type(copy))]
    #[get_mut(skip)]
    pub(crate) instance_id: u64,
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
    /// Exact count of distinct non-empty record identifiers currently indexed.
    #[get(type(copy))]
    #[get_mut(pub(crate))]
    pub(crate) item_count: usize,
    /// Dense O(1) active posting-list degree array for record IDs up to `DENSE_COUNT_HEAP_MAX_ID`.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) dense_degrees: Vec<u16>,
    /// Sparse overflow posting-list degree map for extreme record IDs above `DENSE_COUNT_HEAP_MAX_ID`.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) overflow_degrees: HashMap<u32, u16>,
}
