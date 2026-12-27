use super::*;

/// Computes a 128-bit folded multiplication mix (`(a * b) ^ ((a * b) >> 64)`).
///
/// # Arguments
///
/// - `u64` - First 64-bit word.
/// - `u64` - Second 64-bit word.
///
/// # Returns
///
/// - `u64` - Folded 64-bit mixed output.
#[inline(always)]
pub(crate) fn wymix(a: u64, b: u64) -> u64 {
    let prod: u128 = (a as u128).wrapping_mul(b as u128);
    (prod as u64) ^ ((prod >> 64) as u64)
}

/// Reads an unaligned little-endian `u64` from `ptr`.
///
/// # Arguments
///
/// - `*const u8` - Pointer to at least 8 valid bytes.
///
/// # Returns
///
/// - `u64` - Little-endian 64-bit word.
#[inline(always)]
pub(crate) unsafe fn read_u64_le(ptr: *const u8) -> u64 {
    u64::from_le(unsafe { ptr.cast::<u64>().read_unaligned() })
}

/// Reads an unaligned little-endian `u32` from `ptr` zero-extended to `u64`.
///
/// # Arguments
///
/// - `*const u8` - Pointer to at least 4 valid bytes.
///
/// # Returns
///
/// - `u64` - Zero-extended 32-bit word.
#[inline(always)]
pub(crate) unsafe fn read_u32_le(ptr: *const u8) -> u64 {
    u32::from_le(unsafe { ptr.cast::<u32>().read_unaligned() }) as u64
}

/// Applies one FIPS-197 AES encryption round (`MixColumns(ShiftRows(SubBytes(state))) ^ key`) in portable scalar math.
///
/// # Arguments
///
/// - `[u8; 16]` - 16-byte input state block.
/// - `[u8; 16]` - 16-byte post-MixColumns round key XORed onto the output.
///
/// # Returns
///
/// - `[u8; 16]` - Bit-exact FIPS-197 AES round output matching ARMv8 `aese+aesmc` and x86_64 `aesenc`.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "aes")))]
#[cfg(not(all(target_arch = "x86_64", target_feature = "aes")))]
#[inline]
fn aes_enc_round_scalar(state: [u8; 16], key: [u8; 16]) -> [u8; 16] {
    let sb: [u8; 16] = [
        AES_SBOX[state[0] as usize],
        AES_SBOX[state[5] as usize],
        AES_SBOX[state[10] as usize],
        AES_SBOX[state[15] as usize],
        AES_SBOX[state[4] as usize],
        AES_SBOX[state[9] as usize],
        AES_SBOX[state[14] as usize],
        AES_SBOX[state[3] as usize],
        AES_SBOX[state[8] as usize],
        AES_SBOX[state[13] as usize],
        AES_SBOX[state[2] as usize],
        AES_SBOX[state[7] as usize],
        AES_SBOX[state[12] as usize],
        AES_SBOX[state[1] as usize],
        AES_SBOX[state[6] as usize],
        AES_SBOX[state[11] as usize],
    ];
    let mut out: [u8; 16] = [0u8; 16];
    let mut c: usize = 0;
    while c < 4 {
        let base: usize = c * 4;
        let s0: u8 = sb[base];
        let s1: u8 = sb[base + 1];
        let s2: u8 = sb[base + 2];
        let s3: u8 = sb[base + 3];
        let t: u8 = s0 ^ s1 ^ s2 ^ s3;
        let x01: u8 = s0 ^ s1;
        let x12: u8 = s1 ^ s2;
        let x23: u8 = s2 ^ s3;
        let x30: u8 = s3 ^ s0;
        let m01: u8 = (x01 << 1) ^ (0x1b & 0u8.wrapping_sub(x01 >> 7));
        let m12: u8 = (x12 << 1) ^ (0x1b & 0u8.wrapping_sub(x12 >> 7));
        let m23: u8 = (x23 << 1) ^ (0x1b & 0u8.wrapping_sub(x23 >> 7));
        let m30: u8 = (x30 << 1) ^ (0x1b & 0u8.wrapping_sub(x30 >> 7));
        out[base] = s0 ^ t ^ m01 ^ key[base];
        out[base + 1] = s1 ^ t ^ m12 ^ key[base + 1];
        out[base + 2] = s2 ^ t ^ m23 ^ key[base + 2];
        out[base + 3] = s3 ^ t ^ m30 ^ key[base + 3];
        c += 1;
    }
    out
}

/// Computes a bit-exact 64-bit FIPS-197 AES-mixed digest for `17..=32`-byte keys in portable scalar math.
///
/// # Arguments
///
/// - `&[u8]` - Input byte slice with length in `17..=32`.
/// - `u64` - Seed mixed into the upper 64 bits of the first round key.
///
/// # Returns
///
/// - `u64` - 64-bit digest matching hardware ARMv8 `aes` and x86_64 `aes` bit-for-bit.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "aes")))]
#[cfg(not(all(target_arch = "x86_64", target_feature = "aes")))]
#[inline]
fn hash_aes_17_32_scalar(bytes: &[u8], seed: u64) -> u64 {
    let len: usize = bytes.len();
    let mut lo: [u8; 16] = unsafe { bytes.as_ptr().cast::<[u8; 16]>().read_unaligned() };
    let mut hi: [u8; 16] = unsafe {
        bytes
            .as_ptr()
            .add(len - 16)
            .cast::<[u8; 16]>()
            .read_unaligned()
    };
    let len_le: [u8; 8] = (len as u64).to_le_bytes();
    let seed_le: [u8; 8] = seed.to_le_bytes();
    let mut i: usize = 0;
    while i < 8 {
        lo[i] ^= AES_HASH_KEY0[i] ^ len_le[i];
        lo[i + 8] ^= AES_HASH_KEY0[i + 8] ^ seed_le[i];
        hi[i] ^= AES_HASH_KEY1[i];
        hi[i + 8] ^= AES_HASH_KEY1[i + 8];
        i += 1;
    }
    let a: [u8; 16] = aes_enc_round_scalar(lo, [0u8; 16]);
    let b: [u8; 16] = aes_enc_round_scalar(hi, [0u8; 16]);
    let mut ab: [u8; 16] = [0u8; 16];
    let mut j: usize = 0;
    while j < 16 {
        ab[j] = a[j] ^ b[j];
        j += 1;
    }
    let out: [u8; 16] = aes_enc_round_scalar(ab, [0u8; 16]);
    u64::from_le_bytes([
        out[0], out[1], out[2], out[3], out[4], out[5], out[6], out[7],
    ])
}

/// Computes a 64-bit hardware ARMv8 `aes` digest for `17..=32`-byte keys.
///
/// # Arguments
///
/// - `&[u8]` - Input byte slice with length in `17..=32`.
/// - `u64` - Seed mixed into the upper 64 bits of the first round key.
///
/// # Returns
///
/// - `u64` - 64-bit digest.
#[cfg(target_arch = "aarch64")]
#[cfg(any(target_feature = "aes", target_os = "macos"))]
#[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
#[inline]
unsafe fn hash_aes_17_32_aarch64(bytes: &[u8], seed: u64) -> u64 {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    unsafe {
        let key0: uint64x2_t = vld1q_u64(AES_HASH_KEY0.as_ptr().cast::<u64>());
        let key1: uint8x16_t = vld1q_u8(AES_HASH_KEY1.as_ptr());
        let salt: uint64x2_t = vsetq_lane_u64(seed, vdupq_n_u64(len as u64), 1);
        let rk0: uint8x16_t = vreinterpretq_u8_u64(veorq_u64(key0, salt));
        let a: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(ptr), rk0));
        let b: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(ptr.add(len - 16)), key1));
        let out: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a, b)));
        vgetq_lane_u64(out, 0)
    }
}

/// Computes a 64-bit hardware x86_64 `aes` digest for `17..=32`-byte keys.
///
/// # Arguments
///
/// - `&[u8]` - Input byte slice with length in `17..=32`.
/// - `u64` - Seed mixed into the upper 64 bits of the first round key.
///
/// # Returns
///
/// - `u64` - 64-bit digest.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "aes", not(debug_assertions)))]
#[target_feature(enable = "aes")]
#[inline]
unsafe fn hash_aes_17_32_x86(bytes: &[u8], seed: u64) -> u64 {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    unsafe {
        let zero: __m128i = _mm_setzero_si128();
        let key0: __m128i = _mm_loadu_si128(AES_HASH_KEY0.as_ptr().cast::<__m128i>());
        let key1: __m128i = _mm_loadu_si128(AES_HASH_KEY1.as_ptr().cast::<__m128i>());
        let salt: __m128i = _mm_set_epi64x(seed as i64, len as i64);
        let rk0: __m128i = _mm_xor_si128(key0, salt);
        let a: __m128i = _mm_aesenc_si128(
            _mm_xor_si128(_mm_loadu_si128(ptr.cast::<__m128i>()), rk0),
            zero,
        );
        let b: __m128i = _mm_aesenc_si128(
            _mm_xor_si128(_mm_loadu_si128(ptr.add(len - 16).cast::<__m128i>()), key1),
            zero,
        );
        let out: __m128i = _mm_aesenc_si128(_mm_xor_si128(a, b), zero);
        _mm_cvtsi128_si64(out) as u64
    }
}

/// Returns whether x86_64 AES-NI is available at runtime in non-debug builds without compile-time `+aes`.
///
/// # Returns
///
/// - `bool` - `true` when AES-NI instructions can be executed.
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "aes"))]
#[cfg(not(debug_assertions))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) fn has_x86_aes() -> bool {
    is_x86_feature_detected!("aes")
}

/// Computes a bit-exact 64-bit AES-mixed digest for `17..=32`-byte keys across ARMv8 `aes`, x86_64 `aes`, and scalar targets.
///
/// # Arguments
///
/// - `&[u8]` - Input byte slice with length in `17..=32`.
/// - `u64` - Seed mixed into the first round key.
///
/// # Returns
///
/// - `u64` - 64-bit digest.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) fn hash_aes_17_32(bytes: &[u8], seed: u64) -> u64 {
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    {
        unsafe { hash_aes_17_32_aarch64(bytes, seed) }
    }
    #[cfg(all(target_arch = "x86_64", target_feature = "aes"))]
    {
        unsafe { hash_aes_17_32_x86(bytes, seed) }
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    #[cfg(not(all(target_arch = "aarch64", target_feature = "aes")))]
    #[cfg(not(all(target_arch = "x86_64", target_feature = "aes")))]
    {
        #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
        if has_x86_aes() {
            return unsafe { hash_aes_17_32_x86(bytes, seed) };
        }
        hash_aes_17_32_scalar(bytes, seed)
    }
}

/// Appends `vcount` consecutive seeded ARMv8 `aes` digests (`seeds = 1..=vcount`) for one `17..=32`-byte node ID.
///
/// Hoists the invariant upper-block AES round and base key XOR outside the loop and computes 4 seeds per step.
///
/// # Arguments
///
/// - `&[u8]` - Node ID bytes with length in `17..=32`.
/// - `usize` - Number of virtual-node points (`seeds 1..=vcount`).
/// - `u32` - Physical node index stored alongside each hash.
/// - `&mut Vec<(u64, u32)>` - Destination pair buffer with at least `vcount` spare capacity.
/// - `&mut [u32; 1024]` - 10-bit MSB radix histogram incremented per emitted hash.
#[cfg(target_arch = "aarch64")]
#[cfg(any(target_feature = "aes", target_os = "macos"))]
#[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
pub(crate) unsafe fn append_aes_17_32_seeded_aarch64(
    bytes: &[u8],
    vcount: usize,
    node_u32: u32,
    out: &mut Vec<(u64, u32)>,
    counts: &mut [u32; 1024],
) {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    unsafe {
        let lo: uint8x16_t = vld1q_u8(ptr);
        let hi: uint8x16_t = vld1q_u8(ptr.add(len - 16));
        let key0: uint64x2_t = vld1q_u64(AES_HASH_KEY0.as_ptr().cast::<u64>());
        let key1: uint8x16_t = vld1q_u8(AES_HASH_KEY1.as_ptr());
        let b: uint8x16_t = vaesmcq_u8(vaeseq_u8(hi, key1));
        let base_lo: uint64x2_t = vdupq_n_u64(len as u64);
        let mut dst: *mut (u64, u32) = out.as_mut_ptr().add(out.len());
        let mut v: usize = 0;
        while v + 4 <= vcount {
            let s0: u64 = (v as u64).wrapping_add(1);
            let s1: u64 = (v as u64).wrapping_add(2);
            let s2: u64 = (v as u64).wrapping_add(3);
            let s3: u64 = (v as u64).wrapping_add(4);
            let rk0: uint8x16_t =
                vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(s0, base_lo, 1)));
            let rk1: uint8x16_t =
                vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(s1, base_lo, 1)));
            let rk2: uint8x16_t =
                vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(s2, base_lo, 1)));
            let rk3: uint8x16_t =
                vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(s3, base_lo, 1)));
            let a0: uint8x16_t = vaesmcq_u8(vaeseq_u8(lo, rk0));
            let a1: uint8x16_t = vaesmcq_u8(vaeseq_u8(lo, rk1));
            let a2: uint8x16_t = vaesmcq_u8(vaeseq_u8(lo, rk2));
            let a3: uint8x16_t = vaesmcq_u8(vaeseq_u8(lo, rk3));
            let h0: u64 = vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a0, b))), 0);
            let h1: u64 = vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a1, b))), 0);
            let h2: u64 = vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a2, b))), 0);
            let h3: u64 = vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a3, b))), 0);
            dst.write((h0, node_u32));
            dst.add(1).write((h1, node_u32));
            dst.add(2).write((h2, node_u32));
            dst.add(3).write((h3, node_u32));
            *counts.get_unchecked_mut((h0 >> 54) as usize) += 1;
            *counts.get_unchecked_mut((h1 >> 54) as usize) += 1;
            *counts.get_unchecked_mut((h2 >> 54) as usize) += 1;
            *counts.get_unchecked_mut((h3 >> 54) as usize) += 1;
            dst = dst.add(4);
            v += 4;
        }
        while v < vcount {
            let s: u64 = (v as u64).wrapping_add(1);
            let rk: uint8x16_t =
                vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(s, base_lo, 1)));
            let a: uint8x16_t = vaesmcq_u8(vaeseq_u8(lo, rk));
            let h: u64 = vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a, b))), 0);
            dst.write((h, node_u32));
            *counts.get_unchecked_mut((h >> 54) as usize) += 1;
            dst = dst.add(1);
            v += 1;
        }
        out.set_len(out.len() + vcount);
    }
}

/// Appends `vcount` consecutive seeded x86_64 `aes` digests (`seeds = 1..=vcount`) for one `17..=32`-byte node ID.
///
/// # Arguments
///
/// - `&[u8]` - Node ID bytes with length in `17..=32`.
/// - `usize` - Number of virtual-node points (`seeds 1..=vcount`).
/// - `u32` - Physical node index stored alongside each hash.
/// - `&mut Vec<(u64, u32)>` - Destination pair buffer with at least `vcount` spare capacity.
/// - `&mut [u32; 1024]` - 10-bit MSB radix histogram incremented per emitted hash.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "aes", not(debug_assertions)))]
#[target_feature(enable = "aes")]
pub(crate) unsafe fn append_aes_17_32_seeded_x86(
    bytes: &[u8],
    vcount: usize,
    node_u32: u32,
    out: &mut Vec<(u64, u32)>,
    counts: &mut [u32; 1024],
) {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    unsafe {
        let zero: __m128i = _mm_setzero_si128();
        let lo: __m128i = _mm_loadu_si128(ptr.cast::<__m128i>());
        let hi: __m128i = _mm_loadu_si128(ptr.add(len - 16).cast::<__m128i>());
        let key0: __m128i = _mm_loadu_si128(AES_HASH_KEY0.as_ptr().cast::<__m128i>());
        let key1: __m128i = _mm_loadu_si128(AES_HASH_KEY1.as_ptr().cast::<__m128i>());
        let lo_k0: __m128i = _mm_xor_si128(lo, key0);
        let b: __m128i = _mm_aesenc_si128(_mm_xor_si128(hi, key1), zero);
        let mut dst: *mut (u64, u32) = out.as_mut_ptr().add(out.len());
        let mut v: usize = 0;
        while v < vcount {
            let s: u64 = (v as u64).wrapping_add(1);
            let salt: __m128i = _mm_set_epi64x(s as i64, len as i64);
            let a: __m128i = _mm_aesenc_si128(_mm_xor_si128(lo_k0, salt), zero);
            let h: u64 = _mm_cvtsi128_si64(_mm_aesenc_si128(_mm_xor_si128(a, b), zero)) as u64;
            dst.write((h, node_u32));
            *counts.get_unchecked_mut((h >> 54) as usize) += 1;
            dst = dst.add(1);
            v += 1;
        }
        out.set_len(out.len() + vcount);
    }
}

/// Appends `vcount` consecutive seeded ARMv8 `aes` digests (`seeds = 1..=vcount`) for one `17..=32`-byte node ID into `out`.
///
/// # Arguments
///
/// - `&[u8]` - Node ID bytes with length in `17..=32`.
/// - `usize` - Number of virtual-node points (`seeds 1..=vcount`).
/// - `&mut Vec<u64>` - Destination hash buffer with at least `vcount` spare capacity.
#[cfg(target_arch = "aarch64")]
#[cfg(any(target_feature = "aes", target_os = "macos"))]
#[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
pub(crate) unsafe fn append_aes_17_32_seeded_only_aarch64(
    bytes: &[u8],
    vcount: usize,
    out: &mut Vec<u64>,
) {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    unsafe {
        let lo: uint8x16_t = vld1q_u8(ptr);
        let hi: uint8x16_t = vld1q_u8(ptr.add(len - 16));
        let key0: uint64x2_t = vld1q_u64(AES_HASH_KEY0.as_ptr().cast::<u64>());
        let key1: uint8x16_t = vld1q_u8(AES_HASH_KEY1.as_ptr());
        let b: uint8x16_t = vaesmcq_u8(vaeseq_u8(hi, key1));
        let base_lo: uint64x2_t = vdupq_n_u64(len as u64);
        let mut dst: *mut u64 = out.as_mut_ptr().add(out.len());
        let mut v: usize = 0;
        while v + 4 <= vcount {
            let s0: u64 = (v as u64).wrapping_add(1);
            let s1: u64 = (v as u64).wrapping_add(2);
            let s2: u64 = (v as u64).wrapping_add(3);
            let s3: u64 = (v as u64).wrapping_add(4);
            let rk0: uint8x16_t =
                vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(s0, base_lo, 1)));
            let rk1: uint8x16_t =
                vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(s1, base_lo, 1)));
            let rk2: uint8x16_t =
                vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(s2, base_lo, 1)));
            let rk3: uint8x16_t =
                vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(s3, base_lo, 1)));
            let a0: uint8x16_t = vaesmcq_u8(vaeseq_u8(lo, rk0));
            let a1: uint8x16_t = vaesmcq_u8(vaeseq_u8(lo, rk1));
            let a2: uint8x16_t = vaesmcq_u8(vaeseq_u8(lo, rk2));
            let a3: uint8x16_t = vaesmcq_u8(vaeseq_u8(lo, rk3));
            let h0: u64 = vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a0, b))), 0);
            let h1: u64 = vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a1, b))), 0);
            let h2: u64 = vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a2, b))), 0);
            let h3: u64 = vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a3, b))), 0);
            dst.write(h0);
            dst.add(1).write(h1);
            dst.add(2).write(h2);
            dst.add(3).write(h3);
            dst = dst.add(4);
            v += 4;
        }
        while v < vcount {
            let s: u64 = (v as u64).wrapping_add(1);
            let rk: uint8x16_t =
                vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(s, base_lo, 1)));
            let a: uint8x16_t = vaesmcq_u8(vaeseq_u8(lo, rk));
            let h: u64 = vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a, b))), 0);
            dst.write(h);
            dst = dst.add(1);
            v += 1;
        }
        out.set_len(out.len() + vcount);
    }
}

/// Appends `vcount` consecutive seeded x86_64 `aes` digests (`seeds = 1..=vcount`) for one `17..=32`-byte node ID into `out`.
///
/// # Arguments
///
/// - `&[u8]` - Node ID bytes with length in `17..=32`.
/// - `usize` - Number of virtual-node points (`seeds 1..=vcount`).
/// - `&mut Vec<u64>` - Destination hash buffer with at least `vcount` spare capacity.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "aes", not(debug_assertions)))]
#[target_feature(enable = "aes")]
pub(crate) unsafe fn append_aes_17_32_seeded_only_x86(
    bytes: &[u8],
    vcount: usize,
    out: &mut Vec<u64>,
) {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    unsafe {
        let zero: __m128i = _mm_setzero_si128();
        let lo: __m128i = _mm_loadu_si128(ptr.cast::<__m128i>());
        let hi: __m128i = _mm_loadu_si128(ptr.add(len - 16).cast::<__m128i>());
        let key0: __m128i = _mm_loadu_si128(AES_HASH_KEY0.as_ptr().cast::<__m128i>());
        let key1: __m128i = _mm_loadu_si128(AES_HASH_KEY1.as_ptr().cast::<__m128i>());
        let lo_k0: __m128i = _mm_xor_si128(lo, key0);
        let b: __m128i = _mm_aesenc_si128(_mm_xor_si128(hi, key1), zero);
        let mut dst: *mut u64 = out.as_mut_ptr().add(out.len());
        let mut v: usize = 0;
        while v < vcount {
            let s: u64 = (v as u64).wrapping_add(1);
            let salt: __m128i = _mm_set_epi64x(s as i64, len as i64);
            let a: __m128i = _mm_aesenc_si128(_mm_xor_si128(lo_k0, salt), zero);
            let h: u64 = _mm_cvtsi128_si64(_mm_aesenc_si128(_mm_xor_si128(a, b), zero)) as u64;
            dst.write(h);
            dst = dst.add(1);
            v += 1;
        }
        out.set_len(out.len() + vcount);
    }
}

/// Computes four zero-seed 64-bit ARMv8 `aes` digests for four `17..=32`-byte keys sharing one length `len`.
///
/// # Arguments
///
/// - `[*const u8; 4]` - Four key pointers each having `len` readable bytes.
/// - `usize` - Common key length (`17..=32`).
///
/// # Returns
///
/// - `[u64; 4]` - Four 64-bit digests matching [`hash_aes_17_32`] with zero seed.
#[cfg(target_arch = "aarch64")]
#[cfg(any(target_feature = "aes", target_os = "macos"))]
#[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
#[inline]
pub(crate) unsafe fn hash_aes_17_32_4_same_len_aarch64(
    ptrs: [*const u8; 4],
    len: usize,
) -> [u64; 4] {
    let tail_off: usize = len - 16;
    unsafe {
        let key0: uint64x2_t = vld1q_u64(AES_HASH_KEY0.as_ptr().cast::<u64>());
        let key1: uint8x16_t = vld1q_u8(AES_HASH_KEY1.as_ptr());
        let rk0: uint8x16_t = vreinterpretq_u8_u64(veorq_u64(
            key0,
            vsetq_lane_u64(0, vdupq_n_u64(len as u64), 1),
        ));
        let a0: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(ptrs[0]), rk0));
        let b0: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(ptrs[0].add(tail_off)), key1));
        let a1: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(ptrs[1]), rk0));
        let b1: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(ptrs[1].add(tail_off)), key1));
        let a2: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(ptrs[2]), rk0));
        let b2: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(ptrs[2].add(tail_off)), key1));
        let a3: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(ptrs[3]), rk0));
        let b3: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(ptrs[3].add(tail_off)), key1));
        [
            vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a0, b0))), 0),
            vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a1, b1))), 0),
            vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a2, b2))), 0),
            vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a3, b3))), 0),
        ]
    }
}

/// Scans CSR `offsets[..=count]` in 8-wide AVX2 vectors on x86_64 release builds to verify monotonicity and uniform stride.
///
/// # Arguments
///
/// - `*const u32` - Pointer to `offsets[0]`.
/// - `usize` - Number of items (`offsets.len() - 1`).
/// - `u32` - Expected uniform stride `offsets[1].wrapping_sub(offsets[0])`.
///
/// # Returns
///
/// - `(usize, bool, bool)` - `(processed_count, monotonic, uniform)` for the vectorized prefix.
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
#[target_feature(enable = "avx2")]
unsafe fn validate_flat_offsets_avx2(
    ptr: *const u32,
    count: usize,
    expected_u32: u32,
) -> (usize, bool, bool) {
    unsafe {
        let v_exp: __m256i = _mm256_set1_epi32(expected_u32 as i32);
        let mut mono_acc: __m256i = _mm256_set1_epi32(-1);
        let mut unif_acc: __m256i = _mm256_set1_epi32(-1);
        let mut idx: usize = 0;
        while idx + 8 <= count {
            let v0: __m256i = _mm256_loadu_si256(ptr.add(idx).cast::<__m256i>());
            let v1: __m256i = _mm256_loadu_si256(ptr.add(idx + 1).cast::<__m256i>());
            let diff: __m256i = _mm256_sub_epi32(v1, v0);
            mono_acc = _mm256_and_si256(mono_acc, _mm256_cmpeq_epi32(_mm256_min_epu32(v0, v1), v0));
            unif_acc = _mm256_and_si256(unif_acc, _mm256_cmpeq_epi32(diff, v_exp));
            idx += 8;
        }
        (
            idx,
            _mm256_movemask_epi8(mono_acc) == -1,
            _mm256_movemask_epi8(unif_acc) == -1,
        )
    }
}

/// Returns whether AVX2 instructions are available at compile time or runtime in non-debug x86_64 builds.
///
/// # Returns
///
/// - `bool` - `true` when AVX2 is available.
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
#[inline(always)]
fn has_x86_avx2_offsets() -> bool {
    #[cfg(target_feature = "avx2")]
    {
        true
    }
    #[cfg(not(target_feature = "avx2"))]
    {
        is_x86_feature_detected!("avx2")
    }
}

/// Validates monotonic CSR flat-buffer `offsets` against `data_len` and detects uniform-length slices.
///
/// # Arguments
///
/// - `usize` - Byte length of the backing contiguous `data` buffer.
/// - `&[u32]` - Prefix-sum byte offsets (`len == count + 1`).
///
/// # Returns
///
/// - `(usize, Option<(usize, usize)>)` - `(item_count, Some((first_start, uniform_len)))` when all items share one length, else `(item_count, None)`.
#[inline]
pub(crate) fn validate_flat_offsets(
    data_len: usize,
    offsets: &[u32],
) -> (usize, Option<(usize, usize)>) {
    if offsets.len() < 2 {
        return (0, None);
    }
    let count: usize = offsets.len() - 1;
    let first_u32: u32 = offsets[0];
    let first_start: usize = first_u32 as usize;
    let expected_u32: u32 = offsets[1].wrapping_sub(first_u32);
    let mut monotonic: bool = true;
    let mut uniform: bool = true;
    let mut idx: usize = 1;
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    if count >= 16 {
        let ptr: *const u32 = offsets.as_ptr();
        let no_overflow: bool = expected_u32
            .checked_mul(count as u32)
            .and_then(|span: u32| first_u32.checked_add(span))
            .is_some();
        if no_overflow {
            unsafe {
                let d: u32 = expected_u32;
                let step4: uint32x4_t = vdupq_n_u32(d.wrapping_mul(4));
                let step16: uint32x4_t = vdupq_n_u32(d.wrapping_mul(16));
                let step32: uint32x4_t = vdupq_n_u32(d.wrapping_mul(32));
                let init_arr: [u32; 4] = [
                    first_u32,
                    first_u32.wrapping_add(d),
                    first_u32.wrapping_add(d.wrapping_mul(2)),
                    first_u32.wrapping_add(d.wrapping_mul(3)),
                ];
                let mut e0: uint32x4_t = vld1q_u32(init_arr.as_ptr());
                let mut e1: uint32x4_t = vaddq_u32(e0, step4);
                let mut e2: uint32x4_t = vaddq_u32(e1, step4);
                let mut e3: uint32x4_t = vaddq_u32(e2, step4);
                let mut e4: uint32x4_t = vaddq_u32(e3, step4);
                let mut e5: uint32x4_t = vaddq_u32(e4, step4);
                let mut e6: uint32x4_t = vaddq_u32(e5, step4);
                let mut e7: uint32x4_t = vaddq_u32(e6, step4);
                let mut diff0: uint32x4_t = vdupq_n_u32(0);
                let mut diff1: uint32x4_t = vdupq_n_u32(0);
                let mut diff2: uint32x4_t = vdupq_n_u32(0);
                let mut diff3: uint32x4_t = vdupq_n_u32(0);
                let mut pos: usize = 0;
                while pos + 32 <= count + 1 {
                    let a0: uint32x4_t = vld1q_u32(ptr.add(pos));
                    let a1: uint32x4_t = vld1q_u32(ptr.add(pos + 4));
                    let a2: uint32x4_t = vld1q_u32(ptr.add(pos + 8));
                    let a3: uint32x4_t = vld1q_u32(ptr.add(pos + 12));
                    let a4: uint32x4_t = vld1q_u32(ptr.add(pos + 16));
                    let a5: uint32x4_t = vld1q_u32(ptr.add(pos + 20));
                    let a6: uint32x4_t = vld1q_u32(ptr.add(pos + 24));
                    let a7: uint32x4_t = vld1q_u32(ptr.add(pos + 28));
                    diff0 = vorrq_u32(diff0, vorrq_u32(veorq_u32(a0, e0), veorq_u32(a1, e1)));
                    diff1 = vorrq_u32(diff1, vorrq_u32(veorq_u32(a2, e2), veorq_u32(a3, e3)));
                    diff2 = vorrq_u32(diff2, vorrq_u32(veorq_u32(a4, e4), veorq_u32(a5, e5)));
                    diff3 = vorrq_u32(diff3, vorrq_u32(veorq_u32(a6, e6), veorq_u32(a7, e7)));
                    e0 = vaddq_u32(e0, step32);
                    e1 = vaddq_u32(e1, step32);
                    e2 = vaddq_u32(e2, step32);
                    e3 = vaddq_u32(e3, step32);
                    e4 = vaddq_u32(e4, step32);
                    e5 = vaddq_u32(e5, step32);
                    e6 = vaddq_u32(e6, step32);
                    e7 = vaddq_u32(e7, step32);
                    pos += 32;
                }
                while pos + 16 <= count + 1 {
                    let a0: uint32x4_t = vld1q_u32(ptr.add(pos));
                    let a1: uint32x4_t = vld1q_u32(ptr.add(pos + 4));
                    let a2: uint32x4_t = vld1q_u32(ptr.add(pos + 8));
                    let a3: uint32x4_t = vld1q_u32(ptr.add(pos + 12));
                    diff0 = vorrq_u32(diff0, vorrq_u32(veorq_u32(a0, e0), veorq_u32(a1, e1)));
                    diff1 = vorrq_u32(diff1, vorrq_u32(veorq_u32(a2, e2), veorq_u32(a3, e3)));
                    e0 = vaddq_u32(e0, step16);
                    e1 = vaddq_u32(e1, step16);
                    e2 = vaddq_u32(e2, step16);
                    e3 = vaddq_u32(e3, step16);
                    pos += 16;
                }
                if vmaxvq_u32(vorrq_u32(vorrq_u32(diff0, diff1), vorrq_u32(diff2, diff3))) == 0 {
                    idx = pos;
                }
            }
        }
    }
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    if count >= 8 && has_x86_avx2_offsets() {
        let (done, m_ok, u_ok): (usize, bool, bool) =
            unsafe { validate_flat_offsets_avx2(offsets.as_ptr(), count, expected_u32) };
        monotonic = m_ok;
        uniform = u_ok;
        idx = done + 1;
    }
    let mut prev: u32 = unsafe { *offsets.get_unchecked(idx - 1) };
    while idx <= count {
        // SAFETY: `idx <= count == offsets.len() - 1 < offsets.len()`.
        let cur: u32 = unsafe { *offsets.get_unchecked(idx) };
        monotonic &= cur >= prev;
        uniform &= cur.wrapping_sub(prev) == expected_u32;
        prev = cur;
        idx += 1;
    }
    assert!(monotonic, "flat batch offsets must be non-decreasing");
    assert!(
        (prev as usize) <= data_len,
        "flat batch offset exceeds backing data length"
    );
    let uniform_info: Option<(usize, usize)> = if uniform {
        Some((first_start, expected_u32 as usize))
    } else {
        None
    };
    (count, uniform_info)
}
