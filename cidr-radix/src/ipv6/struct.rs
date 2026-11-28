/// Canonical IPv6 CIDR block backed by precomputed 128-bit masks for branchless matching.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Ipv6Cidr {
    /// Canonical masked network address in host byte order.
    pub(crate) network: u128,
    /// Precomputed bitmask (`0` for `/0`, `!0u128 << (128 - prefix_len)` otherwise).
    pub(crate) mask: u128,
    /// Prefix length in `0..=128`.
    pub(crate) prefix_len: u8,
}
