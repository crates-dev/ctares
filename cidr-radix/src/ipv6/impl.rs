use super::*;

/// Core operations for `Ipv6Cidr`.
impl Ipv6Cidr {
    /// Constructs a canonical `Ipv6Cidr` by masking host bits according to `prefix_len`.
    ///
    /// # Arguments
    ///
    /// - `Ipv6Addr` - The IPv6 address.
    /// - `u8` - The CIDR prefix length (`0..=128`).
    ///
    /// # Returns
    ///
    /// - `Result<Self, IpCidrError>` - The canonical CIDR block or an error if `prefix_len > 128`.
    #[inline(always)]
    pub fn new(addr: Ipv6Addr, prefix_len: u8) -> Result<Self, IpCidrError> {
        if prefix_len > IPV6_MAX_PREFIX_LEN {
            return Err(IpCidrError::InvalidPrefixLength);
        }
        let mask: u128 = Self::prefix_to_mask(prefix_len);
        let network: u128 = u128::from(addr) & mask;
        Ok(Self {
            network,
            mask,
            prefix_len,
        })
    }

    /// Constructs an `Ipv6Cidr`, rejecting addresses with non-zero host bits.
    ///
    /// # Arguments
    ///
    /// - `Ipv6Addr` - The IPv6 network address.
    /// - `u8` - The CIDR prefix length (`0..=128`).
    ///
    /// # Returns
    ///
    /// - `Result<Self, IpCidrError>` - The CIDR block or an error on invalid prefix or host bits.
    #[inline(always)]
    pub fn new_strict(addr: Ipv6Addr, prefix_len: u8) -> Result<Self, IpCidrError> {
        if prefix_len > IPV6_MAX_PREFIX_LEN {
            return Err(IpCidrError::InvalidPrefixLength);
        }
        let mask: u128 = Self::prefix_to_mask(prefix_len);
        let raw: u128 = u128::from(addr);
        let network: u128 = raw & mask;
        if raw != network {
            return Err(IpCidrError::NonCanonicalNetwork);
        }
        Ok(Self {
            network,
            mask,
            prefix_len,
        })
    }

    /// Creates a `/128` host CIDR block for the given IPv6 address.
    ///
    /// # Arguments
    ///
    /// - `Ipv6Addr` - The single host IPv6 address.
    #[inline(always)]
    pub fn from_host(addr: Ipv6Addr) -> Self {
        Self {
            network: u128::from(addr),
            mask: u128::MAX,
            prefix_len: IPV6_MAX_PREFIX_LEN,
        }
    }

    /// Creates the `::/0` wildcard IPv6 CIDR block matching all IPv6 addresses.
    #[inline(always)]
    pub fn any() -> Self {
        Self {
            network: 0,
            mask: 0,
            prefix_len: 0,
        }
    }

    /// Parses an IPv6 CIDR string (`addr/prefix`) with zero heap allocations and canonicalizes host bits.
    ///
    /// # Arguments
    ///
    /// - `&str` - The IPv6 CIDR string to parse.
    ///
    /// # Returns
    ///
    /// - `Result<Self, IpCidrError>` - The parsed canonical `Ipv6Cidr` or a parse error.
    #[inline(always)]
    pub fn parse(input: &str) -> Result<Self, IpCidrError> {
        Self::parse_inner(input, true, false)
    }

    /// Parses an IPv6 CIDR string (`addr/prefix`), rejecting non-zero host bits.
    ///
    /// # Arguments
    ///
    /// - `&str` - The IPv6 CIDR string to parse strictly.
    ///
    /// # Returns
    ///
    /// - `Result<Self, IpCidrError>` - The parsed canonical `Ipv6Cidr` or an error.
    #[inline(always)]
    pub fn parse_strict(input: &str) -> Result<Self, IpCidrError> {
        Self::parse_inner(input, true, true)
    }

    /// Parses either an IPv6 CIDR (`addr/prefix`) or a bare IPv6 host address (`addr` as `/128`).
    ///
    /// # Arguments
    ///
    /// - `&str` - The IPv6 CIDR or bare IPv6 address string.
    ///
    /// # Returns
    ///
    /// - `Result<Self, IpCidrError>` - The parsed canonical `Ipv6Cidr` or an error.
    #[inline(always)]
    pub fn parse_or_host(input: &str) -> Result<Self, IpCidrError> {
        Self::parse_inner(input, false, false)
    }

    /// Returns the raw host-order `u128` network address.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    ///
    /// # Returns
    ///
    /// - `u128` - The canonical masked network address as `u128`.
    #[inline(always)]
    pub fn get_network_u128(&self) -> u128 {
        self.network
    }

    /// Returns the precomputed host-order `u128` bitmask.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    ///
    /// # Returns
    ///
    /// - `u128` - The network bitmask as `u128`.
    #[inline(always)]
    pub fn get_mask_u128(&self) -> u128 {
        self.mask
    }

    /// Returns the CIDR prefix length (`0..=128`).
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    ///
    /// # Returns
    ///
    /// - `u8` - The prefix length in bits.
    #[inline(always)]
    pub fn get_prefix_len(&self) -> u8 {
        self.prefix_len
    }

    /// Returns the canonical network IPv6 address.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    ///
    /// # Returns
    ///
    /// - `Ipv6Addr` - The network address.
    #[inline(always)]
    pub fn network(&self) -> Ipv6Addr {
        Ipv6Addr::from(self.get_network_u128())
    }

    /// Returns the last host-order `u128` address covered by this CIDR block.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    ///
    /// # Returns
    ///
    /// - `u128` - The inclusive upper bound address as `u128`.
    #[inline(always)]
    pub fn get_last_u128(&self) -> u128 {
        self.get_network_u128() | !self.get_mask_u128()
    }

    /// Returns the first IPv6 address in this CIDR block.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    ///
    /// # Returns
    ///
    /// - `Ipv6Addr` - The first address (equal to `network()`).
    #[inline(always)]
    pub fn first_address(&self) -> Ipv6Addr {
        self.network()
    }

    /// Returns the last IPv6 address in this CIDR block.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    ///
    /// # Returns
    ///
    /// - `Ipv6Addr` - The inclusive last IPv6 address.
    #[inline(always)]
    pub fn last_address(&self) -> Ipv6Addr {
        Ipv6Addr::from(self.get_last_u128())
    }

    /// Returns the subnet mask as an `Ipv6Addr`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    ///
    /// # Returns
    ///
    /// - `Ipv6Addr` - The subnet mask address.
    #[inline(always)]
    pub fn netmask(&self) -> Ipv6Addr {
        Ipv6Addr::from(self.get_mask_u128())
    }

    /// Returns whether this block represents a single `/128` host.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `prefix_len == 128`.
    #[inline(always)]
    pub fn is_host(&self) -> bool {
        self.get_prefix_len() == IPV6_MAX_PREFIX_LEN
    }

    /// Returns whether this block is the `/0` wildcard matching all IPv6 addresses.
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
        self.get_prefix_len() == 0
    }

    /// Checks whether the given IPv6 address is contained in this CIDR block in constant time.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    /// - `Ipv6Addr` - The address to test.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if `addr` belongs to this CIDR block.
    #[inline(always)]
    pub fn contains(&self, addr: Ipv6Addr) -> bool {
        self.contains_u128(u128::from(addr))
    }

    /// Checks whether a host-order `u128` IPv6 address is contained in this CIDR block.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    /// - `u128` - The host-order IPv6 address to test.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if `addr` belongs to this CIDR block.
    #[inline(always)]
    pub fn contains_u128(&self, addr: u128) -> bool {
        (addr & self.get_mask_u128()) == self.get_network_u128()
    }

    /// Checks whether this CIDR block completely contains another IPv6 CIDR block.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The outer CIDR block.
    /// - `Self` - The candidate subnet block.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if every address in `other` is in `self`.
    #[inline(always)]
    pub fn contains_cidr(&self, other: Self) -> bool {
        self.get_prefix_len() <= other.get_prefix_len()
            && self.contains_u128(other.get_network_u128())
    }

    /// Checks whether this CIDR block shares at least one address with another IPv6 CIDR block.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The first CIDR block.
    /// - `Self` - The second CIDR block.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if the two CIDR blocks overlap.
    #[inline(always)]
    pub fn overlaps(&self, other: Self) -> bool {
        self.contains_u128(other.get_network_u128()) || other.contains_u128(self.get_network_u128())
    }

    /// Computes the host-order 128-bit mask for a validated IPv6 prefix length.
    ///
    /// # Arguments
    ///
    /// - `u8` - The prefix length (`0..=128`).
    ///
    /// # Returns
    ///
    /// - `u128` - The corresponding 128-bit mask.
    #[inline(always)]
    pub(crate) fn prefix_to_mask(prefix_len: u8) -> u128 {
        if prefix_len == 0 {
            0
        } else {
            u128::MAX << (IPV6_MAX_PREFIX_LEN - prefix_len)
        }
    }

    /// Internal zero-allocation IPv6 CIDR parser.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input string to parse.
    /// - `bool` - Whether a `/prefix` suffix is required.
    /// - `bool` - Whether non-zero host bits should be rejected.
    ///
    /// # Returns
    ///
    /// - `Result<Self, IpCidrError>` - The parsed `Ipv6Cidr` or an error.
    pub(crate) fn parse_inner(
        input: &str,
        require_slash: bool,
        strict_canonical: bool,
    ) -> Result<Self, IpCidrError> {
        if input.is_empty() {
            return Err(IpCidrError::EmptyInput);
        }
        let bytes: &[u8] = input.as_bytes();
        let slash_pos: Option<usize> = bytes.iter().position(|b: &u8| *b == IPV6_ASCII_SLASH);
        let (addr_str, prefix_len): (&str, u8) = match slash_pos {
            Some(pos) => {
                let prefix_bytes: &[u8] = &bytes[pos + 1..];
                let parsed_prefix: u8 = Self::parse_prefix_bytes(prefix_bytes)?;
                (&input[..pos], parsed_prefix)
            }
            None => {
                if require_slash {
                    return Err(IpCidrError::InvalidSyntax);
                }
                (input, IPV6_MAX_PREFIX_LEN)
            }
        };
        let addr: Ipv6Addr = Ipv6Addr::from_str(addr_str)
            .map_err(|_: AddrParseError| IpCidrError::InvalidIpAddress)?;
        if strict_canonical {
            Self::new_strict(addr, prefix_len)
        } else {
            Self::new(addr, prefix_len)
        }
    }

    /// Parses an IPv6 prefix length (`0..=128`) from ASCII bytes without leading zeros.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - ASCII prefix bytes following `/`.
    ///
    /// # Returns
    ///
    /// - `Result<u8, IpCidrError>` - The validated prefix length or `InvalidPrefixLength`.
    #[inline(always)]
    pub(crate) fn parse_prefix_bytes(bytes: &[u8]) -> Result<u8, IpCidrError> {
        let len: usize = bytes.len();
        if len == 0 || len > 3 {
            return Err(IpCidrError::InvalidPrefixLength);
        }
        let first: u8 = bytes[0].wrapping_sub(IPV6_ASCII_ZERO);
        if first > IPV6_MAX_DECIMAL_DIGIT {
            return Err(IpCidrError::InvalidPrefixLength);
        }
        if len == 1 {
            return Ok(first);
        }
        if first == 0 {
            return Err(IpCidrError::InvalidPrefixLength);
        }
        let mut value: u16 = first as u16;
        let mut idx: usize = 1;
        while idx < len {
            let d: u8 = bytes[idx].wrapping_sub(IPV6_ASCII_ZERO);
            if d > IPV6_MAX_DECIMAL_DIGIT {
                return Err(IpCidrError::InvalidPrefixLength);
            }
            value = value * 10 + (d as u16);
            idx += 1;
        }
        if value > IPV6_MAX_PREFIX_LEN as u16 {
            return Err(IpCidrError::InvalidPrefixLength);
        }
        Ok(value as u8)
    }
}

/// Parses an `Ipv6Cidr` from its standard string representation (`addr/prefix`).
impl FromStr for Ipv6Cidr {
    type Err = IpCidrError;

    /// Parses a canonical `Ipv6Cidr` from `s`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input CIDR string.
    ///
    /// # Returns
    ///
    /// - `Result<Self, Self::Err>` - Parsed `Ipv6Cidr` or parse error.
    #[inline(always)]
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

/// Formats an `Ipv6Cidr` in canonical RFC 5952 `addr/prefix` notation.
impl fmt::Display for Ipv6Cidr {
    /// Writes the canonical IPv6 CIDR notation to the formatter.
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
        write!(f, "{}/{}", Ipv6Addr::from(self.network), self.prefix_len)
    }
}
