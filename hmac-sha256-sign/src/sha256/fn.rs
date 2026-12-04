use super::*;

/// Compresses one 64-byte block using ARMv8 SHA-2 hardware instructions.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Mutable SHA-256 state vector.
/// - `&[u8; SHA256_BLOCK_LEN]` - Input message block.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[target_feature(enable = "sha2")]
unsafe fn sha256_compress_aarch64(state: &mut [u32; 8], block: &[u8; SHA256_BLOCK_LEN]) {
    unsafe {
        let abcd_init: uint32x4_t = vld1q_u32(state.as_ptr());
        let efgh_init: uint32x4_t = vld1q_u32(state.as_ptr().add(4));
        let mut abcd: uint32x4_t = abcd_init;
        let mut efgh: uint32x4_t = efgh_init;
        let ptr: *const u8 = block.as_ptr();
        let mut m0: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr)));
        let mut m1: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(16))));
        let mut m2: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(32))));
        let mut m3: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(48))));
        let k_ptr: *const u32 = SHA256_K.as_ptr();
        let mut round_group: usize = 0;
        while round_group < 48 {
            let k0: uint32x4_t = vld1q_u32(k_ptr.add(round_group));
            let wk0: uint32x4_t = vaddq_u32(m0, k0);
            let t0: uint32x4_t = abcd;
            abcd = vsha256hq_u32(abcd, efgh, wk0);
            efgh = vsha256h2q_u32(efgh, t0, wk0);
            m0 = vsha256su1q_u32(vsha256su0q_u32(m0, m1), m2, m3);
            let k1: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 4));
            let wk1: uint32x4_t = vaddq_u32(m1, k1);
            let t1: uint32x4_t = abcd;
            abcd = vsha256hq_u32(abcd, efgh, wk1);
            efgh = vsha256h2q_u32(efgh, t1, wk1);
            m1 = vsha256su1q_u32(vsha256su0q_u32(m1, m2), m3, m0);
            let k2: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 8));
            let wk2: uint32x4_t = vaddq_u32(m2, k2);
            let t2: uint32x4_t = abcd;
            abcd = vsha256hq_u32(abcd, efgh, wk2);
            efgh = vsha256h2q_u32(efgh, t2, wk2);
            m2 = vsha256su1q_u32(vsha256su0q_u32(m2, m3), m0, m1);
            let k3: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 12));
            let wk3: uint32x4_t = vaddq_u32(m3, k3);
            let t3: uint32x4_t = abcd;
            abcd = vsha256hq_u32(abcd, efgh, wk3);
            efgh = vsha256h2q_u32(efgh, t3, wk3);
            m3 = vsha256su1q_u32(vsha256su0q_u32(m3, m0), m1, m2);
            round_group += 16;
        }
        let k12: uint32x4_t = vld1q_u32(k_ptr.add(48));
        let wk12: uint32x4_t = vaddq_u32(m0, k12);
        let t12: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, wk12);
        efgh = vsha256h2q_u32(efgh, t12, wk12);
        let k13: uint32x4_t = vld1q_u32(k_ptr.add(52));
        let wk13: uint32x4_t = vaddq_u32(m1, k13);
        let t13: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, wk13);
        efgh = vsha256h2q_u32(efgh, t13, wk13);
        let k14: uint32x4_t = vld1q_u32(k_ptr.add(56));
        let wk14: uint32x4_t = vaddq_u32(m2, k14);
        let t14: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, wk14);
        efgh = vsha256h2q_u32(efgh, t14, wk14);
        let k15: uint32x4_t = vld1q_u32(k_ptr.add(60));
        let wk15: uint32x4_t = vaddq_u32(m3, k15);
        let t15: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, wk15);
        efgh = vsha256h2q_u32(efgh, t15, wk15);
        abcd = vaddq_u32(abcd, abcd_init);
        efgh = vaddq_u32(efgh, efgh_init);
        vst1q_u32(state.as_mut_ptr(), abcd);
        vst1q_u32(state.as_mut_ptr().add(4), efgh);
    }
}

/// Executes one scalar SHA-256 compression round rotating the 8 working state words in place.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Working variables `[a, b, c, d, e, f, g, h]`.
/// - `u32` - Sum `SHA256_K[i].wrapping_add(w[i])`.
#[inline(always)]
fn sha256_round_scalar(v: &mut [u32; 8], kw: u32) {
    let s1: u32 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
    let ch: u32 = (v[4] & v[5]) ^ ((!v[4]) & v[6]);
    let t1: u32 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(kw);
    let s0: u32 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
    let maj: u32 = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
    let t2: u32 = s0.wrapping_add(maj);
    let next_e: u32 = v[3].wrapping_add(t1);
    let next_a: u32 = t1.wrapping_add(t2);
    v[7] = v[6];
    v[6] = v[5];
    v[5] = v[4];
    v[4] = next_e;
    v[3] = v[2];
    v[2] = v[1];
    v[1] = v[0];
    v[0] = next_a;
}

/// Compresses one 64-byte block using a rolling 16-word schedule scalar fallback.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Mutable SHA-256 state vector.
/// - `&[u8; SHA256_BLOCK_LEN]` - Input message block.
#[inline(always)]
fn sha256_compress_scalar(state: &mut [u32; 8], block: &[u8; SHA256_BLOCK_LEN]) {
    let mut w: [u32; 16] = [0u32; 16];
    let mut i: usize = 0;
    while i < 16 {
        let j: usize = i * 4;
        w[i] = u32::from_be_bytes([block[j], block[j + 1], block[j + 2], block[j + 3]]);
        i += 1;
    }
    let mut v: [u32; 8] = *state;
    let mut base: usize = 0;
    while base < 64 {
        if base > 0 {
            let mut k: usize = 0;
            while k < 16 {
                let w15: u32 = w[(k + 1) & 15];
                let w2: u32 = w[(k + 14) & 15];
                let s0: u32 = w15.rotate_right(7) ^ w15.rotate_right(18) ^ (w15 >> 3);
                let s1: u32 = w2.rotate_right(17) ^ w2.rotate_right(19) ^ (w2 >> 10);
                w[k] = w[k]
                    .wrapping_add(s0)
                    .wrapping_add(w[(k + 9) & 15])
                    .wrapping_add(s1);
                k += 1;
            }
        }
        let mut r: usize = 0;
        while r < 16 {
            let idx: usize = base + r;
            sha256_round_scalar(&mut v, SHA256_K[idx].wrapping_add(w[r]));
            sha256_round_scalar(&mut v, SHA256_K[idx + 1].wrapping_add(w[r + 1]));
            sha256_round_scalar(&mut v, SHA256_K[idx + 2].wrapping_add(w[r + 2]));
            sha256_round_scalar(&mut v, SHA256_K[idx + 3].wrapping_add(w[r + 3]));
            r += 4;
        }
        base += 16;
    }
    let mut s: usize = 0;
    while s < 8 {
        state[s] = state[s].wrapping_add(v[s]);
        s += 1;
    }
}

/// Compresses one 64-byte block into the 8-word SHA-256 state.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Mutable SHA-256 state vector.
/// - `&[u8; SHA256_BLOCK_LEN]` - Input message block.
#[inline(always)]
pub(crate) fn sha256_compress(state: &mut [u32; 8], block: &[u8; SHA256_BLOCK_LEN]) {
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    {
        if is_aarch64_feature_detected!("sha2") {
            unsafe {
                sha256_compress_aarch64(state, block);
            }
            return;
        }
    }
    sha256_compress_scalar(state, block);
}

/// Serializes an 8-word SHA-256 state vector into a 32-byte big-endian digest array.
///
/// # Arguments
///
/// - `&[u32; 8]` - Final SHA-256 state vector.
///
/// # Returns
///
/// - `[u8; SHA256_DIGEST_LEN]` - 32-byte big-endian digest.
#[inline(always)]
pub(crate) fn sha256_state_to_bytes(state: &[u32; 8]) -> [u8; SHA256_DIGEST_LEN] {
    let mut out: [u8; SHA256_DIGEST_LEN] = [0u8; SHA256_DIGEST_LEN];
    let mut i: usize = 0;
    while i < 8 {
        let b: [u8; 4] = state[i].to_be_bytes();
        let off: usize = i * 4;
        out[off] = b[0];
        out[off + 1] = b[1];
        out[off + 2] = b[2];
        out[off + 3] = b[3];
        i += 1;
    }
    out
}

/// Computes SHA-256 over `data` starting from `state` with `prefix_bytes` already hashed.
///
/// # Arguments
///
/// - `[u32; 8]` - Initial or precomputed SHA-256 state vector.
/// - `u64` - Number of bytes already compressed into `state` (multiple of 64).
/// - `&[u8]` - Input byte slice to absorb and finalize.
///
/// # Returns
///
/// - `[u8; SHA256_DIGEST_LEN]` - 32-byte SHA-256 digest.
#[inline(always)]
pub(crate) fn sha256_oneshot_from_state(
    mut state: [u32; 8],
    prefix_bytes: u64,
    data: &[u8],
) -> [u8; SHA256_DIGEST_LEN] {
    let total_bytes: u64 = prefix_bytes.wrapping_add(data.len() as u64);
    let (chunks, rem): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) = data.as_chunks::<SHA256_BLOCK_LEN>();
    for block in chunks {
        sha256_compress(&mut state, block);
    }
    let mut buf: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
    buf[..rem.len()].copy_from_slice(rem);
    buf[rem.len()] = 0x80;
    if rem.len() >= 56 {
        sha256_compress(&mut state, &buf);
        buf = [0u8; SHA256_BLOCK_LEN];
    }
    let bit_len: u64 = total_bytes.wrapping_mul(8);
    buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
    sha256_compress(&mut state, &buf);
    sha256_state_to_bytes(&state)
}

/// Computes the one-shot FIPS 180-4 SHA-256 digest of `data`.
///
/// # Arguments
///
/// - `&[u8]` - Input byte slice.
///
/// # Returns
///
/// - `[u8; SHA256_DIGEST_LEN]` - 32-byte SHA-256 digest.
#[inline]
pub fn sha256(data: &[u8]) -> [u8; SHA256_DIGEST_LEN] {
    sha256_oneshot_from_state(SHA256_INIT_STATE, 0, data)
}

/// Performs constant-time byte-slice equality comparison without early exit on mismatches.
///
/// # Arguments
///
/// - `&[u8]` - First slice.
/// - `&[u8]` - Second slice.
///
/// # Returns
///
/// - `bool` - `true` iff both slices have identical length and contents.
#[inline(never)]
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff64: u64 = 0;
    let (a_chunks, a_rem): (&[[u8; 8]], &[u8]) = a.as_chunks::<8>();
    let (b_chunks, b_rem): (&[[u8; 8]], &[u8]) = b.as_chunks::<8>();
    for (ac, bc) in a_chunks.iter().zip(b_chunks.iter()) {
        diff64 |= u64::from_ne_bytes(*ac) ^ u64::from_ne_bytes(*bc);
    }
    let mut diff8: u8 = 0;
    for (&x, &y) in a_rem.iter().zip(b_rem.iter()) {
        diff8 |= x ^ y;
    }
    black_box(diff64 | u64::from(diff8)) == 0
}

/// Encodes a byte slice as lowercase hexadecimal text.
///
/// # Arguments
///
/// - `&[u8]` - Raw input bytes.
///
/// # Returns
///
/// - `String` - Lowercase hex string of length `2 * bytes.len()`.
pub fn hex_encode(bytes: &[u8]) -> String {
    let out_len: usize = bytes.len() * 2;
    let mut out: Vec<u8> = Vec::with_capacity(out_len);
    let dst: *mut u8 = out.as_mut_ptr();
    let mut offset: usize = 0;
    for &b in bytes {
        let pair: [u8; 2] = HEX_LOWER_PAIRS[b as usize];
        unsafe {
            *dst.add(offset) = pair[0];
            *dst.add(offset + 1) = pair[1];
        }
        offset += 2;
    }
    unsafe {
        out.set_len(out_len);
        String::from_utf8_unchecked(out)
    }
}

/// Decodes a hexadecimal string into bytes (case-insensitive).
///
/// # Arguments
///
/// - `&str` - Hex string with even length.
///
/// # Returns
///
/// - `Option<Vec<u8>>` - Decoded bytes or `None` on odd length or invalid hex digit.
pub fn hex_decode(input: &str) -> Option<Vec<u8>> {
    let bytes: &[u8] = input.as_bytes();
    if !bytes.len().is_multiple_of(2) {
        return None;
    }
    let out_len: usize = bytes.len() / 2;
    let mut out: Vec<u8> = Vec::with_capacity(out_len);
    let mut i: usize = 0;
    while i < bytes.len() {
        let hi: u8 = HEX_DECODE[bytes[i] as usize];
        let lo: u8 = HEX_DECODE[bytes[i + 1] as usize];
        if (hi | lo) == 0xff {
            return None;
        }
        out.push((hi << 4) | lo);
        i += 2;
    }
    Some(out)
}
