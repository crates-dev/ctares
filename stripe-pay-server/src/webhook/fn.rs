use super::*;

/// Returns whether runtime CPU detection confirms ARMv8 SHA-2 instruction support.
///
/// # Returns
///
/// - `bool` - `true` when ARMv8 `sha2` instructions are supported.
#[cfg(target_arch = "aarch64")]
#[cfg(target_endian = "little")]
#[cfg(not(any(target_feature = "sha2", target_os = "macos")))]
#[cfg(not(debug_assertions))]
#[inline(always)]
fn has_aarch64_sha2() -> bool {
    is_aarch64_feature_detected!("sha2")
}

/// Returns whether runtime CPU detection confirms x86_64 SHA-NI and SSE4.1 support.
///
/// # Returns
///
/// - `bool` - `true` when `sha` and `sse4.1` instructions are supported.
#[cfg(target_arch = "x86_64")]
#[cfg(not(all(target_feature = "sha", target_feature = "sse4.1")))]
#[cfg(not(debug_assertions))]
#[inline(always)]
fn has_x86_sha() -> bool {
    is_x86_feature_detected!("sha") && is_x86_feature_detected!("sse4.1")
}

/// Returns whether runtime CPU detection confirms x86_64 AVX2 support.
///
/// # Returns
///
/// - `bool` - `true` when AVX2 is available.
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "avx2"))]
#[cfg(not(debug_assertions))]
#[inline(always)]
pub(crate) fn has_x86_avx2() -> bool {
    is_x86_feature_detected!("avx2")
}

/// Returns whether runtime CPU detection confirms x86_64 AVX-512F support.
///
/// # Returns
///
/// - `bool` - `true` when AVX-512F is available.
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "avx512f"))]
#[cfg(not(debug_assertions))]
#[inline(always)]
pub(crate) fn has_x86_avx512f() -> bool {
    is_x86_feature_detected!("avx512f")
}

/// Compresses sixteen transposed 64-byte SHA-256 blocks simultaneously using 16-lane AVX-512F arithmetic.
///
/// Exploits single-instruction `vprord` rotations and `vpternlogd` (`0xCA` Ch, `0xE8` Maj, `0x96` XOR3).
///
/// # Arguments
///
/// - `&mut [__m512i; 8]` - Transposed 16-lane working SHA-256 state `[a..h]`.
/// - `&mut [__m512i; 16]` - Transposed 16-word message schedule `W[0..16]`.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "avx512f", not(debug_assertions)))]
#[target_feature(enable = "avx512f")]
unsafe fn sha256_block_16way_avx512(st: &mut [__m512i; 8], w: &mut [__m512i; 16]) {
    let mut a: __m512i = st[0];
    let mut b: __m512i = st[1];
    let mut c: __m512i = st[2];
    let mut d: __m512i = st[3];
    let mut e: __m512i = st[4];
    let mut f: __m512i = st[5];
    let mut g: __m512i = st[6];
    let mut h: __m512i = st[7];
    let mut round: usize = 0;
    while round < 64 {
        let mut lane: usize = 0;
        while lane < 16 {
            if round >= 16 {
                let w15: __m512i = w[(lane + 1) & 15];
                let w2: __m512i = w[(lane + 14) & 15];
                let s0: __m512i = _mm512_ternarylogic_epi32::<0x96>(
                    _mm512_ror_epi32::<7>(w15),
                    _mm512_ror_epi32::<18>(w15),
                    _mm512_srli_epi32::<3>(w15),
                );
                let s1: __m512i = _mm512_ternarylogic_epi32::<0x96>(
                    _mm512_ror_epi32::<17>(w2),
                    _mm512_ror_epi32::<19>(w2),
                    _mm512_srli_epi32::<10>(w2),
                );
                w[lane] = _mm512_add_epi32(
                    _mm512_add_epi32(w[lane], s0),
                    _mm512_add_epi32(w[(lane + 9) & 15], s1),
                );
            }
            let s1: __m512i = _mm512_ternarylogic_epi32::<0x96>(
                _mm512_ror_epi32::<6>(e),
                _mm512_ror_epi32::<11>(e),
                _mm512_ror_epi32::<25>(e),
            );
            let ch: __m512i = _mm512_ternarylogic_epi32::<0xCA>(e, f, g);
            let k_v: __m512i = _mm512_set1_epi32(SHA256_K[round + lane] as i32);
            let t1: __m512i = _mm512_add_epi32(
                _mm512_add_epi32(h, s1),
                _mm512_add_epi32(ch, _mm512_add_epi32(k_v, w[lane])),
            );
            let s0: __m512i = _mm512_ternarylogic_epi32::<0x96>(
                _mm512_ror_epi32::<2>(a),
                _mm512_ror_epi32::<13>(a),
                _mm512_ror_epi32::<22>(a),
            );
            let maj: __m512i = _mm512_ternarylogic_epi32::<0xE8>(a, b, c);
            let t2: __m512i = _mm512_add_epi32(s0, maj);
            h = g;
            g = f;
            f = e;
            e = _mm512_add_epi32(d, t1);
            d = c;
            c = b;
            b = a;
            a = _mm512_add_epi32(t1, t2);
            lane += 1;
        }
        round += 16;
    }
    st[0] = _mm512_add_epi32(st[0], a);
    st[1] = _mm512_add_epi32(st[1], b);
    st[2] = _mm512_add_epi32(st[2], c);
    st[3] = _mm512_add_epi32(st[3], d);
    st[4] = _mm512_add_epi32(st[4], e);
    st[5] = _mm512_add_epi32(st[5], f);
    st[6] = _mm512_add_epi32(st[6], g);
    st[7] = _mm512_add_epi32(st[7], h);
}

/// Transposes sixteen 64-byte blocks into sixteen 16-lane big-endian AVX-512 word vectors.
///
/// # Arguments
///
/// - `&[[u8; 64]; 16]` - Sixteen 64-byte input blocks.
///
/// # Returns
///
/// - `[__m512i; 16]` - Transposed message schedule word vectors.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "avx512f", not(debug_assertions)))]
#[target_feature(enable = "avx512f")]
unsafe fn load_16way_blocks_avx512(blocks: &[[u8; 64]; 16]) -> [__m512i; 16] {
    let mut w: [__m512i; 16] = [_mm512_set1_epi32(0); 16];
    let mut wi: usize = 0;
    while wi < 16 {
        let o: usize = wi * 4;
        unsafe {
            w[wi] = _mm512_setr_epi32(
                u32::from_be(read_unaligned(blocks[0].as_ptr().add(o).cast::<u32>())) as i32,
                u32::from_be(read_unaligned(blocks[1].as_ptr().add(o).cast::<u32>())) as i32,
                u32::from_be(read_unaligned(blocks[2].as_ptr().add(o).cast::<u32>())) as i32,
                u32::from_be(read_unaligned(blocks[3].as_ptr().add(o).cast::<u32>())) as i32,
                u32::from_be(read_unaligned(blocks[4].as_ptr().add(o).cast::<u32>())) as i32,
                u32::from_be(read_unaligned(blocks[5].as_ptr().add(o).cast::<u32>())) as i32,
                u32::from_be(read_unaligned(blocks[6].as_ptr().add(o).cast::<u32>())) as i32,
                u32::from_be(read_unaligned(blocks[7].as_ptr().add(o).cast::<u32>())) as i32,
                u32::from_be(read_unaligned(blocks[8].as_ptr().add(o).cast::<u32>())) as i32,
                u32::from_be(read_unaligned(blocks[9].as_ptr().add(o).cast::<u32>())) as i32,
                u32::from_be(read_unaligned(blocks[10].as_ptr().add(o).cast::<u32>())) as i32,
                u32::from_be(read_unaligned(blocks[11].as_ptr().add(o).cast::<u32>())) as i32,
                u32::from_be(read_unaligned(blocks[12].as_ptr().add(o).cast::<u32>())) as i32,
                u32::from_be(read_unaligned(blocks[13].as_ptr().add(o).cast::<u32>())) as i32,
                u32::from_be(read_unaligned(blocks[14].as_ptr().add(o).cast::<u32>())) as i32,
                u32::from_be(read_unaligned(blocks[15].as_ptr().add(o).cast::<u32>())) as i32,
            );
        }
        wi += 1;
    }
    w
}

/// Verifies sixteen canonical `(ts_prefix, payload, sig_hex)` webhooks simultaneously using 16-way AVX-512F SHA-256.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner HMAC midstate.
/// - `&[u32; 8]` - Precomputed outer HMAC midstate.
/// - `&[[u8; 11]; 16]` - Sixteen 11-byte `"{timestamp}."` prefixes.
/// - `[&[u8]; 16]` - Sixteen webhook payload byte slices.
/// - `[&[u8; DIGEST_HEX_CHARS]; 16]` - Sixteen candidate 64-byte lowercase hex signatures.
///
/// # Returns
///
/// - `[bool; 16]` - Constant-time verification outcomes for all sixteen webhooks.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "avx512f", not(debug_assertions)))]
#[target_feature(enable = "avx512f")]
pub(crate) unsafe fn hmac_sha256_two_parts_verify_16_avx512(
    inner: &[u32; 8],
    outer: &[u32; 8],
    prefixes: &[[u8; 11]; 16],
    payloads: [&[u8]; 16],
    sigs: [&[u8; DIGEST_HEX_CHARS]; 16],
) -> [bool; 16] {
    let mut common_blocks: usize = usize::MAX;
    let mut all_same_blocks: bool = true;
    let mut all_short_tail: bool = true;
    let first_blks: usize = (11 + payloads[0].len()) / 64;
    let mut lane: usize = 0;
    while lane < 16 {
        let total: usize = 11 + payloads[lane].len();
        let blks: usize = total / 64;
        let rem: usize = total - blks * 64;
        if blks < common_blocks {
            common_blocks = blks;
        }
        if blks != first_blks {
            all_same_blocks = false;
        }
        if rem >= 56 {
            all_short_tail = false;
        }
        lane += 1;
    }
    let mut st: [__m512i; 8] = [
        _mm512_set1_epi32(inner[0] as i32),
        _mm512_set1_epi32(inner[1] as i32),
        _mm512_set1_epi32(inner[2] as i32),
        _mm512_set1_epi32(inner[3] as i32),
        _mm512_set1_epi32(inner[4] as i32),
        _mm512_set1_epi32(inner[5] as i32),
        _mm512_set1_epi32(inner[6] as i32),
        _mm512_set1_epi32(inner[7] as i32),
    ];
    if common_blocks > 0 {
        let mut blk0: [[u8; 64]; 16] = [[0u8; 64]; 16];
        let mut l: usize = 0;
        while l < 16 {
            blk0[l][..11].copy_from_slice(&prefixes[l]);
            blk0[l][11..64].copy_from_slice(&payloads[l][..53]);
            l += 1;
        }
        let mut w0: [__m512i; 16] = unsafe { load_16way_blocks_avx512(&blk0) };
        unsafe {
            sha256_block_16way_avx512(&mut st, &mut w0);
        }
        let mut b: usize = 1;
        while b < common_blocks {
            let p_off: usize = 53 + (b - 1) * 64;
            let mut w: [__m512i; 16] = [_mm512_set1_epi32(0); 16];
            let mut wi: usize = 0;
            while wi < 16 {
                let o: usize = p_off + wi * 4;
                unsafe {
                    w[wi] = _mm512_setr_epi32(
                        u32::from_be(read_unaligned(payloads[0].as_ptr().add(o).cast::<u32>()))
                            as i32,
                        u32::from_be(read_unaligned(payloads[1].as_ptr().add(o).cast::<u32>()))
                            as i32,
                        u32::from_be(read_unaligned(payloads[2].as_ptr().add(o).cast::<u32>()))
                            as i32,
                        u32::from_be(read_unaligned(payloads[3].as_ptr().add(o).cast::<u32>()))
                            as i32,
                        u32::from_be(read_unaligned(payloads[4].as_ptr().add(o).cast::<u32>()))
                            as i32,
                        u32::from_be(read_unaligned(payloads[5].as_ptr().add(o).cast::<u32>()))
                            as i32,
                        u32::from_be(read_unaligned(payloads[6].as_ptr().add(o).cast::<u32>()))
                            as i32,
                        u32::from_be(read_unaligned(payloads[7].as_ptr().add(o).cast::<u32>()))
                            as i32,
                        u32::from_be(read_unaligned(payloads[8].as_ptr().add(o).cast::<u32>()))
                            as i32,
                        u32::from_be(read_unaligned(payloads[9].as_ptr().add(o).cast::<u32>()))
                            as i32,
                        u32::from_be(read_unaligned(payloads[10].as_ptr().add(o).cast::<u32>()))
                            as i32,
                        u32::from_be(read_unaligned(payloads[11].as_ptr().add(o).cast::<u32>()))
                            as i32,
                        u32::from_be(read_unaligned(payloads[12].as_ptr().add(o).cast::<u32>()))
                            as i32,
                        u32::from_be(read_unaligned(payloads[13].as_ptr().add(o).cast::<u32>()))
                            as i32,
                        u32::from_be(read_unaligned(payloads[14].as_ptr().add(o).cast::<u32>()))
                            as i32,
                        u32::from_be(read_unaligned(payloads[15].as_ptr().add(o).cast::<u32>()))
                            as i32,
                    );
                }
                wi += 1;
            }
            unsafe {
                sha256_block_16way_avx512(&mut st, &mut w);
            }
            b += 1;
        }
    }
    let mut outer_w: [__m512i; 16] = [_mm512_set1_epi32(0); 16];
    if all_same_blocks && all_short_tail {
        let mut tails: [[u8; 64]; 16] = [[0u8; 64]; 16];
        let mut l: usize = 0;
        while l < 16 {
            let total: usize = 11 + payloads[l].len();
            let rem_len: usize = total - common_blocks * 64;
            if common_blocks == 0 {
                tails[l][..11].copy_from_slice(&prefixes[l]);
                tails[l][11..total].copy_from_slice(payloads[l]);
            } else {
                let p_off: usize = 53 + (common_blocks - 1) * 64;
                tails[l][..rem_len].copy_from_slice(&payloads[l][p_off..]);
            }
            tails[l][rem_len] = 0x80;
            let bits: u64 = ((64 + total) as u64) * 8;
            tails[l][56..64].copy_from_slice(&bits.to_be_bytes());
            l += 1;
        }
        let mut wt: [__m512i; 16] = unsafe { load_16way_blocks_avx512(&tails) };
        unsafe {
            sha256_block_16way_avx512(&mut st, &mut wt);
        }
        let mut wi: usize = 0;
        while wi < 8 {
            outer_w[wi] = st[wi];
            wi += 1;
        }
    } else {
        let mut transposed: [[u32; 16]; 8] = [[0u32; 16]; 8];
        let mut wi: usize = 0;
        while wi < 8 {
            unsafe {
                _mm512_storeu_si512(transposed[wi].as_mut_ptr().cast::<__m512i>(), st[wi]);
            }
            wi += 1;
        }
        let mut inner_states: [[u32; 8]; 16] = [[0u32; 8]; 16];
        let mut l: usize = 0;
        while l < 16 {
            let mut lane_st: [u32; 8] = [
                transposed[0][l],
                transposed[1][l],
                transposed[2][l],
                transposed[3][l],
                transposed[4][l],
                transposed[5][l],
                transposed[6][l],
                transposed[7][l],
            ];
            let total: usize = 11 + payloads[l].len();
            let mut buf: [u8; 64] = [0u8; 64];
            let rem_len: usize = if common_blocks == 0 {
                if total >= 64 {
                    buf[..11].copy_from_slice(&prefixes[l]);
                    buf[11..64].copy_from_slice(&payloads[l][..53]);
                    sha256_compress(&mut lane_st, &buf);
                    let (chunks, tail): (&[[u8; 64]], &[u8]) = payloads[l][53..].as_chunks::<64>();
                    for ch in chunks {
                        sha256_compress(&mut lane_st, ch);
                    }
                    buf = [0u8; 64];
                    buf[..tail.len()].copy_from_slice(tail);
                    tail.len()
                } else {
                    buf[..11].copy_from_slice(&prefixes[l]);
                    buf[11..total].copy_from_slice(payloads[l]);
                    total
                }
            } else {
                let p_off: usize = 53 + (common_blocks - 1) * 64;
                let (chunks, tail): (&[[u8; 64]], &[u8]) = payloads[l][p_off..].as_chunks::<64>();
                for ch in chunks {
                    sha256_compress(&mut lane_st, ch);
                }
                buf[..tail.len()].copy_from_slice(tail);
                tail.len()
            };
            buf[rem_len] = 0x80;
            if rem_len >= 56 {
                sha256_compress(&mut lane_st, &buf);
                buf = [0u8; 64];
            }
            let bits: u64 = ((64 + total) as u64) * 8;
            buf[56..64].copy_from_slice(&bits.to_be_bytes());
            sha256_compress(&mut lane_st, &buf);
            inner_states[l] = lane_st;
            l += 1;
        }
        let mut wj: usize = 0;
        while wj < 8 {
            outer_w[wj] = _mm512_setr_epi32(
                inner_states[0][wj] as i32,
                inner_states[1][wj] as i32,
                inner_states[2][wj] as i32,
                inner_states[3][wj] as i32,
                inner_states[4][wj] as i32,
                inner_states[5][wj] as i32,
                inner_states[6][wj] as i32,
                inner_states[7][wj] as i32,
                inner_states[8][wj] as i32,
                inner_states[9][wj] as i32,
                inner_states[10][wj] as i32,
                inner_states[11][wj] as i32,
                inner_states[12][wj] as i32,
                inner_states[13][wj] as i32,
                inner_states[14][wj] as i32,
                inner_states[15][wj] as i32,
            );
            wj += 1;
        }
    }
    outer_w[8] = _mm512_set1_epi32(0x8000_0000u32 as i32);
    outer_w[15] = _mm512_set1_epi32(768);
    let mut out_st: [__m512i; 8] = [
        _mm512_set1_epi32(outer[0] as i32),
        _mm512_set1_epi32(outer[1] as i32),
        _mm512_set1_epi32(outer[2] as i32),
        _mm512_set1_epi32(outer[3] as i32),
        _mm512_set1_epi32(outer[4] as i32),
        _mm512_set1_epi32(outer[5] as i32),
        _mm512_set1_epi32(outer[6] as i32),
        _mm512_set1_epi32(outer[7] as i32),
    ];
    unsafe {
        sha256_block_16way_avx512(&mut out_st, &mut outer_w);
    }
    let mut out_words: [[u32; 16]; 8] = [[0u32; 16]; 8];
    let mut wi: usize = 0;
    while wi < 8 {
        unsafe {
            _mm512_storeu_si512(out_words[wi].as_mut_ptr().cast::<__m512i>(), out_st[wi]);
        }
        wi += 1;
    }
    let mut results: [bool; 16] = [false; 16];
    let mut l: usize = 0;
    while l < 16 {
        let mut digest: [u8; DIGEST_RAW_BYTES] = [0u8; DIGEST_RAW_BYTES];
        let mut wj: usize = 0;
        while wj < 8 {
            digest[wj * 4..wj * 4 + 4].copy_from_slice(&out_words[wj][l].to_be_bytes());
            wj += 1;
        }
        let expected: [u8; DIGEST_HEX_CHARS] = encode_hex_32(&digest);
        results[l] = constant_time_eq_64(&expected, sigs[l]);
        l += 1;
    }
    results
}

/// Rotates all eight 32-bit lanes of an AVX2 register right by `R` bits (`L == 32 - R`).
///
/// # Arguments
///
/// - `__m256i` - Input 8-lane `u32` vector.
///
/// # Returns
///
/// - `__m256i` - Rotated 8-lane `u32` vector.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "avx2", not(debug_assertions)))]
#[target_feature(enable = "avx2")]
unsafe fn rotr32_avx2<const R: i32, const L: i32>(x: __m256i) -> __m256i {
    _mm256_or_si256(_mm256_srli_epi32::<R>(x), _mm256_slli_epi32::<L>(x))
}

/// Compresses eight transposed 64-byte SHA-256 blocks simultaneously using 8-lane AVX2 arithmetic.
///
/// # Arguments
///
/// - `&mut [__m256i; 8]` - Transposed 8-lane working SHA-256 state `[a..h]`.
/// - `&mut [__m256i; 16]` - Transposed 16-word message schedule `W[0..16]`.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "avx2", not(debug_assertions)))]
#[target_feature(enable = "avx2")]
unsafe fn sha256_block_8way_avx2(st: &mut [__m256i; 8], w: &mut [__m256i; 16]) {
    let mut a: __m256i = st[0];
    let mut b: __m256i = st[1];
    let mut c: __m256i = st[2];
    let mut d: __m256i = st[3];
    let mut e: __m256i = st[4];
    let mut f: __m256i = st[5];
    let mut g: __m256i = st[6];
    let mut h: __m256i = st[7];
    let mut round: usize = 0;
    while round < 64 {
        let mut lane: usize = 0;
        while lane < 16 {
            if round >= 16 {
                let w15: __m256i = w[(lane + 1) & 15];
                let w2: __m256i = w[(lane + 14) & 15];
                let s0: __m256i = _mm256_xor_si256(
                    _mm256_xor_si256(unsafe { rotr32_avx2::<7, 25>(w15) }, unsafe {
                        rotr32_avx2::<18, 14>(w15)
                    }),
                    _mm256_srli_epi32::<3>(w15),
                );
                let s1: __m256i = _mm256_xor_si256(
                    _mm256_xor_si256(unsafe { rotr32_avx2::<17, 15>(w2) }, unsafe {
                        rotr32_avx2::<19, 13>(w2)
                    }),
                    _mm256_srli_epi32::<10>(w2),
                );
                w[lane] = _mm256_add_epi32(
                    _mm256_add_epi32(w[lane], s0),
                    _mm256_add_epi32(w[(lane + 9) & 15], s1),
                );
            }
            let s1: __m256i = _mm256_xor_si256(
                _mm256_xor_si256(unsafe { rotr32_avx2::<6, 26>(e) }, unsafe {
                    rotr32_avx2::<11, 21>(e)
                }),
                unsafe { rotr32_avx2::<25, 7>(e) },
            );
            let ch: __m256i = _mm256_xor_si256(_mm256_and_si256(e, f), _mm256_andnot_si256(e, g));
            let k_v: __m256i = _mm256_set1_epi32(SHA256_K[round + lane] as i32);
            let t1: __m256i = _mm256_add_epi32(
                _mm256_add_epi32(h, s1),
                _mm256_add_epi32(ch, _mm256_add_epi32(k_v, w[lane])),
            );
            let s0: __m256i = _mm256_xor_si256(
                _mm256_xor_si256(unsafe { rotr32_avx2::<2, 30>(a) }, unsafe {
                    rotr32_avx2::<13, 19>(a)
                }),
                unsafe { rotr32_avx2::<22, 10>(a) },
            );
            let maj: __m256i = _mm256_xor_si256(
                _mm256_and_si256(a, b),
                _mm256_xor_si256(_mm256_and_si256(a, c), _mm256_and_si256(b, c)),
            );
            let t2: __m256i = _mm256_add_epi32(s0, maj);
            h = g;
            g = f;
            f = e;
            e = _mm256_add_epi32(d, t1);
            d = c;
            c = b;
            b = a;
            a = _mm256_add_epi32(t1, t2);
            lane += 1;
        }
        round += 16;
    }
    st[0] = _mm256_add_epi32(st[0], a);
    st[1] = _mm256_add_epi32(st[1], b);
    st[2] = _mm256_add_epi32(st[2], c);
    st[3] = _mm256_add_epi32(st[3], d);
    st[4] = _mm256_add_epi32(st[4], e);
    st[5] = _mm256_add_epi32(st[5], f);
    st[6] = _mm256_add_epi32(st[6], g);
    st[7] = _mm256_add_epi32(st[7], h);
}

/// Transposes eight 64-byte blocks into sixteen 8-lane big-endian AVX2 word vectors.
///
/// # Arguments
///
/// - `&[[u8; 64]; 8]` - Eight 64-byte input blocks.
///
/// # Returns
///
/// - `[__m256i; 16]` - Transposed message schedule word vectors.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "avx2", not(debug_assertions)))]
#[target_feature(enable = "avx2")]
unsafe fn load_8way_blocks_avx2(blocks: &[[u8; 64]; 8]) -> [__m256i; 16] {
    let mut w: [__m256i; 16] = [_mm256_set1_epi32(0); 16];
    let mut wi: usize = 0;
    while wi < 16 {
        let o: usize = wi * 4;
        unsafe {
            w[wi] = _mm256_setr_epi32(
                u32::from_be(read_unaligned(blocks[0].as_ptr().add(o).cast::<u32>())) as i32,
                u32::from_be(read_unaligned(blocks[1].as_ptr().add(o).cast::<u32>())) as i32,
                u32::from_be(read_unaligned(blocks[2].as_ptr().add(o).cast::<u32>())) as i32,
                u32::from_be(read_unaligned(blocks[3].as_ptr().add(o).cast::<u32>())) as i32,
                u32::from_be(read_unaligned(blocks[4].as_ptr().add(o).cast::<u32>())) as i32,
                u32::from_be(read_unaligned(blocks[5].as_ptr().add(o).cast::<u32>())) as i32,
                u32::from_be(read_unaligned(blocks[6].as_ptr().add(o).cast::<u32>())) as i32,
                u32::from_be(read_unaligned(blocks[7].as_ptr().add(o).cast::<u32>())) as i32,
            );
        }
        wi += 1;
    }
    w
}

/// Verifies eight canonical `(ts_prefix, payload, sig_hex)` webhooks simultaneously using 8-way AVX2 SHA-256.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner HMAC midstate.
/// - `&[u32; 8]` - Precomputed outer HMAC midstate.
/// - `&[[u8; 11]; 8]` - Eight 11-byte `"{timestamp}."` prefixes.
/// - `[&[u8]; 8]` - Eight webhook payload byte slices.
/// - `[&[u8; DIGEST_HEX_CHARS]; 8]` - Eight candidate 64-byte lowercase hex signatures.
///
/// # Returns
///
/// - `[bool; 8]` - Constant-time verification outcomes for all eight webhooks.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "avx2", not(debug_assertions)))]
#[target_feature(enable = "avx2")]
pub(crate) unsafe fn hmac_sha256_two_parts_verify_8_avx2(
    inner: &[u32; 8],
    outer: &[u32; 8],
    prefixes: &[[u8; 11]; 8],
    payloads: [&[u8]; 8],
    sigs: [&[u8; DIGEST_HEX_CHARS]; 8],
) -> [bool; 8] {
    let mut common_blocks: usize = usize::MAX;
    let mut all_same_blocks: bool = true;
    let mut all_short_tail: bool = true;
    let first_blks: usize = (11 + payloads[0].len()) / 64;
    let mut lane: usize = 0;
    while lane < 8 {
        let total: usize = 11 + payloads[lane].len();
        let blks: usize = total / 64;
        let rem: usize = total - blks * 64;
        if blks < common_blocks {
            common_blocks = blks;
        }
        if blks != first_blks {
            all_same_blocks = false;
        }
        if rem >= 56 {
            all_short_tail = false;
        }
        lane += 1;
    }
    let mut st: [__m256i; 8] = [
        _mm256_set1_epi32(inner[0] as i32),
        _mm256_set1_epi32(inner[1] as i32),
        _mm256_set1_epi32(inner[2] as i32),
        _mm256_set1_epi32(inner[3] as i32),
        _mm256_set1_epi32(inner[4] as i32),
        _mm256_set1_epi32(inner[5] as i32),
        _mm256_set1_epi32(inner[6] as i32),
        _mm256_set1_epi32(inner[7] as i32),
    ];
    if common_blocks > 0 {
        let mut blk0: [[u8; 64]; 8] = [[0u8; 64]; 8];
        let mut l: usize = 0;
        while l < 8 {
            blk0[l][..11].copy_from_slice(&prefixes[l]);
            blk0[l][11..64].copy_from_slice(&payloads[l][..53]);
            l += 1;
        }
        let mut w0: [__m256i; 16] = unsafe { load_8way_blocks_avx2(&blk0) };
        unsafe {
            sha256_block_8way_avx2(&mut st, &mut w0);
        }
        let mut b: usize = 1;
        while b < common_blocks {
            let p_off: usize = 53 + (b - 1) * 64;
            let mut w: [__m256i; 16] = [_mm256_set1_epi32(0); 16];
            let mut wi: usize = 0;
            while wi < 16 {
                let o: usize = p_off + wi * 4;
                unsafe {
                    w[wi] = _mm256_setr_epi32(
                        u32::from_be(read_unaligned(payloads[0].as_ptr().add(o).cast::<u32>()))
                            as i32,
                        u32::from_be(read_unaligned(payloads[1].as_ptr().add(o).cast::<u32>()))
                            as i32,
                        u32::from_be(read_unaligned(payloads[2].as_ptr().add(o).cast::<u32>()))
                            as i32,
                        u32::from_be(read_unaligned(payloads[3].as_ptr().add(o).cast::<u32>()))
                            as i32,
                        u32::from_be(read_unaligned(payloads[4].as_ptr().add(o).cast::<u32>()))
                            as i32,
                        u32::from_be(read_unaligned(payloads[5].as_ptr().add(o).cast::<u32>()))
                            as i32,
                        u32::from_be(read_unaligned(payloads[6].as_ptr().add(o).cast::<u32>()))
                            as i32,
                        u32::from_be(read_unaligned(payloads[7].as_ptr().add(o).cast::<u32>()))
                            as i32,
                    );
                }
                wi += 1;
            }
            unsafe {
                sha256_block_8way_avx2(&mut st, &mut w);
            }
            b += 1;
        }
    }
    let mut outer_w: [__m256i; 16] = [_mm256_set1_epi32(0); 16];
    if all_same_blocks && all_short_tail {
        let mut tails: [[u8; 64]; 8] = [[0u8; 64]; 8];
        let mut l: usize = 0;
        while l < 8 {
            let total: usize = 11 + payloads[l].len();
            let rem_len: usize = total - common_blocks * 64;
            if common_blocks == 0 {
                tails[l][..11].copy_from_slice(&prefixes[l]);
                tails[l][11..total].copy_from_slice(payloads[l]);
            } else {
                let p_off: usize = 53 + (common_blocks - 1) * 64;
                tails[l][..rem_len].copy_from_slice(&payloads[l][p_off..]);
            }
            tails[l][rem_len] = 0x80;
            let bits: u64 = ((64 + total) as u64) * 8;
            tails[l][56..64].copy_from_slice(&bits.to_be_bytes());
            l += 1;
        }
        let mut wt: [__m256i; 16] = unsafe { load_8way_blocks_avx2(&tails) };
        unsafe {
            sha256_block_8way_avx2(&mut st, &mut wt);
        }
        let mut wi: usize = 0;
        while wi < 8 {
            outer_w[wi] = st[wi];
            wi += 1;
        }
    } else {
        let mut transposed: [[u32; 8]; 8] = [[0u32; 8]; 8];
        let mut wi: usize = 0;
        while wi < 8 {
            unsafe {
                _mm256_storeu_si256(transposed[wi].as_mut_ptr().cast::<__m256i>(), st[wi]);
            }
            wi += 1;
        }
        let mut inner_states: [[u32; 8]; 8] = [[0u32; 8]; 8];
        let mut l: usize = 0;
        while l < 8 {
            let mut lane_st: [u32; 8] = [
                transposed[0][l],
                transposed[1][l],
                transposed[2][l],
                transposed[3][l],
                transposed[4][l],
                transposed[5][l],
                transposed[6][l],
                transposed[7][l],
            ];
            let total: usize = 11 + payloads[l].len();
            let mut buf: [u8; 64] = [0u8; 64];
            let rem_len: usize = if common_blocks == 0 {
                if total >= 64 {
                    buf[..11].copy_from_slice(&prefixes[l]);
                    buf[11..64].copy_from_slice(&payloads[l][..53]);
                    sha256_compress(&mut lane_st, &buf);
                    let (chunks, tail): (&[[u8; 64]], &[u8]) = payloads[l][53..].as_chunks::<64>();
                    for ch in chunks {
                        sha256_compress(&mut lane_st, ch);
                    }
                    buf = [0u8; 64];
                    buf[..tail.len()].copy_from_slice(tail);
                    tail.len()
                } else {
                    buf[..11].copy_from_slice(&prefixes[l]);
                    buf[11..total].copy_from_slice(payloads[l]);
                    total
                }
            } else {
                let p_off: usize = 53 + (common_blocks - 1) * 64;
                let (chunks, tail): (&[[u8; 64]], &[u8]) = payloads[l][p_off..].as_chunks::<64>();
                for ch in chunks {
                    sha256_compress(&mut lane_st, ch);
                }
                buf[..tail.len()].copy_from_slice(tail);
                tail.len()
            };
            buf[rem_len] = 0x80;
            if rem_len >= 56 {
                sha256_compress(&mut lane_st, &buf);
                buf = [0u8; 64];
            }
            let bits: u64 = ((64 + total) as u64) * 8;
            buf[56..64].copy_from_slice(&bits.to_be_bytes());
            sha256_compress(&mut lane_st, &buf);
            inner_states[l] = lane_st;
            l += 1;
        }
        let mut wj: usize = 0;
        while wj < 8 {
            outer_w[wj] = _mm256_setr_epi32(
                inner_states[0][wj] as i32,
                inner_states[1][wj] as i32,
                inner_states[2][wj] as i32,
                inner_states[3][wj] as i32,
                inner_states[4][wj] as i32,
                inner_states[5][wj] as i32,
                inner_states[6][wj] as i32,
                inner_states[7][wj] as i32,
            );
            wj += 1;
        }
    }
    outer_w[8] = _mm256_set1_epi32(0x8000_0000u32 as i32);
    outer_w[15] = _mm256_set1_epi32(768);
    let mut out_st: [__m256i; 8] = [
        _mm256_set1_epi32(outer[0] as i32),
        _mm256_set1_epi32(outer[1] as i32),
        _mm256_set1_epi32(outer[2] as i32),
        _mm256_set1_epi32(outer[3] as i32),
        _mm256_set1_epi32(outer[4] as i32),
        _mm256_set1_epi32(outer[5] as i32),
        _mm256_set1_epi32(outer[6] as i32),
        _mm256_set1_epi32(outer[7] as i32),
    ];
    unsafe {
        sha256_block_8way_avx2(&mut out_st, &mut outer_w);
    }
    let mut out_words: [[u32; 8]; 8] = [[0u32; 8]; 8];
    let mut wi: usize = 0;
    while wi < 8 {
        unsafe {
            _mm256_storeu_si256(out_words[wi].as_mut_ptr().cast::<__m256i>(), out_st[wi]);
        }
        wi += 1;
    }
    let mut results: [bool; 8] = [false; 8];
    let mut l: usize = 0;
    while l < 8 {
        let mut digest: [u8; DIGEST_RAW_BYTES] = [0u8; DIGEST_RAW_BYTES];
        let mut wj: usize = 0;
        while wj < 8 {
            digest[wj * 4..wj * 4 + 4].copy_from_slice(&out_words[wj][l].to_be_bytes());
            wj += 1;
        }
        let expected: [u8; DIGEST_HEX_CHARS] = encode_hex_32(&digest);
        results[l] = constant_time_eq_64(&expected, sigs[l]);
        l += 1;
    }
    results
}

/// Executes one scalar SHA-256 round updating the 8-word working state in place.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Working state `[a, b, c, d, e, f, g, h]`.
/// - `u32` - Pre-summed `K[i] + W[i]` term.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
#[cfg(not(all(target_feature = "sha", target_feature = "sse4.1")))]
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
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
#[cfg(not(all(target_feature = "sha", target_feature = "sse4.1")))]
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

/// Loads an 8-word SHA-256 state into Intel SHA-NI `(abef, cdgh)` XMM register layout.
///
/// # Arguments
///
/// - `&[u32; 8]` - Source SHA-256 state vector.
///
/// # Returns
///
/// - `(__m128i, __m128i)` - SHA-NI `(abef, cdgh)` register pair.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
unsafe fn sha256_load_state_x86_sha(state: &[u32; 8]) -> (__m128i, __m128i) {
    unsafe {
        let state_ptr: *const __m128i = state.as_ptr().cast::<__m128i>();
        let tmp_load: __m128i = _mm_loadu_si128(state_ptr);
        let st1_load: __m128i = _mm_loadu_si128(state_ptr.add(1));
        let tmp_shuf: __m128i = _mm_shuffle_epi32(tmp_load, 0xB1);
        let st1_shuf: __m128i = _mm_shuffle_epi32(st1_load, 0x1B);
        (
            _mm_alignr_epi8(tmp_shuf, st1_shuf, 8),
            _mm_blend_epi16(st1_shuf, tmp_shuf, 0xF0),
        )
    }
}

/// Stores Intel SHA-NI `(abef, cdgh)` XMM registers into an 8-word SHA-256 state array.
///
/// # Arguments
///
/// - `__m128i` - SHA-NI `abef` register.
/// - `__m128i` - SHA-NI `cdgh` register.
/// - `&mut [u32; 8]` - Destination SHA-256 state vector.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
unsafe fn sha256_store_state_x86_sha(st0: __m128i, st1: __m128i, state: &mut [u32; 8]) {
    unsafe {
        let out_tmp: __m128i = _mm_shuffle_epi32(st0, 0x1B);
        let out_st1: __m128i = _mm_shuffle_epi32(st1, 0xB1);
        let out_ptr: *mut __m128i = state.as_mut_ptr().cast::<__m128i>();
        _mm_storeu_si128(out_ptr, _mm_blend_epi16(out_tmp, out_st1, 0xF0));
        _mm_storeu_si128(out_ptr.add(1), _mm_alignr_epi8(out_st1, out_tmp, 8));
    }
}

/// Compresses one 64-byte block directly in Intel SHA-NI XMM registers without state memory roundtrips.
///
/// # Arguments
///
/// - `__m128i` - Current `abef` register.
/// - `__m128i` - Current `cdgh` register.
/// - `*const u8` - Pointer to 64 readable input bytes.
/// - `*const __m128i` - Pointer to `SHA256_K`.
/// - `__m128i` - Byte-swap shuffle mask for big-endian `u32` words.
///
/// # Returns
///
/// - `(__m128i, __m128i)` - Updated `(abef, cdgh)` XMM register pair.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
unsafe fn sha256_block_regs_x86_sha(
    abef_save: __m128i,
    cdgh_save: __m128i,
    blk_raw: *const u8,
    k_ptr: *const __m128i,
    shuf_mask: __m128i,
) -> (__m128i, __m128i) {
    unsafe {
        let mut st0: __m128i = abef_save;
        let mut st1: __m128i = cdgh_save;
        let blk_ptr: *const __m128i = blk_raw.cast::<__m128i>();
        let mut m0: __m128i = _mm_shuffle_epi8(_mm_loadu_si128(blk_ptr), shuf_mask);
        let mut m1: __m128i = _mm_shuffle_epi8(_mm_loadu_si128(blk_ptr.add(1)), shuf_mask);
        let mut m2: __m128i = _mm_shuffle_epi8(_mm_loadu_si128(blk_ptr.add(2)), shuf_mask);
        let mut m3: __m128i = _mm_shuffle_epi8(_mm_loadu_si128(blk_ptr.add(3)), shuf_mask);
        let mut round_group: usize = 0;
        while round_group < 12 {
            let mut msg0: __m128i = _mm_add_epi32(m0, _mm_loadu_si128(k_ptr.add(round_group)));
            st1 = _mm_sha256rnds2_epu32(st1, st0, msg0);
            msg0 = _mm_shuffle_epi32(msg0, 0x0E);
            st0 = _mm_sha256rnds2_epu32(st0, st1, msg0);
            m0 = _mm_sha256msg1_epu32(m0, m1);
            m0 = _mm_sha256msg2_epu32(_mm_add_epi32(m0, _mm_alignr_epi8(m3, m2, 4)), m3);
            let mut msg1: __m128i = _mm_add_epi32(m1, _mm_loadu_si128(k_ptr.add(round_group + 1)));
            st1 = _mm_sha256rnds2_epu32(st1, st0, msg1);
            msg1 = _mm_shuffle_epi32(msg1, 0x0E);
            st0 = _mm_sha256rnds2_epu32(st0, st1, msg1);
            m1 = _mm_sha256msg1_epu32(m1, m2);
            m1 = _mm_sha256msg2_epu32(_mm_add_epi32(m1, _mm_alignr_epi8(m0, m3, 4)), m0);
            let mut msg2: __m128i = _mm_add_epi32(m2, _mm_loadu_si128(k_ptr.add(round_group + 2)));
            st1 = _mm_sha256rnds2_epu32(st1, st0, msg2);
            msg2 = _mm_shuffle_epi32(msg2, 0x0E);
            st0 = _mm_sha256rnds2_epu32(st0, st1, msg2);
            m2 = _mm_sha256msg1_epu32(m2, m3);
            m2 = _mm_sha256msg2_epu32(_mm_add_epi32(m2, _mm_alignr_epi8(m1, m0, 4)), m1);
            let mut msg3: __m128i = _mm_add_epi32(m3, _mm_loadu_si128(k_ptr.add(round_group + 3)));
            st1 = _mm_sha256rnds2_epu32(st1, st0, msg3);
            msg3 = _mm_shuffle_epi32(msg3, 0x0E);
            st0 = _mm_sha256rnds2_epu32(st0, st1, msg3);
            m3 = _mm_sha256msg1_epu32(m3, m0);
            m3 = _mm_sha256msg2_epu32(_mm_add_epi32(m3, _mm_alignr_epi8(m2, m1, 4)), m2);
            round_group += 4;
        }
        let mut msg12: __m128i = _mm_add_epi32(m0, _mm_loadu_si128(k_ptr.add(12)));
        st1 = _mm_sha256rnds2_epu32(st1, st0, msg12);
        msg12 = _mm_shuffle_epi32(msg12, 0x0E);
        st0 = _mm_sha256rnds2_epu32(st0, st1, msg12);
        let mut msg13: __m128i = _mm_add_epi32(m1, _mm_loadu_si128(k_ptr.add(13)));
        st1 = _mm_sha256rnds2_epu32(st1, st0, msg13);
        msg13 = _mm_shuffle_epi32(msg13, 0x0E);
        st0 = _mm_sha256rnds2_epu32(st0, st1, msg13);
        let mut msg14: __m128i = _mm_add_epi32(m2, _mm_loadu_si128(k_ptr.add(14)));
        st1 = _mm_sha256rnds2_epu32(st1, st0, msg14);
        msg14 = _mm_shuffle_epi32(msg14, 0x0E);
        st0 = _mm_sha256rnds2_epu32(st0, st1, msg14);
        let mut msg15: __m128i = _mm_add_epi32(m3, _mm_loadu_si128(k_ptr.add(15)));
        st1 = _mm_sha256rnds2_epu32(st1, st0, msg15);
        msg15 = _mm_shuffle_epi32(msg15, 0x0E);
        st0 = _mm_sha256rnds2_epu32(st0, st1, msg15);
        (_mm_add_epi32(st0, abef_save), _mm_add_epi32(st1, cdgh_save))
    }
}

/// Compresses one 64-byte block using x86_64 Intel SHA-NI and SSE4.1 instructions.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Running SHA-256 state.
/// - `&[u8; 64]` - 64-byte input block.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
unsafe fn sha256_compress_x86_sha(state: &mut [u32; 8], block: &[u8; 64]) {
    // SAFETY: Caller confirmed `sha` and `sse4.1` CPU features; pointers cover valid arrays.
    unsafe {
        let shuf_mask: __m128i = _mm_set_epi8(12, 13, 14, 15, 8, 9, 10, 11, 4, 5, 6, 7, 0, 1, 2, 3);
        let k_ptr: *const __m128i = SHA256_K.as_ptr().cast::<__m128i>();
        let (st0, st1): (__m128i, __m128i) = sha256_load_state_x86_sha(state);
        let (out0, out1): (__m128i, __m128i) =
            sha256_block_regs_x86_sha(st0, st1, block.as_ptr(), k_ptr, shuf_mask);
        sha256_store_state_x86_sha(out0, out1, state);
    }
}

/// Computes HMAC-SHA256 over `part1 || part2` keeping SHA-NI state resident in XMM registers.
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
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
unsafe fn hmac_sha256_two_parts_x86_sha(
    mut inner: [u32; 8],
    mut outer: [u32; 8],
    part1: &[u8],
    part2: &[u8],
) -> [u8; DIGEST_RAW_BYTES] {
    let len1: usize = part1.len();
    let len2: usize = part2.len();
    let total_msg: usize = len1 + len2;
    let mut buf: [u8; 64] = [0u8; 64];
    unsafe {
        let shuf_mask: __m128i = _mm_set_epi8(12, 13, 14, 15, 8, 9, 10, 11, 4, 5, 6, 7, 0, 1, 2, 3);
        let k_ptr: *const __m128i = SHA256_K.as_ptr().cast::<__m128i>();
        let (mut st0, mut st1): (__m128i, __m128i) = sha256_load_state_x86_sha(&inner);
        let buf_len: usize = if total_msg >= 64 {
            let take: usize = 64 - len1;
            buf[..len1].copy_from_slice(part1);
            buf[len1..64].copy_from_slice(&part2[..take]);
            (st0, st1) = sha256_block_regs_x86_sha(st0, st1, buf.as_ptr(), k_ptr, shuf_mask);
            let (chunks, tail): (&[[u8; 64]], &[u8]) = part2[take..].as_chunks::<64>();
            for chunk in chunks {
                (st0, st1) = sha256_block_regs_x86_sha(st0, st1, chunk.as_ptr(), k_ptr, shuf_mask);
            }
            buf = [0u8; 64];
            buf[..tail.len()].copy_from_slice(tail);
            tail.len()
        } else {
            buf[..len1].copy_from_slice(part1);
            buf[len1..total_msg].copy_from_slice(part2);
            total_msg
        };
        buf[buf_len] = 0x80;
        if buf_len >= 56 {
            (st0, st1) = sha256_block_regs_x86_sha(st0, st1, buf.as_ptr(), k_ptr, shuf_mask);
            buf = [0u8; 64];
        }
        let total_bits: u64 = ((64 + total_msg) as u64) * 8;
        buf[56..64].copy_from_slice(&total_bits.to_be_bytes());
        (st0, st1) = sha256_block_regs_x86_sha(st0, st1, buf.as_ptr(), k_ptr, shuf_mask);
        sha256_store_state_x86_sha(st0, st1, &mut inner);
        let mut outer_block: [u8; 64] = [0u8; 64];
        let mut i: usize = 0;
        while i < 8 {
            outer_block[i * 4..i * 4 + 4].copy_from_slice(&inner[i].to_be_bytes());
            i += 1;
        }
        outer_block[32..64].copy_from_slice(&SHA256_OUTER_PAD_TAIL);
        let (ost0, ost1): (__m128i, __m128i) = sha256_load_state_x86_sha(&outer);
        let (fin0, fin1): (__m128i, __m128i) =
            sha256_block_regs_x86_sha(ost0, ost1, outer_block.as_ptr(), k_ptr, shuf_mask);
        sha256_store_state_x86_sha(fin0, fin1, &mut outer);
    }
    let mut digest: [u8; DIGEST_RAW_BYTES] = [0u8; DIGEST_RAW_BYTES];
    let mut j: usize = 0;
    while j < 8 {
        digest[j * 4..j * 4 + 4].copy_from_slice(&outer[j].to_be_bytes());
        j += 1;
    }
    digest
}

/// Compresses one 64-byte message block in NEON registers using ARMv8 SHA-2 instructions.
///
/// # Arguments
///
/// - `uint32x4_t` - Current `[a, b, c, d]` state vector.
/// - `uint32x4_t` - Current `[e, f, g, h]` state vector.
/// - `uint32x4_t` - Message words `W[0..4]`.
/// - `uint32x4_t` - Message words `W[4..8]`.
/// - `uint32x4_t` - Message words `W[8..12]`.
/// - `uint32x4_t` - Message words `W[12..16]`.
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `(uint32x4_t, uint32x4_t)` - Updated `(abcd, efgh)` state vectors.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
unsafe fn sha256_block_regs_aarch64(
    abcd0: uint32x4_t,
    efgh0: uint32x4_t,
    mut m0: uint32x4_t,
    mut m1: uint32x4_t,
    mut m2: uint32x4_t,
    mut m3: uint32x4_t,
    kptr: *const u32,
) -> (uint32x4_t, uint32x4_t) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `kptr` points to 64 `u32` constants.
    unsafe {
        let mut abcd: uint32x4_t = abcd0;
        let mut efgh: uint32x4_t = efgh0;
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
        let t12: uint32x4_t = vaddq_u32(m0, vld1q_u32(kptr.add(48)));
        let tmp12: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, t12);
        efgh = vsha256h2q_u32(efgh, tmp12, t12);
        let t13: uint32x4_t = vaddq_u32(m1, vld1q_u32(kptr.add(52)));
        let tmp13: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, t13);
        efgh = vsha256h2q_u32(efgh, tmp13, t13);
        let t14: uint32x4_t = vaddq_u32(m2, vld1q_u32(kptr.add(56)));
        let tmp14: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, t14);
        efgh = vsha256h2q_u32(efgh, tmp14, t14);
        let t15: uint32x4_t = vaddq_u32(m3, vld1q_u32(kptr.add(60)));
        let tmp15: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, t15);
        efgh = vsha256h2q_u32(efgh, tmp15, t15);
        (vaddq_u32(abcd0, abcd), vaddq_u32(efgh0, efgh))
    }
}

/// Loads one 64-byte big-endian block and compresses it in NEON registers.
///
/// # Arguments
///
/// - `uint32x4_t` - Current `[a, b, c, d]` state vector.
/// - `uint32x4_t` - Current `[e, f, g, h]` state vector.
/// - `*const u8` - Pointer to 64 readable input bytes.
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `(uint32x4_t, uint32x4_t)` - Updated `(abcd, efgh)` state vectors.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
unsafe fn sha256_block_ptr_aarch64(
    abcd: uint32x4_t,
    efgh: uint32x4_t,
    bptr: *const u8,
    kptr: *const u32,
) -> (uint32x4_t, uint32x4_t) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support and 64 readable bytes at `bptr`.
    unsafe {
        let m0: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(bptr)));
        let m1: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(bptr.add(16))));
        let m2: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(bptr.add(32))));
        let m3: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(bptr.add(48))));
        sha256_block_regs_aarch64(abcd, efgh, m0, m1, m2, m3, kptr)
    }
}

/// Compresses one 64-byte SHA-256 block using ARMv8 hardware SHA-2 crypto instructions.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Running SHA-256 state.
/// - `&[u8; 64]` - 64-byte input block.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[inline]
unsafe fn sha256_compress_aarch64(state: &mut [u32; 8], block: &[u8; 64]) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support; `state` has 8 words and `block` has 64 bytes.
    unsafe {
        let abcd0: uint32x4_t = vld1q_u32(state.as_ptr());
        let efgh0: uint32x4_t = vld1q_u32(state.as_ptr().add(4));
        let (abcd, efgh): (uint32x4_t, uint32x4_t) =
            sha256_block_ptr_aarch64(abcd0, efgh0, block.as_ptr(), SHA256_K.as_ptr());
        vst1q_u32(state.as_mut_ptr(), abcd);
        vst1q_u32(state.as_mut_ptr().add(4), efgh);
    }
}

/// Compresses one 64-byte SHA-256 block using hardware SHA-2 when available.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Running SHA-256 state.
/// - `&[u8; 64]` - 64-byte input block.
#[inline]
pub(crate) fn sha256_compress(state: &mut [u32; 8], block: &[u8; 64]) {
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(any(target_feature = "sha2", target_os = "macos"))]
    {
        // SAFETY: ARMv8 `sha2` is guaranteed on this target.
        unsafe {
            sha256_compress_aarch64(state, block);
        }
    }
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(not(any(target_feature = "sha2", target_os = "macos")))]
    #[cfg(not(debug_assertions))]
    {
        if has_aarch64_sha2() {
            // SAFETY: Runtime check confirmed ARMv8 `sha2` support.
            unsafe {
                sha256_compress_aarch64(state, block);
            }
            return;
        }
        sha256_compress_scalar(state, block);
    }
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(not(any(target_feature = "sha2", target_os = "macos")))]
    #[cfg(debug_assertions)]
    {
        sha256_compress_scalar(state, block);
    }
    #[cfg(target_arch = "x86_64")]
    #[cfg(target_feature = "sha")]
    #[cfg(target_feature = "sse4.1")]
    {
        // SAFETY: Compile-time features guarantee `sha` and `sse4.1`.
        unsafe {
            sha256_compress_x86_sha(state, block);
        }
    }
    #[cfg(target_arch = "x86_64")]
    #[cfg(not(all(target_feature = "sha", target_feature = "sse4.1")))]
    #[cfg(not(debug_assertions))]
    {
        if has_x86_sha() {
            // SAFETY: Runtime check confirmed `sha` and `sse4.1`.
            unsafe {
                sha256_compress_x86_sha(state, block);
            }
            return;
        }
        sha256_compress_scalar(state, block);
    }
    #[cfg(target_arch = "x86_64")]
    #[cfg(not(all(target_feature = "sha", target_feature = "sse4.1")))]
    #[cfg(debug_assertions)]
    {
        sha256_compress_scalar(state, block);
    }
    #[cfg(not(target_arch = "x86_64"))]
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    {
        sha256_compress_scalar(state, block);
    }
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

/// Copies `len <= 64` bytes inline without calling libc `memcpy` so NEON registers stay live.
///
/// # Arguments
///
/// - `*const u8` - Source byte pointer.
/// - `*mut u8` - Non-overlapping destination byte pointer.
/// - `usize` - Byte count in `0..=64`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
unsafe fn copy_short_le64(src: *const u8, dst: *mut u8, len: usize) {
    // SAFETY: Caller guarantees `len <= 64`, `src` is readable for `len`, and `dst` is writable for `len`.
    unsafe {
        if len >= 32 {
            vst1q_u8(dst, vld1q_u8(src));
            vst1q_u8(dst.add(16), vld1q_u8(src.add(16)));
            vst1q_u8(dst.add(len - 32), vld1q_u8(src.add(len - 32)));
            vst1q_u8(dst.add(len - 16), vld1q_u8(src.add(len - 16)));
        } else if len >= 16 {
            vst1q_u8(dst, vld1q_u8(src));
            vst1q_u8(dst.add(len - 16), vld1q_u8(src.add(len - 16)));
        } else if len >= 8 {
            write_unaligned(dst.cast::<u64>(), read_unaligned(src.cast::<u64>()));
            write_unaligned(
                dst.add(len - 8).cast::<u64>(),
                read_unaligned(src.add(len - 8).cast::<u64>()),
            );
        } else if len >= 4 {
            write_unaligned(dst.cast::<u32>(), read_unaligned(src.cast::<u32>()));
            write_unaligned(
                dst.add(len - 4).cast::<u32>(),
                read_unaligned(src.add(len - 4).cast::<u32>()),
            );
        } else if len > 0 {
            *dst = *src;
            *dst.add(len >> 1) = *src.add(len >> 1);
            *dst.add(len - 1) = *src.add(len - 1);
        }
    }
}

/// Computes HMAC-SHA256 over `part1 || part2` directly in NEON registers using ARMv8 SHA-2.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner pad midstate.
/// - `&[u32; 8]` - Precomputed outer pad midstate.
/// - `&[u8]` - Short prefix slice (`"{timestamp}."`, length `< 64`).
/// - `&[u8]` - Webhook payload bytes.
///
/// # Returns
///
/// - `(uint32x4_t, uint32x4_t)` - Final HMAC-SHA256 `(abcd, efgh)` words.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[inline]
unsafe fn hmac_sha256_two_parts_regs_aarch64(
    inner: &[u32; 8],
    outer: &[u32; 8],
    part1: &[u8],
    part2: &[u8],
) -> (uint32x4_t, uint32x4_t) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support; `part1.len() <= 24 < 64`.
    unsafe {
        let kptr: *const u32 = black_box(SHA256_K.as_ptr());
        let mut abcd: uint32x4_t = vld1q_u32(inner.as_ptr());
        let mut efgh: uint32x4_t = vld1q_u32(inner.as_ptr().add(4));
        let len1: usize = part1.len();
        let len2: usize = part2.len();
        let total_msg: usize = len1 + len2;
        let total_bits: u64 = ((64 + total_msg) as u64) * 8;
        let mut buf_uninit: MaybeUninit<[u8; 64]> = MaybeUninit::uninit();
        let buf_ptr: *mut u8 = buf_uninit.as_mut_ptr().cast::<u8>();
        let tail_len: usize;
        if total_msg >= 64 {
            let take: usize = 64 - len1;
            copy_short_le64(part1.as_ptr(), buf_ptr, len1);
            copy_short_le64(part2.as_ptr(), buf_ptr.add(len1), take);
            (abcd, efgh) = sha256_block_ptr_aarch64(abcd, efgh, buf_ptr, kptr);
            let rest: &[u8] = &part2[take..];
            let (chunks, tail): (&[[u8; 64]], &[u8]) = rest.as_chunks::<64>();
            for chunk in chunks {
                (abcd, efgh) = sha256_block_ptr_aarch64(abcd, efgh, chunk.as_ptr(), kptr);
            }
            tail_len = tail.len();
            if tail_len == 0 {
                let zero: uint32x4_t = vdupq_n_u32(0);
                let p0: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
                let p3: uint32x4_t = vsetq_lane_u32(
                    total_bits as u32,
                    vsetq_lane_u32((total_bits >> 32) as u32, zero, 2),
                    3,
                );
                (abcd, efgh) = sha256_block_regs_aarch64(abcd, efgh, p0, zero, zero, p3, kptr);
                let out_abcd: uint32x4_t = vld1q_u32(outer.as_ptr());
                let out_efgh: uint32x4_t = vld1q_u32(outer.as_ptr().add(4));
                let pad3: uint32x4_t = vsetq_lane_u32(768, zero, 3);
                return sha256_block_regs_aarch64(out_abcd, out_efgh, abcd, efgh, p0, pad3, kptr);
            }
            let zero_b: uint8x16_t = vdupq_n_u8(0);
            vst1q_u8(buf_ptr, zero_b);
            vst1q_u8(buf_ptr.add(16), zero_b);
            vst1q_u8(buf_ptr.add(32), zero_b);
            vst1q_u8(buf_ptr.add(48), zero_b);
            copy_short_le64(tail.as_ptr(), buf_ptr, tail_len);
        } else {
            let zero_b: uint8x16_t = vdupq_n_u8(0);
            vst1q_u8(buf_ptr, zero_b);
            vst1q_u8(buf_ptr.add(16), zero_b);
            vst1q_u8(buf_ptr.add(32), zero_b);
            vst1q_u8(buf_ptr.add(48), zero_b);
            copy_short_le64(part1.as_ptr(), buf_ptr, len1);
            copy_short_le64(part2.as_ptr(), buf_ptr.add(len1), len2);
            tail_len = total_msg;
        }
        *buf_ptr.add(tail_len) = 0x80;
        if tail_len >= 56 {
            (abcd, efgh) = sha256_block_ptr_aarch64(abcd, efgh, buf_ptr, kptr);
            let zero: uint32x4_t = vdupq_n_u32(0);
            let p3: uint32x4_t = vsetq_lane_u32(
                total_bits as u32,
                vsetq_lane_u32((total_bits >> 32) as u32, zero, 2),
                3,
            );
            (abcd, efgh) = sha256_block_regs_aarch64(abcd, efgh, zero, zero, zero, p3, kptr);
        } else {
            write_unaligned(buf_ptr.add(56).cast::<u64>(), total_bits.to_be());
            (abcd, efgh) = sha256_block_ptr_aarch64(abcd, efgh, buf_ptr, kptr);
        }
        let out_abcd: uint32x4_t = vld1q_u32(outer.as_ptr());
        let out_efgh: uint32x4_t = vld1q_u32(outer.as_ptr().add(4));
        let zero: uint32x4_t = vdupq_n_u32(0);
        let pad2: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
        let pad3: uint32x4_t = vsetq_lane_u32(768, zero, 3);
        sha256_block_regs_aarch64(out_abcd, out_efgh, abcd, efgh, pad2, pad3, kptr)
    }
}

/// Encodes finalized NEON `(abcd, efgh)` words directly into 64 lowercase ASCII hex bytes at `dst`.
///
/// # Arguments
///
/// - `uint32x4_t` - Final `[a, b, c, d]` state vector.
/// - `uint32x4_t` - Final `[e, f, g, h]` state vector.
/// - `*mut u8` - Destination pointer with at least 64 writable bytes.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
unsafe fn encode_hex_regs_into_aarch64(abcd: uint32x4_t, efgh: uint32x4_t, dst: *mut u8) {
    // SAFETY: Caller guarantees 64 writable bytes at `dst` and NEON is baseline on aarch64.
    unsafe {
        let lut: uint8x16_t = vld1q_u8(HEX_LOWER_LUT.as_ptr());
        let mask_0f: uint8x16_t = vdupq_n_u8(0x0f);
        let b0: uint8x16_t = vrev32q_u8(vreinterpretq_u8_u32(abcd));
        let b1: uint8x16_t = vrev32q_u8(vreinterpretq_u8_u32(efgh));
        let hi0: uint8x16_t = vqtbl1q_u8(lut, vshrq_n_u8(b0, 4));
        let lo0: uint8x16_t = vqtbl1q_u8(lut, vandq_u8(b0, mask_0f));
        let hi1: uint8x16_t = vqtbl1q_u8(lut, vshrq_n_u8(b1, 4));
        let lo1: uint8x16_t = vqtbl1q_u8(lut, vandq_u8(b1, mask_0f));
        vst2q_u8(dst, uint8x16x2_t(hi0, lo0));
        vst2q_u8(dst.add(32), uint8x16x2_t(hi1, lo1));
    }
}

/// Computes HMAC-SHA256 over `part1 || part2` and writes its 64 lowercase hex bytes directly into a new `String`.
///
/// Avoids stack zero-initialization and secondary `Vec` copy on `aarch64` via direct `vst2q_u8` into `Vec::with_capacity(64)`.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner HMAC midstate.
/// - `&[u32; 8]` - Precomputed outer HMAC midstate.
/// - `&[u8]` - First message slice (`"{timestamp}."`).
/// - `&[u8]` - Second message slice (webhook payload).
///
/// # Returns
///
/// - `String` - 64-character lowercase hexadecimal HMAC-SHA256 digest.
#[inline]
pub(crate) fn hmac_sha256_two_parts_hex_string(
    inner: &[u32; 8],
    outer: &[u32; 8],
    part1: &[u8],
    part2: &[u8],
) -> String {
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(any(target_feature = "sha2", target_os = "macos"))]
    {
        let mut out: Vec<u8> = Vec::with_capacity(DIGEST_HEX_CHARS);
        unsafe {
            let (abcd, efgh): (uint32x4_t, uint32x4_t) =
                hmac_sha256_two_parts_regs_aarch64(inner, outer, part1, part2);
            encode_hex_regs_into_aarch64(abcd, efgh, out.as_mut_ptr());
            out.set_len(DIGEST_HEX_CHARS);
            String::from_utf8_unchecked(out)
        }
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
    {
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(not(debug_assertions))]
        if has_aarch64_sha2() {
            let mut out: Vec<u8> = Vec::with_capacity(DIGEST_HEX_CHARS);
            unsafe {
                let (abcd, efgh): (uint32x4_t, uint32x4_t) =
                    hmac_sha256_two_parts_regs_aarch64(inner, outer, part1, part2);
                encode_hex_regs_into_aarch64(abcd, efgh, out.as_mut_ptr());
                out.set_len(DIGEST_HEX_CHARS);
                return String::from_utf8_unchecked(out);
            }
        }
        let digest: [u8; DIGEST_RAW_BYTES] =
            hmac_sha256_two_parts_portable(*inner, *outer, part1, part2);
        let hex: [u8; DIGEST_HEX_CHARS] = encode_hex_32(&digest);
        unsafe { String::from_utf8_unchecked(hex.to_vec()) }
    }
}

/// Loads one 64-byte big-endian block into 4 NEON `u32x4` message schedule vectors.
///
/// # Arguments
///
/// - `*const u8` - Pointer to 64 readable bytes.
///
/// # Returns
///
/// - `[uint32x4_t; 4]` - Four big-endian 32-bit word vectors.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
unsafe fn load_sha256_words_aarch64(ptr: *const u8) -> [uint32x4_t; 4] {
    unsafe {
        [
            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr))),
            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(16)))),
            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(32)))),
            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(48)))),
        ]
    }
}

/// Compresses four independent 64-byte SHA-256 blocks starting from a shared initial state.
///
/// Shares `(init_a, init_e)` across all four streams so live registers fit inside 32 ARM64 NEON
/// registers without stack spills while saturating dual SHA-2 pipelines.
///
/// # Arguments
///
/// - `(uint32x4_t, uint32x4_t)` - Shared initial `(abcd, efgh)` state pair.
/// - `[[uint32x4_t; 4]; 4]` - Four 16-word big-endian message blocks.
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `[(uint32x4_t, uint32x4_t); 4]` - Four updated `(abcd, efgh)` state pairs.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
unsafe fn sha256_block_quad_shared_regs_aarch64(
    init: (uint32x4_t, uint32x4_t),
    words: [[uint32x4_t; 4]; 4],
    k_ptr: *const u32,
) -> [(uint32x4_t, uint32x4_t); 4] {
    let (init_a, init_e): (uint32x4_t, uint32x4_t) = init;
    let mut a0: uint32x4_t = init_a;
    let mut e0: uint32x4_t = init_e;
    let mut a1: uint32x4_t = init_a;
    let mut e1: uint32x4_t = init_e;
    let mut a2: uint32x4_t = init_a;
    let mut e2: uint32x4_t = init_e;
    let mut a3: uint32x4_t = init_a;
    let mut e3: uint32x4_t = init_e;
    let [mut m00, mut m01, mut m02, mut m03]: [uint32x4_t; 4] = words[0];
    let [mut m10, mut m11, mut m12, mut m13]: [uint32x4_t; 4] = words[1];
    let [mut m20, mut m21, mut m22, mut m23]: [uint32x4_t; 4] = words[2];
    let [mut m30, mut m31, mut m32, mut m33]: [uint32x4_t; 4] = words[3];
    unsafe {
        let mut rg: usize = 0;
        while rg < 48 {
            let k0: uint32x4_t = vld1q_u32(k_ptr.add(rg));
            let s0: uint32x4_t = vaddq_u32(m00, k0);
            let s1: uint32x4_t = vaddq_u32(m10, k0);
            let t0: uint32x4_t = a0;
            let t1: uint32x4_t = a1;
            a0 = vsha256hq_u32(a0, e0, s0);
            a1 = vsha256hq_u32(a1, e1, s1);
            e0 = vsha256h2q_u32(e0, t0, s0);
            e1 = vsha256h2q_u32(e1, t1, s1);
            let s2: uint32x4_t = vaddq_u32(m20, k0);
            let s3: uint32x4_t = vaddq_u32(m30, k0);
            let t2: uint32x4_t = a2;
            let t3: uint32x4_t = a3;
            a2 = vsha256hq_u32(a2, e2, s2);
            a3 = vsha256hq_u32(a3, e3, s3);
            e2 = vsha256h2q_u32(e2, t2, s2);
            e3 = vsha256h2q_u32(e3, t3, s3);
            m00 = vsha256su1q_u32(vsha256su0q_u32(m00, m01), m02, m03);
            m10 = vsha256su1q_u32(vsha256su0q_u32(m10, m11), m12, m13);
            m20 = vsha256su1q_u32(vsha256su0q_u32(m20, m21), m22, m23);
            m30 = vsha256su1q_u32(vsha256su0q_u32(m30, m31), m32, m33);
            let k1: uint32x4_t = vld1q_u32(k_ptr.add(rg + 4));
            let s0: uint32x4_t = vaddq_u32(m01, k1);
            let s1: uint32x4_t = vaddq_u32(m11, k1);
            let t0: uint32x4_t = a0;
            let t1: uint32x4_t = a1;
            a0 = vsha256hq_u32(a0, e0, s0);
            a1 = vsha256hq_u32(a1, e1, s1);
            e0 = vsha256h2q_u32(e0, t0, s0);
            e1 = vsha256h2q_u32(e1, t1, s1);
            let s2: uint32x4_t = vaddq_u32(m21, k1);
            let s3: uint32x4_t = vaddq_u32(m31, k1);
            let t2: uint32x4_t = a2;
            let t3: uint32x4_t = a3;
            a2 = vsha256hq_u32(a2, e2, s2);
            a3 = vsha256hq_u32(a3, e3, s3);
            e2 = vsha256h2q_u32(e2, t2, s2);
            e3 = vsha256h2q_u32(e3, t3, s3);
            m01 = vsha256su1q_u32(vsha256su0q_u32(m01, m02), m03, m00);
            m11 = vsha256su1q_u32(vsha256su0q_u32(m11, m12), m13, m10);
            m21 = vsha256su1q_u32(vsha256su0q_u32(m21, m22), m23, m20);
            m31 = vsha256su1q_u32(vsha256su0q_u32(m31, m32), m33, m30);
            let k2: uint32x4_t = vld1q_u32(k_ptr.add(rg + 8));
            let s0: uint32x4_t = vaddq_u32(m02, k2);
            let s1: uint32x4_t = vaddq_u32(m12, k2);
            let t0: uint32x4_t = a0;
            let t1: uint32x4_t = a1;
            a0 = vsha256hq_u32(a0, e0, s0);
            a1 = vsha256hq_u32(a1, e1, s1);
            e0 = vsha256h2q_u32(e0, t0, s0);
            e1 = vsha256h2q_u32(e1, t1, s1);
            let s2: uint32x4_t = vaddq_u32(m22, k2);
            let s3: uint32x4_t = vaddq_u32(m32, k2);
            let t2: uint32x4_t = a2;
            let t3: uint32x4_t = a3;
            a2 = vsha256hq_u32(a2, e2, s2);
            a3 = vsha256hq_u32(a3, e3, s3);
            e2 = vsha256h2q_u32(e2, t2, s2);
            e3 = vsha256h2q_u32(e3, t3, s3);
            m02 = vsha256su1q_u32(vsha256su0q_u32(m02, m03), m00, m01);
            m12 = vsha256su1q_u32(vsha256su0q_u32(m12, m13), m10, m11);
            m22 = vsha256su1q_u32(vsha256su0q_u32(m22, m23), m20, m21);
            m32 = vsha256su1q_u32(vsha256su0q_u32(m32, m33), m30, m31);
            let k3: uint32x4_t = vld1q_u32(k_ptr.add(rg + 12));
            let s0: uint32x4_t = vaddq_u32(m03, k3);
            let s1: uint32x4_t = vaddq_u32(m13, k3);
            let t0: uint32x4_t = a0;
            let t1: uint32x4_t = a1;
            a0 = vsha256hq_u32(a0, e0, s0);
            a1 = vsha256hq_u32(a1, e1, s1);
            e0 = vsha256h2q_u32(e0, t0, s0);
            e1 = vsha256h2q_u32(e1, t1, s1);
            let s2: uint32x4_t = vaddq_u32(m23, k3);
            let s3: uint32x4_t = vaddq_u32(m33, k3);
            let t2: uint32x4_t = a2;
            let t3: uint32x4_t = a3;
            a2 = vsha256hq_u32(a2, e2, s2);
            a3 = vsha256hq_u32(a3, e3, s3);
            e2 = vsha256h2q_u32(e2, t2, s2);
            e3 = vsha256h2q_u32(e3, t3, s3);
            m03 = vsha256su1q_u32(vsha256su0q_u32(m03, m00), m01, m02);
            m13 = vsha256su1q_u32(vsha256su0q_u32(m13, m10), m11, m12);
            m23 = vsha256su1q_u32(vsha256su0q_u32(m23, m20), m21, m22);
            m33 = vsha256su1q_u32(vsha256su0q_u32(m33, m30), m31, m32);
            rg += 16;
        }
        let k12: uint32x4_t = vld1q_u32(k_ptr.add(48));
        let s0: uint32x4_t = vaddq_u32(m00, k12);
        let s1: uint32x4_t = vaddq_u32(m10, k12);
        let t0: uint32x4_t = a0;
        let t1: uint32x4_t = a1;
        a0 = vsha256hq_u32(a0, e0, s0);
        a1 = vsha256hq_u32(a1, e1, s1);
        e0 = vsha256h2q_u32(e0, t0, s0);
        e1 = vsha256h2q_u32(e1, t1, s1);
        let s2: uint32x4_t = vaddq_u32(m20, k12);
        let s3: uint32x4_t = vaddq_u32(m30, k12);
        let t2: uint32x4_t = a2;
        let t3: uint32x4_t = a3;
        a2 = vsha256hq_u32(a2, e2, s2);
        a3 = vsha256hq_u32(a3, e3, s3);
        e2 = vsha256h2q_u32(e2, t2, s2);
        e3 = vsha256h2q_u32(e3, t3, s3);
        let k13: uint32x4_t = vld1q_u32(k_ptr.add(52));
        let s0: uint32x4_t = vaddq_u32(m01, k13);
        let s1: uint32x4_t = vaddq_u32(m11, k13);
        let t0: uint32x4_t = a0;
        let t1: uint32x4_t = a1;
        a0 = vsha256hq_u32(a0, e0, s0);
        a1 = vsha256hq_u32(a1, e1, s1);
        e0 = vsha256h2q_u32(e0, t0, s0);
        e1 = vsha256h2q_u32(e1, t1, s1);
        let s2: uint32x4_t = vaddq_u32(m21, k13);
        let s3: uint32x4_t = vaddq_u32(m31, k13);
        let t2: uint32x4_t = a2;
        let t3: uint32x4_t = a3;
        a2 = vsha256hq_u32(a2, e2, s2);
        a3 = vsha256hq_u32(a3, e3, s3);
        e2 = vsha256h2q_u32(e2, t2, s2);
        e3 = vsha256h2q_u32(e3, t3, s3);
        let k14: uint32x4_t = vld1q_u32(k_ptr.add(56));
        let s0: uint32x4_t = vaddq_u32(m02, k14);
        let s1: uint32x4_t = vaddq_u32(m12, k14);
        let t0: uint32x4_t = a0;
        let t1: uint32x4_t = a1;
        a0 = vsha256hq_u32(a0, e0, s0);
        a1 = vsha256hq_u32(a1, e1, s1);
        e0 = vsha256h2q_u32(e0, t0, s0);
        e1 = vsha256h2q_u32(e1, t1, s1);
        let s2: uint32x4_t = vaddq_u32(m22, k14);
        let s3: uint32x4_t = vaddq_u32(m32, k14);
        let t2: uint32x4_t = a2;
        let t3: uint32x4_t = a3;
        a2 = vsha256hq_u32(a2, e2, s2);
        a3 = vsha256hq_u32(a3, e3, s3);
        e2 = vsha256h2q_u32(e2, t2, s2);
        e3 = vsha256h2q_u32(e3, t3, s3);
        let k15: uint32x4_t = vld1q_u32(k_ptr.add(60));
        let s0: uint32x4_t = vaddq_u32(m03, k15);
        let s1: uint32x4_t = vaddq_u32(m13, k15);
        let t0: uint32x4_t = a0;
        let t1: uint32x4_t = a1;
        a0 = vsha256hq_u32(a0, e0, s0);
        a1 = vsha256hq_u32(a1, e1, s1);
        e0 = vsha256h2q_u32(e0, t0, s0);
        e1 = vsha256h2q_u32(e1, t1, s1);
        let s2: uint32x4_t = vaddq_u32(m23, k15);
        let s3: uint32x4_t = vaddq_u32(m33, k15);
        let t2: uint32x4_t = a2;
        let t3: uint32x4_t = a3;
        a2 = vsha256hq_u32(a2, e2, s2);
        a3 = vsha256hq_u32(a3, e3, s3);
        e2 = vsha256h2q_u32(e2, t2, s2);
        e3 = vsha256h2q_u32(e3, t3, s3);
        [
            (vaddq_u32(init_a, a0), vaddq_u32(init_e, e0)),
            (vaddq_u32(init_a, a1), vaddq_u32(init_e, e1)),
            (vaddq_u32(init_a, a2), vaddq_u32(init_e, e2)),
            (vaddq_u32(init_a, a3), vaddq_u32(init_e, e3)),
        ]
    }
}

/// Compresses four independent 64-byte SHA-256 blocks starting from distinct initial states.
///
/// Updates `states` in place so all four working states and message schedules fit inside ARM64
/// NEON registers without stack spills while saturating all four SHA-2 pipelines.
///
/// # Arguments
///
/// - `&mut [(uint32x4_t, uint32x4_t); 4]` - Four `(abcd, efgh)` state pairs updated in place.
/// - `[[uint32x4_t; 4]; 4]` - Four 16-word big-endian message blocks.
/// - `*const u32` - Pointer to `SHA256_K`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
unsafe fn sha256_block_quad_distinct_regs_aarch64(
    states: &mut [(uint32x4_t, uint32x4_t); 4],
    words: [[uint32x4_t; 4]; 4],
    k_ptr: *const u32,
) {
    let mut a0: uint32x4_t = states[0].0;
    let mut e0: uint32x4_t = states[0].1;
    let mut a1: uint32x4_t = states[1].0;
    let mut e1: uint32x4_t = states[1].1;
    let mut a2: uint32x4_t = states[2].0;
    let mut e2: uint32x4_t = states[2].1;
    let mut a3: uint32x4_t = states[3].0;
    let mut e3: uint32x4_t = states[3].1;
    let [mut m00, mut m01, mut m02, mut m03]: [uint32x4_t; 4] = words[0];
    let [mut m10, mut m11, mut m12, mut m13]: [uint32x4_t; 4] = words[1];
    let [mut m20, mut m21, mut m22, mut m23]: [uint32x4_t; 4] = words[2];
    let [mut m30, mut m31, mut m32, mut m33]: [uint32x4_t; 4] = words[3];
    unsafe {
        let mut rg: usize = 0;
        while rg < 48 {
            let k0: uint32x4_t = vld1q_u32(k_ptr.add(rg));
            let s0: uint32x4_t = vaddq_u32(m00, k0);
            let s1: uint32x4_t = vaddq_u32(m10, k0);
            let t0: uint32x4_t = a0;
            let t1: uint32x4_t = a1;
            a0 = vsha256hq_u32(a0, e0, s0);
            a1 = vsha256hq_u32(a1, e1, s1);
            e0 = vsha256h2q_u32(e0, t0, s0);
            e1 = vsha256h2q_u32(e1, t1, s1);
            let s2: uint32x4_t = vaddq_u32(m20, k0);
            let s3: uint32x4_t = vaddq_u32(m30, k0);
            let t2: uint32x4_t = a2;
            let t3: uint32x4_t = a3;
            a2 = vsha256hq_u32(a2, e2, s2);
            a3 = vsha256hq_u32(a3, e3, s3);
            e2 = vsha256h2q_u32(e2, t2, s2);
            e3 = vsha256h2q_u32(e3, t3, s3);
            m00 = vsha256su1q_u32(vsha256su0q_u32(m00, m01), m02, m03);
            m10 = vsha256su1q_u32(vsha256su0q_u32(m10, m11), m12, m13);
            m20 = vsha256su1q_u32(vsha256su0q_u32(m20, m21), m22, m23);
            m30 = vsha256su1q_u32(vsha256su0q_u32(m30, m31), m32, m33);
            let k1: uint32x4_t = vld1q_u32(k_ptr.add(rg + 4));
            let s0: uint32x4_t = vaddq_u32(m01, k1);
            let s1: uint32x4_t = vaddq_u32(m11, k1);
            let t0: uint32x4_t = a0;
            let t1: uint32x4_t = a1;
            a0 = vsha256hq_u32(a0, e0, s0);
            a1 = vsha256hq_u32(a1, e1, s1);
            e0 = vsha256h2q_u32(e0, t0, s0);
            e1 = vsha256h2q_u32(e1, t1, s1);
            let s2: uint32x4_t = vaddq_u32(m21, k1);
            let s3: uint32x4_t = vaddq_u32(m31, k1);
            let t2: uint32x4_t = a2;
            let t3: uint32x4_t = a3;
            a2 = vsha256hq_u32(a2, e2, s2);
            a3 = vsha256hq_u32(a3, e3, s3);
            e2 = vsha256h2q_u32(e2, t2, s2);
            e3 = vsha256h2q_u32(e3, t3, s3);
            m01 = vsha256su1q_u32(vsha256su0q_u32(m01, m02), m03, m00);
            m11 = vsha256su1q_u32(vsha256su0q_u32(m11, m12), m13, m10);
            m21 = vsha256su1q_u32(vsha256su0q_u32(m21, m22), m23, m20);
            m31 = vsha256su1q_u32(vsha256su0q_u32(m31, m32), m33, m30);
            let k2: uint32x4_t = vld1q_u32(k_ptr.add(rg + 8));
            let s0: uint32x4_t = vaddq_u32(m02, k2);
            let s1: uint32x4_t = vaddq_u32(m12, k2);
            let t0: uint32x4_t = a0;
            let t1: uint32x4_t = a1;
            a0 = vsha256hq_u32(a0, e0, s0);
            a1 = vsha256hq_u32(a1, e1, s1);
            e0 = vsha256h2q_u32(e0, t0, s0);
            e1 = vsha256h2q_u32(e1, t1, s1);
            let s2: uint32x4_t = vaddq_u32(m22, k2);
            let s3: uint32x4_t = vaddq_u32(m32, k2);
            let t2: uint32x4_t = a2;
            let t3: uint32x4_t = a3;
            a2 = vsha256hq_u32(a2, e2, s2);
            a3 = vsha256hq_u32(a3, e3, s3);
            e2 = vsha256h2q_u32(e2, t2, s2);
            e3 = vsha256h2q_u32(e3, t3, s3);
            m02 = vsha256su1q_u32(vsha256su0q_u32(m02, m03), m00, m01);
            m12 = vsha256su1q_u32(vsha256su0q_u32(m12, m13), m10, m11);
            m22 = vsha256su1q_u32(vsha256su0q_u32(m22, m23), m20, m21);
            m32 = vsha256su1q_u32(vsha256su0q_u32(m32, m33), m30, m31);
            let k3: uint32x4_t = vld1q_u32(k_ptr.add(rg + 12));
            let s0: uint32x4_t = vaddq_u32(m03, k3);
            let s1: uint32x4_t = vaddq_u32(m13, k3);
            let t0: uint32x4_t = a0;
            let t1: uint32x4_t = a1;
            a0 = vsha256hq_u32(a0, e0, s0);
            a1 = vsha256hq_u32(a1, e1, s1);
            e0 = vsha256h2q_u32(e0, t0, s0);
            e1 = vsha256h2q_u32(e1, t1, s1);
            let s2: uint32x4_t = vaddq_u32(m23, k3);
            let s3: uint32x4_t = vaddq_u32(m33, k3);
            let t2: uint32x4_t = a2;
            let t3: uint32x4_t = a3;
            a2 = vsha256hq_u32(a2, e2, s2);
            a3 = vsha256hq_u32(a3, e3, s3);
            e2 = vsha256h2q_u32(e2, t2, s2);
            e3 = vsha256h2q_u32(e3, t3, s3);
            m03 = vsha256su1q_u32(vsha256su0q_u32(m03, m00), m01, m02);
            m13 = vsha256su1q_u32(vsha256su0q_u32(m13, m10), m11, m12);
            m23 = vsha256su1q_u32(vsha256su0q_u32(m23, m20), m21, m22);
            m33 = vsha256su1q_u32(vsha256su0q_u32(m33, m30), m31, m32);
            rg += 16;
        }
        let k12: uint32x4_t = vld1q_u32(k_ptr.add(48));
        let s0: uint32x4_t = vaddq_u32(m00, k12);
        let s1: uint32x4_t = vaddq_u32(m10, k12);
        let t0: uint32x4_t = a0;
        let t1: uint32x4_t = a1;
        a0 = vsha256hq_u32(a0, e0, s0);
        a1 = vsha256hq_u32(a1, e1, s1);
        e0 = vsha256h2q_u32(e0, t0, s0);
        e1 = vsha256h2q_u32(e1, t1, s1);
        let s2: uint32x4_t = vaddq_u32(m20, k12);
        let s3: uint32x4_t = vaddq_u32(m30, k12);
        let t2: uint32x4_t = a2;
        let t3: uint32x4_t = a3;
        a2 = vsha256hq_u32(a2, e2, s2);
        a3 = vsha256hq_u32(a3, e3, s3);
        e2 = vsha256h2q_u32(e2, t2, s2);
        e3 = vsha256h2q_u32(e3, t3, s3);
        let k13: uint32x4_t = vld1q_u32(k_ptr.add(52));
        let s0: uint32x4_t = vaddq_u32(m01, k13);
        let s1: uint32x4_t = vaddq_u32(m11, k13);
        let t0: uint32x4_t = a0;
        let t1: uint32x4_t = a1;
        a0 = vsha256hq_u32(a0, e0, s0);
        a1 = vsha256hq_u32(a1, e1, s1);
        e0 = vsha256h2q_u32(e0, t0, s0);
        e1 = vsha256h2q_u32(e1, t1, s1);
        let s2: uint32x4_t = vaddq_u32(m21, k13);
        let s3: uint32x4_t = vaddq_u32(m31, k13);
        let t2: uint32x4_t = a2;
        let t3: uint32x4_t = a3;
        a2 = vsha256hq_u32(a2, e2, s2);
        a3 = vsha256hq_u32(a3, e3, s3);
        e2 = vsha256h2q_u32(e2, t2, s2);
        e3 = vsha256h2q_u32(e3, t3, s3);
        let k14: uint32x4_t = vld1q_u32(k_ptr.add(56));
        let s0: uint32x4_t = vaddq_u32(m02, k14);
        let s1: uint32x4_t = vaddq_u32(m12, k14);
        let t0: uint32x4_t = a0;
        let t1: uint32x4_t = a1;
        a0 = vsha256hq_u32(a0, e0, s0);
        a1 = vsha256hq_u32(a1, e1, s1);
        e0 = vsha256h2q_u32(e0, t0, s0);
        e1 = vsha256h2q_u32(e1, t1, s1);
        let s2: uint32x4_t = vaddq_u32(m22, k14);
        let s3: uint32x4_t = vaddq_u32(m32, k14);
        let t2: uint32x4_t = a2;
        let t3: uint32x4_t = a3;
        a2 = vsha256hq_u32(a2, e2, s2);
        a3 = vsha256hq_u32(a3, e3, s3);
        e2 = vsha256h2q_u32(e2, t2, s2);
        e3 = vsha256h2q_u32(e3, t3, s3);
        let k15: uint32x4_t = vld1q_u32(k_ptr.add(60));
        let s0: uint32x4_t = vaddq_u32(m03, k15);
        let s1: uint32x4_t = vaddq_u32(m13, k15);
        let t0: uint32x4_t = a0;
        let t1: uint32x4_t = a1;
        a0 = vsha256hq_u32(a0, e0, s0);
        a1 = vsha256hq_u32(a1, e1, s1);
        e0 = vsha256h2q_u32(e0, t0, s0);
        e1 = vsha256h2q_u32(e1, t1, s1);
        let s2: uint32x4_t = vaddq_u32(m23, k15);
        let s3: uint32x4_t = vaddq_u32(m33, k15);
        let t2: uint32x4_t = a2;
        let t3: uint32x4_t = a3;
        a2 = vsha256hq_u32(a2, e2, s2);
        a3 = vsha256hq_u32(a3, e3, s3);
        e2 = vsha256h2q_u32(e2, t2, s2);
        e3 = vsha256h2q_u32(e3, t3, s3);
        states[0] = (vaddq_u32(states[0].0, a0), vaddq_u32(states[0].1, e0));
        states[1] = (vaddq_u32(states[1].0, a1), vaddq_u32(states[1].1, e1));
        states[2] = (vaddq_u32(states[2].0, a2), vaddq_u32(states[2].1, e2));
        states[3] = (vaddq_u32(states[3].0, a3), vaddq_u32(states[3].1, e3));
    }
}

/// Compresses four HMAC outer 64-byte blocks with shared initial state and shared 32-byte padding.
///
/// Shares `init`, `pad2`, `pad3`, `wk2`, `wk3`, and `su0(pad2, pad3)` across all four streams
/// so all live state fits comfortably in ARM64 NEON registers with zero stack spills.
///
/// # Arguments
///
/// - `(uint32x4_t, uint32x4_t)` - Shared outer `(abcd, efgh)` midstate.
/// - `[(uint32x4_t, uint32x4_t); 4]` - Four inner digest `(abcd, efgh)` pairs.
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `[(uint32x4_t, uint32x4_t); 4]` - Four finalized `(abcd, efgh)` HMAC digest states.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
unsafe fn sha256_block_quad_outer_aarch64(
    init: (uint32x4_t, uint32x4_t),
    words01: [(uint32x4_t, uint32x4_t); 4],
    k_ptr: *const u32,
) -> [(uint32x4_t, uint32x4_t); 4] {
    let (init_a, init_e): (uint32x4_t, uint32x4_t) = init;
    let [
        (mut a0, mut a1),
        (mut b0, mut b1),
        (mut c0, mut c1),
        (mut d0, mut d1),
    ]: [(uint32x4_t, uint32x4_t); 4] = words01;
    unsafe {
        let zero: uint32x4_t = vdupq_n_u32(0);
        let pad2: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
        let pad3: uint32x4_t = vsetq_lane_u32(768, zero, 3);
        let mut a_abcd: uint32x4_t = init_a;
        let mut a_efgh: uint32x4_t = init_e;
        let mut b_abcd: uint32x4_t = init_a;
        let mut b_efgh: uint32x4_t = init_e;
        let mut c_abcd: uint32x4_t = init_a;
        let mut c_efgh: uint32x4_t = init_e;
        let mut d_abcd: uint32x4_t = init_a;
        let mut d_efgh: uint32x4_t = init_e;
        let k0: uint32x4_t = vld1q_u32(k_ptr);
        let wka0: uint32x4_t = vaddq_u32(a0, k0);
        let wkb0: uint32x4_t = vaddq_u32(b0, k0);
        let ta0: uint32x4_t = a_abcd;
        let tb0: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka0);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb0);
        a_efgh = vsha256h2q_u32(a_efgh, ta0, wka0);
        b_efgh = vsha256h2q_u32(b_efgh, tb0, wkb0);
        let wkc0: uint32x4_t = vaddq_u32(c0, k0);
        let wkd0: uint32x4_t = vaddq_u32(d0, k0);
        let tc0: uint32x4_t = c_abcd;
        let td0: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc0);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd0);
        c_efgh = vsha256h2q_u32(c_efgh, tc0, wkc0);
        d_efgh = vsha256h2q_u32(d_efgh, td0, wkd0);
        a0 = vsha256su1q_u32(vsha256su0q_u32(a0, a1), pad2, pad3);
        b0 = vsha256su1q_u32(vsha256su0q_u32(b0, b1), pad2, pad3);
        c0 = vsha256su1q_u32(vsha256su0q_u32(c0, c1), pad2, pad3);
        d0 = vsha256su1q_u32(vsha256su0q_u32(d0, d1), pad2, pad3);
        let k1: uint32x4_t = vld1q_u32(k_ptr.add(4));
        let wka1: uint32x4_t = vaddq_u32(a1, k1);
        let wkb1: uint32x4_t = vaddq_u32(b1, k1);
        let ta1: uint32x4_t = a_abcd;
        let tb1: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka1);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb1);
        a_efgh = vsha256h2q_u32(a_efgh, ta1, wka1);
        b_efgh = vsha256h2q_u32(b_efgh, tb1, wkb1);
        let wkc1: uint32x4_t = vaddq_u32(c1, k1);
        let wkd1: uint32x4_t = vaddq_u32(d1, k1);
        let tc1: uint32x4_t = c_abcd;
        let td1: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc1);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd1);
        c_efgh = vsha256h2q_u32(c_efgh, tc1, wkc1);
        d_efgh = vsha256h2q_u32(d_efgh, td1, wkd1);
        a1 = vsha256su1q_u32(vsha256su0q_u32(a1, pad2), pad3, a0);
        b1 = vsha256su1q_u32(vsha256su0q_u32(b1, pad2), pad3, b0);
        c1 = vsha256su1q_u32(vsha256su0q_u32(c1, pad2), pad3, c0);
        d1 = vsha256su1q_u32(vsha256su0q_u32(d1, pad2), pad3, d0);
        let wk2: uint32x4_t = vaddq_u32(pad2, vld1q_u32(k_ptr.add(8)));
        let ta2: uint32x4_t = a_abcd;
        let tb2: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wk2);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wk2);
        a_efgh = vsha256h2q_u32(a_efgh, ta2, wk2);
        b_efgh = vsha256h2q_u32(b_efgh, tb2, wk2);
        let tc2: uint32x4_t = c_abcd;
        let td2: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wk2);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wk2);
        c_efgh = vsha256h2q_u32(c_efgh, tc2, wk2);
        d_efgh = vsha256h2q_u32(d_efgh, td2, wk2);
        let su0_23: uint32x4_t = vsha256su0q_u32(pad2, pad3);
        let mut a2: uint32x4_t = vsha256su1q_u32(su0_23, a0, a1);
        let mut b2: uint32x4_t = vsha256su1q_u32(su0_23, b0, b1);
        let mut c2: uint32x4_t = vsha256su1q_u32(su0_23, c0, c1);
        let mut d2: uint32x4_t = vsha256su1q_u32(su0_23, d0, d1);
        let wk3: uint32x4_t = vaddq_u32(pad3, vld1q_u32(k_ptr.add(12)));
        let ta3: uint32x4_t = a_abcd;
        let tb3: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wk3);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wk3);
        a_efgh = vsha256h2q_u32(a_efgh, ta3, wk3);
        b_efgh = vsha256h2q_u32(b_efgh, tb3, wk3);
        let tc3: uint32x4_t = c_abcd;
        let td3: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wk3);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wk3);
        c_efgh = vsha256h2q_u32(c_efgh, tc3, wk3);
        d_efgh = vsha256h2q_u32(d_efgh, td3, wk3);
        let mut a3: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(pad3, a0), a1, a2);
        let mut b3: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(pad3, b0), b1, b2);
        let mut c3: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(pad3, c0), c1, c2);
        let mut d3: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(pad3, d0), d1, d2);
        let mut rg: usize = 16;
        while rg < 48 {
            let kr0: uint32x4_t = vld1q_u32(k_ptr.add(rg));
            let wka: uint32x4_t = vaddq_u32(a0, kr0);
            let wkb: uint32x4_t = vaddq_u32(b0, kr0);
            let ta: uint32x4_t = a_abcd;
            let tb: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb);
            a_efgh = vsha256h2q_u32(a_efgh, ta, wka);
            b_efgh = vsha256h2q_u32(b_efgh, tb, wkb);
            let wkc: uint32x4_t = vaddq_u32(c0, kr0);
            let wkd: uint32x4_t = vaddq_u32(d0, kr0);
            let tc: uint32x4_t = c_abcd;
            let td: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd);
            c_efgh = vsha256h2q_u32(c_efgh, tc, wkc);
            d_efgh = vsha256h2q_u32(d_efgh, td, wkd);
            a0 = vsha256su1q_u32(vsha256su0q_u32(a0, a1), a2, a3);
            b0 = vsha256su1q_u32(vsha256su0q_u32(b0, b1), b2, b3);
            c0 = vsha256su1q_u32(vsha256su0q_u32(c0, c1), c2, c3);
            d0 = vsha256su1q_u32(vsha256su0q_u32(d0, d1), d2, d3);
            let kr1: uint32x4_t = vld1q_u32(k_ptr.add(rg + 4));
            let wka: uint32x4_t = vaddq_u32(a1, kr1);
            let wkb: uint32x4_t = vaddq_u32(b1, kr1);
            let ta: uint32x4_t = a_abcd;
            let tb: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb);
            a_efgh = vsha256h2q_u32(a_efgh, ta, wka);
            b_efgh = vsha256h2q_u32(b_efgh, tb, wkb);
            let wkc: uint32x4_t = vaddq_u32(c1, kr1);
            let wkd: uint32x4_t = vaddq_u32(d1, kr1);
            let tc: uint32x4_t = c_abcd;
            let td: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd);
            c_efgh = vsha256h2q_u32(c_efgh, tc, wkc);
            d_efgh = vsha256h2q_u32(d_efgh, td, wkd);
            a1 = vsha256su1q_u32(vsha256su0q_u32(a1, a2), a3, a0);
            b1 = vsha256su1q_u32(vsha256su0q_u32(b1, b2), b3, b0);
            c1 = vsha256su1q_u32(vsha256su0q_u32(c1, c2), c3, c0);
            d1 = vsha256su1q_u32(vsha256su0q_u32(d1, d2), d3, d0);
            let kr2: uint32x4_t = vld1q_u32(k_ptr.add(rg + 8));
            let wka: uint32x4_t = vaddq_u32(a2, kr2);
            let wkb: uint32x4_t = vaddq_u32(b2, kr2);
            let ta: uint32x4_t = a_abcd;
            let tb: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb);
            a_efgh = vsha256h2q_u32(a_efgh, ta, wka);
            b_efgh = vsha256h2q_u32(b_efgh, tb, wkb);
            let wkc: uint32x4_t = vaddq_u32(c2, kr2);
            let wkd: uint32x4_t = vaddq_u32(d2, kr2);
            let tc: uint32x4_t = c_abcd;
            let td: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd);
            c_efgh = vsha256h2q_u32(c_efgh, tc, wkc);
            d_efgh = vsha256h2q_u32(d_efgh, td, wkd);
            a2 = vsha256su1q_u32(vsha256su0q_u32(a2, a3), a0, a1);
            b2 = vsha256su1q_u32(vsha256su0q_u32(b2, b3), b0, b1);
            c2 = vsha256su1q_u32(vsha256su0q_u32(c2, c3), c0, c1);
            d2 = vsha256su1q_u32(vsha256su0q_u32(d2, d3), d0, d1);
            let kr3: uint32x4_t = vld1q_u32(k_ptr.add(rg + 12));
            let wka: uint32x4_t = vaddq_u32(a3, kr3);
            let wkb: uint32x4_t = vaddq_u32(b3, kr3);
            let ta: uint32x4_t = a_abcd;
            let tb: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb);
            a_efgh = vsha256h2q_u32(a_efgh, ta, wka);
            b_efgh = vsha256h2q_u32(b_efgh, tb, wkb);
            let wkc: uint32x4_t = vaddq_u32(c3, kr3);
            let wkd: uint32x4_t = vaddq_u32(d3, kr3);
            let tc: uint32x4_t = c_abcd;
            let td: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd);
            c_efgh = vsha256h2q_u32(c_efgh, tc, wkc);
            d_efgh = vsha256h2q_u32(d_efgh, td, wkd);
            a3 = vsha256su1q_u32(vsha256su0q_u32(a3, a0), a1, a2);
            b3 = vsha256su1q_u32(vsha256su0q_u32(b3, b0), b1, b2);
            c3 = vsha256su1q_u32(vsha256su0q_u32(c3, c0), c1, c2);
            d3 = vsha256su1q_u32(vsha256su0q_u32(d3, d0), d1, d2);
            rg += 16;
        }
        let k12: uint32x4_t = vld1q_u32(k_ptr.add(48));
        let wka: uint32x4_t = vaddq_u32(a0, k12);
        let wkb: uint32x4_t = vaddq_u32(b0, k12);
        let ta: uint32x4_t = a_abcd;
        let tb: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb);
        a_efgh = vsha256h2q_u32(a_efgh, ta, wka);
        b_efgh = vsha256h2q_u32(b_efgh, tb, wkb);
        let wkc: uint32x4_t = vaddq_u32(c0, k12);
        let wkd: uint32x4_t = vaddq_u32(d0, k12);
        let tc: uint32x4_t = c_abcd;
        let td: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd);
        c_efgh = vsha256h2q_u32(c_efgh, tc, wkc);
        d_efgh = vsha256h2q_u32(d_efgh, td, wkd);
        let k13: uint32x4_t = vld1q_u32(k_ptr.add(52));
        let wka: uint32x4_t = vaddq_u32(a1, k13);
        let wkb: uint32x4_t = vaddq_u32(b1, k13);
        let ta: uint32x4_t = a_abcd;
        let tb: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb);
        a_efgh = vsha256h2q_u32(a_efgh, ta, wka);
        b_efgh = vsha256h2q_u32(b_efgh, tb, wkb);
        let wkc: uint32x4_t = vaddq_u32(c1, k13);
        let wkd: uint32x4_t = vaddq_u32(d1, k13);
        let tc: uint32x4_t = c_abcd;
        let td: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd);
        c_efgh = vsha256h2q_u32(c_efgh, tc, wkc);
        d_efgh = vsha256h2q_u32(d_efgh, td, wkd);
        let k14: uint32x4_t = vld1q_u32(k_ptr.add(56));
        let wka: uint32x4_t = vaddq_u32(a2, k14);
        let wkb: uint32x4_t = vaddq_u32(b2, k14);
        let ta: uint32x4_t = a_abcd;
        let tb: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb);
        a_efgh = vsha256h2q_u32(a_efgh, ta, wka);
        b_efgh = vsha256h2q_u32(b_efgh, tb, wkb);
        let wkc: uint32x4_t = vaddq_u32(c2, k14);
        let wkd: uint32x4_t = vaddq_u32(d2, k14);
        let tc: uint32x4_t = c_abcd;
        let td: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd);
        c_efgh = vsha256h2q_u32(c_efgh, tc, wkc);
        d_efgh = vsha256h2q_u32(d_efgh, td, wkd);
        let k15: uint32x4_t = vld1q_u32(k_ptr.add(60));
        let wka: uint32x4_t = vaddq_u32(a3, k15);
        let wkb: uint32x4_t = vaddq_u32(b3, k15);
        let ta: uint32x4_t = a_abcd;
        let tb: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb);
        a_efgh = vsha256h2q_u32(a_efgh, ta, wka);
        b_efgh = vsha256h2q_u32(b_efgh, tb, wkb);
        let wkc: uint32x4_t = vaddq_u32(c3, k15);
        let wkd: uint32x4_t = vaddq_u32(d3, k15);
        let tc: uint32x4_t = c_abcd;
        let td: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd);
        c_efgh = vsha256h2q_u32(c_efgh, tc, wkc);
        d_efgh = vsha256h2q_u32(d_efgh, td, wkd);
        [
            (vaddq_u32(init_a, a_abcd), vaddq_u32(init_e, a_efgh)),
            (vaddq_u32(init_a, b_abcd), vaddq_u32(init_e, b_efgh)),
            (vaddq_u32(init_a, c_abcd), vaddq_u32(init_e, c_efgh)),
            (vaddq_u32(init_a, d_abcd), vaddq_u32(init_e, d_efgh)),
        ]
    }
}

/// Compresses four distinct SHA-256 states against one identical 64-byte message block in NEON registers.
///
/// Shares the entire message schedule (`vsha256su0q_u32` + `vsha256su1q_u32` + `vaddq_u32`) across
/// all four streams, eliminating 75% of schedule ops when all four payloads end on a 64-byte boundary.
///
/// # Arguments
///
/// - `&mut [(uint32x4_t, uint32x4_t); 4]` - Four `(abcd, efgh)` state pairs updated in place.
/// - `[uint32x4_t; 4]` - Shared 16-word big-endian message block.
/// - `*const u32` - Pointer to `SHA256_K`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(all(target_feature = "sha2", not(debug_assertions)), inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[cfg_attr(any(not(target_feature = "sha2"), debug_assertions), inline)]
unsafe fn sha256_block_quad_shared_msg_aarch64(
    states: &mut [(uint32x4_t, uint32x4_t); 4],
    words: [uint32x4_t; 4],
    k_ptr: *const u32,
) {
    let mut a0: uint32x4_t = states[0].0;
    let mut e0: uint32x4_t = states[0].1;
    let mut a1: uint32x4_t = states[1].0;
    let mut e1: uint32x4_t = states[1].1;
    let mut a2: uint32x4_t = states[2].0;
    let mut e2: uint32x4_t = states[2].1;
    let mut a3: uint32x4_t = states[3].0;
    let mut e3: uint32x4_t = states[3].1;
    let [mut m0, mut m1, mut m2, mut m3]: [uint32x4_t; 4] = words;
    unsafe {
        let mut rg: usize = 0;
        while rg < 48 {
            let s0: uint32x4_t = vaddq_u32(m0, vld1q_u32(k_ptr.add(rg)));
            let t0: uint32x4_t = a0;
            let t1: uint32x4_t = a1;
            a0 = vsha256hq_u32(a0, e0, s0);
            a1 = vsha256hq_u32(a1, e1, s0);
            e0 = vsha256h2q_u32(e0, t0, s0);
            e1 = vsha256h2q_u32(e1, t1, s0);
            let t2: uint32x4_t = a2;
            let t3: uint32x4_t = a3;
            a2 = vsha256hq_u32(a2, e2, s0);
            a3 = vsha256hq_u32(a3, e3, s0);
            e2 = vsha256h2q_u32(e2, t2, s0);
            e3 = vsha256h2q_u32(e3, t3, s0);
            m0 = vsha256su1q_u32(vsha256su0q_u32(m0, m1), m2, m3);
            let s1: uint32x4_t = vaddq_u32(m1, vld1q_u32(k_ptr.add(rg + 4)));
            let t0: uint32x4_t = a0;
            let t1: uint32x4_t = a1;
            a0 = vsha256hq_u32(a0, e0, s1);
            a1 = vsha256hq_u32(a1, e1, s1);
            e0 = vsha256h2q_u32(e0, t0, s1);
            e1 = vsha256h2q_u32(e1, t1, s1);
            let t2: uint32x4_t = a2;
            let t3: uint32x4_t = a3;
            a2 = vsha256hq_u32(a2, e2, s1);
            a3 = vsha256hq_u32(a3, e3, s1);
            e2 = vsha256h2q_u32(e2, t2, s1);
            e3 = vsha256h2q_u32(e3, t3, s1);
            m1 = vsha256su1q_u32(vsha256su0q_u32(m1, m2), m3, m0);
            let s2: uint32x4_t = vaddq_u32(m2, vld1q_u32(k_ptr.add(rg + 8)));
            let t0: uint32x4_t = a0;
            let t1: uint32x4_t = a1;
            a0 = vsha256hq_u32(a0, e0, s2);
            a1 = vsha256hq_u32(a1, e1, s2);
            e0 = vsha256h2q_u32(e0, t0, s2);
            e1 = vsha256h2q_u32(e1, t1, s2);
            let t2: uint32x4_t = a2;
            let t3: uint32x4_t = a3;
            a2 = vsha256hq_u32(a2, e2, s2);
            a3 = vsha256hq_u32(a3, e3, s2);
            e2 = vsha256h2q_u32(e2, t2, s2);
            e3 = vsha256h2q_u32(e3, t3, s2);
            m2 = vsha256su1q_u32(vsha256su0q_u32(m2, m3), m0, m1);
            let s3: uint32x4_t = vaddq_u32(m3, vld1q_u32(k_ptr.add(rg + 12)));
            let t0: uint32x4_t = a0;
            let t1: uint32x4_t = a1;
            a0 = vsha256hq_u32(a0, e0, s3);
            a1 = vsha256hq_u32(a1, e1, s3);
            e0 = vsha256h2q_u32(e0, t0, s3);
            e1 = vsha256h2q_u32(e1, t1, s3);
            let t2: uint32x4_t = a2;
            let t3: uint32x4_t = a3;
            a2 = vsha256hq_u32(a2, e2, s3);
            a3 = vsha256hq_u32(a3, e3, s3);
            e2 = vsha256h2q_u32(e2, t2, s3);
            e3 = vsha256h2q_u32(e3, t3, s3);
            m3 = vsha256su1q_u32(vsha256su0q_u32(m3, m0), m1, m2);
            rg += 16;
        }
        let s12: uint32x4_t = vaddq_u32(m0, vld1q_u32(k_ptr.add(48)));
        let t0: uint32x4_t = a0;
        let t1: uint32x4_t = a1;
        a0 = vsha256hq_u32(a0, e0, s12);
        a1 = vsha256hq_u32(a1, e1, s12);
        e0 = vsha256h2q_u32(e0, t0, s12);
        e1 = vsha256h2q_u32(e1, t1, s12);
        let t2: uint32x4_t = a2;
        let t3: uint32x4_t = a3;
        a2 = vsha256hq_u32(a2, e2, s12);
        a3 = vsha256hq_u32(a3, e3, s12);
        e2 = vsha256h2q_u32(e2, t2, s12);
        e3 = vsha256h2q_u32(e3, t3, s12);
        let s13: uint32x4_t = vaddq_u32(m1, vld1q_u32(k_ptr.add(52)));
        let t0: uint32x4_t = a0;
        let t1: uint32x4_t = a1;
        a0 = vsha256hq_u32(a0, e0, s13);
        a1 = vsha256hq_u32(a1, e1, s13);
        e0 = vsha256h2q_u32(e0, t0, s13);
        e1 = vsha256h2q_u32(e1, t1, s13);
        let t2: uint32x4_t = a2;
        let t3: uint32x4_t = a3;
        a2 = vsha256hq_u32(a2, e2, s13);
        a3 = vsha256hq_u32(a3, e3, s13);
        e2 = vsha256h2q_u32(e2, t2, s13);
        e3 = vsha256h2q_u32(e3, t3, s13);
        let s14: uint32x4_t = vaddq_u32(m2, vld1q_u32(k_ptr.add(56)));
        let t0: uint32x4_t = a0;
        let t1: uint32x4_t = a1;
        a0 = vsha256hq_u32(a0, e0, s14);
        a1 = vsha256hq_u32(a1, e1, s14);
        e0 = vsha256h2q_u32(e0, t0, s14);
        e1 = vsha256h2q_u32(e1, t1, s14);
        let t2: uint32x4_t = a2;
        let t3: uint32x4_t = a3;
        a2 = vsha256hq_u32(a2, e2, s14);
        a3 = vsha256hq_u32(a3, e3, s14);
        e2 = vsha256h2q_u32(e2, t2, s14);
        e3 = vsha256h2q_u32(e3, t3, s14);
        let s15: uint32x4_t = vaddq_u32(m3, vld1q_u32(k_ptr.add(60)));
        let t0: uint32x4_t = a0;
        let t1: uint32x4_t = a1;
        a0 = vsha256hq_u32(a0, e0, s15);
        a1 = vsha256hq_u32(a1, e1, s15);
        e0 = vsha256h2q_u32(e0, t0, s15);
        e1 = vsha256h2q_u32(e1, t1, s15);
        let t2: uint32x4_t = a2;
        let t3: uint32x4_t = a3;
        a2 = vsha256hq_u32(a2, e2, s15);
        a3 = vsha256hq_u32(a3, e3, s15);
        e2 = vsha256h2q_u32(e2, t2, s15);
        e3 = vsha256h2q_u32(e3, t3, s15);
        states[0] = (vaddq_u32(states[0].0, a0), vaddq_u32(states[0].1, e0));
        states[1] = (vaddq_u32(states[1].0, a1), vaddq_u32(states[1].1, e1));
        states[2] = (vaddq_u32(states[2].0, a2), vaddq_u32(states[2].1, e2));
        states[3] = (vaddq_u32(states[3].0, a3), vaddq_u32(states[3].1, e3));
    }
}

/// Builds a register-resident big-endian padded SHA-256 tail block (`rem < 56`) from `payload` (`len >= 16`) with zero stack staging.
///
/// # Arguments
///
/// - `*const u8` - Base pointer to payload bytes (`payload_len >= 16`).
/// - `usize` - Total payload byte length (`>= 16`).
/// - `usize` - Starting offset of tail bytes inside `payload`.
/// - `usize` - Tail byte length (`< 56`).
/// - `usize` - Total inner message length (`11 + payload_len`) for 64-bit bit-length encoding.
///
/// # Returns
///
/// - `[uint32x4_t; 4]` - Complete padded 16-word big-endian SHA-256 tail block.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn load_tail_be_aarch64(
    base_ptr: *const u8,
    payload_len: usize,
    tail_off: usize,
    rem: usize,
    total_msg: usize,
) -> [uint32x4_t; 4] {
    unsafe {
        let zero: uint32x4_t = vdupq_n_u32(0);
        let bits: u64 = ((64 + total_msg) as u64) * 8;
        let len_v: uint32x4_t =
            vreinterpretq_u32_u64(vsetq_lane_u64::<1>(bits.rotate_right(32), vdupq_n_u64(0)));
        let tail_ptr: *const u8 = base_ptr.add(tail_off);
        let k: usize = rem & 15;
        let last16: uint8x16_t = vld1q_u8(base_ptr.add(payload_len - 16));
        let idx: uint8x16_t = vld1q_u8(TAIL_BE_IDX.get_unchecked(k).as_ptr());
        let pad80: uint8x16_t = vld1q_u8(TAIL_0X80_BE.get_unchecked(k).as_ptr());
        let partial: uint32x4_t = vreinterpretq_u32_u8(vorrq_u8(vqtbl1q_u8(last16, idx), pad80));
        match rem >> 4 {
            0 => [partial, zero, zero, len_v],
            1 => [
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(tail_ptr))),
                partial,
                zero,
                len_v,
            ],
            2 => [
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(tail_ptr))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(tail_ptr.add(16)))),
                partial,
                len_v,
            ],
            _ => [
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(tail_ptr))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(tail_ptr.add(16)))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(tail_ptr.add(32)))),
                vorrq_u32(partial, len_v),
            ],
        }
    }
}

/// Loads block 0 (`ts[0..10] || '.' || payload[0..53]`) directly into 4 big-endian NEON word vectors with zero stack staging.
///
/// # Arguments
///
/// - `*const u8` - Pointer to 10 ASCII timestamp bytes inside a canonical 80-byte header (`>= 16` readable bytes).
/// - `*const u8` - Pointer to payload bytes (`>= 53` readable bytes).
/// - `uint8x16_t` - Hoisted `BLK0_M0_BE_IDX` shuffle vector.
/// - `uint8x16_t` - Hoisted `BLK0_DOT_BE` dot-byte mask vector.
///
/// # Returns
///
/// - `[uint32x4_t; 4]` - Four big-endian 32-bit word vectors for SHA-256 block 0.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn load_blk0_two_parts_be_aarch64(
    px: *const u8,
    py: *const u8,
    m0_idx: uint8x16_t,
    m0_dot: uint8x16_t,
) -> [uint32x4_t; 4] {
    unsafe {
        let tbl: uint8x16x2_t = uint8x16x2_t(vld1q_u8(px), vld1q_u8(py));
        let m0: uint32x4_t = vreinterpretq_u32_u8(vorrq_u8(vqtbl2q_u8(tbl, m0_idx), m0_dot));
        let m1: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(py.add(5))));
        let m2: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(py.add(21))));
        let m3: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(py.add(37))));
        [m0, m1, m2, m3]
    }
}

/// Produces the next 64-byte big-endian SHA-256 block words for one active [`WebhookSha256Slot`].
///
/// Advances `slot.stage` and `slot.blk_idx`, resetting `*state = out_st` when transitioning to the outer HMAC block.
///
/// # Arguments
///
/// - `&mut WebhookSha256Slot` - Active slot descriptor updated in place.
/// - `&mut (uint32x4_t, uint32x4_t)` - Lane SHA-256 state `(abcd, efgh)` updated on outer transition.
/// - `(uint32x4_t, uint32x4_t)` - Hoisted outer HMAC midstate.
/// - `(uint8x16_t, uint8x16_t)` - Hoisted `(m0_idx, m0_dot)` block-0 shuffle constants.
///
/// # Returns
///
/// - `[uint32x4_t; 4]` - Next 16-word big-endian SHA-256 block for this lane.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn webhook_slot_next_words_aarch64(
    slot: &mut WebhookSha256Slot,
    state: &mut (uint32x4_t, uint32x4_t),
    out_st: (uint32x4_t, uint32x4_t),
    blk0_consts: (uint8x16_t, uint8x16_t),
) -> [uint32x4_t; 4] {
    let WebhookSha256Slot {
        ts_ptr,
        pay_ptr,
        pay_len,
        blk_idx,
        full_blocks,
        stage,
        ..
    } = slot;
    let (m0_idx, m0_dot): (uint8x16_t, uint8x16_t) = blk0_consts;
    unsafe {
        let zero: uint32x4_t = vdupq_n_u32(0);
        if *stage == 1 {
            let cur_blk: usize = *blk_idx;
            let full_b: usize = *full_blocks;
            if cur_blk < full_b {
                *blk_idx = cur_blk + 1;
                if cur_blk == 0 {
                    return load_blk0_two_parts_be_aarch64(*ts_ptr, *pay_ptr, m0_idx, m0_dot);
                }
                let off: usize = 53 + (cur_blk - 1) * 64;
                return load_sha256_words_aarch64((*pay_ptr).add(off));
            }
            let total: usize = 11 + *pay_len;
            let rem: usize = total & 63;
            let bits: u64 = ((64 + total) as u64) * 8;
            if rem == 0 {
                *stage = 3;
                let pad0: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
                let len_v: uint32x4_t = vreinterpretq_u32_u64(vsetq_lane_u64::<1>(
                    bits.rotate_right(32),
                    vdupq_n_u64(0),
                ));
                return [pad0, zero, zero, len_v];
            }
            if full_b > 0 && rem < 56 {
                *stage = 3;
                let off: usize = 53 + (full_b - 1) * 64;
                return load_tail_be_aarch64(*pay_ptr, *pay_len, off, rem, total);
            }
            let mut buf: [u8; 64] = [0u8; 64];
            let bp: *mut u8 = buf.as_mut_ptr();
            if full_b == 0 {
                let px: *const u8 = *ts_ptr;
                write_unaligned(bp.cast::<u64>(), read_unaligned(px.cast::<u64>()));
                write_unaligned(
                    bp.add(8).cast::<u16>(),
                    read_unaligned(px.add(8).cast::<u16>()),
                );
                *bp.add(10) = SIGNED_PAYLOAD_DOT;
                copy_short_le64(*pay_ptr, bp.add(11), *pay_len);
            } else {
                let off: usize = 53 + (full_b - 1) * 64;
                copy_short_le64((*pay_ptr).add(off), bp, rem);
            }
            *bp.add(rem) = 0x80;
            if rem < 56 {
                write_unaligned(bp.add(56).cast::<u64>(), bits.to_be());
                *stage = 3;
            } else {
                *stage = 2;
            }
            return load_sha256_words_aarch64(bp);
        }
        if *stage == 2 {
            *stage = 3;
            let total: usize = 11 + *pay_len;
            let bits: u64 = ((64 + total) as u64) * 8;
            let len_v: uint32x4_t =
                vreinterpretq_u32_u64(vsetq_lane_u64::<1>(bits.rotate_right(32), vdupq_n_u64(0)));
            return [zero, zero, zero, len_v];
        }
        if *stage == 3 {
            let inner_res: (uint32x4_t, uint32x4_t) = *state;
            *state = out_st;
            *stage = 4;
            let pad2: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
            let pad3: uint32x4_t = vsetq_lane_u32(768, zero, 3);
            return [inner_res.0, inner_res.1, pad2, pad3];
        }
        [zero; 4]
    }
}

/// Steps four interleaved SHA-256 lanes one 64-byte block forward in place on `aarch64`.
///
/// # Arguments
///
/// - `&mut [(uint32x4_t, uint32x4_t); 4]` - Four `(abcd, efgh)` state pairs updated in place.
/// - `[[uint32x4_t; 4]; 4]` - Four 16-word big-endian message blocks.
/// - `*const u32` - Pointer to `SHA256_K`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(all(target_feature = "sha2", not(debug_assertions)), inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[cfg_attr(any(not(target_feature = "sha2"), debug_assertions), inline)]
pub(crate) unsafe fn sha256_step_quad_aarch64(
    states: &mut [(uint32x4_t, uint32x4_t); 4],
    words: [[uint32x4_t; 4]; 4],
    k_ptr: *const u32,
) {
    unsafe {
        sha256_block_quad_distinct_regs_aarch64(states, words, k_ptr);
    }
}

/// Steps one SHA-256 lane one 64-byte block forward in place on `aarch64`.
///
/// # Arguments
///
/// - `&mut (uint32x4_t, uint32x4_t)` - Single `(abcd, efgh)` state pair updated in place.
/// - `[uint32x4_t; 4]` - 16-word big-endian message block.
/// - `*const u32` - Pointer to `SHA256_K`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(all(target_feature = "sha2", not(debug_assertions)), inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[cfg_attr(any(not(target_feature = "sha2"), debug_assertions), inline)]
pub(crate) unsafe fn sha256_step_single_aarch64(
    state: &mut (uint32x4_t, uint32x4_t),
    words: [uint32x4_t; 4],
    k_ptr: *const u32,
) {
    unsafe {
        *state = sha256_block_regs_aarch64(
            state.0, state.1, words[0], words[1], words[2], words[3], k_ptr,
        );
    }
}

/// Verifies four uniform-block (`b0 == b1 == b2 == b3` and `rem < 56`) canonical webhooks via 4-way ARMv8 SHA-2.
///
/// Uses hoisted key midstates, zero-copy pure-NEON `blk0` and tail construction without stack staging,
/// shared-schedule empty-padding compression, and 4-way shared-padding outer compression with `vpmaxq_u8` verification.
///
/// # Arguments
///
/// - `(uint32x4_t, uint32x4_t)` - Hoisted inner HMAC midstate.
/// - `(uint32x4_t, uint32x4_t)` - Hoisted outer HMAC midstate.
/// - `(uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t)` - Hoisted `(hex_lut, mask_0f, m0_idx, m0_dot)` vectors.
/// - `*const u32` - Hoisted pointer to `SHA256_K`.
/// - `[*const u8; 4]` - Four pointers to 10-byte ASCII timestamp digits inside canonical headers.
/// - `[&[u8]; 4]` - Four webhook payload byte slices with identical full-block count and `rem < 56`.
/// - `[&[u8; DIGEST_HEX_CHARS]; 4]` - Four candidate 64-byte lowercase hex signatures.
///
/// # Returns
///
/// - `[bool; 4]` - Constant-time verification outcomes for all four webhooks.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(all(target_feature = "sha2", not(debug_assertions)), inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[cfg_attr(any(not(target_feature = "sha2"), debug_assertions), inline)]
pub(crate) unsafe fn hmac_sha256_two_parts_verify_4_aarch64_hoisted(
    in_st: (uint32x4_t, uint32x4_t),
    out_st: (uint32x4_t, uint32x4_t),
    consts: (uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t),
    k_ptr: *const u32,
    ts_ptrs: [*const u8; 4],
    payloads: [&[u8]; 4],
    sigs: [&[u8; DIGEST_HEX_CHARS]; 4],
) -> [bool; 4] {
    let (lut, mask_0f, m0_idx, m0_dot): (uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t) = consts;
    unsafe {
        let t0: usize = 11 + payloads[0].len();
        let t1: usize = 11 + payloads[1].len();
        let t2: usize = 11 + payloads[2].len();
        let t3: usize = 11 + payloads[3].len();
        let common: usize = t0 >> 6;
        let r0: usize = t0 & 63;
        let r1: usize = t1 & 63;
        let r2: usize = t2 & 63;
        let r3: usize = t3 & 63;
        let mut states: [(uint32x4_t, uint32x4_t); 4] = if common > 0 {
            let mut st: [(uint32x4_t, uint32x4_t); 4] = sha256_block_quad_shared_regs_aarch64(
                in_st,
                [
                    load_blk0_two_parts_be_aarch64(
                        ts_ptrs[0],
                        payloads[0].as_ptr(),
                        m0_idx,
                        m0_dot,
                    ),
                    load_blk0_two_parts_be_aarch64(
                        ts_ptrs[1],
                        payloads[1].as_ptr(),
                        m0_idx,
                        m0_dot,
                    ),
                    load_blk0_two_parts_be_aarch64(
                        ts_ptrs[2],
                        payloads[2].as_ptr(),
                        m0_idx,
                        m0_dot,
                    ),
                    load_blk0_two_parts_be_aarch64(
                        ts_ptrs[3],
                        payloads[3].as_ptr(),
                        m0_idx,
                        m0_dot,
                    ),
                ],
                k_ptr,
            );
            let mut idx: usize = 1;
            while idx < common {
                let off: usize = 53 + (idx - 1) * 64;
                sha256_block_quad_distinct_regs_aarch64(
                    &mut st,
                    [
                        load_sha256_words_aarch64(payloads[0].as_ptr().add(off)),
                        load_sha256_words_aarch64(payloads[1].as_ptr().add(off)),
                        load_sha256_words_aarch64(payloads[2].as_ptr().add(off)),
                        load_sha256_words_aarch64(payloads[3].as_ptr().add(off)),
                    ],
                    k_ptr,
                );
                idx += 1;
            }
            if ((r0 | r1) | (r2 | r3)) == 0 {
                let zero: uint32x4_t = vdupq_n_u32(0);
                let pad0: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
                let bits: u64 = ((64 + t0) as u64) * 8;
                let len_v: uint32x4_t = vreinterpretq_u32_u64(vsetq_lane_u64::<1>(
                    bits.rotate_right(32),
                    vdupq_n_u64(0),
                ));
                sha256_block_quad_shared_msg_aarch64(&mut st, [pad0, zero, zero, len_v], k_ptr);
            } else {
                let off: usize = 53 + (common - 1) * 64;
                if r0 < 56 {
                    let tail_words: [[uint32x4_t; 4]; 4] = [
                        load_tail_be_aarch64(payloads[0].as_ptr(), payloads[0].len(), off, r0, t0),
                        load_tail_be_aarch64(payloads[1].as_ptr(), payloads[1].len(), off, r1, t1),
                        load_tail_be_aarch64(payloads[2].as_ptr(), payloads[2].len(), off, r2, t2),
                        load_tail_be_aarch64(payloads[3].as_ptr(), payloads[3].len(), off, r3, t3),
                    ];
                    sha256_block_quad_distinct_regs_aarch64(&mut st, tail_words, k_ptr);
                } else {
                    let mut bufs: [[u8; 64]; 4] = [[0u8; 64]; 4];
                    let rems: [usize; 4] = [r0, r1, r2, r3];
                    let totals: [usize; 4] = [t0, t1, t2, t3];
                    let mut l: usize = 0;
                    while l < 4 {
                        copy_short_le64(
                            payloads[l].as_ptr().add(off),
                            bufs[l].as_mut_ptr(),
                            rems[l],
                        );
                        bufs[l][rems[l]] = 0x80;
                        l += 1;
                    }
                    let tail1: [[uint32x4_t; 4]; 4] = [
                        load_sha256_words_aarch64(bufs[0].as_ptr()),
                        load_sha256_words_aarch64(bufs[1].as_ptr()),
                        load_sha256_words_aarch64(bufs[2].as_ptr()),
                        load_sha256_words_aarch64(bufs[3].as_ptr()),
                    ];
                    sha256_block_quad_distinct_regs_aarch64(&mut st, tail1, k_ptr);
                    let zero: uint32x4_t = vdupq_n_u32(0);
                    let zero64: uint64x2_t = vdupq_n_u64(0);
                    let tail2: [[uint32x4_t; 4]; 4] = [
                        [
                            zero,
                            zero,
                            zero,
                            vreinterpretq_u32_u64(vsetq_lane_u64::<1>(
                                (((64 + totals[0]) as u64) * 8).rotate_right(32),
                                zero64,
                            )),
                        ],
                        [
                            zero,
                            zero,
                            zero,
                            vreinterpretq_u32_u64(vsetq_lane_u64::<1>(
                                (((64 + totals[1]) as u64) * 8).rotate_right(32),
                                zero64,
                            )),
                        ],
                        [
                            zero,
                            zero,
                            zero,
                            vreinterpretq_u32_u64(vsetq_lane_u64::<1>(
                                (((64 + totals[2]) as u64) * 8).rotate_right(32),
                                zero64,
                            )),
                        ],
                        [
                            zero,
                            zero,
                            zero,
                            vreinterpretq_u32_u64(vsetq_lane_u64::<1>(
                                (((64 + totals[3]) as u64) * 8).rotate_right(32),
                                zero64,
                            )),
                        ],
                    ];
                    sha256_block_quad_distinct_regs_aarch64(&mut st, tail2, k_ptr);
                }
            }
            st
        } else {
            let mut bufs: [[u8; 64]; 4] = [[0u8; 64]; 4];
            let totals: [usize; 4] = [t0, t1, t2, t3];
            let rems: [usize; 4] = [r0, r1, r2, r3];
            let mut l: usize = 0;
            while l < 4 {
                let dst_b: *mut u8 = bufs[l].as_mut_ptr();
                let px: *const u8 = ts_ptrs[l];
                write_unaligned(dst_b.cast::<u64>(), read_unaligned(px.cast::<u64>()));
                write_unaligned(
                    dst_b.add(8).cast::<u16>(),
                    read_unaligned(px.add(8).cast::<u16>()),
                );
                *dst_b.add(10) = SIGNED_PAYLOAD_DOT;
                copy_short_le64(payloads[l].as_ptr(), dst_b.add(11), payloads[l].len());
                *dst_b.add(rems[l]) = 0x80;
                if r0 < 56 {
                    let bits: u64 = ((64 + totals[l]) as u64) * 8;
                    write_unaligned(dst_b.add(56).cast::<u64>(), bits.to_be());
                }
                l += 1;
            }
            let tail_words: [[uint32x4_t; 4]; 4] = [
                load_sha256_words_aarch64(bufs[0].as_ptr()),
                load_sha256_words_aarch64(bufs[1].as_ptr()),
                load_sha256_words_aarch64(bufs[2].as_ptr()),
                load_sha256_words_aarch64(bufs[3].as_ptr()),
            ];
            let mut st: [(uint32x4_t, uint32x4_t); 4] =
                sha256_block_quad_shared_regs_aarch64(in_st, tail_words, k_ptr);
            if r0 >= 56 {
                let zero: uint32x4_t = vdupq_n_u32(0);
                let zero64: uint64x2_t = vdupq_n_u64(0);
                let tail2: [[uint32x4_t; 4]; 4] = [
                    [
                        zero,
                        zero,
                        zero,
                        vreinterpretq_u32_u64(vsetq_lane_u64::<1>(
                            (((64 + totals[0]) as u64) * 8).rotate_right(32),
                            zero64,
                        )),
                    ],
                    [
                        zero,
                        zero,
                        zero,
                        vreinterpretq_u32_u64(vsetq_lane_u64::<1>(
                            (((64 + totals[1]) as u64) * 8).rotate_right(32),
                            zero64,
                        )),
                    ],
                    [
                        zero,
                        zero,
                        zero,
                        vreinterpretq_u32_u64(vsetq_lane_u64::<1>(
                            (((64 + totals[2]) as u64) * 8).rotate_right(32),
                            zero64,
                        )),
                    ],
                    [
                        zero,
                        zero,
                        zero,
                        vreinterpretq_u32_u64(vsetq_lane_u64::<1>(
                            (((64 + totals[3]) as u64) * 8).rotate_right(32),
                            zero64,
                        )),
                    ],
                ];
                sha256_block_quad_distinct_regs_aarch64(&mut st, tail2, k_ptr);
            }
            st
        };
        let outer_states: [(uint32x4_t, uint32x4_t); 4] =
            sha256_block_quad_outer_aarch64(out_st, states, k_ptr);
        let _: &mut [(uint32x4_t, uint32x4_t); 4] = &mut states;
        let d0: uint8x16_t = verify_regs_hex_diff_aarch64(
            outer_states[0].0,
            outer_states[0].1,
            sigs[0],
            lut,
            mask_0f,
        );
        let d1: uint8x16_t = verify_regs_hex_diff_aarch64(
            outer_states[1].0,
            outer_states[1].1,
            sigs[1],
            lut,
            mask_0f,
        );
        let d2: uint8x16_t = verify_regs_hex_diff_aarch64(
            outer_states[2].0,
            outer_states[2].1,
            sigs[2],
            lut,
            mask_0f,
        );
        let d3: uint8x16_t = verify_regs_hex_diff_aarch64(
            outer_states[3].0,
            outer_states[3].1,
            sigs[3],
            lut,
            mask_0f,
        );
        let p01: uint8x16_t = vpmaxq_u8(d0, d1);
        let p23: uint8x16_t = vpmaxq_u8(d2, d3);
        let q0: uint8x16_t = vpmaxq_u8(p01, p23);
        let q1: uint8x16_t = vpmaxq_u8(q0, q0);
        let q2: uint8x16_t = vpmaxq_u8(q1, q1);
        let packed: u32 = black_box(vgetq_lane_u32::<0>(vreinterpretq_u32_u8(q2)));
        [
            (packed & 0xFF) == 0,
            (packed & 0xFF00) == 0,
            (packed & 0x00FF_0000) == 0,
            (packed & 0xFF00_0000) == 0,
        ]
    }
}

/// Computes a 16-byte XOR-OR difference vector between NEON `(abcd, efgh)` hex digits and a 64-byte candidate.
///
/// # Arguments
///
/// - `uint32x4_t` - Final `[a, b, c, d]` state vector.
/// - `uint32x4_t` - Final `[e, f, g, h]` state vector.
/// - `&[u8; DIGEST_HEX_CHARS]` - 64-byte candidate lowercase hex signature slice.
/// - `uint8x16_t` - Hoisted lowercase hex lookup table vector.
/// - `uint8x16_t` - Hoisted `0x0f` nibble mask vector.
///
/// # Returns
///
/// - `uint8x16_t` - Zero vector iff all 64 candidate hex bytes match.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
unsafe fn verify_regs_hex_diff_aarch64(
    abcd: uint32x4_t,
    efgh: uint32x4_t,
    sig_bytes: &[u8; DIGEST_HEX_CHARS],
    lut: uint8x16_t,
    mask_0f: uint8x16_t,
) -> uint8x16_t {
    // SAFETY: Caller verified `sig_bytes.len() == 64` and NEON is baseline on aarch64.
    unsafe {
        let b0: uint8x16_t = vrev32q_u8(vreinterpretq_u8_u32(abcd));
        let b1: uint8x16_t = vrev32q_u8(vreinterpretq_u8_u32(efgh));
        let hi0: uint8x16_t = vqtbl1q_u8(lut, vshrq_n_u8(b0, 4));
        let lo0: uint8x16_t = vqtbl1q_u8(lut, vandq_u8(b0, mask_0f));
        let hi1: uint8x16_t = vqtbl1q_u8(lut, vshrq_n_u8(b1, 4));
        let lo1: uint8x16_t = vqtbl1q_u8(lut, vandq_u8(b1, mask_0f));
        let ptr: *const u8 = sig_bytes.as_ptr();
        let s0: uint8x16x2_t = vld2q_u8(ptr);
        let s1: uint8x16x2_t = vld2q_u8(ptr.add(32));
        let d0: uint8x16_t = veorq_u8(hi0, s0.0);
        let d1: uint8x16_t = veorq_u8(lo0, s0.1);
        let d2: uint8x16_t = veorq_u8(hi1, s1.0);
        let d3: uint8x16_t = veorq_u8(lo1, s1.1);
        vorrq_u8(vorrq_u8(d0, d1), vorrq_u8(d2, d3))
    }
}

/// Compares NEON `(abcd, efgh)` words directly against a 64-byte lowercase hex slice in constant time.
///
/// # Arguments
///
/// - `uint32x4_t` - Final `[a, b, c, d]` state vector.
/// - `uint32x4_t` - Final `[e, f, g, h]` state vector.
/// - `&[u8; DIGEST_HEX_CHARS]` - 64-byte candidate lowercase hex signature slice.
/// - `uint8x16_t` - Hoisted lowercase hex lookup table vector.
/// - `uint8x16_t` - Hoisted `0x0f` nibble mask vector.
///
/// # Returns
///
/// - `bool` - `true` iff all 64 hex ASCII bytes match in constant time.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
pub(crate) unsafe fn verify_regs_hex_eq_aarch64(
    abcd: uint32x4_t,
    efgh: uint32x4_t,
    sig_bytes: &[u8; DIGEST_HEX_CHARS],
    lut: uint8x16_t,
    mask_0f: uint8x16_t,
) -> bool {
    unsafe {
        let diff: uint8x16_t = verify_regs_hex_diff_aarch64(abcd, efgh, sig_bytes, lut, mask_0f);
        black_box(vmaxvq_u8(diff)) == 0
    }
}

/// Computes HMAC-SHA256 over `part1 || part2` from precomputed key midstates (portable fallback).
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
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
#[inline]
fn hmac_sha256_two_parts_portable(
    inner: [u32; 8],
    outer: [u32; 8],
    part1: &[u8],
    part2: &[u8],
) -> [u8; DIGEST_RAW_BYTES] {
    #[cfg(all(target_arch = "x86_64", target_feature = "sha"))]
    {
        unsafe { hmac_sha256_two_parts_x86_sha(inner, outer, part1, part2) }
    }
    #[cfg(not(all(target_arch = "x86_64", target_feature = "sha")))]
    {
        #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
        if has_x86_sha() {
            return unsafe { hmac_sha256_two_parts_x86_sha(inner, outer, part1, part2) };
        }
        let mut inner: [u32; 8] = inner;
        let mut outer: [u32; 8] = outer;
        let len1: usize = part1.len();
        let len2: usize = part2.len();
        let total_msg: usize = len1 + len2;
        let mut buf: [u8; 64] = [0u8; 64];
        let buf_len: usize = if total_msg >= 64 {
            let take: usize = 64 - len1;
            buf[..len1].copy_from_slice(part1);
            buf[len1..64].copy_from_slice(&part2[..take]);
            sha256_compress(&mut inner, &buf);
            let (chunks, tail): (&[[u8; 64]], &[u8]) = part2[take..].as_chunks::<64>();
            for chunk in chunks {
                sha256_compress(&mut inner, chunk);
            }
            buf = [0u8; 64];
            buf[..tail.len()].copy_from_slice(tail);
            tail.len()
        } else {
            buf[..len1].copy_from_slice(part1);
            buf[len1..total_msg].copy_from_slice(part2);
            total_msg
        };
        buf[buf_len] = 0x80;
        if buf_len >= 56 {
            sha256_compress(&mut inner, &buf);
            buf = [0u8; 64];
        }
        let total_bits: u64 = ((64 + total_msg) as u64) * 8;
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
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
#[inline(always)]
fn encode_hex_32(digest: &[u8; DIGEST_RAW_BYTES]) -> [u8; DIGEST_HEX_CHARS] {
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

/// Verifies one canonical `(ts_digits_ptr, payload, sig_hex)` webhook via zero-stack pure-NEON ARMv8 SHA-2.
///
/// Builds block 0 via [`load_blk0_two_parts_be_aarch64`] and tail blocks (`rem < 56`) via
/// [`load_tail_be_aarch64`] directly in NEON registers, eliminating stack staging and store-to-load stalls.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner HMAC midstate.
/// - `&[u32; 8]` - Precomputed outer HMAC midstate.
/// - `*const u8` - Pointer to 10 ASCII timestamp digits inside a canonical 80-byte header (`>= 16` readable bytes).
/// - `&[u8]` - Raw webhook payload bytes.
/// - `&[u8; DIGEST_HEX_CHARS]` - Candidate 64-byte lowercase hexadecimal signature.
///
/// # Returns
///
/// - `bool` - `true` iff the computed HMAC-SHA256 hex digest matches `sig_bytes` in constant time.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(all(target_feature = "sha2", not(debug_assertions)), inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[cfg_attr(any(not(target_feature = "sha2"), debug_assertions), inline)]
pub(crate) unsafe fn hmac_sha256_canonical_verify_aarch64(
    inner: &[u32; 8],
    outer: &[u32; 8],
    ts_ptr: *const u8,
    payload: &[u8],
    sig_bytes: &[u8; DIGEST_HEX_CHARS],
) -> bool {
    unsafe {
        let kptr: *const u32 = black_box(SHA256_K.as_ptr());
        let mut abcd: uint32x4_t = vld1q_u32(inner.as_ptr());
        let mut efgh: uint32x4_t = vld1q_u32(inner.as_ptr().add(4));
        let pay_len: usize = payload.len();
        let total_msg: usize = 11 + pay_len;
        let total_bits: u64 = ((64 + total_msg) as u64) * 8;
        let zero: uint32x4_t = vdupq_n_u32(0);
        if total_msg >= 64 {
            let m0_idx: uint8x16_t = vld1q_u8(BLK0_M0_BE_IDX.as_ptr());
            let m0_dot: uint8x16_t = vld1q_u8(BLK0_DOT_BE.as_ptr());
            let [b0, b1, b2, b3]: [uint32x4_t; 4] =
                load_blk0_two_parts_be_aarch64(ts_ptr, payload.as_ptr(), m0_idx, m0_dot);
            (abcd, efgh) = sha256_block_regs_aarch64(abcd, efgh, b0, b1, b2, b3, kptr);
            let rest: &[u8] = &payload[53..];
            let (chunks, tail): (&[[u8; 64]], &[u8]) = rest.as_chunks::<64>();
            for chunk in chunks {
                (abcd, efgh) = sha256_block_ptr_aarch64(abcd, efgh, chunk.as_ptr(), kptr);
            }
            let tail_len: usize = tail.len();
            if tail_len == 0 {
                let p0: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
                let p3: uint32x4_t = vreinterpretq_u32_u64(vsetq_lane_u64::<1>(
                    total_bits.rotate_right(32),
                    vdupq_n_u64(0),
                ));
                (abcd, efgh) = sha256_block_regs_aarch64(abcd, efgh, p0, zero, zero, p3, kptr);
            } else if tail_len < 56 {
                let tail_off: usize = pay_len - tail_len;
                let [t0, t1, t2, t3]: [uint32x4_t; 4] =
                    load_tail_be_aarch64(payload.as_ptr(), pay_len, tail_off, tail_len, total_msg);
                (abcd, efgh) = sha256_block_regs_aarch64(abcd, efgh, t0, t1, t2, t3, kptr);
            } else {
                let mut buf: [u8; 64] = [0u8; 64];
                copy_short_le64(tail.as_ptr(), buf.as_mut_ptr(), tail_len);
                buf[tail_len] = 0x80;
                (abcd, efgh) = sha256_block_ptr_aarch64(abcd, efgh, buf.as_ptr(), kptr);
                let p3: uint32x4_t = vreinterpretq_u32_u64(vsetq_lane_u64::<1>(
                    total_bits.rotate_right(32),
                    vdupq_n_u64(0),
                ));
                (abcd, efgh) = sha256_block_regs_aarch64(abcd, efgh, zero, zero, zero, p3, kptr);
            }
        } else {
            let mut buf: [u8; 64] = [0u8; 64];
            let bp: *mut u8 = buf.as_mut_ptr();
            write_unaligned(bp.cast::<u64>(), read_unaligned(ts_ptr.cast::<u64>()));
            write_unaligned(
                bp.add(8).cast::<u16>(),
                read_unaligned(ts_ptr.add(8).cast::<u16>()),
            );
            *bp.add(10) = SIGNED_PAYLOAD_DOT;
            copy_short_le64(payload.as_ptr(), bp.add(11), pay_len);
            *bp.add(total_msg) = 0x80;
            if total_msg >= 56 {
                (abcd, efgh) = sha256_block_ptr_aarch64(abcd, efgh, bp, kptr);
                let p3: uint32x4_t = vreinterpretq_u32_u64(vsetq_lane_u64::<1>(
                    total_bits.rotate_right(32),
                    vdupq_n_u64(0),
                ));
                (abcd, efgh) = sha256_block_regs_aarch64(abcd, efgh, zero, zero, zero, p3, kptr);
            } else {
                write_unaligned(bp.add(56).cast::<u64>(), total_bits.to_be());
                (abcd, efgh) = sha256_block_ptr_aarch64(abcd, efgh, bp, kptr);
            }
        }
        let out_abcd: uint32x4_t = vld1q_u32(outer.as_ptr());
        let out_efgh: uint32x4_t = vld1q_u32(outer.as_ptr().add(4));
        let pad2: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
        let pad3: uint32x4_t = vsetq_lane_u32(768, zero, 3);
        let (fin_a, fin_e): (uint32x4_t, uint32x4_t) =
            sha256_block_regs_aarch64(out_abcd, out_efgh, abcd, efgh, pad2, pad3, kptr);
        let lut: uint8x16_t = vld1q_u8(HEX_LOWER_LUT.as_ptr());
        let mask_0f: uint8x16_t = vdupq_n_u8(0x0f);
        verify_regs_hex_eq_aarch64(fin_a, fin_e, sig_bytes, lut, mask_0f)
    }
}

/// Computes HMAC-SHA256 of `part1 || part2` and verifies it against `sig_bytes` in constant time.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner pad midstate.
/// - `&[u32; 8]` - Precomputed outer pad midstate.
/// - `&[u8]` - First message slice (`"{timestamp}."`).
/// - `&[u8]` - Second message slice (webhook payload).
/// - `&[u8; DIGEST_HEX_CHARS]` - 64-byte candidate lowercase hexadecimal signature.
///
/// # Returns
///
/// - `bool` - `true` iff the computed hex digest matches `sig_bytes` in constant time.
#[inline]
pub(crate) fn hmac_sha256_two_parts_verify(
    inner: &[u32; 8],
    outer: &[u32; 8],
    part1: &[u8],
    part2: &[u8],
    sig_bytes: &[u8; DIGEST_HEX_CHARS],
) -> bool {
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(any(target_feature = "sha2", target_os = "macos"))]
    {
        // SAFETY: ARMv8 `sha2` is guaranteed; `sig_bytes` has exact length `DIGEST_HEX_CHARS`.
        unsafe {
            let (abcd, efgh): (uint32x4_t, uint32x4_t) =
                hmac_sha256_two_parts_regs_aarch64(inner, outer, part1, part2);
            let lut: uint8x16_t = vld1q_u8(HEX_LOWER_LUT.as_ptr());
            let mask_0f: uint8x16_t = vdupq_n_u8(0x0f);
            verify_regs_hex_eq_aarch64(abcd, efgh, sig_bytes, lut, mask_0f)
        }
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
    {
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(not(debug_assertions))]
        if has_aarch64_sha2() {
            // SAFETY: Runtime check confirmed ARMv8 `sha2`; `sig_bytes` has exact length 64.
            return unsafe {
                let (abcd, efgh): (uint32x4_t, uint32x4_t) =
                    hmac_sha256_two_parts_regs_aarch64(inner, outer, part1, part2);
                let lut: uint8x16_t = vld1q_u8(HEX_LOWER_LUT.as_ptr());
                let mask_0f: uint8x16_t = vdupq_n_u8(0x0f);
                verify_regs_hex_eq_aarch64(abcd, efgh, sig_bytes, lut, mask_0f)
            };
        }
        let digest: [u8; DIGEST_RAW_BYTES] =
            hmac_sha256_two_parts_portable(*inner, *outer, part1, part2);
        let expected: [u8; DIGEST_HEX_CHARS] = encode_hex_32(&digest);
        constant_time_eq_64(&expected, sig_bytes)
    }
}

/// Compares two 64-byte slices in constant time without early exit.
///
/// # Arguments
///
/// - `&[u8; DIGEST_HEX_CHARS]` - Computed hex digest.
/// - `&[u8; DIGEST_HEX_CHARS]` - Candidate 64-byte slice.
///
/// # Returns
///
/// - `bool` - `true` iff all 64 bytes match.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
#[inline(always)]
fn constant_time_eq_64(left: &[u8; DIGEST_HEX_CHARS], right: &[u8; DIGEST_HEX_CHARS]) -> bool {
    let (l_chunks, _): (&[[u8; 8]], &[u8]) = left.as_chunks::<8>();
    let (r_chunks, _): (&[[u8; 8]], &[u8]) = right.as_chunks::<8>();
    let mut diff_word: u64 = 0;
    let mut idx: usize = 0;
    while idx < 8 {
        diff_word |= u64::from_ne_bytes(l_chunks[idx]) ^ u64::from_ne_bytes(r_chunks[idx]);
        idx += 1;
    }
    black_box(diff_word) == 0
}

/// Compares two equally-sized byte slices inline using NEON / 8-byte words without PLT `bcmp` calls.
///
/// # Arguments
///
/// - `&[u8]` - First byte slice.
/// - `&[u8]` - Second byte slice of equal length.
///
/// # Returns
///
/// - `bool` - `true` iff all bytes match.
#[inline(always)]
pub(crate) fn bytes_eq_inline(left: &[u8], right: &[u8]) -> bool {
    let len: usize = left.len();
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    if len >= 16 {
        let lp: *const u8 = left.as_ptr();
        let rp: *const u8 = right.as_ptr();
        // SAFETY: `len >= 16` guarantees all 16-byte loads within `0..len` are in bounds.
        unsafe {
            let mut acc: uint8x16_t =
                veorq_u8(vld1q_u8(lp.add(len - 16)), vld1q_u8(rp.add(len - 16)));
            let mut off: usize = 0;
            while off + 16 < len {
                acc = vorrq_u8(acc, veorq_u8(vld1q_u8(lp.add(off)), vld1q_u8(rp.add(off))));
                off += 16;
            }
            return vmaxvq_u8(acc) == 0;
        }
    }
    let mut j: usize = 0;
    while j < len {
        if left[j] != right[j] {
            return false;
        }
        j += 1;
    }
    true
}

/// Returns `true` when none of the 64 bytes starting at `ptr` equal `,`.
///
/// # Arguments
///
/// - `*const u8` - Pointer to at least 64 readable bytes.
///
/// # Returns
///
/// - `bool` - `true` iff no `,` byte appears in `ptr[0..64]`.
#[inline(always)]
pub(crate) unsafe fn has_no_comma_64(ptr: *const u8) -> bool {
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    unsafe {
        let comma_v: uint8x16_t = vdupq_n_u8(TIMESTAMP_SEPARATOR_BYTE);
        let e0: uint8x16_t = vceqq_u8(vld1q_u8(ptr), comma_v);
        let e1: uint8x16_t = vceqq_u8(vld1q_u8(ptr.add(16)), comma_v);
        let e2: uint8x16_t = vceqq_u8(vld1q_u8(ptr.add(32)), comma_v);
        let e3: uint8x16_t = vceqq_u8(vld1q_u8(ptr.add(48)), comma_v);
        vmaxvq_u8(vorrq_u8(vorrq_u8(e0, e1), vorrq_u8(e2, e3))) == 0
    }
    #[cfg(target_arch = "x86_64")]
    unsafe {
        let comma_v: __m128i = _mm_set1_epi8(TIMESTAMP_SEPARATOR_BYTE as i8);
        let e0: __m128i = _mm_cmpeq_epi8(_mm_loadu_si128(ptr.cast::<__m128i>()), comma_v);
        let e1: __m128i = _mm_cmpeq_epi8(_mm_loadu_si128(ptr.add(16).cast::<__m128i>()), comma_v);
        let e2: __m128i = _mm_cmpeq_epi8(_mm_loadu_si128(ptr.add(32).cast::<__m128i>()), comma_v);
        let e3: __m128i = _mm_cmpeq_epi8(_mm_loadu_si128(ptr.add(48).cast::<__m128i>()), comma_v);
        _mm_movemask_epi8(_mm_or_si128(_mm_or_si128(e0, e1), _mm_or_si128(e2, e3))) == 0
    }
    #[cfg(not(target_arch = "x86_64"))]
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    {
        let mut i: usize = 0;
        while i < 64 {
            if unsafe { *ptr.add(i) } == TIMESTAMP_SEPARATOR_BYTE {
                return false;
            }
            i += 1;
        }
        true
    }
}

/// Checks whether the trailing suffix starting at `bytes[80..]` (beginning with `','`) contains no `t=` or `v1=` override.
///
/// Fast-paths standard 148-byte `t=XXXXXXXXXX,v1=<64hex>,v0=<64hex>` Stripe dual-scheme headers in one 64-byte SIMD scan.
///
/// # Arguments
///
/// - `&[u8]` - Full `Stripe-Signature` header bytes with `bytes.len() > 80`.
///
/// # Returns
///
/// - `bool` - `true` iff `bytes[80] == b','` and no trailing comma-separated entry begins with `t=` or `v1=`.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) fn suffix_has_no_t_or_v1(bytes: &[u8]) -> bool {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    if len == 148 {
        let v0_sep: u32 = unsafe { read_unaligned(ptr.add(80).cast::<u32>()) };
        let expect_v0: u32 = u32::from_ne_bytes([
            TIMESTAMP_SEPARATOR_BYTE,
            SCHEME_KEY_V_BYTE,
            SCHEME_KEY_ZERO_BYTE,
            KEY_VALUE_SEPARATOR_BYTE,
        ]);
        if v0_sep == expect_v0 && unsafe { has_no_comma_64(ptr.add(84)) } {
            return true;
        }
    }
    if unsafe { *ptr.add(80) } != TIMESTAMP_SEPARATOR_BYTE {
        return false;
    }
    let mut pos: usize = 81;
    while pos < len {
        let b0: u8 = unsafe { *ptr.add(pos) };
        if b0 == TIMESTAMP_KEY_BYTE
            && pos + 1 < len
            && unsafe { *ptr.add(pos + 1) } == KEY_VALUE_SEPARATOR_BYTE
        {
            return false;
        }
        if b0 == SCHEME_KEY_V_BYTE
            && pos + 2 < len
            && unsafe { *ptr.add(pos + 1) } == SCHEME_KEY_ONE_BYTE
            && unsafe { *ptr.add(pos + 2) } == KEY_VALUE_SEPARATOR_BYTE
        {
            return false;
        }
        let next: usize = find_comma(bytes, pos);
        pos = next + 1;
    }
    true
}

/// Locates the next `,` byte at or after `idx` using 16-byte NEON/SSE2 SIMD.
///
/// # Arguments
///
/// - `&[u8]` - Header byte slice.
/// - `usize` - Starting scan index.
///
/// # Returns
///
/// - `usize` - Index of the next `,` byte, or `bytes.len()` if none remains.
#[inline(always)]
pub(crate) fn find_comma(bytes: &[u8], mut idx: usize) -> usize {
    let len: usize = bytes.len();
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    if len - idx >= 16 {
        let ptr: *const u8 = bytes.as_ptr();
        // SAFETY: Loop guard `idx + 16 <= len` ensures every 16-byte load is in bounds.
        unsafe {
            let comma_v: uint8x16_t = vdupq_n_u8(TIMESTAMP_SEPARATOR_BYTE);
            while idx + 16 <= len {
                let eq: uint8x16_t = vceqq_u8(vld1q_u8(ptr.add(idx)), comma_v);
                let mask: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                    vreinterpretq_u16_u8(eq),
                )));
                if mask != 0 {
                    return idx + ((mask.trailing_zeros() as usize) >> 2);
                }
                idx += 16;
            }
        }
    }
    #[cfg(target_arch = "x86_64")]
    if len - idx >= 16 {
        let ptr: *const u8 = bytes.as_ptr();
        // SAFETY: Loop guard `idx + 16 <= len` ensures every 16-byte load is in bounds.
        unsafe {
            let comma_v: __m128i = _mm_set1_epi8(TIMESTAMP_SEPARATOR_BYTE as i8);
            while idx + 16 <= len {
                let mask: i32 = _mm_movemask_epi8(_mm_cmpeq_epi8(
                    _mm_loadu_si128(ptr.add(idx).cast::<__m128i>()),
                    comma_v,
                ));
                if mask != 0 {
                    return idx + (mask.trailing_zeros() as usize);
                }
                idx += 16;
            }
        }
    }
    while idx < len && bytes[idx] != TIMESTAMP_SEPARATOR_BYTE {
        idx += 1;
    }
    idx
}

/// Parses 8 contiguous ASCII decimal digits at `ptr` using SWAR arithmetic.
///
/// # Arguments
///
/// - `*const u8` - Pointer to at least 8 readable bytes.
///
/// # Returns
///
/// - `Option<u64>` - Parsed 8-digit value (`0..=99_999_999`), or `None` if any byte is not `'0'..='9'`.
#[inline(always)]
pub(crate) unsafe fn parse_8_digits_swar(ptr: *const u8) -> Option<u64> {
    // SAFETY: Caller guarantees at least 8 readable bytes at `ptr`.
    let raw: u64 = u64::from_le(unsafe { read_unaligned(ptr.cast::<u64>()) });
    let sub: u64 = raw.wrapping_sub(0x3030_3030_3030_3030);
    let hi: u64 = raw.wrapping_add(0x4646_4646_4646_4646);
    if ((sub | hi) & 0x8080_8080_8080_8080) != 0 {
        return None;
    }
    let t1: u64 =
        (sub & 0x00FF_00FF_00FF_00FF).wrapping_mul(10) + ((sub >> 8) & 0x00FF_00FF_00FF_00FF);
    let t2: u64 =
        (t1 & 0x0000_FFFF_0000_FFFF).wrapping_mul(100) + ((t1 >> 16) & 0x0000_FFFF_0000_FFFF);
    Some((t2 & 0xFFFF_FFFF).wrapping_mul(10_000) + (t2 >> 32))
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
    } else if bytes[0] == ASCII_PLUS {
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
