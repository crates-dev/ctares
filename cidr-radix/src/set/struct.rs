use super::*;

/// Radix-indexed, interval-coalesced IPv4/IPv6 CIDR set for O(1)/O(log k) membership lookup.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IpCidrSet {
    /// Sorted, disjoint, coalesced IPv4 `[start, end]` ranges.
    pub(crate) v4_ranges: Vec<(u32, u32)>,
    /// Adaptive L2 sub-tables backing dense IPv4 `/8` buckets.
    pub(crate) v4_sub_buckets: Vec<u64>,
    /// Fast-path flag indicating full `0.0.0.0/0` coverage.
    pub(crate) v4_any: bool,
    /// Common upper-64-bit prefix value for the single-level IPv6 fast table.
    pub(crate) v6_fast_prefix_val: u64,
    /// Common upper-64-bit prefix mask for the single-level IPv6 fast table.
    pub(crate) v6_fast_prefix_mask: u64,
    /// Inline host mask below the indexed stride bits in the IPv6 fast table.
    pub(crate) v6_fast_rem_mask: u64,
    /// Right shift extracting the table index from the IPv6 upper 64 bits.
    pub(crate) v6_fast_shift: u32,
    /// Power-of-two index mask (`table.len() - 1`) for the IPv6 fast table.
    pub(crate) v6_fast_mask: usize,
    /// Single-level branchless IPv6 lookup table (non-empty when all prefixes are `<= /64` within 42 varying bits or `::/0`).
    pub(crate) v6_fast_table: Vec<u64>,
    /// Sorted, disjoint, coalesced IPv6 `[start, end]` ranges.
    pub(crate) v6_ranges: Vec<(u128, u128)>,
    /// Fixed 256-entry `/8` radix directory for IPv6 ranges (`None` when empty or wildcard).
    pub(crate) v6_buckets: RadixBuckets,
    /// Common-prefix adaptive sub-table descriptors `(prefix_val, prefix_mask, shift_and_mask, offset)`.
    pub(crate) v6_sub_meta: Vec<V6SubTableMeta>,
    /// Adaptive L2 sub-tables backing dense IPv6 `/8` buckets.
    pub(crate) v6_sub_buckets: Vec<u64>,
    /// Fast-path flag indicating full `::/0` coverage.
    pub(crate) v6_any: bool,
    /// Inline 256-entry `/8` radix directory for IPv4 ranges (placed last to keep hot metadata in the first cache lines).
    pub(crate) v4_buckets: V4RadixBuckets,
}

/// Incremental builder for constructing an optimized `IpCidrSet`.
#[derive(Clone, Debug, Default)]
pub struct IpCidrSetBuilder {
    /// Unsorted raw IPv4 `[start, end]` intervals collected prior to coalescing.
    pub(crate) v4_raw: Vec<(u32, u32)>,
    /// Unsorted raw IPv6 `[start, end]` intervals collected prior to coalescing.
    pub(crate) v6_raw: Vec<(u128, u128)>,
}

/// Longest-prefix-match (LPM) IPv4/IPv6 CIDR routing map grouped by active prefix length.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IpCidrMap<V> {
    /// IPv4 buckets `(prefix_len, mask, sorted (network, value))` ordered by `prefix_len` descending.
    pub(crate) v4_buckets: Vec<V4MapBucket<V>>,
    /// IPv6 buckets `(prefix_len, mask, sorted (network, value))` ordered by `prefix_len` descending.
    pub(crate) v6_buckets: Vec<V6MapBucket<V>>,
    /// Total number of stored IPv4 and IPv6 routes.
    pub(crate) count: usize,
}
