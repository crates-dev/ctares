/// Maximum prefix length for an IPv4 CIDR block.
pub const IPV4_MAX_PREFIX_LEN: u8 = 32;

/// Maximum value of a single IPv4 octet.
pub(crate) const IPV4_MAX_OCTET: u32 = 255;

/// ASCII byte for dot separator in IPv4 addresses.
pub(crate) const ASCII_DOT: u8 = b'.';

/// ASCII byte for CIDR prefix separator.
pub(crate) const ASCII_SLASH: u8 = b'/';

/// ASCII byte for digit zero.
pub(crate) const ASCII_ZERO: u8 = b'0';

/// Decimal radix multiplier for integer parsing.
pub(crate) const DECIMAL_BASE: u32 = 10;

/// Maximum ASCII digit value (`0..=9`).
pub(crate) const MAX_DECIMAL_DIGIT: u8 = 9;

/// Per-lane bit weights extracting a 16-bit NEON dot bitmask via two 8-byte horizontal sums.
#[cfg(target_arch = "aarch64")]
pub(crate) const IPV4_DOT_BIT_WEIGHTS: [u8; 16] =
    [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];

/// Positional decimal weights `[100, 10, 1, 0]` repeated four times for parallel NEON octet evaluation.
#[cfg(target_arch = "aarch64")]
pub(crate) const IPV4_DEC_WEIGHTS: [u8; 16] =
    [100, 10, 1, 0, 100, 10, 1, 0, 100, 10, 1, 0, 100, 10, 1, 0];

/// Active-byte masks (`0xFF` for `0..len`, `0x00` for `len..16`) indexed by IPv4 address length `0..=15`.
#[cfg(target_arch = "aarch64")]
pub(crate) const IPV4_LEN_MASKS: [[u8; 16]; 16] = {
    let mut table: [[u8; 16]; 16] = [[0u8; 16]; 16];
    let mut len: usize = 0;
    while len < 16 {
        let mut idx: usize = 0;
        while idx < len {
            table[len][idx] = 0xFF;
            idx += 1;
        }
        len += 1;
    }
    table
};

/// 81-entry NEON shuffle table aligning all four IPv4 octets into `[h, t, o, 0xFF]` quads by `(l0-1, l1-1, l2-1, l3-1)`.
#[cfg(target_arch = "aarch64")]
pub(crate) const IPV4_SHUFFLE_81: [[u8; 16]; 81] = {
    let mut table: [[u8; 16]; 81] = [[0xFFu8; 16]; 81];
    let mut l0: usize = 1;
    while l0 <= 3 {
        let mut l1: usize = 1;
        while l1 <= 3 {
            let mut l2: usize = 1;
            while l2 <= 3 {
                let mut l3: usize = 1;
                while l3 <= 3 {
                    let slot: usize = (l0 - 1) * 27 + (l1 - 1) * 9 + (l2 - 1) * 3 + (l3 - 1);
                    let starts: [usize; 4] = [0, l0 + 1, l0 + l1 + 2, l0 + l1 + l2 + 3];
                    let lens: [usize; 4] = [l0, l1, l2, l3];
                    let mut oct: usize = 0;
                    while oct < 4 {
                        let base: usize = oct * 4;
                        let s: u8 = starts[oct] as u8;
                        let l: usize = lens[oct];
                        if l == 1 {
                            table[slot][base + 2] = s;
                        } else if l == 2 {
                            table[slot][base + 1] = s;
                            table[slot][base + 2] = s + 1;
                        } else {
                            table[slot][base] = s;
                            table[slot][base + 1] = s + 1;
                            table[slot][base + 2] = s + 2;
                        }
                        oct += 1;
                    }
                    l3 += 1;
                }
                l2 += 1;
            }
            l1 += 1;
        }
        l0 += 1;
    }
    table
};

/// Multiplicative perfect-hash constant mapping all 81 valid 16-bit IPv4 `(dot_mask | (1 << ip_len))` patterns into 256 slots without collisions.
#[cfg(target_arch = "aarch64")]
pub(crate) const IPV4_PAT_HASH_MAGIC: u32 = 0x1F84_24BD;

/// 256-entry L1-resident perfect-hash lookup table mapping `(dot_mask | (1 << ip_len))` to `(expected_pattern, slot)` for all 81 valid IPv4 layouts.
#[cfg(target_arch = "aarch64")]
pub(crate) const IPV4_PAT_LUT: [(u16, u8); 256] = {
    let mut table: [(u16, u8); 256] = [(0u16, 0u8); 256];
    let mut l0: usize = 1;
    while l0 <= 3 {
        let mut l1: usize = 1;
        while l1 <= 3 {
            let mut l2: usize = 1;
            while l2 <= 3 {
                let mut l3: usize = 1;
                while l3 <= 3 {
                    let d0: usize = l0;
                    let d1: usize = l0 + 1 + l1;
                    let d2: usize = l0 + 1 + l1 + 1 + l2;
                    let ip_len: usize = l0 + l1 + l2 + l3 + 3;
                    let mut pat: u16 = (1u32 << d0) as u16;
                    pat |= (1u32 << d1) as u16;
                    pat |= (1u32 << d2) as u16;
                    pat |= (1u32 << ip_len) as u16;
                    let slot: u8 = ((l0 - 1) * 27 + (l1 - 1) * 9 + (l2 - 1) * 3 + (l3 - 1)) as u8;
                    let h: usize = ((pat as u32).wrapping_mul(IPV4_PAT_HASH_MAGIC) >> 24) as usize;
                    table[h] = (pat, slot);
                    l3 += 1;
                }
                l2 += 1;
            }
            l1 += 1;
        }
        l0 += 1;
    }
    table
};

/// 81-entry valid octet span table (`255 - min`) paired with `IPV4_MIN_81` for single-compare range validation.
#[cfg(target_arch = "aarch64")]
pub(crate) const IPV4_SPAN_81: [[u16; 8]; 81] = {
    let mut table: [[u16; 8]; 81] = [[0u16; 8]; 81];
    let spans: [u16; 3] = [255, 245, 155];
    let mut l0: usize = 0;
    while l0 < 3 {
        let mut l1: usize = 0;
        while l1 < 3 {
            let mut l2: usize = 0;
            while l2 < 3 {
                let mut l3: usize = 0;
                while l3 < 3 {
                    let slot: usize = l0 * 27 + l1 * 9 + l2 * 3 + l3;
                    table[slot][0] = spans[l0];
                    table[slot][1] = spans[l1];
                    table[slot][2] = spans[l2];
                    table[slot][3] = spans[l3];
                    table[slot][4] = spans[l0];
                    table[slot][5] = spans[l1];
                    table[slot][6] = spans[l2];
                    table[slot][7] = spans[l3];
                    l3 += 1;
                }
                l2 += 1;
            }
            l1 += 1;
        }
        l0 += 1;
    }
    table
};

/// 81-entry minimum valid octet value table (`0` for 1-digit, `10` for 2-digit, `100` for 3-digit) rejecting leading zeros branchlessly.
#[cfg(target_arch = "aarch64")]
pub(crate) const IPV4_MIN_81: [[u16; 8]; 81] = {
    let mut table: [[u16; 8]; 81] = [[0u16; 8]; 81];
    let mins: [u16; 3] = [0, 10, 100];
    let mut l0: usize = 0;
    while l0 < 3 {
        let mut l1: usize = 0;
        while l1 < 3 {
            let mut l2: usize = 0;
            while l2 < 3 {
                let mut l3: usize = 0;
                while l3 < 3 {
                    let slot: usize = l0 * 27 + l1 * 9 + l2 * 3 + l3;
                    table[slot][0] = mins[l0];
                    table[slot][1] = mins[l1];
                    table[slot][2] = mins[l2];
                    table[slot][3] = mins[l3];
                    table[slot][4] = mins[l0];
                    table[slot][5] = mins[l1];
                    table[slot][6] = mins[l2];
                    table[slot][7] = mins[l3];
                    l3 += 1;
                }
                l2 += 1;
            }
            l1 += 1;
        }
        l0 += 1;
    }
    table
};
