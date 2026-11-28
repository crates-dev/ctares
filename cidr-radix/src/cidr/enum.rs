use super::*;

/// Unified IPv4 or IPv6 CIDR block.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum IpCidr {
    /// IPv4 CIDR block.
    V4(Ipv4Cidr),
    /// IPv6 CIDR block.
    V6(Ipv6Cidr),
}
