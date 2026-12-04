use super::*;

/// Compresses one 64-byte block using ARMv8 SHA-2 hardware instructions.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Mutable SHA-256 state vector.
/// - `&[u8; SHA256_BLOCK_LEN]` - Input 64-byte message block.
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

/// Executes one scalar SHA-256 compression round updating the 8-word working state.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Working state words `[a, b, c, d, e, f, g, h]`.
/// - `u32` - Sum `SHA256_K[i].wrapping_add(w[i])`.
#[inline(always)]
fn sha256_round_scalar(v: &mut [u32; 8], kw: u32) {
    let s1: u32 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
    let ch: u32 = (v[4] & v[5]) ^ ((!v[4]) & v[6]);
    let t1: u32 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(kw);
    let s0: u32 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
    let maj: u32 = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
    let next_e: u32 = v[3].wrapping_add(t1);
    let next_a: u32 = t1.wrapping_add(s0.wrapping_add(maj));
    v[7] = v[6];
    v[6] = v[5];
    v[5] = v[4];
    v[4] = next_e;
    v[3] = v[2];
    v[2] = v[1];
    v[1] = v[0];
    v[0] = next_a;
}

/// Compresses one 64-byte block using a rolling 16-word scalar SHA-256 fallback.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Mutable SHA-256 state vector.
/// - `&[u8; SHA256_BLOCK_LEN]` - Input 64-byte message block.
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

/// Compresses one 64-byte block into `state`, dispatching to hardware SHA-2 when available.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Mutable SHA-256 state vector.
/// - `&[u8; SHA256_BLOCK_LEN]` - Input 64-byte message block.
#[inline(always)]
fn sha256_compress(state: &mut [u32; 8], block: &[u8; SHA256_BLOCK_LEN]) {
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

/// Computes SHA-256 over `data` starting from a block-aligned `state` and `prefix_bytes`.
///
/// # Arguments
///
/// - `[u32; 8]` - Starting 8-word SHA-256 state.
/// - `u64` - Bytes already absorbed into `state`.
/// - `&[u8]` - Remaining message bytes.
///
/// # Returns
///
/// - `[u8; SHA256_DIGEST_LEN]` - 32-byte big-endian digest.
#[inline(always)]
fn sha256_oneshot_from_state(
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
    let mut out: [u8; SHA256_DIGEST_LEN] = [0u8; SHA256_DIGEST_LEN];
    let mut i: usize = 0;
    while i < 8 {
        let bytes: [u8; 4] = state[i].to_be_bytes();
        let off: usize = i * 4;
        out[off] = bytes[0];
        out[off + 1] = bytes[1];
        out[off + 2] = bytes[2];
        out[off + 3] = bytes[3];
        i += 1;
    }
    out
}

/// Precomputes the inner and outer SHA-256 midstates for an HS256 secret key.
///
/// # Arguments
///
/// - `&[u8]` - Raw secret key bytes.
///
/// # Returns
///
/// - `([u32; 8], [u32; 8])` - Precomputed `(inner_state, outer_state)` midstate pair.
#[inline(always)]
pub(crate) fn hmac_sha256_midstate(key: &[u8]) -> ([u32; 8], [u32; 8]) {
    let mut block: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
    if key.len() > SHA256_BLOCK_LEN {
        let digest: [u8; SHA256_DIGEST_LEN] = sha256_oneshot_from_state(SHA256_INIT_STATE, 0, key);
        block[..SHA256_DIGEST_LEN].copy_from_slice(&digest);
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut ipad: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
    let mut opad: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
    let mut i: usize = 0;
    while i < SHA256_BLOCK_LEN {
        ipad[i] = block[i] ^ HMAC_IPAD_BYTE;
        opad[i] = block[i] ^ HMAC_OPAD_BYTE;
        i += 1;
    }
    let mut inner_state: [u32; 8] = SHA256_INIT_STATE;
    sha256_compress(&mut inner_state, &ipad);
    let mut outer_state: [u32; 8] = SHA256_INIT_STATE;
    sha256_compress(&mut outer_state, &opad);
    (inner_state, outer_state)
}

/// Computes an HS256 tag directly onto the stack from precomputed inner/outer midstates.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `&[u8]` - Signing input (`header_b64.payload_b64`).
///
/// # Returns
///
/// - `[u8; SHA256_DIGEST_LEN]` - 32-byte HMAC-SHA256 digest.
#[inline(always)]
pub(crate) fn hmac_sha256_from_midstate(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    message: &[u8],
) -> [u8; SHA256_DIGEST_LEN] {
    let inner_digest: [u8; SHA256_DIGEST_LEN] =
        sha256_oneshot_from_state(*inner_state, SHA256_BLOCK_LEN as u64, message);
    let mut outer_block: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
    outer_block[..SHA256_DIGEST_LEN].copy_from_slice(&inner_digest);
    outer_block[SHA256_DIGEST_LEN..SHA256_BLOCK_LEN].copy_from_slice(&SHA256_OUTER_PAD_TAIL);
    let mut state: [u32; 8] = *outer_state;
    sha256_compress(&mut state, &outer_block);
    let mut out: [u8; SHA256_DIGEST_LEN] = [0u8; SHA256_DIGEST_LEN];
    let mut i: usize = 0;
    while i < 8 {
        let bytes: [u8; 4] = state[i].to_be_bytes();
        let off: usize = i * 4;
        out[off] = bytes[0];
        out[off + 1] = bytes[1];
        out[off + 2] = bytes[2];
        out[off + 3] = bytes[3];
        i += 1;
    }
    out
}

/// Compares two 32-byte HS256 tags in constant time.
///
/// # Arguments
///
/// - `&[u8; SHA256_DIGEST_LEN]` - Computed signature bytes.
/// - `&[u8; SHA256_DIGEST_LEN]` - Candidate signature bytes.
///
/// # Returns
///
/// - `bool` - `true` iff all 32 bytes match.
#[inline(never)]
pub(crate) fn constant_time_eq_32(
    a: &[u8; SHA256_DIGEST_LEN],
    b: &[u8; SHA256_DIGEST_LEN],
) -> bool {
    let a0: u64 = u64::from_ne_bytes([a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7]]);
    let b0: u64 = u64::from_ne_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
    let a1: u64 = u64::from_ne_bytes([a[8], a[9], a[10], a[11], a[12], a[13], a[14], a[15]]);
    let b1: u64 = u64::from_ne_bytes([b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]]);
    let a2: u64 = u64::from_ne_bytes([a[16], a[17], a[18], a[19], a[20], a[21], a[22], a[23]]);
    let b2: u64 = u64::from_ne_bytes([b[16], b[17], b[18], b[19], b[20], b[21], b[22], b[23]]);
    let a3: u64 = u64::from_ne_bytes([a[24], a[25], a[26], a[27], a[28], a[29], a[30], a[31]]);
    let b3: u64 = u64::from_ne_bytes([b[24], b[25], b[26], b[27], b[28], b[29], b[30], b[31]]);
    let diff: u64 = (a0 ^ b0) | (a1 ^ b1) | (a2 ^ b2) | (a3 ^ b3);
    black_box(diff) == 0
}

/// Decodes a 43-byte unpadded Base64URL HS256 signature directly into a stack `[u8; 32]`.
///
/// # Arguments
///
/// - `&[u8]` - Base64URL signature slice.
///
/// # Returns
///
/// - `Option<[u8; SHA256_DIGEST_LEN]>` - Decoded 32-byte tag or `None` if malformed.
#[inline(always)]
pub(crate) fn b64url_decode_sig_32(input: &[u8]) -> Option<[u8; SHA256_DIGEST_LEN]> {
    if input.len() != HS256_SIGNATURE_B64_LEN {
        return None;
    }
    let mut out: [u8; SHA256_DIGEST_LEN] = [0u8; SHA256_DIGEST_LEN];
    let mut bad: u8 = 0;
    let mut src: usize = 0;
    let mut dst: usize = 0;
    while src < 40 {
        let c0: u8 = B64URL_DECODE_TABLE[input[src] as usize];
        let c1: u8 = B64URL_DECODE_TABLE[input[src + 1] as usize];
        let c2: u8 = B64URL_DECODE_TABLE[input[src + 2] as usize];
        let c3: u8 = B64URL_DECODE_TABLE[input[src + 3] as usize];
        bad |= c0 | c1;
        bad |= c2 | c3;
        out[dst] = (c0 << 2) | (c1 >> 4);
        out[dst + 1] = (c1 << 4) | (c2 >> 2);
        out[dst + 2] = (c2 << 6) | c3;
        src += 4;
        dst += 3;
    }
    let c0: u8 = B64URL_DECODE_TABLE[input[40] as usize];
    let c1: u8 = B64URL_DECODE_TABLE[input[41] as usize];
    let c2: u8 = B64URL_DECODE_TABLE[input[42] as usize];
    bad |= c0 | c1;
    bad |= c2;
    if (bad & 0x80) != 0 || (c2 & 0x03) != 0 {
        return None;
    }
    out[30] = (c0 << 2) | (c1 >> 4);
    out[31] = (c1 << 4) | (c2 >> 2);
    Some(out)
}

/// Scans an unescaped JSON string literal starting after its opening quote.
///
/// # Arguments
///
/// - `&[u8]` - Full JSON payload bytes.
/// - `usize` - Starting index immediately after the opening `"`.
///
/// # Returns
///
/// - `Option<(&str, usize)>` - Borrowed string slice and index of closing `"`, or `None`.
#[inline(always)]
fn scan_plain_json_str(bytes: &[u8], start: usize) -> Option<(&str, usize)> {
    let mut idx: usize = start;
    let len: usize = bytes.len();
    while idx < len {
        let b: u8 = bytes[idx];
        if b == JSON_QUOTE {
            let s: &str = from_utf8(&bytes[start..idx]).ok()?;
            return Some((s, idx));
        }
        if b < JSON_CONTROL_LIMIT || b == JSON_BACKSLASH {
            return None;
        }
        idx += 1;
    }
    None
}

/// Scans a non-negative ASCII JSON integer starting at `start` up to `terminator`.
///
/// # Arguments
///
/// - `&[u8]` - Full JSON payload bytes.
/// - `usize` - Starting digit index.
/// - `u8` - Expected byte immediately following the integer.
///
/// # Returns
///
/// - `Option<(usize, usize)>` - Parsed integer value and index of `terminator`, or `None`.
#[inline(always)]
fn scan_json_usize(bytes: &[u8], start: usize, terminator: u8) -> Option<(usize, usize)> {
    let len: usize = bytes.len();
    if start >= len {
        return None;
    }
    let first: u8 = bytes[start];
    let d0: u8 = first.wrapping_sub(ASCII_DIGIT_ZERO);
    if d0 > 9 {
        return None;
    }
    let mut idx: usize = start + 1;
    if d0 == 0 {
        if idx < len && bytes[idx] == terminator {
            return Some((0, idx));
        }
        return None;
    }
    let mut val: usize = d0 as usize;
    while idx < len {
        let b: u8 = bytes[idx];
        if b == terminator {
            return Some((val, idx));
        }
        let d: u8 = b.wrapping_sub(ASCII_DIGIT_ZERO);
        if d > 9 {
            return None;
        }
        val = val.checked_mul(10)?.checked_add(d as usize)?;
        idx += 1;
    }
    None
}

/// Fast-parses canonical standard JWT claims (`{"sub":"...","iss":"...","exp":N,"iat":N,"nbf":N}`).
///
/// Returns `None` on any escaped string, whitespace, reordered keys, or extra fields so callers
/// seamlessly fall back to full `serde_json` deserialization.
///
/// # Arguments
///
/// - `&[u8]` - Decoded JSON payload bytes.
///
/// # Returns
///
/// - `Option<(&str, &str, usize, usize, usize)>` - `(sub, iss, exp, iat, nbf)` or `None`.
#[inline(always)]
pub(crate) fn parse_standard_claims_fast(
    bytes: &[u8],
) -> Option<(&str, &str, usize, usize, usize)> {
    if !bytes.starts_with(JSON_SUB_PREFIX) {
        return None;
    }
    let (sub, sub_end): (&str, usize) = scan_plain_json_str(bytes, JSON_SUB_PREFIX.len())?;
    let iss_prefix_start: usize = sub_end;
    if !bytes[iss_prefix_start..].starts_with(JSON_ISS_PREFIX) {
        return None;
    }
    let (iss, iss_end): (&str, usize) =
        scan_plain_json_str(bytes, iss_prefix_start + JSON_ISS_PREFIX.len())?;
    if !bytes[iss_end..].starts_with(JSON_EXP_PREFIX) {
        return None;
    }
    let (exp, exp_end): (usize, usize) =
        scan_json_usize(bytes, iss_end + JSON_EXP_PREFIX.len(), b',')?;
    if !bytes[exp_end..].starts_with(JSON_IAT_PREFIX) {
        return None;
    }
    let (iat, iat_end): (usize, usize) =
        scan_json_usize(bytes, exp_end + JSON_IAT_PREFIX.len(), b',')?;
    if !bytes[iat_end..].starts_with(JSON_NBF_PREFIX) {
        return None;
    }
    let (nbf, nbf_end): (usize, usize) =
        scan_json_usize(bytes, iat_end + JSON_NBF_PREFIX.len(), JSON_CLOSE_BRACE)?;
    if nbf_end + 1 != bytes.len() {
        return None;
    }
    Some((sub, iss, exp, iat, nbf))
}
