use super::*;

/// Computes a 128-bit product of `lhs` and `rhs` folded by XORing high and low 64-bit halves.
///
/// # Arguments
///
/// - `u64` - Left 64-bit multiplicand.
/// - `u64` - Right 64-bit multiplicand.
///
/// # Returns
///
/// - `u64` - Folded 64-bit mixed value with full bit avalanche.
#[inline(always)]
pub(crate) fn folded_mul(lhs: u64, rhs: u64) -> u64 {
    let product: u128 = (lhs as u128).wrapping_mul(rhs as u128);
    (product as u64) ^ ((product >> 64) as u64)
}

/// Reads an unaligned little-endian `u64` from the start of an 8-byte window.
///
/// # Arguments
///
/// - `&[u8]` - Slice containing at least 8 bytes.
///
/// # Returns
///
/// - `u64` - Little-endian 64-bit integer.
#[inline(always)]
fn read_u64_le(bytes: &[u8]) -> u64 {
    u64::from_le_bytes([
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
    ])
}

/// Reads an unaligned little-endian `u32` from the start of a 4-byte window.
///
/// # Arguments
///
/// - `&[u8]` - Slice containing at least 4 bytes.
///
/// # Returns
///
/// - `u64` - Zero-extended little-endian 32-bit integer.
#[inline(always)]
fn read_u32_le(bytes: &[u8]) -> u64 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as u64
}

/// Hashes an arbitrary byte slice into a high-avalanche 64-bit digest.
///
/// # Arguments
///
/// - `u64` - Initial hash state seed.
/// - `&[u8]` - Byte slice to hash.
///
/// # Returns
///
/// - `u64` - Finalized 64-bit hash value.
#[inline(always)]
pub(crate) fn hash_bytes(seed: u64, input: &[u8]) -> u64 {
    let len: usize = input.len();
    let mut state: u64 = seed ^ folded_mul(seed ^ HASH_SECRET_0, HASH_SECRET_1);
    let (a, b): (u64, u64) = if len <= 16 {
        if len >= 4 {
            let head: u64 = read_u32_le(input);
            let tail: u64 = read_u32_le(&input[len - 4..]);
            let delta: usize = (len >> 3) << 2;
            let mid_head: u64 = read_u32_le(&input[delta..]);
            let mid_tail: u64 = read_u32_le(&input[len - 4 - delta..]);
            ((head << 32) | mid_tail, (tail << 32) | mid_head)
        } else if len > 0 {
            let v: u64 = ((input[0] as u64) << 45)
                | ((input[len >> 1] as u64) << 24)
                | (input[len - 1] as u64);
            (v, 0)
        } else {
            (0, 0)
        }
    } else {
        let mut cursor: &[u8] = input;
        if cursor.len() > 32 {
            let mut lane1: u64 = state;
            let mut lane2: u64 = state;
            while cursor.len() > 32 {
                state = folded_mul(
                    read_u64_le(cursor) ^ HASH_SECRET_0,
                    read_u64_le(&cursor[8..]) ^ state,
                );
                lane1 = folded_mul(
                    read_u64_le(&cursor[16..]) ^ HASH_SECRET_1,
                    read_u64_le(&cursor[24..]) ^ lane1,
                );
                lane2 = lane2.wrapping_add(state ^ lane1);
                cursor = &cursor[32..];
            }
            state ^= lane1 ^ lane2;
        }
        while cursor.len() > 16 {
            state = folded_mul(
                read_u64_le(cursor) ^ HASH_SECRET_0,
                read_u64_le(&cursor[8..]) ^ state,
            );
            cursor = &cursor[16..];
        }
        (
            read_u64_le(&input[len - 16..]),
            read_u64_le(&input[len - 8..]),
        )
    };
    let mixed_a: u64 = a ^ HASH_SECRET_1;
    let mixed_b: u64 = b ^ state;
    let full: u128 = (mixed_a as u128).wrapping_mul(mixed_b as u128);
    folded_mul(
        (full as u64) ^ HASH_SECRET_0 ^ (len as u64),
        ((full >> 64) as u64) ^ HASH_SECRET_2,
    )
}
