use super::*;

/// Default construction for [`Sha256`].
impl Default for Sha256 {
    /// Creates a freshly initialized [`Sha256`] state.
    ///
    /// # Returns
    ///
    /// - `Self` - Initialized SHA-256 hasher.
    fn default() -> Self {
        Self::new()
    }
}

/// Streaming update and finalization methods for [`Sha256`].
impl Sha256 {
    /// Creates a new [`Sha256`] hasher initialized to standard FIPS 180-4 IVs.
    ///
    /// # Returns
    ///
    /// - `Self` - Ready SHA-256 hasher.
    #[inline(always)]
    pub const fn new() -> Self {
        Self {
            state: SHA256_INIT_STATE,
            buffer: [0u8; SHA256_BLOCK_LEN],
            buffer_len: 0,
            total_bytes: 0,
        }
    }

    /// Creates a [`Sha256`] hasher initialized from a precomputed block-aligned midstate.
    ///
    /// # Arguments
    ///
    /// - `[u32; 8]` - Precomputed 8-word state vector.
    /// - `u64` - Total bytes already absorbed into `state`.
    ///
    /// # Returns
    ///
    /// - `Self` - Ready SHA-256 hasher positioned at the precomputed midstate.
    #[inline(always)]
    pub(crate) const fn from_midstate(state: [u32; 8], total_bytes: u64) -> Self {
        Self {
            state,
            buffer: [0u8; SHA256_BLOCK_LEN],
            buffer_len: 0,
            total_bytes,
        }
    }

    /// Absorbs `data` into the running SHA-256 state.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Input byte slice.
    pub fn update(&mut self, data: &[u8]) {
        let Self {
            state,
            buffer,
            buffer_len,
            total_bytes,
        } = self;
        *total_bytes = total_bytes.wrapping_add(data.len() as u64);
        let mut rest: &[u8] = data;
        if *buffer_len > 0 {
            let need: usize = SHA256_BLOCK_LEN - *buffer_len;
            if rest.len() < need {
                buffer[*buffer_len..*buffer_len + rest.len()].copy_from_slice(rest);
                *buffer_len += rest.len();
                return;
            }
            buffer[*buffer_len..SHA256_BLOCK_LEN].copy_from_slice(&rest[..need]);
            sha256_compress(state, buffer);
            *buffer_len = 0;
            rest = &rest[need..];
        }
        let (chunks, rem): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            rest.as_chunks::<SHA256_BLOCK_LEN>();
        for block in chunks {
            sha256_compress(state, block);
        }
        if !rem.is_empty() {
            buffer[..rem.len()].copy_from_slice(rem);
            *buffer_len = rem.len();
        }
    }

    /// Consumes the hasher, applies Merkle-Damgard padding, and emits the 32-byte digest.
    ///
    /// # Returns
    ///
    /// - `[u8; SHA256_DIGEST_LEN]` - Final 32-byte SHA-256 digest.
    pub fn finalize(mut self) -> [u8; SHA256_DIGEST_LEN] {
        let Self {
            ref mut state,
            ref mut buffer,
            ref mut buffer_len,
            total_bytes,
        } = self;
        let bit_len: u64 = total_bytes.wrapping_mul(8);
        buffer[*buffer_len] = 0x80;
        *buffer_len += 1;
        if *buffer_len > 56 {
            buffer[*buffer_len..SHA256_BLOCK_LEN].fill(0);
            sha256_compress(state, buffer);
            *buffer_len = 0;
        }
        buffer[*buffer_len..56].fill(0);
        buffer[56..64].copy_from_slice(&bit_len.to_be_bytes());
        sha256_compress(state, buffer);
        sha256_state_to_bytes(state)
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
    pub fn digest(data: &[u8]) -> [u8; SHA256_DIGEST_LEN] {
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
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            if a.len() == SHA256_DIGEST_LEN {
                // SAFETY: Both slices have length 32 and NEON is baseline on aarch64.
                let diff8: u8 = unsafe {
                    let pa: *const u8 = a.as_ptr();
                    let pb: *const u8 = b.as_ptr();
                    let d0: uint8x16_t = veorq_u8(vld1q_u8(pa), vld1q_u8(pb));
                    let d1: uint8x16_t = veorq_u8(vld1q_u8(pa.add(16)), vld1q_u8(pb.add(16)));
                    vmaxvq_u8(vorrq_u8(d0, d1))
                };
                return black_box(diff8) == 0;
            }
            let (a_chunks, a_rem): (&[[u8; 16]], &[u8]) = a.as_chunks::<16>();
            let (b_chunks, b_rem): (&[[u8; 16]], &[u8]) = b.as_chunks::<16>();
            let mut acc: uint8x16_t = unsafe { vdupq_n_u8(0) };
            for (ac, bc) in a_chunks.iter().zip(b_chunks.iter()) {
                // SAFETY: Both pointers reference valid 16-byte arrays and NEON is baseline on aarch64.
                unsafe {
                    let va: uint8x16_t = vld1q_u8(ac.as_ptr());
                    let vb: uint8x16_t = vld1q_u8(bc.as_ptr());
                    acc = vorrq_u8(acc, veorq_u8(va, vb));
                }
            }
            let mut diff8: u8 = unsafe { vmaxvq_u8(acc) };
            for (&x, &y) in a_rem.iter().zip(b_rem.iter()) {
                diff8 |= x ^ y;
            }
            black_box(diff8) == 0
        }
        #[cfg(target_arch = "x86_64")]
        {
            if a.len() == SHA256_DIGEST_LEN {
                // SAFETY: Both slices have length 32 and SSE2 is baseline on x86_64.
                let eq_mask: i32 = unsafe {
                    let pa: *const __m128i = a.as_ptr().cast::<__m128i>();
                    let pb: *const __m128i = b.as_ptr().cast::<__m128i>();
                    let d0: __m128i = _mm_xor_si128(_mm_loadu_si128(pa), _mm_loadu_si128(pb));
                    let d1: __m128i =
                        _mm_xor_si128(_mm_loadu_si128(pa.add(1)), _mm_loadu_si128(pb.add(1)));
                    _mm_movemask_epi8(_mm_cmpeq_epi8(_mm_or_si128(d0, d1), _mm_setzero_si128()))
                };
                return black_box(eq_mask ^ 0xFFFF) == 0;
            }
            let (a_chunks, a_rem): (&[[u8; 16]], &[u8]) = a.as_chunks::<16>();
            let (b_chunks, b_rem): (&[[u8; 16]], &[u8]) = b.as_chunks::<16>();
            let mut acc: __m128i = unsafe { _mm_setzero_si128() };
            for (ac, bc) in a_chunks.iter().zip(b_chunks.iter()) {
                // SAFETY: Both pointers reference valid 16-byte arrays and SSE2 is baseline on x86_64.
                unsafe {
                    let va: __m128i = _mm_loadu_si128(ac.as_ptr().cast::<__m128i>());
                    let vb: __m128i = _mm_loadu_si128(bc.as_ptr().cast::<__m128i>());
                    acc = _mm_or_si128(acc, _mm_xor_si128(va, vb));
                }
            }
            let eq_mask: i32 =
                unsafe { _mm_movemask_epi8(_mm_cmpeq_epi8(acc, _mm_setzero_si128())) };
            let mut diff: u32 = (eq_mask ^ 0xFFFF) as u32;
            for (&x, &y) in a_rem.iter().zip(b_rem.iter()) {
                diff |= u32::from(x ^ y);
            }
            black_box(diff) == 0
        }
        #[cfg(not(target_arch = "x86_64"))]
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        {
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
    }

    /// Encodes `bytes` as lowercase hexadecimal text directly into `dst` (`2 * bytes.len()` writable bytes).
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw input bytes.
    /// - `*mut u8` - Destination pointer with capacity `>= 2 * bytes.len()`.
    #[inline(always)]
    unsafe fn hex_encode_raw(bytes: &[u8], mut dst: *mut u8) {
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        let rem: &[u8] = {
            let (chunks, tail): (&[[u8; 16]], &[u8]) = bytes.as_chunks::<16>();
            if !chunks.is_empty() {
                // SAFETY: Caller guarantees `2 * bytes.len()` writable bytes at `dst`.
                unsafe {
                    let hex_tbl: uint8x16_t = vld1q_u8(HEX_LOWER_ALPHABET.as_ptr());
                    let mask_0f: uint8x16_t = vdupq_n_u8(0x0f);
                    for chunk in chunks {
                        let raw: uint8x16_t = vld1q_u8(chunk.as_ptr());
                        let hi: uint8x16_t = vqtbl1q_u8(hex_tbl, vshrq_n_u8(raw, 4));
                        let lo: uint8x16_t = vqtbl1q_u8(hex_tbl, vandq_u8(raw, mask_0f));
                        vst2q_u8(dst, uint8x16x2_t(hi, lo));
                        dst = dst.add(32);
                    }
                }
            }
            tail
        };
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        let rem: &[u8] = bytes;
        for &b in rem {
            let pair: [u8; 2] = HEX_LOWER_PAIRS[b as usize];
            // SAFETY: `dst` has 2 remaining writable bytes per input byte.
            unsafe {
                *dst = pair[0];
                *dst.add(1) = pair[1];
                dst = dst.add(2);
            }
        }
    }

    /// Encodes a byte slice as lowercase hexadecimal text directly into a reusable `String` buffer.
    ///
    /// Clears `out` and reuses its heap capacity for zero-allocation digest formatting.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw input bytes.
    /// - `&mut String` - Reusable destination buffer cleared before writing.
    #[inline]
    pub fn hex_encode_into(bytes: &[u8], out: &mut String) {
        out.clear();
        let out_len: usize = bytes.len() * 2;
        let buf: &mut Vec<u8> = unsafe { out.as_mut_vec() };
        if buf.capacity() < out_len {
            buf.reserve_exact(out_len);
        }
        unsafe {
            Self::hex_encode_raw(bytes, buf.as_mut_ptr());
            buf.set_len(out_len);
        }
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
    #[inline]
    pub fn hex_encode(bytes: &[u8]) -> String {
        let out_len: usize = bytes.len() * 2;
        let mut out: Vec<u8> = Vec::with_capacity(out_len);
        unsafe {
            Self::hex_encode_raw(bytes, out.as_mut_ptr());
            out.set_len(out_len);
            String::from_utf8_unchecked(out)
        }
    }

    /// Decodes a hexadecimal string into a reusable byte buffer (case-insensitive).
    ///
    /// Clears `out` on entry and leaves it empty when decoding fails.
    ///
    /// # Arguments
    ///
    /// - `&str` - Hex string with even length.
    /// - `&mut Vec<u8>` - Reusable destination byte buffer cleared before writing.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when decoded successfully, `false` on odd length or invalid hex digit.
    #[inline]
    pub fn hex_decode_into(input: &str, out: &mut Vec<u8>) -> bool {
        out.clear();
        let bytes: &[u8] = input.as_bytes();
        if !bytes.len().is_multiple_of(2) {
            return false;
        }
        let out_len: usize = bytes.len() / 2;
        if out.capacity() < out_len {
            out.reserve_exact(out_len);
        }
        let mut dst: *mut u8 = out.as_mut_ptr();
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        let rem: &[u8] = {
            if bytes.len() == SHA256_DIGEST_LEN * 2 {
                // SAFETY: `bytes.len() == 64`, `out` has capacity `>= 32`, and NEON is baseline on aarch64.
                unsafe {
                    let src: *const u8 = bytes.as_ptr();
                    let v_zero: uint8x16_t = vdupq_n_u8(b'0');
                    let v_lower: uint8x16_t = vdupq_n_u8(0x20);
                    let v_a: uint8x16_t = vdupq_n_u8(b'a');
                    let v_10: uint8x16_t = vdupq_n_u8(10);
                    let v_6: uint8x16_t = vdupq_n_u8(6);
                    let p0: uint8x16x2_t = vld2q_u8(src);
                    let p1: uint8x16x2_t = vld2q_u8(src.add(32));
                    let h0_num: uint8x16_t = vsubq_u8(p0.0, v_zero);
                    let h0_is_num: uint8x16_t = vcltq_u8(h0_num, v_10);
                    let h0_hex: uint8x16_t = vsubq_u8(vorrq_u8(p0.0, v_lower), v_a);
                    let h0_is_hex: uint8x16_t = vcltq_u8(h0_hex, v_6);
                    let h0_nib: uint8x16_t = vbslq_u8(h0_is_num, h0_num, vaddq_u8(h0_hex, v_10));
                    let l0_num: uint8x16_t = vsubq_u8(p0.1, v_zero);
                    let l0_is_num: uint8x16_t = vcltq_u8(l0_num, v_10);
                    let l0_hex: uint8x16_t = vsubq_u8(vorrq_u8(p0.1, v_lower), v_a);
                    let l0_is_hex: uint8x16_t = vcltq_u8(l0_hex, v_6);
                    let l0_nib: uint8x16_t = vbslq_u8(l0_is_num, l0_num, vaddq_u8(l0_hex, v_10));
                    let h1_num: uint8x16_t = vsubq_u8(p1.0, v_zero);
                    let h1_is_num: uint8x16_t = vcltq_u8(h1_num, v_10);
                    let h1_hex: uint8x16_t = vsubq_u8(vorrq_u8(p1.0, v_lower), v_a);
                    let h1_is_hex: uint8x16_t = vcltq_u8(h1_hex, v_6);
                    let h1_nib: uint8x16_t = vbslq_u8(h1_is_num, h1_num, vaddq_u8(h1_hex, v_10));
                    let l1_num: uint8x16_t = vsubq_u8(p1.1, v_zero);
                    let l1_is_num: uint8x16_t = vcltq_u8(l1_num, v_10);
                    let l1_hex: uint8x16_t = vsubq_u8(vorrq_u8(p1.1, v_lower), v_a);
                    let l1_is_hex: uint8x16_t = vcltq_u8(l1_hex, v_6);
                    let l1_nib: uint8x16_t = vbslq_u8(l1_is_num, l1_num, vaddq_u8(l1_hex, v_10));
                    let ok0: uint8x16_t = vandq_u8(
                        vorrq_u8(h0_is_num, h0_is_hex),
                        vorrq_u8(l0_is_num, l0_is_hex),
                    );
                    let ok1: uint8x16_t = vandq_u8(
                        vorrq_u8(h1_is_num, h1_is_hex),
                        vorrq_u8(l1_is_num, l1_is_hex),
                    );
                    if vminvq_u8(vandq_u8(ok0, ok1)) == 0 {
                        return false;
                    }
                    vst1q_u8(dst, vsliq_n_u8(l0_nib, h0_nib, 4));
                    vst1q_u8(dst.add(16), vsliq_n_u8(l1_nib, h1_nib, 4));
                    out.set_len(SHA256_DIGEST_LEN);
                }
                return true;
            }
            let (chunks, tail): (&[[u8; 32]], &[u8]) = bytes.as_chunks::<32>();
            if !chunks.is_empty() {
                // SAFETY: `out` has capacity `out_len >= chunks.len() * 16` and NEON is baseline on aarch64.
                unsafe {
                    let v_zero: uint8x16_t = vdupq_n_u8(b'0');
                    let v_lower: uint8x16_t = vdupq_n_u8(0x20);
                    let v_a: uint8x16_t = vdupq_n_u8(b'a');
                    let v_10: uint8x16_t = vdupq_n_u8(10);
                    let v_6: uint8x16_t = vdupq_n_u8(6);
                    let mut all_valid: uint8x16_t = vdupq_n_u8(0xff);
                    for chunk in chunks {
                        let pairs: uint8x16x2_t = vld2q_u8(chunk.as_ptr());
                        let hi_num: uint8x16_t = vsubq_u8(pairs.0, v_zero);
                        let hi_is_num: uint8x16_t = vcltq_u8(hi_num, v_10);
                        let hi_hex: uint8x16_t = vsubq_u8(vorrq_u8(pairs.0, v_lower), v_a);
                        let hi_is_hex: uint8x16_t = vcltq_u8(hi_hex, v_6);
                        let hi_nib: uint8x16_t =
                            vbslq_u8(hi_is_num, hi_num, vaddq_u8(hi_hex, v_10));
                        let lo_num: uint8x16_t = vsubq_u8(pairs.1, v_zero);
                        let lo_is_num: uint8x16_t = vcltq_u8(lo_num, v_10);
                        let lo_hex: uint8x16_t = vsubq_u8(vorrq_u8(pairs.1, v_lower), v_a);
                        let lo_is_hex: uint8x16_t = vcltq_u8(lo_hex, v_6);
                        let lo_nib: uint8x16_t =
                            vbslq_u8(lo_is_num, lo_num, vaddq_u8(lo_hex, v_10));
                        all_valid = vandq_u8(
                            all_valid,
                            vandq_u8(
                                vorrq_u8(hi_is_num, hi_is_hex),
                                vorrq_u8(lo_is_num, lo_is_hex),
                            ),
                        );
                        vst1q_u8(dst, vsliq_n_u8(lo_nib, hi_nib, 4));
                        dst = dst.add(16);
                    }
                    if vminvq_u8(all_valid) == 0 {
                        return false;
                    }
                }
            }
            tail
        };
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        let rem: &[u8] = bytes;
        let mut i: usize = 0;
        while i < rem.len() {
            let hi: u8 = HEX_DECODE[rem[i] as usize];
            let lo: u8 = HEX_DECODE[rem[i + 1] as usize];
            if (hi | lo) == 0xff {
                return false;
            }
            // SAFETY: `dst` has 1 writable byte per input pair.
            unsafe {
                *dst = (hi << 4) | lo;
                dst = dst.add(1);
            }
            i += 2;
        }
        unsafe {
            out.set_len(out_len);
        }
        true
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
    #[inline]
    pub fn hex_decode(input: &str) -> Option<Vec<u8>> {
        let mut out: Vec<u8> = Vec::with_capacity(input.len() / 2);
        if Self::hex_decode_into(input, &mut out) {
            Some(out)
        } else {
            None
        }
    }
}
