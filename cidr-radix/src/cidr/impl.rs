use super::*;

/// Core operations for `IpCidr`.
impl IpCidr {
    /// Constructs a canonical `IpCidr` from an `IpAddr` and prefix length.
    ///
    /// # Arguments
    ///
    /// - `IpAddr` - The IPv4 or IPv6 address.
    /// - `u8` - The prefix length (`0..=32` for IPv4, `0..=128` for IPv6).
    ///
    /// # Returns
    ///
    /// - `Result<Self, IpCidrError>` - The canonical `IpCidr` or an error.
    #[inline(always)]
    pub fn new(addr: IpAddr, prefix_len: u8) -> Result<Self, IpCidrError> {
        match addr {
            IpAddr::V4(v4) => Ok(Self::V4(Ipv4Cidr::new(v4, prefix_len)?)),
            IpAddr::V6(v6) => Ok(Self::V6(Ipv6Cidr::new(v6, prefix_len)?)),
        }
    }

    /// Constructs a canonical `IpCidr`, rejecting addresses with non-zero host bits.
    ///
    /// # Arguments
    ///
    /// - `IpAddr` - The IPv4 or IPv6 network address.
    /// - `u8` - The prefix length (`0..=32` for IPv4, `0..=128` for IPv6).
    ///
    /// # Returns
    ///
    /// - `Result<Self, IpCidrError>` - The canonical `IpCidr` or an error.
    #[inline(always)]
    pub fn new_strict(addr: IpAddr, prefix_len: u8) -> Result<Self, IpCidrError> {
        match addr {
            IpAddr::V4(v4) => Ok(Self::V4(Ipv4Cidr::new_strict(v4, prefix_len)?)),
            IpAddr::V6(v6) => Ok(Self::V6(Ipv6Cidr::new_strict(v6, prefix_len)?)),
        }
    }

    /// Creates a single-host CIDR block (`/32` for IPv4, `/128` for IPv6).
    ///
    /// # Arguments
    ///
    /// - `IpAddr` - The single host IP address.
    #[inline(always)]
    pub fn from_host(addr: IpAddr) -> Self {
        match addr {
            IpAddr::V4(v4) => Self::V4(Ipv4Cidr::from_host(v4)),
            IpAddr::V6(v6) => Self::V6(Ipv6Cidr::from_host(v6)),
        }
    }

    /// Classifies whether a non-empty CIDR input targets IPv6 without scanning twice on IPv4 inputs.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Non-empty ASCII input bytes.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the input should be parsed as IPv6.
    #[inline(always)]
    fn is_ipv6_input(bytes: &[u8]) -> bool {
        let len: usize = bytes.len();
        if len >= 4
            && bytes[0] != ASCII_COLON
            && (bytes[1] == CIDR_ASCII_DOT
                || bytes[2] == CIDR_ASCII_DOT
                || bytes[3] == CIDR_ASCII_DOT)
        {
            return false;
        }
        let probe_len: usize = len.min(FAMILY_PROBE_BYTES);
        let mut idx: usize = 0;
        while idx < probe_len {
            let b: u8 = bytes[idx];
            if b == ASCII_COLON {
                return true;
            }
            if b == CIDR_ASCII_DOT {
                return false;
            }
            idx += 1;
        }
        bytes[probe_len..].contains(&ASCII_COLON)
    }

    /// Parses an IPv4 or IPv6 CIDR string (`addr/prefix`) with zero heap allocations.
    ///
    /// # Arguments
    ///
    /// - `&str` - The CIDR string to parse.
    ///
    /// # Returns
    ///
    /// - `Result<Self, IpCidrError>` - The parsed canonical `IpCidr` or a parse error.
    #[inline(always)]
    pub fn parse(input: &str) -> Result<Self, IpCidrError> {
        let bytes: &[u8] = input.as_bytes();
        if bytes.is_empty() {
            return Err(IpCidrError::EmptyInput);
        }
        if !Self::is_ipv6_input(bytes) {
            Ok(Self::V4(Ipv4Cidr::parse_bytes(bytes, true, false)?))
        } else {
            Ok(Self::V6(Ipv6Cidr::parse(input)?))
        }
    }

    /// Parses an IPv4 or IPv6 CIDR string (`addr/prefix`), rejecting non-zero host bits.
    ///
    /// # Arguments
    ///
    /// - `&str` - The CIDR string to parse strictly.
    ///
    /// # Returns
    ///
    /// - `Result<Self, IpCidrError>` - The parsed canonical `IpCidr` or an error.
    #[inline(always)]
    pub fn parse_strict(input: &str) -> Result<Self, IpCidrError> {
        let bytes: &[u8] = input.as_bytes();
        if bytes.is_empty() {
            return Err(IpCidrError::EmptyInput);
        }
        if !Self::is_ipv6_input(bytes) {
            Ok(Self::V4(Ipv4Cidr::parse_bytes(bytes, true, true)?))
        } else {
            Ok(Self::V6(Ipv6Cidr::parse_strict(input)?))
        }
    }

    /// Parses either a CIDR string (`addr/prefix`) or a bare IP host address.
    ///
    /// # Arguments
    ///
    /// - `&str` - The CIDR or bare IP address string.
    ///
    /// # Returns
    ///
    /// - `Result<Self, IpCidrError>` - The parsed canonical `IpCidr` or an error.
    #[inline(always)]
    pub fn parse_or_host(input: &str) -> Result<Self, IpCidrError> {
        let bytes: &[u8] = input.as_bytes();
        if bytes.is_empty() {
            return Err(IpCidrError::EmptyInput);
        }
        if !Self::is_ipv6_input(bytes) {
            Ok(Self::V4(Ipv4Cidr::parse_bytes(bytes, false, false)?))
        } else {
            Ok(Self::V6(Ipv6Cidr::parse_or_host(input)?))
        }
    }

    /// Returns `true` if this is an IPv4 CIDR block.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` for `IpCidr::V4`, `false` for `IpCidr::V6`.
    #[inline(always)]
    pub fn is_ipv4(&self) -> bool {
        matches!(self, Self::V4(_))
    }

    /// Returns `true` if this is an IPv6 CIDR block.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` for `IpCidr::V6`, `false` for `IpCidr::V4`.
    #[inline(always)]
    pub fn is_ipv6(&self) -> bool {
        matches!(self, Self::V6(_))
    }

    /// Returns the prefix length of this CIDR block.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    ///
    /// # Returns
    ///
    /// - `u8` - The prefix length in bits.
    #[inline(always)]
    pub fn prefix_len(&self) -> u8 {
        match self {
            Self::V4(cidr) => cidr.get_prefix_len(),
            Self::V6(cidr) => cidr.get_prefix_len(),
        }
    }

    /// Returns the canonical network address of this CIDR block.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    ///
    /// # Returns
    ///
    /// - `IpAddr` - The canonical network address.
    #[inline(always)]
    pub fn network(&self) -> IpAddr {
        match self {
            Self::V4(cidr) => IpAddr::V4(cidr.network()),
            Self::V6(cidr) => IpAddr::V6(cidr.network()),
        }
    }

    /// Returns the inclusive last address covered by this CIDR block.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    ///
    /// # Returns
    ///
    /// - `IpAddr` - The last address in the block.
    #[inline(always)]
    pub fn last_address(&self) -> IpAddr {
        match self {
            Self::V4(cidr) => IpAddr::V4(cidr.last_address()),
            Self::V6(cidr) => IpAddr::V6(cidr.last_address()),
        }
    }

    /// Returns whether this block matches only a single host address.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` for `/32` IPv4 or `/128` IPv6.
    #[inline(always)]
    pub fn is_host(&self) -> bool {
        match self {
            Self::V4(cidr) => cidr.is_host(),
            Self::V6(cidr) => cidr.is_host(),
        }
    }

    /// Returns whether this block is a `/0` wildcard for its address family.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `prefix_len == 0`.
    #[inline(always)]
    pub fn is_any(&self) -> bool {
        match self {
            Self::V4(cidr) => cidr.is_any(),
            Self::V6(cidr) => cidr.is_any(),
        }
    }

    /// Checks whether the given `IpAddr` belongs to this CIDR block.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    /// - `IpAddr` - The IP address to test.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if `addr` matches this block's family and bitmask.
    #[inline(always)]
    pub fn contains(&self, addr: IpAddr) -> bool {
        match (self, addr) {
            (Self::V4(cidr), IpAddr::V4(ip)) => cidr.contains(ip),
            (Self::V6(cidr), IpAddr::V6(ip)) => cidr.contains(ip),
            _ => false,
        }
    }

    /// Checks whether `addr` belongs to this CIDR block, also unwrapping IPv4-mapped IPv6 addresses (`::ffff:a.b.c.d`) against IPv4 blocks.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    /// - `IpAddr` - The IP address to test.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if `addr` (or its mapped IPv4 address) is contained in this block.
    #[inline(always)]
    pub fn contains_mapped(&self, addr: IpAddr) -> bool {
        match (self, addr) {
            (Self::V4(cidr), IpAddr::V4(ip)) => cidr.contains(ip),
            (Self::V4(cidr), IpAddr::V6(ip)) => match ip.to_ipv4_mapped() {
                Some(mapped) => cidr.contains(mapped),
                None => false,
            },
            (Self::V6(cidr), IpAddr::V6(ip)) => cidr.contains(ip),
            _ => false,
        }
    }

    /// Checks whether this CIDR block completely contains another `IpCidr`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The outer CIDR block.
    /// - `Self` - The candidate subnet block.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if both blocks share an address family and `self` contains `other`.
    #[inline(always)]
    pub fn contains_cidr(&self, other: Self) -> bool {
        match (self, other) {
            (Self::V4(a), Self::V4(b)) => a.contains_cidr(b),
            (Self::V6(a), Self::V6(b)) => a.contains_cidr(b),
            _ => false,
        }
    }

    /// Checks whether this CIDR block overlaps another `IpCidr`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The first CIDR block.
    /// - `Self` - The second CIDR block.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if both blocks share at least one IP address.
    #[inline(always)]
    pub fn overlaps(&self, other: Self) -> bool {
        match (self, other) {
            (Self::V4(a), Self::V4(b)) => a.overlaps(b),
            (Self::V6(a), Self::V6(b)) => a.overlaps(b),
            _ => false,
        }
    }
}

/// Converts an `Ipv4Cidr` into `IpCidr::V4`.
impl From<Ipv4Cidr> for IpCidr {
    /// Wraps an `Ipv4Cidr` in `IpCidr::V4`.
    ///
    /// # Arguments
    ///
    /// - `Ipv4Cidr` - The IPv4 CIDR block.
    #[inline(always)]
    fn from(cidr: Ipv4Cidr) -> Self {
        Self::V4(cidr)
    }
}

/// Converts an `Ipv6Cidr` into `IpCidr::V6`.
impl From<Ipv6Cidr> for IpCidr {
    /// Wraps an `Ipv6Cidr` in `IpCidr::V6`.
    ///
    /// # Arguments
    ///
    /// - `Ipv6Cidr` - The IPv6 CIDR block.
    #[inline(always)]
    fn from(cidr: Ipv6Cidr) -> Self {
        Self::V6(cidr)
    }
}

/// Parses an `IpCidr` from its standard string representation.
impl FromStr for IpCidr {
    type Err = IpCidrError;

    /// Parses a canonical `IpCidr` from `s`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input CIDR string.
    ///
    /// # Returns
    ///
    /// - `Result<Self, Self::Err>` - Parsed `IpCidr` or parse error.
    #[inline(always)]
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

/// Formats an `IpCidr` in canonical notation.
impl fmt::Display for IpCidr {
    /// Writes the canonical IPv4 or IPv6 CIDR notation to the formatter.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block to format.
    /// - `&mut fmt::Formatter<'_>` - The target formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Result of the formatting operation.
    #[inline(always)]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::V4(cidr) => fmt::Display::fmt(cidr, f),
            Self::V6(cidr) => fmt::Display::fmt(cidr, f),
        }
    }
}
