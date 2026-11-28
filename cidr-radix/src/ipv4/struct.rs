/// Canonical IPv4 CIDR block backed by precomputed bitmasks for branchless matching.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Ipv4Cidr {
    /// Canonical masked network address in host byte order.
    pub(crate) network: u32,
    /// Precomputed bitmask (`0` for `/0`, `!0u32 << (32 - prefix_len)` otherwise).
    pub(crate) mask: u32,
    /// Prefix length in `0..=32`.
    pub(crate) prefix_len: u8,
}
