use super::*;

/// Executes one scalar SHA-256 round updating the 8-word working state in place.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Working state `[a, b, c, d, e, f, g, h]`.
/// - `u32` - Pre-summed `K[i] + W[i]` term.
#[inline(always)]
fn sha256_round_scalar(v: &mut [u32; 8], kw: u32) {
    let s1: u32 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
    let ch: u32 = (v[4] & v[5]) ^ ((!v[4]) & v[6]);
    let temp1: u32 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(kw);
    let s0: u32 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
    let maj: u32 = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
    let temp2: u32 = s0.wrapping_add(maj);
    v[7] = v[6];
    v[6] = v[5];
    v[5] = v[4];
    v[4] = v[3].wrapping_add(temp1);
    v[3] = v[2];
    v[2] = v[1];
    v[1] = v[0];
    v[0] = temp1.wrapping_add(temp2);
}

/// Compresses one 64-byte SHA-256 block using rolling-schedule scalar arithmetic.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Running SHA-256 state.
/// - `&[u8; 64]` - 64-byte input block.
#[inline]
fn sha256_compress_scalar(state: &mut [u32; 8], block: &[u8; 64]) {
    let mut w: [u32; 16] = [0u32; 16];
    let mut i: usize = 0;
    while i < 16 {
        let o: usize = i * 4;
        w[i] = u32::from_be_bytes([block[o], block[o + 1], block[o + 2], block[o + 3]]);
        i += 1;
    }
    let mut v: [u32; 8] = *state;
    let mut round: usize = 0;
    while round < 16 {
        sha256_round_scalar(&mut v, SHA256_K[round].wrapping_add(w[round]));
        round += 1;
    }
    while round < 64 {
        let mut lane: usize = 0;
        while lane < 16 {
            let w15: u32 = w[(lane + 1) & 15];
            let w2: u32 = w[(lane + 14) & 15];
            let s0: u32 = w15.rotate_right(7) ^ w15.rotate_right(18) ^ (w15 >> 3);
            let s1: u32 = w2.rotate_right(17) ^ w2.rotate_right(19) ^ (w2 >> 10);
            w[lane] = w[lane]
                .wrapping_add(s0)
                .wrapping_add(w[(lane + 9) & 15])
                .wrapping_add(s1);
            sha256_round_scalar(&mut v, SHA256_K[round + lane].wrapping_add(w[lane]));
            lane += 1;
        }
        round += 16;
    }
    let mut j: usize = 0;
    while j < 8 {
        state[j] = state[j].wrapping_add(v[j]);
        j += 1;
    }
}

/// Compresses one 64-byte SHA-256 block using ARMv8 hardware SHA-2 crypto instructions.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Running SHA-256 state.
/// - `&[u8; 64]` - 64-byte input block.
#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "sha2")]
unsafe fn sha256_compress_aarch64(state: &mut [u32; 8], block: &[u8; 64]) {
    unsafe {
        let abcd0: uint32x4_t = vld1q_u32(state.as_ptr());
        let efgh0: uint32x4_t = vld1q_u32(state.as_ptr().add(4));
        let mut abcd: uint32x4_t = abcd0;
        let mut efgh: uint32x4_t = efgh0;
        let bptr: *const u8 = block.as_ptr();
        let mut m0: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(bptr)));
        let mut m1: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(bptr.add(16))));
        let mut m2: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(bptr.add(32))));
        let mut m3: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(bptr.add(48))));
        let kptr: *const u32 = SHA256_K.as_ptr();
        let mut round: usize = 0;
        while round < 48 {
            let t0: uint32x4_t = vaddq_u32(m0, vld1q_u32(kptr.add(round)));
            let tmp0: uint32x4_t = abcd;
            abcd = vsha256hq_u32(abcd, efgh, t0);
            efgh = vsha256h2q_u32(efgh, tmp0, t0);
            m0 = vsha256su1q_u32(vsha256su0q_u32(m0, m1), m2, m3);
            let t1: uint32x4_t = vaddq_u32(m1, vld1q_u32(kptr.add(round + 4)));
            let tmp1: uint32x4_t = abcd;
            abcd = vsha256hq_u32(abcd, efgh, t1);
            efgh = vsha256h2q_u32(efgh, tmp1, t1);
            m1 = vsha256su1q_u32(vsha256su0q_u32(m1, m2), m3, m0);
            let t2: uint32x4_t = vaddq_u32(m2, vld1q_u32(kptr.add(round + 8)));
            let tmp2: uint32x4_t = abcd;
            abcd = vsha256hq_u32(abcd, efgh, t2);
            efgh = vsha256h2q_u32(efgh, tmp2, t2);
            m2 = vsha256su1q_u32(vsha256su0q_u32(m2, m3), m0, m1);
            let t3: uint32x4_t = vaddq_u32(m3, vld1q_u32(kptr.add(round + 12)));
            let tmp3: uint32x4_t = abcd;
            abcd = vsha256hq_u32(abcd, efgh, t3);
            efgh = vsha256h2q_u32(efgh, tmp3, t3);
            m3 = vsha256su1q_u32(vsha256su0q_u32(m3, m0), m1, m2);
            round += 16;
        }
        let t0: uint32x4_t = vaddq_u32(m0, vld1q_u32(kptr.add(48)));
        let tmp0: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, t0);
        efgh = vsha256h2q_u32(efgh, tmp0, t0);
        let t1: uint32x4_t = vaddq_u32(m1, vld1q_u32(kptr.add(52)));
        let tmp1: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, t1);
        efgh = vsha256h2q_u32(efgh, tmp1, t1);
        let t2: uint32x4_t = vaddq_u32(m2, vld1q_u32(kptr.add(56)));
        let tmp2: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, t2);
        efgh = vsha256h2q_u32(efgh, tmp2, t2);
        let t3: uint32x4_t = vaddq_u32(m3, vld1q_u32(kptr.add(60)));
        let tmp3: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, t3);
        efgh = vsha256h2q_u32(efgh, tmp3, t3);
        vst1q_u32(state.as_mut_ptr(), vaddq_u32(abcd0, abcd));
        vst1q_u32(state.as_mut_ptr().add(4), vaddq_u32(efgh0, efgh));
    }
}

/// Compresses one 64-byte SHA-256 block using hardware SHA-2 when available.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Running SHA-256 state.
/// - `&[u8; 64]` - 64-byte input block.
#[inline(always)]
pub(crate) fn sha256_compress(state: &mut [u32; 8], block: &[u8; 64]) {
    #[cfg(target_arch = "aarch64")]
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

/// Computes the raw 32-byte SHA-256 digest of a single byte slice.
///
/// # Arguments
///
/// - `&[u8]` - Input bytes to hash.
///
/// # Returns
///
/// - `[u8; DIGEST_RAW_BYTES]` - SHA-256 digest bytes.
fn sha256_digest_slice(data: &[u8]) -> [u8; DIGEST_RAW_BYTES] {
    let mut state: [u32; 8] = SHA256_IV;
    let (chunks, rem): (&[[u8; 64]], &[u8]) = data.as_chunks::<64>();
    for chunk in chunks {
        sha256_compress(&mut state, chunk);
    }
    let mut tail: [u8; 64] = [0u8; 64];
    let rem_len: usize = rem.len();
    tail[..rem_len].copy_from_slice(rem);
    tail[rem_len] = 0x80;
    if rem_len >= 56 {
        sha256_compress(&mut state, &tail);
        tail = [0u8; 64];
    }
    let bit_len: u64 = (data.len() as u64) * 8;
    tail[56..64].copy_from_slice(&bit_len.to_be_bytes());
    sha256_compress(&mut state, &tail);
    let mut out: [u8; DIGEST_RAW_BYTES] = [0u8; DIGEST_RAW_BYTES];
    let mut i: usize = 0;
    while i < 8 {
        out[i * 4..i * 4 + 4].copy_from_slice(&state[i].to_be_bytes());
        i += 1;
    }
    out
}

/// Precomputes the inner (`ipad`) and outer (`opad`) SHA-256 midstates for `key`.
///
/// # Arguments
///
/// - `&[u8]` - HMAC secret key bytes.
///
/// # Returns
///
/// - `([u32; 8], [u32; 8])` - `(inner_state, outer_state)` after compressing the 64-byte pad blocks.
pub(crate) fn hmac_sha256_key_states(key: &[u8]) -> ([u32; 8], [u32; 8]) {
    let mut key_block: [u8; 64] = [0u8; 64];
    if key.len() > 64 {
        let hashed: [u8; DIGEST_RAW_BYTES] = sha256_digest_slice(key);
        key_block[..DIGEST_RAW_BYTES].copy_from_slice(&hashed);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }
    let mut ipad: [u8; 64] = [0u8; 64];
    let mut opad: [u8; 64] = [0u8; 64];
    let mut i: usize = 0;
    while i < 64 {
        ipad[i] = key_block[i] ^ 0x36;
        opad[i] = key_block[i] ^ 0x5c;
        i += 1;
    }
    let mut inner_state: [u32; 8] = SHA256_IV;
    let mut outer_state: [u32; 8] = SHA256_IV;
    sha256_compress(&mut inner_state, &ipad);
    sha256_compress(&mut outer_state, &opad);
    (inner_state, outer_state)
}

/// Computes HMAC-SHA256 over `part1 || part2` from precomputed key midstates.
///
/// # Arguments
///
/// - `[u32; 8]` - Precomputed inner pad midstate.
/// - `[u32; 8]` - Precomputed outer pad midstate.
/// - `&[u8]` - First message slice (`"{timestamp}."`).
/// - `&[u8]` - Second message slice (webhook payload).
///
/// # Returns
///
/// - `[u8; DIGEST_RAW_BYTES]` - Raw 32-byte HMAC-SHA256 digest.
#[inline]
pub(crate) fn hmac_sha256_two_parts(
    mut inner: [u32; 8],
    mut outer: [u32; 8],
    part1: &[u8],
    part2: &[u8],
) -> [u8; DIGEST_RAW_BYTES] {
    let mut buf: [u8; 64] = [0u8; 64];
    let mut buf_len: usize = 0;
    for slice in [part1, part2] {
        let mut rest: &[u8] = slice;
        if buf_len > 0 {
            let need: usize = 64 - buf_len;
            if rest.len() >= need {
                buf[buf_len..64].copy_from_slice(&rest[..need]);
                sha256_compress(&mut inner, &buf);
                buf_len = 0;
                rest = &rest[need..];
            } else {
                buf[buf_len..buf_len + rest.len()].copy_from_slice(rest);
                buf_len += rest.len();
                continue;
            }
        }
        let (chunks, tail): (&[[u8; 64]], &[u8]) = rest.as_chunks::<64>();
        for chunk in chunks {
            sha256_compress(&mut inner, chunk);
        }
        if !tail.is_empty() {
            buf[..tail.len()].copy_from_slice(tail);
            buf_len = tail.len();
        }
    }
    buf[buf_len] = 0x80;
    if buf_len >= 56 {
        buf[buf_len + 1..64].fill(0);
        sha256_compress(&mut inner, &buf);
        buf[..56].fill(0);
    } else {
        buf[buf_len + 1..56].fill(0);
    }
    let total_bits: u64 = ((64 + part1.len() + part2.len()) as u64) * 8;
    buf[56..64].copy_from_slice(&total_bits.to_be_bytes());
    sha256_compress(&mut inner, &buf);
    let mut outer_block: [u8; 64] = [0u8; 64];
    let mut i: usize = 0;
    while i < 8 {
        outer_block[i * 4..i * 4 + 4].copy_from_slice(&inner[i].to_be_bytes());
        i += 1;
    }
    outer_block[32..64].copy_from_slice(&SHA256_OUTER_PAD_TAIL);
    sha256_compress(&mut outer, &outer_block);
    let mut digest: [u8; DIGEST_RAW_BYTES] = [0u8; DIGEST_RAW_BYTES];
    let mut j: usize = 0;
    while j < 8 {
        digest[j * 4..j * 4 + 4].copy_from_slice(&outer[j].to_be_bytes());
        j += 1;
    }
    digest
}

/// Encodes a 32-byte digest into 64 lowercase ASCII hex bytes using a 2-byte pair table.
///
/// # Arguments
///
/// - `&[u8; DIGEST_RAW_BYTES]` - Raw 32-byte digest.
///
/// # Returns
///
/// - `[u8; DIGEST_HEX_CHARS]` - Lowercase ASCII hexadecimal bytes.
#[inline(always)]
pub(crate) fn encode_hex_32(digest: &[u8; DIGEST_RAW_BYTES]) -> [u8; DIGEST_HEX_CHARS] {
    let mut out: [u8; DIGEST_HEX_CHARS] = [0u8; DIGEST_HEX_CHARS];
    let mut i: usize = 0;
    while i < DIGEST_RAW_BYTES {
        let p: usize = (digest[i] as usize) * 2;
        out[i * 2] = HEX_LOWER_PAIRS[p];
        out[i * 2 + 1] = HEX_LOWER_PAIRS[p + 1];
        i += 1;
    }
    out
}

/// Parses a signed base-10 `i64` from ASCII bytes without generic parser overhead.
///
/// # Arguments
///
/// - `&[u8]` - Non-empty signed decimal ASCII slice.
///
/// # Returns
///
/// - `Option<i64>` - Parsed signed integer or `None` on syntax/overflow error.
#[inline(always)]
pub(crate) fn parse_i64_ascii(bytes: &[u8]) -> Option<i64> {
    if bytes.is_empty() {
        return None;
    }
    let (negative, digits): (bool, &[u8]) = if bytes[0] == ASCII_MINUS {
        (true, &bytes[1..])
    } else if bytes[0] == b'+' {
        (false, &bytes[1..])
    } else {
        (false, bytes)
    };
    if digits.is_empty() {
        return None;
    }
    let mut acc: u64 = 0;
    for &b in digits {
        let d: u8 = b.wrapping_sub(ASCII_ZERO);
        if d > 9 {
            return None;
        }
        acc = acc.checked_mul(10)?.checked_add(u64::from(d))?;
    }
    if negative {
        if acc == (i64::MAX as u64) + 1 {
            return Some(i64::MIN);
        }
        if acc > i64::MAX as u64 {
            return None;
        }
        Some(-(acc as i64))
    } else {
        i64::try_from(acc).ok()
    }
}
