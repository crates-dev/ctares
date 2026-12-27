use super::*;

/// Key preparation, signing, and constant-time verification for [`HmacSha256Key`].
impl HmacSha256Key {
    /// Precomputes the inner and outer SHA-256 midstates for `key`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Secret key bytes of arbitrary length.
    ///
    /// # Returns
    ///
    /// - `Self` - Reusable precomputed HMAC-SHA256 key.
    pub fn new(key: &[u8]) -> Self {
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(any(target_feature = "sha2", target_os = "macos"))]
        {
            let mut inner_state: [u32; 8] = [0u32; 8];
            let mut outer_state: [u32; 8] = [0u32; 8];
            // SAFETY: ARMv8 `sha2` is guaranteed on this target and both arrays hold 8 `u32` words.
            unsafe {
                let ((in_abcd, in_efgh), (out_abcd, out_efgh)): (
                    (uint32x4_t, uint32x4_t),
                    (uint32x4_t, uint32x4_t),
                ) = hmac_key_regs_aarch64(key, SHA256_K.as_ptr());
                vst1q_u32(inner_state.as_mut_ptr(), in_abcd);
                vst1q_u32(inner_state.as_mut_ptr().add(4), in_efgh);
                vst1q_u32(outer_state.as_mut_ptr(), out_abcd);
                vst1q_u32(outer_state.as_mut_ptr().add(4), out_efgh);
            }
            Self {
                inner_state,
                outer_state,
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
        {
            #[cfg(target_arch = "aarch64")]
            #[cfg(target_endian = "little")]
            #[cfg(not(debug_assertions))]
            if has_aarch64_sha2() {
                let mut inner_state: [u32; 8] = [0u32; 8];
                let mut outer_state: [u32; 8] = [0u32; 8];
                // SAFETY: Runtime detection confirmed ARMv8 `sha2` support.
                unsafe {
                    let ((in_abcd, in_efgh), (out_abcd, out_efgh)): (
                        (uint32x4_t, uint32x4_t),
                        (uint32x4_t, uint32x4_t),
                    ) = hmac_key_regs_aarch64(key, SHA256_K.as_ptr());
                    vst1q_u32(inner_state.as_mut_ptr(), in_abcd);
                    vst1q_u32(inner_state.as_mut_ptr().add(4), in_efgh);
                    vst1q_u32(outer_state.as_mut_ptr(), out_abcd);
                    vst1q_u32(outer_state.as_mut_ptr().add(4), out_efgh);
                }
                return Self {
                    inner_state,
                    outer_state,
                };
            }
            let mut block: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
            if key.len() > SHA256_BLOCK_LEN {
                let digest: [u8; SHA256_DIGEST_LEN] = Sha256::digest(key);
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
            Self {
                inner_state,
                outer_state,
            }
        }
    }

    /// Completes the outer HMAC-SHA256 block compression in a single 64-byte block.
    ///
    /// # Arguments
    ///
    /// - `&[u32; 8]` - Precomputed outer midstate vector.
    /// - `&[u8; SHA256_DIGEST_LEN]` - Inner 32-byte SHA-256 digest.
    ///
    /// # Returns
    ///
    /// - `[u8; SHA256_DIGEST_LEN]` - Final 32-byte HMAC-SHA256 authentication tag.
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
    #[inline(always)]
    fn finish_outer(
        outer_state: &[u32; 8],
        inner_digest: &[u8; SHA256_DIGEST_LEN],
    ) -> [u8; SHA256_DIGEST_LEN] {
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(any(target_feature = "sha2", target_os = "macos"))]
        {
            // SAFETY: ARMv8 `sha2` is guaranteed; `outer_state` has 8 words and `inner_digest` has 32 bytes.
            unsafe {
                let out_abcd: uint32x4_t = vld1q_u32(outer_state.as_ptr());
                let out_efgh: uint32x4_t = vld1q_u32(outer_state.as_ptr().add(4));
                let in_abcd: uint32x4_t =
                    vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(inner_digest.as_ptr())));
                let in_efgh: uint32x4_t =
                    vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(inner_digest.as_ptr().add(16))));
                hmac_finish_outer_regs_aarch64(
                    out_abcd,
                    out_efgh,
                    in_abcd,
                    in_efgh,
                    SHA256_K.as_ptr(),
                )
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
        {
            let mut outer_block: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
            outer_block[..SHA256_DIGEST_LEN].copy_from_slice(inner_digest);
            outer_block[SHA256_DIGEST_LEN..SHA256_BLOCK_LEN]
                .copy_from_slice(&SHA256_OUTER_PAD_TAIL);
            let mut state: [u32; 8] = *outer_state;
            sha256_compress(&mut state, &outer_block);
            sha256_state_to_bytes(&state)
        }
    }

    /// Computes the 32-byte HMAC-SHA256 authentication tag of `message`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Message payload bytes.
    ///
    /// # Returns
    ///
    /// - `[u8; SHA256_DIGEST_LEN]` - 32-byte authentication tag.
    #[inline]
    pub fn sign(&self, message: &[u8]) -> [u8; SHA256_DIGEST_LEN] {
        let Self {
            inner_state,
            outer_state,
        } = self;
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(any(target_feature = "sha2", target_os = "macos"))]
        {
            // SAFETY: ARMv8 `sha2` is guaranteed on this target.
            unsafe { hmac_sha256_sign_aarch64(inner_state, outer_state, message) }
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
        {
            #[cfg(target_arch = "aarch64")]
            #[cfg(target_endian = "little")]
            #[cfg(not(debug_assertions))]
            if has_aarch64_sha2() {
                // SAFETY: Runtime detection confirmed ARMv8 `sha2` support.
                return unsafe { hmac_sha256_sign_aarch64(inner_state, outer_state, message) };
            }
            #[cfg(all(target_arch = "x86_64", target_feature = "sha"))]
            {
                // SAFETY: Compile-time `sha` target feature implies `sse4.1` support.
                unsafe { hmac_sha256_sign_x86_sha(inner_state, outer_state, message) }
            }
            #[cfg(not(all(target_arch = "x86_64", target_feature = "sha")))]
            {
                #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
                if has_x86_sha() {
                    // SAFETY: Runtime detection confirmed `sha` support.
                    return unsafe { hmac_sha256_sign_x86_sha(inner_state, outer_state, message) };
                }
                let inner_digest: [u8; SHA256_DIGEST_LEN] =
                    sha256_oneshot_from_state(*inner_state, SHA256_BLOCK_LEN as u64, message);
                Self::finish_outer(outer_state, &inner_digest)
            }
        }
    }

    /// Computes two independent 32-byte HMAC-SHA256 authentication tags in parallel using dual-stream ARMv8 SHA-2 when available.
    ///
    /// # Arguments
    ///
    /// - `[&[u8]; 2]` - Pair of message payload slices.
    ///
    /// # Returns
    ///
    /// - `[[u8; SHA256_DIGEST_LEN]; 2]` - Corresponding pair of 32-byte authentication tags.
    #[inline]
    pub fn sign_batch_2(&self, messages: [&[u8]; 2]) -> [[u8; SHA256_DIGEST_LEN]; 2] {
        let Self {
            inner_state,
            outer_state,
        } = self;
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(any(target_feature = "sha2", target_os = "macos"))]
        {
            // SAFETY: ARMv8 `sha2` is guaranteed on this target.
            unsafe { hmac_sha256_sign_batch_2_aarch64(inner_state, outer_state, messages) }
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
        {
            #[cfg(target_arch = "aarch64")]
            #[cfg(target_endian = "little")]
            #[cfg(not(debug_assertions))]
            if has_aarch64_sha2() {
                // SAFETY: Runtime detection confirmed ARMv8 `sha2` support.
                return unsafe {
                    hmac_sha256_sign_batch_2_aarch64(inner_state, outer_state, messages)
                };
            }
            #[cfg(all(target_arch = "x86_64", target_feature = "sha"))]
            {
                return unsafe {
                    hmac_sha256_sign_batch_2_x86_sha(inner_state, outer_state, messages)
                };
            }
            #[cfg(not(all(target_arch = "x86_64", target_feature = "sha")))]
            {
                #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
                if has_x86_sha() {
                    return unsafe {
                        hmac_sha256_sign_batch_2_x86_sha(inner_state, outer_state, messages)
                    };
                }
                let _: (&[u32; 8], &[u32; 8]) = (inner_state, outer_state);
                [self.sign(messages[0]), self.sign(messages[1])]
            }
        }
    }

    /// Computes four independent 32-byte HMAC-SHA256 authentication tags in parallel using 4-way ARMv8 SHA-2 or dual-stream x86_64 SHA-NI.
    ///
    /// # Arguments
    ///
    /// - `[&[u8]; 4]` - Quad of message payload slices.
    ///
    /// # Returns
    ///
    /// - `[[u8; SHA256_DIGEST_LEN]; 4]` - Corresponding four 32-byte authentication tags.
    #[inline]
    pub fn sign_batch_4(&self, messages: [&[u8]; 4]) -> [[u8; SHA256_DIGEST_LEN]; 4] {
        let Self {
            inner_state,
            outer_state,
        } = self;
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(any(target_feature = "sha2", target_os = "macos"))]
        {
            // SAFETY: ARMv8 `sha2` is guaranteed on this target.
            unsafe { hmac_sha256_sign_batch_4_aarch64(inner_state, outer_state, messages) }
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
        {
            #[cfg(target_arch = "aarch64")]
            #[cfg(target_endian = "little")]
            #[cfg(not(debug_assertions))]
            if has_aarch64_sha2() {
                // SAFETY: Runtime detection confirmed ARMv8 `sha2` support.
                return unsafe {
                    hmac_sha256_sign_batch_4_aarch64(inner_state, outer_state, messages)
                };
            }
            let _: (&[u32; 8], &[u32; 8]) = (inner_state, outer_state);
            let [t0, t1]: [[u8; SHA256_DIGEST_LEN]; 2] =
                self.sign_batch_2([messages[0], messages[1]]);
            let [t2, t3]: [[u8; SHA256_DIGEST_LEN]; 2] =
                self.sign_batch_2([messages[2], messages[3]]);
            [t0, t1, t2, t3]
        }
    }

    /// Computes 32-byte HMAC-SHA256 authentication tags for an arbitrary slice of messages into reusable `out`.
    ///
    /// # Arguments
    ///
    /// - `&[&[u8]]` - Slice of message payload slices.
    /// - `&mut Vec<[u8; SHA256_DIGEST_LEN]>` - Reusable output buffer cleared and populated in input order.
    #[inline]
    pub fn sign_batch_into(&self, messages: &[&[u8]], out: &mut Vec<[u8; SHA256_DIGEST_LEN]>) {
        out.clear();
        let len: usize = messages.len();
        if len == 0 {
            return;
        }
        out.reserve(len);
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(any(target_feature = "sha2", target_os = "macos"))]
        {
            let Self {
                inner_state,
                outer_state,
            } = self;
            // SAFETY: ARMv8 `sha2` is guaranteed on this target and `out` has capacity `>= len`.
            unsafe {
                hmac_sha256_sign_batch_into_aarch64(inner_state, outer_state, messages, out);
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
        {
            #[cfg(target_arch = "aarch64")]
            #[cfg(target_endian = "little")]
            #[cfg(not(debug_assertions))]
            if has_aarch64_sha2() {
                let Self {
                    inner_state,
                    outer_state,
                } = self;
                // SAFETY: Runtime detection confirmed ARMv8 `sha2` support.
                unsafe {
                    hmac_sha256_sign_batch_into_aarch64(inner_state, outer_state, messages, out);
                }
                return;
            }
            #[cfg(target_arch = "x86_64")]
            #[cfg(target_feature = "sha")]
            {
                let Self {
                    inner_state,
                    outer_state,
                } = self;
                // SAFETY: Compile-time `sha` feature guarantees SHA-NI and SSE4.1 support.
                unsafe {
                    hmac_sha256_sign_batch_into_x86_sha(inner_state, outer_state, messages, out);
                }
                return;
            }
            #[cfg(target_arch = "x86_64")]
            #[cfg(not(target_feature = "sha"))]
            #[cfg(not(debug_assertions))]
            if has_x86_sha() {
                let Self {
                    inner_state,
                    outer_state,
                } = self;
                // SAFETY: Runtime detection confirmed SHA-NI and SSE4.1 support.
                unsafe {
                    hmac_sha256_sign_batch_into_x86_sha(inner_state, outer_state, messages, out);
                }
                return;
            }
            #[cfg(not(all(target_arch = "x86_64", target_feature = "sha")))]
            {
                let mut i: usize = 0;
                #[cfg(target_arch = "x86_64")]
                #[cfg(any(target_feature = "avx512f", not(debug_assertions)))]
                {
                    let use_avx512f: bool = {
                        #[cfg(target_feature = "avx512f")]
                        {
                            true
                        }
                        #[cfg(not(target_feature = "avx512f"))]
                        {
                            has_x86_avx512f()
                        }
                    };
                    if use_avx512f {
                        let Self {
                            inner_state,
                            outer_state,
                        } = self;
                        while i + 16 <= len {
                            let hex_batch: [[u8; SHA256_DIGEST_LEN]; 16] = unsafe {
                                hmac_sha256_sign_batch_16_avx512(
                                    inner_state,
                                    outer_state,
                                    [
                                        messages[i],
                                        messages[i + 1],
                                        messages[i + 2],
                                        messages[i + 3],
                                        messages[i + 4],
                                        messages[i + 5],
                                        messages[i + 6],
                                        messages[i + 7],
                                        messages[i + 8],
                                        messages[i + 9],
                                        messages[i + 10],
                                        messages[i + 11],
                                        messages[i + 12],
                                        messages[i + 13],
                                        messages[i + 14],
                                        messages[i + 15],
                                    ],
                                )
                            };
                            out.extend_from_slice(&hex_batch);
                            i += 16;
                        }
                    }
                }
                #[cfg(target_arch = "x86_64")]
                #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
                {
                    let use_avx2: bool = {
                        #[cfg(target_feature = "avx2")]
                        {
                            true
                        }
                        #[cfg(not(target_feature = "avx2"))]
                        {
                            has_x86_avx2()
                        }
                    };
                    if use_avx2 {
                        let Self {
                            inner_state,
                            outer_state,
                        } = self;
                        while i + 8 <= len {
                            let oct: [[u8; SHA256_DIGEST_LEN]; 8] = unsafe {
                                hmac_sha256_sign_batch_8_avx2(
                                    inner_state,
                                    outer_state,
                                    [
                                        messages[i],
                                        messages[i + 1],
                                        messages[i + 2],
                                        messages[i + 3],
                                        messages[i + 4],
                                        messages[i + 5],
                                        messages[i + 6],
                                        messages[i + 7],
                                    ],
                                )
                            };
                            out.extend_from_slice(&oct);
                            i += 8;
                        }
                    }
                }
                while i + 4 <= len {
                    let quad: [[u8; SHA256_DIGEST_LEN]; 4] = self.sign_batch_4([
                        messages[i],
                        messages[i + 1],
                        messages[i + 2],
                        messages[i + 3],
                    ]);
                    out.extend_from_slice(&quad);
                    i += 4;
                }
                if i + 2 <= len {
                    let pair: [[u8; SHA256_DIGEST_LEN]; 2] =
                        self.sign_batch_2([messages[i], messages[i + 1]]);
                    out.extend_from_slice(&pair);
                    i += 2;
                }
                if i < len {
                    out.push(self.sign(messages[i]));
                }
            }
        }
    }

    /// Verifies an arbitrary slice of `(message, expected_tag)` pairs in constant time into reusable `out`.
    ///
    /// Uses 4-way register-resident ARMv8 SHA-2 constant-time SIMD tag comparison when available,
    /// avoiding per-item stack stores and comparison call overhead.
    ///
    /// # Arguments
    ///
    /// - `&[(&[u8], &[u8])]` - Slice of `(message, expected_tag)` pairs to verify.
    /// - `&mut Vec<bool>` - Reusable output buffer cleared and populated with per-item verification results.
    #[inline]
    pub fn verify_batch_into(&self, items: &[(&[u8], &[u8])], out: &mut Vec<bool>) {
        out.clear();
        let len: usize = items.len();
        if len == 0 {
            return;
        }
        out.reserve(len);
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(any(target_feature = "sha2", target_os = "macos"))]
        {
            let Self {
                inner_state,
                outer_state,
            } = self;
            // SAFETY: ARMv8 `sha2` is guaranteed on this target and `out` has capacity `>= len`.
            unsafe {
                hmac_sha256_verify_batch_into_aarch64(inner_state, outer_state, items, out);
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
        {
            #[cfg(target_arch = "aarch64")]
            #[cfg(target_endian = "little")]
            #[cfg(not(debug_assertions))]
            if has_aarch64_sha2() {
                let Self {
                    inner_state,
                    outer_state,
                } = self;
                // SAFETY: Runtime detection confirmed ARMv8 `sha2` support.
                unsafe {
                    hmac_sha256_verify_batch_into_aarch64(inner_state, outer_state, items, out);
                }
                return;
            }
            #[cfg(target_arch = "x86_64")]
            #[cfg(target_feature = "sha")]
            {
                let Self {
                    inner_state,
                    outer_state,
                } = self;
                // SAFETY: Compile-time `sha` feature guarantees SHA-NI and SSE4.1 support.
                unsafe {
                    hmac_sha256_verify_batch_into_x86_sha(inner_state, outer_state, items, out);
                }
                return;
            }
            #[cfg(target_arch = "x86_64")]
            #[cfg(not(target_feature = "sha"))]
            #[cfg(not(debug_assertions))]
            if has_x86_sha() {
                let Self {
                    inner_state,
                    outer_state,
                } = self;
                // SAFETY: Runtime detection confirmed SHA-NI and SSE4.1 support.
                unsafe {
                    hmac_sha256_verify_batch_into_x86_sha(inner_state, outer_state, items, out);
                }
                return;
            }
            #[cfg(not(all(target_arch = "x86_64", target_feature = "sha")))]
            {
                let mut i: usize = 0;
                #[cfg(target_arch = "x86_64")]
                #[cfg(any(target_feature = "avx512f", not(debug_assertions)))]
                {
                    let use_avx512f: bool = {
                        #[cfg(target_feature = "avx512f")]
                        {
                            true
                        }
                        #[cfg(not(target_feature = "avx512f"))]
                        {
                            has_x86_avx512f()
                        }
                    };
                    if use_avx512f {
                        let Self {
                            inner_state,
                            outer_state,
                        } = self;
                        while i + 16 <= len {
                            let hex_batch: [[u8; SHA256_DIGEST_LEN]; 16] = unsafe {
                                hmac_sha256_sign_batch_16_avx512(
                                    inner_state,
                                    outer_state,
                                    [
                                        items[i].0,
                                        items[i + 1].0,
                                        items[i + 2].0,
                                        items[i + 3].0,
                                        items[i + 4].0,
                                        items[i + 5].0,
                                        items[i + 6].0,
                                        items[i + 7].0,
                                        items[i + 8].0,
                                        items[i + 9].0,
                                        items[i + 10].0,
                                        items[i + 11].0,
                                        items[i + 12].0,
                                        items[i + 13].0,
                                        items[i + 14].0,
                                        items[i + 15].0,
                                    ],
                                )
                            };
                            let mut lane: usize = 0;
                            while lane < 16 {
                                out.push(Sha256::constant_time_eq(
                                    &hex_batch[lane],
                                    items[i + lane].1,
                                ));
                                lane += 1;
                            }
                            i += 16;
                        }
                    }
                }
                #[cfg(target_arch = "x86_64")]
                #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
                {
                    let use_avx2: bool = {
                        #[cfg(target_feature = "avx2")]
                        {
                            true
                        }
                        #[cfg(not(target_feature = "avx2"))]
                        {
                            has_x86_avx2()
                        }
                    };
                    if use_avx2 {
                        let Self {
                            inner_state,
                            outer_state,
                        } = self;
                        while i + 8 <= len {
                            let oct: [[u8; SHA256_DIGEST_LEN]; 8] = unsafe {
                                hmac_sha256_sign_batch_8_avx2(
                                    inner_state,
                                    outer_state,
                                    [
                                        items[i].0,
                                        items[i + 1].0,
                                        items[i + 2].0,
                                        items[i + 3].0,
                                        items[i + 4].0,
                                        items[i + 5].0,
                                        items[i + 6].0,
                                        items[i + 7].0,
                                    ],
                                )
                            };
                            let mut lane: usize = 0;
                            while lane < 8 {
                                out.push(Sha256::constant_time_eq(&oct[lane], items[i + lane].1));
                                lane += 1;
                            }
                            i += 8;
                        }
                    }
                }
                while i + 2 <= len {
                    let pair: [[u8; SHA256_DIGEST_LEN]; 2] =
                        self.sign_batch_2([items[i].0, items[i + 1].0]);
                    out.push(Sha256::constant_time_eq(&pair[0], items[i].1));
                    out.push(Sha256::constant_time_eq(&pair[1], items[i + 1].1));
                    i += 2;
                }
                if i < len {
                    out.push(self.verify(items[i].0, items[i].1));
                }
            }
        }
    }

    /// Computes the 32-byte HMAC-SHA256 tag over multiple disjoint byte slices without concatenating.
    ///
    /// # Arguments
    ///
    /// - `&[&[u8]]` - Ordered slices forming the signed message.
    ///
    /// # Returns
    ///
    /// - `[u8; SHA256_DIGEST_LEN]` - 32-byte authentication tag.
    #[inline]
    pub fn sign_parts(&self, parts: &[&[u8]]) -> [u8; SHA256_DIGEST_LEN] {
        if parts.len() == 1 {
            return self.sign(parts[0]);
        }
        let mut total_len: usize = 0;
        let mut overflow: bool = false;
        for part in parts {
            match total_len.checked_add(part.len()) {
                Some(next) if next <= 256 => total_len = next,
                _ => {
                    overflow = true;
                    break;
                }
            }
        }
        if !overflow {
            let mut stack_buf: [MaybeUninit<u8>; 256] = [MaybeUninit::uninit(); 256];
            let base: *mut u8 = stack_buf.as_mut_ptr().cast::<u8>();
            let mut off: usize = 0;
            for part in parts {
                let n: usize = part.len();
                unsafe {
                    copy_nonoverlapping(part.as_ptr(), base.add(off), n);
                }
                off += n;
            }
            let joined: &[u8] = unsafe { slice::from_raw_parts(base.cast_const(), total_len) };
            return self.sign(joined);
        }
        let Self {
            inner_state,
            outer_state,
        } = self;
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(any(target_feature = "sha2", target_os = "macos"))]
        {
            unsafe { hmac_sha256_sign_parts_aarch64(inner_state, outer_state, parts) }
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
        {
            #[cfg(target_arch = "aarch64")]
            #[cfg(target_endian = "little")]
            #[cfg(not(debug_assertions))]
            if has_aarch64_sha2() {
                return unsafe { hmac_sha256_sign_parts_aarch64(inner_state, outer_state, parts) };
            }
            let mut inner: Sha256 = Sha256::from_midstate(*inner_state, SHA256_BLOCK_LEN as u64);
            for part in parts {
                inner.update(part);
            }
            let inner_digest: [u8; SHA256_DIGEST_LEN] = inner.finalize();
            Self::finish_outer(outer_state, &inner_digest)
        }
    }

    /// Computes the HMAC-SHA256 tag of `message` and writes its 64-char lowercase hex encoding into `out`.
    ///
    /// Clears `out` and reuses its heap capacity for zero-allocation formatting.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Message bytes.
    /// - `&mut String` - Reusable destination buffer cleared before writing.
    #[inline]
    pub fn sign_hex_into(&self, message: &[u8], out: &mut String) {
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(any(target_feature = "sha2", target_os = "macos"))]
        {
            let Self {
                inner_state,
                outer_state,
            } = self;
            out.clear();
            let buf: &mut Vec<u8> = unsafe { out.as_mut_vec() };
            if buf.capacity() < SHA256_DIGEST_LEN * 2 {
                buf.reserve_exact(SHA256_DIGEST_LEN * 2);
            }
            unsafe {
                hmac_sha256_sign_hex_aarch64(inner_state, outer_state, message, buf.as_mut_ptr());
                buf.set_len(SHA256_DIGEST_LEN * 2);
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
        {
            let tag: [u8; SHA256_DIGEST_LEN] = self.sign(message);
            Sha256::hex_encode_into(&tag, out);
        }
    }

    /// Writes the 43-char unpadded Base64URL HMAC-SHA256 tag of `message` directly into `dst` (requires `>= 64` writable bytes).
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Message bytes.
    /// - `*mut u8` - Destination pointer with at least 64 writable bytes.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) unsafe fn sign_base64url_raw_64(&self, message: &[u8], dst: *mut u8) {
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(any(target_feature = "sha2", target_os = "macos"))]
        {
            let Self {
                inner_state,
                outer_state,
            } = self;
            unsafe {
                hmac_sha256_sign_b64_aarch64(inner_state, outer_state, message, dst);
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
        {
            let tag: [u8; SHA256_DIGEST_LEN] = self.sign(message);
            unsafe {
                base64url_encode_32_raw(&tag, dst);
            }
        }
    }

    /// Creates an [`HmacSha256Key`] directly from precomputed inner and outer SHA-256 midstates.
    ///
    /// # Arguments
    ///
    /// - `[u32; 8]` - Precomputed inner SHA-256 midstate.
    /// - `[u32; 8]` - Precomputed outer SHA-256 midstate.
    ///
    /// # Returns
    ///
    /// - `Self` - Precomputed HMAC-SHA256 key.
    #[inline(always)]
    pub(crate) const fn from_midstates(inner_state: [u32; 8], outer_state: [u32; 8]) -> Self {
        Self {
            inner_state,
            outer_state,
        }
    }

    /// Computes the HMAC-SHA256 tag of `message` and writes its 43-char unpadded Base64URL encoding into `out`.
    ///
    /// Clears `out` and reuses its heap capacity for zero-allocation formatting.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Message bytes.
    /// - `&mut String` - Reusable destination buffer cleared before writing.
    #[inline]
    pub fn sign_base64url_into(&self, message: &[u8], out: &mut String) {
        out.clear();
        let buf: &mut Vec<u8> = unsafe { out.as_mut_vec() };
        if buf.capacity() < SHA256_BLOCK_LEN {
            buf.reserve_exact(SHA256_BLOCK_LEN);
        }
        unsafe {
            self.sign_base64url_raw_64(message, buf.as_mut_ptr());
            buf.set_len(43);
        }
    }

    /// Verifies `expected_tag` against `message` in constant time.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Message bytes.
    /// - `&[u8]` - Candidate tag bytes.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` iff `expected_tag` matches the computed 32-byte HMAC.
    #[inline]
    pub fn verify(&self, message: &[u8], expected_tag: &[u8]) -> bool {
        let computed: [u8; SHA256_DIGEST_LEN] = self.sign(message);
        Sha256::constant_time_eq(&computed, expected_tag)
    }

    /// Verifies `expected_tag` against `message` across any key in `keys` using shared-schedule SIMD when available.
    ///
    /// # Arguments
    ///
    /// - `&[Self]` - Candidate precomputed signing keys.
    /// - `&[u8]` - Message bytes.
    /// - `&[u8; SHA256_DIGEST_LEN]` - Expected 32-byte authentication tag.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` iff any key in `keys` authenticates `(message, expected_tag)`.
    #[inline]
    pub(crate) fn verify_any_keys(
        keys: &[Self],
        message: &[u8],
        expected_tag: &[u8; SHA256_DIGEST_LEN],
    ) -> bool {
        if keys.is_empty() {
            return false;
        }
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(any(target_feature = "sha2", target_os = "macos"))]
        {
            // SAFETY: ARMv8 `sha2` is guaranteed on this target.
            unsafe { hmac_sha256_verify_any_keys_aarch64(keys, message, expected_tag) }
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
        {
            keys.iter()
                .any(|candidate: &Self| candidate.verify(message, expected_tag))
        }
    }

    /// Computes a one-shot RFC 2104 / RFC 4231 HMAC-SHA256 tag.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Secret key bytes.
    /// - `&[u8]` - Message bytes.
    ///
    /// # Returns
    ///
    /// - `[u8; SHA256_DIGEST_LEN]` - 32-byte HMAC-SHA256 authentication tag.
    #[inline]
    pub fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; SHA256_DIGEST_LEN] {
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(any(target_feature = "sha2", target_os = "macos"))]
        {
            // SAFETY: ARMv8 `sha2` is guaranteed on this target.
            unsafe { hmac_sha256_oneshot_aarch64(key, message) }
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
        {
            #[cfg(target_arch = "aarch64")]
            #[cfg(target_endian = "little")]
            #[cfg(not(debug_assertions))]
            if has_aarch64_sha2() {
                // SAFETY: Runtime detection confirmed ARMv8 `sha2` support.
                return unsafe { hmac_sha256_oneshot_aarch64(key, message) };
            }
            Self::new(key).sign(message)
        }
    }
}

/// Incremental streaming HMAC-SHA256 operations for [`HmacSha256`].
impl HmacSha256 {
    /// Creates a streaming HMAC-SHA256 instance from raw secret `key` bytes.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Secret key bytes.
    ///
    /// # Returns
    ///
    /// - `Self` - Streaming HMAC-SHA256 state.
    pub fn new(key: &[u8]) -> Self {
        let prepared: HmacSha256Key = HmacSha256Key::new(key);
        Self::from_key(&prepared)
    }

    /// Creates a streaming HMAC-SHA256 instance from a precomputed [`HmacSha256Key`].
    ///
    /// # Arguments
    ///
    /// - `&HmacSha256Key` - Precomputed inner/outer midstate key.
    ///
    /// # Returns
    ///
    /// - `Self` - Streaming HMAC-SHA256 state.
    #[inline]
    pub fn from_key(key: &HmacSha256Key) -> Self {
        let HmacSha256Key {
            inner_state,
            outer_state,
        } = key;
        Self {
            inner: Sha256::from_midstate(*inner_state, SHA256_BLOCK_LEN as u64),
            outer_state: *outer_state,
        }
    }

    /// Feeds additional message bytes into the streaming HMAC state.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Next message chunk.
    #[inline]
    pub fn update(&mut self, data: &[u8]) {
        let Self { inner, .. } = self;
        inner.update(data);
    }

    /// Finalizes the streaming HMAC and returns the 32-byte authentication tag.
    ///
    /// # Returns
    ///
    /// - `[u8; SHA256_DIGEST_LEN]` - 32-byte HMAC-SHA256 tag.
    #[inline]
    pub fn finalize(self) -> [u8; SHA256_DIGEST_LEN] {
        let Self { inner, outer_state } = self;
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(any(target_feature = "sha2", target_os = "macos"))]
        {
            let Sha256 {
                state,
                buffer,
                buffer_len,
                total_bytes,
            } = inner;
            let prefix_bytes: u64 = total_bytes.wrapping_sub(buffer_len as u64);
            // SAFETY: ARMv8 `sha2` is guaranteed on this target and `buffer_len < SHA256_BLOCK_LEN`.
            unsafe {
                hmac_finalize_stream_aarch64(
                    &state,
                    &outer_state,
                    prefix_bytes,
                    &buffer[..buffer_len],
                )
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
        {
            #[cfg(target_arch = "aarch64")]
            #[cfg(target_endian = "little")]
            #[cfg(not(debug_assertions))]
            if has_aarch64_sha2() {
                let Sha256 {
                    state,
                    buffer,
                    buffer_len,
                    total_bytes,
                } = inner;
                let prefix_bytes: u64 = total_bytes.wrapping_sub(buffer_len as u64);
                // SAFETY: Runtime detection confirmed ARMv8 `sha2` support.
                return unsafe {
                    hmac_finalize_stream_aarch64(
                        &state,
                        &outer_state,
                        prefix_bytes,
                        &buffer[..buffer_len],
                    )
                };
            }
            let inner_digest: [u8; SHA256_DIGEST_LEN] = inner.finalize();
            HmacSha256Key::finish_outer(&outer_state, &inner_digest)
        }
    }

    /// Finalizes the streaming HMAC and compares it against `expected_tag` in constant time.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Candidate authentication tag bytes.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` iff `expected_tag` equals the finalized 32-byte tag.
    #[inline]
    pub fn verify(self, expected_tag: &[u8]) -> bool {
        let computed: [u8; SHA256_DIGEST_LEN] = self.finalize();
        Sha256::constant_time_eq(&computed, expected_tag)
    }
}
