use super::*;

/// ARM64 NEON SIMD vertical-adder and packed bit-plane kernels for [`BitPlaneMatrix`].
impl BitPlaneMatrix {
    /// Initializes a 6-plane NEON vertical accumulator from 8 loaded 128-lane bit-plane vectors using an 18-op Harley-Seal CSA tree.
    ///
    /// # Arguments
    ///
    /// - `[uint64x2_t; 8]` - Eight loaded 128-lane bit-plane vectors.
    /// - `uint64x2_t` - Zero vector used to initialize upper planes `acc[4..6]`.
    ///
    /// # Returns
    ///
    /// - `[uint64x2_t; 6]` - Initialized 6-plane vertical accumulator holding sums in `0..=8`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_csa_init_8(w: [uint64x2_t; 8], zero: uint64x2_t) -> [uint64x2_t; 6] {
        // SAFETY: Pure NEON register arithmetic on little-endian aarch64.
        unsafe {
            let (s0, c0): (uint64x2_t, uint64x2_t) = Self::neon_csa3(w[0], w[1], w[2]);
            let (s1, c1): (uint64x2_t, uint64x2_t) = Self::neon_csa3(w[3], w[4], w[5]);
            let (s2, c2): (uint64x2_t, uint64x2_t) = Self::neon_csa3(s0, s1, w[6]);
            let a0: uint64x2_t = veorq_u64(s2, w[7]);
            let c3: uint64x2_t = vandq_u64(s2, w[7]);
            let (t0, d0): (uint64x2_t, uint64x2_t) = Self::neon_csa3(c0, c1, c2);
            let a1: uint64x2_t = veorq_u64(t0, c3);
            let d1: uint64x2_t = vandq_u64(t0, c3);
            let a2: uint64x2_t = veorq_u64(d0, d1);
            let a3: uint64x2_t = vandq_u64(d0, d1);
            [a0, a1, a2, a3, zero, zero]
        }
    }

    /// Advances a 6-plane NEON vertical accumulator by eight loaded 128-lane bit-plane vectors using an 8-input Harley-Seal CSA tree.
    ///
    /// # Arguments
    ///
    /// - `&mut [uint64x2_t; 6]` - 6-plane NEON vertical accumulator.
    /// - `[uint64x2_t; 8]` - Eight loaded 128-lane bit-plane vectors.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_csa_add_8(acc: &mut [uint64x2_t; 6], w: [uint64x2_t; 8]) {
        // SAFETY: Pure NEON register arithmetic on little-endian aarch64.
        unsafe {
            let (s0, c0): (uint64x2_t, uint64x2_t) = Self::neon_csa3(acc[0], w[0], w[1]);
            let (s1, c1): (uint64x2_t, uint64x2_t) = Self::neon_csa3(w[2], w[3], w[4]);
            let (s2, c2): (uint64x2_t, uint64x2_t) = Self::neon_csa3(w[5], w[6], w[7]);
            let (a0, c3): (uint64x2_t, uint64x2_t) = Self::neon_csa3(s0, s1, s2);
            acc[0] = a0;
            let (t0, d0): (uint64x2_t, uint64x2_t) = Self::neon_csa3(acc[1], c0, c1);
            let (a1, d1): (uint64x2_t, uint64x2_t) = Self::neon_csa3(t0, c2, c3);
            acc[1] = a1;
            let (a2, e0): (uint64x2_t, uint64x2_t) = Self::neon_csa3(acc[2], d0, d1);
            acc[2] = a2;
            let k4: uint64x2_t = vandq_u64(acc[3], e0);
            acc[3] = veorq_u64(acc[3], e0);
            let k5: uint64x2_t = vandq_u64(acc[4], k4);
            acc[4] = veorq_u64(acc[4], k4);
            acc[5] = veorq_u64(acc[5], k5);
        }
    }

    /// Accumulates a slice of query bits into two 128-doc NEON vertical accumulators using 8-input Harley-Seal CSA trees.
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Base pointer to packed bit-plane words.
    /// - `usize` - Words per bit-plane row.
    /// - `usize` - Starting `u32` word offset for the 256-doc block pair.
    /// - `&[u16]` - Bit-plane indices to accumulate.
    /// - `&mut [uint64x2_t; 6]` - First 128-doc vertical accumulator.
    /// - `&mut [uint64x2_t; 6]` - Second 128-doc vertical accumulator.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_accum_pair_bits(
        words_ptr: *const u32,
        wpp: usize,
        word_off: usize,
        bits: &[u16],
        acc0: &mut [uint64x2_t; 6],
        acc1: &mut [uint64x2_t; 6],
    ) {
        let (octets, after_oct): (&[[u16; 8]], &[u16]) = bits.as_chunks::<8>();
        let (quads, rem): (&[[u16; 4]], &[u16]) = after_oct.as_chunks::<4>();
        // SAFETY: Caller guarantees all bit indices and `word_off + 8 <= wpp` are in bounds.
        unsafe {
            for oct in octets {
                let p0: *const u32 = words_ptr.add(usize::from(oct[0]) * wpp + word_off);
                let p1: *const u32 = words_ptr.add(usize::from(oct[1]) * wpp + word_off);
                let p2: *const u32 = words_ptr.add(usize::from(oct[2]) * wpp + word_off);
                let p3: *const u32 = words_ptr.add(usize::from(oct[3]) * wpp + word_off);
                let p4: *const u32 = words_ptr.add(usize::from(oct[4]) * wpp + word_off);
                let p5: *const u32 = words_ptr.add(usize::from(oct[5]) * wpp + word_off);
                let p6: *const u32 = words_ptr.add(usize::from(oct[6]) * wpp + word_off);
                let p7: *const u32 = words_ptr.add(usize::from(oct[7]) * wpp + word_off);
                Self::neon_csa_add_8(
                    acc0,
                    [
                        vreinterpretq_u64_u32(vld1q_u32(p0)),
                        vreinterpretq_u64_u32(vld1q_u32(p1)),
                        vreinterpretq_u64_u32(vld1q_u32(p2)),
                        vreinterpretq_u64_u32(vld1q_u32(p3)),
                        vreinterpretq_u64_u32(vld1q_u32(p4)),
                        vreinterpretq_u64_u32(vld1q_u32(p5)),
                        vreinterpretq_u64_u32(vld1q_u32(p6)),
                        vreinterpretq_u64_u32(vld1q_u32(p7)),
                    ],
                );
                Self::neon_csa_add_8(
                    acc1,
                    [
                        vreinterpretq_u64_u32(vld1q_u32(p0.add(4))),
                        vreinterpretq_u64_u32(vld1q_u32(p1.add(4))),
                        vreinterpretq_u64_u32(vld1q_u32(p2.add(4))),
                        vreinterpretq_u64_u32(vld1q_u32(p3.add(4))),
                        vreinterpretq_u64_u32(vld1q_u32(p4.add(4))),
                        vreinterpretq_u64_u32(vld1q_u32(p5.add(4))),
                        vreinterpretq_u64_u32(vld1q_u32(p6.add(4))),
                        vreinterpretq_u64_u32(vld1q_u32(p7.add(4))),
                    ],
                );
            }
            for quad in quads {
                let p0: *const u32 = words_ptr.add(usize::from(quad[0]) * wpp + word_off);
                let p1: *const u32 = words_ptr.add(usize::from(quad[1]) * wpp + word_off);
                let p2: *const u32 = words_ptr.add(usize::from(quad[2]) * wpp + word_off);
                let p3: *const u32 = words_ptr.add(usize::from(quad[3]) * wpp + word_off);
                Self::neon_csa_add_4(
                    acc0,
                    vreinterpretq_u64_u32(vld1q_u32(p0)),
                    vreinterpretq_u64_u32(vld1q_u32(p1)),
                    vreinterpretq_u64_u32(vld1q_u32(p2)),
                    vreinterpretq_u64_u32(vld1q_u32(p3)),
                );
                Self::neon_csa_add_4(
                    acc1,
                    vreinterpretq_u64_u32(vld1q_u32(p0.add(4))),
                    vreinterpretq_u64_u32(vld1q_u32(p1.add(4))),
                    vreinterpretq_u64_u32(vld1q_u32(p2.add(4))),
                    vreinterpretq_u64_u32(vld1q_u32(p3.add(4))),
                );
            }
            for &bit in rem {
                let p: *const u32 = words_ptr.add(usize::from(bit) * wpp + word_off);
                Self::neon_csa_add_1(acc0, vreinterpretq_u64_u32(vld1q_u32(p)));
                Self::neon_csa_add_1(acc1, vreinterpretq_u64_u32(vld1q_u32(p.add(4))));
            }
        }
    }

    /// Initializes and accumulates `bits` into two fresh 128-doc NEON vertical accumulators with zero-cost first-octet CSA init.
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Base pointer to packed bit-plane words.
    /// - `usize` - Words per bit-plane row.
    /// - `usize` - Starting `u32` word offset for the 256-doc block pair.
    /// - `&[u16]` - Bit-plane indices to accumulate.
    /// - `uint64x2_t` - Zero vector.
    ///
    /// # Returns
    ///
    /// - `([uint64x2_t; 6], [uint64x2_t; 6])` - Populated pair of 128-doc vertical accumulators.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_accum_pair_bits_fresh(
        words_ptr: *const u32,
        wpp: usize,
        word_off: usize,
        bits: &[u16],
        zero: uint64x2_t,
    ) -> ([uint64x2_t; 6], [uint64x2_t; 6]) {
        // SAFETY: Caller guarantees all bit indices and `word_off + 8 <= wpp` are in bounds.
        unsafe {
            if bits.len() >= 8 {
                let p0: *const u32 = words_ptr.add(usize::from(bits[0]) * wpp + word_off);
                let p1: *const u32 = words_ptr.add(usize::from(bits[1]) * wpp + word_off);
                let p2: *const u32 = words_ptr.add(usize::from(bits[2]) * wpp + word_off);
                let p3: *const u32 = words_ptr.add(usize::from(bits[3]) * wpp + word_off);
                let p4: *const u32 = words_ptr.add(usize::from(bits[4]) * wpp + word_off);
                let p5: *const u32 = words_ptr.add(usize::from(bits[5]) * wpp + word_off);
                let p6: *const u32 = words_ptr.add(usize::from(bits[6]) * wpp + word_off);
                let p7: *const u32 = words_ptr.add(usize::from(bits[7]) * wpp + word_off);
                let mut acc0: [uint64x2_t; 6] = Self::neon_csa_init_8(
                    [
                        vreinterpretq_u64_u32(vld1q_u32(p0)),
                        vreinterpretq_u64_u32(vld1q_u32(p1)),
                        vreinterpretq_u64_u32(vld1q_u32(p2)),
                        vreinterpretq_u64_u32(vld1q_u32(p3)),
                        vreinterpretq_u64_u32(vld1q_u32(p4)),
                        vreinterpretq_u64_u32(vld1q_u32(p5)),
                        vreinterpretq_u64_u32(vld1q_u32(p6)),
                        vreinterpretq_u64_u32(vld1q_u32(p7)),
                    ],
                    zero,
                );
                let mut acc1: [uint64x2_t; 6] = Self::neon_csa_init_8(
                    [
                        vreinterpretq_u64_u32(vld1q_u32(p0.add(4))),
                        vreinterpretq_u64_u32(vld1q_u32(p1.add(4))),
                        vreinterpretq_u64_u32(vld1q_u32(p2.add(4))),
                        vreinterpretq_u64_u32(vld1q_u32(p3.add(4))),
                        vreinterpretq_u64_u32(vld1q_u32(p4.add(4))),
                        vreinterpretq_u64_u32(vld1q_u32(p5.add(4))),
                        vreinterpretq_u64_u32(vld1q_u32(p6.add(4))),
                        vreinterpretq_u64_u32(vld1q_u32(p7.add(4))),
                    ],
                    zero,
                );
                Self::neon_accum_pair_bits(
                    words_ptr,
                    wpp,
                    word_off,
                    &bits[8..],
                    &mut acc0,
                    &mut acc1,
                );
                return (acc0, acc1);
            }
            let mut acc0: [uint64x2_t; 6] = [zero; 6];
            let mut acc1: [uint64x2_t; 6] = [zero; 6];
            Self::neon_accum_pair_bits(words_ptr, wpp, word_off, bits, &mut acc0, &mut acc1);
            (acc0, acc1)
        }
    }

    /// Accumulates a slice of query bits into one 128-doc NEON vertical accumulator using 8-input Harley-Seal CSA trees.
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Base pointer to packed bit-plane words.
    /// - `usize` - Words per bit-plane row.
    /// - `usize` - Starting `u32` word offset for the 128-doc block.
    /// - `&[u16]` - Bit-plane indices to accumulate.
    /// - `&mut [uint64x2_t; 6]` - 128-doc vertical accumulator.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_accum_single_bits(
        words_ptr: *const u32,
        wpp: usize,
        word_off: usize,
        bits: &[u16],
        acc: &mut [uint64x2_t; 6],
    ) {
        let (octets, after_oct): (&[[u16; 8]], &[u16]) = bits.as_chunks::<8>();
        let (quads, rem): (&[[u16; 4]], &[u16]) = after_oct.as_chunks::<4>();
        // SAFETY: Caller guarantees all bit indices and `word_off + 4 <= wpp` are in bounds.
        unsafe {
            for oct in octets {
                Self::neon_csa_add_8(
                    acc,
                    [
                        vreinterpretq_u64_u32(vld1q_u32(
                            words_ptr.add(usize::from(oct[0]) * wpp + word_off),
                        )),
                        vreinterpretq_u64_u32(vld1q_u32(
                            words_ptr.add(usize::from(oct[1]) * wpp + word_off),
                        )),
                        vreinterpretq_u64_u32(vld1q_u32(
                            words_ptr.add(usize::from(oct[2]) * wpp + word_off),
                        )),
                        vreinterpretq_u64_u32(vld1q_u32(
                            words_ptr.add(usize::from(oct[3]) * wpp + word_off),
                        )),
                        vreinterpretq_u64_u32(vld1q_u32(
                            words_ptr.add(usize::from(oct[4]) * wpp + word_off),
                        )),
                        vreinterpretq_u64_u32(vld1q_u32(
                            words_ptr.add(usize::from(oct[5]) * wpp + word_off),
                        )),
                        vreinterpretq_u64_u32(vld1q_u32(
                            words_ptr.add(usize::from(oct[6]) * wpp + word_off),
                        )),
                        vreinterpretq_u64_u32(vld1q_u32(
                            words_ptr.add(usize::from(oct[7]) * wpp + word_off),
                        )),
                    ],
                );
            }
            for quad in quads {
                let a0: uint64x2_t = vreinterpretq_u64_u32(vld1q_u32(
                    words_ptr.add(usize::from(quad[0]) * wpp + word_off),
                ));
                let a1: uint64x2_t = vreinterpretq_u64_u32(vld1q_u32(
                    words_ptr.add(usize::from(quad[1]) * wpp + word_off),
                ));
                let a2: uint64x2_t = vreinterpretq_u64_u32(vld1q_u32(
                    words_ptr.add(usize::from(quad[2]) * wpp + word_off),
                ));
                let a3: uint64x2_t = vreinterpretq_u64_u32(vld1q_u32(
                    words_ptr.add(usize::from(quad[3]) * wpp + word_off),
                ));
                Self::neon_csa_add_4(acc, a0, a1, a2, a3);
            }
            for &bit in rem {
                Self::neon_csa_add_1(
                    acc,
                    vreinterpretq_u64_u32(vld1q_u32(
                        words_ptr.add(usize::from(bit) * wpp + word_off),
                    )),
                );
            }
        }
    }

    /// Returns whether any lane in `acc` has a vertical count `>= (1 << shift)` (`shift` in `{2, 3}`).
    ///
    /// # Arguments
    ///
    /// - `&[uint64x2_t; 6]` - 6-plane NEON vertical accumulator.
    /// - `u32` - Power-of-two plane shift (`2` for `>= 4`, `3` for `>= 8`).
    ///
    /// # Returns
    ///
    /// - `uint64x2_t` - Non-zero bitmask iff at least one lane reaches `1 << shift`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_ge_pow2_mask(acc: &[uint64x2_t; 6], shift: u32) -> uint64x2_t {
        // SAFETY: Pure NEON register operations on little-endian aarch64.
        unsafe {
            let hi: uint64x2_t = vorrq_u64(vorrq_u64(acc[3], acc[4]), acc[5]);
            if shift == 2 {
                vorrq_u64(acc[2], hi)
            } else {
                hi
            }
        }
    }

    /// Computes a 3:2 carry-save adder `(sum, carry)` using ARMv8.2 `sha3` `eor3` plus `bsl`.
    ///
    /// # Arguments
    ///
    /// - `uint64x2_t` - First 128-lane vector.
    /// - `uint64x2_t` - Second 128-lane vector.
    /// - `uint64x2_t` - Third 128-lane vector.
    ///
    /// # Returns
    ///
    /// - `(uint64x2_t, uint64x2_t)` - `(a ^ b ^ c, majority(a, b, c))`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg(any(target_os = "macos", target_feature = "sha3"))]
    #[cfg_attr(target_os = "macos", target_feature(enable = "sha3"))]
    #[inline]
    unsafe fn neon_csa3_eor3(
        a: uint64x2_t,
        b: uint64x2_t,
        c: uint64x2_t,
    ) -> (uint64x2_t, uint64x2_t) {
        // SAFETY: ARMv8.2 `sha3` (`eor3`) is baseline on Apple Silicon macOS and enabled via `target_feature` elsewhere.
        unsafe {
            let sum: uint64x2_t;
            let carry: uint64x2_t;
            asm!(
                "eor {carry:v}.16b, {a:v}.16b, {b:v}.16b\nbsl {carry:v}.16b, {c:v}.16b, {a:v}.16b\neor3 {sum:v}.16b, {a:v}.16b, {b:v}.16b, {c:v}.16b",
                a = in(vreg) a,
                b = in(vreg) b,
                c = in(vreg) c,
                carry = out(vreg) carry,
                sum = lateout(vreg) sum,
                options(pure, nomem, nostack),
            );
            (sum, carry)
        }
    }

    /// Computes a 3:2 carry-save adder `(sum, carry)` across three 128-lane NEON vectors using `eor3` when ARMv8.2 `sha3` is available.
    ///
    /// # Arguments
    ///
    /// - `uint64x2_t` - First 128-lane vector.
    /// - `uint64x2_t` - Second 128-lane vector.
    /// - `uint64x2_t` - Third 128-lane vector.
    ///
    /// # Returns
    ///
    /// - `(uint64x2_t, uint64x2_t)` - `(a ^ b ^ c, majority(a, b, c))`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_csa3(a: uint64x2_t, b: uint64x2_t, c: uint64x2_t) -> (uint64x2_t, uint64x2_t) {
        // SAFETY: Pure NEON (and ARMv8.2 `sha3` when enabled) register arithmetic on little-endian aarch64.
        unsafe {
            #[cfg(target_feature = "sha3")]
            {
                Self::neon_csa3_eor3(a, b, c)
            }
            #[cfg(not(target_feature = "sha3"))]
            {
                let ab: uint64x2_t = veorq_u64(a, b);
                (veorq_u64(ab, c), vbslq_u64(ab, c, a))
            }
        }
    }

    /// Advances a 5-plane NEON vertical accumulator (sums `<= 31`) by four loaded 128-lane bit-plane vectors.
    ///
    /// # Arguments
    ///
    /// - `&mut [uint64x2_t; 5]` - 5-plane NEON vertical accumulator.
    /// - `uint64x2_t` - First 128-lane bit-plane vector.
    /// - `uint64x2_t` - Second 128-lane bit-plane vector.
    /// - `uint64x2_t` - Third 128-lane bit-plane vector.
    /// - `uint64x2_t` - Fourth 128-lane bit-plane vector.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_csa5_add_4(
        acc: &mut [uint64x2_t; 5],
        w0: uint64x2_t,
        w1: uint64x2_t,
        w2: uint64x2_t,
        w3: uint64x2_t,
    ) {
        // SAFETY: Pure NEON (and ARMv8.2 `sha3` when enabled) register arithmetic on little-endian aarch64.
        unsafe {
            let (s0, k1_a): (uint64x2_t, uint64x2_t) = Self::neon_csa3(acc[0], w0, w1);
            let (a0, k1_b): (uint64x2_t, uint64x2_t) = Self::neon_csa3(s0, w2, w3);
            acc[0] = a0;
            let (a1, k2): (uint64x2_t, uint64x2_t) = Self::neon_csa3(acc[1], k1_a, k1_b);
            acc[1] = a1;
            let k3: uint64x2_t = vandq_u64(acc[2], k2);
            acc[2] = veorq_u64(acc[2], k2);
            let k4: uint64x2_t = vandq_u64(acc[3], k3);
            acc[3] = veorq_u64(acc[3], k3);
            acc[4] = veorq_u64(acc[4], k4);
        }
    }

    /// Advances a 5-plane NEON vertical accumulator (sums `<= 31`) by three loaded 128-lane bit-plane vectors using a 3:2 CSA.
    ///
    /// # Arguments
    ///
    /// - `&mut [uint64x2_t; 5]` - 5-plane NEON vertical accumulator.
    /// - `uint64x2_t` - First 128-lane bit-plane vector.
    /// - `uint64x2_t` - Second 128-lane bit-plane vector.
    /// - `uint64x2_t` - Third 128-lane bit-plane vector.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_csa5_add_3(
        acc: &mut [uint64x2_t; 5],
        w0: uint64x2_t,
        w1: uint64x2_t,
        w2: uint64x2_t,
    ) {
        // SAFETY: Pure NEON (and ARMv8.2 `sha3` when enabled) register arithmetic on little-endian aarch64.
        unsafe {
            let (s0, k1_a): (uint64x2_t, uint64x2_t) = Self::neon_csa3(acc[0], w0, w1);
            let k1_b: uint64x2_t = vandq_u64(s0, w2);
            acc[0] = veorq_u64(s0, w2);
            let (a1, k2): (uint64x2_t, uint64x2_t) = Self::neon_csa3(acc[1], k1_a, k1_b);
            acc[1] = a1;
            let k3: uint64x2_t = vandq_u64(acc[2], k2);
            acc[2] = veorq_u64(acc[2], k2);
            let k4: uint64x2_t = vandq_u64(acc[3], k3);
            acc[3] = veorq_u64(acc[3], k3);
            acc[4] = veorq_u64(acc[4], k4);
        }
    }

    /// Advances a 5-plane NEON vertical accumulator (sums `<= 31`) by two loaded 128-lane bit-plane vectors using a 3:2 CSA.
    ///
    /// # Arguments
    ///
    /// - `&mut [uint64x2_t; 5]` - 5-plane NEON vertical accumulator.
    /// - `uint64x2_t` - First 128-lane bit-plane vector.
    /// - `uint64x2_t` - Second 128-lane bit-plane vector.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_csa5_add_2(acc: &mut [uint64x2_t; 5], w0: uint64x2_t, w1: uint64x2_t) {
        // SAFETY: Pure NEON (and ARMv8.2 `sha3` when enabled) register arithmetic on little-endian aarch64.
        unsafe {
            let (a0, k1): (uint64x2_t, uint64x2_t) = Self::neon_csa3(acc[0], w0, w1);
            acc[0] = a0;
            let k2: uint64x2_t = vandq_u64(acc[1], k1);
            acc[1] = veorq_u64(acc[1], k1);
            let k3: uint64x2_t = vandq_u64(acc[2], k2);
            acc[2] = veorq_u64(acc[2], k2);
            let k4: uint64x2_t = vandq_u64(acc[3], k3);
            acc[3] = veorq_u64(acc[3], k3);
            acc[4] = veorq_u64(acc[4], k4);
        }
    }

    /// Advances a 5-plane NEON vertical accumulator (sums `<= 31`) by one loaded 128-lane bit-plane vector.
    ///
    /// # Arguments
    ///
    /// - `&mut [uint64x2_t; 5]` - 5-plane NEON vertical accumulator.
    /// - `uint64x2_t` - Loaded 128-lane bit-plane vector.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_csa5_add_1(acc: &mut [uint64x2_t; 5], w: uint64x2_t) {
        // SAFETY: Pure NEON register arithmetic on little-endian aarch64.
        unsafe {
            let k0: uint64x2_t = vandq_u64(acc[0], w);
            acc[0] = veorq_u64(acc[0], w);
            let k1: uint64x2_t = vandq_u64(acc[1], k0);
            acc[1] = veorq_u64(acc[1], k0);
            let k2: uint64x2_t = vandq_u64(acc[2], k1);
            acc[2] = veorq_u64(acc[2], k1);
            let k3: uint64x2_t = vandq_u64(acc[3], k2);
            acc[3] = veorq_u64(acc[3], k2);
            acc[4] = veorq_u64(acc[4], k3);
        }
    }

    /// Loads two 128-lane bit-plane vectors (`16B` per half-tile = `256` docs) from a 16B-striped L1D sub-tile by pre-scaled byte offset (`plane_idx << 4`).
    ///
    /// # Arguments
    ///
    /// - `(*const u8, usize)` - `(base_ptr, half_bytes)` descriptor for the 16B-striped sub-tile.
    /// - `usize` - Pre-scaled byte offset (`plane_idx << 4`).
    ///
    /// # Returns
    ///
    /// - `(uint64x2_t, uint64x2_t)` - Pair of 128-lane bit-plane vectors for consecutive blocks `(b0, b1)`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_load_packed32(
        tile: (*const u8, usize),
        byte_off: usize,
    ) -> (uint64x2_t, uint64x2_t) {
        let (base, half_bytes): (*const u8, usize) = tile;
        // SAFETY: Caller guarantees `byte_off + 16 <= half_bytes` within the 16B-striped sub-tile.
        unsafe {
            (
                vreinterpretq_u64_u32(vld1q_u32(base.add(byte_off).cast::<u32>())),
                vreinterpretq_u64_u32(vld1q_u32(base.add(half_bytes + byte_off).cast::<u32>())),
            )
        }
    }

    /// Loads one 128-lane bit-plane vector (`16B` = `128` docs) from a contiguous 16B-striped L1D half-tile by pre-scaled byte offset (`plane_idx << 4`).
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Base pointer to either contiguous `16B`-per-plane half-tile (`0` or `+half_bytes`).
    /// - `usize` - Pre-scaled byte offset (`plane_idx << 4`).
    ///
    /// # Returns
    ///
    /// - `uint64x2_t` - Loaded 128-lane bit-plane vector.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_load_packed32_half(base: *const u8, byte_off: usize) -> uint64x2_t {
        // SAFETY: Caller guarantees `byte_off + 16` stays within the 16B-striped half-tile.
        unsafe { vreinterpretq_u64_u32(vld1q_u32(base.add(byte_off).cast::<u32>())) }
    }

    /// Computes a 3:2 carry-save adder `(sum, carry)` using ARMv8.2 `sha3` `eor3` on Apple Silicon and `sha3`-enabled targets inside saturating 4-plane kernels.
    ///
    /// # Arguments
    ///
    /// - `uint64x2_t` - First 128-lane vector.
    /// - `uint64x2_t` - Second 128-lane vector.
    /// - `uint64x2_t` - Third 128-lane vector.
    ///
    /// # Returns
    ///
    /// - `(uint64x2_t, uint64x2_t)` - `(a ^ b ^ c, majority(a, b, c))`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(target_os = "macos", target_feature(enable = "sha3"))]
    #[inline]
    unsafe fn neon_csa3_sat4(
        a: uint64x2_t,
        b: uint64x2_t,
        c: uint64x2_t,
    ) -> (uint64x2_t, uint64x2_t) {
        // SAFETY: ARMv8.2 `sha3` (`eor3`) is enabled on all macOS saturating callers and `sha3`-enabled targets.
        unsafe {
            #[cfg(any(target_os = "macos", target_feature = "sha3"))]
            {
                Self::neon_csa3_eor3(a, b, c)
            }
            #[cfg(not(any(target_os = "macos", target_feature = "sha3")))]
            {
                let ab: uint64x2_t = veorq_u64(a, b);
                (veorq_u64(ab, c), vbslq_u64(ab, c, a))
            }
        }
    }

    /// Reduces eight pre-scaled `32B` byte offsets into lanes `acc[0..2]` of one 128-doc saturating 4-plane NEON accumulator and returns its bit-2 carry pair.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Half-block base pointer inside a `32B`-per-plane L1D sub-tile.
    /// - `&[u16; 8]` - Eight pre-scaled `u16` byte offsets (`plane_idx << 5`).
    /// - `&mut [uint64x2_t; 4]` - 128-doc saturating 4-plane accumulator `[a0, a1, a2, ge8]`.
    ///
    /// # Returns
    ///
    /// - `(uint64x2_t, uint64x2_t)` - Bit-2 carry pair `(d0, d1)`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(target_os = "macos", target_feature(enable = "sha3"))]
    #[inline]
    unsafe fn neon_sat4_stage8_128(
        base: *const u8,
        oct: &[u16; 8],
        acc: &mut [uint64x2_t; 4],
    ) -> (uint64x2_t, uint64x2_t) {
        // SAFETY: Caller guarantees every pre-scaled byte offset stays in bounds of `base`; `oct` holds 16 contiguous bytes.
        unsafe {
            let p_idx: *const u64 = oct.as_ptr().cast::<u64>();
            let lo4: u64 = p_idx.read_unaligned();
            let hi4: u64 = p_idx.add(1).read_unaligned();
            let w0: uint64x2_t = Self::neon_load_packed32_half(base, (lo4 & 0xFFFF) as usize);
            let w1: uint64x2_t =
                Self::neon_load_packed32_half(base, ((lo4 >> 16) & 0xFFFF) as usize);
            let (s0, c0): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(acc[0], w0, w1);
            let w2: uint64x2_t =
                Self::neon_load_packed32_half(base, ((lo4 >> 32) & 0xFFFF) as usize);
            let w3: uint64x2_t = Self::neon_load_packed32_half(base, (lo4 >> 48) as usize);
            let w4: uint64x2_t = Self::neon_load_packed32_half(base, (hi4 & 0xFFFF) as usize);
            let (s1, c1): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(w2, w3, w4);
            let (t0, d0): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(acc[1], c0, c1);
            let w5: uint64x2_t =
                Self::neon_load_packed32_half(base, ((hi4 >> 16) & 0xFFFF) as usize);
            let w6: uint64x2_t =
                Self::neon_load_packed32_half(base, ((hi4 >> 32) & 0xFFFF) as usize);
            let w7: uint64x2_t = Self::neon_load_packed32_half(base, (hi4 >> 48) as usize);
            let (s2, c2): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(w5, w6, w7);
            let (a0, c3): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(s0, s1, s2);
            acc[0] = a0;
            let (a1, d1): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(t0, c2, c3);
            acc[1] = a1;
            (d0, d1)
        }
    }

    /// Reduces eight pre-scaled `16B` byte offsets for two independent queries into `(a0, a1)` and `(b0, b1)` and returns both bit-2 carry pairs.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Half-block base pointer inside a `16B`-striped L1D half-tile.
    /// - `&[u16; 8]` - Eight pre-scaled `u16` byte offsets for query A.
    /// - `&[u16; 8]` - Eight pre-scaled `u16` byte offsets for query B.
    /// - `&mut (uint64x2_t, uint64x2_t)` - Bit-0 and bit-1 accumulators `(a0, a1)` for query A.
    /// - `&mut (uint64x2_t, uint64x2_t)` - Bit-0 and bit-1 accumulators `(b0, b1)` for query B.
    ///
    /// # Returns
    ///
    /// - `((uint64x2_t, uint64x2_t), (uint64x2_t, uint64x2_t))` - Bit-2 carry pairs `((d0a, d1a), (d0b, d1b))`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(target_os = "macos", target_feature(enable = "sha3"))]
    #[inline]
    unsafe fn neon_sat4_2q_stage8_128(
        base: *const u8,
        oct_a: &[u16; 8],
        oct_b: &[u16; 8],
        acc_a: &mut (uint64x2_t, uint64x2_t),
        acc_b: &mut (uint64x2_t, uint64x2_t),
    ) -> ((uint64x2_t, uint64x2_t), (uint64x2_t, uint64x2_t)) {
        // SAFETY: Caller guarantees every pre-scaled byte offset stays in bounds of `base`.
        unsafe {
            let pa: *const u64 = oct_a.as_ptr().cast::<u64>();
            let pb: *const u64 = oct_b.as_ptr().cast::<u64>();
            let loa: u64 = pa.read_unaligned();
            let hia: u64 = pa.add(1).read_unaligned();
            let lob: u64 = pb.read_unaligned();
            let hib: u64 = pb.add(1).read_unaligned();
            let (s0a, c0a): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(
                acc_a.0,
                Self::neon_load_packed32_half(base, (loa & 0xFFFF) as usize),
                Self::neon_load_packed32_half(base, ((loa >> 16) & 0xFFFF) as usize),
            );
            let (s0b, c0b): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(
                acc_b.0,
                Self::neon_load_packed32_half(base, (lob & 0xFFFF) as usize),
                Self::neon_load_packed32_half(base, ((lob >> 16) & 0xFFFF) as usize),
            );
            let (s1a, c1a): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(
                Self::neon_load_packed32_half(base, ((loa >> 32) & 0xFFFF) as usize),
                Self::neon_load_packed32_half(base, (loa >> 48) as usize),
                Self::neon_load_packed32_half(base, (hia & 0xFFFF) as usize),
            );
            let (s1b, c1b): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(
                Self::neon_load_packed32_half(base, ((lob >> 32) & 0xFFFF) as usize),
                Self::neon_load_packed32_half(base, (lob >> 48) as usize),
                Self::neon_load_packed32_half(base, (hib & 0xFFFF) as usize),
            );
            let (t0a, d0a): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(acc_a.1, c0a, c1a);
            let (t0b, d0b): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(acc_b.1, c0b, c1b);
            let (s2a, c2a): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(
                Self::neon_load_packed32_half(base, ((hia >> 16) & 0xFFFF) as usize),
                Self::neon_load_packed32_half(base, ((hia >> 32) & 0xFFFF) as usize),
                Self::neon_load_packed32_half(base, (hia >> 48) as usize),
            );
            let (s2b, c2b): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(
                Self::neon_load_packed32_half(base, ((hib >> 16) & 0xFFFF) as usize),
                Self::neon_load_packed32_half(base, ((hib >> 32) & 0xFFFF) as usize),
                Self::neon_load_packed32_half(base, (hib >> 48) as usize),
            );
            let (a0, c3a): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(s0a, s1a, s2a);
            let (b0, c3b): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(s0b, s1b, s2b);
            acc_a.0 = a0;
            acc_b.0 = b0;
            let (a1, d1a): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(t0a, c2a, c3a);
            let (b1, d1b): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(t0b, c2b, c3b);
            acc_a.1 = a1;
            acc_b.1 = b1;
            ((d0a, d1a), (d0b, d1b))
        }
    }

    /// Accumulates eight pre-scaled `32B` byte offsets for two independent queries `(acc_a, acc_b)` simultaneously in lockstep over one 128-doc half-block with zero NEON spills.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Half-block base pointer inside a `32B`-per-plane L1D sub-tile.
    /// - `&[u16; 8]` - Eight pre-scaled `u16` byte offsets for query A.
    /// - `&[u16; 8]` - Eight pre-scaled `u16` byte offsets for query B.
    /// - `&mut [uint64x2_t; 4]` - Saturating 4-plane accumulator for query A.
    /// - `&mut [uint64x2_t; 4]` - Saturating 4-plane accumulator for query B.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(target_os = "macos", target_feature(enable = "sha3"))]
    #[inline]
    unsafe fn neon_sat4_2q_add8_128(
        base: *const u8,
        oct_a: &[u16; 8],
        oct_b: &[u16; 8],
        acc_a: &mut [uint64x2_t; 4],
        acc_b: &mut [uint64x2_t; 4],
    ) {
        // SAFETY: Caller guarantees every pre-scaled byte offset stays in bounds of `base`.
        unsafe {
            let mut ab01_a: (uint64x2_t, uint64x2_t) = (acc_a[0], acc_a[1]);
            let mut ab01_b: (uint64x2_t, uint64x2_t) = (acc_b[0], acc_b[1]);
            let ((d0a, d1a), (d0b, d1b)): ((uint64x2_t, uint64x2_t), (uint64x2_t, uint64x2_t)) =
                Self::neon_sat4_2q_stage8_128(base, oct_a, oct_b, &mut ab01_a, &mut ab01_b);
            acc_a[0] = ab01_a.0;
            acc_a[1] = ab01_a.1;
            acc_b[0] = ab01_b.0;
            acc_b[1] = ab01_b.1;
            let (a2, e0a): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(acc_a[2], d0a, d1a);
            let (b2, e0b): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(acc_b[2], d0b, d1b);
            acc_a[2] = a2;
            acc_b[2] = b2;
            acc_a[3] = vorrq_u64(acc_a[3], e0a);
            acc_b[3] = vorrq_u64(acc_b[3], e0b);
        }
    }

    /// Accumulates four pre-scaled `16B` byte offsets for two independent queries `(acc_a, acc_b)` in lockstep over one 128-doc half-block.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Half-block base pointer inside a `16B`-striped half-tile.
    /// - `&[u16; 4]` - Four pre-scaled `u16` byte offsets for query A.
    /// - `&[u16; 4]` - Four pre-scaled `u16` byte offsets for query B.
    /// - `&mut [uint64x2_t; 4]` - Saturating 4-plane accumulator for query A.
    /// - `&mut [uint64x2_t; 4]` - Saturating 4-plane accumulator for query B.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(target_os = "macos", target_feature(enable = "sha3"))]
    #[inline]
    unsafe fn neon_sat4_2q_add4_128(
        base: *const u8,
        q_a: &[u16; 4],
        q_b: &[u16; 4],
        acc_a: &mut [uint64x2_t; 4],
        acc_b: &mut [uint64x2_t; 4],
    ) {
        // SAFETY: Caller guarantees every pre-scaled byte offset stays in bounds of `base`.
        unsafe {
            let qa: u64 = q_a.as_ptr().cast::<u64>().read_unaligned();
            let qb: u64 = q_b.as_ptr().cast::<u64>().read_unaligned();
            let (s0a, k1_0a): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(
                acc_a[0],
                Self::neon_load_packed32_half(base, (qa & 0xFFFF) as usize),
                Self::neon_load_packed32_half(base, ((qa >> 16) & 0xFFFF) as usize),
            );
            let (s0b, k1_0b): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(
                acc_b[0],
                Self::neon_load_packed32_half(base, (qb & 0xFFFF) as usize),
                Self::neon_load_packed32_half(base, ((qb >> 16) & 0xFFFF) as usize),
            );
            let (a0, k1_1a): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(
                s0a,
                Self::neon_load_packed32_half(base, ((qa >> 32) & 0xFFFF) as usize),
                Self::neon_load_packed32_half(base, (qa >> 48) as usize),
            );
            let (b0, k1_1b): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(
                s0b,
                Self::neon_load_packed32_half(base, ((qb >> 32) & 0xFFFF) as usize),
                Self::neon_load_packed32_half(base, (qb >> 48) as usize),
            );
            acc_a[0] = a0;
            acc_b[0] = b0;
            let (a1, k2a): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(acc_a[1], k1_0a, k1_1a);
            let (b1, k2b): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(acc_b[1], k1_0b, k1_1b);
            acc_a[1] = a1;
            acc_b[1] = b1;
            acc_a[3] = vorrq_u64(acc_a[3], vandq_u64(acc_a[2], k2a));
            acc_b[3] = vorrq_u64(acc_b[3], vandq_u64(acc_b[2], k2b));
            acc_a[2] = veorq_u64(acc_a[2], k2a);
            acc_b[2] = veorq_u64(acc_b[2], k2b);
        }
    }

    /// Initializes one 128-doc saturating 4-plane NEON accumulator (`[a0, a1, a2, ge8]`) from `1..=63` pre-scaled byte offsets in a `32B`-per-plane half-block.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Half-block base pointer inside a `32B`-per-plane L1D sub-tile.
    /// - `&[u16]` - Pre-scaled `u16` byte offsets (`1 <= len <= 63`).
    /// - `uint64x2_t` - Zero vector.
    ///
    /// # Returns
    ///
    /// - `[uint64x2_t; 4]` - Populated 128-doc saturating 4-plane accumulator.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(target_os = "macos", target_feature(enable = "sha3"))]
    #[inline]
    unsafe fn neon_init_sat4_128(
        base: *const u8,
        offs: &[u16],
        zero: uint64x2_t,
    ) -> [uint64x2_t; 4] {
        let len: usize = offs.len();
        // SAFETY: Caller guarantees `1 <= len <= 63` and every pre-scaled byte offset stays in bounds.
        unsafe {
            if len >= 8 {
                let p_idx: *const u64 = offs.as_ptr().cast::<u64>();
                let lo4: u64 = p_idx.read_unaligned();
                let hi4: u64 = p_idx.add(1).read_unaligned();
                let (s0, c0): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(
                    Self::neon_load_packed32_half(base, (lo4 & 0xFFFF) as usize),
                    Self::neon_load_packed32_half(base, ((lo4 >> 16) & 0xFFFF) as usize),
                    Self::neon_load_packed32_half(base, ((lo4 >> 32) & 0xFFFF) as usize),
                );
                let (s1, c1): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(
                    Self::neon_load_packed32_half(base, (lo4 >> 48) as usize),
                    Self::neon_load_packed32_half(base, (hi4 & 0xFFFF) as usize),
                    Self::neon_load_packed32_half(base, ((hi4 >> 16) & 0xFFFF) as usize),
                );
                let w6: uint64x2_t =
                    Self::neon_load_packed32_half(base, ((hi4 >> 32) & 0xFFFF) as usize);
                let w7: uint64x2_t = Self::neon_load_packed32_half(base, (hi4 >> 48) as usize);
                let (s2, c2): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(s0, s1, w6);
                let a0: uint64x2_t = veorq_u64(s2, w7);
                let c3: uint64x2_t = vandq_u64(s2, w7);
                let (t0, d0): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(c0, c1, c2);
                let a1: uint64x2_t = veorq_u64(t0, c3);
                let d1: uint64x2_t = vandq_u64(t0, c3);
                let mut acc: [uint64x2_t; 4] = [a0, a1, veorq_u64(d0, d1), vandq_u64(d0, d1)];
                if len > 8 {
                    Self::neon_accum_sat4_128(base, offs.get_unchecked(8..), &mut acc);
                }
                return acc;
            }
            let w0: uint64x2_t =
                Self::neon_load_packed32_half(base, usize::from(*offs.get_unchecked(0)));
            if len == 1 {
                return [w0, zero, zero, zero];
            }
            let w1: uint64x2_t =
                Self::neon_load_packed32_half(base, usize::from(*offs.get_unchecked(1)));
            if len == 2 {
                return [veorq_u64(w0, w1), vandq_u64(w0, w1), zero, zero];
            }
            let w2: uint64x2_t =
                Self::neon_load_packed32_half(base, usize::from(*offs.get_unchecked(2)));
            let (a0, a1): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(w0, w1, w2);
            let mut acc: [uint64x2_t; 4] = [a0, a1, zero, zero];
            if len > 3 {
                Self::neon_accum_sat4_128(base, offs.get_unchecked(3..), &mut acc);
            }
            acc
        }
    }

    /// Accumulates `rem` (`0..=7`) trailing `16B`-striped byte offsets into two independent saturating 4-plane NEON accumulators `(acc_a, acc_b)` without slice indirection.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Half-block base pointer inside a `16B`-striped L1D half-tile.
    /// - `*const u16` - Pointer to `rem` pre-scaled `u16` byte offsets for query A.
    /// - `*const u16` - Pointer to `rem` pre-scaled `u16` byte offsets for query B.
    /// - `usize` - Number of trailing offsets per query (`0..=7`).
    /// - `&mut [uint64x2_t; 4]` - Saturating 4-plane accumulator for query A.
    /// - `&mut [uint64x2_t; 4]` - Saturating 4-plane accumulator for query B.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(target_os = "macos", target_feature(enable = "sha3"))]
    #[inline]
    unsafe fn neon_sat4_2q_add_rem7_128(
        base: *const u8,
        pa: *const u16,
        pb: *const u16,
        rem: usize,
        acc_a: &mut [uint64x2_t; 4],
        acc_b: &mut [uint64x2_t; 4],
    ) {
        // SAFETY: Caller guarantees `rem <= 7` and `pa`/`pb` each hold `rem` valid pre-scaled byte offsets.
        unsafe {
            let mut off: usize = 0;
            if rem >= 4 {
                Self::neon_sat4_2q_add4_128(
                    base,
                    &*(pa.cast::<[u16; 4]>()),
                    &*(pb.cast::<[u16; 4]>()),
                    acc_a,
                    acc_b,
                );
                off = 4;
            }
            while off < rem {
                let wa: uint64x2_t = Self::neon_load_packed32_half(base, usize::from(*pa.add(off)));
                let wb: uint64x2_t = Self::neon_load_packed32_half(base, usize::from(*pb.add(off)));
                let k1a: uint64x2_t = vandq_u64(acc_a[0], wa);
                acc_a[0] = veorq_u64(acc_a[0], wa);
                let k1b: uint64x2_t = vandq_u64(acc_b[0], wb);
                acc_b[0] = veorq_u64(acc_b[0], wb);
                let k2a: uint64x2_t = vandq_u64(acc_a[1], k1a);
                acc_a[1] = veorq_u64(acc_a[1], k1a);
                let k2b: uint64x2_t = vandq_u64(acc_b[1], k1b);
                acc_b[1] = veorq_u64(acc_b[1], k1b);
                acc_a[3] = vorrq_u64(acc_a[3], vandq_u64(acc_a[2], k2a));
                acc_a[2] = veorq_u64(acc_a[2], k2a);
                acc_b[3] = vorrq_u64(acc_b[3], vandq_u64(acc_b[2], k2b));
                acc_b[2] = veorq_u64(acc_b[2], k2b);
                off += 1;
            }
        }
    }

    /// Evaluates one packed 32-bit Jaccard pair (`1 <= s_len <= 8`, `ua_len == ub_len == 32 - s_len`) stored in one contiguous 128-byte cache line `[u16; 64]` and directly returns exact `>= THR` masks by fusing the final tail bit into the threshold predicate.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Half-block base pointer inside a `16B`-striped L1D half-tile.
    /// - `[uint64x2_t; 4]` - Precomputed saturating 4-plane accumulator for the shared prefix.
    /// - `&[u16; 64]` - Contiguous 128-byte pair descriptor packing interleaved 24-bit `ua/ub` octets, shared offsets, tail offsets, and `s_len` at slot `63`.
    ///
    /// # Returns
    ///
    /// - `(uint64x2_t, uint64x2_t)` - Exact 128-lane threshold masks `(ge_a, ge_b)`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(target_os = "macos", target_feature(enable = "sha3"))]
    #[inline]
    unsafe fn neon_finish_pair32_packed64_thr_128<const THR: u32>(
        base: *const u8,
        sh: [uint64x2_t; 4],
        p64: &[u16; 64],
    ) -> (uint64x2_t, uint64x2_t) {
        // SAFETY: Caller guarantees `1 <= p64[63] <= 8` and all packed offsets stay in bounds of `base`.
        unsafe {
            let mut acc_a: [uint64x2_t; 4] = sh;
            let mut acc_b: [uint64x2_t; 4] = sh;
            let p16: *const u16 = p64.as_ptr();
            Self::neon_sat4_2q_add8_128(
                base,
                &*(p16.cast::<[u16; 8]>()),
                &*(p16.add(8).cast::<[u16; 8]>()),
                &mut acc_a,
                &mut acc_b,
            );
            Self::neon_sat4_2q_add8_128(
                base,
                &*(p16.add(16).cast::<[u16; 8]>()),
                &*(p16.add(24).cast::<[u16; 8]>()),
                &mut acc_a,
                &mut acc_b,
            );
            Self::neon_sat4_2q_add8_128(
                base,
                &*(p16.add(32).cast::<[u16; 8]>()),
                &*(p16.add(40).cast::<[u16; 8]>()),
                &mut acc_a,
                &mut acc_b,
            );
            let s_len: usize = usize::from(*p16.add(63));
            let rem: usize = 8 - s_len;
            if rem != 0 {
                let tail_a: *const u16 = p16.add(48 + s_len);
                let tail_b: *const u16 = p16.add(56);
                let body: usize = rem - 1;
                if body != 0 {
                    Self::neon_sat4_2q_add_rem7_128(
                        base, tail_a, tail_b, body, &mut acc_a, &mut acc_b,
                    );
                }
                let wa: uint64x2_t =
                    Self::neon_load_packed32_half(base, usize::from(*tail_a.add(body)));
                let wb: uint64x2_t =
                    Self::neon_load_packed32_half(base, usize::from(*tail_b.add(body)));
                (
                    Self::neon_threshold_ge_sat4_plus1::<THR>(&acc_a, wa),
                    Self::neon_threshold_ge_sat4_plus1::<THR>(&acc_b, wb),
                )
            } else {
                (
                    Self::neon_threshold_ge_sat4::<THR>(&acc_a),
                    Self::neon_threshold_ge_sat4::<THR>(&acc_b),
                )
            }
        }
    }

    /// Initializes two saturating 4-plane NEON accumulators (`[a0, a1, a2, ge8]`) from 15 pre-scaled byte offsets per query using an exact 11-CSA (`33`-op) Harley-Seal 15:4 compressor with zero spills.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Half-block base pointer inside a `16B`-striped L1D half-tile.
    /// - `*const u16` - Pointer to at least 16 contiguous pre-scaled `u16` byte offsets for query A (first 15 consumed).
    /// - `*const u16` - Pointer to at least 16 contiguous pre-scaled `u16` byte offsets for query B (first 15 consumed).
    ///
    /// # Returns
    ///
    /// - `([uint64x2_t; 4], [uint64x2_t; 4])` - Exact 4-plane accumulators `(acc_a, acc_b)` holding counts in `0..=15`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(target_os = "macos", target_feature(enable = "sha3"))]
    #[inline]
    unsafe fn neon_init15_sat4_2q_128(
        base: *const u8,
        pa16: *const u16,
        pb16: *const u16,
    ) -> ([uint64x2_t; 4], [uint64x2_t; 4]) {
        // SAFETY: Caller guarantees 16 readable `u16` entries at `pa16`/`pb16` and all first 15 offsets stay in bounds of `base`.
        unsafe {
            let pa: *const u64 = pa16.cast::<u64>();
            let pb: *const u64 = pb16.cast::<u64>();
            let la0: u64 = pa.read_unaligned();
            let la1: u64 = pa.add(1).read_unaligned();
            let lb0: u64 = pb.read_unaligned();
            let lb1: u64 = pb.add(1).read_unaligned();
            let (s0a, c0a): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(
                Self::neon_load_packed32_half(base, (la0 & 0xFFFF) as usize),
                Self::neon_load_packed32_half(base, ((la0 >> 16) & 0xFFFF) as usize),
                Self::neon_load_packed32_half(base, ((la0 >> 32) & 0xFFFF) as usize),
            );
            let (s0b, c0b): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(
                Self::neon_load_packed32_half(base, (lb0 & 0xFFFF) as usize),
                Self::neon_load_packed32_half(base, ((lb0 >> 16) & 0xFFFF) as usize),
                Self::neon_load_packed32_half(base, ((lb0 >> 32) & 0xFFFF) as usize),
            );
            let (s1a, c1a): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(
                Self::neon_load_packed32_half(base, (la0 >> 48) as usize),
                Self::neon_load_packed32_half(base, (la1 & 0xFFFF) as usize),
                Self::neon_load_packed32_half(base, ((la1 >> 16) & 0xFFFF) as usize),
            );
            let (s1b, c1b): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(
                Self::neon_load_packed32_half(base, (lb0 >> 48) as usize),
                Self::neon_load_packed32_half(base, (lb1 & 0xFFFF) as usize),
                Self::neon_load_packed32_half(base, ((lb1 >> 16) & 0xFFFF) as usize),
            );
            let la2: u64 = pa.add(2).read_unaligned();
            let lb2: u64 = pb.add(2).read_unaligned();
            let (s2a, c2a): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(
                Self::neon_load_packed32_half(base, ((la1 >> 32) & 0xFFFF) as usize),
                Self::neon_load_packed32_half(base, (la1 >> 48) as usize),
                Self::neon_load_packed32_half(base, (la2 & 0xFFFF) as usize),
            );
            let (s2b, c2b): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(
                Self::neon_load_packed32_half(base, ((lb1 >> 32) & 0xFFFF) as usize),
                Self::neon_load_packed32_half(base, (lb1 >> 48) as usize),
                Self::neon_load_packed32_half(base, (lb2 & 0xFFFF) as usize),
            );
            let (u0a, c5a): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(s0a, s1a, s2a);
            let (u0b, c5b): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(s0b, s1b, s2b);
            let (t0a, d0a): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(c0a, c1a, c2a);
            let (t0b, d0b): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(c0b, c1b, c2b);
            let (s3a, c3a): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(
                Self::neon_load_packed32_half(base, ((la2 >> 16) & 0xFFFF) as usize),
                Self::neon_load_packed32_half(base, ((la2 >> 32) & 0xFFFF) as usize),
                Self::neon_load_packed32_half(base, (la2 >> 48) as usize),
            );
            let (s3b, c3b): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(
                Self::neon_load_packed32_half(base, ((lb2 >> 16) & 0xFFFF) as usize),
                Self::neon_load_packed32_half(base, ((lb2 >> 32) & 0xFFFF) as usize),
                Self::neon_load_packed32_half(base, (lb2 >> 48) as usize),
            );
            let la3: u64 = pa.add(3).read_unaligned();
            let lb3: u64 = pb.add(3).read_unaligned();
            let (s4a, c4a): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(
                Self::neon_load_packed32_half(base, (la3 & 0xFFFF) as usize),
                Self::neon_load_packed32_half(base, ((la3 >> 16) & 0xFFFF) as usize),
                Self::neon_load_packed32_half(base, ((la3 >> 32) & 0xFFFF) as usize),
            );
            let (s4b, c4b): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(
                Self::neon_load_packed32_half(base, (lb3 & 0xFFFF) as usize),
                Self::neon_load_packed32_half(base, ((lb3 >> 16) & 0xFFFF) as usize),
                Self::neon_load_packed32_half(base, ((lb3 >> 32) & 0xFFFF) as usize),
            );
            let (a0, c6a): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(u0a, s3a, s4a);
            let (b0, c6b): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(u0b, s3b, s4b);
            let (t1a, d1a): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(c3a, c4a, c5a);
            let (t1b, d1b): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(c3b, c4b, c5b);
            let (a1, d2a): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(t0a, t1a, c6a);
            let (b1, d2b): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(t0b, t1b, c6b);
            let (a2, a3): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(d0a, d1a, d2a);
            let (b2, b3): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(d0b, d1b, d2b);
            ([a0, a1, a2, a3], [b0, b1, b2, b3])
        }
    }

    /// Evaluates two 32-bit queries packed contiguously `[qa0..32, qb0..32]` in one 128-byte cache line using a 15:4 + 8 + 8 tree and fuses the 32nd bit directly into the exact `>= THR` predicate (`-6` NEON ops/query).
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Half-block base pointer inside a `16B`-striped L1D half-tile.
    /// - `&[u16; 64]` - Contiguous pre-scaled `u16` byte offsets `[qa0..32, qb0..32]`.
    ///
    /// # Returns
    ///
    /// - `(uint64x2_t, uint64x2_t)` - Exact 128-lane threshold masks `(ge_a, ge_b)`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(target_os = "macos", target_feature(enable = "sha3"))]
    #[inline]
    unsafe fn neon_eval_sat4_2q_packed64_thr_128<const THR: u32>(
        base: *const u8,
        p64: &[u16; 64],
    ) -> (uint64x2_t, uint64x2_t) {
        // SAFETY: Caller guarantees every pre-scaled byte offset in `p64` stays in bounds of `base`.
        unsafe {
            let p16: *const u16 = p64.as_ptr();
            let (mut acc_a, mut acc_b): ([uint64x2_t; 4], [uint64x2_t; 4]) =
                Self::neon_init15_sat4_2q_128(base, p16, p16.add(32));
            Self::neon_sat4_2q_add8_128(
                base,
                &*(p16.add(15).cast::<[u16; 8]>()),
                &*(p16.add(47).cast::<[u16; 8]>()),
                &mut acc_a,
                &mut acc_b,
            );
            Self::neon_sat4_2q_add8_128(
                base,
                &*(p16.add(23).cast::<[u16; 8]>()),
                &*(p16.add(55).cast::<[u16; 8]>()),
                &mut acc_a,
                &mut acc_b,
            );
            let wa: uint64x2_t = Self::neon_load_packed32_half(base, usize::from(*p16.add(31)));
            let wb: uint64x2_t = Self::neon_load_packed32_half(base, usize::from(*p16.add(63)));
            (
                Self::neon_threshold_ge_sat4_plus1::<THR>(&acc_a, wa),
                Self::neon_threshold_ge_sat4_plus1::<THR>(&acc_b, wb),
            )
        }
    }

    /// Initializes and accumulates two independent queries `(qa, qb)` in lockstep over one 128-doc half-block with zero NEON spills.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Half-block base pointer inside a `32B`-per-plane L1D sub-tile.
    /// - `&[u16]` - Pre-scaled `u16` byte offsets for query A (`1 <= len <= 63`).
    /// - `&[u16]` - Pre-scaled `u16` byte offsets for query B (`1 <= len <= 63`).
    /// - `uint64x2_t` - Zero vector.
    ///
    /// # Returns
    ///
    /// - `([uint64x2_t; 4], [uint64x2_t; 4])` - Completed saturating 4-plane accumulators `(acc_a, acc_b)`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(target_os = "macos", target_feature(enable = "sha3"))]
    #[inline]
    unsafe fn neon_init_sat4_2q_128(
        base: *const u8,
        qa: &[u16],
        qb: &[u16],
        zero: uint64x2_t,
    ) -> ([uint64x2_t; 4], [uint64x2_t; 4]) {
        // SAFETY: Caller guarantees `1 <= len <= 63` and every pre-scaled byte offset stays in bounds.
        unsafe {
            if qa.len() >= 16 && qb.len() >= 16 {
                let (mut acc_a, mut acc_b): ([uint64x2_t; 4], [uint64x2_t; 4]) =
                    Self::neon_init15_sat4_2q_128(base, qa.as_ptr(), qb.as_ptr());
                let mut ra: &[u16] = qa.get_unchecked(15..);
                let mut rb: &[u16] = qb.get_unchecked(15..);
                while ra.len() >= 8 && rb.len() >= 8 {
                    let oa: &[u16; 8] = &*(ra.as_ptr().cast::<[u16; 8]>());
                    let ob: &[u16; 8] = &*(rb.as_ptr().cast::<[u16; 8]>());
                    Self::neon_sat4_2q_add8_128(base, oa, ob, &mut acc_a, &mut acc_b);
                    ra = ra.get_unchecked(8..);
                    rb = rb.get_unchecked(8..);
                }
                if ra.len() >= 4 && rb.len() >= 4 {
                    let qa4: &[u16; 4] = &*(ra.as_ptr().cast::<[u16; 4]>());
                    let qb4: &[u16; 4] = &*(rb.as_ptr().cast::<[u16; 4]>());
                    Self::neon_sat4_2q_add4_128(base, qa4, qb4, &mut acc_a, &mut acc_b);
                    ra = ra.get_unchecked(4..);
                    rb = rb.get_unchecked(4..);
                }
                if !ra.is_empty() {
                    Self::neon_accum_sat4_128(base, ra, &mut acc_a);
                }
                if !rb.is_empty() {
                    Self::neon_accum_sat4_128(base, rb, &mut acc_b);
                }
                return (acc_a, acc_b);
            }
            if qa.len() >= 8 && qb.len() >= 8 {
                let pa: *const u64 = qa.as_ptr().cast::<u64>();
                let pb: *const u64 = qb.as_ptr().cast::<u64>();
                let loa: u64 = pa.read_unaligned();
                let hia: u64 = pa.add(1).read_unaligned();
                let lob: u64 = pb.read_unaligned();
                let hib: u64 = pb.add(1).read_unaligned();
                let (s0a, c0a): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(
                    Self::neon_load_packed32_half(base, (loa & 0xFFFF) as usize),
                    Self::neon_load_packed32_half(base, ((loa >> 16) & 0xFFFF) as usize),
                    Self::neon_load_packed32_half(base, ((loa >> 32) & 0xFFFF) as usize),
                );
                let (s0b, c0b): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(
                    Self::neon_load_packed32_half(base, (lob & 0xFFFF) as usize),
                    Self::neon_load_packed32_half(base, ((lob >> 16) & 0xFFFF) as usize),
                    Self::neon_load_packed32_half(base, ((lob >> 32) & 0xFFFF) as usize),
                );
                let (s1a, c1a): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(
                    Self::neon_load_packed32_half(base, (loa >> 48) as usize),
                    Self::neon_load_packed32_half(base, (hia & 0xFFFF) as usize),
                    Self::neon_load_packed32_half(base, ((hia >> 16) & 0xFFFF) as usize),
                );
                let (s1b, c1b): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(
                    Self::neon_load_packed32_half(base, (lob >> 48) as usize),
                    Self::neon_load_packed32_half(base, (hib & 0xFFFF) as usize),
                    Self::neon_load_packed32_half(base, ((hib >> 16) & 0xFFFF) as usize),
                );
                let w6a: uint64x2_t =
                    Self::neon_load_packed32_half(base, ((hia >> 32) & 0xFFFF) as usize);
                let w7a: uint64x2_t = Self::neon_load_packed32_half(base, (hia >> 48) as usize);
                let w6b: uint64x2_t =
                    Self::neon_load_packed32_half(base, ((hib >> 32) & 0xFFFF) as usize);
                let w7b: uint64x2_t = Self::neon_load_packed32_half(base, (hib >> 48) as usize);
                let (s2a, c2a): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(s0a, s1a, w6a);
                let (s2b, c2b): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(s0b, s1b, w6b);
                let a0: uint64x2_t = veorq_u64(s2a, w7a);
                let c3a: uint64x2_t = vandq_u64(s2a, w7a);
                let b0: uint64x2_t = veorq_u64(s2b, w7b);
                let c3b: uint64x2_t = vandq_u64(s2b, w7b);
                let (t0a, d0a): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(c0a, c1a, c2a);
                let (t0b, d0b): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(c0b, c1b, c2b);
                let a1: uint64x2_t = veorq_u64(t0a, c3a);
                let d1a: uint64x2_t = vandq_u64(t0a, c3a);
                let b1: uint64x2_t = veorq_u64(t0b, c3b);
                let d1b: uint64x2_t = vandq_u64(t0b, c3b);
                let mut acc_a: [uint64x2_t; 4] = [a0, a1, veorq_u64(d0a, d1a), vandq_u64(d0a, d1a)];
                let mut acc_b: [uint64x2_t; 4] = [b0, b1, veorq_u64(d0b, d1b), vandq_u64(d0b, d1b)];
                let mut ra: &[u16] = qa.get_unchecked(8..);
                let mut rb: &[u16] = qb.get_unchecked(8..);
                while ra.len() >= 8 && rb.len() >= 8 {
                    let oa: &[u16; 8] = &*(ra.as_ptr().cast::<[u16; 8]>());
                    let ob: &[u16; 8] = &*(rb.as_ptr().cast::<[u16; 8]>());
                    Self::neon_sat4_2q_add8_128(base, oa, ob, &mut acc_a, &mut acc_b);
                    ra = ra.get_unchecked(8..);
                    rb = rb.get_unchecked(8..);
                }
                if ra.len() >= 4 && rb.len() >= 4 {
                    let qa4: &[u16; 4] = &*(ra.as_ptr().cast::<[u16; 4]>());
                    let qb4: &[u16; 4] = &*(rb.as_ptr().cast::<[u16; 4]>());
                    Self::neon_sat4_2q_add4_128(base, qa4, qb4, &mut acc_a, &mut acc_b);
                    ra = ra.get_unchecked(4..);
                    rb = rb.get_unchecked(4..);
                }
                if !ra.is_empty() {
                    Self::neon_accum_sat4_128(base, ra, &mut acc_a);
                }
                if !rb.is_empty() {
                    Self::neon_accum_sat4_128(base, rb, &mut acc_b);
                }
                return (acc_a, acc_b);
            }
            if qa.len() >= 4 && qb.len() >= 4 {
                let loa: u64 = qa.as_ptr().cast::<u64>().read_unaligned();
                let lob: u64 = qb.as_ptr().cast::<u64>().read_unaligned();
                let (s0a, c0a): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(
                    Self::neon_load_packed32_half(base, (loa & 0xFFFF) as usize),
                    Self::neon_load_packed32_half(base, ((loa >> 16) & 0xFFFF) as usize),
                    Self::neon_load_packed32_half(base, ((loa >> 32) & 0xFFFF) as usize),
                );
                let (s0b, c0b): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(
                    Self::neon_load_packed32_half(base, (lob & 0xFFFF) as usize),
                    Self::neon_load_packed32_half(base, ((lob >> 16) & 0xFFFF) as usize),
                    Self::neon_load_packed32_half(base, ((lob >> 32) & 0xFFFF) as usize),
                );
                let w3a: uint64x2_t = Self::neon_load_packed32_half(base, (loa >> 48) as usize);
                let w3b: uint64x2_t = Self::neon_load_packed32_half(base, (lob >> 48) as usize);
                let a0: uint64x2_t = veorq_u64(s0a, w3a);
                let c1a: uint64x2_t = vandq_u64(s0a, w3a);
                let b0: uint64x2_t = veorq_u64(s0b, w3b);
                let c1b: uint64x2_t = vandq_u64(s0b, w3b);
                let mut acc_a: [uint64x2_t; 4] =
                    [a0, veorq_u64(c0a, c1a), vandq_u64(c0a, c1a), zero];
                let mut acc_b: [uint64x2_t; 4] =
                    [b0, veorq_u64(c0b, c1b), vandq_u64(c0b, c1b), zero];
                let ra: &[u16] = qa.get_unchecked(4..);
                let rb: &[u16] = qb.get_unchecked(4..);
                if !ra.is_empty() {
                    Self::neon_accum_sat4_128(base, ra, &mut acc_a);
                }
                if !rb.is_empty() {
                    Self::neon_accum_sat4_128(base, rb, &mut acc_b);
                }
                return (acc_a, acc_b);
            }
            (
                Self::neon_init_sat4_128(base, qa, zero),
                Self::neon_init_sat4_128(base, qb, zero),
            )
        }
    }

    /// Accumulates arbitrary pre-scaled `32B` byte offsets (`0..=63`) into one 128-doc saturating 4-plane NEON accumulator (`[a0, a1, a2, ge8]`).
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Half-block base pointer inside a `32B`-per-plane L1D sub-tile.
    /// - `&[u16]` - Pre-scaled `u16` byte offsets to accumulate.
    /// - `&mut [uint64x2_t; 4]` - 128-doc saturating 4-plane accumulator.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(target_os = "macos", target_feature(enable = "sha3"))]
    #[inline]
    unsafe fn neon_accum_sat4_128(base: *const u8, offs: &[u16], acc: &mut [uint64x2_t; 4]) {
        let mut rest: &[u16] = offs;
        // SAFETY: Caller guarantees every pre-scaled byte offset stays in bounds of `base`.
        unsafe {
            while rest.len() >= 16 {
                let lo8: &[u16; 8] = &*(rest.as_ptr().cast::<[u16; 8]>());
                let hi8: &[u16; 8] = &*(rest.as_ptr().add(8).cast::<[u16; 8]>());
                let (d0, d1): (uint64x2_t, uint64x2_t) = Self::neon_sat4_stage8_128(base, lo8, acc);
                let (d2, d3): (uint64x2_t, uint64x2_t) = Self::neon_sat4_stage8_128(base, hi8, acc);
                let (t2, e0): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(acc[2], d0, d1);
                let (a2, e1): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(t2, d2, d3);
                acc[2] = a2;
                acc[3] = vorrq_u64(acc[3], vorrq_u64(e0, e1));
                rest = rest.get_unchecked(16..);
            }
            if rest.len() >= 8 {
                let oct: &[u16; 8] = &*(rest.as_ptr().cast::<[u16; 8]>());
                let (d0, d1): (uint64x2_t, uint64x2_t) = Self::neon_sat4_stage8_128(base, oct, acc);
                let (a2, e0): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(acc[2], d0, d1);
                acc[2] = a2;
                acc[3] = vorrq_u64(acc[3], e0);
                rest = rest.get_unchecked(8..);
            }
            if rest.len() >= 4 {
                let q4: u64 = rest.as_ptr().cast::<u64>().read_unaligned();
                let w0: uint64x2_t = Self::neon_load_packed32_half(base, (q4 & 0xFFFF) as usize);
                let w1: uint64x2_t =
                    Self::neon_load_packed32_half(base, ((q4 >> 16) & 0xFFFF) as usize);
                let w2: uint64x2_t =
                    Self::neon_load_packed32_half(base, ((q4 >> 32) & 0xFFFF) as usize);
                let w3: uint64x2_t = Self::neon_load_packed32_half(base, (q4 >> 48) as usize);
                let (s0, k1_0): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(acc[0], w0, w1);
                let (a0, k1_1): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(s0, w2, w3);
                acc[0] = a0;
                let (a1, k2): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(acc[1], k1_0, k1_1);
                acc[1] = a1;
                acc[3] = vorrq_u64(acc[3], vandq_u64(acc[2], k2));
                acc[2] = veorq_u64(acc[2], k2);
                rest = rest.get_unchecked(4..);
            }
            match rest.len() {
                3 => {
                    let w0: uint64x2_t =
                        Self::neon_load_packed32_half(base, usize::from(*rest.get_unchecked(0)));
                    let w1: uint64x2_t =
                        Self::neon_load_packed32_half(base, usize::from(*rest.get_unchecked(1)));
                    let w2: uint64x2_t =
                        Self::neon_load_packed32_half(base, usize::from(*rest.get_unchecked(2)));
                    let (s0, k1_0): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(acc[0], w0, w1);
                    let k1_1: uint64x2_t = vandq_u64(s0, w2);
                    acc[0] = veorq_u64(s0, w2);
                    let (a1, k2): (uint64x2_t, uint64x2_t) =
                        Self::neon_csa3_sat4(acc[1], k1_0, k1_1);
                    acc[1] = a1;
                    acc[3] = vorrq_u64(acc[3], vandq_u64(acc[2], k2));
                    acc[2] = veorq_u64(acc[2], k2);
                }
                2 => {
                    let w0: uint64x2_t =
                        Self::neon_load_packed32_half(base, usize::from(*rest.get_unchecked(0)));
                    let w1: uint64x2_t =
                        Self::neon_load_packed32_half(base, usize::from(*rest.get_unchecked(1)));
                    let (a0, k1): (uint64x2_t, uint64x2_t) = Self::neon_csa3_sat4(acc[0], w0, w1);
                    acc[0] = a0;
                    let k2: uint64x2_t = vandq_u64(acc[1], k1);
                    acc[1] = veorq_u64(acc[1], k1);
                    acc[3] = vorrq_u64(acc[3], vandq_u64(acc[2], k2));
                    acc[2] = veorq_u64(acc[2], k2);
                }
                1 => {
                    let w: uint64x2_t =
                        Self::neon_load_packed32_half(base, usize::from(*rest.get_unchecked(0)));
                    let k1: uint64x2_t = vandq_u64(acc[0], w);
                    acc[0] = veorq_u64(acc[0], w);
                    let k2: uint64x2_t = vandq_u64(acc[1], k1);
                    acc[1] = veorq_u64(acc[1], k1);
                    acc[3] = vorrq_u64(acc[3], vandq_u64(acc[2], k2));
                    acc[2] = veorq_u64(acc[2], k2);
                }
                _ => {}
            }
        }
    }

    /// Accumulates two sibling queries `(ua, ub)` from a shared 128-doc prefix `base_acc` using lockstep 2-way interleaved 8-input CSA trees.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Half-block base pointer inside a `32B`-per-plane L1D sub-tile.
    /// - `[uint64x2_t; 4]` - Shared 128-doc prefix accumulator.
    /// - `&[u16]` - Pre-scaled `u16` byte offsets for query A.
    /// - `&[u16]` - Pre-scaled `u16` byte offsets for query B.
    ///
    /// # Returns
    ///
    /// - `([uint64x2_t; 4], [uint64x2_t; 4])` - Completed saturating 4-plane accumulators `(acc_a, acc_b)`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(target_os = "macos", target_feature(enable = "sha3"))]
    #[inline]
    unsafe fn neon_accum_sat4_2q_128(
        base: *const u8,
        base_acc: [uint64x2_t; 4],
        ua: &[u16],
        ub: &[u16],
    ) -> ([uint64x2_t; 4], [uint64x2_t; 4]) {
        let mut acc_a: [uint64x2_t; 4] = base_acc;
        let mut acc_b: [uint64x2_t; 4] = base_acc;
        let mut ra: &[u16] = ua;
        let mut rb: &[u16] = ub;
        // SAFETY: Caller guarantees every pre-scaled byte offset stays in bounds of `base`.
        unsafe {
            while ra.len() >= 8 && rb.len() >= 8 {
                let oa: &[u16; 8] = &*(ra.as_ptr().cast::<[u16; 8]>());
                let ob: &[u16; 8] = &*(rb.as_ptr().cast::<[u16; 8]>());
                Self::neon_sat4_2q_add8_128(base, oa, ob, &mut acc_a, &mut acc_b);
                ra = ra.get_unchecked(8..);
                rb = rb.get_unchecked(8..);
            }
            if ra.len() >= 4 && rb.len() >= 4 {
                let qa4: &[u16; 4] = &*(ra.as_ptr().cast::<[u16; 4]>());
                let qb4: &[u16; 4] = &*(rb.as_ptr().cast::<[u16; 4]>());
                Self::neon_sat4_2q_add4_128(base, qa4, qb4, &mut acc_a, &mut acc_b);
                ra = ra.get_unchecked(4..);
                rb = rb.get_unchecked(4..);
            }
            if !ra.is_empty() {
                Self::neon_accum_sat4_128(base, ra, &mut acc_a);
            }
            if !rb.is_empty() {
                Self::neon_accum_sat4_128(base, rb, &mut acc_b);
            }
        }
        (acc_a, acc_b)
    }

    /// Computes a compile-time specialized branchless NEON `>= THR` bitmask for a saturating 4-plane accumulator `[a0, a1, a2, ge8]` (`1 <= THR <= 8`).
    ///
    /// # Arguments
    ///
    /// - `&[uint64x2_t; 4]` - Saturating 4-plane vertical accumulator `[a0, a1, a2, ge8]`.
    ///
    /// # Returns
    ///
    /// - `uint64x2_t` - 128-lane bitmask of lanes meeting or exceeding `THR`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn neon_threshold_ge_sat4<const THR: u32>(acc: &[uint64x2_t; 4]) -> uint64x2_t {
        // SAFETY: Pure NEON register arithmetic on little-endian aarch64.
        unsafe {
            match THR {
                1 => vorrq_u64(vorrq_u64(vorrq_u64(acc[0], acc[1]), acc[2]), acc[3]),
                2 => vorrq_u64(vorrq_u64(acc[1], acc[2]), acc[3]),
                3 => vorrq_u64(vorrq_u64(vandq_u64(acc[0], acc[1]), acc[2]), acc[3]),
                4 => vorrq_u64(acc[2], acc[3]),
                5 => vorrq_u64(vandq_u64(vorrq_u64(acc[0], acc[1]), acc[2]), acc[3]),
                6 => vorrq_u64(vandq_u64(acc[1], acc[2]), acc[3]),
                7 => vorrq_u64(vandq_u64(vandq_u64(acc[0], acc[1]), acc[2]), acc[3]),
                _ => acc[3],
            }
        }
    }

    /// Evaluates the exact `count(acc) + extra >= THR` bitmask for a saturating 4-plane accumulator `[a0, a1, a2, ge8]` and one final bit-plane `extra`, avoiding a 7-op ripple-carry increment.
    ///
    /// # Arguments
    ///
    /// - `&[uint64x2_t; 4]` - Saturating 4-plane accumulator `[a0, a1, a2, ge8]`.
    /// - `uint64x2_t` - Final 128-lane bit-plane to fuse into the threshold check.
    ///
    /// # Returns
    ///
    /// - `uint64x2_t` - 128-lane bitmask of lanes where `count(acc) + extra >= THR`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn neon_threshold_ge_sat4_plus1<const THR: u32>(
        acc: &[uint64x2_t; 4],
        extra: uint64x2_t,
    ) -> uint64x2_t {
        // SAFETY: Pure NEON register arithmetic on little-endian aarch64.
        unsafe {
            match THR {
                1 => vorrq_u64(
                    vorrq_u64(vorrq_u64(acc[0], acc[1]), vorrq_u64(acc[2], acc[3])),
                    extra,
                ),
                2 => vorrq_u64(
                    vorrq_u64(vorrq_u64(acc[1], acc[2]), acc[3]),
                    vandq_u64(acc[0], extra),
                ),
                3 => vorrq_u64(
                    vorrq_u64(acc[2], acc[3]),
                    vandq_u64(acc[1], vorrq_u64(acc[0], extra)),
                ),
                4 => vorrq_u64(
                    vorrq_u64(acc[2], acc[3]),
                    vandq_u64(vandq_u64(acc[0], acc[1]), extra),
                ),
                5 => vorrq_u64(
                    acc[3],
                    vandq_u64(acc[2], vorrq_u64(vorrq_u64(acc[0], acc[1]), extra)),
                ),
                6 => vorrq_u64(
                    acc[3],
                    vandq_u64(acc[2], vorrq_u64(acc[1], vandq_u64(acc[0], extra))),
                ),
                7 => vorrq_u64(
                    acc[3],
                    vandq_u64(vandq_u64(acc[1], acc[2]), vorrq_u64(acc[0], extra)),
                ),
                _ => vorrq_u64(
                    acc[3],
                    vandq_u64(vandq_u64(acc[0], acc[1]), vandq_u64(acc[2], extra)),
                ),
            }
        }
    }

    /// Cold exact-count recomputation and hit emission for a single 128-doc half-block triggered only when the saturating 4-plane filter detects a hit.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Half-block base pointer inside a `16B`-striped L1D sub-tile.
    /// - `(usize, usize)` - `(base_doc, item_capacity)` for this 128-doc half-block.
    /// - `&[u16]` - Complete query bit-plane slice.
    /// - `uint64x2_t` - Exact threshold hit mask `ge` from the saturating 4-plane pass.
    /// - `&mut Vec<BitOverlap>` - Output hit collector.
    /// - `&mut u32` - Running maximum observed overlap.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cold]
    #[inline(never)]
    unsafe fn neon_recompute_emit_half_hits_cold(
        blk_base: *const u8,
        doc_cap: (usize, usize),
        q_bits: &[u16],
        ge: uint64x2_t,
        hits: &mut Vec<BitOverlap>,
        max_ov: &mut u32,
    ) {
        let (base_doc, cap): (usize, usize) = doc_cap;
        // SAFETY: NEON is baseline on little-endian aarch64 and every plane index stays within `blk_base`.
        unsafe {
            let zero: uint64x2_t = vdupq_n_u64(0);
            let mut acc: [uint64x2_t; 6] = [zero; 6];
            let (quads, rem): (&[[u16; 4]], &[u16]) = q_bits.as_chunks::<4>();
            for quad in quads {
                Self::neon_csa_add_4(
                    &mut acc,
                    Self::neon_load_packed32_half(blk_base, usize::from(quad[0])),
                    Self::neon_load_packed32_half(blk_base, usize::from(quad[1])),
                    Self::neon_load_packed32_half(blk_base, usize::from(quad[2])),
                    Self::neon_load_packed32_half(blk_base, usize::from(quad[3])),
                );
            }
            for &bit in rem {
                Self::neon_csa_add_1(
                    &mut acc,
                    Self::neon_load_packed32_half(blk_base, usize::from(bit)),
                );
            }
            Self::neon_emit_block_hits(base_doc, cap, ge, &acc, hits, max_ov);
        }
    }

    /// Initializes two 3-plane NEON vertical accumulators (`sums <= 7`) from `2..=7` shared planes in a 16B-striped sub-tile.
    ///
    /// Keeps the shared prefix in just 6 NEON registers (`base0[3], base1[3]`), leaving 26 NEON registers free for zero-spill 2-block evaluation.
    ///
    /// # Arguments
    ///
    /// - `(*const u8, usize)` - `(base_ptr, half_bytes)` descriptor for the 16B-striped sub-tile.
    /// - `&[u16]` - Pre-scaled `u16` byte offsets (`2 <= len <= 7`, `<< 4`).
    /// - `uint64x2_t` - Zero vector.
    ///
    /// # Returns
    ///
    /// - `([uint64x2_t; 3], [uint64x2_t; 3])` - Populated 3-plane vertical accumulators for blocks `(b0, b1)`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_init_pair3_packed32_u16(
        tile: (*const u8, usize),
        offs: &[u16],
        zero: uint64x2_t,
    ) -> ([uint64x2_t; 3], [uint64x2_t; 3]) {
        let len: usize = offs.len();
        // SAFETY: Caller guarantees `2 <= len <= 7` and every offset stays in bounds of `tile`.
        unsafe {
            let (w0a, w0b): (uint64x2_t, uint64x2_t) =
                Self::neon_load_packed32(tile, usize::from(offs[0]));
            let (w1a, w1b): (uint64x2_t, uint64x2_t) =
                Self::neon_load_packed32(tile, usize::from(offs[1]));
            if len == 2 {
                return (
                    [veorq_u64(w0a, w1a), vandq_u64(w0a, w1a), zero],
                    [veorq_u64(w0b, w1b), vandq_u64(w0b, w1b), zero],
                );
            }
            let (w2a, w2b): (uint64x2_t, uint64x2_t) =
                Self::neon_load_packed32(tile, usize::from(offs[2]));
            let (mut a0, mut a1): (uint64x2_t, uint64x2_t) = Self::neon_csa3(w0a, w1a, w2a);
            let mut a2: uint64x2_t = zero;
            let (mut b0, mut b1): (uint64x2_t, uint64x2_t) = Self::neon_csa3(w0b, w1b, w2b);
            let mut b2: uint64x2_t = zero;
            if len == 3 {
                return ([a0, a1, zero], [b0, b1, zero]);
            }
            let mut idx: usize = 3;
            while idx + 2 <= len {
                let (xa, xb): (uint64x2_t, uint64x2_t) =
                    Self::neon_load_packed32(tile, usize::from(offs[idx]));
                let (ya, yb): (uint64x2_t, uint64x2_t) =
                    Self::neon_load_packed32(tile, usize::from(offs[idx + 1]));
                let (na0, ca): (uint64x2_t, uint64x2_t) = Self::neon_csa3(a0, xa, ya);
                a0 = na0;
                let ka: uint64x2_t = vandq_u64(a1, ca);
                a1 = veorq_u64(a1, ca);
                a2 = veorq_u64(a2, ka);
                let (nb0, cb): (uint64x2_t, uint64x2_t) = Self::neon_csa3(b0, xb, yb);
                b0 = nb0;
                let kb: uint64x2_t = vandq_u64(b1, cb);
                b1 = veorq_u64(b1, cb);
                b2 = veorq_u64(b2, kb);
                idx += 2;
            }
            if idx < len {
                let (xa, xb): (uint64x2_t, uint64x2_t) =
                    Self::neon_load_packed32(tile, usize::from(offs[idx]));
                let ca: uint64x2_t = vandq_u64(a0, xa);
                a0 = veorq_u64(a0, xa);
                let ka: uint64x2_t = vandq_u64(a1, ca);
                a1 = veorq_u64(a1, ca);
                a2 = veorq_u64(a2, ka);
                let cb: uint64x2_t = vandq_u64(b0, xb);
                b0 = veorq_u64(b0, xb);
                let kb: uint64x2_t = vandq_u64(b1, cb);
                b1 = veorq_u64(b1, cb);
                b2 = veorq_u64(b2, kb);
            }
            ([a0, a1, a2], [b0, b1, b2])
        }
    }

    /// Accumulates eight compact plane indices into a pair of 5-plane NEON accumulators using 4-at-a-time `u64` index loads and Harley-Seal 8-input CSA.
    ///
    /// # Arguments
    ///
    /// - `(*const u8, usize)` - `(base_ptr, half_bytes)` descriptor for the 16B-striped sub-tile.
    /// - `&[u16; 8]` - Eight pre-scaled `u16` byte offsets (`<< 4`).
    /// - `&mut [uint64x2_t; 5]` - First 128-doc 5-plane accumulator.
    /// - `&mut [uint64x2_t; 5]` - Second 128-doc 5-plane accumulator.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_csa5_pair_add_8_packed32_u16(
        tile: (*const u8, usize),
        oct: &[u16; 8],
        acc0: &mut [uint64x2_t; 5],
        acc1: &mut [uint64x2_t; 5],
    ) {
        // SAFETY: Caller guarantees every plane offset stays in bounds of `tile`.
        unsafe {
            let ((d0a, d1a), (d0b, d1b)): ((uint64x2_t, uint64x2_t), (uint64x2_t, uint64x2_t)) =
                Self::neon_csa5_pair_stage8_packed32_u16(tile, oct, acc0, acc1);
            let (a2, e0a): (uint64x2_t, uint64x2_t) = Self::neon_csa3(acc0[2], d0a, d1a);
            acc0[2] = a2;
            let k4a: uint64x2_t = vandq_u64(acc0[3], e0a);
            acc0[3] = veorq_u64(acc0[3], e0a);
            acc0[4] = veorq_u64(acc0[4], k4a);
            let (b2, e0b): (uint64x2_t, uint64x2_t) = Self::neon_csa3(acc1[2], d0b, d1b);
            acc1[2] = b2;
            let k4b: uint64x2_t = vandq_u64(acc1[3], e0b);
            acc1[3] = veorq_u64(acc1[3], e0b);
            acc1[4] = veorq_u64(acc1[4], k4b);
        }
    }

    /// Reduces eight compact plane indices into lanes `acc[0..2]` of two 5-plane NEON accumulators using two 64-bit packed index loads and returns the two bit-2 carries per block.
    ///
    /// # Arguments
    ///
    /// - `(*const u8, usize)` - `(base_ptr, half_bytes)` descriptor for the 16B-striped sub-tile.
    /// - `&[u16; 8]` - Eight pre-scaled `u16` byte offsets (`<< 4`).
    /// - `&mut [uint64x2_t; 5]` - First 128-doc 5-plane accumulator.
    /// - `&mut [uint64x2_t; 5]` - Second 128-doc 5-plane accumulator.
    ///
    /// # Returns
    ///
    /// - `((uint64x2_t, uint64x2_t), (uint64x2_t, uint64x2_t))` - Bit-2 carry pairs `((d0a, d1a), (d0b, d1b))`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_csa5_pair_stage8_packed32_u16(
        tile: (*const u8, usize),
        oct: &[u16; 8],
        acc0: &mut [uint64x2_t; 5],
        acc1: &mut [uint64x2_t; 5],
    ) -> ((uint64x2_t, uint64x2_t), (uint64x2_t, uint64x2_t)) {
        // SAFETY: Caller guarantees every plane offset stays in bounds of `tile`; `oct` holds 16 contiguous bytes.
        unsafe {
            let p_idx: *const u64 = oct.as_ptr().cast::<u64>();
            let lo4: u64 = p_idx.read_unaligned();
            let hi4: u64 = p_idx.add(1).read_unaligned();
            let (w0a, w0b): (uint64x2_t, uint64x2_t) =
                Self::neon_load_packed32(tile, (lo4 & 0xFFFF) as usize);
            let (w1a, w1b): (uint64x2_t, uint64x2_t) =
                Self::neon_load_packed32(tile, ((lo4 >> 16) & 0xFFFF) as usize);
            let (s0a, c0a): (uint64x2_t, uint64x2_t) = Self::neon_csa3(acc0[0], w0a, w1a);
            let (s0b, c0b): (uint64x2_t, uint64x2_t) = Self::neon_csa3(acc1[0], w0b, w1b);
            let (w2a, w2b): (uint64x2_t, uint64x2_t) =
                Self::neon_load_packed32(tile, ((lo4 >> 32) & 0xFFFF) as usize);
            let (w3a, w3b): (uint64x2_t, uint64x2_t) =
                Self::neon_load_packed32(tile, (lo4 >> 48) as usize);
            let (w4a, w4b): (uint64x2_t, uint64x2_t) =
                Self::neon_load_packed32(tile, (hi4 & 0xFFFF) as usize);
            let (s1a, c1a): (uint64x2_t, uint64x2_t) = Self::neon_csa3(w2a, w3a, w4a);
            let (t0a, d0a): (uint64x2_t, uint64x2_t) = Self::neon_csa3(acc0[1], c0a, c1a);
            let (s1b, c1b): (uint64x2_t, uint64x2_t) = Self::neon_csa3(w2b, w3b, w4b);
            let (t0b, d0b): (uint64x2_t, uint64x2_t) = Self::neon_csa3(acc1[1], c0b, c1b);
            let (w5a, w5b): (uint64x2_t, uint64x2_t) =
                Self::neon_load_packed32(tile, ((hi4 >> 16) & 0xFFFF) as usize);
            let (w6a, w6b): (uint64x2_t, uint64x2_t) =
                Self::neon_load_packed32(tile, ((hi4 >> 32) & 0xFFFF) as usize);
            let (w7a, w7b): (uint64x2_t, uint64x2_t) =
                Self::neon_load_packed32(tile, (hi4 >> 48) as usize);
            let (s2a, c2a): (uint64x2_t, uint64x2_t) = Self::neon_csa3(w5a, w6a, w7a);
            let (a0, c3a): (uint64x2_t, uint64x2_t) = Self::neon_csa3(s0a, s1a, s2a);
            acc0[0] = a0;
            let (a1, d1a): (uint64x2_t, uint64x2_t) = Self::neon_csa3(t0a, c2a, c3a);
            acc0[1] = a1;
            let (s2b, c2b): (uint64x2_t, uint64x2_t) = Self::neon_csa3(w5b, w6b, w7b);
            let (b0, c3b): (uint64x2_t, uint64x2_t) = Self::neon_csa3(s0b, s1b, s2b);
            acc1[0] = b0;
            let (b1, d1b): (uint64x2_t, uint64x2_t) = Self::neon_csa3(t0b, c2b, c3b);
            acc1[1] = b1;
            ((d0a, d1a), (d0b, d1b))
        }
    }

    /// Advances a 5-plane NEON vertical accumulator by one final bit-plane (up to 32 total planes) and returns the bit-5 overflow plane.
    ///
    /// # Arguments
    ///
    /// - `&mut [uint64x2_t; 5]` - 5-plane NEON vertical accumulator (sums `<= 31`).
    /// - `uint64x2_t` - Final 32nd bit-plane vector.
    ///
    /// # Returns
    ///
    /// - `uint64x2_t` - Bit-5 carry plane (set iff a lane reaches exact overlap `32`).
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_csa5_to_6_add_1(acc: &mut [uint64x2_t; 5], w: uint64x2_t) -> uint64x2_t {
        // SAFETY: Pure NEON register arithmetic on little-endian aarch64.
        unsafe {
            let k0: uint64x2_t = vandq_u64(acc[0], w);
            acc[0] = veorq_u64(acc[0], w);
            let k1: uint64x2_t = vandq_u64(acc[1], k0);
            acc[1] = veorq_u64(acc[1], k0);
            let k2: uint64x2_t = vandq_u64(acc[2], k1);
            acc[2] = veorq_u64(acc[2], k1);
            let k3: uint64x2_t = vandq_u64(acc[3], k2);
            acc[3] = veorq_u64(acc[3], k2);
            let k4: uint64x2_t = vandq_u64(acc[4], k3);
            acc[4] = veorq_u64(acc[4], k3);
            k4
        }
    }

    /// Computes a specialized branchless NEON `>= thr` mask in 2-5 ops for common small thresholds `1..=8`.
    ///
    /// # Arguments
    ///
    /// - `&[uint64x2_t; 6]` - 6-plane vertical accumulator.
    /// - `u32` - Effective inclusive overlap threshold (`1..=63`).
    /// - `&[u64; 6]` - Precomputed bit-replicated threshold masks used when `thr > 8`.
    ///
    /// # Returns
    ///
    /// - `uint64x2_t` - 128-lane bitmask of lanes meeting or exceeding `thr`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_threshold_ge_fast(
        acc: &[uint64x2_t; 6],
        thr: u32,
        masks: &[u64; 6],
    ) -> uint64x2_t {
        // SAFETY: Pure NEON register arithmetic on little-endian aarch64.
        unsafe {
            let hi3: uint64x2_t = vorrq_u64(vorrq_u64(acc[3], acc[4]), acc[5]);
            match thr {
                1 => vorrq_u64(vorrq_u64(vorrq_u64(acc[0], acc[1]), acc[2]), hi3),
                2 => vorrq_u64(vorrq_u64(acc[1], acc[2]), hi3),
                3 => vorrq_u64(vorrq_u64(vandq_u64(acc[0], acc[1]), acc[2]), hi3),
                4 => vorrq_u64(acc[2], hi3),
                5 => vorrq_u64(vandq_u64(vorrq_u64(acc[0], acc[1]), acc[2]), hi3),
                6 => vorrq_u64(vandq_u64(acc[1], acc[2]), hi3),
                7 => vorrq_u64(vandq_u64(vandq_u64(acc[0], acc[1]), acc[2]), hi3),
                8 => hi3,
                _ => {
                    let ones: uint64x2_t = vdupq_n_u64(u64::MAX);
                    let vmasks: [uint64x2_t; 6] = [
                        vdupq_n_u64(masks[0]),
                        vdupq_n_u64(masks[1]),
                        vdupq_n_u64(masks[2]),
                        vdupq_n_u64(masks[3]),
                        vdupq_n_u64(masks[4]),
                        vdupq_n_u64(masks[5]),
                    ];
                    Self::neon_threshold_ge(acc, &vmasks, ones)
                }
            }
        }
    }

    /// Accumulates pre-scaled `u16` byte offsets (`<< 4`) into a pair of 5-plane NEON accumulators (`sums <= 31`) from a 16B-striped sub-tile.
    ///
    /// # Arguments
    ///
    /// - `(*const u8, usize)` - `(base_ptr, half_bytes)` descriptor for the 16B-striped sub-tile.
    /// - `&[u16]` - Pre-scaled `u16` byte offsets (`<< 4`).
    /// - `&mut [uint64x2_t; 5]` - First 128-doc 5-plane accumulator.
    /// - `&mut [uint64x2_t; 5]` - Second 128-doc 5-plane accumulator.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_accum_pair5_packed32_u16(
        tile: (*const u8, usize),
        offs: &[u16],
        acc0: &mut [uint64x2_t; 5],
        acc1: &mut [uint64x2_t; 5],
    ) {
        let (octets, after_oct): (&[[u16; 8]], &[u16]) = offs.as_chunks::<8>();
        let (quads, rem): (&[[u16; 4]], &[u16]) = after_oct.as_chunks::<4>();
        // SAFETY: Caller guarantees every offset stays in bounds of `tile`.
        unsafe {
            for oct in octets {
                Self::neon_csa5_pair_add_8_packed32_u16(tile, oct, acc0, acc1);
            }
            for quad in quads {
                let (w0a, w0b): (uint64x2_t, uint64x2_t) =
                    Self::neon_load_packed32(tile, usize::from(quad[0]));
                let (w1a, w1b): (uint64x2_t, uint64x2_t) =
                    Self::neon_load_packed32(tile, usize::from(quad[1]));
                let (w2a, w2b): (uint64x2_t, uint64x2_t) =
                    Self::neon_load_packed32(tile, usize::from(quad[2]));
                let (w3a, w3b): (uint64x2_t, uint64x2_t) =
                    Self::neon_load_packed32(tile, usize::from(quad[3]));
                Self::neon_csa5_add_4(acc0, w0a, w1a, w2a, w3a);
                Self::neon_csa5_add_4(acc1, w0b, w1b, w2b, w3b);
            }
            match rem.len() {
                3 => {
                    let (w0a, w0b): (uint64x2_t, uint64x2_t) =
                        Self::neon_load_packed32(tile, usize::from(rem[0]));
                    let (w1a, w1b): (uint64x2_t, uint64x2_t) =
                        Self::neon_load_packed32(tile, usize::from(rem[1]));
                    let (w2a, w2b): (uint64x2_t, uint64x2_t) =
                        Self::neon_load_packed32(tile, usize::from(rem[2]));
                    Self::neon_csa5_add_3(acc0, w0a, w1a, w2a);
                    Self::neon_csa5_add_3(acc1, w0b, w1b, w2b);
                }
                2 => {
                    let (w0a, w0b): (uint64x2_t, uint64x2_t) =
                        Self::neon_load_packed32(tile, usize::from(rem[0]));
                    let (w1a, w1b): (uint64x2_t, uint64x2_t) =
                        Self::neon_load_packed32(tile, usize::from(rem[1]));
                    Self::neon_csa5_add_2(acc0, w0a, w1a);
                    Self::neon_csa5_add_2(acc1, w0b, w1b);
                }
                1 => {
                    let (wa, wb): (uint64x2_t, uint64x2_t) =
                        Self::neon_load_packed32(tile, usize::from(rem[0]));
                    Self::neon_csa5_add_1(acc0, wa);
                    Self::neon_csa5_add_1(acc1, wb);
                }
                _ => {}
            }
        }
    }

    /// Accumulates pre-scaled `u16` byte offsets (`<< 4`) into a pair of 6-plane NEON accumulators from a 16B-striped sub-tile.
    ///
    /// # Arguments
    ///
    /// - `(*const u8, usize)` - `(base_ptr, half_bytes)` descriptor for the 16B-striped sub-tile.
    /// - `&[u16]` - Pre-scaled `u16` byte offsets (`<< 4`).
    /// - `&mut [uint64x2_t; 6]` - First 128-doc 6-plane accumulator.
    /// - `&mut [uint64x2_t; 6]` - Second 128-doc 6-plane accumulator.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_accum_pair6_packed32_u16(
        tile: (*const u8, usize),
        offs: &[u16],
        acc0: &mut [uint64x2_t; 6],
        acc1: &mut [uint64x2_t; 6],
    ) {
        let (quads, rem): (&[[u16; 4]], &[u16]) = offs.as_chunks::<4>();
        // SAFETY: Caller guarantees every offset stays in bounds of `tile`.
        unsafe {
            for quad in quads {
                let (w0a, w0b): (uint64x2_t, uint64x2_t) =
                    Self::neon_load_packed32(tile, usize::from(quad[0]));
                let (w1a, w1b): (uint64x2_t, uint64x2_t) =
                    Self::neon_load_packed32(tile, usize::from(quad[1]));
                let (w2a, w2b): (uint64x2_t, uint64x2_t) =
                    Self::neon_load_packed32(tile, usize::from(quad[2]));
                let (w3a, w3b): (uint64x2_t, uint64x2_t) =
                    Self::neon_load_packed32(tile, usize::from(quad[3]));
                Self::neon_csa_add_4(acc0, w0a, w1a, w2a, w3a);
                Self::neon_csa_add_4(acc1, w0b, w1b, w2b, w3b);
            }
            for &off in rem {
                let (wa, wb): (uint64x2_t, uint64x2_t) =
                    Self::neon_load_packed32(tile, usize::from(off));
                Self::neon_csa_add_1(acc0, wa);
                Self::neon_csa_add_1(acc1, wb);
            }
        }
    }

    /// Cold hit-emission wrapper for a pair of consecutive 128-doc NEON blocks keeping hit extraction out of hot loop register allocation.
    ///
    /// # Arguments
    ///
    /// - `usize` - Base document identifier for block 0.
    /// - `usize` - Total matrix item capacity for masking trailing lanes.
    /// - `(uint64x2_t, uint64x2_t)` - Threshold hit bitmasks `(ge0, ge1)` for both 128-doc blocks.
    /// - `(&[uint64x2_t; 6], &[uint64x2_t; 6])` - 6-plane vertical accumulators `(acc0, acc1)`.
    /// - `&mut Vec<BitOverlap>` - Output hit collector.
    /// - `&mut u32` - Running maximum observed overlap.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cold]
    #[inline(never)]
    unsafe fn neon_emit_pair_hits_cold(
        base_doc: usize,
        cap: usize,
        ge: (uint64x2_t, uint64x2_t),
        accs: (&[uint64x2_t; 6], &[uint64x2_t; 6]),
        hits: &mut Vec<BitOverlap>,
        max_ov: &mut u32,
    ) {
        // SAFETY: Pure NEON lane extractions on little-endian aarch64.
        unsafe {
            Self::neon_emit_block_hits(base_doc, cap, ge.0, accs.0, hits, max_ov);
            Self::neon_emit_block_hits(base_doc + 128, cap, ge.1, accs.1, hits, max_ov);
        }
    }

    /// Evaluates one Jaccard-paired query `(q_a, q_b)` over TWO consecutive 128-doc blocks (`256` docs) using pre-scaled `u16` byte offsets (`<< 4`) on a 16B-striped sub-tile and a 6-register 3-plane shared prefix.
    ///
    /// # Arguments
    ///
    /// - `(*const u8, usize)` - `(base_ptr, half_bytes)` descriptor for the 16B-striped sub-tile.
    /// - `(usize, usize)` - `(base_doc, item_capacity)` for the 256-doc pair.
    /// - `(&[u16], &[u16], &[u16])` - Pre-scaled `u16` byte offsets `(shared, unique_a, unique_b)` with `shared.len() <= 31`.
    /// - `(QueryThrMask<'_>, QueryThrMask<'_>)` - Threshold and mask pairs for `(q_a, q_b)`.
    /// - `(&mut Vec<BitOverlap>, &mut u32)` - Hit collector and running max overlap for `q_a`.
    /// - `(&mut Vec<BitOverlap>, &mut u32)` - Hit collector and running max overlap for `q_b`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(never)]
    unsafe fn eval_swar_2q_pair5_packed32_u16_neon(
        tile: (*const u8, usize),
        doc_cap: (usize, usize),
        bit_offs: (&[u16], &[u16], &[u16]),
        thrs: (QueryThrMask<'_>, QueryThrMask<'_>),
        out_a: (&mut Vec<BitOverlap>, &mut u32),
        out_b: (&mut Vec<BitOverlap>, &mut u32),
    ) {
        let (base_doc, cap): (usize, usize) = doc_cap;
        let (shared, ua, ub): (&[u16], &[u16], &[u16]) = bit_offs;
        let ((thr_a, masks_a), (thr_b, masks_b)): (QueryThrMask<'_>, QueryThrMask<'_>) = thrs;
        let (hits_a, max_a): (&mut Vec<BitOverlap>, &mut u32) = out_a;
        let (hits_b, max_b): (&mut Vec<BitOverlap>, &mut u32) = out_b;
        let s_len: usize = shared.len();
        let safe_a: usize = (31usize - s_len).min(ua.len());
        let safe_b: usize = (31usize - s_len).min(ub.len());
        let oct_a: usize = (safe_a / 8) * 8;
        let oct_b: usize = (safe_b / 8) * 8;
        // SAFETY: NEON is baseline on little-endian aarch64 and every pre-scaled `u16` offset stays within `tile`.
        unsafe {
            let zero: uint64x2_t = vdupq_n_u64(0);
            let (mut a0, mut a1, b0_init, b1_init): (
                [uint64x2_t; 5],
                [uint64x2_t; 5],
                [uint64x2_t; 5],
                [uint64x2_t; 5],
            ) = if s_len <= 7 {
                let (s0, s1): ([uint64x2_t; 3], [uint64x2_t; 3]) =
                    Self::neon_init_pair3_packed32_u16(tile, shared, zero);
                let init0: [uint64x2_t; 5] = [s0[0], s0[1], s0[2], zero, zero];
                let init1: [uint64x2_t; 5] = [s1[0], s1[1], s1[2], zero, zero];
                (init0, init1, init0, init1)
            } else {
                let mut s0: [uint64x2_t; 5] = [zero; 5];
                let mut s1: [uint64x2_t; 5] = [zero; 5];
                Self::neon_accum_pair5_packed32_u16(tile, shared, &mut s0, &mut s1);
                (s0, s1, s0, s1)
            };
            let (acc_a0, acc_a1): ([uint64x2_t; 6], [uint64x2_t; 6]) = if s_len + ua.len() <= 31 {
                Self::neon_accum_pair5_packed32_u16(tile, ua, &mut a0, &mut a1);
                (
                    [a0[0], a0[1], a0[2], a0[3], a0[4], zero],
                    [a1[0], a1[1], a1[2], a1[3], a1[4], zero],
                )
            } else if s_len + ua.len() == 32 {
                let last_idx: usize = ua.len() - 1;
                Self::neon_accum_pair5_packed32_u16(tile, &ua[..last_idx], &mut a0, &mut a1);
                let (wa, wb): (uint64x2_t, uint64x2_t) =
                    Self::neon_load_packed32(tile, usize::from(ua[last_idx]));
                let a5_0: uint64x2_t = Self::neon_csa5_to_6_add_1(&mut a0, wa);
                let a5_1: uint64x2_t = Self::neon_csa5_to_6_add_1(&mut a1, wb);
                (
                    [a0[0], a0[1], a0[2], a0[3], a0[4], a5_0],
                    [a1[0], a1[1], a1[2], a1[3], a1[4], a5_1],
                )
            } else {
                Self::neon_accum_pair5_packed32_u16(tile, &ua[..oct_a], &mut a0, &mut a1);
                let mut f0: [uint64x2_t; 6] = [a0[0], a0[1], a0[2], a0[3], a0[4], zero];
                let mut f1: [uint64x2_t; 6] = [a1[0], a1[1], a1[2], a1[3], a1[4], zero];
                Self::neon_accum_pair6_packed32_u16(tile, &ua[oct_a..], &mut f0, &mut f1);
                (f0, f1)
            };
            let ge_a0: uint64x2_t = Self::neon_threshold_ge_fast(&acc_a0, thr_a, masks_a);
            let ge_a1: uint64x2_t = Self::neon_threshold_ge_fast(&acc_a1, thr_a, masks_a);
            let any_a: uint64x2_t = vorrq_u64(ge_a0, ge_a1);
            if (vgetq_lane_u64(any_a, 0) | vgetq_lane_u64(any_a, 1)) != 0 {
                Self::neon_emit_pair_hits_cold(
                    base_doc,
                    cap,
                    (ge_a0, ge_a1),
                    (&acc_a0, &acc_a1),
                    hits_a,
                    max_a,
                );
            }
            let mut b0: [uint64x2_t; 5] = b0_init;
            let mut b1: [uint64x2_t; 5] = b1_init;
            let (acc_b0, acc_b1): ([uint64x2_t; 6], [uint64x2_t; 6]) = if s_len + ub.len() <= 31 {
                Self::neon_accum_pair5_packed32_u16(tile, ub, &mut b0, &mut b1);
                (
                    [b0[0], b0[1], b0[2], b0[3], b0[4], zero],
                    [b1[0], b1[1], b1[2], b1[3], b1[4], zero],
                )
            } else if s_len + ub.len() == 32 {
                let last_idx: usize = ub.len() - 1;
                Self::neon_accum_pair5_packed32_u16(tile, &ub[..last_idx], &mut b0, &mut b1);
                let (wa, wb): (uint64x2_t, uint64x2_t) =
                    Self::neon_load_packed32(tile, usize::from(ub[last_idx]));
                let b5_0: uint64x2_t = Self::neon_csa5_to_6_add_1(&mut b0, wa);
                let b5_1: uint64x2_t = Self::neon_csa5_to_6_add_1(&mut b1, wb);
                (
                    [b0[0], b0[1], b0[2], b0[3], b0[4], b5_0],
                    [b1[0], b1[1], b1[2], b1[3], b1[4], b5_1],
                )
            } else {
                Self::neon_accum_pair5_packed32_u16(tile, &ub[..oct_b], &mut b0, &mut b1);
                let mut f0: [uint64x2_t; 6] = [b0[0], b0[1], b0[2], b0[3], b0[4], zero];
                let mut f1: [uint64x2_t; 6] = [b1[0], b1[1], b1[2], b1[3], b1[4], zero];
                Self::neon_accum_pair6_packed32_u16(tile, &ub[oct_b..], &mut f0, &mut f1);
                (f0, f1)
            };
            let ge_b0: uint64x2_t = Self::neon_threshold_ge_fast(&acc_b0, thr_b, masks_b);
            let ge_b1: uint64x2_t = Self::neon_threshold_ge_fast(&acc_b1, thr_b, masks_b);
            let any_b: uint64x2_t = vorrq_u64(ge_b0, ge_b1);
            if (vgetq_lane_u64(any_b, 0) | vgetq_lane_u64(any_b, 1)) != 0 {
                Self::neon_emit_pair_hits_cold(
                    base_doc,
                    cap,
                    (ge_b0, ge_b1),
                    (&acc_b0, &acc_b1),
                    hits_b,
                    max_b,
                );
            }
        }
    }

    /// Issues an ARM64 L1D prefetch (`prfm pldl1keep`) for an upcoming cache line in a `16B`-striped half-tile.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Target byte pointer inside the next half-block.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn neon_prefetch_l1(ptr: *const u8) {
        // SAFETY: `prfm pldl1keep` is a non-faulting architectural prefetch hint on ARMv8.
        unsafe {
            asm!(
                "prfm pldl1keep, [{ptr}]",
                ptr = in(reg) ptr,
                options(nostack, preserves_flags, readonly),
            );
        }
    }

    /// Evaluates a specialized zero-spill, 4-query horizontal SIMD batch of `<= 63`-bit 2-level shared-prefix trees, Jaccard pairs, and unpaired singles over packed `32B`-per-plane sub-tiles at a compile-time constant threshold `THR` (`1..=8`).
    ///
    /// # Arguments
    ///
    /// - `(&[(*const u8, usize)], usize, *const u8, usize)` - Packed `32B`-per-plane sub-tile `(base_ptr, base_doc)` descriptors, total matrix item capacity `cap`, next-chunk prefetch pointer, and sub-tile byte stride `tile_bytes`.
    /// - `NeonGroupCtx<'_>` - 2-level group bit buffer, root group descriptors, sub-group descriptors, and grouped pair members.
    /// - `NeonPairCtx<'_>` - Flat pair bit-plane buffer, packed 128-byte 32-bit pair cache lines, their slot pairs, and remaining variable-length pairs.
    /// - `PackedSinglesCtx<'_>` - Unpaired single-query descriptors, backing flat query plane buffer, and per-slot query ranges.
    /// - `&[usize]` - Slot-to-query index mapping.
    /// - `&mut [Vec<BitOverlap>]` - Destination hit lists indexed by query index.
    /// - `&mut [u32]` - Running per-slot maximum overlap slice.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(target_os = "macos", target_feature(enable = "sha3"))]
    #[inline(never)]
    unsafe fn eval_swar_packed32_uniform_pairs_neon<const THR: u32>(
        tile_ctx: (&[(*const u8, usize)], usize, *const u8, usize),
        group_ctx: NeonGroupCtx<'_>,
        pair_ctx: NeonPairCtx<'_>,
        singles_ctx: PackedSinglesCtx<'_>,
        q_indices: &[usize],
        out: &mut [Vec<BitOverlap>],
        max_ovs: &mut [u32],
    ) {
        let (sub_tiles, cap, next_chunk_ptr, tile_bytes): (
            &[(*const u8, usize)],
            usize,
            *const u8,
            usize,
        ) = tile_ctx;
        let (
            group_bits,
            fast_groups,
            sub_groups,
            group_members,
            sg_fast_ranges,
            sg_quad_bits,
            sg_quad_slots,
        ): NeonGroupCtx<'_> = group_ctx;
        let (pair_offs_u16, pair32_bits, pair32_slots, fast_pairs): NeonPairCtx<'_> = pair_ctx;
        let (singles32_pairs, singles32_slots, fast_singles, q_flat, q_ranges): PackedSinglesCtx<
            '_,
        > = singles_ctx;
        let out_ptr: *mut Vec<BitOverlap> = out.as_mut_ptr();
        let max_ptr: *mut u32 = max_ovs.as_mut_ptr();
        let sub_len: usize = sub_tiles.len();
        let half_bytes: usize = tile_bytes >> 1;
        // SAFETY: NEON is baseline on little-endian aarch64; all group, sub-group, pair, and single ranges stay within their flat buffers and 16B-striped half-tiles.
        unsafe {
            let zero: uint64x2_t = vdupq_n_u64(0);
            let mut g_buf: [MaybeUninit<[uint64x2_t; 4]>; 32] =
                [const { MaybeUninit::uninit() }; 32];
            for (sub_idx, &(planes_base, base_doc)) in sub_tiles.iter().enumerate() {
                for blk in 0..2usize {
                    let blk_base: *const u8 = planes_base.add(blk * half_bytes);
                    let blk_doc: usize = base_doc + (blk << 7);
                    let pf_base: *const u8 = if blk == 0 {
                        planes_base.add(half_bytes)
                    } else if sub_idx + 1 < sub_len {
                        sub_tiles.get_unchecked(sub_idx + 1).0
                    } else {
                        next_chunk_ptr
                    };
                    let mut pf_off: usize = 0;
                    let g_cnt: usize = fast_groups.len();
                    let mut g_base: usize = 0;
                    while g_base < g_cnt {
                        let g_take: usize = (g_cnt - g_base).min(32);
                        let mut k: usize = 0;
                        while k + 2 <= g_take {
                            if pf_off + 256 <= half_bytes {
                                Self::neon_prefetch_l1(pf_base.add(pf_off));
                                Self::neon_prefetch_l1(pf_base.add(pf_off + 128));
                                pf_off += 256;
                            }
                            let (g0_off, g0_len, _, _): JaccardGroupDesc =
                                *fast_groups.get_unchecked(g_base + k);
                            let (g1_off, g1_len, _, _): JaccardGroupDesc =
                                *fast_groups.get_unchecked(g_base + k + 1);
                            let (g0, g1): ([uint64x2_t; 4], [uint64x2_t; 4]) =
                                Self::neon_init_sat4_2q_128(
                                    blk_base,
                                    group_bits.get_unchecked(g0_off..g0_off + g0_len),
                                    group_bits.get_unchecked(g1_off..g1_off + g1_len),
                                    zero,
                                );
                            g_buf.get_unchecked_mut(k).write(g0);
                            g_buf.get_unchecked_mut(k + 1).write(g1);
                            k += 2;
                        }
                        if k < g_take {
                            let (g_off, g_len, _, _): JaccardGroupDesc =
                                *fast_groups.get_unchecked(g_base + k);
                            g_buf.get_unchecked_mut(k).write(Self::neon_init_sat4_128(
                                blk_base,
                                group_bits.get_unchecked(g_off..g_off + g_len),
                                zero,
                            ));
                        }
                        let mut gk: usize = 0;
                        while gk < g_take {
                            let (_, _, sg_start, sg_cnt): JaccardGroupDesc =
                                *fast_groups.get_unchecked(g_base + gk);
                            let g: [uint64x2_t; 4] = g_buf.get_unchecked(gk).assume_init();
                            let sgs: &[JaccardSubGroupDesc] =
                                sub_groups.get_unchecked(sg_start..sg_start + sg_cnt);
                            for (sg_rel, &(sg_off, sg_len, m_start, m_len)) in
                                sgs.iter().enumerate()
                            {
                                let sg: [uint64x2_t; 4] = if sg_len == 0 {
                                    g
                                } else {
                                    let mut s: [uint64x2_t; 4] = g;
                                    let sg_bits: &[u16] =
                                        group_bits.get_unchecked(sg_off..sg_off + sg_len);
                                    Self::neon_accum_sat4_128(blk_base, sg_bits, &mut s);
                                    s
                                };
                                let (q_start, q_end): (usize, usize) =
                                    *sg_fast_ranges.get_unchecked(sg_start + sg_rel);
                                if q_start < q_end {
                                    let mut qi: usize = q_start;
                                    while qi < q_end {
                                        if pf_off + 256 <= half_bytes {
                                            Self::neon_prefetch_l1(pf_base.add(pf_off));
                                            Self::neon_prefetch_l1(pf_base.add(pf_off + 128));
                                            pf_off += 256;
                                        }
                                        let q32: &[u16; 32] = sg_quad_bits.get_unchecked(qi);
                                        let qp: *const u16 = q32.as_ptr();
                                        let mut a0: [uint64x2_t; 4] = sg;
                                        let mut b0: [uint64x2_t; 4] = sg;
                                        Self::neon_sat4_2q_add8_128(
                                            blk_base,
                                            &*(qp.cast::<[u16; 8]>()),
                                            &*(qp.add(8).cast::<[u16; 8]>()),
                                            &mut a0,
                                            &mut b0,
                                        );
                                        let ge_a0: uint64x2_t =
                                            Self::neon_threshold_ge_sat4::<THR>(&a0);
                                        let ge_b0: uint64x2_t =
                                            Self::neon_threshold_ge_sat4::<THR>(&b0);
                                        let mut a1: [uint64x2_t; 4] = sg;
                                        let mut b1: [uint64x2_t; 4] = sg;
                                        Self::neon_sat4_2q_add8_128(
                                            blk_base,
                                            &*(qp.add(16).cast::<[u16; 8]>()),
                                            &*(qp.add(24).cast::<[u16; 8]>()),
                                            &mut a1,
                                            &mut b1,
                                        );
                                        let ge_a1: uint64x2_t =
                                            Self::neon_threshold_ge_sat4::<THR>(&a1);
                                        let ge_b1: uint64x2_t =
                                            Self::neon_threshold_ge_sat4::<THR>(&b1);
                                        let any4: uint64x2_t = vorrq_u64(
                                            vorrq_u64(ge_a0, ge_b0),
                                            vorrq_u64(ge_a1, ge_b1),
                                        );
                                        if vmaxvq_u32(vreinterpretq_u32_u64(any4)) != 0 {
                                            let [sa0, sb0, sa1, sb1]: [usize; 4] =
                                                *sg_quad_slots.get_unchecked(qi);
                                            for (slot, ge) in [
                                                (sa0, ge_a0),
                                                (sb0, ge_b0),
                                                (sa1, ge_a1),
                                                (sb1, ge_b1),
                                            ] {
                                                if vmaxvq_u32(vreinterpretq_u32_u64(ge)) != 0 {
                                                    let q_idx: usize =
                                                        *q_indices.get_unchecked(slot);
                                                    let (rs, re): (usize, usize) =
                                                        *q_ranges.get_unchecked(slot);
                                                    Self::neon_recompute_emit_half_hits_cold(
                                                        blk_base,
                                                        (blk_doc, cap),
                                                        q_flat.get_unchecked(rs..re),
                                                        ge,
                                                        &mut *out_ptr.add(q_idx),
                                                        &mut *max_ptr.add(slot),
                                                    );
                                                }
                                            }
                                        }
                                        qi += 1;
                                    }
                                    continue;
                                }
                                let members: &[JaccardPairDesc] =
                                    group_members.get_unchecked(m_start..m_start + m_len);
                                let mut mi: usize = 0;
                                while mi + 2 <= m_len {
                                    if pf_off + 256 <= half_bytes {
                                        Self::neon_prefetch_l1(pf_base.add(pf_off));
                                        Self::neon_prefetch_l1(pf_base.add(pf_off + 128));
                                        pf_off += 256;
                                    }
                                    let (sa0, sb0, se0_o, se0_l, ua0_o, ua0_l, ub0_o, ub0_l):
                                        JaccardPairDesc = *members.get_unchecked(mi);
                                    let (sa1, sb1, se1_o, se1_l, ua1_o, ua1_l, ub1_o, ub1_l):
                                        JaccardPairDesc = *members.get_unchecked(mi + 1);
                                    let (p0, p1): ([uint64x2_t; 4], [uint64x2_t; 4]) =
                                        if se0_l == 0 && se1_l == 0 {
                                            (sg, sg)
                                        } else {
                                            Self::neon_accum_sat4_2q_128(
                                                blk_base,
                                                sg,
                                                group_bits.get_unchecked(se0_o..se0_o + se0_l),
                                                group_bits.get_unchecked(se1_o..se1_o + se1_l),
                                            )
                                        };
                                    let (a0, b0): ([uint64x2_t; 4], [uint64x2_t; 4]) =
                                        Self::neon_accum_sat4_2q_128(
                                            blk_base,
                                            p0,
                                            pair_offs_u16.get_unchecked(ua0_o..ua0_o + ua0_l),
                                            pair_offs_u16.get_unchecked(ub0_o..ub0_o + ub0_l),
                                        );
                                    let ge_a0: uint64x2_t =
                                        Self::neon_threshold_ge_sat4::<THR>(&a0);
                                    let ge_b0: uint64x2_t =
                                        Self::neon_threshold_ge_sat4::<THR>(&b0);
                                    let (a1, b1): ([uint64x2_t; 4], [uint64x2_t; 4]) =
                                        Self::neon_accum_sat4_2q_128(
                                            blk_base,
                                            p1,
                                            pair_offs_u16.get_unchecked(ua1_o..ua1_o + ua1_l),
                                            pair_offs_u16.get_unchecked(ub1_o..ub1_o + ub1_l),
                                        );
                                    let ge_a1: uint64x2_t =
                                        Self::neon_threshold_ge_sat4::<THR>(&a1);
                                    let ge_b1: uint64x2_t =
                                        Self::neon_threshold_ge_sat4::<THR>(&b1);
                                    let any4: uint64x2_t =
                                        vorrq_u64(vorrq_u64(ge_a0, ge_b0), vorrq_u64(ge_a1, ge_b1));
                                    if vmaxvq_u32(vreinterpretq_u32_u64(any4)) != 0 {
                                        for (slot, ge) in
                                            [(sa0, ge_a0), (sb0, ge_b0), (sa1, ge_a1), (sb1, ge_b1)]
                                        {
                                            if vmaxvq_u32(vreinterpretq_u32_u64(ge)) != 0 {
                                                let q_idx: usize = *q_indices.get_unchecked(slot);
                                                let (rs, re): (usize, usize) =
                                                    *q_ranges.get_unchecked(slot);
                                                Self::neon_recompute_emit_half_hits_cold(
                                                    blk_base,
                                                    (blk_doc, cap),
                                                    q_flat.get_unchecked(rs..re),
                                                    ge,
                                                    &mut *out_ptr.add(q_idx),
                                                    &mut *max_ptr.add(slot),
                                                );
                                            }
                                        }
                                    }
                                    mi += 2;
                                }
                                if mi < m_len {
                                    let (
                                        slot_a,
                                        slot_b,
                                        se_off,
                                        se_len,
                                        ua_off,
                                        ua_len,
                                        ub_off,
                                        ub_len,
                                    ): JaccardPairDesc = *members.get_unchecked(mi);
                                    let p: [uint64x2_t; 4] = if se_len == 0 {
                                        sg
                                    } else {
                                        let mut t: [uint64x2_t; 4] = sg;
                                        Self::neon_accum_sat4_128(
                                            blk_base,
                                            group_bits.get_unchecked(se_off..se_off + se_len),
                                            &mut t,
                                        );
                                        t
                                    };
                                    let (a, b): ([uint64x2_t; 4], [uint64x2_t; 4]) =
                                        Self::neon_accum_sat4_2q_128(
                                            blk_base,
                                            p,
                                            pair_offs_u16.get_unchecked(ua_off..ua_off + ua_len),
                                            pair_offs_u16.get_unchecked(ub_off..ub_off + ub_len),
                                        );
                                    let ge_a: uint64x2_t = Self::neon_threshold_ge_sat4::<THR>(&a);
                                    let ge_b: uint64x2_t = Self::neon_threshold_ge_sat4::<THR>(&b);
                                    let pair_any: uint64x2_t = vorrq_u64(ge_a, ge_b);
                                    if vmaxvq_u32(vreinterpretq_u32_u64(pair_any)) != 0 {
                                        for (slot, ge) in [(slot_a, ge_a), (slot_b, ge_b)] {
                                            if vmaxvq_u32(vreinterpretq_u32_u64(ge)) != 0 {
                                                let q_idx: usize = *q_indices.get_unchecked(slot);
                                                let (rs, re): (usize, usize) =
                                                    *q_ranges.get_unchecked(slot);
                                                Self::neon_recompute_emit_half_hits_cold(
                                                    blk_base,
                                                    (blk_doc, cap),
                                                    q_flat.get_unchecked(rs..re),
                                                    ge,
                                                    &mut *out_ptr.add(q_idx),
                                                    &mut *max_ptr.add(slot),
                                                );
                                            }
                                        }
                                    }
                                }
                            }
                            gk += 1;
                        }
                        g_base += g_take;
                    }
                    let pp_cnt: usize = pair32_bits.len();
                    let mut pp_i: usize = 0;
                    while pp_i + 2 <= pp_cnt {
                        if pf_off + 256 <= half_bytes {
                            Self::neon_prefetch_l1(pf_base.add(pf_off));
                            Self::neon_prefetch_l1(pf_base.add(pf_off + 128));
                            pf_off += 256;
                        }
                        let p0: &[u16; 64] = pair32_bits.get_unchecked(pp_i);
                        let p1: &[u16; 64] = pair32_bits.get_unchecked(pp_i + 1);
                        let s0_l: usize = usize::from(*p0.get_unchecked(63));
                        let s1_l: usize = usize::from(*p1.get_unchecked(63));
                        let (sh0, sh1): ([uint64x2_t; 4], [uint64x2_t; 4]) =
                            Self::neon_init_sat4_2q_128(
                                blk_base,
                                p0.get_unchecked(48..48 + s0_l),
                                p1.get_unchecked(48..48 + s1_l),
                                zero,
                            );
                        let (ge_a0, ge_b0): (uint64x2_t, uint64x2_t) =
                            Self::neon_finish_pair32_packed64_thr_128::<THR>(blk_base, sh0, p0);
                        let (ge_a1, ge_b1): (uint64x2_t, uint64x2_t) =
                            Self::neon_finish_pair32_packed64_thr_128::<THR>(blk_base, sh1, p1);
                        let any4: uint64x2_t =
                            vorrq_u64(vorrq_u64(ge_a0, ge_b0), vorrq_u64(ge_a1, ge_b1));
                        if vmaxvq_u32(vreinterpretq_u32_u64(any4)) != 0 {
                            let (sa0, sb0): (usize, usize) = *pair32_slots.get_unchecked(pp_i);
                            let (sa1, sb1): (usize, usize) = *pair32_slots.get_unchecked(pp_i + 1);
                            for (slot, ge) in
                                [(sa0, ge_a0), (sb0, ge_b0), (sa1, ge_a1), (sb1, ge_b1)]
                            {
                                if vmaxvq_u32(vreinterpretq_u32_u64(ge)) != 0 {
                                    let q_idx: usize = *q_indices.get_unchecked(slot);
                                    let (rs, re): (usize, usize) = *q_ranges.get_unchecked(slot);
                                    Self::neon_recompute_emit_half_hits_cold(
                                        blk_base,
                                        (blk_doc, cap),
                                        q_flat.get_unchecked(rs..re),
                                        ge,
                                        &mut *out_ptr.add(q_idx),
                                        &mut *max_ptr.add(slot),
                                    );
                                }
                            }
                        }
                        pp_i += 2;
                    }
                    if pp_i < pp_cnt {
                        if pf_off + 256 <= half_bytes {
                            Self::neon_prefetch_l1(pf_base.add(pf_off));
                            Self::neon_prefetch_l1(pf_base.add(pf_off + 128));
                            pf_off += 256;
                        }
                        let p0: &[u16; 64] = pair32_bits.get_unchecked(pp_i);
                        let s0_l: usize = usize::from(*p0.get_unchecked(63));
                        let sh0: [uint64x2_t; 4] = Self::neon_init_sat4_128(
                            blk_base,
                            p0.get_unchecked(48..48 + s0_l),
                            zero,
                        );
                        let (ge_a0, ge_b0): (uint64x2_t, uint64x2_t) =
                            Self::neon_finish_pair32_packed64_thr_128::<THR>(blk_base, sh0, p0);
                        if vmaxvq_u32(vreinterpretq_u32_u64(vorrq_u64(ge_a0, ge_b0))) != 0 {
                            let (sa0, sb0): (usize, usize) = *pair32_slots.get_unchecked(pp_i);
                            for (slot, ge) in [(sa0, ge_a0), (sb0, ge_b0)] {
                                if vmaxvq_u32(vreinterpretq_u32_u64(ge)) != 0 {
                                    let q_idx: usize = *q_indices.get_unchecked(slot);
                                    let (rs, re): (usize, usize) = *q_ranges.get_unchecked(slot);
                                    Self::neon_recompute_emit_half_hits_cold(
                                        blk_base,
                                        (blk_doc, cap),
                                        q_flat.get_unchecked(rs..re),
                                        ge,
                                        &mut *out_ptr.add(q_idx),
                                        &mut *max_ptr.add(slot),
                                    );
                                }
                            }
                        }
                    }
                    let mut pi: usize = 0;
                    let p_cnt: usize = fast_pairs.len();
                    while pi + 2 <= p_cnt {
                        if pf_off + 256 <= half_bytes {
                            Self::neon_prefetch_l1(pf_base.add(pf_off));
                            Self::neon_prefetch_l1(pf_base.add(pf_off + 128));
                            pf_off += 256;
                        }
                        let (sa0, sb0, s0_o, s0_l, ua0_o, ua0_l, ub0_o, ub0_l): JaccardPairDesc =
                            *fast_pairs.get_unchecked(pi);
                        let (sa1, sb1, s1_o, s1_l, ua1_o, ua1_l, ub1_o, ub1_l): JaccardPairDesc =
                            *fast_pairs.get_unchecked(pi + 1);
                        let (sh0, sh1): ([uint64x2_t; 4], [uint64x2_t; 4]) =
                            Self::neon_init_sat4_2q_128(
                                blk_base,
                                pair_offs_u16.get_unchecked(s0_o..s0_o + s0_l),
                                pair_offs_u16.get_unchecked(s1_o..s1_o + s1_l),
                                zero,
                            );
                        let (a0, b0): ([uint64x2_t; 4], [uint64x2_t; 4]) =
                            Self::neon_accum_sat4_2q_128(
                                blk_base,
                                sh0,
                                pair_offs_u16.get_unchecked(ua0_o..ua0_o + ua0_l),
                                pair_offs_u16.get_unchecked(ub0_o..ub0_o + ub0_l),
                            );
                        let ge_a0: uint64x2_t = Self::neon_threshold_ge_sat4::<THR>(&a0);
                        let ge_b0: uint64x2_t = Self::neon_threshold_ge_sat4::<THR>(&b0);
                        let (a1, b1): ([uint64x2_t; 4], [uint64x2_t; 4]) =
                            Self::neon_accum_sat4_2q_128(
                                blk_base,
                                sh1,
                                pair_offs_u16.get_unchecked(ua1_o..ua1_o + ua1_l),
                                pair_offs_u16.get_unchecked(ub1_o..ub1_o + ub1_l),
                            );
                        let ge_a1: uint64x2_t = Self::neon_threshold_ge_sat4::<THR>(&a1);
                        let ge_b1: uint64x2_t = Self::neon_threshold_ge_sat4::<THR>(&b1);
                        let any4: uint64x2_t =
                            vorrq_u64(vorrq_u64(ge_a0, ge_b0), vorrq_u64(ge_a1, ge_b1));
                        if vmaxvq_u32(vreinterpretq_u32_u64(any4)) != 0 {
                            for (slot, ge) in
                                [(sa0, ge_a0), (sb0, ge_b0), (sa1, ge_a1), (sb1, ge_b1)]
                            {
                                if vmaxvq_u32(vreinterpretq_u32_u64(ge)) != 0 {
                                    let q_idx: usize = *q_indices.get_unchecked(slot);
                                    let (rs, re): (usize, usize) = *q_ranges.get_unchecked(slot);
                                    Self::neon_recompute_emit_half_hits_cold(
                                        blk_base,
                                        (blk_doc, cap),
                                        q_flat.get_unchecked(rs..re),
                                        ge,
                                        &mut *out_ptr.add(q_idx),
                                        &mut *max_ptr.add(slot),
                                    );
                                }
                            }
                        }
                        pi += 2;
                    }
                    if pi < p_cnt {
                        if pf_off + 256 <= half_bytes {
                            Self::neon_prefetch_l1(pf_base.add(pf_off));
                            Self::neon_prefetch_l1(pf_base.add(pf_off + 128));
                            pf_off += 256;
                        }
                        let (slot_a, slot_b, s_off, s_len, ua_off, ua_len, ub_off, ub_len): JaccardPairDesc =
                            *fast_pairs.get_unchecked(pi);
                        let shared: &[u16] = pair_offs_u16.get_unchecked(s_off..s_off + s_len);
                        let ua: &[u16] = pair_offs_u16.get_unchecked(ua_off..ua_off + ua_len);
                        let ub: &[u16] = pair_offs_u16.get_unchecked(ub_off..ub_off + ub_len);
                        let s: [uint64x2_t; 4] = Self::neon_init_sat4_128(blk_base, shared, zero);
                        let (a, b): ([uint64x2_t; 4], [uint64x2_t; 4]) =
                            Self::neon_accum_sat4_2q_128(blk_base, s, ua, ub);
                        let ge_a: uint64x2_t = Self::neon_threshold_ge_sat4::<THR>(&a);
                        let ge_b: uint64x2_t = Self::neon_threshold_ge_sat4::<THR>(&b);
                        let pair_any: uint64x2_t = vorrq_u64(ge_a, ge_b);
                        if vmaxvq_u32(vreinterpretq_u32_u64(pair_any)) != 0 {
                            for (slot, ge) in [(slot_a, ge_a), (slot_b, ge_b)] {
                                if vmaxvq_u32(vreinterpretq_u32_u64(ge)) != 0 {
                                    let q_idx: usize = *q_indices.get_unchecked(slot);
                                    let (rs, re): (usize, usize) = *q_ranges.get_unchecked(slot);
                                    Self::neon_recompute_emit_half_hits_cold(
                                        blk_base,
                                        (blk_doc, cap),
                                        q_flat.get_unchecked(rs..re),
                                        ge,
                                        &mut *out_ptr.add(q_idx),
                                        &mut *max_ptr.add(slot),
                                    );
                                }
                            }
                        }
                    }
                    let p32_cnt: usize = singles32_pairs.len();
                    let mut p32_i: usize = 0;
                    while p32_i + 2 <= p32_cnt {
                        if pf_off + 512 <= half_bytes {
                            Self::neon_prefetch_l1(pf_base.add(pf_off));
                            Self::neon_prefetch_l1(pf_base.add(pf_off + 128));
                            Self::neon_prefetch_l1(pf_base.add(pf_off + 256));
                            Self::neon_prefetch_l1(pf_base.add(pf_off + 384));
                            pf_off += 512;
                        }
                        let (ge_a0, ge_b0): (uint64x2_t, uint64x2_t) =
                            Self::neon_eval_sat4_2q_packed64_thr_128::<THR>(
                                blk_base,
                                singles32_pairs.get_unchecked(p32_i),
                            );
                        let (ge_a1, ge_b1): (uint64x2_t, uint64x2_t) =
                            Self::neon_eval_sat4_2q_packed64_thr_128::<THR>(
                                blk_base,
                                singles32_pairs.get_unchecked(p32_i + 1),
                            );
                        let any4: uint64x2_t =
                            vorrq_u64(vorrq_u64(ge_a0, ge_b0), vorrq_u64(ge_a1, ge_b1));
                        if vmaxvq_u32(vreinterpretq_u32_u64(any4)) != 0 {
                            let (sa0, sb0): (usize, usize) = *singles32_slots.get_unchecked(p32_i);
                            let (sa1, sb1): (usize, usize) =
                                *singles32_slots.get_unchecked(p32_i + 1);
                            for (slot, ge) in
                                [(sa0, ge_a0), (sb0, ge_b0), (sa1, ge_a1), (sb1, ge_b1)]
                            {
                                if vmaxvq_u32(vreinterpretq_u32_u64(ge)) != 0 {
                                    let q_idx: usize = *q_indices.get_unchecked(slot);
                                    let (rs, re): (usize, usize) = *q_ranges.get_unchecked(slot);
                                    Self::neon_recompute_emit_half_hits_cold(
                                        blk_base,
                                        (blk_doc, cap),
                                        q_flat.get_unchecked(rs..re),
                                        ge,
                                        &mut *out_ptr.add(q_idx),
                                        &mut *max_ptr.add(slot),
                                    );
                                }
                            }
                        }
                        p32_i += 2;
                    }
                    if p32_i < p32_cnt {
                        if pf_off + 256 <= half_bytes {
                            Self::neon_prefetch_l1(pf_base.add(pf_off));
                            Self::neon_prefetch_l1(pf_base.add(pf_off + 128));
                            pf_off += 256;
                        }
                        let (ge_a0, ge_b0): (uint64x2_t, uint64x2_t) =
                            Self::neon_eval_sat4_2q_packed64_thr_128::<THR>(
                                blk_base,
                                singles32_pairs.get_unchecked(p32_i),
                            );
                        if vmaxvq_u32(vreinterpretq_u32_u64(vorrq_u64(ge_a0, ge_b0))) != 0 {
                            let (sa0, sb0): (usize, usize) = *singles32_slots.get_unchecked(p32_i);
                            for (slot, ge) in [(sa0, ge_a0), (sb0, ge_b0)] {
                                if vmaxvq_u32(vreinterpretq_u32_u64(ge)) != 0 {
                                    let q_idx: usize = *q_indices.get_unchecked(slot);
                                    let (rs, re): (usize, usize) = *q_ranges.get_unchecked(slot);
                                    Self::neon_recompute_emit_half_hits_cold(
                                        blk_base,
                                        (blk_doc, cap),
                                        q_flat.get_unchecked(rs..re),
                                        ge,
                                        &mut *out_ptr.add(q_idx),
                                        &mut *max_ptr.add(slot),
                                    );
                                }
                            }
                        }
                    }
                    let mut si: usize = 0;
                    let s_cnt: usize = fast_singles.len();
                    while si + 2 <= s_cnt {
                        if pf_off + 256 <= half_bytes {
                            Self::neon_prefetch_l1(pf_base.add(pf_off));
                            Self::neon_prefetch_l1(pf_base.add(pf_off + 128));
                            pf_off += 256;
                        }
                        let (slot_a, ra_s, ra_e): (usize, usize, usize) =
                            *fast_singles.get_unchecked(si);
                        let (slot_b, rb_s, rb_e): (usize, usize, usize) =
                            *fast_singles.get_unchecked(si + 1);
                        let qa: &[u16] = q_flat.get_unchecked(ra_s..ra_e);
                        let qb: &[u16] = q_flat.get_unchecked(rb_s..rb_e);
                        let (a, b): ([uint64x2_t; 4], [uint64x2_t; 4]) =
                            Self::neon_init_sat4_2q_128(blk_base, qa, qb, zero);
                        let ge_a: uint64x2_t = Self::neon_threshold_ge_sat4::<THR>(&a);
                        let ge_b: uint64x2_t = Self::neon_threshold_ge_sat4::<THR>(&b);
                        let pair_any: uint64x2_t = vorrq_u64(ge_a, ge_b);
                        if vmaxvq_u32(vreinterpretq_u32_u64(pair_any)) != 0 {
                            for (slot, ge, q_offs) in [(slot_a, ge_a, qa), (slot_b, ge_b, qb)] {
                                if vmaxvq_u32(vreinterpretq_u32_u64(ge)) != 0 {
                                    let q_idx: usize = *q_indices.get_unchecked(slot);
                                    Self::neon_recompute_emit_half_hits_cold(
                                        blk_base,
                                        (blk_doc, cap),
                                        q_offs,
                                        ge,
                                        &mut *out_ptr.add(q_idx),
                                        &mut *max_ptr.add(slot),
                                    );
                                }
                            }
                        }
                        si += 2;
                    }
                    if si < s_cnt {
                        if pf_off + 128 <= half_bytes {
                            Self::neon_prefetch_l1(pf_base.add(pf_off));
                        }
                        let (slot_a, r_start, r_end): (usize, usize, usize) =
                            *fast_singles.get_unchecked(si);
                        let q_offs: &[u16] = q_flat.get_unchecked(r_start..r_end);
                        let a: [uint64x2_t; 4] = Self::neon_init_sat4_128(blk_base, q_offs, zero);
                        let ge_a: uint64x2_t = Self::neon_threshold_ge_sat4::<THR>(&a);
                        if vmaxvq_u32(vreinterpretq_u32_u64(ge_a)) != 0 {
                            let q_idx_a: usize = *q_indices.get_unchecked(slot_a);
                            Self::neon_recompute_emit_half_hits_cold(
                                blk_base,
                                (blk_doc, cap),
                                q_offs,
                                ge_a,
                                &mut *out_ptr.add(q_idx_a),
                                &mut *max_ptr.add(slot_a),
                            );
                        }
                    }
                }
            }
        }
    }

    /// Evaluates one single query over TWO consecutive 128-doc blocks (`256` docs) using pre-scaled `u16` byte offsets (`<< 4`) on a 16B-striped sub-tile and optional upper-bound early-exit pruning.
    ///
    /// # Arguments
    ///
    /// - `(*const u8, usize)` - `(base_ptr, half_bytes)` descriptor for the 16B-striped sub-tile.
    /// - `(usize, usize)` - `(base_doc, item_capacity)` for the 256-doc pair.
    /// - `&[u16]` - Pre-scaled `u16` byte offsets (`compact_idx << 4`).
    /// - `(u32, &[u64; 6])` - `(eff_thr, masks)` for fast threshold evaluation.
    /// - `(usize, u32)` - Upper-bound early-exit plan `(split_idx, pow2_shift)`.
    /// - `&mut Vec<BitOverlap>` - Output hit collector.
    /// - `&mut u32` - Running maximum observed overlap.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn eval_swar_single_packed32_u16_neon(
        tile: (*const u8, usize),
        doc_cap: (usize, usize),
        q_offs: &[u16],
        thr_masks: (u32, &[u64; 6]),
        prune_plan: (usize, u32),
        hits: &mut Vec<BitOverlap>,
        max_ov: &mut u32,
    ) {
        let (base_doc, cap): (usize, usize) = doc_cap;
        let (thr, masks): (u32, &[u64; 6]) = thr_masks;
        let (split, prune_shift): (usize, u32) = prune_plan;
        // SAFETY: NEON is baseline on little-endian aarch64 and every pre-scaled `u16` offset stays within `tile`.
        unsafe {
            let zero: uint64x2_t = vdupq_n_u64(0);
            let (acc0, acc1): ([uint64x2_t; 6], [uint64x2_t; 6]) = if prune_shift != 0 {
                let mut f0: [uint64x2_t; 6] = [zero; 6];
                let mut f1: [uint64x2_t; 6] = [zero; 6];
                Self::neon_accum_pair6_packed32_u16(tile, &q_offs[..split], &mut f0, &mut f1);
                let alive: uint64x2_t = vorrq_u64(
                    Self::neon_ge_pow2_mask(&f0, prune_shift),
                    Self::neon_ge_pow2_mask(&f1, prune_shift),
                );
                if (vgetq_lane_u64(alive, 0) | vgetq_lane_u64(alive, 1)) == 0 {
                    return;
                }
                Self::neon_accum_pair6_packed32_u16(tile, &q_offs[split..], &mut f0, &mut f1);
                (f0, f1)
            } else if q_offs.len() <= 31 {
                let mut a0: [uint64x2_t; 5] = [zero; 5];
                let mut a1: [uint64x2_t; 5] = [zero; 5];
                Self::neon_accum_pair5_packed32_u16(tile, q_offs, &mut a0, &mut a1);
                (
                    [a0[0], a0[1], a0[2], a0[3], a0[4], zero],
                    [a1[0], a1[1], a1[2], a1[3], a1[4], zero],
                )
            } else {
                let mut a0: [uint64x2_t; 5] = [zero; 5];
                let mut a1: [uint64x2_t; 5] = [zero; 5];
                Self::neon_accum_pair5_packed32_u16(tile, &q_offs[..24], &mut a0, &mut a1);
                let mut f0: [uint64x2_t; 6] = [a0[0], a0[1], a0[2], a0[3], a0[4], zero];
                let mut f1: [uint64x2_t; 6] = [a1[0], a1[1], a1[2], a1[3], a1[4], zero];
                Self::neon_accum_pair6_packed32_u16(tile, &q_offs[24..], &mut f0, &mut f1);
                (f0, f1)
            };
            let ge0: uint64x2_t = Self::neon_threshold_ge_fast(&acc0, thr, masks);
            let ge1: uint64x2_t = Self::neon_threshold_ge_fast(&acc1, thr, masks);
            let any_hit: uint64x2_t = vorrq_u64(ge0, ge1);
            if (vgetq_lane_u64(any_hit, 0) | vgetq_lane_u64(any_hit, 1)) != 0 {
                Self::neon_emit_block_hits(base_doc, cap, ge0, &acc0, hits, max_ov);
                Self::neon_emit_block_hits(base_doc + 128, cap, ge1, &acc1, hits, max_ov);
            }
        }
    }

    /// Evaluates `[block_start..block_end)` 128-doc blocks from any plane buffer with zero-spill 2-block 8-input Harley-Seal CSA on little-endian ARM64.
    ///
    /// # Arguments
    ///
    /// - `(*const u32, usize, usize)` - `(words_ptr, row_stride_words, word_block_base)` addressing descriptor.
    /// - `(usize, usize, usize)` - `(block_start, block_end, item_capacity)` for 128-doc blocks.
    /// - `&[u16]` - Active query bit indices (`<= 63`).
    /// - `&[u64; 6]` - Bit-replicated threshold masks for the 6-bit vertical adder.
    /// - `(usize, u32)` - Upper-bound early-exit plan `(split_idx, pow2_shift)`.
    /// - `&mut Vec<BitOverlap>` - Output hit collector.
    /// - `&mut u32` - Running maximum observed overlap.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    unsafe fn eval_swar_fast_neon_raw(
        plane_buf: (*const u32, usize, usize),
        block_cap: (usize, usize, usize),
        q_bits: &[u16],
        masks: &[u64; 6],
        prune_plan: (usize, u32),
        hits: &mut Vec<BitOverlap>,
        max_ov: &mut u32,
    ) {
        let (words_ptr, row_stride, word_block_base): (*const u32, usize, usize) = plane_buf;
        let (block_start, block_end, cap): (usize, usize, usize) = block_cap;
        let (split, prune_shift): (usize, u32) = prune_plan;
        // SAFETY: NEON is baseline on little-endian aarch64 and all row offsets stay within `words_ptr`.
        unsafe {
            let zero: uint64x2_t = vdupq_n_u64(0);
            let mut block_idx: usize = block_start;
            while block_idx + 2 <= block_end {
                let word_off: usize = (block_idx - word_block_base) * 4;
                let base_doc: usize = block_idx * 128;
                let (mut acc0, mut acc1): ([uint64x2_t; 6], [uint64x2_t; 6]) = if prune_shift != 0 {
                    let (mut a0, mut a1): ([uint64x2_t; 6], [uint64x2_t; 6]) =
                        Self::neon_accum_pair_bits_fresh(
                            words_ptr,
                            row_stride,
                            word_off,
                            &q_bits[..split],
                            zero,
                        );
                    let alive: uint64x2_t = vorrq_u64(
                        Self::neon_ge_pow2_mask(&a0, prune_shift),
                        Self::neon_ge_pow2_mask(&a1, prune_shift),
                    );
                    if (vgetq_lane_u64(alive, 0) | vgetq_lane_u64(alive, 1)) == 0 {
                        block_idx += 2;
                        continue;
                    }
                    Self::neon_accum_pair_bits(
                        words_ptr,
                        row_stride,
                        word_off,
                        &q_bits[split..],
                        &mut a0,
                        &mut a1,
                    );
                    (a0, a1)
                } else {
                    Self::neon_accum_pair_bits_fresh(words_ptr, row_stride, word_off, q_bits, zero)
                };
                let ones: uint64x2_t = vdupq_n_u64(u64::MAX);
                let vmasks: [uint64x2_t; 6] = [
                    vdupq_n_u64(masks[0]),
                    vdupq_n_u64(masks[1]),
                    vdupq_n_u64(masks[2]),
                    vdupq_n_u64(masks[3]),
                    vdupq_n_u64(masks[4]),
                    vdupq_n_u64(masks[5]),
                ];
                let ge0: uint64x2_t = Self::neon_threshold_ge(&acc0, &vmasks, ones);
                let ge1: uint64x2_t = Self::neon_threshold_ge(&acc1, &vmasks, ones);
                let any_hit: uint64x2_t = vorrq_u64(ge0, ge1);
                if (vgetq_lane_u64(any_hit, 0) | vgetq_lane_u64(any_hit, 1)) != 0 {
                    Self::neon_emit_block_hits(base_doc, cap, ge0, &acc0, hits, max_ov);
                    Self::neon_emit_block_hits(base_doc + 128, cap, ge1, &acc1, hits, max_ov);
                }
                let _: &mut [uint64x2_t; 6] = &mut acc0;
                let _: &mut [uint64x2_t; 6] = &mut acc1;
                block_idx += 2;
            }
            if block_idx < block_end {
                let word_off: usize = (block_idx - word_block_base) * 4;
                let base_doc: usize = block_idx * 128;
                let mut acc: [uint64x2_t; 6] = [zero; 6];
                Self::neon_accum_single_bits(words_ptr, row_stride, word_off, q_bits, &mut acc);
                let ones: uint64x2_t = vdupq_n_u64(u64::MAX);
                let vmasks: [uint64x2_t; 6] = [
                    vdupq_n_u64(masks[0]),
                    vdupq_n_u64(masks[1]),
                    vdupq_n_u64(masks[2]),
                    vdupq_n_u64(masks[3]),
                    vdupq_n_u64(masks[4]),
                    vdupq_n_u64(masks[5]),
                ];
                let ge: uint64x2_t = Self::neon_threshold_ge(&acc, &vmasks, ones);
                if (vgetq_lane_u64(ge, 0) | vgetq_lane_u64(ge, 1)) != 0 {
                    Self::neon_emit_block_hits(base_doc, cap, ge, &acc, hits, max_ov);
                }
            }
        }
    }

    /// Evaluates `[block_start..block_end)` 128-doc blocks on little-endian ARM64 using NEON Harley-Seal 3:2 CSA vertical adders.
    ///
    /// # Arguments
    ///
    /// - `(usize, usize)` - Inclusive start and exclusive end 128-doc block indices (`block_end * 4 <= wpp`).
    /// - `&[u16]` - Active query bit indices (`<= 63`).
    /// - `&[u64; 6]` - Bit-replicated threshold masks for the 6-bit vertical adder.
    /// - `(usize, u32)` - Upper-bound early-exit plan `(split_idx, pow2_shift)`.
    /// - `&mut Vec<BitOverlap>` - Output hit collector.
    /// - `&mut u32` - Running maximum observed overlap.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    pub(crate) unsafe fn eval_swar_fast_neon(
        &self,
        block_range: (usize, usize),
        q_bits: &[u16],
        masks: &[u64; 6],
        prune_plan: (usize, u32),
        hits: &mut Vec<BitOverlap>,
        max_ov: &mut u32,
    ) {
        let (block_start, block_end): (usize, usize) = block_range;
        unsafe {
            Self::eval_swar_fast_neon_raw(
                (self.get_words().as_ptr(), self.get_words_per_plane(), 0),
                (block_start, block_end, self.get_item_capacity()),
                q_bits,
                masks,
                prune_plan,
                hits,
                max_ov,
            );
        }
    }

    /// Evaluates a group of `2..=16` correlated queries over `block_range` amortizing shared bit-plane loads and CSA sums in NEON registers.
    ///
    /// # Arguments
    ///
    /// - `(usize, usize)` - Inclusive start and exclusive end 128-doc block indices (`block_end * 4 <= wpp`).
    /// - `(&[u16], *const [u16; 64], &[u8])` - Shared bit-plane slice paired with per-query residual buffer pointer and lengths.
    /// - `&[usize]` - Query indices into `out` matching the residual buffers.
    /// - `&[u64; 6]` - Bit-replicated threshold masks.
    /// - `&mut [Vec<BitOverlap>]` - Destination batch hit lists.
    /// - `&mut [u32]` - Per-query running maximum overlap slice matching `q_indices`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    unsafe fn eval_swar_fast_neon_shared(
        &self,
        block_range: (usize, usize),
        bits_plan: (&[u16], *const [u16; 64], &[u8]),
        q_indices: &[usize],
        masks: &[u64; 6],
        out: &mut [Vec<BitOverlap>],
        max_ovs: &mut [u32],
    ) {
        let (block_start, block_end): (usize, usize) = block_range;
        let (shared_bits, unique_ptr, unique_lens): (&[u16], *const [u16; 64], &[u8]) = bits_plan;
        let wpp: usize = self.get_words_per_plane();
        let cap: usize = self.get_item_capacity();
        let words_ptr: *const u32 = self.get_words().as_ptr();
        // SAFETY: NEON is baseline on little-endian aarch64 and all row offsets stay within `words`.
        unsafe {
            let vmasks: [uint64x2_t; 6] = [
                vdupq_n_u64(masks[0]),
                vdupq_n_u64(masks[1]),
                vdupq_n_u64(masks[2]),
                vdupq_n_u64(masks[3]),
                vdupq_n_u64(masks[4]),
                vdupq_n_u64(masks[5]),
            ];
            let zero: uint64x2_t = vdupq_n_u64(0);
            let ones: uint64x2_t = vdupq_n_u64(u64::MAX);
            let mut block_idx: usize = block_start;
            while block_idx + 2 <= block_end {
                let word_off: usize = block_idx * 4;
                let base_doc: usize = block_idx * 128;
                let (base0, base1): ([uint64x2_t; 6], [uint64x2_t; 6]) =
                    Self::neon_accum_pair_bits_fresh(words_ptr, wpp, word_off, shared_bits, zero);
                for (m, &q_idx) in q_indices.iter().enumerate() {
                    let mut acc0: [uint64x2_t; 6] = base0;
                    let mut acc1: [uint64x2_t; 6] = base1;
                    let unique_bits: &[u16] = from_raw_parts(
                        unique_ptr.add(m).cast::<u16>(),
                        usize::from(unique_lens[m]),
                    );
                    Self::neon_accum_pair_bits(
                        words_ptr,
                        wpp,
                        word_off,
                        unique_bits,
                        &mut acc0,
                        &mut acc1,
                    );
                    let ge0: uint64x2_t = Self::neon_threshold_ge(&acc0, &vmasks, ones);
                    let ge1: uint64x2_t = Self::neon_threshold_ge(&acc1, &vmasks, ones);
                    let any_hit: uint64x2_t = vorrq_u64(ge0, ge1);
                    if (vgetq_lane_u64(any_hit, 0) | vgetq_lane_u64(any_hit, 1)) != 0 {
                        Self::neon_emit_block_hits(
                            base_doc,
                            cap,
                            ge0,
                            &acc0,
                            &mut out[q_idx],
                            &mut max_ovs[m],
                        );
                        Self::neon_emit_block_hits(
                            base_doc + 128,
                            cap,
                            ge1,
                            &acc1,
                            &mut out[q_idx],
                            &mut max_ovs[m],
                        );
                    }
                }
                block_idx += 2;
            }
            if block_idx < block_end {
                let word_off: usize = block_idx * 4;
                let base_doc: usize = block_idx * 128;
                let mut base_acc: [uint64x2_t; 6] = [zero; 6];
                Self::neon_accum_single_bits(words_ptr, wpp, word_off, shared_bits, &mut base_acc);
                for (m, &q_idx) in q_indices.iter().enumerate() {
                    let mut acc: [uint64x2_t; 6] = base_acc;
                    let unique_bits: &[u16] = from_raw_parts(
                        unique_ptr.add(m).cast::<u16>(),
                        usize::from(unique_lens[m]),
                    );
                    Self::neon_accum_single_bits(words_ptr, wpp, word_off, unique_bits, &mut acc);
                    let ge: uint64x2_t = Self::neon_threshold_ge(&acc, &vmasks, ones);
                    if (vgetq_lane_u64(ge, 0) | vgetq_lane_u64(ge, 1)) != 0 {
                        Self::neon_emit_block_hits(
                            base_doc,
                            cap,
                            ge,
                            &acc,
                            &mut out[q_idx],
                            &mut max_ovs[m],
                        );
                    }
                }
            }
        }
    }

    /// Advances a 6-plane NEON vertical accumulator by four loaded 128-lane bit-plane vectors using a Harley-Seal 3:2 CSA.
    ///
    /// # Arguments
    ///
    /// - `&mut [uint64x2_t; 6]` - 6-plane NEON vertical accumulator.
    /// - `uint64x2_t` - First 128-lane bit-plane word.
    /// - `uint64x2_t` - Second 128-lane bit-plane word.
    /// - `uint64x2_t` - Third 128-lane bit-plane word.
    /// - `uint64x2_t` - Fourth 128-lane bit-plane word.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_csa_add_4(
        acc: &mut [uint64x2_t; 6],
        w0: uint64x2_t,
        w1: uint64x2_t,
        w2: uint64x2_t,
        w3: uint64x2_t,
    ) {
        // SAFETY: Pure NEON (and ARMv8.2 `sha3` when enabled) register arithmetic on little-endian aarch64.
        unsafe {
            let (s0, k1_a): (uint64x2_t, uint64x2_t) = Self::neon_csa3(acc[0], w0, w1);
            let (a0, k1_b): (uint64x2_t, uint64x2_t) = Self::neon_csa3(s0, w2, w3);
            acc[0] = a0;
            let (a1, k2): (uint64x2_t, uint64x2_t) = Self::neon_csa3(acc[1], k1_a, k1_b);
            acc[1] = a1;
            let k3: uint64x2_t = vandq_u64(acc[2], k2);
            acc[2] = veorq_u64(acc[2], k2);
            let k4: uint64x2_t = vandq_u64(acc[3], k3);
            acc[3] = veorq_u64(acc[3], k3);
            let k5: uint64x2_t = vandq_u64(acc[4], k4);
            acc[4] = veorq_u64(acc[4], k4);
            acc[5] = veorq_u64(acc[5], k5);
        }
    }

    /// Advances a 6-plane NEON vertical accumulator by one loaded 128-lane bit-plane vector.
    ///
    /// # Arguments
    ///
    /// - `&mut [uint64x2_t; 6]` - 6-plane NEON vertical accumulator.
    /// - `uint64x2_t` - Loaded 128-lane bit-plane word.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_csa_add_1(acc: &mut [uint64x2_t; 6], w: uint64x2_t) {
        // SAFETY: Pure NEON register arithmetic on little-endian aarch64.
        unsafe {
            let k0: uint64x2_t = vandq_u64(acc[0], w);
            acc[0] = veorq_u64(acc[0], w);
            let k1: uint64x2_t = vandq_u64(acc[1], k0);
            acc[1] = veorq_u64(acc[1], k0);
            let k2: uint64x2_t = vandq_u64(acc[2], k1);
            acc[2] = veorq_u64(acc[2], k1);
            let k3: uint64x2_t = vandq_u64(acc[3], k2);
            acc[3] = veorq_u64(acc[3], k2);
            let k4: uint64x2_t = vandq_u64(acc[4], k3);
            acc[4] = veorq_u64(acc[4], k3);
            acc[5] = veorq_u64(acc[5], k4);
        }
    }

    /// Computes the NEON 128-lane `>= threshold` bitmask for a 6-plane vertical accumulator using pre-broadcast masks.
    ///
    /// # Arguments
    ///
    /// - `&[uint64x2_t; 6]` - 6-plane vertical accumulator.
    /// - `&[uint64x2_t; 6]` - Pre-broadcast NEON threshold masks.
    /// - `uint64x2_t` - All-ones vector.
    ///
    /// # Returns
    ///
    /// - `uint64x2_t` - Bitmask of lanes meeting or exceeding the overlap threshold.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_threshold_ge(
        acc: &[uint64x2_t; 6],
        vmasks: &[uint64x2_t; 6],
        ones: uint64x2_t,
    ) -> uint64x2_t {
        // SAFETY: Pure NEON register operations on little-endian aarch64.
        unsafe {
            let mut ge: uint64x2_t = ones;
            ge = vbslq_u64(vmasks[0], vandq_u64(acc[0], ge), vorrq_u64(acc[0], ge));
            ge = vbslq_u64(vmasks[1], vandq_u64(acc[1], ge), vorrq_u64(acc[1], ge));
            ge = vbslq_u64(vmasks[2], vandq_u64(acc[2], ge), vorrq_u64(acc[2], ge));
            ge = vbslq_u64(vmasks[3], vandq_u64(acc[3], ge), vorrq_u64(acc[3], ge));
            ge = vbslq_u64(vmasks[4], vandq_u64(acc[4], ge), vorrq_u64(acc[4], ge));
            vbslq_u64(vmasks[5], vandq_u64(acc[5], ge), vorrq_u64(acc[5], ge))
        }
    }

    /// Emits hits from a 128-lane NEON vertical accumulator pair when `ge` has any matching lane.
    ///
    /// # Arguments
    ///
    /// - `usize` - Base document identifier for lane 0.
    /// - `usize` - Total matrix item capacity for masking trailing lanes.
    /// - `uint64x2_t` - 128-lane `>= threshold` bitmask.
    /// - `&[uint64x2_t; 6]` - 6-plane vertical accumulator.
    /// - `&mut Vec<BitOverlap>` - Output hit collector.
    /// - `&mut u32` - Running maximum observed overlap.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_emit_block_hits(
        base_doc: usize,
        cap: usize,
        ge: uint64x2_t,
        acc: &[uint64x2_t; 6],
        hits: &mut Vec<BitOverlap>,
        max_ov: &mut u32,
    ) {
        // SAFETY: Pure NEON lane extractions on little-endian aarch64.
        unsafe {
            let hit_lo: u64 = vgetq_lane_u64(ge, 0);
            if hit_lo != 0 {
                Self::emit_fast_lane_hits(
                    base_doc,
                    hit_lo,
                    [
                        vgetq_lane_u64(acc[0], 0),
                        vgetq_lane_u64(acc[1], 0),
                        vgetq_lane_u64(acc[2], 0),
                        vgetq_lane_u64(acc[3], 0),
                        vgetq_lane_u64(acc[4], 0),
                        vgetq_lane_u64(acc[5], 0),
                    ],
                    hits,
                    max_ov,
                );
            }
            let rem_hi: usize = cap.saturating_sub(base_doc + SWAR_CHUNK_BITS);
            let valid_hi: u64 = if rem_hi >= SWAR_CHUNK_BITS {
                u64::MAX
            } else {
                (1_u64 << rem_hi) - 1
            };
            let hit_hi: u64 = vgetq_lane_u64(ge, 1) & valid_hi;
            if hit_hi != 0 {
                Self::emit_fast_lane_hits(
                    base_doc + SWAR_CHUNK_BITS,
                    hit_hi,
                    [
                        vgetq_lane_u64(acc[0], 1),
                        vgetq_lane_u64(acc[1], 1),
                        vgetq_lane_u64(acc[2], 1),
                        vgetq_lane_u64(acc[3], 1),
                        vgetq_lane_u64(acc[4], 1),
                        vgetq_lane_u64(acc[5], 1),
                    ],
                    hits,
                    max_ov,
                );
            }
        }
    }

    /// Evaluates L1D/L2-tiled NEON blocks for a batch of eligible fast queries in a single matrix pass.
    ///
    /// On large corpora (`wpp >= SWAR_PACK_MIN_WPP`) with `>= SWAR_PACK_MIN_QUERIES` queries, applies
    /// GotoBLAS-style contiguous 2D tile packing per doc-tile with dynamic top-k threshold raising and
    /// mathematically sound upper-bound early-exit pruning.
    ///
    /// # Arguments
    ///
    /// - `(&[&Sdr], &[usize])` - Full batch of query SDRs paired with locality-ordered eligible query indices.
    /// - `&[u64; 6]` - Initial bit-replicated threshold masks for the 6-bit vertical adder.
    /// - `&mut [u32]` - Per-slot dynamic effective minimum overlap thresholds.
    /// - `Option<usize>` - Optional per-query top-k cap enabling dynamic threshold raising.
    /// - `&mut [Vec<BitOverlap>]` - Destination hit lists aligned with `queries`.
    /// - `&mut [u32]` - Running per-slot maximum overlap slice.
    ///
    /// # Returns
    ///
    /// - `usize` - Starting 64-doc scalar SWAR chunk index after NEON-covered blocks.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    pub(crate) fn eval_swar_batch_neon_tiles(
        &self,
        batch: (&[&Sdr], &[usize]),
        masks: &[u64; 6],
        eff_thrs: &mut [u32],
        top_k: Option<usize>,
        out: &mut [Vec<BitOverlap>],
        max_ovs: &mut [u32],
    ) -> usize {
        let (queries, q_indices): (&[&Sdr], &[usize]) = batch;
        let wpp: usize = self.get_words_per_plane();
        let neon_chunks: usize = wpp / 4;
        if neon_chunks == 0 {
            return 0;
        }
        let planes: usize = usize::from(self.get_width());
        let tile_blocks: usize = if planes <= 1024 {
            SWAR_NEON_TILE_BLOCKS
        } else if planes <= 2048 {
            SWAR_NEON_TILE_BLOCKS_WIDE
        } else {
            SWAR_NEON_TILE_BLOCKS_ULTRA_WIDE
        };
        if wpp >= SWAR_PACK_MIN_WPP && q_indices.len() >= SWAR_PACK_MIN_QUERIES {
            let cap: usize = self.get_item_capacity();
            let Self { packed32, .. }: &Self = self;
            if !packed32.is_empty() {
                let (mut q_flat, q_ranges): (Vec<u16>, Vec<(usize, usize)>) =
                    Self::build_direct_query_slices(queries, q_indices);
                let (mut pair_bits, pairs): JaccardPairPlan =
                    Self::build_packed_jaccard_pairs(planes, &q_flat, &q_ranges);
                let mut paired_all: Vec<JaccardPairDesc> = Vec::with_capacity(pairs.len());
                let mut fast_singles: Vec<(usize, usize, usize)> = Vec::new();
                for &desc in &pairs {
                    let (slot_a, slot_b, _, _, _, _, _, _): JaccardPairDesc = desc;
                    if slot_b != usize::MAX {
                        paired_all.push(desc);
                    } else {
                        let (r_start, r_end): (usize, usize) = q_ranges[slot_a];
                        fast_singles.push((slot_a, r_start, r_end));
                    }
                }
                let (mut group_bits, fast_groups, sub_groups, group_members, mut fast_pairs): JaccardGroupPlan =
                    Self::build_packed_jaccard_groups(&pair_bits, &paired_all);
                for v in &mut q_flat {
                    *v <<= 4;
                }
                for v in &mut pair_bits {
                    *v <<= 4;
                }
                for v in &mut group_bits {
                    *v <<= 4;
                }
                fast_pairs.sort_unstable_by_key(|d: &JaccardPairDesc| (d.3, d.5, d.7));
                let mut pair32_bits: Vec<[u16; 64]> = Vec::new();
                let mut pair32_slots: Vec<(usize, usize)> = Vec::new();
                let mut rem_fast_pairs: Vec<JaccardPairDesc> = Vec::new();
                for &desc in &fast_pairs {
                    let (sa, sb, s_off, s_len, ua_off, ua_len, ub_off, ub_len): JaccardPairDesc =
                        desc;
                    if (1..=8).contains(&s_len) && s_len + ua_len == 32 && s_len + ub_len == 32 {
                        let rem: usize = 8 - s_len;
                        let mut p64: [u16; 64] = [0u16; 64];
                        p64[0..8].copy_from_slice(&pair_bits[ua_off..ua_off + 8]);
                        p64[8..16].copy_from_slice(&pair_bits[ub_off..ub_off + 8]);
                        p64[16..24].copy_from_slice(&pair_bits[ua_off + 8..ua_off + 16]);
                        p64[24..32].copy_from_slice(&pair_bits[ub_off + 8..ub_off + 16]);
                        p64[32..40].copy_from_slice(&pair_bits[ua_off + 16..ua_off + 24]);
                        p64[40..48].copy_from_slice(&pair_bits[ub_off + 16..ub_off + 24]);
                        p64[48..48 + s_len].copy_from_slice(&pair_bits[s_off..s_off + s_len]);
                        p64[48 + s_len..56]
                            .copy_from_slice(&pair_bits[ua_off + 24..ua_off + 24 + rem]);
                        p64[56..56 + rem]
                            .copy_from_slice(&pair_bits[ub_off + 24..ub_off + 24 + rem]);
                        p64[63] = s_len as u16;
                        pair32_bits.push(p64);
                        pair32_slots.push((sa, sb));
                    } else {
                        rem_fast_pairs.push(desc);
                    }
                }
                let mut sg_fast_ranges: Vec<(usize, usize)> = Vec::with_capacity(sub_groups.len());
                let mut sg_quad_bits: Vec<[u16; 32]> = Vec::new();
                let mut sg_quad_slots: Vec<[usize; 4]> = Vec::new();
                for &(_, _, m_start, m_len) in &sub_groups {
                    let members: &[JaccardPairDesc] = &group_members[m_start..m_start + m_len];
                    let all_uniform8: bool = (m_len & 1) == 0
                        && members.iter().all(|m: &JaccardPairDesc| {
                            m.3 <= 2 && m.3 + m.5 == 8 && m.3 + m.7 == 8
                        });
                    if all_uniform8 {
                        let q_start: usize = sg_quad_bits.len();
                        let mut mi: usize = 0;
                        while mi < m_len {
                            let m0: JaccardPairDesc = members[mi];
                            let m1: JaccardPairDesc = members[mi + 1];
                            let mut blk32: [u16; 32] = [0u16; 32];
                            blk32[..m0.3].copy_from_slice(&group_bits[m0.2..m0.2 + m0.3]);
                            blk32[m0.3..8].copy_from_slice(&pair_bits[m0.4..m0.4 + m0.5]);
                            blk32[8..8 + m0.3].copy_from_slice(&group_bits[m0.2..m0.2 + m0.3]);
                            blk32[8 + m0.3..16].copy_from_slice(&pair_bits[m0.6..m0.6 + m0.7]);
                            blk32[16..16 + m1.3].copy_from_slice(&group_bits[m1.2..m1.2 + m1.3]);
                            blk32[16 + m1.3..24].copy_from_slice(&pair_bits[m1.4..m1.4 + m1.5]);
                            blk32[24..24 + m1.3].copy_from_slice(&group_bits[m1.2..m1.2 + m1.3]);
                            blk32[24 + m1.3..32].copy_from_slice(&pair_bits[m1.6..m1.6 + m1.7]);
                            sg_quad_bits.push(blk32);
                            sg_quad_slots.push([m0.0, m0.1, m1.0, m1.1]);
                            mi += 2;
                        }
                        sg_fast_ranges.push((q_start, sg_quad_bits.len()));
                    } else {
                        sg_fast_ranges.push((0, 0));
                    }
                }
                let mut singles32_tmp: Vec<(usize, usize)> = Vec::new();
                let mut rem_singles: Vec<(usize, usize, usize)> = Vec::new();
                for &(slot_a, r_start, r_end) in &fast_singles {
                    if r_end - r_start == 32 {
                        singles32_tmp.push((slot_a, r_start));
                    } else {
                        rem_singles.push((slot_a, r_start, r_end));
                    }
                }
                let mut singles32_pairs: Vec<[u16; 64]> =
                    Vec::with_capacity(singles32_tmp.len() >> 1);
                let mut singles32_slots: Vec<(usize, usize)> =
                    Vec::with_capacity(singles32_tmp.len() >> 1);
                let mut s32_i: usize = 0;
                while s32_i + 2 <= singles32_tmp.len() {
                    let (sa, ra_s): (usize, usize) = singles32_tmp[s32_i];
                    let (sb, rb_s): (usize, usize) = singles32_tmp[s32_i + 1];
                    let mut p64: [u16; 64] = [0u16; 64];
                    p64[0..32].copy_from_slice(&q_flat[ra_s..ra_s + 32]);
                    p64[32..64].copy_from_slice(&q_flat[rb_s..rb_s + 32]);
                    singles32_pairs.push(p64);
                    singles32_slots.push((sa, sb));
                    s32_i += 2;
                }
                if s32_i < singles32_tmp.len() {
                    let (sa, ra_s): (usize, usize) = singles32_tmp[s32_i];
                    rem_singles.push((sa, ra_s, ra_s + 32));
                }
                let first_thr: u32 = eff_thrs[0];
                let mut uniform_fast_thr: u32 = if (1..=8).contains(&first_thr) {
                    first_thr
                } else {
                    0
                };
                let mut q_masks_cache: Vec<[u64; 6]> = Vec::new();
                let mut q_prune_cache: Vec<(usize, u32)> = Vec::new();
                if uniform_fast_thr == 0 {
                    q_masks_cache.reserve(q_indices.len());
                    q_prune_cache.reserve(q_indices.len());
                    for (slot_idx, _) in q_indices.iter().enumerate() {
                        let (r_start, r_end): (usize, usize) = q_ranges[slot_idx];
                        let cur_thr: u32 = eff_thrs[slot_idx];
                        q_masks_cache.push(Self::make_fast_masks(cur_thr));
                        q_prune_cache.push(Self::compute_prune_plan(r_end - r_start, cur_thr));
                    }
                }
                let tiles_256: usize = wpp / SWAR_PACK_TILE_WORDS;
                let tile_stride: usize = (planes * 4 + 32) * 2;
                let packed_ptr: *const u32 = packed32.as_ptr();
                let mut tile_idx: usize = 0;
                while tile_idx < tiles_256 {
                    let sub_count: usize = (tiles_256 - tile_idx).min(4);
                    let mut sub_tiles: [(*const u8, usize); 4] = [(packed_ptr.cast::<u8>(), 0); 4];
                    for (sub, slot) in sub_tiles.iter_mut().take(sub_count).enumerate() {
                        let t: usize = tile_idx + sub;
                        // SAFETY: `t < tiles_256` guarantees `(t + 1) * tile_stride <= packed32.len()`.
                        *slot = (
                            unsafe { packed_ptr.add(t * tile_stride).cast::<u8>() },
                            t * 256,
                        );
                    }
                    let active_sub_tiles: &[(*const u8, usize)] = &sub_tiles[..sub_count];
                    let next_chunk_ptr: *const u8 = if tile_idx + sub_count < tiles_256 {
                        unsafe {
                            packed_ptr
                                .add((tile_idx + sub_count) * tile_stride)
                                .cast::<u8>()
                        }
                    } else {
                        active_sub_tiles[sub_count - 1].0
                    };
                    let tile_bytes: usize = tile_stride * size_of::<u32>();
                    let rem_pairs: &[JaccardPairDesc] = if uniform_fast_thr != 0 {
                        let tile_ctx: (&[(*const u8, usize)], usize, *const u8, usize) =
                            (active_sub_tiles, cap, next_chunk_ptr, tile_bytes);
                        let group_ctx: NeonGroupCtx<'_> = (
                            &group_bits,
                            &fast_groups,
                            &sub_groups,
                            &group_members,
                            &sg_fast_ranges,
                            &sg_quad_bits,
                            &sg_quad_slots,
                        );
                        let pair_ctx: NeonPairCtx<'_> =
                            (&pair_bits, &pair32_bits, &pair32_slots, &rem_fast_pairs);
                        let singles_ctx: PackedSinglesCtx<'_> = (
                            &singles32_pairs,
                            &singles32_slots,
                            &rem_singles,
                            &q_flat,
                            &q_ranges,
                        );
                        // SAFETY: NEON is baseline on little-endian aarch64 and every group, pair, and single entry satisfies the uniform fast-path preconditions.
                        unsafe {
                            match uniform_fast_thr {
                                1 => Self::eval_swar_packed32_uniform_pairs_neon::<1>(
                                    tile_ctx,
                                    group_ctx,
                                    pair_ctx,
                                    singles_ctx,
                                    q_indices,
                                    out,
                                    max_ovs,
                                ),
                                2 => Self::eval_swar_packed32_uniform_pairs_neon::<2>(
                                    tile_ctx,
                                    group_ctx,
                                    pair_ctx,
                                    singles_ctx,
                                    q_indices,
                                    out,
                                    max_ovs,
                                ),
                                3 => Self::eval_swar_packed32_uniform_pairs_neon::<3>(
                                    tile_ctx,
                                    group_ctx,
                                    pair_ctx,
                                    singles_ctx,
                                    q_indices,
                                    out,
                                    max_ovs,
                                ),
                                4 => Self::eval_swar_packed32_uniform_pairs_neon::<4>(
                                    tile_ctx,
                                    group_ctx,
                                    pair_ctx,
                                    singles_ctx,
                                    q_indices,
                                    out,
                                    max_ovs,
                                ),
                                5 => Self::eval_swar_packed32_uniform_pairs_neon::<5>(
                                    tile_ctx,
                                    group_ctx,
                                    pair_ctx,
                                    singles_ctx,
                                    q_indices,
                                    out,
                                    max_ovs,
                                ),
                                6 => Self::eval_swar_packed32_uniform_pairs_neon::<6>(
                                    tile_ctx,
                                    group_ctx,
                                    pair_ctx,
                                    singles_ctx,
                                    q_indices,
                                    out,
                                    max_ovs,
                                ),
                                7 => Self::eval_swar_packed32_uniform_pairs_neon::<7>(
                                    tile_ctx,
                                    group_ctx,
                                    pair_ctx,
                                    singles_ctx,
                                    q_indices,
                                    out,
                                    max_ovs,
                                ),
                                _ => Self::eval_swar_packed32_uniform_pairs_neon::<8>(
                                    tile_ctx,
                                    group_ctx,
                                    pair_ctx,
                                    singles_ctx,
                                    q_indices,
                                    out,
                                    max_ovs,
                                ),
                            }
                        }
                        &[]
                    } else {
                        &pairs
                    };
                    let half_bytes: usize = tile_bytes >> 1;
                    for &(planes_base, base_doc) in active_sub_tiles {
                        for &(slot_a, slot_b, s_off, s_len, ua_off, ua_len, ub_off, ub_len) in
                            rem_pairs
                        {
                            let q_idx_a: usize = q_indices[slot_a];
                            let cur_thr_a: u32 = eff_thrs[slot_a];
                            let len_a: usize = s_len + ua_len;
                            let active_a: bool = cur_thr_a <= (len_a as u32);
                            if slot_b != usize::MAX {
                                let q_idx_b: usize = q_indices[slot_b];
                                let cur_thr_b: u32 = eff_thrs[slot_b];
                                let len_b: usize = s_len + ub_len;
                                let active_b: bool = cur_thr_b <= (len_b as u32);
                                if active_a
                                    && active_b
                                    && s_len <= 31
                                    && q_prune_cache[slot_a].1 == 0
                                    && q_prune_cache[slot_b].1 == 0
                                {
                                    let shared_slice: &[u16] = &pair_bits[s_off..s_off + s_len];
                                    let ua_slice: &[u16] = &pair_bits[ua_off..ua_off + ua_len];
                                    let ub_slice: &[u16] = &pair_bits[ub_off..ub_off + ub_len];
                                    // SAFETY: NEON is baseline on little-endian aarch64 and `q_idx_a != q_idx_b` guarantees disjoint hit vectors.
                                    unsafe {
                                        let out_ptr: *mut Vec<BitOverlap> = out.as_mut_ptr();
                                        let max_ptr: *mut u32 = max_ovs.as_mut_ptr();
                                        let hits_a: &mut Vec<BitOverlap> =
                                            &mut *out_ptr.add(q_idx_a);
                                        let hits_b: &mut Vec<BitOverlap> =
                                            &mut *out_ptr.add(q_idx_b);
                                        let max_a: &mut u32 = &mut *max_ptr.add(slot_a);
                                        let max_b: &mut u32 = &mut *max_ptr.add(slot_b);
                                        Self::eval_swar_2q_pair5_packed32_u16_neon(
                                            (planes_base, half_bytes),
                                            (base_doc, cap),
                                            (shared_slice, ua_slice, ub_slice),
                                            (
                                                (cur_thr_a, &q_masks_cache[slot_a]),
                                                (cur_thr_b, &q_masks_cache[slot_b]),
                                            ),
                                            (hits_a, max_a),
                                            (hits_b, max_b),
                                        );
                                    }
                                    continue;
                                }
                                for (slot_idx, q_idx) in [(slot_a, q_idx_a), (slot_b, q_idx_b)] {
                                    let (r_start, r_end): (usize, usize) = q_ranges[slot_idx];
                                    let q_offs: &[u16] = &q_flat[r_start..r_end];
                                    let cur_thr: u32 = eff_thrs[slot_idx];
                                    if cur_thr > (q_offs.len() as u32) {
                                        continue;
                                    }
                                    // SAFETY: NEON is baseline on little-endian aarch64 and all plane indices stay in bounds.
                                    unsafe {
                                        Self::eval_swar_single_packed32_u16_neon(
                                            (planes_base, half_bytes),
                                            (base_doc, cap),
                                            q_offs,
                                            (cur_thr, &q_masks_cache[slot_idx]),
                                            q_prune_cache[slot_idx],
                                            &mut out[q_idx],
                                            &mut max_ovs[slot_idx],
                                        );
                                    }
                                }
                                continue;
                            }
                            if !active_a {
                                continue;
                            }
                            let (r_start, r_end): (usize, usize) = q_ranges[slot_a];
                            let q_offs: &[u16] = &q_flat[r_start..r_end];
                            // SAFETY: NEON is baseline on little-endian aarch64 and all plane indices stay in bounds.
                            unsafe {
                                Self::eval_swar_single_packed32_u16_neon(
                                    (planes_base, half_bytes),
                                    (base_doc, cap),
                                    q_offs,
                                    (cur_thr_a, &q_masks_cache[slot_a]),
                                    q_prune_cache[slot_a],
                                    &mut out[q_idx_a],
                                    &mut max_ovs[slot_a],
                                );
                            }
                        }
                    }
                    if let Some(k) = top_k {
                        let raise_floor: usize = if uniform_fast_thr != 0 {
                            k.saturating_mul(8)
                        } else {
                            k
                        };
                        for (slot_idx, &q_idx) in q_indices.iter().enumerate() {
                            if out[q_idx].len() >= raise_floor {
                                let cur_thr: u32 = eff_thrs[slot_idx];
                                let new_thr: u32 = Self::raise_top_k_threshold(
                                    &out[q_idx],
                                    k,
                                    cur_thr,
                                    max_ovs[slot_idx],
                                );
                                if new_thr != cur_thr {
                                    if q_masks_cache.is_empty() {
                                        q_masks_cache.reserve(q_indices.len());
                                        q_prune_cache.reserve(q_indices.len());
                                        for (s_i, _) in q_indices.iter().enumerate() {
                                            let (rs_i, re_i): (usize, usize) = q_ranges[s_i];
                                            let t_i: u32 = eff_thrs[s_i];
                                            q_masks_cache.push(Self::make_fast_masks(t_i));
                                            q_prune_cache
                                                .push(Self::compute_prune_plan(re_i - rs_i, t_i));
                                        }
                                    }
                                    let (r_start, r_end): (usize, usize) = q_ranges[slot_idx];
                                    eff_thrs[slot_idx] = new_thr;
                                    q_masks_cache[slot_idx] = Self::make_fast_masks(new_thr);
                                    q_prune_cache[slot_idx] =
                                        Self::compute_prune_plan(r_end - r_start, new_thr);
                                    uniform_fast_thr = 0;
                                }
                            }
                        }
                    }
                    tile_idx += sub_count;
                }
                let covered_neon: usize = tiles_256 * 2;
                if covered_neon < neon_chunks {
                    if q_masks_cache.is_empty() {
                        q_masks_cache.reserve(q_indices.len());
                        q_prune_cache.reserve(q_indices.len());
                        for (s_i, _) in q_indices.iter().enumerate() {
                            let (rs_i, re_i): (usize, usize) = q_ranges[s_i];
                            let t_i: u32 = eff_thrs[s_i];
                            q_masks_cache.push(Self::make_fast_masks(t_i));
                            q_prune_cache.push(Self::compute_prune_plan(re_i - rs_i, t_i));
                        }
                    }
                    for (slot_idx, &q_idx) in q_indices.iter().enumerate() {
                        let q_bits: &[u16] = queries[q_idx].get_bits().as_slice();
                        let cur_thr: u32 = eff_thrs[slot_idx];
                        if cur_thr > (q_bits.len() as u32) {
                            continue;
                        }
                        // SAFETY: NEON is baseline on little-endian aarch64 and `neon_chunks * 4 <= wpp`.
                        unsafe {
                            Self::eval_swar_fast_neon(
                                self,
                                (covered_neon, neon_chunks),
                                q_bits,
                                &q_masks_cache[slot_idx],
                                q_prune_cache[slot_idx],
                                &mut out[q_idx],
                                &mut max_ovs[slot_idx],
                            );
                        }
                    }
                }
                return neon_chunks * 2;
            }
            let src_ptr: *const u32 = self.get_words().as_ptr();
            let (active_planes, q_remapped, q_ranges): (Vec<u16>, Vec<u16>, Vec<(usize, usize)>) =
                self.build_packed_query_remap(queries, q_indices);
            let active_count: usize = active_planes.len();
            let max_tile_words: usize = tile_blocks * 4;
            let needed_words: usize = active_count * max_tile_words;
            let mut q_masks_cache: Vec<[u64; 6]> = Vec::with_capacity(q_indices.len());
            let mut q_prune_cache: Vec<(usize, u32)> = Vec::with_capacity(q_indices.len());
            for (slot_idx, _) in q_indices.iter().enumerate() {
                let (r_start, r_end): (usize, usize) = q_ranges[slot_idx];
                let cur_thr: u32 = eff_thrs[slot_idx];
                q_masks_cache.push(Self::make_fast_masks(cur_thr));
                q_prune_cache.push(Self::compute_prune_plan(r_end - r_start, cur_thr));
            }
            THREAD_SWAR_PACK_BUF.with(|cell: &RefCell<Vec<u32>>| {
                let mut pack_guard: RefMut<'_, Vec<u32>> = cell.borrow_mut();
                if pack_guard.len() < needed_words {
                    pack_guard.resize(needed_words, 0);
                }
                let base_ptr: *mut u32 = pack_guard.as_mut_ptr();
                let mut tile_start: usize = 0;
                while tile_start < neon_chunks {
                    let tile_end: usize = (tile_start + tile_blocks).min(neon_chunks);
                    let tile_words: usize = (tile_end - tile_start) * 4;
                    let word_start: usize = tile_start * 4;
                    for (compact_idx, &bit) in active_planes.iter().enumerate() {
                        // SAFETY: `bit < planes` and `word_start + tile_words <= wpp`; `base_ptr` holds `active_count * max_tile_words` words.
                        unsafe {
                            copy_nonoverlapping(
                                src_ptr.add(usize::from(bit) * wpp + word_start),
                                base_ptr.add(compact_idx * tile_words),
                                tile_words,
                            );
                        }
                    }
                    for (slot_idx, &q_idx) in q_indices.iter().enumerate() {
                        let (r_start, r_end): (usize, usize) = q_ranges[slot_idx];
                        let q_bits: &[u16] = &q_remapped[r_start..r_end];
                        let cur_thr: u32 = eff_thrs[slot_idx];
                        if cur_thr > (q_bits.len() as u32) {
                            continue;
                        }
                        let prev_len: usize = out[q_idx].len();
                        // SAFETY: NEON is baseline on little-endian aarch64 and all remapped bits are `< active_count`.
                        unsafe {
                            Self::eval_swar_fast_neon_raw(
                                (base_ptr, tile_words, tile_start),
                                (tile_start, tile_end, cap),
                                q_bits,
                                &q_masks_cache[slot_idx],
                                q_prune_cache[slot_idx],
                                &mut out[q_idx],
                                &mut max_ovs[slot_idx],
                            );
                        }
                        if let Some(k) = top_k
                            && out[q_idx].len() > prev_len
                        {
                            let new_thr: u32 = Self::raise_top_k_threshold(
                                &out[q_idx],
                                k,
                                cur_thr,
                                max_ovs[slot_idx],
                            );
                            if new_thr != cur_thr {
                                eff_thrs[slot_idx] = new_thr;
                                q_masks_cache[slot_idx] = Self::make_fast_masks(new_thr);
                                q_prune_cache[slot_idx] =
                                    Self::compute_prune_plan(q_bits.len(), new_thr);
                            }
                        }
                    }
                    tile_start = tile_end;
                }
            });
            return neon_chunks * 2;
        }
        let mut shared_buf: Vec<[u16; 64]> = Vec::new();
        let mut unique_buf: Vec<[u16; 64]> = Vec::new();
        let mut unique_lens: Vec<u8> = Vec::new();
        let mut plan: Vec<(usize, usize, usize, usize)> = Vec::new();
        self.build_swar_shared_plan(
            queries,
            q_indices,
            &mut shared_buf,
            &mut unique_buf,
            &mut unique_lens,
            &mut plan,
        );
        let mut tile_start: usize = 0;
        while tile_start < neon_chunks {
            let tile_end: usize = (tile_start + tile_blocks).min(neon_chunks);
            for &(slot_idx, cnt, s_slot, s_len) in &plan {
                if cnt == 1 {
                    let q_idx: usize = q_indices[slot_idx];
                    let q_bits: &[u16] = queries[q_idx].get_bits().as_slice();
                    let cur_thr: u32 = eff_thrs[slot_idx];
                    if cur_thr > (q_bits.len() as u32) {
                        continue;
                    }
                    let q_masks: [u64; 6] = Self::make_fast_masks(cur_thr);
                    let prune_plan: (usize, u32) = Self::compute_prune_plan(q_bits.len(), cur_thr);
                    let prev_len: usize = out[q_idx].len();
                    // SAFETY: NEON is baseline on little-endian aarch64 and `tile_end * 4 <= wpp`.
                    unsafe {
                        Self::eval_swar_fast_neon(
                            self,
                            (tile_start, tile_end),
                            q_bits,
                            &q_masks,
                            prune_plan,
                            &mut out[q_idx],
                            &mut max_ovs[slot_idx],
                        );
                    }
                    if let Some(k) = top_k
                        && out[q_idx].len() > prev_len
                    {
                        eff_thrs[slot_idx] =
                            Self::raise_top_k_threshold(&out[q_idx], k, cur_thr, max_ovs[slot_idx]);
                    }
                } else {
                    let shared: &[u16] = &shared_buf[s_slot][..s_len];
                    // SAFETY: NEON is baseline on little-endian aarch64 and `tile_end * 4 <= wpp`.
                    unsafe {
                        Self::eval_swar_fast_neon_shared(
                            self,
                            (tile_start, tile_end),
                            (
                                shared,
                                unique_buf[slot_idx..].as_ptr(),
                                &unique_lens[slot_idx..slot_idx + cnt],
                            ),
                            &q_indices[slot_idx..slot_idx + cnt],
                            masks,
                            out,
                            &mut max_ovs[slot_idx..slot_idx + cnt],
                        );
                    }
                }
            }
            tile_start = tile_end;
        }
        neon_chunks * 2
    }
}
