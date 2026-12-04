/// Compact Maglev lookup table representation shrinking memory footprint up to 8x.
#[derive(Clone, Debug)]
pub(crate) enum MaglevTable {
    /// Empty lookup table when zero nodes are configured.
    Empty,
    /// Ultra-compact 8-bit backend indices for clusters up to `254` nodes (64 KB for default M).
    U8(Vec<u8>),
    /// Compact 16-bit backend indices for clusters up to `65534` nodes.
    U16(Vec<u16>),
    /// Full 32-bit backend indices for larger clusters.
    U32(Vec<u32>),
}
