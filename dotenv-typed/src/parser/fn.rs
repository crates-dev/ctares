use super::*;

/// Computes a 1-byte occupied fingerprint (`bit 7 = 1`) for a full key slice in O(1).
///
/// # Arguments
///
/// - `&[u8]` - Full key bytes.
///
/// # Returns
///
/// - `u8` - Non-zero fingerprint byte with bit 7 set.
#[inline(always)]
pub(crate) fn tag_single(bytes: &[u8]) -> u8 {
    let len: usize = bytes.len();
    if len == 0 {
        return 0x80;
    }
    let last: u8 = unsafe { *bytes.get_unchecked(len - 1) };
    let prev: u8 = if len >= 2 {
        unsafe { *bytes.get_unchecked(len - 2) }
    } else {
        0
    };
    (last.wrapping_mul(31) ^ prev ^ (len as u8)) | 0x80
}

/// Computes the exact same 1-byte fingerprint for concatenated `prefix || key` without copying.
///
/// # Arguments
///
/// - `&[u8]` - Non-empty prefix bytes.
/// - `&[u8]` - Unprefixed key bytes.
///
/// # Returns
///
/// - `u8` - Identical fingerprint to `tag_single(&[prefix, key].concat())`.
#[inline(always)]
pub(crate) fn tag_prefixed(prefix: &[u8], key: &[u8]) -> u8 {
    let p_len: usize = prefix.len();
    let k_len: usize = key.len();
    let total: usize = p_len + k_len;
    let (last, prev): (u8, u8) = if k_len >= 2 {
        (unsafe { *key.get_unchecked(k_len - 1) }, unsafe {
            *key.get_unchecked(k_len - 2)
        })
    } else if k_len == 1 {
        (unsafe { *key.get_unchecked(0) }, unsafe {
            *prefix.get_unchecked(p_len - 1)
        })
    } else if p_len >= 2 {
        (unsafe { *prefix.get_unchecked(p_len - 1) }, unsafe {
            *prefix.get_unchecked(p_len - 2)
        })
    } else {
        (unsafe { *prefix.get_unchecked(0) }, 0)
    };
    (last.wrapping_mul(31) ^ prev ^ (total as u8)) | 0x80
}

/// Computes a folded 128-bit multiplication mix (`(a * b) ^ ((a * b) >> 64)`).
///
/// # Arguments
///
/// - `u64` - First 64-bit input word.
/// - `u64` - Second 64-bit input word.
///
/// # Returns
///
/// - `u64` - Mixed 64-bit value.
#[inline(always)]
fn wymix(a: u64, b: u64) -> u64 {
    let prod: u128 = (a as u128).wrapping_mul(b as u128);
    (prod as u64) ^ ((prod >> 64) as u64)
}

/// Computes a fast 64-bit WyHash over `bytes` using single-mix unaligned 8-byte/4-byte loads.
///
/// # Arguments
///
/// - `&[u8]` - Key bytes to hash.
///
/// # Returns
///
/// - `u64` - Well-avalanched 64-bit hash digest.
#[inline(always)]
pub(crate) fn hash_key_bytes(bytes: &[u8]) -> u64 {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    let (a, b): (u64, u64) = if len >= 8 {
        let lo: u64 = u64::from_le(unsafe { ptr.cast::<u64>().read_unaligned() });
        let hi: u64 = u64::from_le(unsafe { ptr.add(len - 8).cast::<u64>().read_unaligned() });
        if len > 16 {
            let mid: u64 =
                u64::from_le(unsafe { ptr.add(len >> 1).cast::<u64>().read_unaligned() });
            (lo ^ mid, hi ^ (len as u64))
        } else {
            (lo, hi ^ (len as u64))
        }
    } else if len >= 4 {
        let lo: u64 = u32::from_le(unsafe { ptr.cast::<u32>().read_unaligned() }) as u64;
        let hi: u64 =
            u32::from_le(unsafe { ptr.add(len - 4).cast::<u32>().read_unaligned() }) as u64;
        (lo, hi ^ (len as u64))
    } else if len > 0 {
        let v: u64 =
            ((bytes[0] as u64) << 16) | ((bytes[len >> 1] as u64) << 8) | (bytes[len - 1] as u64);
        (v, len as u64)
    } else {
        (0, 0)
    };
    wymix(a ^ WYHASH_S0, b ^ WYHASH_S1)
}

/// Scans `bytes[start..]` for the next occurrence of `needle` using 16-byte NEON/SSE2 SIMD and 8-byte SWAR.
///
/// # Arguments
///
/// - `&[u8]` - Input byte buffer.
/// - `usize` - Starting byte offset.
/// - `u8` - Target byte to search for.
/// - `u64` - Broadcast 8-byte SWAR pattern of `needle`.
///
/// # Returns
///
/// - `usize` - Index of the next matching byte, or `bytes.len()` if none remains.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) fn find_byte_simd(bytes: &[u8], start: usize, needle: u8, swar_needle: u64) -> usize {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    let mut p: usize = start;
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    unsafe {
        let vneedle: uint8x16_t = vdupq_n_u8(needle);
        while p + 32 <= len {
            let e0: uint8x16_t = vceqq_u8(vld1q_u8(ptr.add(p)), vneedle);
            let e1: uint8x16_t = vceqq_u8(vld1q_u8(ptr.add(p + 16)), vneedle);
            if vmaxvq_u8(vorrq_u8(e0, e1)) != 0 {
                let m0: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                    vreinterpretq_u16_u8(e0),
                )));
                if m0 != 0 {
                    return p + ((m0.trailing_zeros() as usize) >> 2);
                }
                let m1: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                    vreinterpretq_u16_u8(e1),
                )));
                return p + 16 + ((m1.trailing_zeros() as usize) >> 2);
            }
            p += 32;
        }
        while p + 16 <= len {
            let chunk: uint8x16_t = vld1q_u8(ptr.add(p));
            let eq: uint8x16_t = vceqq_u8(chunk, vneedle);
            let mask: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                vreinterpretq_u16_u8(eq),
            )));
            if mask != 0 {
                return p + ((mask.trailing_zeros() as usize) >> 2);
            }
            p += 16;
        }
    }
    #[cfg(target_arch = "x86_64")]
    unsafe {
        let vneedle: __m128i = _mm_set1_epi8(needle as i8);
        while p + 32 <= len {
            let m0: i32 = _mm_movemask_epi8(_mm_cmpeq_epi8(
                _mm_loadu_si128(ptr.add(p).cast::<__m128i>()),
                vneedle,
            ));
            if m0 != 0 {
                return p + (m0.trailing_zeros() as usize);
            }
            let m1: i32 = _mm_movemask_epi8(_mm_cmpeq_epi8(
                _mm_loadu_si128(ptr.add(p + 16).cast::<__m128i>()),
                vneedle,
            ));
            if m1 != 0 {
                return p + 16 + (m1.trailing_zeros() as usize);
            }
            p += 32;
        }
        while p + 16 <= len {
            let chunk: __m128i = _mm_loadu_si128(ptr.add(p).cast::<__m128i>());
            let mask: i32 = _mm_movemask_epi8(_mm_cmpeq_epi8(chunk, vneedle));
            if mask != 0 {
                return p + (mask.trailing_zeros() as usize);
            }
            p += 16;
        }
    }
    #[cfg(target_endian = "little")]
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    while p + 8 <= len {
        let word: u64 = unsafe { ptr.add(p).cast::<u64>().read_unaligned() };
        let xor: u64 = word ^ swar_needle;
        let has_zero: u64 = xor.wrapping_sub(SWAR_LO) & !xor & SWAR_HI;
        if has_zero != 0 {
            return p + ((has_zero.trailing_zeros() as usize) >> 3);
        }
        p += 8;
    }
    #[cfg(target_endian = "little")]
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    if p + 8 <= len {
        let word: u64 = unsafe { ptr.add(p).cast::<u64>().read_unaligned() };
        let xor: u64 = word ^ swar_needle;
        let has_zero: u64 = xor.wrapping_sub(SWAR_LO) & !xor & SWAR_HI;
        if has_zero != 0 {
            return p + ((has_zero.trailing_zeros() as usize) >> 3);
        }
        p += 8;
    }
    let _: u64 = swar_needle;
    while p < len {
        if unsafe { *ptr.add(p) } == needle {
            return p;
        }
        p += 1;
    }
    len
}

/// Scans `bytes[start..]` for the next `"`, `\`, or `$` using 16-byte SIMD and 8-byte SWAR.
///
/// # Arguments
///
/// - `&[u8]` - Double-quoted value byte slice.
/// - `usize` - Starting byte offset.
///
/// # Returns
///
/// - `usize` - Index of the next special byte, or `bytes.len()` if none remains.
#[inline(always)]
fn find_dq_special_simd(bytes: &[u8], start: usize) -> usize {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    let mut scan: usize = start;
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    unsafe {
        let vq: uint8x16_t = vdupq_n_u8(BYTE_DQUOTE);
        let vb: uint8x16_t = vdupq_n_u8(BYTE_BSLASH);
        let vd: uint8x16_t = vdupq_n_u8(BYTE_DOLLAR);
        while scan + 32 <= len {
            let c0: uint8x16_t = vld1q_u8(ptr.add(scan));
            let c1: uint8x16_t = vld1q_u8(ptr.add(scan + 16));
            let h0: uint8x16_t = vorrq_u8(
                vorrq_u8(vceqq_u8(c0, vq), vceqq_u8(c0, vb)),
                vceqq_u8(c0, vd),
            );
            let h1: uint8x16_t = vorrq_u8(
                vorrq_u8(vceqq_u8(c1, vq), vceqq_u8(c1, vb)),
                vceqq_u8(c1, vd),
            );
            if vmaxvq_u8(vorrq_u8(h0, h1)) != 0 {
                let m0: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                    vreinterpretq_u16_u8(h0),
                )));
                if m0 != 0 {
                    return scan + ((m0.trailing_zeros() as usize) >> 2);
                }
                let m1: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                    vreinterpretq_u16_u8(h1),
                )));
                return scan + 16 + ((m1.trailing_zeros() as usize) >> 2);
            }
            scan += 32;
        }
        while scan + 16 <= len {
            let chunk: uint8x16_t = vld1q_u8(ptr.add(scan));
            let hit: uint8x16_t = vorrq_u8(
                vorrq_u8(vceqq_u8(chunk, vq), vceqq_u8(chunk, vb)),
                vceqq_u8(chunk, vd),
            );
            let mask: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                vreinterpretq_u16_u8(hit),
            )));
            if mask != 0 {
                return scan + ((mask.trailing_zeros() as usize) >> 2);
            }
            scan += 16;
        }
    }
    #[cfg(target_arch = "x86_64")]
    unsafe {
        let vq: __m128i = _mm_set1_epi8(BYTE_DQUOTE as i8);
        let vb: __m128i = _mm_set1_epi8(BYTE_BSLASH as i8);
        let vd: __m128i = _mm_set1_epi8(BYTE_DOLLAR as i8);
        while scan + 32 <= len {
            let c0: __m128i = _mm_loadu_si128(ptr.add(scan).cast::<__m128i>());
            let m0: i32 = _mm_movemask_epi8(_mm_or_si128(
                _mm_or_si128(_mm_cmpeq_epi8(c0, vq), _mm_cmpeq_epi8(c0, vb)),
                _mm_cmpeq_epi8(c0, vd),
            ));
            if m0 != 0 {
                return scan + (m0.trailing_zeros() as usize);
            }
            let c1: __m128i = _mm_loadu_si128(ptr.add(scan + 16).cast::<__m128i>());
            let m1: i32 = _mm_movemask_epi8(_mm_or_si128(
                _mm_or_si128(_mm_cmpeq_epi8(c1, vq), _mm_cmpeq_epi8(c1, vb)),
                _mm_cmpeq_epi8(c1, vd),
            ));
            if m1 != 0 {
                return scan + 16 + (m1.trailing_zeros() as usize);
            }
            scan += 32;
        }
        while scan + 16 <= len {
            let chunk: __m128i = _mm_loadu_si128(ptr.add(scan).cast::<__m128i>());
            let hit: __m128i = _mm_or_si128(
                _mm_or_si128(_mm_cmpeq_epi8(chunk, vq), _mm_cmpeq_epi8(chunk, vb)),
                _mm_cmpeq_epi8(chunk, vd),
            );
            let mask: i32 = _mm_movemask_epi8(hit);
            if mask != 0 {
                return scan + (mask.trailing_zeros() as usize);
            }
            scan += 16;
        }
    }
    #[cfg(target_endian = "little")]
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    while scan + 8 <= len {
        let word: u64 = unsafe { ptr.add(scan).cast::<u64>().read_unaligned() };
        let xq: u64 = word ^ SWAR_DQUOTE;
        let has_q: u64 = xq.wrapping_sub(SWAR_LO) & !xq & SWAR_HI;
        let xb: u64 = word ^ SWAR_BSLASH;
        let has_b: u64 = xb.wrapping_sub(SWAR_LO) & !xb & SWAR_HI;
        let xd: u64 = word ^ SWAR_DOLLAR;
        let has_d: u64 = xd.wrapping_sub(SWAR_LO) & !xd & SWAR_HI;
        let any: u64 = (has_q | has_b) | has_d;
        if any != 0 {
            return scan + ((any.trailing_zeros() as usize) >> 3);
        }
        scan += 8;
    }
    #[cfg(target_endian = "little")]
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    if scan + 8 <= len {
        let word: u64 = unsafe { ptr.add(scan).cast::<u64>().read_unaligned() };
        let xq: u64 = word ^ SWAR_DQUOTE;
        let has_q: u64 = xq.wrapping_sub(SWAR_LO) & !xq & SWAR_HI;
        let xb: u64 = word ^ SWAR_BSLASH;
        let has_b: u64 = xb.wrapping_sub(SWAR_LO) & !xb & SWAR_HI;
        let xd: u64 = word ^ SWAR_DOLLAR;
        let has_d: u64 = xd.wrapping_sub(SWAR_LO) & !xd & SWAR_HI;
        let any: u64 = (has_q | has_b) | has_d;
        if any != 0 {
            return scan + ((any.trailing_zeros() as usize) >> 3);
        }
        scan += 8;
    }
    scan
}

/// Advances `start` past runs of bytes containing neither `#` nor `$` using 16-byte SIMD and 8-byte SWAR.
///
/// # Arguments
///
/// - `&[u8]` - Unquoted value byte slice.
/// - `usize` - Starting byte offset.
///
/// # Returns
///
/// - `usize` - Byte offset at or before the first `#` or `$` in `bytes[start..]`.
#[inline(always)]
fn skip_unquoted_plain_simd(bytes: &[u8], start: usize) -> usize {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    let mut i: usize = start;
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    unsafe {
        let vh: uint8x16_t = vdupq_n_u8(BYTE_HASH);
        let vd: uint8x16_t = vdupq_n_u8(BYTE_DOLLAR);
        while i + 32 <= len {
            let c0: uint8x16_t = vld1q_u8(ptr.add(i));
            let c1: uint8x16_t = vld1q_u8(ptr.add(i + 16));
            let h0: uint8x16_t = vorrq_u8(vceqq_u8(c0, vh), vceqq_u8(c0, vd));
            let h1: uint8x16_t = vorrq_u8(vceqq_u8(c1, vh), vceqq_u8(c1, vd));
            if vmaxvq_u8(vorrq_u8(h0, h1)) != 0 {
                let m0: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                    vreinterpretq_u16_u8(h0),
                )));
                if m0 != 0 {
                    return i + ((m0.trailing_zeros() as usize) >> 2);
                }
                let m1: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                    vreinterpretq_u16_u8(h1),
                )));
                return i + 16 + ((m1.trailing_zeros() as usize) >> 2);
            }
            i += 32;
        }
        while i + 16 <= len {
            let chunk: uint8x16_t = vld1q_u8(ptr.add(i));
            let hit: uint8x16_t = vorrq_u8(vceqq_u8(chunk, vh), vceqq_u8(chunk, vd));
            let mask: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                vreinterpretq_u16_u8(hit),
            )));
            if mask != 0 {
                return i + ((mask.trailing_zeros() as usize) >> 2);
            }
            i += 16;
        }
    }
    #[cfg(target_arch = "x86_64")]
    unsafe {
        let vh: __m128i = _mm_set1_epi8(BYTE_HASH as i8);
        let vd: __m128i = _mm_set1_epi8(BYTE_DOLLAR as i8);
        while i + 32 <= len {
            let c0: __m128i = _mm_loadu_si128(ptr.add(i).cast::<__m128i>());
            let m0: i32 =
                _mm_movemask_epi8(_mm_or_si128(_mm_cmpeq_epi8(c0, vh), _mm_cmpeq_epi8(c0, vd)));
            if m0 != 0 {
                return i + (m0.trailing_zeros() as usize);
            }
            let c1: __m128i = _mm_loadu_si128(ptr.add(i + 16).cast::<__m128i>());
            let m1: i32 =
                _mm_movemask_epi8(_mm_or_si128(_mm_cmpeq_epi8(c1, vh), _mm_cmpeq_epi8(c1, vd)));
            if m1 != 0 {
                return i + 16 + (m1.trailing_zeros() as usize);
            }
            i += 32;
        }
        while i + 16 <= len {
            let chunk: __m128i = _mm_loadu_si128(ptr.add(i).cast::<__m128i>());
            let mask: i32 = _mm_movemask_epi8(_mm_or_si128(
                _mm_cmpeq_epi8(chunk, vh),
                _mm_cmpeq_epi8(chunk, vd),
            ));
            if mask != 0 {
                return i + (mask.trailing_zeros() as usize);
            }
            i += 16;
        }
    }
    #[cfg(target_endian = "little")]
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    while i + 8 <= len {
        let word: u64 = unsafe { ptr.add(i).cast::<u64>().read_unaligned() };
        let xh: u64 = word ^ SWAR_HASH;
        let has_hash: u64 = xh.wrapping_sub(SWAR_LO) & !xh & SWAR_HI;
        let xd: u64 = word ^ SWAR_DOLLAR;
        let has_dollar: u64 = xd.wrapping_sub(SWAR_LO) & !xd & SWAR_HI;
        let any: u64 = has_hash | has_dollar;
        if any != 0 {
            return i + ((any.trailing_zeros() as usize) >> 3);
        }
        i += 8;
    }
    #[cfg(target_endian = "little")]
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    if i + 8 <= len {
        let word: u64 = unsafe { ptr.add(i).cast::<u64>().read_unaligned() };
        let xh: u64 = word ^ SWAR_HASH;
        let has_hash: u64 = xh.wrapping_sub(SWAR_LO) & !xh & SWAR_HI;
        let xd: u64 = word ^ SWAR_DOLLAR;
        let has_dollar: u64 = xd.wrapping_sub(SWAR_LO) & !xd & SWAR_HI;
        let any: u64 = has_hash | has_dollar;
        if any != 0 {
            return i + ((any.trailing_zeros() as usize) >> 3);
        }
        i += 8;
    }
    i
}

/// Scans `bytes[start..]` for the next ASCII LF (`\n`) using 16-byte SIMD and 8-byte SWAR reads.
///
/// # Arguments
///
/// - `&[u8]` - Full `.env` byte buffer.
/// - `usize` - Starting byte offset.
///
/// # Returns
///
/// - `usize` - Index of the next `\n` byte, or `bytes.len()` if none remains.
#[inline(always)]
fn find_lf(bytes: &[u8], start: usize) -> usize {
    find_byte_simd(bytes, start, BYTE_LF, SWAR_LF)
}

/// Rehashes all entries in `entries` into a new power-of-two heap open-addressing table.
///
/// # Arguments
///
/// - `&[u8]` - Backing byte buffer storing key slices.
/// - `&[EnvEntry]` - Stored entries whose key ranges index into `key_buf`.
/// - `&mut BucketTable` - Target bucket table replaced with the rehashed heap table.
/// - `usize` - Requested minimum capacity.
#[cold]
pub(crate) fn rehash_buckets(
    key_buf: &[u8],
    slice: &[EnvEntry],
    buckets: &mut BucketTable,
    new_cap: usize,
) {
    let cap: usize = new_cap.max(INLINE_TAG_CAP * 4).next_power_of_two();
    let mask: usize = cap - 1;
    let mut next: Vec<u32> = vec![0u32; cap];
    let mut idx: usize = 0;
    let len: usize = slice.len();
    while idx < len {
        let entry: &EnvEntry = &slice[idx];
        let key_bytes: &[u8] = &key_buf[entry.key_start as usize..entry.key_end as usize];
        let hash: u64 = hash_key_bytes(key_bytes);
        let mut slot: usize = (hash as usize) & mask;
        while next[slot] != 0 {
            slot = (slot + 1) & mask;
        }
        next[slot] = (idx as u32) + 1;
        idx += 1;
    }
    *buckets = BucketTable::Heap(next);
}

/// Computes a deterministic non-zero 64-bit monotonic fingerprint of a valid `.env` key slice.
///
/// Any strictly increasing sequence of fingerprints guarantees pairwise distinct keys with zero false negatives.
///
/// # Arguments
///
/// - `&[u8]` - Non-empty valid `.env` key byte slice.
///
/// # Returns
///
/// - `u64` - Deterministic non-zero 64-bit fingerprint.
#[inline(always)]
fn key_monotonic_fp(key: &[u8]) -> u64 {
    let len: usize = key.len();
    let ptr: *const u8 = key.as_ptr();
    if len >= 8 {
        u64::from_be(unsafe { ptr.add(len - 8).cast::<u64>().read_unaligned() })
    } else {
        u64::from(unsafe { *ptr })
            | (u64::from(unsafe { *ptr.add(len - 1) }) << 8)
            | ((len as u64) << 16)
    }
}

/// Tests and marks a key in the 512 B 1-word-blocked 3-hash stack Bloom filter.
///
/// Zero false negatives: identical keys always probe identical word and bit positions and return `true`.
///
/// # Arguments
///
/// - `&mut [u64; BLOOM_WORDS]` - Stack-allocated 4,096-bit blocked Bloom filter.
/// - `&[u8]` - Non-empty key byte slice.
///
/// # Returns
///
/// - `bool` - `true` if all three bits were already set (possible duplicate), `false` if guaranteed novel.
#[inline(always)]
fn bloom_check_and_set(bloom: &mut [u64; BLOOM_WORDS], key: &[u8]) -> bool {
    let len: usize = key.len();
    let ptr: *const u8 = key.as_ptr();
    let raw: u64 = if len >= 8 {
        let hi: u64 = unsafe { ptr.add(len - 8).cast::<u64>().read_unaligned() };
        hi ^ (u64::from(unsafe { *ptr }) << 56) ^ (len as u64)
    } else if len >= 4 {
        let lo: u32 = unsafe { ptr.cast::<u32>().read_unaligned() };
        let hi: u32 = unsafe { ptr.add(len - 4).cast::<u32>().read_unaligned() };
        (u64::from(lo) | (u64::from(hi) << 32)) ^ (len as u64)
    } else {
        (u64::from(unsafe { *ptr })
            | (u64::from(unsafe { *ptr.add(len >> 1) }) << 8)
            | (u64::from(unsafe { *ptr.add(len - 1) }) << 16))
            ^ (len as u64)
    };
    let h: u64 = raw.wrapping_mul(BLOOM_HASH_MULT);
    let w_idx: usize = (h >> 58) as usize;
    let mask: u64 =
        (1u64 << ((h >> 52) & 63)) | (1u64 << ((h >> 46) & 63)) | (1u64 << ((h >> 40) & 63));
    let slot: &mut u64 = unsafe { bloom.get_unchecked_mut(w_idx) };
    let old: u64 = *slot;
    *slot = old | mask;
    (old & mask) == mask
}

/// Lazily initializes the 512 B stack Bloom filter on the first non-monotonic key and backfills prior entries.
///
/// # Arguments
///
/// - `&[u8]` - Backing source `.env` byte slice.
/// - `usize` - Base virtual offset of `bytes` inside `entries`.
/// - `&[EnvEntry]` - Previously emitted unique entries to backfill.
/// - `&mut MaybeUninit<[u64; BLOOM_WORDS]>` - Uninitialized stack Bloom storage.
/// - `&[u8]` - Current out-of-order key bytes.
///
/// # Returns
///
/// - `u8` - Next dedup state (`2` if `cur_key` matched an existing Bloom entry, else `1`).
#[cold]
#[inline(never)]
fn activate_lazy_bloom(
    bytes: &[u8],
    base: usize,
    entries: &[EnvEntry],
    bloom_slot: &mut MaybeUninit<[u64; BLOOM_WORDS]>,
    cur_key: &[u8],
) -> u8 {
    let bloom: &mut [u64; BLOOM_WORDS] = bloom_slot.write([0u64; BLOOM_WORDS]);
    for entry in entries {
        let ks: usize = (entry.key_start as usize) - base;
        let ke: usize = (entry.key_end as usize) - base;
        let _: bool = bloom_check_and_set(bloom, unsafe { bytes.get_unchecked(ks..ke) });
    }
    if bloom_check_and_set(bloom, cur_key) {
        2
    } else {
        1
    }
}

/// Certifies uniqueness of `cur_key` via 1-branch monotonic fingerprint tracking with inline Bloom fallback.
///
/// # Arguments
///
/// - `&[u8]` - Source `.env` byte buffer.
/// - `usize` - Base virtual offset of `bytes` inside `entries`.
/// - `&[EnvEntry]` - Previously emitted entries.
/// - `&[u8]` - Newly observed key byte slice.
/// - `&mut MaybeUninit<[u64; BLOOM_WORDS]>` - Stack Bloom filter storage.
/// - `(u64, u8)` - Current `(prev_fp, dedup_state)` kept in scalar registers.
///
/// # Returns
///
/// - `(u64, u8)` - Updated `(prev_fp, dedup_state)`.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
fn cert_key_unique(
    bytes: &[u8],
    base: usize,
    entries: &[EnvEntry],
    cur_key: &[u8],
    bloom_slot: &mut MaybeUninit<[u64; BLOOM_WORDS]>,
    dedup_meta: (u64, u8),
) -> (u64, u8) {
    let (prev_fp, state): (u64, u8) = dedup_meta;
    if state == 0 {
        let fp: u64 = key_monotonic_fp(cur_key);
        if fp > prev_fp {
            return (fp, 0);
        }
        let next_state: u8 = activate_lazy_bloom(bytes, base, entries, bloom_slot, cur_key);
        return (u64::MAX, next_state);
    }
    if state == 1 {
        let bloom: &mut [u64; BLOOM_WORDS] = unsafe { bloom_slot.assume_init_mut() };
        if bloom_check_and_set(bloom, cur_key) {
            return (u64::MAX, 2);
        }
    }
    (u64::MAX, state)
}

/// Materializes a [`LazyIndex`] from raw parsed entries, deduplicating only when `possible_dups` is `true`.
///
/// # Arguments
///
/// - `&[u8]` - Backing byte buffer storing key slices.
/// - `&[EnvEntry]` - Raw parsed entries.
/// - `bool` - When `false`, keys are guaranteed pairwise distinct so key equality checks are skipped.
///
/// # Returns
///
/// - `LazyIndex` - Populated lookup table and optional deduplicated entry list.
#[cold]
pub(crate) fn build_lazy_index(
    key_buf: &[u8],
    raw_entries: &[EnvEntry],
    possible_dups: bool,
) -> LazyIndex {
    let len: usize = raw_entries.len();
    if !possible_dups {
        if len <= INLINE_TAG_CAP {
            let mut tags: [u8; INLINE_TAG_CAP] = [0u8; INLINE_TAG_CAP];
            let mut idx: usize = 0;
            while idx < len {
                let entry: &EnvEntry = unsafe { raw_entries.get_unchecked(idx) };
                let key_bytes: &[u8] = unsafe {
                    key_buf.get_unchecked(entry.key_start as usize..entry.key_end as usize)
                };
                unsafe {
                    *tags.get_unchecked_mut(idx) = tag_single(key_bytes);
                }
                idx += 1;
            }
            return LazyIndex {
                buckets: BucketTable::InlineTags(tags),
                dedup_entries: None,
            };
        }
        let cap: usize = (len * 2).next_power_of_two();
        let mask: usize = cap - 1;
        let mut table: Vec<u32> = vec![0u32; cap];
        let mut idx: usize = 0;
        while idx < len {
            let entry: &EnvEntry = unsafe { raw_entries.get_unchecked(idx) };
            let key_bytes: &[u8] =
                unsafe { key_buf.get_unchecked(entry.key_start as usize..entry.key_end as usize) };
            let mut slot: usize = (hash_key_bytes(key_bytes) as usize) & mask;
            while unsafe { *table.get_unchecked(slot) } != 0 {
                slot = (slot + 1) & mask;
            }
            unsafe {
                *table.get_unchecked_mut(slot) = (idx as u32) + 1;
            }
            idx += 1;
        }
        return LazyIndex {
            buckets: BucketTable::Heap(table),
            dedup_entries: None,
        };
    }
    let mut dedup: Vec<EnvEntry> = Vec::with_capacity(len);
    let mut buckets: BucketTable = if len <= INLINE_TAG_CAP {
        BucketTable::InlineTags([0u8; INLINE_TAG_CAP])
    } else {
        BucketTable::Heap(vec![0u32; (len * 2).next_power_of_two()])
    };
    let mut idx: usize = 0;
    while idx < len {
        let entry: &EnvEntry = unsafe { raw_entries.get_unchecked(idx) };
        upsert_buckets_exact(
            key_buf,
            &mut dedup,
            &mut buckets,
            entry.key_start as usize,
            entry.key_end as usize,
            entry.val_start as usize,
            entry.val_end as usize,
        );
        idx += 1;
    }
    let dedup_entries: Option<Vec<EnvEntry>> = if dedup.len() == len {
        None
    } else {
        Some(dedup)
    };
    LazyIndex {
        buckets,
        dedup_entries,
    }
}

/// Resolves the stored `(val_start, val_end)` range for an exact `key_bytes` lookup.
///
/// # Arguments
///
/// - `&[u8]` - Backing byte buffer storing key slices.
/// - `&[EnvEntry]` - Stored entries slice.
/// - `&BucketTable` - Inline tag table or heap open-addressing index.
/// - `&[u8]` - Exact key bytes to look up.
///
/// # Returns
///
/// - `Option<(usize, usize)>` - Value range if found.
#[inline(always)]
pub(crate) fn lookup_buckets_exact(
    key_buf: &[u8],
    slice: &[EnvEntry],
    buckets: &BucketTable,
    key_bytes: &[u8],
) -> Option<(usize, usize)> {
    match buckets {
        BucketTable::InlineTags(tags) => {
            let tag: u8 = tag_single(key_bytes);
            let idx: usize = EnvConfig::find_in_tags_single(tags, slice, key_buf, key_bytes, tag)?;
            let entry: &EnvEntry = unsafe { slice.get_unchecked(idx) };
            Some((entry.val_start as usize, entry.val_end as usize))
        }
        BucketTable::Heap(table) => {
            let hash: u64 = hash_key_bytes(key_bytes);
            let mask: usize = table.len() - 1;
            let mut slot: usize = (hash as usize) & mask;
            loop {
                let raw: u32 = unsafe { *table.get_unchecked(slot) };
                if raw == 0 {
                    return None;
                }
                let entry: &EnvEntry = unsafe { slice.get_unchecked((raw - 1) as usize) };
                if unsafe {
                    key_buf.get_unchecked(entry.key_start as usize..entry.key_end as usize)
                } == key_bytes
                {
                    return Some((entry.val_start as usize, entry.val_end as usize));
                }
                slot = (slot + 1) & mask;
            }
        }
    }
}

/// Inserts or updates a `(key, value)` range inside `(entries, buckets)` backed by `key_buf`.
///
/// # Arguments
///
/// - `&[u8]` - Backing byte buffer storing key slices.
/// - `&mut Vec<EnvEntry>` - Entry storage to append or update.
/// - `&mut BucketTable` - Inline tag table or heap open-addressing index.
/// - `usize` - Key start byte offset inside `key_buf`.
/// - `usize` - Key end byte offset inside `key_buf`.
/// - `usize` - Value start virtual byte offset.
/// - `usize` - Value end virtual byte offset.
#[inline(always)]
pub(crate) fn upsert_buckets_exact(
    key_buf: &[u8],
    entries: &mut Vec<EnvEntry>,
    buckets: &mut BucketTable,
    key_start: usize,
    key_end: usize,
    val_start: usize,
    val_end: usize,
) {
    let rehash_to: usize = match buckets {
        BucketTable::InlineTags(_) => {
            if entries.len() >= INLINE_TAG_CAP {
                INLINE_TAG_CAP * 4
            } else {
                0
            }
        }
        BucketTable::Heap(table) => {
            if (entries.len() + 1) * 2 > table.len() {
                table.len() * 2
            } else {
                0
            }
        }
    };
    if rehash_to != 0 {
        rehash_buckets(key_buf, entries.as_slice(), buckets, rehash_to);
    }
    let key_bytes: &[u8] = unsafe { key_buf.get_unchecked(key_start..key_end) };
    match buckets {
        BucketTable::InlineTags(tags) => {
            let tag: u8 = tag_single(key_bytes);
            let slice: &[EnvEntry] = entries.as_slice();
            if let Some(existing_idx) =
                EnvConfig::find_in_tags_single(tags, slice, key_buf, key_bytes, tag)
            {
                let entry: &mut EnvEntry = unsafe { entries.get_unchecked_mut(existing_idx) };
                entry.val_start = val_start as u32;
                entry.val_end = val_end as u32;
                return;
            }
            let idx: usize = entries.len();
            entries.push(EnvEntry {
                key_start: key_start as u32,
                key_end: key_end as u32,
                val_start: val_start as u32,
                val_end: val_end as u32,
            });
            unsafe {
                *tags.get_unchecked_mut(idx) = tag;
            }
        }
        BucketTable::Heap(table) => {
            let key_hash: u64 = hash_key_bytes(key_bytes);
            let mask: usize = table.len() - 1;
            let mut slot: usize = (key_hash as usize) & mask;
            loop {
                let raw: u32 = unsafe { *table.get_unchecked(slot) };
                if raw == 0 {
                    let entry_idx: usize = entries.len();
                    entries.push(EnvEntry {
                        key_start: key_start as u32,
                        key_end: key_end as u32,
                        val_start: val_start as u32,
                        val_end: val_end as u32,
                    });
                    unsafe {
                        *table.get_unchecked_mut(slot) = (entry_idx as u32) + 1;
                    }
                    return;
                }
                let entry: &mut EnvEntry = unsafe { entries.get_unchecked_mut((raw - 1) as usize) };
                if unsafe {
                    key_buf.get_unchecked(entry.key_start as usize..entry.key_end as usize)
                } == key_bytes
                {
                    entry.val_start = val_start as u32;
                    entry.val_end = val_end as u32;
                    return;
                }
                slot = (slot + 1) & mask;
            }
        }
    }
}

/// Packs two groups of four 16-byte NEON comparison masks into two 64-bit bitmasks in one final `vpaddq_u8`.
///
/// # Arguments
///
/// - `[uint8x16_t; 4]` - First four 16-byte masks (bytes `0..64`).
/// - `[uint8x16_t; 4]` - Second four 16-byte masks (bytes `0..64`).
/// - `uint8x16_t` - Per-lane bit weights `[1, 2, ..., 128, 1, 2, ..., 128]`.
///
/// # Returns
///
/// - `(u64, u64)` - Pair of 64-bit bitmasks `(mask_a, mask_b)`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
unsafe fn neon_movemask_64_pair(
    a: [uint8x16_t; 4],
    b: [uint8x16_t; 4],
    weights: uint8x16_t,
) -> (u64, u64) {
    unsafe {
        let ta0: uint8x16_t = vpaddq_u8(vandq_u8(a[0], weights), vandq_u8(a[1], weights));
        let ta1: uint8x16_t = vpaddq_u8(vandq_u8(a[2], weights), vandq_u8(a[3], weights));
        let ta2: uint8x16_t = vpaddq_u8(ta0, ta1);
        let tb0: uint8x16_t = vpaddq_u8(vandq_u8(b[0], weights), vandq_u8(b[1], weights));
        let tb1: uint8x16_t = vpaddq_u8(vandq_u8(b[2], weights), vandq_u8(b[3], weights));
        let tb2: uint8x16_t = vpaddq_u8(tb0, tb1);
        let packed: uint8x16_t = vpaddq_u8(ta2, tb2);
        let pair: uint64x2_t = vreinterpretq_u64_u8(packed);
        (vgetq_lane_u64::<0>(pair), vgetq_lane_u64::<1>(pair))
    }
}

/// Packs four inverted 16-byte NEON masks (`0x00` = flagged, `0xFF` = clear) into one 64-bit bitmask.
///
/// # Arguments
///
/// - `[uint8x16_t; 4]` - Four 16-byte masks where `0x00` lanes denote flagged bytes.
/// - `uint8x16_t` - Per-lane bit weights `[1, 2, ..., 128, 1, 2, ..., 128]`.
///
/// # Returns
///
/// - `u64` - 64-bit bitmask of zero lanes.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn neon_zero_mask_64(m: [uint8x16_t; 4], weights: uint8x16_t) -> u64 {
    unsafe {
        let p0: uint8x16_t = vpaddq_u8(vbicq_u8(weights, m[0]), vbicq_u8(weights, m[1]));
        let p1: uint8x16_t = vpaddq_u8(vbicq_u8(weights, m[2]), vbicq_u8(weights, m[3]));
        let p2: uint8x16_t = vpaddq_u8(p0, p1);
        vgetq_lane_u64::<0>(vreinterpretq_u64_u8(vpaddq_u8(p2, p2)))
    }
}

/// Computes the 64-bit `non_plain_mask` for a 64-byte block known to contain at least one non-clean byte.
///
/// Fast-paths contiguous plain unquoted characters (`0x28..=0x7E` plus `\n`, covering URLs, paths,
/// emails, dates, and symbols) in 3 NEON ALU ops per 16 bytes before falling back to the nibble LUT.
///
/// # Arguments
///
/// - `*const u8` - Pointer to at least 64 readable bytes.
/// - `uint8x16_t` - Broadcast `\n` vector.
/// - `uint8x16_t` - Broadcast `0x0F` low-nibble mask.
/// - `uint8x16_t` - Broadcast `1` shift base vector.
/// - `uint8x16_t` - Preloaded `NEON_BIT_WEIGHTS` vector.
///
/// # Returns
///
/// - `u64` - Bitmask with bit `i` set iff byte `i` is outside plain unquoted `.env` characters.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn scan_non_plain_64_neon(
    ptr: *const u8,
    v_lf: uint8x16_t,
    m0f: uint8x16_t,
    v_one: uint8x16_t,
    weights: uint8x16_t,
) -> u64 {
    unsafe {
        let v0: uint8x16_t = vld1q_u8(ptr);
        let v1: uint8x16_t = vld1q_u8(ptr.add(16));
        let v2: uint8x16_t = vld1q_u8(ptr.add(32));
        let v3: uint8x16_t = vld1q_u8(ptr.add(48));
        let v_lo: uint8x16_t = vdupq_n_u8(NEON_PLAIN_CONTIG_LO);
        let v_span: uint8x16_t = vdupq_n_u8(NEON_PLAIN_CONTIG_SPAN);
        let q0: uint8x16_t = vorrq_u8(vceqq_u8(v0, v_lf), vcleq_u8(vsubq_u8(v0, v_lo), v_span));
        let q1: uint8x16_t = vorrq_u8(vceqq_u8(v1, v_lf), vcleq_u8(vsubq_u8(v1, v_lo), v_span));
        let q2: uint8x16_t = vorrq_u8(vceqq_u8(v2, v_lf), vcleq_u8(vsubq_u8(v2, v_lo), v_span));
        let q3: uint8x16_t = vorrq_u8(vceqq_u8(v3, v_lf), vcleq_u8(vsubq_u8(v3, v_lo), v_span));
        if vminvq_u8(vandq_u8(vandq_u8(q0, q1), vandq_u8(q2, q3))) == 0xFF {
            return 0;
        }
        let plain_lo: uint8x16_t = vld1q_u8(NEON_PLAIN_LO.as_ptr());
        let p0: uint8x16_t = vtstq_u8(
            vqtbl1q_u8(plain_lo, vandq_u8(v0, m0f)),
            vshlq_u8(v_one, vreinterpretq_s8_u8(vshrq_n_u8::<4>(v0))),
        );
        let p1: uint8x16_t = vtstq_u8(
            vqtbl1q_u8(plain_lo, vandq_u8(v1, m0f)),
            vshlq_u8(v_one, vreinterpretq_s8_u8(vshrq_n_u8::<4>(v1))),
        );
        let p2: uint8x16_t = vtstq_u8(
            vqtbl1q_u8(plain_lo, vandq_u8(v2, m0f)),
            vshlq_u8(v_one, vreinterpretq_s8_u8(vshrq_n_u8::<4>(v2))),
        );
        let p3: uint8x16_t = vtstq_u8(
            vqtbl1q_u8(plain_lo, vandq_u8(v3, m0f)),
            vshlq_u8(v_one, vreinterpretq_s8_u8(vshrq_n_u8::<4>(v3))),
        );
        if vminvq_u8(vandq_u8(vandq_u8(p0, p1), vandq_u8(p2, p3))) == 0xFF {
            return 0;
        }
        neon_zero_mask_64([p0, p1, p2, p3], weights)
    }
}

/// Scans 64 contiguous bytes in one NEON pass into `(lf_mask, eq_mask, non_clean_mask)`.
///
/// `non_clean_mask` has bit `i` set iff byte `i` is outside `[A-Za-z0-9_=\n]`; when all 64 bytes
/// are clean, `non_clean_mask` is returned as `0` without executing a third movemask.
///
/// # Arguments
///
/// - `*const u8` - Pointer to at least 64 readable bytes.
/// - `(uint8x16_t, uint8x16_t, uint8x16_t)` - Preloaded `(v_lf, v_eq, m0f)` vectors.
/// - `(uint8x16_t, uint8x16_t, uint8x16_t)` - Preloaded `(v_one, clean_lo, weights)` vectors.
///
/// # Returns
///
/// - `(u64, u64, u64)` - `(lf_mask, eq_mask, non_clean_mask)`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn scan_block_64_neon(
    ptr: *const u8,
    delims: (uint8x16_t, uint8x16_t, uint8x16_t),
    luts: (uint8x16_t, uint8x16_t, uint8x16_t),
) -> (u64, u64, u64) {
    let (v_lf, v_eq, m0f): (uint8x16_t, uint8x16_t, uint8x16_t) = delims;
    let (v_one, clean_lo, weights): (uint8x16_t, uint8x16_t, uint8x16_t) = luts;
    unsafe {
        let v0: uint8x16_t = vld1q_u8(ptr);
        let v1: uint8x16_t = vld1q_u8(ptr.add(16));
        let v2: uint8x16_t = vld1q_u8(ptr.add(32));
        let v3: uint8x16_t = vld1q_u8(ptr.add(48));
        let (lf, eq): (u64, u64) = neon_movemask_64_pair(
            [
                vceqq_u8(v0, v_lf),
                vceqq_u8(v1, v_lf),
                vceqq_u8(v2, v_lf),
                vceqq_u8(v3, v_lf),
            ],
            [
                vceqq_u8(v0, v_eq),
                vceqq_u8(v1, v_eq),
                vceqq_u8(v2, v_eq),
                vceqq_u8(v3, v_eq),
            ],
            weights,
        );
        let c0: uint8x16_t = vtstq_u8(
            vqtbl1q_u8(clean_lo, vandq_u8(v0, m0f)),
            vshlq_u8(v_one, vreinterpretq_s8_u8(vshrq_n_u8::<4>(v0))),
        );
        let c1: uint8x16_t = vtstq_u8(
            vqtbl1q_u8(clean_lo, vandq_u8(v1, m0f)),
            vshlq_u8(v_one, vreinterpretq_s8_u8(vshrq_n_u8::<4>(v1))),
        );
        let c2: uint8x16_t = vtstq_u8(
            vqtbl1q_u8(clean_lo, vandq_u8(v2, m0f)),
            vshlq_u8(v_one, vreinterpretq_s8_u8(vshrq_n_u8::<4>(v2))),
        );
        let c3: uint8x16_t = vtstq_u8(
            vqtbl1q_u8(clean_lo, vandq_u8(v3, m0f)),
            vshlq_u8(v_one, vreinterpretq_s8_u8(vshrq_n_u8::<4>(v3))),
        );
        let non_clean: u64 = if vminvq_u8(vandq_u8(vandq_u8(c0, c1), vandq_u8(c2, c3))) == 0xFF {
            0
        } else {
            neon_zero_mask_64([c0, c1, c2, c3], weights)
        };
        (lf, eq, non_clean)
    }
}

/// Scans 16 contiguous bytes in one SSE2 pass and packs `(lf, eq, non_clean)` 16-bit masks into a `u64`.
///
/// # Arguments
///
/// - `*const u8` - Pointer to at least 16 readable bytes.
///
/// # Returns
///
/// - `u64` - Packed `(lf | (eq << 16) | (non_clean << 32))` structural bitmasks.
#[cfg(target_arch = "x86_64")]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn scan_block_16(ptr: *const u8) -> u64 {
    unsafe {
        let v: __m128i = _mm_loadu_si128(ptr.cast::<__m128i>());
        let e_lf: __m128i = _mm_cmpeq_epi8(v, _mm_set1_epi8(BYTE_LF as i8));
        let e_eq: __m128i = _mm_cmpeq_epi8(v, _mm_set1_epi8(BYTE_EQ as i8));
        let lf: u64 = _mm_movemask_epi8(e_lf) as u64;
        let eq: u64 = _mm_movemask_epi8(e_eq) as u64;
        let is_digit: __m128i = _mm_and_si128(
            _mm_cmpgt_epi8(v, _mm_set1_epi8(SSE2_BELOW_ZERO)),
            _mm_cmpgt_epi8(_mm_set1_epi8(SSE2_ABOVE_NINE), v),
        );
        let lower: __m128i = _mm_or_si128(v, _mm_set1_epi8(ASCII_CASE_BIT as i8));
        let is_alpha: __m128i = _mm_and_si128(
            _mm_cmpgt_epi8(lower, _mm_set1_epi8(SSE2_BELOW_LOWER_A)),
            _mm_cmpgt_epi8(_mm_set1_epi8(SSE2_ABOVE_LOWER_Z), lower),
        );
        let is_under: __m128i = _mm_cmpeq_epi8(v, _mm_set1_epi8(BYTE_UNDERSCORE as i8));
        let clean: u64 = _mm_movemask_epi8(_mm_or_si128(
            _mm_or_si128(_mm_or_si128(is_digit, is_alpha), is_under),
            _mm_or_si128(e_lf, e_eq),
        )) as u64;
        let non_clean: u64 = (!clean) & 0xFFFF;
        lf | (eq << 16) | (non_clean << 32)
    }
}

/// Scans 64 contiguous bytes in one SSE2 pass into `(lf_mask, eq_mask, non_clean_mask)`.
///
/// # Arguments
///
/// - `*const u8` - Pointer to at least 64 readable bytes.
///
/// # Returns
///
/// - `(u64, u64, u64)` - `(lf_mask, eq_mask, non_clean_mask)`.
#[cfg(target_arch = "x86_64")]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn scan_block_64(ptr: *const u8) -> (u64, u64, u64) {
    unsafe {
        let w0: u64 = scan_block_16(ptr);
        let w1: u64 = scan_block_16(ptr.add(16));
        let w2: u64 = scan_block_16(ptr.add(32));
        let w3: u64 = scan_block_16(ptr.add(48));
        let lf: u64 =
            (w0 & 0xFFFF) | ((w1 & 0xFFFF) << 16) | ((w2 & 0xFFFF) << 32) | ((w3 & 0xFFFF) << 48);
        let eq: u64 = ((w0 >> 16) & 0xFFFF)
            | (((w1 >> 16) & 0xFFFF) << 16)
            | (((w2 >> 16) & 0xFFFF) << 32)
            | (((w3 >> 16) & 0xFFFF) << 48);
        let non_clean: u64 = ((w0 >> 32) & 0xFFFF)
            | (((w1 >> 32) & 0xFFFF) << 16)
            | (((w2 >> 32) & 0xFFFF) << 32)
            | (((w3 >> 32) & 0xFFFF) << 48);
        (lf, eq, non_clean)
    }
}

/// Computes the 16-bit `non_plain` mask for 16 bytes on `x86_64` SSE2.
///
/// # Arguments
///
/// - `*const u8` - Pointer to at least 16 readable bytes.
///
/// # Returns
///
/// - `u64` - 16-bit mask with bit `i` set iff byte `i` is outside plain unquoted `.env` characters.
#[cfg(target_arch = "x86_64")]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn scan_non_plain_16_sse2(ptr: *const u8) -> u64 {
    unsafe {
        let v: __m128i = _mm_loadu_si128(ptr.cast::<__m128i>());
        let e_lf: __m128i = _mm_cmpeq_epi8(v, _mm_set1_epi8(BYTE_LF as i8));
        let in_vis: __m128i = _mm_and_si128(
            _mm_cmpgt_epi8(v, _mm_set1_epi8(SSE2_ASCII_SPACE)),
            _mm_cmpgt_epi8(_mm_set1_epi8(SSE2_ASCII_DEL), v),
        );
        let bad_p: __m128i = _mm_or_si128(
            _mm_or_si128(
                _mm_cmpeq_epi8(v, _mm_set1_epi8(BYTE_DQUOTE as i8)),
                _mm_cmpeq_epi8(v, _mm_set1_epi8(BYTE_HASH as i8)),
            ),
            _mm_or_si128(
                _mm_cmpeq_epi8(v, _mm_set1_epi8(BYTE_DOLLAR as i8)),
                _mm_cmpeq_epi8(v, _mm_set1_epi8(BYTE_SQUOTE as i8)),
            ),
        );
        let plain: u64 =
            _mm_movemask_epi8(_mm_or_si128(e_lf, _mm_andnot_si128(bad_p, in_vis))) as u64;
        (!plain) & 0xFFFF
    }
}

/// Computes the 64-bit `non_plain_mask` for a 64-byte block on `x86_64` SSE2.
///
/// # Arguments
///
/// - `*const u8` - Pointer to at least 64 readable bytes.
///
/// # Returns
///
/// - `u64` - Bitmask with bit `i` set iff byte `i` is outside plain unquoted `.env` characters.
#[cfg(target_arch = "x86_64")]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn scan_non_plain_64_sse2(ptr: *const u8) -> u64 {
    unsafe {
        let p0: u64 = scan_non_plain_16_sse2(ptr);
        let p1: u64 = scan_non_plain_16_sse2(ptr.add(16));
        let p2: u64 = scan_non_plain_16_sse2(ptr.add(32));
        let p3: u64 = scan_non_plain_16_sse2(ptr.add(48));
        p0 | (p1 << 16) | (p2 << 32) | (p3 << 48)
    }
}

/// Expands `$VAR` and `${VAR}` references directly into `sink`'s expanded storage without intermediate allocations.
///
/// # Arguments
///
/// - `&str` - Raw or unescaped string slice containing at least one `$`.
/// - `usize` - Byte offset of the first `$` in `raw`.
/// - `&mut S` - Destination sink providing variable lookup and expansion storage.
#[inline(always)]
fn interpolate_into_sink<S>(raw: &str, first_dollar: usize, sink: &mut S)
where
    S: DotenvSink,
{
    let bytes: &[u8] = raw.as_bytes();
    let len: usize = bytes.len();
    let mut lit_start: usize = 0;
    let mut i: usize = first_dollar;
    while i < len {
        i = find_byte_simd(bytes, i, BYTE_DOLLAR, SWAR_DOLLAR);
        if i >= len {
            break;
        }
        if i + 1 < len && unsafe { *bytes.get_unchecked(i + 1) } == BYTE_LBRACE {
            let end_brace: usize = find_byte_simd(bytes, i + 2, BYTE_RBRACE, SWAR_RBRACE);
            if end_brace < len {
                sink.push_expanded_str(unsafe { raw.get_unchecked(lit_start..i) });
                let inner: &str = unsafe { raw.get_unchecked(i + 2..end_brace) };
                let inner_bytes: &[u8] = inner.as_bytes();
                let inner_len: usize = inner_bytes.len();
                let mut split: usize = 0;
                while split < inner_len
                    && inner_bytes[split] != BYTE_COLON
                    && inner_bytes[split] != BYTE_DASH
                {
                    split += 1;
                }
                if split < inner_len && inner_bytes[split] == BYTE_DASH {
                    let var_name: &str = unsafe { inner.get_unchecked(..split) };
                    let default_val: &str = unsafe { inner.get_unchecked(split + 1..) };
                    if !sink.append_var(var_name, false) {
                        sink.push_expanded_str(default_val);
                    }
                } else if split + 1 < inner_len && inner_bytes[split + 1] == BYTE_DASH {
                    let var_name: &str = unsafe { inner.get_unchecked(..split) };
                    let default_val: &str = unsafe { inner.get_unchecked(split + 2..) };
                    if !sink.append_var(var_name, true) {
                        sink.push_expanded_str(default_val);
                    }
                } else {
                    let _: bool = sink.append_var(inner, false);
                }
                i = end_brace + 1;
                lit_start = i;
                continue;
            }
        } else if i + 1 < len {
            let next_b: u8 = unsafe { *bytes.get_unchecked(i + 1) };
            if next_b.is_ascii_alphabetic() || next_b == BYTE_UNDERSCORE {
                sink.push_expanded_str(unsafe { raw.get_unchecked(lit_start..i) });
                let start: usize = i + 1;
                let mut end: usize = start + 1;
                while end < len && KEY_CONT_LUT[unsafe { *bytes.get_unchecked(end) } as usize] {
                    end += 1;
                }
                let var_name: &str = unsafe { raw.get_unchecked(start..end) };
                let _: bool = sink.append_var(var_name, false);
                i = end;
                lit_start = i;
                continue;
            }
        }
        i += 1;
    }
    if lit_start < len {
        sink.push_expanded_str(unsafe { raw.get_unchecked(lit_start..) });
    }
}

/// Fused single-pass SIMD unescaper for a double-quoted `.env` value once the first `\` is encountered at `first_bslash`.
///
/// Copies `rest[..first_bslash]` verbatim and streams clean 16-byte SIMD chunks directly to `dst`
/// while handling escapes until the closing unescaped `"` is reached.
///
/// # Arguments
///
/// - `&str` - Slice starting after the opening `"`.
/// - `usize` - Offset of the first `\` byte inside `rest`.
/// - `usize` - Earliest `$` offset seen before `first_bslash`, or `usize::MAX`.
/// - `*mut u8` - Destination pointer with at least `rest.len()` writable bytes.
///
/// # Returns
///
/// - `Option<(usize, usize)>` - `Some((written_len, first_dollar_or_max))` if closed by `"`, else `None`.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn unescape_dq_single_pass(
    rest: &str,
    first_bslash: usize,
    init_dollar: usize,
    dst: *mut u8,
) -> Option<(usize, usize)> {
    let bytes: &[u8] = rest.as_bytes();
    let len: usize = bytes.len();
    let src: *const u8 = bytes.as_ptr();
    let mut written: usize = first_bslash;
    if first_bslash > 0 {
        unsafe {
            copy_nonoverlapping(src, dst, first_bslash);
        }
    }
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    let (vq, vb, vd): (uint8x16_t, uint8x16_t, uint8x16_t) = unsafe {
        (
            vdupq_n_u8(BYTE_DQUOTE),
            vdupq_n_u8(BYTE_BSLASH),
            vdupq_n_u8(BYTE_DOLLAR),
        )
    };
    #[cfg(target_arch = "x86_64")]
    let (vq, vb, vd): (__m128i, __m128i, __m128i) = unsafe {
        (
            _mm_set1_epi8(BYTE_DQUOTE as i8),
            _mm_set1_epi8(BYTE_BSLASH as i8),
            _mm_set1_epi8(BYTE_DOLLAR as i8),
        )
    };
    let mut unesc_first_dollar: usize = init_dollar;
    let mut hit: usize = first_bslash;
    loop {
        let b: u8 = unsafe { *src.add(hit) };
        if b == BYTE_DQUOTE {
            return Some((written, unesc_first_dollar));
        }
        let mut cur: usize = if b == BYTE_BSLASH {
            if hit + 1 >= len {
                return None;
            }
            let esc_b: u8 = unsafe { *src.add(hit + 1) };
            if esc_b < BYTE_UTF8_MIN {
                match esc_b {
                    b'n' => {
                        unsafe {
                            *dst.add(written) = BYTE_LF;
                        }
                        written += 1;
                    }
                    b'r' => {
                        unsafe {
                            *dst.add(written) = BYTE_CR;
                        }
                        written += 1;
                    }
                    b't' => {
                        unsafe {
                            *dst.add(written) = b'\t';
                        }
                        written += 1;
                    }
                    b'"' => {
                        unsafe {
                            *dst.add(written) = BYTE_DQUOTE;
                        }
                        written += 1;
                    }
                    b'\\' => {
                        unsafe {
                            *dst.add(written) = BYTE_BSLASH;
                        }
                        written += 1;
                    }
                    b'$' => {
                        unsafe {
                            *dst.add(written) = BYTE_BSLASH;
                        }
                        written += 1;
                        unesc_first_dollar = unesc_first_dollar.min(written);
                        unsafe {
                            *dst.add(written) = BYTE_DOLLAR;
                        }
                        written += 1;
                    }
                    other => {
                        unsafe {
                            *dst.add(written) = other;
                        }
                        written += 1;
                    }
                }
                hit + 2
            } else {
                let esc_ch: char = unsafe { rest.get_unchecked(hit + 1..) }
                    .chars()
                    .next()
                    .unwrap_or_default();
                let ch_len: usize = esc_ch.len_utf8();
                unsafe {
                    copy_nonoverlapping(src.add(hit + 1), dst.add(written), ch_len);
                }
                written += ch_len;
                hit + 1 + ch_len
            }
        } else {
            unesc_first_dollar = unesc_first_dollar.min(written);
            unsafe {
                *dst.add(written) = b;
            }
            written += 1;
            hit + 1
        };
        let mut found_hit: bool = false;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        while cur + 16 <= len {
            let chunk: uint8x16_t = unsafe { vld1q_u8(src.add(cur)) };
            let mask: u64 = unsafe {
                let h: uint8x16_t = vorrq_u8(
                    vorrq_u8(vceqq_u8(chunk, vq), vceqq_u8(chunk, vb)),
                    vceqq_u8(chunk, vd),
                );
                vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(vreinterpretq_u16_u8(
                    h,
                ))))
            };
            if mask == 0 {
                unsafe {
                    vst1q_u8(dst.add(written), chunk);
                }
                written += 16;
                cur += 16;
                continue;
            }
            let lane: usize = (mask.trailing_zeros() as usize) >> 2;
            if lane > 0 {
                unsafe {
                    copy_nonoverlapping(src.add(cur), dst.add(written), lane);
                }
                written += lane;
            }
            hit = cur + lane;
            found_hit = true;
            break;
        }
        #[cfg(target_arch = "x86_64")]
        while cur + 16 <= len {
            let chunk: __m128i = unsafe { _mm_loadu_si128(src.add(cur).cast::<__m128i>()) };
            let mask: i32 = unsafe {
                _mm_movemask_epi8(_mm_or_si128(
                    _mm_or_si128(_mm_cmpeq_epi8(chunk, vq), _mm_cmpeq_epi8(chunk, vb)),
                    _mm_cmpeq_epi8(chunk, vd),
                ))
            };
            if mask == 0 {
                unsafe {
                    _mm_storeu_si128(dst.add(written).cast::<__m128i>(), chunk);
                }
                written += 16;
                cur += 16;
                continue;
            }
            let lane: usize = mask.trailing_zeros() as usize;
            if lane > 0 {
                unsafe {
                    copy_nonoverlapping(src.add(cur), dst.add(written), lane);
                }
                written += lane;
            }
            hit = cur + lane;
            found_hit = true;
            break;
        }
        if found_hit {
            continue;
        }
        while cur < len {
            let nb: u8 = unsafe { *src.add(cur) };
            if nb == BYTE_DQUOTE || nb == BYTE_BSLASH || nb == BYTE_DOLLAR {
                hit = cur;
                found_hit = true;
                break;
            }
            unsafe {
                *dst.add(written) = nb;
            }
            written += 1;
            cur += 1;
        }
        if !found_hit {
            return None;
        }
    }
}

/// Parses a double-quoted value supporting `\n`, `\r`, `\t`, `\"`, `\\`, and `$VAR` interpolation.
///
/// Returns zero-copy range `(val_start, val_end)` when no escapes or `$` are present, and switches
/// immediately to single-pass stack-buffered SIMD unescaping on the first `\` byte.
///
/// # Arguments
///
/// - `&str` - Slice starting after the opening `"`.
/// - `usize` - Starting virtual offset of `rest`.
/// - `usize` - 1-based line number for error reporting.
/// - `&mut S` - Destination sink for variable expansion.
///
/// # Returns
///
/// - `Result<(usize, usize), EnvError>` - Virtual `(val_start, val_end)` range or syntax error.
#[inline(always)]
fn parse_double_quoted_into<S>(
    rest: &str,
    rest_off: usize,
    line_no: usize,
    sink: &mut S,
) -> Result<(usize, usize), EnvError>
where
    S: DotenvSink,
{
    let bytes: &[u8] = rest.as_bytes();
    let len: usize = bytes.len();
    let mut scan: usize = 0;
    let mut first_dollar: usize = usize::MAX;
    while scan < len {
        scan = find_dq_special_simd(bytes, scan);
        if scan >= len {
            break;
        }
        let b: u8 = unsafe { *bytes.get_unchecked(scan) };
        if b == BYTE_DQUOTE {
            if first_dollar == usize::MAX {
                return Ok((rest_off, rest_off + scan));
            }
            let val_start: usize = sink.expanded_pos();
            interpolate_into_sink(unsafe { rest.get_unchecked(..scan) }, first_dollar, sink);
            return Ok((val_start, sink.expanded_pos()));
        }
        if b == BYTE_BSLASH {
            let val_start: usize = sink.expanded_pos();
            if len <= 512 {
                let mut stack_buf: [MaybeUninit<u8>; 512] = [MaybeUninit::uninit(); 512];
                let stack_ptr: *mut u8 = stack_buf.as_mut_ptr().cast::<u8>();
                let Some((written, unesc_first_dollar)) =
                    (unsafe { unescape_dq_single_pass(rest, scan, first_dollar, stack_ptr) })
                else {
                    return Err(EnvError::InvalidSyntax {
                        line: line_no,
                        detail: ERR_UNCLOSED_QUOTE.to_owned(),
                    });
                };
                let unescaped: &str = unsafe {
                    str::from_utf8_unchecked(from_raw_parts(stack_ptr.cast_const(), written))
                };
                if unesc_first_dollar != usize::MAX {
                    interpolate_into_sink(unescaped, unesc_first_dollar, sink);
                } else {
                    sink.push_expanded_str(unescaped);
                }
            } else {
                let mut heap_buf: Vec<u8> = Vec::with_capacity(len);
                let Some((written, unesc_first_dollar)) = (unsafe {
                    unescape_dq_single_pass(rest, scan, first_dollar, heap_buf.as_mut_ptr())
                }) else {
                    return Err(EnvError::InvalidSyntax {
                        line: line_no,
                        detail: ERR_UNCLOSED_QUOTE.to_owned(),
                    });
                };
                unsafe {
                    heap_buf.set_len(written);
                }
                let unescaped: &str = unsafe { str::from_utf8_unchecked(&heap_buf) };
                if unesc_first_dollar != usize::MAX {
                    interpolate_into_sink(unescaped, unesc_first_dollar, sink);
                } else {
                    sink.push_expanded_str(unescaped);
                }
            }
            return Ok((val_start, sink.expanded_pos()));
        }
        if b == BYTE_DOLLAR {
            first_dollar = first_dollar.min(scan);
        }
        scan += 1;
    }
    Err(EnvError::InvalidSyntax {
        line: line_no,
        detail: ERR_UNCLOSED_QUOTE.to_owned(),
    })
}

/// Scans an unquoted `.env` value in one SWAR-accelerated pass for `" #"` comments and `$`.
///
/// # Arguments
///
/// - `&str` - Trimmed-start unquoted value slice.
///
/// # Returns
///
/// - `(usize, usize)` - `(trimmed_end_offset, first_dollar_offset_or_max)`.
#[inline(always)]
fn scan_unquoted_value(val: &str) -> (usize, usize) {
    let bytes: &[u8] = val.as_bytes();
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    let mut end: usize = len;
    let mut first_dollar: usize = if unsafe { *ptr } == BYTE_DOLLAR {
        0
    } else {
        usize::MAX
    };
    let mut i: usize = skip_unquoted_plain_simd(bytes, 1);
    while i < len {
        let b: u8 = unsafe { *ptr.add(i) };
        if b == BYTE_HASH && unsafe { *ptr.add(i - 1) } == BYTE_SPACE {
            end = i - 1;
            break;
        }
        if b == BYTE_DOLLAR {
            first_dollar = first_dollar.min(i);
        }
        i += 1;
    }
    while unsafe { *ptr.add(end - 1) }.is_ascii_whitespace() {
        end -= 1;
    }
    if unsafe { *ptr.add(end - 1) } >= BYTE_UTF8_MIN {
        end = unsafe { val.get_unchecked(..end) }.trim_end().len();
    }
    (end, first_dollar)
}

/// Records one parsed entry into `sink`, bypassing hash-table probing while `sink` is unindexed.
///
/// # Arguments
///
/// - `(&[u8], usize)` - Source `.env` byte buffer and its base virtual offset inside `sink`.
/// - `(usize, usize)` - Key `(start, end)` byte range inside `bytes`.
/// - `(usize, usize)` - Virtual value `(start, end)` byte range.
/// - `bool` - Whether `sink` is already eagerly indexed.
/// - `&mut MaybeUninit<[u64; BLOOM_WORDS]>` - Stack Bloom filter storage.
/// - `(u64, u8)` - Current `(prev_fp, dedup_state)` metadata.
/// - `&mut S` - Destination sink.
///
/// # Returns
///
/// - `(u64, u8)` - Updated `(prev_fp, dedup_state)` metadata.
#[inline(always)]
fn record_entry<S>(
    src: (&[u8], usize),
    key_range: (usize, usize),
    val_range: (usize, usize),
    indexed: bool,
    bloom_slot: &mut MaybeUninit<[u64; BLOOM_WORDS]>,
    dedup_meta: (u64, u8),
    sink: &mut S,
) -> (u64, u8)
where
    S: DotenvSink,
{
    let (bytes, base): (&[u8], usize) = src;
    let (key_start, key_end): (usize, usize) = key_range;
    let (val_start, val_end): (usize, usize) = val_range;
    if indexed {
        sink.upsert_entry(base + key_start, base + key_end, val_start, val_end);
        dedup_meta
    } else {
        let cur_key: &[u8] = unsafe { bytes.get_unchecked(key_start..key_end) };
        let next_meta: (u64, u8) = cert_key_unique(
            bytes,
            base,
            sink.entries_mut(),
            cur_key,
            bloom_slot,
            dedup_meta,
        );
        sink.push_raw_entry(base + key_start, base + key_end, val_start, val_end);
        next_meta
    }
}

/// Constructs a syntax error for a malformed non-empty line detected inside a clean 64-byte SIMD block.
///
/// # Arguments
///
/// - `usize` - 1-based line number of the malformed line.
/// - `bool` - `true` when the line lacks an `=` separator, `false` when the leading key character is invalid.
///
/// # Returns
///
/// - `EnvError` - Formatted `InvalidSyntax` error.
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[cfg(target_endian = "little")]
#[cold]
#[inline(never)]
fn clean_line_syntax_err(line_no: usize, missing_eq: bool) -> EnvError {
    let detail: &str = if missing_eq {
        ERR_MISSING_EQ
    } else {
        ERR_INVALID_KEY
    };
    EnvError::InvalidSyntax {
        line: line_no,
        detail: detail.to_owned(),
    }
}

/// Out-of-line growth helper keeping `Vec::reserve` out of the 64-byte SIMD hot loop.
///
/// # Arguments
///
/// - `&mut Vec<EnvEntry>` - Backing entry vector to grow.
/// - `usize` - Current initialized length tracked in registers.
///
/// # Returns
///
/// - `(*mut EnvEntry, usize)` - Updated `(data_ptr, capacity)` after reserving 64 more slots.
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[cfg(target_endian = "little")]
#[cold]
#[inline(never)]
fn reserve_entries_batch(entries: &mut Vec<EnvEntry>, out_len: usize) -> (*mut EnvEntry, usize) {
    unsafe {
        entries.set_len(out_len);
    }
    entries.reserve(64);
    (entries.as_mut_ptr(), entries.capacity())
}

/// Parses one line whose clean bounds `[line_start..line_end)` (without `\r`/`\n`) are already known.
///
/// # Arguments
///
/// - `(&str, &[u8], usize)` - Full `.env` source text, its byte view, and base virtual offset.
/// - `(usize, usize, usize)` - `(line_start, line_end, line_no)`.
/// - `&mut MaybeUninit<[u64; BLOOM_WORDS]>` - Stack Bloom filter storage.
/// - `(u64, u8)` - Current `(prev_fp, dedup_state)` metadata.
/// - `&mut S` - Destination sink.
///
/// # Returns
///
/// - `Result<(u64, u8), EnvError>` - Updated `(prev_fp, dedup_state)` on success or syntax error.
#[cold]
#[inline(never)]
fn parse_line_bounds<S>(
    src: (&str, &[u8], usize),
    bounds: (usize, usize, usize),
    bloom_slot: &mut MaybeUninit<[u64; BLOOM_WORDS]>,
    dedup_meta: (u64, u8),
    sink: &mut S,
) -> Result<(u64, u8), EnvError>
where
    S: DotenvSink,
{
    let (content, bytes, base): (&str, &[u8], usize) = src;
    let (line_start, line_end, line_no): (usize, usize, usize) = bounds;
    let mut s: usize = line_start;
    while s < line_end && unsafe { *bytes.get_unchecked(s) }.is_ascii_whitespace() {
        s += 1;
    }
    if s >= line_end || unsafe { *bytes.get_unchecked(s) } == BYTE_HASH {
        return Ok(dedup_meta);
    }
    let rem_len: usize = line_end - s;
    if rem_len >= EXPORT_PREFIX.len()
        && unsafe { *bytes.get_unchecked(s) } == BYTE_LOWER_E
        && unsafe { bytes.get_unchecked(s..s + EXPORT_PREFIX.len()) } == EXPORT_PREFIX.as_bytes()
    {
        s += EXPORT_PREFIX.len();
        while s < line_end && unsafe { *bytes.get_unchecked(s) }.is_ascii_whitespace() {
            s += 1;
        }
    }
    if s >= line_end {
        return Err(EnvError::InvalidSyntax {
            line: line_no,
            detail: ERR_MISSING_EQ.to_owned(),
        });
    }
    let key_start: usize = s;
    let first_b: u8 = unsafe { *bytes.get_unchecked(s) };
    let mut key_valid: bool = first_b.is_ascii_alphabetic() || first_b == BYTE_UNDERSCORE;
    let mut key_end: usize = key_start;
    let mut eq_pos: usize = line_end;
    if key_valid {
        let mut k: usize = s + 1;
        while k < line_end {
            let b: u8 = unsafe { *bytes.get_unchecked(k) };
            if KEY_CONT_LUT[b as usize] {
                k += 1;
                continue;
            }
            if b == BYTE_EQ {
                key_end = k;
                eq_pos = k;
                break;
            }
            key_end = k;
            while k < line_end && unsafe { *bytes.get_unchecked(k) }.is_ascii_whitespace() {
                k += 1;
            }
            if k < line_end && unsafe { *bytes.get_unchecked(k) } == BYTE_EQ {
                eq_pos = k;
            } else {
                key_valid = false;
                while k < line_end {
                    if unsafe { *bytes.get_unchecked(k) } == BYTE_EQ {
                        eq_pos = k;
                        break;
                    }
                    k += 1;
                }
            }
            break;
        }
    } else {
        let mut k: usize = s;
        while k < line_end {
            if unsafe { *bytes.get_unchecked(k) } == BYTE_EQ {
                eq_pos = k;
                break;
            }
            k += 1;
        }
    }
    if eq_pos == line_end {
        return Err(EnvError::InvalidSyntax {
            line: line_no,
            detail: ERR_MISSING_EQ.to_owned(),
        });
    }
    if !key_valid {
        return Err(EnvError::InvalidSyntax {
            line: line_no,
            detail: ERR_INVALID_KEY.to_owned(),
        });
    }
    let mut val_pos: usize = eq_pos + 1;
    while val_pos < line_end && unsafe { *bytes.get_unchecked(val_pos) }.is_ascii_whitespace() {
        val_pos += 1;
    }
    let (val_start, val_end): (usize, usize) = if val_pos < line_end {
        let lead: u8 = unsafe { *bytes.get_unchecked(val_pos) };
        if lead == BYTE_DQUOTE {
            let after_dq: &str = unsafe { content.get_unchecked(val_pos + 1..line_end) };
            parse_double_quoted_into(after_dq, base + val_pos + 1, line_no, sink)?
        } else if lead == BYTE_SQUOTE {
            let close_sq: usize =
                find_byte_simd(&bytes[..line_end], val_pos + 1, BYTE_SQUOTE, SWAR_SQUOTE);
            if close_sq == line_end {
                return Err(EnvError::InvalidSyntax {
                    line: line_no,
                    detail: ERR_UNCLOSED_QUOTE.to_owned(),
                });
            }
            (base + val_pos + 1, base + close_sq)
        } else {
            let raw_val: &str = unsafe { content.get_unchecked(val_pos..line_end) };
            let (clean_len, first_dollar): (usize, usize) = scan_unquoted_value(raw_val);
            if first_dollar == usize::MAX {
                (base + val_pos, base + val_pos + clean_len)
            } else {
                let vs: usize = sink.expanded_pos();
                interpolate_into_sink(
                    unsafe { raw_val.get_unchecked(..clean_len) },
                    first_dollar,
                    sink,
                );
                (vs, sink.expanded_pos())
            }
        }
    } else {
        (0, 0)
    };
    let is_idx: bool = sink.is_indexed();
    let next_meta: (u64, u8) = record_entry(
        (bytes, base),
        (key_start, key_end),
        (val_start, val_end),
        is_idx,
        bloom_slot,
        dedup_meta,
        sink,
    );
    Ok(next_meta)
}

/// Computes a 64-bit mask of bytes matching `needle` across 64 contiguous bytes using NEON or SSE2.
///
/// # Arguments
///
/// - `*const u8` - Pointer to at least 64 readable bytes.
/// - `u8` - Target ASCII byte value to match.
///
/// # Returns
///
/// - `u64` - Bitmask with bit `i` set iff `ptr[i] == needle`.
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[cfg(target_endian = "little")]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn match_byte_64_simd(ptr: *const u8, needle: u8) -> u64 {
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    unsafe {
        let v_needle: uint8x16_t = vdupq_n_u8(needle);
        let weights: uint8x16_t = vld1q_u8(NEON_BIT_WEIGHTS.as_ptr());
        let c0: uint8x16_t = vandq_u8(vceqq_u8(vld1q_u8(ptr), v_needle), weights);
        let c1: uint8x16_t = vandq_u8(vceqq_u8(vld1q_u8(ptr.add(16)), v_needle), weights);
        let c2: uint8x16_t = vandq_u8(vceqq_u8(vld1q_u8(ptr.add(32)), v_needle), weights);
        let c3: uint8x16_t = vandq_u8(vceqq_u8(vld1q_u8(ptr.add(48)), v_needle), weights);
        let p0: uint8x16_t = vpaddq_u8(c0, c1);
        let p1: uint8x16_t = vpaddq_u8(c2, c3);
        let p2: uint8x16_t = vpaddq_u8(p0, p1);
        let p3: uint8x16_t = vpaddq_u8(p2, p2);
        vgetq_lane_u64(vreinterpretq_u64_u8(p3), 0)
    }
    #[cfg(target_arch = "x86_64")]
    unsafe {
        let v_needle: __m128i = _mm_set1_epi8(needle as i8);
        let m0: u64 = (_mm_movemask_epi8(_mm_cmpeq_epi8(
            _mm_loadu_si128(ptr.cast::<__m128i>()),
            v_needle,
        )) as u32) as u64;
        let m1: u64 = (_mm_movemask_epi8(_mm_cmpeq_epi8(
            _mm_loadu_si128(ptr.add(16).cast::<__m128i>()),
            v_needle,
        )) as u32) as u64;
        let m2: u64 = (_mm_movemask_epi8(_mm_cmpeq_epi8(
            _mm_loadu_si128(ptr.add(32).cast::<__m128i>()),
            v_needle,
        )) as u32) as u64;
        let m3: u64 = (_mm_movemask_epi8(_mm_cmpeq_epi8(
            _mm_loadu_si128(ptr.add(48).cast::<__m128i>()),
            v_needle,
        )) as u32) as u64;
        let mut mask: u64 = m0;
        mask |= m1 << 16;
        mask |= m2 << 32;
        mask |= m3 << 48;
        mask
    }
}

/// Tests whether `bytes[val_start..clean_end]` is a simple single- or double-quoted value with no escapes or `$`.
///
/// Uses the already-computed 64-byte SIMD structural masks (`non_clean_mask` for double quotes and
/// `non_plain_mask` for single quotes) to prove simple values inside the active block in one bitwise AND
/// before falling back to SIMD special-byte scanning.
///
/// # Arguments
///
/// - `&[u8]` - Full `.env` input byte slice.
/// - `(usize, usize, usize)` - `(val_start, clean_end, block_off)` offsets with `clean_end >= val_start + 2`.
/// - `(u64, u64)` - Active 64-byte block `(non_clean_mask, non_plain_mask)`.
///
/// # Returns
///
/// - `bool` - `true` iff the quoted value can be emitted directly as `val_start + 1..clean_end - 1`.
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[cfg(target_endian = "little")]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
fn is_simple_quoted_in_block(bytes: &[u8], span: (usize, usize, usize), masks: (u64, u64)) -> bool {
    let (val_start, clean_end, block_off): (usize, usize, usize) = span;
    let (non_clean_mask, non_plain_mask): (u64, u64) = masks;
    let ptr: *const u8 = bytes.as_ptr();
    let lead: u8 = unsafe { *ptr.add(val_start) };
    let tail: u8 = unsafe { *ptr.add(clean_end - 1) };
    if lead != tail {
        return false;
    }
    let inner_start: usize = val_start + 1;
    let inner_end: usize = clean_end - 1;
    if lead == BYTE_DQUOTE {
        if inner_start >= block_off {
            let inner_bits: u64 =
                ((1u64 << (inner_end - block_off)) - 1) & (u64::MAX << (inner_start - block_off));
            if (non_clean_mask & inner_bits) == 0 {
                return true;
            }
        }
        return find_dq_special_simd(unsafe { bytes.get_unchecked(..inner_end) }, inner_start)
            == inner_end;
    }
    if lead == BYTE_SQUOTE {
        if inner_start >= block_off {
            let inner_bits: u64 =
                ((1u64 << (inner_end - block_off)) - 1) & (u64::MAX << (inner_start - block_off));
            if (non_plain_mask & inner_bits) == 0 {
                return true;
            }
        }
        return find_byte_simd(
            unsafe { bytes.get_unchecked(..inner_end) },
            inner_start,
            BYTE_SQUOTE,
            SWAR_SQUOTE,
        ) == inner_end;
    }
    false
}

/// Scans remaining 64-byte blocks into an already-indexed [`DotenvSink`] using NEON/SSE2 structural masks.
///
/// # Arguments
///
/// - `(&str, &[u8], usize)` - `(content, bytes, base)` source slice and arena base offset.
/// - `(&mut usize, &mut usize)` - `(line_start, line_no)` cursor updated in place.
/// - `&mut MaybeUninit<[u64; BLOOM_WORDS]>` - Bloom filter slot forwarded on slow lines.
/// - `(u64, u8)` - Deduplication metadata forwarded on slow lines.
/// - `&mut S` - Already-indexed destination sink.
///
/// # Returns
///
/// - `Result<(), EnvError>` - `Ok(())` on success or syntax error.
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[cfg(target_endian = "little")]
fn parse_dotenv_indexed_simd<S>(
    src: (&str, &[u8], usize),
    cursor: (&mut usize, &mut usize),
    bloom_slot: &mut MaybeUninit<[u64; BLOOM_WORDS]>,
    dedup_meta: (u64, u8),
    sink: &mut S,
) -> Result<(), EnvError>
where
    S: DotenvSink,
{
    let (content, bytes, base): (&str, &[u8], usize) = src;
    let (line_start, line_no): (&mut usize, &mut usize) = cursor;
    let total_len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    let neon_delims: (uint8x16_t, uint8x16_t, uint8x16_t) =
        unsafe { (vdupq_n_u8(BYTE_LF), vdupq_n_u8(BYTE_EQ), vdupq_n_u8(0x0F)) };
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    let neon_luts: (uint8x16_t, uint8x16_t, uint8x16_t) = unsafe {
        (
            vdupq_n_u8(1),
            vld1q_u8(NEON_CLEAN_LO.as_ptr()),
            vld1q_u8(NEON_BIT_WEIGHTS.as_ptr()),
        )
    };
    let mut block_off: usize = *line_start;
    let mut carry_eq: usize = usize::MAX;
    let mut carry_key_dirty: bool = false;
    let mut carry_plain_dirty: bool = false;
    while block_off + 64 <= total_len {
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        let (lf_mask, eq_mask, non_clean_mask): (u64, u64, u64) =
            unsafe { scan_block_64_neon(ptr.add(block_off), neon_delims, neon_luts) };
        #[cfg(target_arch = "x86_64")]
        let (lf_mask, eq_mask, non_clean_mask): (u64, u64, u64) =
            unsafe { scan_block_64(ptr.add(block_off)) };
        let non_plain_mask: u64 = if non_clean_mask == 0 {
            0
        } else {
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            unsafe {
                scan_non_plain_64_neon(
                    ptr.add(block_off),
                    neon_delims.0,
                    neon_delims.2,
                    neon_luts.0,
                    neon_luts.2,
                )
            }
            #[cfg(target_arch = "x86_64")]
            unsafe {
                scan_non_plain_64_sse2(ptr.add(block_off))
            }
        };
        let mut rem_lf: u64 = lf_mask;
        while rem_lf != 0 {
            let rel_end: usize = rem_lf.trailing_zeros() as usize;
            rem_lf &= rem_lf - 1;
            *line_no += 1;
            let line_end: usize = block_off + rel_end;
            let cur_start: usize = *line_start;
            *line_start = line_end + 1;
            let prev_eq: usize = carry_eq;
            let prev_key_dirty: bool = carry_key_dirty;
            let prev_plain_dirty: bool = carry_plain_dirty;
            carry_eq = usize::MAX;
            carry_key_dirty = false;
            carry_plain_dirty = false;
            let first_b: u8 = unsafe { *ptr.add(cur_start) };
            let rel: usize = cur_start.saturating_sub(block_off);
            let line_bits: u64 = ((1u64 << rel_end) - 1) & (u64::MAX << rel);
            let line_eq: u64 = eq_mask & line_bits;
            let (eq_pos, key_dirty): (usize, bool) = if prev_eq != usize::MAX {
                (prev_eq, prev_key_dirty)
            } else if line_eq != 0 {
                let rel_eq: usize = line_eq.trailing_zeros() as usize;
                let key_bits: u64 = ((1u64 << rel_eq) - 1) & (u64::MAX << rel);
                (
                    block_off + rel_eq,
                    prev_key_dirty | ((non_clean_mask & key_bits) != 0),
                )
            } else {
                (usize::MAX, true)
            };
            let plain_dirty: bool = prev_plain_dirty | ((non_plain_mask & line_bits) != 0);
            if !plain_dirty && !key_dirty && eq_pos > cur_start && first_b > BYTE_ASCII_NINE {
                sink.upsert_entry(
                    base + cur_start,
                    base + eq_pos,
                    base + eq_pos + 1,
                    base + line_end,
                );
                continue;
            }
            if cur_start == line_end || first_b == BYTE_HASH {
                continue;
            }
            let clean_end: usize = if unsafe { *ptr.add(line_end - 1) } == BYTE_CR {
                line_end - 1
            } else {
                line_end
            };
            if !key_dirty && eq_pos > cur_start && first_b > BYTE_ASCII_NINE {
                let val_start: usize = eq_pos + 1;
                if clean_end >= val_start + 2
                    && is_simple_quoted_in_block(
                        bytes,
                        (val_start, clean_end, block_off),
                        (non_clean_mask, non_plain_mask),
                    )
                {
                    sink.upsert_entry(
                        base + cur_start,
                        base + eq_pos,
                        base + val_start + 1,
                        base + clean_end - 1,
                    );
                    continue;
                }
            }
            let _: (u64, u8) = parse_line_bounds(
                (content, bytes, base),
                (cur_start, clean_end, *line_no),
                bloom_slot,
                dedup_meta,
                sink,
            )?;
        }
        let block_end: usize = block_off + 64;
        if *line_start < block_end {
            let rel: usize = (*line_start).saturating_sub(block_off);
            let tail_bits: u64 = u64::MAX << rel;
            if carry_eq == usize::MAX {
                let tail_eq: u64 = eq_mask & tail_bits;
                if tail_eq != 0 {
                    let rel_eq: usize = tail_eq.trailing_zeros() as usize;
                    let key_tail_bits: u64 = ((1u64 << rel_eq) - 1) & tail_bits;
                    carry_key_dirty |= (non_clean_mask & key_tail_bits) != 0;
                    carry_eq = block_off + rel_eq;
                } else {
                    carry_key_dirty |= (non_clean_mask & tail_bits) != 0;
                }
            }
            carry_plain_dirty |= (non_plain_mask & tail_bits) != 0;
        }
        block_off = block_end;
    }
    Ok(())
}

/// Parses `.env` content into any [`DotenvSink`] using a unified non-overlapping 64-byte NEON/SSE2 scanner.
///
/// Every 64-byte block is loaded into SIMD registers once, yielding `(lf_mask, eq_mask, non_clean_mask)`.
/// Any line whose bytes all belong to `[A-Za-z0-9_=]` (including lines sharing a block with `#` comments)
/// is emitted directly via a zero-branch pointer write; only lines with quotes, spaces, escapes, or `$VAR`
/// invoke `parse_line_bounds`.
///
/// # Arguments
///
/// - `&str` - Raw `.env` text content.
/// - `usize` - Base virtual offset of `content` inside `sink`.
/// - `&mut S` - Destination sink receiving parsed entries.
///
/// # Returns
///
/// - `Result<(), EnvError>` - `Ok(())` on success or syntax error.
#[inline(always)]
pub(crate) fn parse_dotenv_into_sink<S>(
    content: &str,
    base: usize,
    sink: &mut S,
) -> Result<(), EnvError>
where
    S: DotenvSink,
{
    let bytes: &[u8] = content.as_bytes();
    let total_len: usize = bytes.len();
    if total_len == 0 {
        return Ok(());
    }
    let ptr: *const u8 = bytes.as_ptr();
    let mut line_start: usize = 0;
    let mut line_no: usize = 0;
    let mut indexed: bool = sink.is_indexed();
    let mut bloom_slot: MaybeUninit<[u64; BLOOM_WORDS]> = MaybeUninit::uninit();
    let mut prev_fp: u64 = 0;
    let mut dedup_state: u8 = 0;
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    #[cfg(target_endian = "little")]
    if !indexed && total_len >= 64 {
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        let neon_delims: (uint8x16_t, uint8x16_t, uint8x16_t) =
            unsafe { (vdupq_n_u8(BYTE_LF), vdupq_n_u8(BYTE_EQ), vdupq_n_u8(0x0F)) };
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        let neon_luts: (uint8x16_t, uint8x16_t, uint8x16_t) = unsafe {
            (
                vdupq_n_u8(1),
                vld1q_u8(NEON_CLEAN_LO.as_ptr()),
                vld1q_u8(NEON_BIT_WEIGHTS.as_ptr()),
            )
        };
        let mut block_off: usize = 0;
        let mut carry_eq: usize = usize::MAX;
        let mut carry_key_dirty: bool = false;
        let mut carry_plain_dirty: bool = false;
        let entries_init: &mut Vec<EnvEntry> = sink.entries_mut();
        let mut out_ptr: *mut EnvEntry = entries_init.as_mut_ptr();
        let mut out_len: usize = entries_init.len();
        let mut out_cap: usize = entries_init.capacity();
        'simd: while block_off + 64 <= total_len {
            if out_len + 22 > out_cap {
                let (next_ptr, next_cap): (*mut EnvEntry, usize) =
                    reserve_entries_batch(sink.entries_mut(), out_len);
                out_ptr = next_ptr;
                out_cap = next_cap;
            }
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            let (lf_mask, eq_mask, non_clean_mask): (u64, u64, u64) =
                unsafe { scan_block_64_neon(ptr.add(block_off), neon_delims, neon_luts) };
            #[cfg(target_arch = "x86_64")]
            let (lf_mask, eq_mask, non_clean_mask): (u64, u64, u64) =
                unsafe { scan_block_64(ptr.add(block_off)) };
            if (non_clean_mask == 0) & !(carry_plain_dirty | carry_key_dirty) {
                if lf_mask == 0 {
                    if carry_eq == usize::MAX && eq_mask != 0 {
                        carry_eq = block_off + (eq_mask.trailing_zeros() as usize);
                    }
                    block_off += 64;
                    continue;
                }
                let block_line_base: usize = line_no;
                line_no += lf_mask.count_ones() as usize;
                let mut rem_lf: u64 = lf_mask;
                let mut rem_eq: u64 = eq_mask;
                let rel_end0: usize = rem_lf.trailing_zeros() as usize;
                rem_lf &= rem_lf - 1;
                let line_end0: usize = block_off + rel_end0;
                let cur_start0: usize = line_start;
                let prev_eq0: usize = carry_eq;
                carry_eq = usize::MAX;
                let rel_eq0: usize = rem_eq.trailing_zeros() as usize;
                let eq_pos0: usize = if prev_eq0 != usize::MAX {
                    prev_eq0
                } else if rel_eq0 < rel_end0 {
                    block_off + rel_eq0
                } else {
                    usize::MAX
                };
                rem_eq &= (!1u64) << rel_end0;
                if eq_pos0 != usize::MAX
                    && eq_pos0 > cur_start0
                    && unsafe { *ptr.add(cur_start0) } > BYTE_ASCII_NINE
                {
                    let cur_key: &[u8] = unsafe { bytes.get_unchecked(cur_start0..eq_pos0) };
                    let (next_fp, next_state): (u64, u8) = cert_key_unique(
                        bytes,
                        base,
                        unsafe { from_raw_parts(out_ptr, out_len) },
                        cur_key,
                        &mut bloom_slot,
                        (prev_fp, dedup_state),
                    );
                    prev_fp = next_fp;
                    dedup_state = next_state;
                    unsafe {
                        out_ptr.add(out_len).write(EnvEntry {
                            key_start: (base + cur_start0) as u32,
                            key_end: (base + eq_pos0) as u32,
                            val_start: (base + eq_pos0 + 1) as u32,
                            val_end: (base + line_end0) as u32,
                        });
                    }
                    out_len += 1;
                } else if cur_start0 < line_end0 {
                    return Err(clean_line_syntax_err(
                        block_line_base + 1,
                        eq_pos0 == usize::MAX,
                    ));
                }
                let mut rel_start: usize = rel_end0 + 1;
                while rem_lf != 0 {
                    let r_end: usize = rem_lf.trailing_zeros() as usize;
                    rem_lf &= rem_lf - 1;
                    let r_eq: usize = rem_eq.trailing_zeros() as usize;
                    rem_eq &= (!1u64) << r_end;
                    let r_start: usize = rel_start;
                    rel_start = r_end + 1;
                    let c_start: usize = block_off + r_start;
                    let l_end: usize = block_off + r_end;
                    if r_eq < r_end
                        && r_eq > r_start
                        && unsafe { *ptr.add(c_start) } > BYTE_ASCII_NINE
                    {
                        let eq_pos: usize = block_off + r_eq;
                        let cur_key: &[u8] = unsafe { bytes.get_unchecked(c_start..eq_pos) };
                        let (next_fp, next_state): (u64, u8) = cert_key_unique(
                            bytes,
                            base,
                            unsafe { from_raw_parts(out_ptr, out_len) },
                            cur_key,
                            &mut bloom_slot,
                            (prev_fp, dedup_state),
                        );
                        prev_fp = next_fp;
                        dedup_state = next_state;
                        unsafe {
                            out_ptr.add(out_len).write(EnvEntry {
                                key_start: (base + c_start) as u32,
                                key_end: (base + eq_pos) as u32,
                                val_start: (base + eq_pos + 1) as u32,
                                val_end: (base + l_end) as u32,
                            });
                        }
                        out_len += 1;
                    } else if r_start < r_end {
                        let err_ln: usize = block_line_base
                            + ((lf_mask & ((1u64 << r_end) - 1)).count_ones() as usize)
                            + 1;
                        return Err(clean_line_syntax_err(err_ln, r_eq >= r_end));
                    }
                }
                line_start = block_off + rel_start;
                if rem_eq != 0 {
                    carry_eq = block_off + (rem_eq.trailing_zeros() as usize);
                }
                block_off += 64;
                continue;
            }
            let non_plain_mask: u64 = if non_clean_mask == 0 {
                0
            } else {
                #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
                unsafe {
                    scan_non_plain_64_neon(
                        ptr.add(block_off),
                        neon_delims.0,
                        neon_delims.2,
                        neon_luts.0,
                        neon_luts.2,
                    )
                }
                #[cfg(target_arch = "x86_64")]
                unsafe {
                    scan_non_plain_64_sse2(ptr.add(block_off))
                }
            };
            if (non_plain_mask == 0) & !carry_plain_dirty {
                if lf_mask == 0 {
                    if carry_eq == usize::MAX {
                        if eq_mask != 0 {
                            let rel_eq: usize = eq_mask.trailing_zeros() as usize;
                            carry_key_dirty |= (non_clean_mask & ((1u64 << rel_eq) - 1)) != 0;
                            carry_eq = block_off + rel_eq;
                        } else {
                            carry_key_dirty |= non_clean_mask != 0;
                        }
                    }
                    block_off += 64;
                    continue;
                }
                let block_line_base: usize = line_no;
                line_no += lf_mask.count_ones() as usize;
                let mut rem_lf: u64 = lf_mask;
                let mut rem_eq: u64 = eq_mask;
                let rel_end0: usize = rem_lf.trailing_zeros() as usize;
                rem_lf &= rem_lf - 1;
                let line_end0: usize = block_off + rel_end0;
                let cur_start0: usize = line_start;
                let prev_eq0: usize = carry_eq;
                let prev_kd0: bool = carry_key_dirty;
                carry_eq = usize::MAX;
                carry_key_dirty = false;
                let rel_eq0: usize = rem_eq.trailing_zeros() as usize;
                let (eq_pos0, k_dirty0): (usize, bool) = if prev_eq0 != usize::MAX {
                    (prev_eq0, prev_kd0)
                } else if rel_eq0 < rel_end0 {
                    let rel_s0: usize = cur_start0.saturating_sub(block_off);
                    let kbits0: u64 = ((1u64 << rel_eq0) - 1) & (u64::MAX << rel_s0);
                    (
                        block_off + rel_eq0,
                        prev_kd0 | ((non_clean_mask & kbits0) != 0),
                    )
                } else {
                    (usize::MAX, true)
                };
                rem_eq &= (!1u64) << rel_end0;
                if !k_dirty0
                    && eq_pos0 > cur_start0
                    && unsafe { *ptr.add(cur_start0) } > BYTE_ASCII_NINE
                {
                    let cur_key: &[u8] = unsafe { bytes.get_unchecked(cur_start0..eq_pos0) };
                    let (next_fp, next_state): (u64, u8) = cert_key_unique(
                        bytes,
                        base,
                        unsafe { from_raw_parts(out_ptr, out_len) },
                        cur_key,
                        &mut bloom_slot,
                        (prev_fp, dedup_state),
                    );
                    prev_fp = next_fp;
                    dedup_state = next_state;
                    unsafe {
                        out_ptr.add(out_len).write(EnvEntry {
                            key_start: (base + cur_start0) as u32,
                            key_end: (base + eq_pos0) as u32,
                            val_start: (base + eq_pos0 + 1) as u32,
                            val_end: (base + line_end0) as u32,
                        });
                    }
                    out_len += 1;
                } else if cur_start0 < line_end0 {
                    return Err(clean_line_syntax_err(
                        block_line_base + 1,
                        eq_pos0 == usize::MAX,
                    ));
                }
                let mut rel_start: usize = rel_end0 + 1;
                while rem_lf != 0 {
                    let r_end: usize = rem_lf.trailing_zeros() as usize;
                    rem_lf &= rem_lf - 1;
                    let r_eq: usize = rem_eq.trailing_zeros() as usize;
                    rem_eq &= (!1u64) << r_end;
                    let r_start: usize = rel_start;
                    rel_start = r_end + 1;
                    let c_start: usize = block_off + r_start;
                    let l_end: usize = block_off + r_end;
                    if r_eq < r_end
                        && r_eq > r_start
                        && (non_clean_mask & (((1u64 << r_eq) - 1) & (u64::MAX << r_start))) == 0
                        && unsafe { *ptr.add(c_start) } > BYTE_ASCII_NINE
                    {
                        let eq_pos: usize = block_off + r_eq;
                        let cur_key: &[u8] = unsafe { bytes.get_unchecked(c_start..eq_pos) };
                        let (next_fp, next_state): (u64, u8) = cert_key_unique(
                            bytes,
                            base,
                            unsafe { from_raw_parts(out_ptr, out_len) },
                            cur_key,
                            &mut bloom_slot,
                            (prev_fp, dedup_state),
                        );
                        prev_fp = next_fp;
                        dedup_state = next_state;
                        unsafe {
                            out_ptr.add(out_len).write(EnvEntry {
                                key_start: (base + c_start) as u32,
                                key_end: (base + eq_pos) as u32,
                                val_start: (base + eq_pos + 1) as u32,
                                val_end: (base + l_end) as u32,
                            });
                        }
                        out_len += 1;
                    } else if r_start < r_end {
                        let err_ln: usize = block_line_base
                            + ((lf_mask & ((1u64 << r_end) - 1)).count_ones() as usize)
                            + 1;
                        return Err(clean_line_syntax_err(err_ln, r_eq >= r_end));
                    }
                }
                line_start = block_off + rel_start;
                if rel_start < 64 {
                    let tail_bits: u64 = u64::MAX << rel_start;
                    if rem_eq != 0 {
                        let rel_eq: usize = rem_eq.trailing_zeros() as usize;
                        let key_tail_bits: u64 = ((1u64 << rel_eq) - 1) & tail_bits;
                        carry_key_dirty = (non_clean_mask & key_tail_bits) != 0;
                        carry_eq = block_off + rel_eq;
                    } else {
                        carry_key_dirty = (non_clean_mask & tail_bits) != 0;
                    }
                }
                block_off += 64;
                continue;
            }
            let mut rem_lf: u64 = lf_mask;
            while rem_lf != 0 {
                let rel_end: usize = rem_lf.trailing_zeros() as usize;
                rem_lf &= rem_lf - 1;
                line_no += 1;
                let line_end: usize = block_off + rel_end;
                let cur_start: usize = line_start;
                line_start = line_end + 1;
                let prev_eq: usize = carry_eq;
                let prev_key_dirty: bool = carry_key_dirty;
                let prev_plain_dirty: bool = carry_plain_dirty;
                carry_eq = usize::MAX;
                carry_key_dirty = false;
                carry_plain_dirty = false;
                let first_b: u8 = unsafe { *ptr.add(cur_start) };
                let rel: usize = cur_start.saturating_sub(block_off);
                let line_bits: u64 = ((1u64 << rel_end) - 1) & (u64::MAX << rel);
                let line_eq: u64 = eq_mask & line_bits;
                let (eq_pos, key_dirty): (usize, bool) = if prev_eq != usize::MAX {
                    (prev_eq, prev_key_dirty)
                } else if line_eq != 0 {
                    let rel_eq: usize = line_eq.trailing_zeros() as usize;
                    let key_bits: u64 = ((1u64 << rel_eq) - 1) & (u64::MAX << rel);
                    (
                        block_off + rel_eq,
                        prev_key_dirty | ((non_clean_mask & key_bits) != 0),
                    )
                } else {
                    (usize::MAX, true)
                };
                let plain_dirty: bool = prev_plain_dirty | ((non_plain_mask & line_bits) != 0);
                if !plain_dirty && !key_dirty && eq_pos > cur_start && first_b > BYTE_ASCII_NINE {
                    let cur_key: &[u8] = unsafe { bytes.get_unchecked(cur_start..eq_pos) };
                    let (next_fp, next_state): (u64, u8) = cert_key_unique(
                        bytes,
                        base,
                        unsafe { from_raw_parts(out_ptr, out_len) },
                        cur_key,
                        &mut bloom_slot,
                        (prev_fp, dedup_state),
                    );
                    prev_fp = next_fp;
                    dedup_state = next_state;
                    unsafe {
                        out_ptr.add(out_len).write(EnvEntry {
                            key_start: (base + cur_start) as u32,
                            key_end: (base + eq_pos) as u32,
                            val_start: (base + eq_pos + 1) as u32,
                            val_end: (base + line_end) as u32,
                        });
                    }
                    out_len += 1;
                    continue;
                }
                if cur_start == line_end || first_b == BYTE_HASH {
                    continue;
                }
                let clean_end: usize = if unsafe { *ptr.add(line_end - 1) } == BYTE_CR {
                    line_end - 1
                } else {
                    line_end
                };
                if !key_dirty && eq_pos > cur_start && first_b > BYTE_ASCII_NINE {
                    let val_start: usize = eq_pos + 1;
                    if clean_end >= val_start + 2
                        && is_simple_quoted_in_block(
                            bytes,
                            (val_start, clean_end, block_off),
                            (non_clean_mask, non_plain_mask),
                        )
                    {
                        let cur_key: &[u8] = unsafe { bytes.get_unchecked(cur_start..eq_pos) };
                        let (next_fp, next_state): (u64, u8) = cert_key_unique(
                            bytes,
                            base,
                            unsafe { from_raw_parts(out_ptr, out_len) },
                            cur_key,
                            &mut bloom_slot,
                            (prev_fp, dedup_state),
                        );
                        prev_fp = next_fp;
                        dedup_state = next_state;
                        unsafe {
                            out_ptr.add(out_len).write(EnvEntry {
                                key_start: (base + cur_start) as u32,
                                key_end: (base + eq_pos) as u32,
                                val_start: (base + val_start + 1) as u32,
                                val_end: (base + clean_end - 1) as u32,
                            });
                        }
                        out_len += 1;
                        continue;
                    }
                }
                let entries: &mut Vec<EnvEntry> = sink.entries_mut();
                unsafe {
                    entries.set_len(out_len);
                }
                let (next_fp, next_state): (u64, u8) = parse_line_bounds(
                    (content, bytes, base),
                    (cur_start, clean_end, line_no),
                    &mut bloom_slot,
                    (prev_fp, dedup_state),
                    sink,
                )?;
                prev_fp = next_fp;
                dedup_state = next_state;
                indexed = sink.is_indexed();
                if indexed {
                    break 'simd;
                }
                let entries_after: &mut Vec<EnvEntry> = sink.entries_mut();
                out_ptr = entries_after.as_mut_ptr();
                out_len = entries_after.len();
                out_cap = entries_after.capacity();
            }
            let block_end: usize = block_off + 64;
            if line_start < block_end {
                let rel: usize = line_start.saturating_sub(block_off);
                let tail_bits: u64 = u64::MAX << rel;
                if carry_eq == usize::MAX {
                    let tail_eq: u64 = eq_mask & tail_bits;
                    if tail_eq != 0 {
                        let rel_eq: usize = tail_eq.trailing_zeros() as usize;
                        let key_tail_bits: u64 = ((1u64 << rel_eq) - 1) & tail_bits;
                        carry_key_dirty |= (non_clean_mask & key_tail_bits) != 0;
                        carry_eq = block_off + rel_eq;
                    } else {
                        carry_key_dirty |= (non_clean_mask & tail_bits) != 0;
                    }
                }
                carry_plain_dirty |= (non_plain_mask & tail_bits) != 0;
            }
            block_off = block_end;
        }
        if !indexed {
            let entries: &mut Vec<EnvEntry> = sink.entries_mut();
            unsafe {
                entries.set_len(out_len);
            }
        }
    }
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    #[cfg(target_endian = "little")]
    if indexed && total_len.saturating_sub(line_start) >= 64 {
        parse_dotenv_indexed_simd(
            (content, bytes, base),
            (&mut line_start, &mut line_no),
            &mut bloom_slot,
            (prev_fp, dedup_state),
            sink,
        )?;
    }
    while line_start < total_len {
        line_no += 1;
        let mut line_end: usize = find_lf(bytes, line_start);
        let next_line_start: usize = line_end + 1;
        if line_end > line_start && unsafe { *bytes.get_unchecked(line_end - 1) } == BYTE_CR {
            line_end -= 1;
        }
        let (next_fp, next_state): (u64, u8) = parse_line_bounds(
            (content, bytes, base),
            (line_start, line_end, line_no),
            &mut bloom_slot,
            (prev_fp, dedup_state),
            sink,
        )?;
        prev_fp = next_fp;
        dedup_state = next_state;
        indexed = sink.is_indexed();
        line_start = next_line_start;
    }
    if !indexed && dedup_state == 2 {
        sink.mark_possible_dups();
    }
    Ok(())
}

/// Parses `.env` content directly into `cfg`'s contiguous arena and index.
///
/// # Arguments
///
/// - `&str` - Raw `.env` text content.
/// - `&mut EnvConfig` - Destination configuration to populate or merge into.
///
/// # Returns
///
/// - `Result<(), EnvError>` - `Ok(())` on success or syntax error.
#[inline]
pub(crate) fn parse_dotenv_into(content: &str, cfg: &mut EnvConfig) -> Result<(), EnvError> {
    let base: usize = cfg.arena.len();
    cfg.arena.push_str(content);
    parse_dotenv_into_sink(content, base, cfg)
}

/// Ensures `out` has capacity for at least `22` more borrowed `(key, value)` pairs on the cold growth path.
///
/// # Arguments
///
/// - `&mut Vec<(&'a [u8], &'a [u8])>` - Destination borrowed pair vector.
/// - `usize` - Current initialized length to commit before reserving.
///
/// # Returns
///
/// - `(*mut (&'a [u8], &'a [u8]), usize)` - Refreshed `(as_mut_ptr, capacity)` pair.
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[cfg(target_endian = "little")]
#[cold]
#[inline(never)]
fn reserve_pairs_batch<'a>(
    out: &mut Vec<(&'a [u8], &'a [u8])>,
    cur_len: usize,
) -> (*mut (&'a [u8], &'a [u8]), usize) {
    unsafe {
        out.set_len(cur_len);
    }
    out.reserve(cur_len.max(64));
    (out.as_mut_ptr(), out.capacity())
}

/// Parses one general `.env` byte line into a borrowed `(key, value)` slice pair.
///
/// # Arguments
///
/// - `&'a [u8]` - Full `.env` byte buffer.
/// - `(usize, usize, usize)` - `(start, end, line_no)` bounds for the line without `\r`/`\n`.
/// - `&mut Vec<(&'a [u8], &'a [u8])>` - Destination vector receiving the parsed pair.
///
/// # Returns
///
/// - `Result<(), EnvError>` - `Ok(())` on success or syntax error.
#[inline]
fn parse_bytes_line<'a>(
    bytes: &'a [u8],
    bounds: (usize, usize, usize),
    out: &mut Vec<(&'a [u8], &'a [u8])>,
) -> Result<(), EnvError> {
    let (mut s, end, line_no): (usize, usize, usize) = bounds;
    while s < end && unsafe { *bytes.get_unchecked(s) }.is_ascii_whitespace() {
        s += 1;
    }
    if s == end || unsafe { *bytes.get_unchecked(s) } == BYTE_HASH {
        return Ok(());
    }
    let export_bytes: &[u8] = EXPORT_PREFIX.as_bytes();
    if end - s >= export_bytes.len()
        && unsafe { bytes.get_unchecked(s..s + export_bytes.len()) } == export_bytes
    {
        let mut after: usize = s + export_bytes.len();
        while after < end && unsafe { *bytes.get_unchecked(after) }.is_ascii_whitespace() {
            after += 1;
        }
        s = after;
    }
    let eq_pos: usize = find_byte_simd(
        unsafe { bytes.get_unchecked(..end) },
        s,
        BYTE_EQ,
        SWAR_LO * u64::from(BYTE_EQ),
    );
    if eq_pos == end {
        return Err(EnvError::InvalidSyntax {
            line: line_no,
            detail: ERR_MISSING_EQ.to_owned(),
        });
    }
    let mut key_end: usize = eq_pos;
    while key_end > s && unsafe { *bytes.get_unchecked(key_end - 1) }.is_ascii_whitespace() {
        key_end -= 1;
    }
    if key_end == s {
        return Err(EnvError::InvalidSyntax {
            line: line_no,
            detail: ERR_INVALID_KEY.to_owned(),
        });
    }
    let first_key_b: u8 = unsafe { *bytes.get_unchecked(s) };
    if !(first_key_b.is_ascii_alphabetic() || first_key_b == BYTE_UNDERSCORE) {
        return Err(EnvError::InvalidSyntax {
            line: line_no,
            detail: ERR_INVALID_KEY.to_owned(),
        });
    }
    let mut ki: usize = s + 1;
    while ki < key_end {
        if !KEY_CONT_LUT[unsafe { *bytes.get_unchecked(ki) } as usize] {
            return Err(EnvError::InvalidSyntax {
                line: line_no,
                detail: ERR_INVALID_KEY.to_owned(),
            });
        }
        ki += 1;
    }
    let key: &'a [u8] = unsafe { bytes.get_unchecked(s..key_end) };
    let mut val_pos: usize = eq_pos + 1;
    while val_pos < end && unsafe { *bytes.get_unchecked(val_pos) }.is_ascii_whitespace() {
        val_pos += 1;
    }
    if val_pos == end {
        out.push((key, &[]));
        return Ok(());
    }
    let lead: u8 = unsafe { *bytes.get_unchecked(val_pos) };
    if lead == BYTE_SQUOTE {
        let close_sq: usize = find_byte_simd(
            unsafe { bytes.get_unchecked(..end) },
            val_pos + 1,
            BYTE_SQUOTE,
            SWAR_SQUOTE,
        );
        if close_sq == end {
            return Err(EnvError::InvalidSyntax {
                line: line_no,
                detail: ERR_UNCLOSED_QUOTE.to_owned(),
            });
        }
        out.push((key, unsafe { bytes.get_unchecked(val_pos + 1..close_sq) }));
        return Ok(());
    }
    if lead == BYTE_DQUOTE {
        let mut scan: usize = val_pos + 1;
        let line_slice: &[u8] = unsafe { bytes.get_unchecked(..end) };
        while scan < end {
            scan = find_dq_special_simd(line_slice, scan);
            while scan < end {
                let b: u8 = unsafe { *bytes.get_unchecked(scan) };
                if b == BYTE_DQUOTE {
                    out.push((key, unsafe { bytes.get_unchecked(val_pos + 1..scan) }));
                    return Ok(());
                }
                if b == BYTE_BSLASH {
                    scan += 2;
                    break;
                }
                scan += 1;
            }
        }
        return Err(EnvError::InvalidSyntax {
            line: line_no,
            detail: ERR_UNCLOSED_QUOTE.to_owned(),
        });
    }
    let mut val_end: usize = end;
    let line_slice: &[u8] = unsafe { bytes.get_unchecked(..end) };
    let mut vi: usize = val_pos + 1;
    while vi < end {
        let hash_pos: usize = find_byte_simd(line_slice, vi, BYTE_HASH, SWAR_HASH);
        if hash_pos == end {
            break;
        }
        if unsafe { *bytes.get_unchecked(hash_pos - 1) } == BYTE_SPACE {
            val_end = hash_pos - 1;
            break;
        }
        vi = hash_pos + 1;
    }
    while unsafe { *bytes.get_unchecked(val_end - 1) }.is_ascii_whitespace() {
        val_end -= 1;
    }
    out.push((key, unsafe { bytes.get_unchecked(val_pos..val_end) }));
    Ok(())
}

/// Scans raw `.env` bytes into borrowed `(&'a [u8], &'a [u8])` slices using 64-byte SIMD structural masks.
///
/// # Arguments
///
/// - `&'a [u8]` - Raw `.env` byte buffer to borrow and scan.
/// - `&mut Vec<(&'a [u8], &'a [u8])>` - Reusable destination vector cleared before populating.
///
/// # Returns
///
/// - `Result<(), EnvError>` - `Ok(())` on success or syntax error.
#[inline]
pub(crate) fn parse_bytes_into_slice<'a>(
    bytes: &'a [u8],
    out: &mut Vec<(&'a [u8], &'a [u8])>,
) -> Result<(), EnvError> {
    out.clear();
    let total_len: usize = bytes.len();
    if total_len == 0 {
        return Ok(());
    }
    let ptr: *const u8 = bytes.as_ptr();
    let mut line_start: usize = 0;
    let mut line_no: usize = 0;
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    #[cfg(target_endian = "little")]
    if total_len >= 64 {
        let est: usize = (total_len / 24).max(22);
        if out.capacity() < est {
            out.reserve(est);
        }
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        let neon_delims: (uint8x16_t, uint8x16_t, uint8x16_t) =
            unsafe { (vdupq_n_u8(BYTE_LF), vdupq_n_u8(BYTE_EQ), vdupq_n_u8(0x0F)) };
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        let neon_luts: (uint8x16_t, uint8x16_t, uint8x16_t) = unsafe {
            (
                vdupq_n_u8(1),
                vld1q_u8(NEON_CLEAN_LO.as_ptr()),
                vld1q_u8(NEON_BIT_WEIGHTS.as_ptr()),
            )
        };
        let mut block_off: usize = 0;
        let mut carry_eq: usize = usize::MAX;
        let mut carry_key_dirty: bool = false;
        let mut carry_plain_dirty: bool = false;
        let mut out_ptr: *mut (&'a [u8], &'a [u8]) = out.as_mut_ptr();
        let mut out_len: usize = 0;
        let mut out_cap: usize = out.capacity();
        while block_off + 64 <= total_len {
            if out_len + 22 > out_cap {
                let (next_ptr, next_cap): (*mut (&'a [u8], &'a [u8]), usize) =
                    reserve_pairs_batch(out, out_len);
                out_ptr = next_ptr;
                out_cap = next_cap;
            }
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            let (lf_mask, eq_mask, non_clean_mask): (u64, u64, u64) =
                unsafe { scan_block_64_neon(ptr.add(block_off), neon_delims, neon_luts) };
            #[cfg(target_arch = "x86_64")]
            let (lf_mask, eq_mask, non_clean_mask): (u64, u64, u64) =
                unsafe { scan_block_64(ptr.add(block_off)) };
            if (non_clean_mask == 0) & !(carry_plain_dirty | carry_key_dirty) {
                if lf_mask == 0 {
                    if carry_eq == usize::MAX && eq_mask != 0 {
                        carry_eq = block_off + (eq_mask.trailing_zeros() as usize);
                    }
                    block_off += 64;
                    continue;
                }
                let block_line_base: usize = line_no;
                line_no += lf_mask.count_ones() as usize;
                let mut rem_lf: u64 = lf_mask;
                let mut rem_eq: u64 = eq_mask;
                let rel_end0: usize = rem_lf.trailing_zeros() as usize;
                rem_lf &= rem_lf - 1;
                let line_end0: usize = block_off + rel_end0;
                let cur_start0: usize = line_start;
                let prev_eq0: usize = carry_eq;
                carry_eq = usize::MAX;
                let rel_eq0: usize = rem_eq.trailing_zeros() as usize;
                let eq_pos0: usize = if prev_eq0 != usize::MAX {
                    prev_eq0
                } else if rel_eq0 < rel_end0 {
                    block_off + rel_eq0
                } else {
                    usize::MAX
                };
                rem_eq &= (!1u64) << rel_end0;
                if eq_pos0 != usize::MAX
                    && eq_pos0 > cur_start0
                    && unsafe { *ptr.add(cur_start0) } > BYTE_ASCII_NINE
                {
                    unsafe {
                        out_ptr.add(out_len).write((
                            bytes.get_unchecked(cur_start0..eq_pos0),
                            bytes.get_unchecked(eq_pos0 + 1..line_end0),
                        ));
                    }
                    out_len += 1;
                } else if cur_start0 < line_end0 {
                    unsafe {
                        out.set_len(out_len);
                    }
                    return Err(clean_line_syntax_err(
                        block_line_base + 1,
                        eq_pos0 == usize::MAX,
                    ));
                }
                let mut rel_start: usize = rel_end0 + 1;
                while rem_lf != 0 {
                    let r_end: usize = rem_lf.trailing_zeros() as usize;
                    rem_lf &= rem_lf - 1;
                    let r_eq: usize = rem_eq.trailing_zeros() as usize;
                    rem_eq &= (!1u64) << r_end;
                    let r_start: usize = rel_start;
                    rel_start = r_end + 1;
                    let c_start: usize = block_off + r_start;
                    let l_end: usize = block_off + r_end;
                    if r_eq < r_end
                        && r_eq > r_start
                        && unsafe { *ptr.add(c_start) } > BYTE_ASCII_NINE
                    {
                        let eq_pos: usize = block_off + r_eq;
                        unsafe {
                            out_ptr.add(out_len).write((
                                bytes.get_unchecked(c_start..eq_pos),
                                bytes.get_unchecked(eq_pos + 1..l_end),
                            ));
                        }
                        out_len += 1;
                    } else if r_start < r_end {
                        unsafe {
                            out.set_len(out_len);
                        }
                        let err_ln: usize = block_line_base
                            + ((lf_mask & ((1u64 << r_end) - 1)).count_ones() as usize)
                            + 1;
                        return Err(clean_line_syntax_err(err_ln, r_eq >= r_end));
                    }
                }
                line_start = block_off + rel_start;
                if rem_eq != 0 {
                    carry_eq = block_off + (rem_eq.trailing_zeros() as usize);
                }
                block_off += 64;
                continue;
            }
            let non_plain_mask: u64 = if non_clean_mask == 0 {
                0
            } else {
                #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
                unsafe {
                    scan_non_plain_64_neon(
                        ptr.add(block_off),
                        neon_delims.0,
                        neon_delims.2,
                        neon_luts.0,
                        neon_luts.2,
                    )
                }
                #[cfg(target_arch = "x86_64")]
                unsafe {
                    scan_non_plain_64_sse2(ptr.add(block_off))
                }
            };
            if (non_plain_mask == 0) & !carry_plain_dirty {
                if lf_mask == 0 {
                    if carry_eq == usize::MAX {
                        if eq_mask != 0 {
                            let rel_eq: usize = eq_mask.trailing_zeros() as usize;
                            carry_key_dirty |= (non_clean_mask & ((1u64 << rel_eq) - 1)) != 0;
                            carry_eq = block_off + rel_eq;
                        } else {
                            carry_key_dirty |= non_clean_mask != 0;
                        }
                    }
                    block_off += 64;
                    continue;
                }
                let block_line_base: usize = line_no;
                line_no += lf_mask.count_ones() as usize;
                let mut rem_lf: u64 = lf_mask;
                let mut rem_eq: u64 = eq_mask;
                let rel_end0: usize = rem_lf.trailing_zeros() as usize;
                rem_lf &= rem_lf - 1;
                let line_end0: usize = block_off + rel_end0;
                let cur_start0: usize = line_start;
                let prev_eq0: usize = carry_eq;
                let prev_kd0: bool = carry_key_dirty;
                carry_eq = usize::MAX;
                carry_key_dirty = false;
                let rel_eq0: usize = rem_eq.trailing_zeros() as usize;
                let (eq_pos0, k_dirty0): (usize, bool) = if prev_eq0 != usize::MAX {
                    (prev_eq0, prev_kd0)
                } else if rel_eq0 < rel_end0 {
                    let rel_s0: usize = cur_start0.saturating_sub(block_off);
                    let kbits0: u64 = ((1u64 << rel_eq0) - 1) & (u64::MAX << rel_s0);
                    (
                        block_off + rel_eq0,
                        prev_kd0 | ((non_clean_mask & kbits0) != 0),
                    )
                } else {
                    (usize::MAX, true)
                };
                rem_eq &= (!1u64) << rel_end0;
                if !k_dirty0
                    && eq_pos0 > cur_start0
                    && unsafe { *ptr.add(cur_start0) } > BYTE_ASCII_NINE
                {
                    unsafe {
                        out_ptr.add(out_len).write((
                            bytes.get_unchecked(cur_start0..eq_pos0),
                            bytes.get_unchecked(eq_pos0 + 1..line_end0),
                        ));
                    }
                    out_len += 1;
                } else if cur_start0 < line_end0 {
                    unsafe {
                        out.set_len(out_len);
                    }
                    return Err(clean_line_syntax_err(
                        block_line_base + 1,
                        eq_pos0 == usize::MAX,
                    ));
                }
                let mut rel_start: usize = rel_end0 + 1;
                while rem_lf != 0 {
                    let r_end: usize = rem_lf.trailing_zeros() as usize;
                    rem_lf &= rem_lf - 1;
                    let r_eq: usize = rem_eq.trailing_zeros() as usize;
                    rem_eq &= (!1u64) << r_end;
                    let r_start: usize = rel_start;
                    rel_start = r_end + 1;
                    let c_start: usize = block_off + r_start;
                    let l_end: usize = block_off + r_end;
                    if r_eq < r_end
                        && r_eq > r_start
                        && (non_clean_mask & (((1u64 << r_eq) - 1) & (u64::MAX << r_start))) == 0
                        && unsafe { *ptr.add(c_start) } > BYTE_ASCII_NINE
                    {
                        let eq_pos: usize = block_off + r_eq;
                        unsafe {
                            out_ptr.add(out_len).write((
                                bytes.get_unchecked(c_start..eq_pos),
                                bytes.get_unchecked(eq_pos + 1..l_end),
                            ));
                        }
                        out_len += 1;
                    } else if r_start < r_end {
                        unsafe {
                            out.set_len(out_len);
                        }
                        let err_ln: usize = block_line_base
                            + ((lf_mask & ((1u64 << r_end) - 1)).count_ones() as usize)
                            + 1;
                        return Err(clean_line_syntax_err(err_ln, r_eq >= r_end));
                    }
                }
                line_start = block_off + rel_start;
                if rel_start < 64 {
                    let tail_bits: u64 = u64::MAX << rel_start;
                    if rem_eq != 0 {
                        let rel_eq: usize = rem_eq.trailing_zeros() as usize;
                        let key_tail_bits: u64 = ((1u64 << rel_eq) - 1) & tail_bits;
                        carry_key_dirty = (non_clean_mask & key_tail_bits) != 0;
                        carry_eq = block_off + rel_eq;
                    } else {
                        carry_key_dirty = (non_clean_mask & tail_bits) != 0;
                    }
                }
                block_off += 64;
                continue;
            }
            let mut rem_lf: u64 = lf_mask;
            while rem_lf != 0 {
                let rel_end: usize = rem_lf.trailing_zeros() as usize;
                rem_lf &= rem_lf - 1;
                line_no += 1;
                let line_end: usize = block_off + rel_end;
                let cur_start: usize = line_start;
                line_start = line_end + 1;
                let prev_eq: usize = carry_eq;
                let prev_key_dirty: bool = carry_key_dirty;
                let prev_plain_dirty: bool = carry_plain_dirty;
                carry_eq = usize::MAX;
                carry_key_dirty = false;
                carry_plain_dirty = false;
                let first_b: u8 = unsafe { *ptr.add(cur_start) };
                let rel: usize = cur_start.saturating_sub(block_off);
                let line_bits: u64 = ((1u64 << rel_end) - 1) & (u64::MAX << rel);
                let line_eq: u64 = eq_mask & line_bits;
                let (eq_pos, key_dirty): (usize, bool) = if prev_eq != usize::MAX {
                    (prev_eq, prev_key_dirty)
                } else if line_eq != 0 {
                    let rel_eq: usize = line_eq.trailing_zeros() as usize;
                    let key_bits: u64 = ((1u64 << rel_eq) - 1) & (u64::MAX << rel);
                    (
                        block_off + rel_eq,
                        prev_key_dirty | ((non_clean_mask & key_bits) != 0),
                    )
                } else {
                    (usize::MAX, true)
                };
                let plain_dirty: bool = prev_plain_dirty | ((non_plain_mask & line_bits) != 0);
                if !plain_dirty && !key_dirty && eq_pos > cur_start && first_b > BYTE_ASCII_NINE {
                    unsafe {
                        out_ptr.add(out_len).write((
                            bytes.get_unchecked(cur_start..eq_pos),
                            bytes.get_unchecked(eq_pos + 1..line_end),
                        ));
                    }
                    out_len += 1;
                    continue;
                }
                if cur_start == line_end || first_b == BYTE_HASH {
                    continue;
                }
                let clean_end: usize = if unsafe { *ptr.add(line_end - 1) } == BYTE_CR {
                    line_end - 1
                } else {
                    line_end
                };
                if !key_dirty && eq_pos > cur_start && first_b > BYTE_ASCII_NINE {
                    let val_start: usize = eq_pos + 1;
                    if clean_end >= val_start + 2
                        && is_simple_quoted_in_block(
                            bytes,
                            (val_start, clean_end, block_off),
                            (non_clean_mask, non_plain_mask),
                        )
                    {
                        unsafe {
                            out_ptr.add(out_len).write((
                                bytes.get_unchecked(cur_start..eq_pos),
                                bytes.get_unchecked(val_start + 1..clean_end - 1),
                            ));
                        }
                        out_len += 1;
                        continue;
                    }
                }
                unsafe {
                    out.set_len(out_len);
                }
                parse_bytes_line(bytes, (cur_start, clean_end, line_no), out)?;
                out_ptr = out.as_mut_ptr();
                out_len = out.len();
                out_cap = out.capacity();
            }
            let block_end: usize = block_off + 64;
            if line_start < block_end {
                let rel: usize = line_start.saturating_sub(block_off);
                let tail_bits: u64 = u64::MAX << rel;
                if carry_eq == usize::MAX {
                    let tail_eq: u64 = eq_mask & tail_bits;
                    if tail_eq != 0 {
                        let rel_eq: usize = tail_eq.trailing_zeros() as usize;
                        let key_tail_bits: u64 = ((1u64 << rel_eq) - 1) & tail_bits;
                        carry_key_dirty |= (non_clean_mask & key_tail_bits) != 0;
                        carry_eq = block_off + rel_eq;
                    } else {
                        carry_key_dirty |= (non_clean_mask & tail_bits) != 0;
                    }
                }
                carry_plain_dirty |= (non_plain_mask & tail_bits) != 0;
            }
            block_off = block_end;
        }
        unsafe {
            out.set_len(out_len);
        }
    }
    while line_start < total_len {
        line_no += 1;
        let mut line_end: usize = find_lf(bytes, line_start);
        let next_line_start: usize = line_end + 1;
        if line_end > line_start && unsafe { *bytes.get_unchecked(line_end - 1) } == BYTE_CR {
            line_end -= 1;
        }
        parse_bytes_line(bytes, (line_start, line_end, line_no), out)?;
        line_start = next_line_start;
    }
    Ok(())
}
