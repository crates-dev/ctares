use super::*;

/// Core accessors and zero-allocation hex codecs for [`UuidV7`].
impl UuidV7 {
    /// Wraps a raw 128-bit integer as a [`UuidV7`].
    ///
    /// # Arguments
    ///
    /// - `u128` - Raw 128-bit UUID value.
    ///
    /// # Returns
    ///
    /// - `Self` - Typed UUIDv7 wrapper.
    #[inline(always)]
    pub const fn from_u128(raw: u128) -> Self {
        Self { raw }
    }

    /// Returns the raw 128-bit integer value.
    ///
    /// # Returns
    ///
    /// - `u128` - Underlying 128-bit value.
    #[inline(always)]
    pub const fn as_u128(self) -> u128 {
        let Self { raw } = self;
        raw
    }

    /// Returns the 16-byte big-endian representation.
    ///
    /// # Returns
    ///
    /// - `[u8; 16]` - Big-endian UUID bytes.
    #[inline(always)]
    pub const fn to_bytes(self) -> [u8; 16] {
        self.as_u128().to_be_bytes()
    }

    /// Reconstructs a [`UuidV7`] from a 16-byte big-endian byte array.
    ///
    /// # Arguments
    ///
    /// - `[u8; 16]` - Big-endian UUID bytes.
    ///
    /// # Returns
    ///
    /// - `Self` - Reconstructed UUIDv7.
    #[inline(always)]
    pub const fn from_bytes(bytes: [u8; 16]) -> Self {
        Self {
            raw: u128::from_be_bytes(bytes),
        }
    }

    /// Returns the embedded 48-bit Unix timestamp in milliseconds.
    ///
    /// # Returns
    ///
    /// - `u64` - Unix timestamp in milliseconds.
    #[inline(always)]
    pub const fn timestamp_ms(self) -> u64 {
        (self.as_u128() >> 80) as u64
    }

    /// Returns the 4-bit UUID version nibble (`7` for valid RFC 9562 UUIDv7).
    ///
    /// # Returns
    ///
    /// - `u8` - Version field (`0..=15`).
    #[inline(always)]
    pub const fn version(self) -> u8 {
        ((self.as_u128() >> 76) & 0x0f) as u8
    }

    /// Returns the 12-bit monotonic `rand_a` sequence counter.
    ///
    /// # Returns
    ///
    /// - `u16` - 12-bit sub-millisecond counter (`0..=4095`).
    #[inline(always)]
    pub const fn sequence(self) -> u16 {
        ((self.as_u128() >> 64) & 0x0fff) as u16
    }

    /// Encodes the UUIDv7 into a canonical 36-byte hyphenated lowercase ASCII stack buffer.
    ///
    /// # Returns
    ///
    /// - `[u8; UUID_STR_LEN]` - Canonical `xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx` bytes.
    #[inline(always)]
    pub const fn encode_stack(self) -> [u8; UUID_STR_LEN] {
        let b: [u8; 16] = self.to_bytes();
        let p0: [u8; 2] = HEX_LOWER_PAIRS[b[0] as usize];
        let p1: [u8; 2] = HEX_LOWER_PAIRS[b[1] as usize];
        let p2: [u8; 2] = HEX_LOWER_PAIRS[b[2] as usize];
        let p3: [u8; 2] = HEX_LOWER_PAIRS[b[3] as usize];
        let p4: [u8; 2] = HEX_LOWER_PAIRS[b[4] as usize];
        let p5: [u8; 2] = HEX_LOWER_PAIRS[b[5] as usize];
        let p6: [u8; 2] = HEX_LOWER_PAIRS[b[6] as usize];
        let p7: [u8; 2] = HEX_LOWER_PAIRS[b[7] as usize];
        let p8: [u8; 2] = HEX_LOWER_PAIRS[b[8] as usize];
        let p9: [u8; 2] = HEX_LOWER_PAIRS[b[9] as usize];
        let p10: [u8; 2] = HEX_LOWER_PAIRS[b[10] as usize];
        let p11: [u8; 2] = HEX_LOWER_PAIRS[b[11] as usize];
        let p12: [u8; 2] = HEX_LOWER_PAIRS[b[12] as usize];
        let p13: [u8; 2] = HEX_LOWER_PAIRS[b[13] as usize];
        let p14: [u8; 2] = HEX_LOWER_PAIRS[b[14] as usize];
        let p15: [u8; 2] = HEX_LOWER_PAIRS[b[15] as usize];
        [
            p0[0],
            p0[1],
            p1[0],
            p1[1],
            p2[0],
            p2[1],
            p3[0],
            p3[1],
            UUID_HYPHEN_BYTE,
            p4[0],
            p4[1],
            p5[0],
            p5[1],
            UUID_HYPHEN_BYTE,
            p6[0],
            p6[1],
            p7[0],
            p7[1],
            UUID_HYPHEN_BYTE,
            p8[0],
            p8[1],
            p9[0],
            p9[1],
            UUID_HYPHEN_BYTE,
            p10[0],
            p10[1],
            p11[0],
            p11[1],
            p12[0],
            p12[1],
            p13[0],
            p13[1],
            p14[0],
            p14[1],
            p15[0],
            p15[1],
        ]
    }

    /// Encodes the UUIDv7 into a 32-byte compact lowercase hexadecimal stack buffer without hyphens.
    ///
    /// # Returns
    ///
    /// - `[u8; 32]` - Compact 32-byte hexadecimal ASCII representation.
    #[inline(always)]
    pub const fn encode_compact_stack(self) -> [u8; 32] {
        let b: [u8; 16] = self.to_bytes();
        let p0: [u8; 2] = HEX_LOWER_PAIRS[b[0] as usize];
        let p1: [u8; 2] = HEX_LOWER_PAIRS[b[1] as usize];
        let p2: [u8; 2] = HEX_LOWER_PAIRS[b[2] as usize];
        let p3: [u8; 2] = HEX_LOWER_PAIRS[b[3] as usize];
        let p4: [u8; 2] = HEX_LOWER_PAIRS[b[4] as usize];
        let p5: [u8; 2] = HEX_LOWER_PAIRS[b[5] as usize];
        let p6: [u8; 2] = HEX_LOWER_PAIRS[b[6] as usize];
        let p7: [u8; 2] = HEX_LOWER_PAIRS[b[7] as usize];
        let p8: [u8; 2] = HEX_LOWER_PAIRS[b[8] as usize];
        let p9: [u8; 2] = HEX_LOWER_PAIRS[b[9] as usize];
        let p10: [u8; 2] = HEX_LOWER_PAIRS[b[10] as usize];
        let p11: [u8; 2] = HEX_LOWER_PAIRS[b[11] as usize];
        let p12: [u8; 2] = HEX_LOWER_PAIRS[b[12] as usize];
        let p13: [u8; 2] = HEX_LOWER_PAIRS[b[13] as usize];
        let p14: [u8; 2] = HEX_LOWER_PAIRS[b[14] as usize];
        let p15: [u8; 2] = HEX_LOWER_PAIRS[b[15] as usize];
        [
            p0[0], p0[1], p1[0], p1[1], p2[0], p2[1], p3[0], p3[1], p4[0], p4[1], p5[0], p5[1],
            p6[0], p6[1], p7[0], p7[1], p8[0], p8[1], p9[0], p9[1], p10[0], p10[1], p11[0], p11[1],
            p12[0], p12[1], p13[0], p13[1], p14[0], p14[1], p15[0], p15[1],
        ]
    }

    /// Encodes the UUIDv7 into a 36-byte ASCII buffer using ARM64 NEON table lookups.
    ///
    /// # Returns
    ///
    /// - `[u8; UUID_STR_LEN]` - Canonical hyphenated lowercase UUID bytes.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    fn encode_stack_fast(self) -> [u8; UUID_STR_LEN] {
        let b: [u8; 16] = self.to_bytes();
        let mut buf: [u8; UUID_STR_LEN] = [b'-'; UUID_STR_LEN];
        unsafe {
            let v: uint8x16_t = vld1q_u8(b.as_ptr());
            let lut: uint8x16_t = vld1q_u8(HEX_LOWER_ALPHABET.as_ptr());
            let hi_n: uint8x16_t = vshrq_n_u8::<4>(v);
            let lo_n: uint8x16_t = vandq_u8(v, vdupq_n_u8(0x0f));
            let hi_ch: uint8x16_t = vqtbl1q_u8(lut, hi_n);
            let lo_ch: uint8x16_t = vqtbl1q_u8(lut, lo_n);
            let zipped: uint8x16x2_t = vzipq_u8(hi_ch, lo_ch);
            let dst: *mut u8 = buf.as_mut_ptr();
            dst.cast::<u64>()
                .write_unaligned(vgetq_lane_u64::<0>(vreinterpretq_u64_u8(zipped.0)));
            dst.add(9)
                .cast::<u32>()
                .write_unaligned(vgetq_lane_u32::<2>(vreinterpretq_u32_u8(zipped.0)));
            dst.add(14)
                .cast::<u32>()
                .write_unaligned(vgetq_lane_u32::<3>(vreinterpretq_u32_u8(zipped.0)));
            dst.add(19)
                .cast::<u32>()
                .write_unaligned(vgetq_lane_u32::<0>(vreinterpretq_u32_u8(zipped.1)));
            dst.add(24)
                .cast::<u32>()
                .write_unaligned(vgetq_lane_u32::<1>(vreinterpretq_u32_u8(zipped.1)));
            dst.add(28)
                .cast::<u64>()
                .write_unaligned(vgetq_lane_u64::<1>(vreinterpretq_u64_u8(zipped.1)));
        }
        buf
    }

    /// Encodes the UUIDv7 into a 36-byte ASCII buffer using pair table lookups on non-NEON targets.
    ///
    /// # Returns
    ///
    /// - `[u8; UUID_STR_LEN]` - Canonical hyphenated lowercase UUID bytes.
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    #[inline(always)]
    fn encode_stack_fast(self) -> [u8; UUID_STR_LEN] {
        self.encode_stack()
    }

    /// Decodes 16 high-nibble and 16 low-nibble ASCII hex characters in NEON registers into a [`UuidV7`].
    ///
    /// # Arguments
    ///
    /// - `uint8x16_t` - 16 high-nibble ASCII hex characters.
    /// - `uint8x16_t` - 16 low-nibble ASCII hex characters.
    ///
    /// # Returns
    ///
    /// - `Result<Self, IdError>` - Decoded UUIDv7 or `IdError::InvalidUuidFormat`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn decode_hex_vecs_neon(hi_ch: uint8x16_t, lo_ch: uint8x16_t) -> Result<Self, IdError> {
        // SAFETY: Pure NEON register arithmetic and 16-byte stack store on little-endian aarch64.
        unsafe {
            let v_zero: uint8x16_t = vdupq_n_u8(b'0');
            let v_lower: uint8x16_t = vdupq_n_u8(0x20);
            let v_a: uint8x16_t = vdupq_n_u8(b'a');
            let v_10: uint8x16_t = vdupq_n_u8(10);
            let v_6: uint8x16_t = vdupq_n_u8(6);
            let hi_num: uint8x16_t = vsubq_u8(hi_ch, v_zero);
            let hi_is_num: uint8x16_t = vcltq_u8(hi_num, v_10);
            let hi_hex: uint8x16_t = vsubq_u8(vorrq_u8(hi_ch, v_lower), v_a);
            let hi_is_hex: uint8x16_t = vcltq_u8(hi_hex, v_6);
            let hi_nib: uint8x16_t = vbslq_u8(hi_is_num, hi_num, vaddq_u8(hi_hex, v_10));
            let lo_num: uint8x16_t = vsubq_u8(lo_ch, v_zero);
            let lo_is_num: uint8x16_t = vcltq_u8(lo_num, v_10);
            let lo_hex: uint8x16_t = vsubq_u8(vorrq_u8(lo_ch, v_lower), v_a);
            let lo_is_hex: uint8x16_t = vcltq_u8(lo_hex, v_6);
            let lo_nib: uint8x16_t = vbslq_u8(lo_is_num, lo_num, vaddq_u8(lo_hex, v_10));
            let valid: uint8x16_t = vandq_u8(
                vorrq_u8(hi_is_num, hi_is_hex),
                vorrq_u8(lo_is_num, lo_is_hex),
            );
            if vminvq_u8(valid) == 0 {
                return Err(IdError::InvalidUuidFormat);
            }
            let mut out: [u8; 16] = [0u8; 16];
            vst1q_u8(out.as_mut_ptr(), vsliq_n_u8::<4>(lo_nib, hi_nib));
            Ok(Self::from_bytes(out))
        }
    }

    /// Decodes one pair of ASCII hex nibbles into `(byte, invalid_mask)`.
    ///
    /// # Arguments
    ///
    /// - `u8` - High nibble ASCII byte.
    /// - `u8` - Low nibble ASCII byte.
    ///
    /// # Returns
    ///
    /// - `(u8, u8)` - Decoded byte and bitwise-OR error accumulator.
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    #[inline(always)]
    fn decode_hex_pair(hi_ch: u8, lo_ch: u8) -> (u8, u8) {
        let nh: u8 = HEX_DECODE[hi_ch as usize];
        let nl: u8 = HEX_DECODE[lo_ch as usize];
        ((nh << 4) | (nl & 0x0f), nh | nl)
    }

    /// Parses either a 36-character hyphenated UUID or a 32-character compact hex UUID.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input UUID text.
    ///
    /// # Returns
    ///
    /// - `Result<Self, IdError>` - Parsed UUIDv7 or format error.
    #[inline]
    pub fn parse(input: &str) -> Result<Self, IdError> {
        let bytes: &[u8] = input.as_bytes();
        if let Ok(b) = <&[u8; 36]>::try_from(bytes) {
            if ((b[8] ^ UUID_HYPHEN_BYTE)
                | (b[13] ^ UUID_HYPHEN_BYTE)
                | (b[18] ^ UUID_HYPHEN_BYTE)
                | (b[23] ^ UUID_HYPHEN_BYTE))
                != 0
            {
                return Err(IdError::InvalidUuidFormat);
            }
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            {
                let ptr: *const u8 = b.as_ptr();
                // SAFETY: `b` has 36 readable bytes and NEON is baseline on little-endian aarch64.
                return unsafe {
                    let tbl: uint8x16x3_t =
                        uint8x16x3_t(vld1q_u8(ptr), vld1q_u8(ptr.add(16)), vld1q_u8(ptr.add(20)));
                    let hi_ch: uint8x16_t = vqtbl3q_u8(tbl, vld1q_u8(UUID_HI_SHUF.as_ptr()));
                    let lo_ch: uint8x16_t = vqtbl3q_u8(tbl, vld1q_u8(UUID_LO_SHUF.as_ptr()));
                    Self::decode_hex_vecs_neon(hi_ch, lo_ch)
                };
            }
            #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
            {
                let (x0, e0): (u8, u8) = Self::decode_hex_pair(b[0], b[1]);
                let (x1, e1): (u8, u8) = Self::decode_hex_pair(b[2], b[3]);
                let (x2, e2): (u8, u8) = Self::decode_hex_pair(b[4], b[5]);
                let (x3, e3): (u8, u8) = Self::decode_hex_pair(b[6], b[7]);
                let (x4, e4): (u8, u8) = Self::decode_hex_pair(b[9], b[10]);
                let (x5, e5): (u8, u8) = Self::decode_hex_pair(b[11], b[12]);
                let (x6, e6): (u8, u8) = Self::decode_hex_pair(b[14], b[15]);
                let (x7, e7): (u8, u8) = Self::decode_hex_pair(b[16], b[17]);
                let (x8, e8): (u8, u8) = Self::decode_hex_pair(b[19], b[20]);
                let (x9, e9): (u8, u8) = Self::decode_hex_pair(b[21], b[22]);
                let (x10, e10): (u8, u8) = Self::decode_hex_pair(b[24], b[25]);
                let (x11, e11): (u8, u8) = Self::decode_hex_pair(b[26], b[27]);
                let (x12, e12): (u8, u8) = Self::decode_hex_pair(b[28], b[29]);
                let (x13, e13): (u8, u8) = Self::decode_hex_pair(b[30], b[31]);
                let (x14, e14): (u8, u8) = Self::decode_hex_pair(b[32], b[33]);
                let (x15, e15): (u8, u8) = Self::decode_hex_pair(b[34], b[35]);
                let mut bad: u8 = e0;
                bad |= e1;
                bad |= e2;
                bad |= e3;
                bad |= e4;
                bad |= e5;
                bad |= e6;
                bad |= e7;
                bad |= e8;
                bad |= e9;
                bad |= e10;
                bad |= e11;
                bad |= e12;
                bad |= e13;
                bad |= e14;
                bad |= e15;
                if (bad & 0x80) != 0 {
                    return Err(IdError::InvalidUuidFormat);
                }
                return Ok(Self::from_bytes([
                    x0, x1, x2, x3, x4, x5, x6, x7, x8, x9, x10, x11, x12, x13, x14, x15,
                ]));
            }
        }
        let Ok(b): Result<&[u8; 32], _> = bytes.try_into() else {
            return Err(IdError::InvalidUuidFormat);
        };
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            // SAFETY: `b` has 32 readable bytes and NEON is baseline on little-endian aarch64.
            unsafe {
                let pairs: uint8x16x2_t = vld2q_u8(b.as_ptr());
                Self::decode_hex_vecs_neon(pairs.0, pairs.1)
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        {
            let mut out: [u8; 16] = [0u8; 16];
            let mut bad: u8 = 0;
            let mut i: usize = 0;
            while i < 16 {
                let (byte, err): (u8, u8) = Self::decode_hex_pair(b[i * 2], b[i * 2 + 1]);
                out[i] = byte;
                bad |= err;
                i += 1;
            }
            if (bad & 0x80) != 0 {
                return Err(IdError::InvalidUuidFormat);
            }
            Ok(Self::from_bytes(out))
        }
    }
}

/// Formats [`UuidV7`] as canonical lowercase hyphenated text.
impl fmt::Display for UuidV7 {
    /// Writes the 36-character hyphenated UUIDv7 into `f`.
    ///
    /// # Arguments
    ///
    /// - `&mut fmt::Formatter<'_>` - Destination formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting outcome.
    #[inline(always)]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let buf: [u8; UUID_STR_LEN] = self.encode_stack_fast();
        let text: &str = unsafe { from_utf8_unchecked(&buf) };
        f.write_str(text)
    }
}

/// Parses a UUID string into [`UuidV7`].
impl FromStr for UuidV7 {
    type Err = IdError;

    /// Parses a hyphenated or compact hex UUID string.
    ///
    /// # Arguments
    ///
    /// - `&str` - UUID string.
    ///
    /// # Returns
    ///
    /// - `Result<Self, Self::Err>` - Parsed UUIDv7 or error.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

/// Default construction for [`UuidV7Generator`].
impl Default for UuidV7Generator {
    /// Creates a new [`UuidV7Generator`] seeded from wall-clock entropy.
    ///
    /// # Returns
    ///
    /// - `Self` - Ready UUIDv7 generator.
    fn default() -> Self {
        Self::new()
    }
}

/// Lock-free monotonic RFC 9562 UUIDv7 generation methods.
impl UuidV7Generator {
    /// Creates a new [`UuidV7Generator`] seeded from wall-clock time and stack address.
    ///
    /// # Returns
    ///
    /// - `Self` - Ready lock-free UUIDv7 generator.
    pub fn new() -> Self {
        let now_nanos: u64 = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        let stack_addr: u64 = (&now_nanos as *const u64) as usize as u64;
        Self::with_seed(splitmix64(now_nanos ^ stack_addr.rotate_left(23)))
    }

    /// Creates a [`UuidV7Generator`] with an explicit initial 64-bit entropy seed.
    ///
    /// # Arguments
    ///
    /// - `u64` - Initial entropy seed.
    ///
    /// # Returns
    ///
    /// - `Self` - Ready UUIDv7 generator.
    pub fn with_seed(seed: u64) -> Self {
        Self {
            seed,
            owner_tid: AtomicU64::new(0),
            owner_state: AtomicU64::new(0),
            state: PaddedAtomicU64 {
                inner: AtomicU64::new(0),
            },
        }
    }

    /// Claims single-owner UUIDv7 lane when `owner_tid` is still `0`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Calling thread token.
    ///
    /// # Returns
    ///
    /// - `u64` - Claimed or existing owner token.
    #[cold]
    #[inline(never)]
    fn claim_owner(&self, tid: u64) -> u64 {
        let Self { owner_tid, .. } = self;
        let _: Result<u64, u64> =
            owner_tid.compare_exchange(0, tid, Ordering::Relaxed, Ordering::Relaxed);
        owner_tid.load(Ordering::Relaxed)
    }

    /// Generates the next strictly monotonic RFC 9562 [`UuidV7`] using wall-clock time.
    ///
    /// # Returns
    ///
    /// - `UuidV7` - A unique, time-ordered UUIDv7.
    #[inline(always)]
    pub fn next_uuid(&self) -> UuidV7 {
        self.next_uuid_at(current_unix_ms())
    }

    /// Generates the next strictly monotonic RFC 9562 [`UuidV7`] at an explicit Unix timestamp.
    ///
    /// # Arguments
    ///
    /// - `u64` - Unix timestamp in milliseconds.
    ///
    /// # Returns
    ///
    /// - `UuidV7` - A unique, time-ordered UUIDv7.
    #[inline(always)]
    pub fn next_uuid_at(&self, now_unix_ms: u64) -> UuidV7 {
        let Self {
            seed,
            owner_tid,
            owner_state,
            state,
        } = self;
        let ts_48: u64 = now_unix_ms & ULID_TS_MASK_48;
        let tid: u64 = fast_thread_token();
        let mut owner: u64 = owner_tid.load(Ordering::Relaxed);
        if owner == 0 {
            owner = self.claim_owner(tid);
        }
        if owner == tid {
            let observed: u64 = owner_state.load(Ordering::Relaxed);
            let last_ts: u64 = observed >> 12;
            let (final_ts, seq): (u64, u64) = if ts_48 > last_ts {
                owner_state.store(ts_48 << 12, Ordering::Relaxed);
                (ts_48, 0)
            } else {
                let next: u64 = observed.wrapping_add(1);
                let next_ts: u64 = (next >> 12) & ULID_TS_MASK_48;
                let next_seq: u64 = next & UUID_V7_SEQ_MASK;
                owner_state.store((next_ts << 12) | next_seq, Ordering::Relaxed);
                (next_ts, next_seq)
            };
            let hi: u64 = ((final_ts << 16) | UUID_V7_VERSION_NIBBLE) | seq;
            let entropy: u64 = (*seed ^ hi).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            let lo: u64 = UUID_VARIANT_RFC4122_HI | (entropy.rotate_left(29) & ((1u64 << 61) - 1));
            return UuidV7::from_u128((u128::from(hi) << 64) | u128::from(lo));
        }
        let shared_atomic: &AtomicU64 = &state.inner;
        let observed: u64 = shared_atomic.load(Ordering::Relaxed);
        let init_ts: u64 = observed >> 12;
        let (final_ts, seq): (u64, u64) = if ts_48 <= init_ts && init_ts < ULID_TS_MASK_48 {
            let next: u64 = shared_atomic
                .fetch_add(1, Ordering::Relaxed)
                .wrapping_add(1);
            ((next >> 12) & ULID_TS_MASK_48, next & UUID_V7_SEQ_MASK)
        } else {
            let mut out_ts: u64 = 0;
            let mut out_seq: u64 = 0;
            let _: Result<u64, u64> =
                shared_atomic.try_update(Ordering::Relaxed, Ordering::Relaxed, |cur: u64| {
                    let last_ts: u64 = cur >> 12;
                    let last_seq: u64 = cur & UUID_V7_SEQ_MASK;
                    let (next_ts, next_seq): (u64, u64) = if ts_48 > last_ts {
                        (ts_48, 0)
                    } else if last_seq < UUID_V7_SEQ_MASK {
                        (last_ts, last_seq + 1)
                    } else {
                        ((last_ts + 1) & ULID_TS_MASK_48, 0)
                    };
                    out_ts = next_ts;
                    out_seq = next_seq;
                    Some((next_ts << 12) | next_seq)
                });
            (out_ts, out_seq)
        };
        let hi: u64 = ((final_ts << 16) | UUID_V7_VERSION_NIBBLE) | seq;
        let entropy: u64 = (*seed ^ hi).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let lo: u64 =
            UUID_VARIANT_RFC4122_HI | (1u64 << 61) | (entropy.rotate_left(29) & ((1u64 << 61) - 1));
        UuidV7::from_u128((u128::from(hi) << 64) | u128::from(lo))
    }
}
