use super::*;

/// Google Maglev O(1) consistent hashing lookup table with minimal disruption on node changes.
#[derive(Clone, Debug)]
pub struct MaglevHash<N> {
    /// Prime lookup table size `M`.
    pub(crate) table_size: usize,
    /// Backend node payloads in stable registration order.
    pub(crate) values: Vec<N>,
    /// Compact `M`-entry lookup table mapping slot -> index in `values`.
    pub(crate) lookup: MaglevTable,
}
