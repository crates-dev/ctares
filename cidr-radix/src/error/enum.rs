/// Errors returned when parsing or constructing IP CIDR blocks.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum IpCidrError {
    /// Input string was empty.
    EmptyInput,
    /// IP address portion could not be parsed.
    InvalidIpAddress,
    /// Prefix length was missing, malformed, or exceeded the address bit width.
    InvalidPrefixLength,
    /// Input syntax did not match expected CIDR format.
    InvalidSyntax,
    /// Strict construction rejected non-zero host bits in the network address.
    NonCanonicalNetwork,
}
