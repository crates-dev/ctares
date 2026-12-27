use super::*;

/// Core operations for `Ipv4Cidr`.
impl Ipv4Cidr {
    /// Constructs a canonical `Ipv4Cidr` by masking host bits according to `prefix_len`.
    ///
    /// # Arguments
    ///
    /// - `Ipv4Addr` - The IPv4 address.
    /// - `u8` - The CIDR prefix length (`0..=32`).
    ///
    /// # Returns
    ///
    /// - `Result<Self, IpCidrError>` - The canonical CIDR block or an error if `prefix_len > 32`.
    #[inline(always)]
    pub fn new(addr: Ipv4Addr, prefix_len: u8) -> Result<Self, IpCidrError> {
        if prefix_len > IPV4_MAX_PREFIX_LEN {
            return Err(IpCidrError::InvalidPrefixLength);
        }
        let mask: u32 = Self::prefix_to_mask(prefix_len);
        let network: u32 = u32::from(addr) & mask;
        Ok(Self {
            network,
            mask,
            prefix_len,
        })
    }

    /// Constructs an `Ipv4Cidr`, rejecting addresses with non-zero host bits.
    ///
    /// # Arguments
    ///
    /// - `Ipv4Addr` - The IPv4 network address.
    /// - `u8` - The CIDR prefix length (`0..=32`).
    ///
    /// # Returns
    ///
    /// - `Result<Self, IpCidrError>` - The CIDR block or an error on invalid prefix or host bits.
    #[inline(always)]
    pub fn new_strict(addr: Ipv4Addr, prefix_len: u8) -> Result<Self, IpCidrError> {
        if prefix_len > IPV4_MAX_PREFIX_LEN {
            return Err(IpCidrError::InvalidPrefixLength);
        }
        let mask: u32 = Self::prefix_to_mask(prefix_len);
        let raw: u32 = u32::from(addr);
        let network: u32 = raw & mask;
        if raw != network {
            return Err(IpCidrError::NonCanonicalNetwork);
        }
        Ok(Self {
            network,
            mask,
            prefix_len,
        })
    }

    /// Creates a `/32` host CIDR block for the given IPv4 address.
    ///
    /// # Arguments
    ///
    /// - `Ipv4Addr` - The single host IPv4 address.
    #[inline(always)]
    pub fn from_host(addr: Ipv4Addr) -> Self {
        Self {
            network: u32::from(addr),
            mask: u32::MAX,
            prefix_len: IPV4_MAX_PREFIX_LEN,
        }
    }

    /// Creates the `0.0.0.0/0` wildcard IPv4 CIDR block matching all IPv4 addresses.
    #[inline(always)]
    pub fn any() -> Self {
        Self {
            network: 0,
            mask: 0,
            prefix_len: 0,
        }
    }

    /// Parses an IPv4 CIDR string (`a.b.c.d/p`) with zero heap allocations and canonicalizes host bits.
    ///
    /// # Arguments
    ///
    /// - `&str` - The IPv4 CIDR string to parse.
    /// # Returns
    ///
    /// - `Result<Self, IpCidrError>` - The parsed canonical `Ipv4Cidr` or a parse error.
    #[inline(always)]
    pub fn parse(input: &str) -> Result<Self, IpCidrError> {
        Self::parse_bytes(input.as_bytes(), true, false)
    }

    /// Parses an IPv4 CIDR string (`a.b.c.d/p`), rejecting any non-zero host bits.
    ///
    /// # Arguments
    ///
    /// - `&str` - The IPv4 CIDR string to parse strictly.
    ///
    /// # Returns
    ///
    /// - `Result<Self, IpCidrError>` - The parsed canonical `Ipv4Cidr` or an error.
    #[inline(always)]
    pub fn parse_strict(input: &str) -> Result<Self, IpCidrError> {
        Self::parse_bytes(input.as_bytes(), true, true)
    }

    /// Parses either an IPv4 CIDR (`a.b.c.d/p`) or a bare IPv4 host address (`a.b.c.d` as `/32`).
    ///
    /// # Arguments
    ///
    /// - `&str` - The IPv4 CIDR or bare IPv4 address string.
    ///
    /// # Returns
    ///
    /// - `Result<Self, IpCidrError>` - The parsed canonical `Ipv4Cidr` or an error.
    #[inline(always)]
    pub fn parse_or_host(input: &str) -> Result<Self, IpCidrError> {
        Self::parse_bytes(input.as_bytes(), false, false)
    }

    /// Returns the raw host-order `u32` network address.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    ///
    /// # Returns
    ///
    /// - `u32` - The canonical masked network address as `u32`.
    #[inline(always)]
    pub fn get_network_u32(&self) -> u32 {
        self.network
    }

    /// Returns the precomputed host-order `u32` bitmask.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    ///
    /// # Returns
    ///
    /// - `u32` - The network bitmask as `u32`.
    #[inline(always)]
    pub fn get_mask_u32(&self) -> u32 {
        self.mask
    }

    /// Returns the CIDR prefix length (`0..=32`).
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

    /// Returns the canonical network IPv4 address.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    ///
    /// # Returns
    ///
    /// - `Ipv4Addr` - The network address.
    #[inline(always)]
    pub fn network(&self) -> Ipv4Addr {
        Ipv4Addr::from(self.get_network_u32())
    }

    /// Returns the broadcast (last) IPv4 address in this CIDR block.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    ///
    /// # Returns
    ///
    /// - `Ipv4Addr` - The broadcast address.
    #[inline(always)]
    pub fn broadcast(&self) -> Ipv4Addr {
        Ipv4Addr::from(self.get_last_u32())
    }

    /// Returns the last host-order `u32` address covered by this CIDR block.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    ///
    /// # Returns
    ///
    /// - `u32` - The inclusive upper bound address as `u32`.
    #[inline(always)]
    pub fn get_last_u32(&self) -> u32 {
        self.get_network_u32() | !self.get_mask_u32()
    }

    /// Returns the subnet mask as an `Ipv4Addr`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    ///
    /// # Returns
    ///
    /// - `Ipv4Addr` - The subnet mask address.
    #[inline(always)]
    pub fn netmask(&self) -> Ipv4Addr {
        Ipv4Addr::from(self.get_mask_u32())
    }

    /// Returns the first IPv4 address in this CIDR block.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    ///
    /// # Returns
    ///
    /// - `Ipv4Addr` - The first address (equal to `network()`).
    #[inline(always)]
    pub fn first_address(&self) -> Ipv4Addr {
        self.network()
    }

    /// Returns the last IPv4 address in this CIDR block.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    ///
    /// # Returns
    ///
    /// - `Ipv4Addr` - The last address (equal to `broadcast()`).
    #[inline(always)]
    pub fn last_address(&self) -> Ipv4Addr {
        self.broadcast()
    }

    /// Returns whether this block represents a single `/32` host.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `prefix_len == 32`.
    #[inline(always)]
    pub fn is_host(&self) -> bool {
        self.get_prefix_len() == IPV4_MAX_PREFIX_LEN
    }

    /// Returns whether this block is the `/0` wildcard matching all IPv4 addresses.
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

    /// Returns the total number of IPv4 addresses covered by this CIDR block (`2^(32 - prefix_len)`).
    ///
    /// # Returns
    ///
    /// - `u64` - Address count in `1..=2^32`.
    #[inline(always)]
    pub const fn host_count(&self) -> u64 {
        let Self { prefix_len, .. } = *self;
        1u64 << (IPV4_MAX_PREFIX_LEN - prefix_len)
    }

    /// Returns the parent supernet (`prefix_len - 1`), or `None` for `0.0.0.0/0`.
    ///
    /// # Returns
    ///
    /// - `Option<Self>` - Enclosing supernet block, or `None` when already `/0`.
    #[inline(always)]
    pub fn supernet(&self) -> Option<Self> {
        let prefix_len: u8 = self.get_prefix_len();
        if prefix_len == 0 {
            return None;
        }
        let next_prefix: u8 = prefix_len - 1;
        let mask: u32 = Self::prefix_to_mask(next_prefix);
        Some(Self {
            network: self.get_network_u32() & mask,
            mask,
            prefix_len: next_prefix,
        })
    }

    /// Checks whether the given IPv4 address is contained in this CIDR block in constant time.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    /// - `Ipv4Addr` - The address to test.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if `addr` belongs to this CIDR block.
    #[inline(always)]
    pub fn contains(&self, addr: Ipv4Addr) -> bool {
        self.contains_u32(u32::from(addr))
    }

    /// Checks whether a host-order `u32` IPv4 address is contained in this CIDR block.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR block.
    /// - `u32` - The host-order IPv4 address to test.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if `addr` belongs to this CIDR block.
    #[inline(always)]
    pub fn contains_u32(&self, addr: u32) -> bool {
        (addr & self.get_mask_u32()) == self.get_network_u32()
    }

    /// Checks whether this CIDR block completely contains another IPv4 CIDR block.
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
            && self.contains_u32(other.get_network_u32())
    }

    /// Checks whether this CIDR block shares at least one address with another IPv4 CIDR block.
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
        self.contains_u32(other.get_network_u32()) || other.contains_u32(self.get_network_u32())
    }

    /// Computes the host-order bitmask for a validated IPv4 prefix length.
    ///
    /// # Arguments
    ///
    /// - `u8` - The prefix length (`0..=32`).
    ///
    /// # Returns
    ///
    /// - `u32` - The corresponding bitmask.
    #[inline(always)]
    pub(crate) fn prefix_to_mask(prefix_len: u8) -> u32 {
        ((u32::MAX as u64) << (IPV4_MAX_PREFIX_LEN - prefix_len)) as u32
    }

    /// Parses one decimal IPv4 octet (`0..=255`) without leading zeros starting at `*idx`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Input ASCII bytes.
    /// - `&mut usize` - Cursor advanced past the parsed octet.
    ///
    /// # Returns
    ///
    /// - `Result<u32, IpCidrError>` - Parsed octet value in `0..=255`.
    #[inline(always)]
    fn parse_octet(bytes: &[u8], idx: &mut usize) -> Result<u32, IpCidrError> {
        let len: usize = bytes.len();
        let mut i: usize = *idx;
        if i >= len {
            return Err(IpCidrError::InvalidIpAddress);
        }
        let d0: u8 = bytes[i].wrapping_sub(ASCII_ZERO);
        if d0 > MAX_DECIMAL_DIGIT {
            return Err(IpCidrError::InvalidIpAddress);
        }
        i += 1;
        let mut val: u32 = d0 as u32;
        if i < len {
            let d1: u8 = bytes[i].wrapping_sub(ASCII_ZERO);
            if d1 <= MAX_DECIMAL_DIGIT {
                if d0 == 0 {
                    return Err(IpCidrError::InvalidIpAddress);
                }
                val = val * DECIMAL_BASE + (d1 as u32);
                i += 1;
                if i < len {
                    let d2: u8 = bytes[i].wrapping_sub(ASCII_ZERO);
                    if d2 <= MAX_DECIMAL_DIGIT {
                        val = val * DECIMAL_BASE + (d2 as u32);
                        if val > IPV4_MAX_OCTET {
                            return Err(IpCidrError::InvalidIpAddress);
                        }
                        i += 1;
                    }
                }
            }
        }
        *idx = i;
        Ok(val)
    }

    /// Parses four dotted-decimal IPv4 octets starting at `*idx`, returning host-order `u32`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Input ASCII bytes.
    /// - `&mut usize` - Cursor advanced past the fourth octet.
    ///
    /// # Returns
    ///
    /// - `Result<u32, IpCidrError>` - Parsed host-order IPv4 address.
    #[inline(always)]
    pub(crate) fn parse_addr_u32(bytes: &[u8], idx: &mut usize) -> Result<u32, IpCidrError> {
        let len: usize = bytes.len();
        let o0: u32 = Self::parse_octet(bytes, idx)?;
        if *idx >= len || bytes[*idx] != ASCII_DOT {
            return Err(IpCidrError::InvalidIpAddress);
        }
        *idx += 1;
        let o1: u32 = Self::parse_octet(bytes, idx)?;
        if *idx >= len || bytes[*idx] != ASCII_DOT {
            return Err(IpCidrError::InvalidIpAddress);
        }
        *idx += 1;
        let o2: u32 = Self::parse_octet(bytes, idx)?;
        if *idx >= len || bytes[*idx] != ASCII_DOT {
            return Err(IpCidrError::InvalidIpAddress);
        }
        *idx += 1;
        let o3: u32 = Self::parse_octet(bytes, idx)?;
        Ok((o0 << 24) | (o1 << 16) | (o2 << 8) | o3)
    }

    /// Parses one IPv4 octet (`0..=255`) followed by `delim` using unchecked reads (`*cur + 4 <= bytes.len()`).
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Full input ASCII bytes with at least 4 readable bytes starting at `*cur`.
    /// - `&mut usize` - Cursor advanced past the trailing `delim` byte.
    /// - `u8` - Expected trailing delimiter byte (`ASCII_DOT` or `ASCII_SLASH`).
    ///
    /// # Returns
    ///
    /// - `Option<u32>` - Parsed octet value in `0..=255`, or `None` on invalid syntax.
    #[cfg(not(target_arch = "aarch64"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn parse_octet_delim_unchecked(bytes: &[u8], cur: &mut usize, delim: u8) -> Option<u32> {
        let p: usize = *cur;
        let b0: u8 = unsafe { *bytes.get_unchecked(p) };
        let b1: u8 = unsafe { *bytes.get_unchecked(p + 1) };
        let d0: u8 = b0.wrapping_sub(ASCII_ZERO);
        if b1 == delim {
            if d0 > MAX_DECIMAL_DIGIT {
                return None;
            }
            *cur = p + 2;
            return Some(u32::from(d0));
        }
        let b2: u8 = unsafe { *bytes.get_unchecked(p + 2) };
        let d1: u8 = b1.wrapping_sub(ASCII_ZERO);
        if b2 == delim {
            if d0.wrapping_sub(1) > 8 || d1 > MAX_DECIMAL_DIGIT {
                return None;
            }
            *cur = p + 3;
            return Some(u32::from(d0) * DECIMAL_BASE + u32::from(d1));
        }
        let b3: u8 = unsafe { *bytes.get_unchecked(p + 3) };
        let d2: u8 = b2.wrapping_sub(ASCII_ZERO);
        let bad_hi: bool = b3 != delim || d0.wrapping_sub(1) > 1;
        let bad_lo: bool = d1 > MAX_DECIMAL_DIGIT || d2 > MAX_DECIMAL_DIGIT;
        if bad_hi || bad_lo {
            return None;
        }
        let val: u32 = u32::from(d0) * 100 + u32::from(d1) * DECIMAL_BASE + u32::from(d2);
        if val > IPV4_MAX_OCTET {
            return None;
        }
        *cur = p + 4;
        Some(val)
    }

    /// Parses one IPv4 octet (`0..=255`) backwards ending at `*bwd`, preceded by `.` (`*bwd >= 4`).
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Full input ASCII bytes with at least 4 readable bytes before `*bwd`.
    /// - `&mut usize` - Cursor initially at the byte following the octet; updated to the preceding `.` index.
    ///
    /// # Returns
    ///
    /// - `Option<u32>` - Parsed octet value in `0..=255`, or `None` on invalid syntax.
    #[cfg(not(target_arch = "aarch64"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn parse_octet_back_unchecked(bytes: &[u8], bwd: &mut usize) -> Option<u32> {
        let p: usize = *bwd;
        let b1: u8 = unsafe { *bytes.get_unchecked(p - 1) };
        let b2: u8 = unsafe { *bytes.get_unchecked(p - 2) };
        let d_last: u8 = b1.wrapping_sub(ASCII_ZERO);
        if b2 == ASCII_DOT {
            if d_last > MAX_DECIMAL_DIGIT {
                return None;
            }
            *bwd = p - 2;
            return Some(u32::from(d_last));
        }
        let b3: u8 = unsafe { *bytes.get_unchecked(p - 3) };
        let d_prev: u8 = b2.wrapping_sub(ASCII_ZERO);
        if b3 == ASCII_DOT {
            if d_prev.wrapping_sub(1) > 8 || d_last > MAX_DECIMAL_DIGIT {
                return None;
            }
            *bwd = p - 3;
            return Some(u32::from(d_prev) * DECIMAL_BASE + u32::from(d_last));
        }
        let b4: u8 = unsafe { *bytes.get_unchecked(p - 4) };
        let d_hi: u8 = b3.wrapping_sub(ASCII_ZERO);
        let bad_hi: bool = b4 != ASCII_DOT || d_hi.wrapping_sub(1) > 1;
        let bad_lo: bool = d_prev > MAX_DECIMAL_DIGIT || d_last > MAX_DECIMAL_DIGIT;
        if bad_hi || bad_lo {
            return None;
        }
        let val: u32 = u32::from(d_hi) * 100 + u32::from(d_prev) * DECIMAL_BASE + u32::from(d_last);
        if val > IPV4_MAX_OCTET {
            return None;
        }
        *bwd = p - 4;
        Some(val)
    }

    /// Cold error classifier preserving exact error variants for malformed IPv4 CIDR inputs.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw input bytes.
    ///
    /// # Returns
    ///
    /// - `IpCidrError` - Exact parse error matching sequential left-to-right validation.
    #[cold]
    #[inline(never)]
    fn classify_parse_error(bytes: &[u8]) -> IpCidrError {
        let len: usize = bytes.len();
        let mut idx: usize = 0;
        if let Err(err) = Self::parse_addr_u32(bytes, &mut idx) {
            return err;
        }
        if idx == len {
            return IpCidrError::InvalidSyntax;
        }
        if bytes[idx] == ASCII_SLASH {
            return IpCidrError::InvalidPrefixLength;
        }
        IpCidrError::InvalidIpAddress
    }

    /// Parses a dotted-quad IPv4 address (`7..=15` bytes) using branchless ARM64 NEON shuffle and horizontal decimal reduction.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Full input byte slice (`len >= 7`, `ip_len in 7..=15`).
    /// - `usize` - Byte length of the IPv4 address portion.
    ///
    /// # Returns
    ///
    /// - `Option<u32>` - Host-order parsed IPv4 address, or `None` on malformed input.
    #[cfg(target_arch = "aarch64")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn parse_ipv4_addr_neon(bytes: &[u8], ip_len: usize) -> Option<u32> {
        let len: usize = bytes.len();
        let ptr: *const u8 = bytes.as_ptr();
        unsafe {
            let v: uint8x16_t = if len >= 16 {
                vld1q_u8(ptr)
            } else if len > 8 {
                let lo: u64 = ptr.cast::<u64>().read_unaligned();
                let hi_raw: u64 = ptr.add(len - 8).cast::<u64>().read_unaligned();
                let hi: u64 = hi_raw >> ((16 - len) << 3);
                vreinterpretq_u8_u64(vsetq_lane_u64(hi, vdupq_n_u64(lo), 1))
            } else if len == 8 {
                let lo: u64 = ptr.cast::<u64>().read_unaligned();
                vreinterpretq_u8_u64(vsetq_lane_u64(0, vdupq_n_u64(lo), 1))
            } else {
                let lo4: u64 = u64::from(ptr.cast::<u32>().read_unaligned());
                let hi4: u64 = u64::from(ptr.add(3).cast::<u32>().read_unaligned());
                let lo: u64 = lo4 | ((hi4 >> 8) << 32);
                vreinterpretq_u8_u64(vsetq_lane_u64(0, vdupq_n_u64(lo), 1))
            };
            let active: uint8x16_t = vld1q_u8(IPV4_LEN_MASKS.get_unchecked(ip_len).as_ptr());
            let digits: uint8x16_t = vsubq_u8(v, vdupq_n_u8(ASCII_ZERO));
            let is_dot: uint8x16_t = vceqq_u8(v, vdupq_n_u8(ASCII_DOT));
            let is_digit: uint8x16_t = vcleq_u8(digits, vdupq_n_u8(MAX_DECIMAL_DIGIT));
            let valid: uint8x16_t = vorrq_u8(vorrq_u8(is_dot, is_digit), vmvnq_u8(active));
            if vminvq_u8(valid) == 0 {
                return None;
            }
            let dot_bits: uint8x16_t = vandq_u8(
                vandq_u8(is_dot, active),
                vld1q_u8(IPV4_DOT_BIT_WEIGHTS.as_ptr()),
            );
            let p1: uint8x16_t = vpaddq_u8(dot_bits, dot_bits);
            let p2: uint8x16_t = vpaddq_u8(p1, p1);
            let p3: uint8x16_t = vpaddq_u8(p2, p2);
            let dot_mask: u16 = vgetq_lane_u16(vreinterpretq_u16_u8(p3), 0);
            let pat: u16 = dot_mask | (1u16 << ip_len);
            let h: usize = (u32::from(pat).wrapping_mul(IPV4_PAT_HASH_MAGIC) >> 24) as usize;
            let (exp_pat, slot_u8): (u16, u8) = *IPV4_PAT_LUT.get_unchecked(h);
            if exp_pat != pat {
                return None;
            }
            let slot: usize = usize::from(slot_u8);
            let shuf: uint8x16_t = vld1q_u8(IPV4_SHUFFLE_81.get_unchecked(slot).as_ptr());
            let aligned: uint8x16_t = vqtbl1q_u8(digits, shuf);
            let w_all: uint8x16_t = vld1q_u8(IPV4_DEC_WEIGHTS.as_ptr());
            let w_lo: uint8x8_t = vld1_u8(IPV4_DEC_WEIGHTS.as_ptr());
            let prod_lo: uint16x8_t = vmull_u8(vget_low_u8(aligned), w_lo);
            let prod_hi: uint16x8_t = vmull_high_u8(aligned, w_all);
            let pair_sum: uint16x8_t = vpaddq_u16(prod_lo, prod_hi);
            let octets: uint16x8_t = vpaddq_u16(pair_sum, pair_sum);
            let min_vec: uint16x8_t = vld1q_u16(IPV4_MIN_81.get_unchecked(slot).as_ptr());
            let span_vec: uint16x8_t = vld1q_u16(IPV4_SPAN_81.get_unchecked(slot).as_ptr());
            let bad: uint16x8_t = vcgtq_u16(vsubq_u16(octets, min_vec), span_vec);
            if vmaxvq_u16(bad) != 0 {
                return None;
            }
            let packed_be: u32 = vget_lane_u32(vreinterpret_u32_u8(vmovn_u16(octets)), 0);
            Some(packed_be.swap_bytes())
        }
    }

    /// Single-pass zero-allocation forward byte parser for IPv4 CIDR strings.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Input ASCII bytes.
    /// - `bool` - Whether a `/prefix` suffix is required.
    /// - `bool` - Whether non-zero host bits should be rejected.
    ///
    /// # Returns
    ///
    /// - `Result<Self, IpCidrError>` - The parsed `Ipv4Cidr` or a parse error.
    #[inline(always)]
    pub(crate) fn parse_bytes(
        bytes: &[u8],
        require_slash: bool,
        strict_canonical: bool,
    ) -> Result<Self, IpCidrError> {
        let len: usize = bytes.len();
        if len == 0 {
            return Err(IpCidrError::EmptyInput);
        }
        if !require_slash {
            if (7..=18).contains(&len) {
                let slash_info: Option<(usize, u8)> = if len >= 10
                    && unsafe { *bytes.get_unchecked(len - 3) } == ASCII_SLASH
                {
                    let d0: u8 = unsafe { *bytes.get_unchecked(len - 2) }.wrapping_sub(ASCII_ZERO);
                    let d1: u8 = unsafe { *bytes.get_unchecked(len - 1) }.wrapping_sub(ASCII_ZERO);
                    if d0.wrapping_sub(1) <= 2 && d1 <= MAX_DECIMAL_DIGIT {
                        let p: u8 = d0 * 10 + d1;
                        if p <= IPV4_MAX_PREFIX_LEN {
                            Some((len - 3, p))
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                } else if len >= 9 && unsafe { *bytes.get_unchecked(len - 2) } == ASCII_SLASH {
                    let p: u8 = unsafe { *bytes.get_unchecked(len - 1) }.wrapping_sub(ASCII_ZERO);
                    if p <= MAX_DECIMAL_DIGIT {
                        Some((len - 2, p))
                    } else {
                        None
                    }
                } else if len <= 15 {
                    Some((len, IPV4_MAX_PREFIX_LEN))
                } else {
                    None
                };
                if let Some((ip_len, p)) = slash_info
                    && (7..=15).contains(&ip_len)
                {
                    #[cfg(target_arch = "aarch64")]
                    let parsed_ip: Option<u32> = Self::parse_ipv4_addr_neon(bytes, ip_len);
                    #[cfg(not(target_arch = "aarch64"))]
                    let parsed_ip: Option<u32> = if ip_len >= 8 {
                        let mut fwd: usize = 0;
                        let mut bwd: usize = ip_len;
                        Self::parse_octet_delim_unchecked(bytes, &mut fwd, ASCII_DOT).and_then(
                            |o0: u32| {
                                Self::parse_octet_delim_unchecked(bytes, &mut fwd, ASCII_DOT)
                                    .and_then(|o1: u32| {
                                        Self::parse_octet_back_unchecked(bytes, &mut bwd).and_then(
                                            |o3: u32| {
                                                if bwd < 5 {
                                                    return None;
                                                }
                                                Self::parse_octet_back_unchecked(bytes, &mut bwd)
                                                    .and_then(|o2: u32| {
                                                        if fwd == bwd + 1 {
                                                            Some(
                                                                (o0 << 24)
                                                                    | (o1 << 16)
                                                                    | (o2 << 8)
                                                                    | o3,
                                                            )
                                                        } else {
                                                            None
                                                        }
                                                    })
                                            },
                                        )
                                    })
                            },
                        )
                    } else {
                        let mut idx7: usize = 0;
                        Self::parse_addr_u32(bytes, &mut idx7)
                            .ok()
                            .filter(|_: &u32| idx7 == ip_len)
                    };
                    if let Some(ip) = parsed_ip {
                        let mask: u32 = Self::prefix_to_mask(p);
                        let network: u32 = ip & mask;
                        return Ok(Self {
                            network,
                            mask,
                            prefix_len: p,
                        });
                    }
                }
            }
            return Err(Self::classify_parse_error(bytes));
        }
        if !(9..=18).contains(&len) {
            return Err(Self::classify_parse_error(bytes));
        }
        let (bwd_init, prefix_len): (usize, u8) =
            if unsafe { *bytes.get_unchecked(len - 3) } == ASCII_SLASH {
                let d0: u8 = unsafe { *bytes.get_unchecked(len - 2) }.wrapping_sub(ASCII_ZERO);
                let d1: u8 = unsafe { *bytes.get_unchecked(len - 1) }.wrapping_sub(ASCII_ZERO);
                if d0.wrapping_sub(1) > 2 || d1 > MAX_DECIMAL_DIGIT {
                    return Err(Self::classify_parse_error(bytes));
                }
                let p: u8 = d0 * 10 + d1;
                if p > IPV4_MAX_PREFIX_LEN {
                    return Err(Self::classify_parse_error(bytes));
                }
                (len - 3, p)
            } else if unsafe { *bytes.get_unchecked(len - 2) } == ASCII_SLASH {
                let p: u8 = unsafe { *bytes.get_unchecked(len - 1) }.wrapping_sub(ASCII_ZERO);
                if p > MAX_DECIMAL_DIGIT {
                    return Err(Self::classify_parse_error(bytes));
                }
                (len - 2, p)
            } else {
                return Err(Self::classify_parse_error(bytes));
            };
        if !(7..=15).contains(&bwd_init) {
            return Err(Self::classify_parse_error(bytes));
        }
        #[cfg(target_arch = "aarch64")]
        let ip: u32 = {
            let Some(addr) = Self::parse_ipv4_addr_neon(bytes, bwd_init) else {
                return Err(Self::classify_parse_error(bytes));
            };
            addr
        };
        #[cfg(not(target_arch = "aarch64"))]
        let ip: u32 = {
            let mut fwd: usize = 0;
            let mut bwd: usize = bwd_init;
            let Some(o0) = Self::parse_octet_delim_unchecked(bytes, &mut fwd, ASCII_DOT) else {
                return Err(Self::classify_parse_error(bytes));
            };
            let Some(o1) = Self::parse_octet_delim_unchecked(bytes, &mut fwd, ASCII_DOT) else {
                return Err(Self::classify_parse_error(bytes));
            };
            let Some(o3) = Self::parse_octet_back_unchecked(bytes, &mut bwd) else {
                return Err(Self::classify_parse_error(bytes));
            };
            if bwd < 5 {
                return Err(Self::classify_parse_error(bytes));
            }
            let Some(o2) = Self::parse_octet_back_unchecked(bytes, &mut bwd) else {
                return Err(Self::classify_parse_error(bytes));
            };
            if fwd != bwd + 1 {
                return Err(Self::classify_parse_error(bytes));
            }
            (o0 << 24) | (o1 << 16) | (o2 << 8) | o3
        };
        let mask: u32 = Self::prefix_to_mask(prefix_len);
        let network: u32 = ip & mask;
        if strict_canonical && ip != network {
            return Err(IpCidrError::NonCanonicalNetwork);
        }
        Ok(Self {
            network,
            mask,
            prefix_len,
        })
    }

    /// Appends a decimal `u8` (`0..=255`) into `buf` at `*pos`.
    ///
    /// # Arguments
    ///
    /// - `&mut [u8; 18]` - Stack output buffer.
    /// - `&mut usize` - Current write cursor.
    /// - `u8` - Value to format.
    #[inline(always)]
    fn write_u8_dec(buf: &mut [u8; 18], pos: &mut usize, val: u8) {
        if val >= 100 {
            buf[*pos] = ASCII_ZERO + (val / 100);
            let rem: u8 = val % 100;
            buf[*pos + 1] = ASCII_ZERO + (rem / 10);
            buf[*pos + 2] = ASCII_ZERO + (rem % 10);
            *pos += 3;
        } else if val >= 10 {
            buf[*pos] = ASCII_ZERO + (val / 10);
            buf[*pos + 1] = ASCII_ZERO + (val % 10);
            *pos += 2;
        } else {
            buf[*pos] = ASCII_ZERO + val;
            *pos += 1;
        }
    }
}

/// Parses an `Ipv4Cidr` from its standard string representation (`a.b.c.d/p`).
impl FromStr for Ipv4Cidr {
    type Err = IpCidrError;

    /// Parses a canonical `Ipv4Cidr` from `s`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input CIDR string.
    ///
    /// # Returns
    ///
    /// - `Result<Self, Self::Err>` - Parsed `Ipv4Cidr` or parse error.
    #[inline(always)]
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

/// Formats an `Ipv4Cidr` in canonical `a.b.c.d/p` notation.
impl fmt::Display for Ipv4Cidr {
    /// Writes the canonical IPv4 CIDR notation to the formatter.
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
        let mut buf: [u8; 18] = [0u8; 18];
        let mut pos: usize = 0;
        let octets: [u8; 4] = self.network.to_be_bytes();
        Self::write_u8_dec(&mut buf, &mut pos, octets[0]);
        buf[pos] = ASCII_DOT;
        pos += 1;
        Self::write_u8_dec(&mut buf, &mut pos, octets[1]);
        buf[pos] = ASCII_DOT;
        pos += 1;
        Self::write_u8_dec(&mut buf, &mut pos, octets[2]);
        buf[pos] = ASCII_DOT;
        pos += 1;
        Self::write_u8_dec(&mut buf, &mut pos, octets[3]);
        buf[pos] = ASCII_SLASH;
        pos += 1;
        Self::write_u8_dec(&mut buf, &mut pos, self.prefix_len);
        let text: &str = unsafe { str::from_utf8_unchecked(&buf[..pos]) };
        f.write_str(text)
    }
}
