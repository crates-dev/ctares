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
        if !chunks.is_empty() {
            sha256_compress_blocks(state, chunks);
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
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(any(target_feature = "sha2", target_os = "macos"))]
        {
            let prefix_bytes: u64 = total_bytes.wrapping_sub(*buffer_len as u64);
            // SAFETY: ARMv8 `sha2` is guaranteed on this target and `*buffer_len < SHA256_BLOCK_LEN`.
            unsafe { sha256_finalize_aarch64(state, prefix_bytes, &buffer[..*buffer_len]) }
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
        {
            #[cfg(target_arch = "aarch64")]
            #[cfg(target_endian = "little")]
            #[cfg(not(debug_assertions))]
            if has_aarch64_sha2() {
                let prefix_bytes: u64 = total_bytes.wrapping_sub(*buffer_len as u64);
                // SAFETY: Runtime detection confirmed ARMv8 `sha2` support.
                return unsafe {
                    sha256_finalize_aarch64(state, prefix_bytes, &buffer[..*buffer_len])
                };
            }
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
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn hex_encode_raw(bytes: &[u8], mut dst: *mut u8) {
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        let rem: &[u8] = {
            let len: usize = bytes.len();
            if len == SHA256_DIGEST_LEN {
                // SAFETY: `bytes.len() == 32`, `dst` has 64 writable bytes, and NEON is baseline on aarch64.
                unsafe {
                    let src: *const u8 = bytes.as_ptr();
                    let hex_tbl: uint8x16_t = vld1q_u8(HEX_LOWER_ALPHABET.as_ptr());
                    let mask_0f: uint8x16_t = vdupq_n_u8(0x0f);
                    let raw0: uint8x16_t = vld1q_u8(src);
                    let raw1: uint8x16_t = vld1q_u8(src.add(16));
                    let hi0: uint8x16_t = vqtbl1q_u8(hex_tbl, vshrq_n_u8(raw0, 4));
                    let lo0: uint8x16_t = vqtbl1q_u8(hex_tbl, vandq_u8(raw0, mask_0f));
                    let hi1: uint8x16_t = vqtbl1q_u8(hex_tbl, vshrq_n_u8(raw1, 4));
                    let lo1: uint8x16_t = vqtbl1q_u8(hex_tbl, vandq_u8(raw1, mask_0f));
                    vst2q_u8(dst, uint8x16x2_t(hi0, lo0));
                    vst2q_u8(dst.add(32), uint8x16x2_t(hi1, lo1));
                }
                return;
            }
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
        #[cfg(target_arch = "x86_64")]
        let rem: &[u8] = {
            let (chunks, tail): (&[[u8; 16]], &[u8]) = bytes.as_chunks::<16>();
            if !chunks.is_empty() {
                // SAFETY: Caller guarantees `2 * bytes.len()` writable bytes at `dst` and SSE2 is baseline on x86_64.
                unsafe {
                    let mask_0f: __m128i = _mm_set1_epi8(0x0f);
                    let v_9: __m128i = _mm_set1_epi8(9);
                    let v_48: __m128i = _mm_set1_epi8(b'0' as i8);
                    let v_39: __m128i = _mm_set1_epi8(39);
                    for chunk in chunks {
                        let raw: __m128i = _mm_loadu_si128(chunk.as_ptr().cast::<__m128i>());
                        let hi_n: __m128i = _mm_and_si128(_mm_srli_epi16(raw, 4), mask_0f);
                        let lo_n: __m128i = _mm_and_si128(raw, mask_0f);
                        let hi_a: __m128i = _mm_add_epi8(
                            _mm_add_epi8(hi_n, v_48),
                            _mm_and_si128(_mm_cmpgt_epi8(hi_n, v_9), v_39),
                        );
                        let lo_a: __m128i = _mm_add_epi8(
                            _mm_add_epi8(lo_n, v_48),
                            _mm_and_si128(_mm_cmpgt_epi8(lo_n, v_9), v_39),
                        );
                        _mm_storeu_si128(dst.cast::<__m128i>(), _mm_unpacklo_epi8(hi_a, lo_a));
                        _mm_storeu_si128(
                            dst.add(16).cast::<__m128i>(),
                            _mm_unpackhi_epi8(hi_a, lo_a),
                        );
                        dst = dst.add(32);
                    }
                }
            }
            tail
        };
        #[cfg(not(target_arch = "x86_64"))]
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
            let len: usize = bytes.len();
            if len == SHA256_DIGEST_LEN * 2 {
                // SAFETY: `bytes.len() == 64`, `out` has capacity `>= 32`, and NEON is baseline on aarch64.
                unsafe {
                    let src: *const u8 = bytes.as_ptr();
                    let v_zero: uint8x16_t = vdupq_n_u8(b'0');
                    let v_9: uint8x16_t = vdupq_n_u8(9);
                    let v_20: uint8x16_t = vdupq_n_u8(0x20);
                    let v_a: uint8x16_t = vdupq_n_u8(b'a');
                    let v_5: uint8x16_t = vdupq_n_u8(5);
                    let v_10: uint8x16_t = vdupq_n_u8(10);
                    let p0: uint8x16x2_t = vld2q_u8(src);
                    let p1: uint8x16x2_t = vld2q_u8(src.add(32));
                    let dh0: uint8x16_t = vsubq_u8(p0.0, v_zero);
                    let dl0: uint8x16_t = vsubq_u8(p0.1, v_zero);
                    let dh1: uint8x16_t = vsubq_u8(p1.0, v_zero);
                    let dl1: uint8x16_t = vsubq_u8(p1.1, v_zero);
                    let idh0: uint8x16_t = vcleq_u8(dh0, v_9);
                    let idl0: uint8x16_t = vcleq_u8(dl0, v_9);
                    let idh1: uint8x16_t = vcleq_u8(dh1, v_9);
                    let idl1: uint8x16_t = vcleq_u8(dl1, v_9);
                    let ah0: uint8x16_t = vsubq_u8(vorrq_u8(p0.0, v_20), v_a);
                    let al0: uint8x16_t = vsubq_u8(vorrq_u8(p0.1, v_20), v_a);
                    let ah1: uint8x16_t = vsubq_u8(vorrq_u8(p1.0, v_20), v_a);
                    let al1: uint8x16_t = vsubq_u8(vorrq_u8(p1.1, v_20), v_a);
                    let v0: uint8x16_t = vandq_u8(
                        vorrq_u8(idh0, vcleq_u8(ah0, v_5)),
                        vorrq_u8(idl0, vcleq_u8(al0, v_5)),
                    );
                    let v1: uint8x16_t = vandq_u8(
                        vorrq_u8(idh1, vcleq_u8(ah1, v_5)),
                        vorrq_u8(idl1, vcleq_u8(al1, v_5)),
                    );
                    if vminvq_u8(vandq_u8(v0, v1)) == 0 {
                        return false;
                    }
                    let h0: uint8x16_t = vbslq_u8(idh0, dh0, vaddq_u8(ah0, v_10));
                    let l0: uint8x16_t = vbslq_u8(idl0, dl0, vaddq_u8(al0, v_10));
                    let h1: uint8x16_t = vbslq_u8(idh1, dh1, vaddq_u8(ah1, v_10));
                    let l1: uint8x16_t = vbslq_u8(idl1, dl1, vaddq_u8(al1, v_10));
                    vst1q_u8(dst, vsliq_n_u8(l0, h0, 4));
                    vst1q_u8(dst.add(16), vsliq_n_u8(l1, h1, 4));
                    out.set_len(SHA256_DIGEST_LEN);
                }
                return true;
            }
            if len >= 32 {
                let src: *const u8 = bytes.as_ptr();
                let mut off: usize = 0;
                // SAFETY: `out` has capacity `out_len` and NEON is baseline on aarch64.
                unsafe {
                    let v_zero: uint8x16_t = vdupq_n_u8(b'0');
                    let v_9: uint8x16_t = vdupq_n_u8(9);
                    let v_20: uint8x16_t = vdupq_n_u8(0x20);
                    let v_a: uint8x16_t = vdupq_n_u8(b'a');
                    let v_5: uint8x16_t = vdupq_n_u8(5);
                    let v_10: uint8x16_t = vdupq_n_u8(10);
                    let mut all_valid: uint8x16_t = vdupq_n_u8(0xFF);
                    while off + 64 <= len {
                        let p0: uint8x16x2_t = vld2q_u8(src.add(off));
                        let p1: uint8x16x2_t = vld2q_u8(src.add(off + 32));
                        let dh0: uint8x16_t = vsubq_u8(p0.0, v_zero);
                        let dl0: uint8x16_t = vsubq_u8(p0.1, v_zero);
                        let dh1: uint8x16_t = vsubq_u8(p1.0, v_zero);
                        let dl1: uint8x16_t = vsubq_u8(p1.1, v_zero);
                        let idh0: uint8x16_t = vcleq_u8(dh0, v_9);
                        let idl0: uint8x16_t = vcleq_u8(dl0, v_9);
                        let idh1: uint8x16_t = vcleq_u8(dh1, v_9);
                        let idl1: uint8x16_t = vcleq_u8(dl1, v_9);
                        let ah0: uint8x16_t = vsubq_u8(vorrq_u8(p0.0, v_20), v_a);
                        let al0: uint8x16_t = vsubq_u8(vorrq_u8(p0.1, v_20), v_a);
                        let ah1: uint8x16_t = vsubq_u8(vorrq_u8(p1.0, v_20), v_a);
                        let al1: uint8x16_t = vsubq_u8(vorrq_u8(p1.1, v_20), v_a);
                        let v0: uint8x16_t = vandq_u8(
                            vorrq_u8(idh0, vcleq_u8(ah0, v_5)),
                            vorrq_u8(idl0, vcleq_u8(al0, v_5)),
                        );
                        let v1: uint8x16_t = vandq_u8(
                            vorrq_u8(idh1, vcleq_u8(ah1, v_5)),
                            vorrq_u8(idl1, vcleq_u8(al1, v_5)),
                        );
                        all_valid = vandq_u8(all_valid, vandq_u8(v0, v1));
                        let h0: uint8x16_t = vbslq_u8(idh0, dh0, vaddq_u8(ah0, v_10));
                        let l0: uint8x16_t = vbslq_u8(idl0, dl0, vaddq_u8(al0, v_10));
                        let h1: uint8x16_t = vbslq_u8(idh1, dh1, vaddq_u8(ah1, v_10));
                        let l1: uint8x16_t = vbslq_u8(idl1, dl1, vaddq_u8(al1, v_10));
                        vst1q_u8(dst, vsliq_n_u8(l0, h0, 4));
                        vst1q_u8(dst.add(16), vsliq_n_u8(l1, h1, 4));
                        off += 64;
                        dst = dst.add(32);
                    }
                    if off + 32 <= len {
                        let pairs: uint8x16x2_t = vld2q_u8(src.add(off));
                        let dh: uint8x16_t = vsubq_u8(pairs.0, v_zero);
                        let dl: uint8x16_t = vsubq_u8(pairs.1, v_zero);
                        let idh: uint8x16_t = vcleq_u8(dh, v_9);
                        let idl: uint8x16_t = vcleq_u8(dl, v_9);
                        let ah: uint8x16_t = vsubq_u8(vorrq_u8(pairs.0, v_20), v_a);
                        let al: uint8x16_t = vsubq_u8(vorrq_u8(pairs.1, v_20), v_a);
                        all_valid = vandq_u8(
                            all_valid,
                            vandq_u8(
                                vorrq_u8(idh, vcleq_u8(ah, v_5)),
                                vorrq_u8(idl, vcleq_u8(al, v_5)),
                            ),
                        );
                        let h: uint8x16_t = vbslq_u8(idh, dh, vaddq_u8(ah, v_10));
                        let l: uint8x16_t = vbslq_u8(idl, dl, vaddq_u8(al, v_10));
                        vst1q_u8(dst, vsliq_n_u8(l, h, 4));
                        off += 32;
                        dst = dst.add(16);
                    }
                    if vminvq_u8(all_valid) == 0 {
                        return false;
                    }
                }
                &bytes[off..]
            } else {
                bytes
            }
        };
        #[cfg(target_arch = "x86_64")]
        let rem: &[u8] = {
            let (chunks, tail): (&[[u8; 32]], &[u8]) = bytes.as_chunks::<32>();
            if !chunks.is_empty() {
                // SAFETY: `out` has capacity `out_len >= chunks.len() * 16` and SSE2 is baseline on x86_64.
                unsafe {
                    let v_zero: __m128i = _mm_set1_epi8(b'0' as i8);
                    let v_neg1: __m128i = _mm_set1_epi8(-1);
                    let v_10: __m128i = _mm_set1_epi8(10);
                    let v_20: __m128i = _mm_set1_epi8(0x20);
                    let v_a: __m128i = _mm_set1_epi8(b'a' as i8);
                    let v_6: __m128i = _mm_set1_epi8(6);
                    let mask_ff: __m128i = _mm_set1_epi16(0x00ff);
                    let mut all_valid: __m128i = v_neg1;
                    for chunk in chunks {
                        let ptr: *const __m128i = chunk.as_ptr().cast::<__m128i>();
                        let v0: __m128i = _mm_loadu_si128(ptr);
                        let v1: __m128i = _mm_loadu_si128(ptr.add(1));
                        let n0: __m128i = _mm_sub_epi8(v0, v_zero);
                        let in0: __m128i =
                            _mm_and_si128(_mm_cmpgt_epi8(n0, v_neg1), _mm_cmpgt_epi8(v_10, n0));
                        let h0: __m128i = _mm_sub_epi8(_mm_or_si128(v0, v_20), v_a);
                        let ih0: __m128i =
                            _mm_and_si128(_mm_cmpgt_epi8(h0, v_neg1), _mm_cmpgt_epi8(v_6, h0));
                        let nib0: __m128i = _mm_or_si128(
                            _mm_and_si128(in0, n0),
                            _mm_and_si128(ih0, _mm_add_epi8(h0, v_10)),
                        );
                        let n1: __m128i = _mm_sub_epi8(v1, v_zero);
                        let in1: __m128i =
                            _mm_and_si128(_mm_cmpgt_epi8(n1, v_neg1), _mm_cmpgt_epi8(v_10, n1));
                        let h1: __m128i = _mm_sub_epi8(_mm_or_si128(v1, v_20), v_a);
                        let ih1: __m128i =
                            _mm_and_si128(_mm_cmpgt_epi8(h1, v_neg1), _mm_cmpgt_epi8(v_6, h1));
                        let nib1: __m128i = _mm_or_si128(
                            _mm_and_si128(in1, n1),
                            _mm_and_si128(ih1, _mm_add_epi8(h1, v_10)),
                        );
                        all_valid = _mm_and_si128(
                            all_valid,
                            _mm_and_si128(_mm_or_si128(in0, ih0), _mm_or_si128(in1, ih1)),
                        );
                        let b0: __m128i = _mm_or_si128(
                            _mm_slli_epi16(_mm_and_si128(nib0, mask_ff), 4),
                            _mm_srli_epi16(nib0, 8),
                        );
                        let b1: __m128i = _mm_or_si128(
                            _mm_slli_epi16(_mm_and_si128(nib1, mask_ff), 4),
                            _mm_srli_epi16(nib1, 8),
                        );
                        _mm_storeu_si128(dst.cast::<__m128i>(), _mm_packus_epi16(b0, b1));
                        dst = dst.add(16);
                    }
                    if _mm_movemask_epi8(all_valid) != 0xffff {
                        return false;
                    }
                }
            }
            tail
        };
        #[cfg(not(target_arch = "x86_64"))]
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
