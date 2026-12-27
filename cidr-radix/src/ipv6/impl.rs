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

    /// Parses an `8..=16`-byte pure hex/colon IPv6 address (no leading/trailing `:`) via 2-load SWAR.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - IPv6 address bytes of length `8..=16` (excluding `/prefix`).
    ///
    /// # Returns
    ///
    /// - `Option<u128>` - Parsed host-order IPv6 address, or `None` to fall back to the general parser.
    #[inline(always)]
    fn parse_addr_swar_8_16(addr: &[u8]) -> Option<u128> {
        let len: usize = addr.len();
        let ptr: *const u8 = addr.as_ptr();
        let w0: u64 = unsafe { ptr.cast::<u64>().read_unaligned().to_le() };
        let w1: u64 = unsafe { ptr.add(len - 8).cast::<u64>().read_unaligned().to_le() };
        let w0_7: u64 = w0 & SWAR_LO7;
        let w1_7: u64 = w1 & SWAR_LO7;
        let dc0: u64 = w0_7.wrapping_add(SWAR_ADD_DIG_LO) & !w0_7.wrapping_add(SWAR_ADD_DIG_HI);
        let dc1: u64 = w1_7.wrapping_add(SWAR_ADD_DIG_LO) & !w1_7.wrapping_add(SWAR_ADD_DIG_HI);
        let wl0: u64 = w0_7 | SWAR_LOWER;
        let wl1: u64 = w1_7 | SWAR_LOWER;
        let ha0: u64 = wl0.wrapping_add(SWAR_ADD_HEX_LO) & !wl0.wrapping_add(SWAR_ADD_HEX_HI);
        let ha1: u64 = wl1.wrapping_add(SWAR_ADD_HEX_LO) & !wl1.wrapping_add(SWAR_ADD_HEX_HI);
        let v0: u64 = ((dc0 | ha0) & !w0) & SWAR_HI1;
        let v1: u64 = ((dc1 | ha1) & !w1) & SWAR_HI1;
        if (v0 & v1) != SWAR_HI1 {
            return None;
        }
        let x0: u64 = w0 ^ SWAR_COLON;
        let x1: u64 = w1 ^ SWAR_COLON;
        let c0: u64 = x0.wrapping_sub(SWAR_ONES) & !x0 & SWAR_HI1;
        let c1: u64 = x1.wrapping_sub(SWAR_ONES) & !x1 & SWAR_HI1;
        let m0: u32 = ((c0 >> 7).wrapping_mul(SWAR_PACK_BITS_MAGIC) >> 56) as u32;
        let m1: u32 = ((c1 >> 7).wrapping_mul(SWAR_PACK_BITS_MAGIC) >> 56) as u32;
        let overlap: usize = 16 - len;
        let colon_mask: u32 = m0 | ((m1 >> overlap) << 8);
        if (colon_mask & 1) != 0 || colon_mask == 0 {
            return None;
        }
        let (eff_len, eff_mask, trailing_compress): (usize, u32, bool) = if (colon_mask
            & (1u32 << (len - 1)))
            != 0
        {
            if (colon_mask & (1u32 << (len - 2))) == 0 || (colon_mask & (1u32 << (len - 3))) != 0 {
                return None;
            }
            let stripped_len: usize = len - 2;
            (
                stripped_len,
                colon_mask & ((1u32 << stripped_len) - 1),
                true,
            )
        } else {
            (len, colon_mask, false)
        };
        let nibs0: u64 = (w0 & SWAR_NIBBLE_MASK) + ((w0 >> 6) & SWAR_ONES).wrapping_mul(9);
        let nibs1: u64 = (w1 & SWAR_NIBBLE_MASK) + ((w1 >> 6) & SWAR_ONES).wrapping_mul(9);
        let nibs: u128 = u128::from(nibs0) | (u128::from(nibs1) << ((len - 8) * 8));
        let mut pre: u128 = 0;
        let mut post: u128 = 0;
        let mut pre_count: u32 = 0;
        let mut post_count: u32 = 0;
        let mut has_compress: bool = false;
        let mut start: usize = 0;
        let mut rem: u32 = eff_mask | (1u32 << eff_len);
        while rem != 0 {
            let cpos: usize = rem.trailing_zeros() as usize;
            rem &= rem - 1;
            let gl: usize = cpos - start;
            if gl == 0 {
                if has_compress || trailing_compress {
                    return None;
                }
                has_compress = true;
            } else {
                if gl > 4 {
                    return None;
                }
                let raw4: u32 = (nibs >> (start * 8)) as u32;
                let be: u32 = raw4.swap_bytes();
                let p1: u32 = (be | (be >> 4)) & 0x00FF_00FF;
                let p2: u32 = (p1 | (p1 >> 8)) & 0x0000_FFFF;
                let val: u128 = u128::from(p2 >> ((4 - gl) * 4));
                if has_compress {
                    post = (post << 16) | val;
                    post_count += 1;
                } else {
                    pre = (pre << 16) | val;
                    pre_count += 1;
                }
            }
            start = cpos + 1;
        }
        if has_compress || trailing_compress {
            if pre_count + post_count >= IPV6_GROUP_COUNT as u32 {
                return None;
            }
            Some((pre << ((IPV6_GROUP_COUNT as u32 - pre_count) * 16)) | post)
        } else if pre_count == IPV6_GROUP_COUNT as u32 {
            Some(pre)
        } else {
            None
        }
    }

    /// Classifies 16 IPv6 ASCII bytes into 16 big-endian 4-bit nibbles packed in one `u64` and returns `(colon_mask, nibs_be_u64)` via SIMD.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to 16 readable ASCII input bytes.
    ///
    /// # Returns
    ///
    /// - `Option<(u16, u64)>` - 16-bit colon bitmask and 16 packed 4-bit nibbles (byte 0 in top 4 bits) if all bytes are valid hex or `:`, else `None`.
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn classify_v6_chunk_16(src: *const u8) -> Option<(u16, u64)> {
        #[cfg(target_arch = "aarch64")]
        unsafe {
            let v: uint8x16_t = vld1q_u8(src);
            let d: uint8x16_t = vsubq_u8(v, vdupq_n_u8(IPV6_ASCII_ZERO));
            let is_dig: uint8x16_t = vcleq_u8(d, vdupq_n_u8(IPV6_MAX_DECIMAL_DIGIT));
            let is_col: uint8x16_t = vceqq_u8(v, vdupq_n_u8(IPV6_ASCII_COLON));
            let lo: uint8x16_t = vsubq_u8(vorrq_u8(v, vdupq_n_u8(0x20)), vdupq_n_u8(b'a'));
            let is_hex: uint8x16_t = vcleq_u8(lo, vdupq_n_u8(5));
            let valid: uint8x16_t = vorrq_u8(vorrq_u8(is_dig, is_col), is_hex);
            if vminvq_u8(valid) != 0xFF {
                return None;
            }
            let raw_nibs: uint8x16_t = vbslq_u8(is_dig, d, vaddq_u8(lo, vdupq_n_u8(10)));
            let nibs: uint8x16_t = vandq_u8(raw_nibs, vmvnq_u8(is_col));
            let lo_half: uint8x8_t = vget_low_u8(nibs);
            let hi_half: uint8x8_t = vget_high_u8(nibs);
            let even: uint8x8_t = vuzp1_u8(lo_half, hi_half);
            let odd: uint8x8_t = vuzp2_u8(lo_half, hi_half);
            let packed: uint8x8_t = vorr_u8(vshl_n_u8::<4>(even), odd);
            let nibs_be: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(packed)).swap_bytes();
            let bits: uint8x16_t = vandq_u8(is_col, vld1q_u8(IPV6_NEON_BITMASK.as_ptr()));
            let p1: uint8x16_t = vpaddq_u8(bits, bits);
            let p2: uint8x16_t = vpaddq_u8(p1, p1);
            let p3: uint8x16_t = vpaddq_u8(p2, p2);
            Some((vgetq_lane_u16(vreinterpretq_u16_u8(p3), 0), nibs_be))
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            let v: __m128i = _mm_loadu_si128(src.cast::<__m128i>());
            let is_dig: __m128i = _mm_and_si128(
                _mm_cmpgt_epi8(v, _mm_set1_epi8((IPV6_ASCII_ZERO - 1) as i8)),
                _mm_cmpgt_epi8(_mm_set1_epi8((IPV6_ASCII_ZERO + 10) as i8), v),
            );
            let v_lo: __m128i = _mm_or_si128(v, _mm_set1_epi8(0x20));
            let is_hex: __m128i = _mm_and_si128(
                _mm_cmpgt_epi8(v_lo, _mm_set1_epi8((b'a' - 1) as i8)),
                _mm_cmpgt_epi8(_mm_set1_epi8((b'f' + 1) as i8), v_lo),
            );
            let is_col: __m128i = _mm_cmpeq_epi8(v, _mm_set1_epi8(IPV6_ASCII_COLON as i8));
            let valid: __m128i = _mm_or_si128(_mm_or_si128(is_dig, is_col), is_hex);
            if _mm_movemask_epi8(valid) != 0xFFFF {
                return None;
            }
            let dig_nibs: __m128i = _mm_sub_epi8(v, _mm_set1_epi8(IPV6_ASCII_ZERO as i8));
            let hex_nibs: __m128i = _mm_sub_epi8(v_lo, _mm_set1_epi8((b'a' - 10) as i8));
            let raw_nibs: __m128i = _mm_or_si128(
                _mm_and_si128(is_dig, dig_nibs),
                _mm_andnot_si128(is_dig, hex_nibs),
            );
            let nibs: __m128i = _mm_andnot_si128(is_col, raw_nibs);
            let even_hi: __m128i = _mm_slli_epi16(_mm_and_si128(nibs, _mm_set1_epi16(0x00FF)), 4);
            let odd_lo: __m128i = _mm_srli_epi16(nibs, 8);
            let paired: __m128i = _mm_or_si128(even_hi, odd_lo);
            let packed: __m128i = _mm_packus_epi16(paired, paired);
            let nibs_be: u64 = (_mm_cvtsi128_si64(packed) as u64).swap_bytes();
            Some((_mm_movemask_epi8(is_col) as u16, nibs_be))
        }
    }

    /// Parses a `17..=39`-byte pure hex/colon IPv6 address (no leading/trailing `:`) via 4-bit nibble-packed SIMD classification with zero stack memory.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - IPv6 address bytes of length `17..=39` (excluding `/prefix`).
    ///
    /// # Returns
    ///
    /// - `Option<u128>` - Parsed host-order IPv6 address, or `None` to fall back to the general parser.
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn parse_addr_simd_17_39(addr: &[u8]) -> Option<u128> {
        let len: usize = addr.len();
        let ptr: *const u8 = addr.as_ptr();
        let (m0, q0): (u16, u64) = unsafe { Self::classify_v6_chunk_16(ptr)? };
        let tail_off: usize = len - 16;
        if len <= 32 {
            let (m1, q1_raw): (u16, u64) =
                unsafe { Self::classify_v6_chunk_16(ptr.add(tail_off))? };
            let colon_mask: u64 = u64::from(m0) | (u64::from(m1) << tail_off);
            if (colon_mask & 1) != 0 || colon_mask == 0 {
                return None;
            }
            let (eff_len, eff_mask, trailing_compress): (usize, u64, bool) =
                if (colon_mask & (1u64 << (len - 1))) != 0 {
                    if (colon_mask & (1u64 << (len - 2))) == 0
                        || (colon_mask & (1u64 << (len - 3))) != 0
                    {
                        return None;
                    }
                    let stripped_len: usize = len - 2;
                    (
                        stripped_len,
                        colon_mask & ((1u64 << stripped_len) - 1),
                        true,
                    )
                } else {
                    (len, colon_mask, false)
                };
            let q1: u64 = q1_raw << ((32 - len) * 4);
            let be_nibs: u128 = (u128::from(q0) << 64) | u128::from(q1);
            let mut pre: u128 = 0;
            let mut post: u128 = 0;
            let mut pre_count: u32 = 0;
            let mut post_count: u32 = 0;
            let mut has_compress: bool = false;
            let mut start: usize = 0;
            let mut rem: u64 = eff_mask | (1u64 << eff_len);
            while rem != 0 {
                let cpos: usize = rem.trailing_zeros() as usize;
                rem &= rem - 1;
                let gl: usize = cpos - start;
                if gl == 0 {
                    if has_compress || trailing_compress {
                        return None;
                    }
                    has_compress = true;
                } else {
                    if gl > 4 {
                        return None;
                    }
                    let val: u128 = (be_nibs << (start * 4)) >> (128 - gl * 4);
                    if has_compress {
                        post = (post << 16) | val;
                        post_count += 1;
                    } else {
                        pre = (pre << 16) | val;
                        pre_count += 1;
                    }
                }
                start = cpos + 1;
            }
            if has_compress || trailing_compress {
                if pre_count + post_count >= IPV6_GROUP_COUNT as u32 {
                    return None;
                }
                return Some((pre << ((IPV6_GROUP_COUNT as u32 - pre_count) * 16)) | post);
            }
            return if pre_count == IPV6_GROUP_COUNT as u32 {
                Some(pre)
            } else {
                None
            };
        }
        let (m1, q1): (u16, u64) = unsafe { Self::classify_v6_chunk_16(ptr.add(16))? };
        let (m2, q2_raw): (u16, u64) = unsafe { Self::classify_v6_chunk_16(ptr.add(tail_off))? };
        let mut colon_mask: u64 = u64::from(m0);
        colon_mask |= u64::from(m1) << 16;
        colon_mask |= u64::from(m2) << tail_off;
        let q2: u64 = q2_raw << ((48 - len) * 4);
        if len == 39 && colon_mask == IPV6_FULL_39_COLON_MASK {
            let g3: u64 = ((q0 & 0xF) << 12) | (q1 >> 52);
            let g6: u64 = ((q1 & 0xFF) << 8) | (q2 >> 56);
            let hi64: u64 = ((q0 >> 48) << 48)
                | (((q0 >> 28) & 0xFFFF) << 32)
                | (((q0 >> 8) & 0xFFFF) << 16)
                | g3;
            let lo64: u64 = (((q1 >> 32) & 0xFFFF) << 48)
                | (((q1 >> 12) & 0xFFFF) << 32)
                | (g6 << 16)
                | ((q2 >> 36) & 0xFFFF);
            return Some((u128::from(hi64) << 64) | u128::from(lo64));
        }
        if (colon_mask & 1) != 0 || colon_mask == 0 {
            return None;
        }
        let (eff_len, eff_mask, trailing_compress): (usize, u64, bool) = if (colon_mask
            & (1u64 << (len - 1)))
            != 0
        {
            if (colon_mask & (1u64 << (len - 2))) == 0 || (colon_mask & (1u64 << (len - 3))) != 0 {
                return None;
            }
            let stripped_len: usize = len - 2;
            (
                stripped_len,
                colon_mask & ((1u64 << stripped_len) - 1),
                true,
            )
        } else {
            (len, colon_mask, false)
        };
        let lo_nibs: u128 = (u128::from(q0) << 64) | u128::from(q1);
        let hi_nibs: u128 = (u128::from(q1) << 64) | u128::from(q2);
        let mut pre: u128 = 0;
        let mut post: u128 = 0;
        let mut pre_count: u32 = 0;
        let mut post_count: u32 = 0;
        let mut has_compress: bool = false;
        let mut start: usize = 0;
        let mut rem: u64 = eff_mask | (1u64 << eff_len);
        while rem != 0 {
            let cpos: usize = rem.trailing_zeros() as usize;
            rem &= rem - 1;
            let gl: usize = cpos - start;
            if gl == 0 {
                if has_compress || trailing_compress {
                    return None;
                }
                has_compress = true;
            } else {
                if gl > 4 {
                    return None;
                }
                let val: u128 = if start <= 28 {
                    (lo_nibs << (start * 4)) >> (128 - gl * 4)
                } else {
                    (hi_nibs << ((start - 16) * 4)) >> (128 - gl * 4)
                };
                if has_compress {
                    post = (post << 16) | val;
                    post_count += 1;
                } else {
                    pre = (pre << 16) | val;
                    pre_count += 1;
                }
            }
            start = cpos + 1;
        }
        if has_compress || trailing_compress {
            if pre_count + post_count >= IPV6_GROUP_COUNT as u32 {
                return None;
            }
            Some((pre << ((IPV6_GROUP_COUNT as u32 - pre_count) * 16)) | post)
        } else if pre_count == IPV6_GROUP_COUNT as u32 {
            Some(pre)
        } else {
            None
        }
    }

    /// Internal single-pass zero-allocation IPv6 CIDR parser.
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
    #[inline(always)]
    pub(crate) fn parse_inner(
        input: &str,
        require_slash: bool,
        strict_canonical: bool,
    ) -> Result<Self, IpCidrError> {
        let bytes: &[u8] = input.as_bytes();
        let len: usize = bytes.len();
        if len == 0 {
            return Err(IpCidrError::EmptyInput);
        }
        if (8..=43).contains(&len) {
            let fast_split: Option<(usize, u8)> = if len >= 11
                && unsafe { *bytes.get_unchecked(len - 3) } == IPV6_ASCII_SLASH
            {
                let d0: u8 = unsafe { *bytes.get_unchecked(len - 2) }.wrapping_sub(IPV6_ASCII_ZERO);
                let d1: u8 = unsafe { *bytes.get_unchecked(len - 1) }.wrapping_sub(IPV6_ASCII_ZERO);
                if d0.wrapping_sub(1) <= 8 && d1 <= IPV6_MAX_DECIMAL_DIGIT {
                    Some((len - 3, d0 * 10 + d1))
                } else {
                    None
                }
            } else if len >= 12 && unsafe { *bytes.get_unchecked(len - 4) } == IPV6_ASCII_SLASH {
                let d0: u8 = unsafe { *bytes.get_unchecked(len - 3) }.wrapping_sub(IPV6_ASCII_ZERO);
                let d1: u8 = unsafe { *bytes.get_unchecked(len - 2) }.wrapping_sub(IPV6_ASCII_ZERO);
                let d2: u8 = unsafe { *bytes.get_unchecked(len - 1) }.wrapping_sub(IPV6_ASCII_ZERO);
                if d0 == 1 && d1 <= IPV6_MAX_DECIMAL_DIGIT && d2 <= IPV6_MAX_DECIMAL_DIGIT {
                    let v: u8 = 100 + d1 * 10 + d2;
                    if v <= IPV6_MAX_PREFIX_LEN {
                        Some((len - 4, v))
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else if len >= 10 && unsafe { *bytes.get_unchecked(len - 2) } == IPV6_ASCII_SLASH {
                let d0: u8 = unsafe { *bytes.get_unchecked(len - 1) }.wrapping_sub(IPV6_ASCII_ZERO);
                if d0 <= IPV6_MAX_DECIMAL_DIGIT {
                    Some((len - 2, d0))
                } else {
                    None
                }
            } else if !require_slash && len <= 39 {
                Some((len, IPV6_MAX_PREFIX_LEN))
            } else {
                None
            };
            if let Some((addr_len, prefix_len)) = fast_split {
                let fast_raw: Option<u128> = if (8..=16).contains(&addr_len) {
                    Self::parse_addr_swar_8_16(unsafe { bytes.get_unchecked(..addr_len) })
                } else if (17..=39).contains(&addr_len) {
                    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
                    {
                        Self::parse_addr_simd_17_39(unsafe { bytes.get_unchecked(..addr_len) })
                    }
                    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
                    {
                        None
                    }
                } else {
                    None
                };
                if let Some(raw) = fast_raw {
                    let mask: u128 = Self::prefix_to_mask(prefix_len);
                    let network: u128 = raw & mask;
                    if strict_canonical && raw != network {
                        return Err(IpCidrError::NonCanonicalNetwork);
                    }
                    return Ok(Self {
                        network,
                        mask,
                        prefix_len,
                    });
                }
            }
        }
        let mut pre: u128 = 0;
        let mut post: u128 = 0;
        let mut pre_count: u32 = 0;
        let mut post_count: u32 = 0;
        let mut has_compress: bool = false;
        let mut idx: usize = 0;
        if unsafe { *bytes.get_unchecked(0) } == IPV6_ASCII_COLON {
            if len < 2 || unsafe { *bytes.get_unchecked(1) } != IPV6_ASCII_COLON {
                return Err(IpCidrError::InvalidIpAddress);
            }
            has_compress = true;
            idx = 2;
            if idx < len && unsafe { *bytes.get_unchecked(idx) } == IPV6_ASCII_COLON {
                return Err(IpCidrError::InvalidIpAddress);
            }
        }
        while idx < len {
            let b0: u8 = unsafe { *bytes.get_unchecked(idx) };
            if b0 == IPV6_ASCII_SLASH {
                break;
            }
            if pre_count + post_count >= IPV6_GROUP_COUNT as u32 {
                return Err(IpCidrError::InvalidIpAddress);
            }
            let group_start: usize = idx;
            let n0: u8 = unsafe { *IPV6_HEX_LUT.get_unchecked(b0 as usize) };
            if n0 > IPV6_MAX_HEX_VALUE {
                return Err(IpCidrError::InvalidIpAddress);
            }
            let mut val: u16 = u16::from(n0);
            idx += 1;
            let mut delim: u8 = 0;
            if idx < len {
                let b1: u8 = unsafe { *bytes.get_unchecked(idx) };
                let n1: u8 = unsafe { *IPV6_HEX_LUT.get_unchecked(b1 as usize) };
                if n1 <= IPV6_MAX_HEX_VALUE {
                    val = (val << 4) | u16::from(n1);
                    idx += 1;
                    if idx < len {
                        let b2: u8 = unsafe { *bytes.get_unchecked(idx) };
                        let n2: u8 = unsafe { *IPV6_HEX_LUT.get_unchecked(b2 as usize) };
                        if n2 <= IPV6_MAX_HEX_VALUE {
                            val = (val << 4) | u16::from(n2);
                            idx += 1;
                            if idx < len {
                                let b3: u8 = unsafe { *bytes.get_unchecked(idx) };
                                let n3: u8 = unsafe { *IPV6_HEX_LUT.get_unchecked(b3 as usize) };
                                if n3 <= IPV6_MAX_HEX_VALUE {
                                    val = (val << 4) | u16::from(n3);
                                    idx += 1;
                                    if idx < len {
                                        delim = unsafe { *bytes.get_unchecked(idx) };
                                        if unsafe { *IPV6_HEX_LUT.get_unchecked(delim as usize) }
                                            <= IPV6_MAX_HEX_VALUE
                                        {
                                            return Err(IpCidrError::InvalidIpAddress);
                                        }
                                    }
                                } else {
                                    delim = b3;
                                }
                            }
                        } else {
                            delim = b2;
                        }
                    }
                } else {
                    delim = b1;
                }
            }
            if delim == IPV6_ASCII_COLON {
                if has_compress {
                    post = (post << 16) | u128::from(val);
                    post_count += 1;
                } else {
                    pre = (pre << 16) | u128::from(val);
                    pre_count += 1;
                }
                idx += 1;
                if idx == len || unsafe { *bytes.get_unchecked(idx) } == IPV6_ASCII_SLASH {
                    return Err(IpCidrError::InvalidIpAddress);
                }
                if unsafe { *bytes.get_unchecked(idx) } == IPV6_ASCII_COLON {
                    if has_compress {
                        return Err(IpCidrError::InvalidIpAddress);
                    }
                    has_compress = true;
                    idx += 1;
                    if idx == len || unsafe { *bytes.get_unchecked(idx) } == IPV6_ASCII_SLASH {
                        break;
                    }
                    if unsafe { *bytes.get_unchecked(idx) } == IPV6_ASCII_COLON {
                        return Err(IpCidrError::InvalidIpAddress);
                    }
                }
            } else if idx == len || delim == IPV6_ASCII_SLASH {
                if has_compress {
                    post = (post << 16) | u128::from(val);
                    post_count += 1;
                } else {
                    pre = (pre << 16) | u128::from(val);
                    pre_count += 1;
                }
                break;
            } else if delim == IPV6_ASCII_DOT {
                if pre_count + post_count > IPV6_MAX_EMBEDDED_V4_GROUPS as u32 {
                    return Err(IpCidrError::InvalidIpAddress);
                }
                let mut v4_idx: usize = group_start;
                let v4: u32 = Ipv4Cidr::parse_addr_u32(bytes, &mut v4_idx)?;
                idx = v4_idx;
                if idx < len && unsafe { *bytes.get_unchecked(idx) } != IPV6_ASCII_SLASH {
                    return Err(IpCidrError::InvalidIpAddress);
                }
                if has_compress {
                    post = (post << 32) | u128::from(v4);
                    post_count += 2;
                } else {
                    pre = (pre << 32) | u128::from(v4);
                    pre_count += 2;
                }
                break;
            } else {
                return Err(IpCidrError::InvalidIpAddress);
            }
        }
        let raw: u128 = if has_compress {
            if pre_count + post_count >= IPV6_GROUP_COUNT as u32 {
                return Err(IpCidrError::InvalidIpAddress);
            }
            if pre_count == 0 {
                post
            } else {
                (pre << ((IPV6_GROUP_COUNT as u32 - pre_count) * 16)) | post
            }
        } else {
            if pre_count != IPV6_GROUP_COUNT as u32 {
                return Err(IpCidrError::InvalidIpAddress);
            }
            pre
        };
        let prefix_len: u8 = if idx == len {
            if require_slash {
                return Err(IpCidrError::InvalidSyntax);
            }
            IPV6_MAX_PREFIX_LEN
        } else {
            Self::parse_prefix_bytes(unsafe { bytes.get_unchecked(idx + 1..) })?
        };
        let mask: u128 = Self::prefix_to_mask(prefix_len);
        let network: u128 = raw & mask;
        if strict_canonical && raw != network {
            return Err(IpCidrError::NonCanonicalNetwork);
        }
        Ok(Self {
            network,
            mask,
            prefix_len,
        })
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
        if len == 2 {
            let d0: u8 = unsafe { *bytes.get_unchecked(0) }.wrapping_sub(IPV6_ASCII_ZERO);
            let d1: u8 = unsafe { *bytes.get_unchecked(1) }.wrapping_sub(IPV6_ASCII_ZERO);
            if d0.wrapping_sub(1) > 8 || d1 > IPV6_MAX_DECIMAL_DIGIT {
                return Err(IpCidrError::InvalidPrefixLength);
            }
            return Ok(d0 * 10 + d1);
        }
        if len == 3 {
            let d0: u8 = unsafe { *bytes.get_unchecked(0) }.wrapping_sub(IPV6_ASCII_ZERO);
            let d1: u8 = unsafe { *bytes.get_unchecked(1) }.wrapping_sub(IPV6_ASCII_ZERO);
            let d2: u8 = unsafe { *bytes.get_unchecked(2) }.wrapping_sub(IPV6_ASCII_ZERO);
            let bad_hi: bool = d0 != 1 || d1 > IPV6_MAX_DECIMAL_DIGIT;
            if bad_hi || d2 > IPV6_MAX_DECIMAL_DIGIT {
                return Err(IpCidrError::InvalidPrefixLength);
            }
            let value: u8 = 100 + d1 * 10 + d2;
            if value > IPV6_MAX_PREFIX_LEN {
                return Err(IpCidrError::InvalidPrefixLength);
            }
            return Ok(value);
        }
        if len == 1 {
            let d0: u8 = unsafe { *bytes.get_unchecked(0) }.wrapping_sub(IPV6_ASCII_ZERO);
            if d0 > IPV6_MAX_DECIMAL_DIGIT {
                return Err(IpCidrError::InvalidPrefixLength);
            }
            return Ok(d0);
        }
        Err(IpCidrError::InvalidPrefixLength)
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
        if (self.network >> 48) == 0 {
            return write!(f, "{}/{}", Ipv6Addr::from(self.network), self.prefix_len);
        }
        let segs: [u16; 8] = [
            (self.network >> 112) as u16,
            (self.network >> 96) as u16,
            (self.network >> 80) as u16,
            (self.network >> 64) as u16,
            (self.network >> 48) as u16,
            (self.network >> 32) as u16,
            (self.network >> 16) as u16,
            self.network as u16,
        ];
        let mut best_start: usize = 0;
        let mut best_len: usize = 0;
        let mut cur_start: usize = 0;
        let mut cur_len: usize = 0;
        let mut idx: usize = 0;
        while idx < 8 {
            if segs[idx] == 0 {
                if cur_len == 0 {
                    cur_start = idx;
                }
                cur_len += 1;
                if cur_len > best_len {
                    best_start = cur_start;
                    best_len = cur_len;
                }
            } else {
                cur_len = 0;
            }
            idx += 1;
        }
        let mut buf: [u8; IPV6_DISPLAY_BUF_LEN] = [0u8; IPV6_DISPLAY_BUF_LEN];
        let mut pos: usize = 0;
        let compress: bool = best_len >= 2;
        let mut i: usize = 0;
        while i < 8 {
            if compress && i == best_start {
                buf[pos] = IPV6_ASCII_COLON;
                buf[pos + 1] = IPV6_ASCII_COLON;
                pos += 2;
                i += best_len;
                continue;
            }
            if i > 0 && !(compress && i == best_start + best_len) {
                buf[pos] = IPV6_ASCII_COLON;
                pos += 1;
            }
            let seg: u16 = segs[i];
            if seg >= 0x1000 {
                buf[pos] = IPV6_HEX_LOWER[(seg >> 12) as usize];
                buf[pos + 1] = IPV6_HEX_LOWER[((seg >> 8) & 0xF) as usize];
                buf[pos + 2] = IPV6_HEX_LOWER[((seg >> 4) & 0xF) as usize];
                buf[pos + 3] = IPV6_HEX_LOWER[(seg & 0xF) as usize];
                pos += 4;
            } else if seg >= 0x100 {
                buf[pos] = IPV6_HEX_LOWER[(seg >> 8) as usize];
                buf[pos + 1] = IPV6_HEX_LOWER[((seg >> 4) & 0xF) as usize];
                buf[pos + 2] = IPV6_HEX_LOWER[(seg & 0xF) as usize];
                pos += 3;
            } else if seg >= 0x10 {
                buf[pos] = IPV6_HEX_LOWER[(seg >> 4) as usize];
                buf[pos + 1] = IPV6_HEX_LOWER[(seg & 0xF) as usize];
                pos += 2;
            } else {
                buf[pos] = IPV6_HEX_LOWER[seg as usize];
                pos += 1;
            }
            i += 1;
        }
        buf[pos] = IPV6_ASCII_SLASH;
        pos += 1;
        let pfx: u8 = self.prefix_len;
        if pfx >= 100 {
            let rem: u8 = pfx - 100;
            buf[pos] = b'1';
            buf[pos + 1] = IPV6_ASCII_ZERO + rem / 10;
            buf[pos + 2] = IPV6_ASCII_ZERO + rem % 10;
            pos += 3;
        } else if pfx >= 10 {
            buf[pos] = IPV6_ASCII_ZERO + pfx / 10;
            buf[pos + 1] = IPV6_ASCII_ZERO + pfx % 10;
            pos += 2;
        } else {
            buf[pos] = IPV6_ASCII_ZERO + pfx;
            pos += 1;
        }
        let text: &str = unsafe { str::from_utf8_unchecked(&buf[..pos]) };
        f.write_str(text)
    }
}
