use super::*;

/// Core constructors and zero-allocation Crockford Base32 codecs for [`Ulid`].
impl Ulid {
    /// Wraps a raw 128-bit integer as a [`Ulid`].
    ///
    /// # Arguments
    ///
    /// - `u128` - Raw 128-bit ULID integer.
    ///
    /// # Returns
    ///
    /// - `Self` - The typed ULID wrapper.
    #[inline(always)]
    pub const fn from_u128(raw: u128) -> Self {
        Self { raw }
    }

    /// Returns the raw 128-bit integer representation.
    ///
    /// # Returns
    ///
    /// - `u128` - Underlying 128-bit ULID integer.
    #[inline(always)]
    pub const fn as_u128(self) -> u128 {
        let Self { raw } = self;
        raw
    }

    /// Constructs a [`Ulid`] from a 48-bit Unix millisecond timestamp and 80-bit random payload.
    ///
    /// # Arguments
    ///
    /// - `u64` - Unix timestamp in milliseconds (masked to 48 bits).
    /// - `u128` - 80-bit randomness payload (masked to lower 80 bits).
    ///
    /// # Returns
    ///
    /// - `Self` - Composed ULID.
    #[inline(always)]
    pub const fn from_parts(timestamp_ms: u64, random_80: u128) -> Self {
        let ts: u128 = (timestamp_ms & ULID_TS_MASK_48) as u128;
        let rnd: u128 = random_80 & ((1u128 << 80) - 1);
        Self {
            raw: (ts << 80) | rnd,
        }
    }

    /// Returns the 48-bit Unix millisecond timestamp component.
    ///
    /// # Returns
    ///
    /// - `u64` - Unix timestamp in milliseconds.
    #[inline(always)]
    pub const fn timestamp_ms(self) -> u64 {
        (self.as_u128() >> 80) as u64
    }

    /// Returns the 80-bit random/monotonic payload component.
    ///
    /// # Returns
    ///
    /// - `u128` - Lower 80 bits of the ULID.
    #[inline(always)]
    pub const fn random(self) -> u128 {
        self.as_u128() & ((1u128 << 80) - 1)
    }

    /// Returns the 16-byte big-endian byte array of the ULID.
    ///
    /// # Returns
    ///
    /// - `[u8; 16]` - Big-endian ULID bytes.
    #[inline(always)]
    pub const fn to_bytes(self) -> [u8; 16] {
        self.as_u128().to_be_bytes()
    }

    /// Reconstructs a [`Ulid`] from a 16-byte big-endian array.
    ///
    /// # Arguments
    ///
    /// - `[u8; 16]` - Big-endian ULID bytes.
    ///
    /// # Returns
    ///
    /// - `Self` - Reconstructed ULID.
    #[inline(always)]
    pub const fn from_bytes(bytes: [u8; 16]) -> Self {
        Self {
            raw: u128::from_be_bytes(bytes),
        }
    }

    /// Encodes the ULID into a 26-byte ASCII Crockford Base32 stack array with zero heap allocation.
    ///
    /// # Returns
    ///
    /// - `[u8; ULID_STR_LEN]` - Canonical uppercase 26-byte Crockford Base32 array.
    #[inline(always)]
    pub const fn encode_stack(self) -> [u8; ULID_STR_LEN] {
        let raw: u128 = self.as_u128();
        let hi: u64 = (raw >> 64) as u64;
        let lo: u64 = raw as u64;
        let pairs: [u16; 13] = [
            CROCKFORD_PAIRS_U16[(hi >> 56) as usize],
            CROCKFORD_PAIRS_U16[((hi >> 46) & 0x3ff) as usize],
            CROCKFORD_PAIRS_U16[((hi >> 36) & 0x3ff) as usize],
            CROCKFORD_PAIRS_U16[((hi >> 26) & 0x3ff) as usize],
            CROCKFORD_PAIRS_U16[((hi >> 16) & 0x3ff) as usize],
            CROCKFORD_PAIRS_U16[((hi >> 6) & 0x3ff) as usize],
            CROCKFORD_PAIRS_U16[(((hi & 0x3f) << 4) | (lo >> 60)) as usize],
            CROCKFORD_PAIRS_U16[((lo >> 50) & 0x3ff) as usize],
            CROCKFORD_PAIRS_U16[((lo >> 40) & 0x3ff) as usize],
            CROCKFORD_PAIRS_U16[((lo >> 30) & 0x3ff) as usize],
            CROCKFORD_PAIRS_U16[((lo >> 20) & 0x3ff) as usize],
            CROCKFORD_PAIRS_U16[((lo >> 10) & 0x3ff) as usize],
            CROCKFORD_PAIRS_U16[(lo & 0x3ff) as usize],
        ];
        unsafe { transmute::<[u16; 13], [u8; ULID_STR_LEN]>(pairs) }
    }

    /// Encodes the ULID into a 26-byte ASCII buffer using register-only ARM64 NEON 32-byte table lookups.
    ///
    /// # Returns
    ///
    /// - `[u8; ULID_STR_LEN]` - Canonical uppercase 26-byte Crockford Base32 array.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    fn encode_stack_fast(self) -> [u8; ULID_STR_LEN] {
        let raw: u128 = self.as_u128();
        let hi: u64 = (raw >> 64) as u64;
        let lo: u64 = raw as u64;
        let w0: u64 = ((hi >> 61) & 0x1f)
            | (((hi >> 56) & 0x1f) << 8)
            | (((hi >> 51) & 0x1f) << 16)
            | (((hi >> 46) & 0x1f) << 24)
            | (((hi >> 41) & 0x1f) << 32)
            | (((hi >> 36) & 0x1f) << 40)
            | (((hi >> 31) & 0x1f) << 48)
            | (((hi >> 26) & 0x1f) << 56);
        let cross: u64 = ((hi & 1) << 4) | (lo >> 60);
        let w1: u64 = ((hi >> 21) & 0x1f)
            | (((hi >> 16) & 0x1f) << 8)
            | (((hi >> 11) & 0x1f) << 16)
            | (((hi >> 6) & 0x1f) << 24)
            | (((hi >> 1) & 0x1f) << 32)
            | (cross << 40)
            | (((lo >> 55) & 0x1f) << 48)
            | (((lo >> 50) & 0x1f) << 56);
        let w2: u64 = ((lo >> 45) & 0x1f)
            | (((lo >> 40) & 0x1f) << 8)
            | (((lo >> 35) & 0x1f) << 16)
            | (((lo >> 30) & 0x1f) << 24)
            | (((lo >> 25) & 0x1f) << 32)
            | (((lo >> 20) & 0x1f) << 40)
            | (((lo >> 15) & 0x1f) << 48)
            | (((lo >> 10) & 0x1f) << 56);
        let w3: u64 = ((lo >> 5) & 0x1f) | ((lo & 0x1f) << 8);
        let mut buf: MaybeUninit<[u8; ULID_STR_LEN]> = MaybeUninit::uninit();
        unsafe {
            let lut: uint8x16x2_t = vld1q_u8_x2(CROCKFORD_ENCODE.as_ptr());
            let v0: uint8x16_t =
                vreinterpretq_u8_u64(vcombine_u64(vcreate_u64(w0), vcreate_u64(w1)));
            let v1: uint8x16_t =
                vreinterpretq_u8_u64(vcombine_u64(vcreate_u64(w2), vcreate_u64(w3)));
            let ch0: uint8x16_t = vqtbl2q_u8(lut, v0);
            let ch1: uint8x16_t = vqtbl2q_u8(lut, v1);
            let dst: *mut u8 = buf.as_mut_ptr().cast::<u8>();
            vst1q_u8(dst, ch0);
            dst.add(16)
                .cast::<u64>()
                .write_unaligned(vgetq_lane_u64::<0>(vreinterpretq_u64_u8(ch1)));
            dst.add(24)
                .cast::<u16>()
                .write_unaligned(vgetq_lane_u16::<4>(vreinterpretq_u16_u8(ch1)));
            buf.assume_init()
        }
    }

    /// Encodes the ULID into a 26-byte ASCII buffer using pair table lookups on non-NEON targets.
    ///
    /// # Returns
    ///
    /// - `[u8; ULID_STR_LEN]` - Canonical uppercase 26-byte Crockford Base32 array.
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    #[inline(always)]
    fn encode_stack_fast(self) -> [u8; ULID_STR_LEN] {
        self.encode_stack()
    }

    /// Parses a 26-character Crockford Base32 ULID string (case-insensitive, `I`/`L`/`O` tolerant).
    ///
    /// # Arguments
    ///
    /// - `&str` - The 26-character ULID string.
    ///
    /// # Returns
    ///
    /// - `Result<Self, IdError>` - The parsed ULID or an error on invalid length, character, or overflow.
    #[inline(always)]
    pub fn parse(input: &str) -> Result<Self, IdError> {
        let Ok(b): Result<&[u8; ULID_STR_LEN], _> = input.as_bytes().try_into() else {
            return Err(IdError::InvalidUlidLength);
        };
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            let ptr: *const u8 = b.as_ptr();
            let (hi, lo): (u64, u64) = unsafe {
                let v0: uint8x16_t = vld1q_u8(ptr);
                let v1: uint8x16_t = vld1q_u8(ptr.add(10));
                let va: uint8x16_t = vdupq_n_u8(b'a');
                let v30: uint8x16_t = vdupq_n_u8(b'0');
                let v50: uint8x16_t = vdupq_n_u8(b'0' + 0x20);
                let idx0: uint8x16_t = vsubq_u8(v0, vbslq_u8(vcgeq_u8(v0, va), v50, v30));
                let idx1: uint8x16_t = vsubq_u8(v1, vbslq_u8(vcgeq_u8(v1, va), v50, v30));
                let lut: uint8x16x4_t = vld1q_u8_x4(CROCKFORD_NEON_LUT.as_ptr());
                let d0: uint8x16_t = vqtbl4q_u8(lut, idx0);
                let d1: uint8x16_t = vqtbl4q_u8(lut, idx1);
                let min_valid: u8 = vminvq_u8(vandq_u8(d0, d1));
                let first: u8 = vgetq_lane_u8::<0>(d0);
                if min_valid < 0x80 || first > 0x87 {
                    if first < 0x80 {
                        return Err(IdError::InvalidUlidCharacter);
                    }
                    if first > 0x87 {
                        return Err(IdError::UlidOverflow);
                    }
                    return Err(IdError::InvalidUlidCharacter);
                }
                let mask5: uint8x16_t = vdupq_n_u8(0x1f);
                let s0: uint8x16_t = vandq_u8(d0, mask5);
                let s1: uint8x16_t = vandq_u8(d1, mask5);
                let e8: uint8x16_t = vuzp1q_u8(s0, s1);
                let o8: uint8x16_t = vuzp2q_u8(s0, s1);
                let p0: uint16x8_t = vaddw_u8(vshll_n_u8::<5>(vget_low_u8(e8)), vget_low_u8(o8));
                let p1: uint16x8_t = vaddw_high_u8(vshll_high_n_u8::<5>(e8), o8);
                let e16: uint16x8_t = vuzp1q_u16(p0, p1);
                let o16: uint16x8_t = vuzp2q_u16(p0, p1);
                let q0: uint32x4_t =
                    vaddw_u16(vshll_n_u16::<10>(vget_low_u16(e16)), vget_low_u16(o16));
                let q1: uint32x4_t = vaddw_high_u16(vshll_high_n_u16::<10>(e16), o16);
                let e32: uint32x4_t = vuzp1q_u32(q0, q1);
                let o32: uint32x4_t = vuzp2q_u32(q0, q1);
                let o0: uint64x2_t =
                    vaddw_u32(vshll_n_u32::<20>(vget_low_u32(e32)), vget_low_u32(o32));
                let o1: uint64x2_t = vaddw_high_u32(vshll_high_n_u32::<20>(e32), o32);
                let w0: u64 = vgetq_lane_u64::<0>(o0);
                let w1: u64 = vgetq_lane_u64::<1>(o0);
                let mid10: u64 = u64::from(vgetq_lane_u16::<3>(p1));
                let w2: u64 = vgetq_lane_u64::<1>(o1);
                ((w0 << 26) | (w1 >> 14), (w1 << 50) | (mid10 << 40) | w2)
            };
            Ok(Self {
                raw: (u128::from(hi) << 64) | u128::from(lo),
            })
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        {
            let d0: u8 = CROCKFORD_DECODE[b[0] as usize];
            if d0 == 0xff {
                return Err(IdError::InvalidUlidCharacter);
            }
            if d0 > 7 {
                return Err(IdError::UlidOverflow);
            }
            let d1: u8 = CROCKFORD_DECODE[b[1] as usize];
            let d2: u8 = CROCKFORD_DECODE[b[2] as usize];
            let d3: u8 = CROCKFORD_DECODE[b[3] as usize];
            let d4: u8 = CROCKFORD_DECODE[b[4] as usize];
            let d5: u8 = CROCKFORD_DECODE[b[5] as usize];
            let d6: u8 = CROCKFORD_DECODE[b[6] as usize];
            let d7: u8 = CROCKFORD_DECODE[b[7] as usize];
            let d8: u8 = CROCKFORD_DECODE[b[8] as usize];
            let d9: u8 = CROCKFORD_DECODE[b[9] as usize];
            let d10: u8 = CROCKFORD_DECODE[b[10] as usize];
            let d11: u8 = CROCKFORD_DECODE[b[11] as usize];
            let d12: u8 = CROCKFORD_DECODE[b[12] as usize];
            let d13: u8 = CROCKFORD_DECODE[b[13] as usize];
            let d14: u8 = CROCKFORD_DECODE[b[14] as usize];
            let d15: u8 = CROCKFORD_DECODE[b[15] as usize];
            let d16: u8 = CROCKFORD_DECODE[b[16] as usize];
            let d17: u8 = CROCKFORD_DECODE[b[17] as usize];
            let d18: u8 = CROCKFORD_DECODE[b[18] as usize];
            let d19: u8 = CROCKFORD_DECODE[b[19] as usize];
            let d20: u8 = CROCKFORD_DECODE[b[20] as usize];
            let d21: u8 = CROCKFORD_DECODE[b[21] as usize];
            let d22: u8 = CROCKFORD_DECODE[b[22] as usize];
            let d23: u8 = CROCKFORD_DECODE[b[23] as usize];
            let d24: u8 = CROCKFORD_DECODE[b[24] as usize];
            let d25: u8 = CROCKFORD_DECODE[b[25] as usize];
            let bad: u8 = d1
                | d2
                | d3
                | d4
                | d5
                | d6
                | d7
                | d8
                | d9
                | d10
                | d11
                | d12
                | d13
                | d14
                | d15
                | d16
                | d17
                | d18
                | d19
                | d20
                | d21
                | d22
                | d23
                | d24
                | d25;
            if (bad & 0x80) != 0 {
                return Err(IdError::InvalidUlidCharacter);
            }
            let hi: u64 = (u64::from(d0) << 61)
                | (u64::from(d1) << 56)
                | (u64::from(d2) << 51)
                | (u64::from(d3) << 46)
                | (u64::from(d4) << 41)
                | (u64::from(d5) << 36)
                | (u64::from(d6) << 31)
                | (u64::from(d7) << 26)
                | (u64::from(d8) << 21)
                | (u64::from(d9) << 16)
                | (u64::from(d10) << 11)
                | (u64::from(d11) << 6)
                | (u64::from(d12) << 1)
                | u64::from(d13 >> 4);
            let lo: u64 = (u64::from(d13 & 0x0f) << 60)
                | (u64::from(d14) << 55)
                | (u64::from(d15) << 50)
                | (u64::from(d16) << 45)
                | (u64::from(d17) << 40)
                | (u64::from(d18) << 35)
                | (u64::from(d19) << 30)
                | (u64::from(d20) << 25)
                | (u64::from(d21) << 20)
                | (u64::from(d22) << 15)
                | (u64::from(d23) << 10)
                | (u64::from(d24) << 5)
                | u64::from(d25);
            Ok(Self {
                raw: (u128::from(hi) << 64) | u128::from(lo),
            })
        }
    }
}

/// Formats [`Ulid`] as a 26-character uppercase Crockford Base32 string.
impl fmt::Display for Ulid {
    /// Writes the canonical 26-character ULID string into `f`.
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
        let buf: [u8; ULID_STR_LEN] = self.encode_stack_fast();
        let text: &str = unsafe { from_utf8_unchecked(&buf) };
        f.write_str(text)
    }
}

/// Parses a Crockford Base32 string into a [`Ulid`].
impl FromStr for Ulid {
    type Err = IdError;

    /// Parses a 26-character ULID string.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input ULID text.
    ///
    /// # Returns
    ///
    /// - `Result<Self, Self::Err>` - Parsed ULID or error.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

/// Default construction for [`UlidGenerator`].
impl Default for UlidGenerator {
    /// Creates a new [`UlidGenerator`] seeded from wall-clock entropy and stack address.
    ///
    /// # Returns
    ///
    /// - `Self` - Ready lock-free ULID generator.
    fn default() -> Self {
        Self::new()
    }
}

/// Lock-free monotonic generation methods for [`UlidGenerator`].
impl UlidGenerator {
    /// Creates a new lock-free [`UlidGenerator`] seeded from system time and instance address.
    ///
    /// # Returns
    ///
    /// - `Self` - Ready lock-free ULID generator.
    pub fn new() -> Self {
        let now_nanos: u64 = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        let stack_addr: u64 = (&now_nanos as *const u64) as usize as u64;
        Self::with_seed(splitmix64(now_nanos ^ stack_addr.rotate_left(17)))
    }

    /// Creates a deterministic [`UlidGenerator`] with an explicit 64-bit initial entropy seed.
    ///
    /// # Arguments
    ///
    /// - `u64` - Initial 64-bit PRNG seed.
    ///
    /// # Returns
    ///
    /// - `Self` - Ready ULID generator.
    pub fn with_seed(seed: u64) -> Self {
        Self {
            owner_tid: AtomicU64::new(0),
            owner_hi: AtomicU64::new(0),
            owner_lo: AtomicU64::new(0),
            owner_seed: AtomicU64::new(seed),
            hi_state: PaddedAtomicU64 {
                inner: AtomicU64::new(0),
            },
            lo_state: PaddedAtomicU64 {
                inner: AtomicU64::new(0),
            },
            seed: AtomicU64::new(seed ^ 0x517c_c1b7_2722_0a95),
            shared_lock: AtomicBool::new(false),
        }
    }

    /// Claims single-owner ULID lane when `owner_tid` is still `0`.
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

    /// Generates the next strictly monotonic [`Ulid`] using the current system clock.
    ///
    /// # Returns
    ///
    /// - `Ulid` - A unique, monotonically increasing ULID.
    #[inline(always)]
    pub fn next_ulid(&self) -> Ulid {
        self.next_ulid_at(current_unix_ms())
    }

    /// Generates the next strictly monotonic [`Ulid`] at an explicit Unix millisecond timestamp.
    ///
    /// # Arguments
    ///
    /// - `u64` - Unix timestamp in milliseconds.
    ///
    /// # Returns
    ///
    /// - `Ulid` - A unique, monotonically increasing ULID.
    #[inline(always)]
    pub fn next_ulid_at(&self, now_unix_ms: u64) -> Ulid {
        let Self {
            owner_tid,
            owner_hi,
            owner_lo,
            owner_seed,
            ..
        } = self;
        let ts_48: u64 = now_unix_ms & ULID_TS_MASK_48;
        let tid: u64 = fast_thread_token();
        let owner: u64 = owner_tid.load(Ordering::Relaxed);
        if owner == tid {
            let observed_hi: u64 = owner_hi.load(Ordering::Relaxed);
            let last_ts: u64 = observed_hi >> 16;
            if ts_48 <= last_ts {
                let next_lo: u64 = owner_lo.load(Ordering::Relaxed).wrapping_add(1);
                owner_lo.store(next_lo, Ordering::Relaxed);
                if next_lo != 0 {
                    return Ulid::from_u128((u128::from(observed_hi) << 64) | u128::from(next_lo));
                }
                let next_hi_val: u64 = (observed_hi | 0x8000).wrapping_add(1);
                let next_ts: u64 = (next_hi_val >> 16) & ULID_TS_MASK_48;
                let next_r_hi: u64 = next_hi_val & 0x7fff;
                let packed: u64 = (next_ts << 16) | next_r_hi;
                owner_hi.store(packed, Ordering::Relaxed);
                return Ulid::from_u128((u128::from(packed) << 64) | u128::from(next_lo));
            }
            let s1: u64 = owner_seed
                .load(Ordering::Relaxed)
                .wrapping_add(0x9e37_79b9_7f4a_7c15);
            owner_seed.store(s1, Ordering::Relaxed);
            let r_lo: u64 = wymix64(s1 ^ ts_48, 0xbf58_476d_1ce4_e5b9);
            let r_hi: u64 = (r_lo >> 49) & 0x7fff;
            let new_hi: u64 = (ts_48 << 16) | r_hi;
            owner_hi.store(new_hi, Ordering::Relaxed);
            owner_lo.store(r_lo, Ordering::Relaxed);
            return Ulid::from_u128((u128::from(new_hi) << 64) | u128::from(r_lo));
        }
        self.next_ulid_at_slow(ts_48, tid, owner)
    }

    /// Cold path claiming initial ownership or advancing the multi-threaded atomic ULID state.
    ///
    /// # Arguments
    ///
    /// - `u64` - Masked 48-bit Unix millisecond timestamp.
    /// - `u64` - Calling thread token.
    /// - `u64` - Observed owner token (`0` if unclaimed).
    ///
    /// # Returns
    ///
    /// - `Ulid` - A unique, monotonically increasing ULID.
    #[cold]
    #[inline(never)]
    fn next_ulid_at_slow(&self, ts_48: u64, tid: u64, owner: u64) -> Ulid {
        let Self {
            owner_hi,
            owner_lo,
            owner_seed,
            hi_state,
            lo_state,
            seed,
            shared_lock,
            ..
        } = self;
        let actual_owner: u64 = if owner == 0 {
            self.claim_owner(tid)
        } else {
            owner
        };
        if actual_owner == tid {
            let s1: u64 = owner_seed
                .load(Ordering::Relaxed)
                .wrapping_add(0x9e37_79b9_7f4a_7c15);
            owner_seed.store(s1, Ordering::Relaxed);
            let r_lo: u64 = wymix64(s1 ^ ts_48, 0xbf58_476d_1ce4_e5b9);
            let r_hi: u64 = (r_lo >> 49) & 0x7fff;
            let new_hi: u64 = (ts_48 << 16) | r_hi;
            owner_hi.store(new_hi, Ordering::Relaxed);
            owner_lo.store(r_lo, Ordering::Relaxed);
            return Ulid::from_u128((u128::from(new_hi) << 64) | u128::from(r_lo));
        }
        let hi_atomic: &AtomicU64 = &hi_state.inner;
        let lo_atomic: &AtomicU64 = &lo_state.inner;
        while shared_lock.swap(true, Ordering::Acquire) {
            while shared_lock.load(Ordering::Relaxed) {
                spin_loop();
            }
        }
        let observed_hi: u64 = hi_atomic.load(Ordering::Relaxed);
        let last_ts: u64 = observed_hi >> 16;
        let out_raw: u128 = if ts_48 <= last_ts {
            let next_lo: u64 = lo_atomic.load(Ordering::Relaxed).wrapping_add(1);
            lo_atomic.store(next_lo, Ordering::Relaxed);
            if next_lo != 0 {
                (u128::from(observed_hi) << 64) | u128::from(next_lo)
            } else {
                let next_hi_val: u64 = observed_hi.wrapping_add(1);
                let next_ts: u64 = (next_hi_val >> 16) & ULID_TS_MASK_48;
                let next_r_hi: u64 = 0x8000 | (next_hi_val & 0x7fff);
                let packed: u64 = (next_ts << 16) | next_r_hi;
                hi_atomic.store(packed, Ordering::Relaxed);
                (u128::from(packed) << 64) | u128::from(next_lo)
            }
        } else {
            let s1: u64 = seed.fetch_add(0x9e37_79b9_7f4a_7c15, Ordering::Relaxed);
            let r_lo: u64 = wymix64(s1 ^ ts_48, 0xbf58_476d_1ce4_e5b9);
            let r_hi: u64 = 0x8000 | ((r_lo >> 49) & 0x7fff);
            let packed: u64 = (ts_48 << 16) | r_hi;
            hi_atomic.store(packed, Ordering::Relaxed);
            lo_atomic.store(r_lo, Ordering::Relaxed);
            (u128::from(packed) << 64) | u128::from(r_lo)
        };
        shared_lock.store(false, Ordering::Release);
        Ulid::from_u128(out_raw)
    }
}
