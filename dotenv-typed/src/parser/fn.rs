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
#[inline(always)]
fn find_byte_simd(bytes: &[u8], start: usize, needle: u8, swar_needle: u64) -> usize {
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
/// - `&EntryStore` - Stored entries whose key ranges index into `key_buf`.
/// - `&mut BucketTable` - Target bucket table replaced with the rehashed heap table.
/// - `usize` - Requested minimum capacity.
#[cold]
pub(crate) fn rehash_buckets(
    key_buf: &[u8],
    entries: &EntryStore,
    buckets: &mut BucketTable,
    new_cap: usize,
) {
    let cap: usize = new_cap.max(INLINE_TAG_CAP * 4).next_power_of_two();
    let mask: usize = cap - 1;
    let mut next: Vec<u32> = vec![0u32; cap];
    let slice: &[EnvEntry] = entries.as_slice();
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

/// Resolves the stored `(val_start, val_end)` range for an exact `key_bytes` lookup.
///
/// # Arguments
///
/// - `&[u8]` - Backing byte buffer storing key slices.
/// - `&EntryStore` - Stored entries.
/// - `&BucketTable` - Inline tag table or heap open-addressing index.
/// - `&[u8]` - Exact key bytes to look up.
///
/// # Returns
///
/// - `Option<(usize, usize)>` - Value range if found.
#[inline(always)]
pub(crate) fn lookup_buckets_exact(
    key_buf: &[u8],
    entries: &EntryStore,
    buckets: &BucketTable,
    key_bytes: &[u8],
) -> Option<(usize, usize)> {
    let slice: &[EnvEntry] = entries.as_slice();
    if slice.is_empty() {
        return None;
    }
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
/// - `&mut EntryStore` - Entry storage to append or update.
/// - `&mut BucketTable` - Inline tag table or heap open-addressing index.
/// - `usize` - Key start byte offset inside `key_buf`.
/// - `usize` - Key end byte offset inside `key_buf`.
/// - `usize` - Value start virtual byte offset.
/// - `usize` - Value end virtual byte offset.
#[inline(always)]
pub(crate) fn upsert_buckets_exact(
    key_buf: &[u8],
    entries: &mut EntryStore,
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
        rehash_buckets(key_buf, entries, buckets, rehash_to);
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

/// Scans 16 contiguous bytes in one NEON pass and packs 4 structural 16-bit masks into a single `u64`.
///
/// Bit layout: `bits[0..16] = '\n'`, `bits[16..32] = '='`, `bits[32..48] = '#'|'$'|'"'|'\''`,
/// `bits[48..64] = ![A-Za-z0-9_]`.
///
/// # Arguments
///
/// - `*const u8` - Pointer to at least 16 readable bytes.
///
/// # Returns
///
/// - `u64` - Four packed 16-bit structural bitmasks.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
unsafe fn scan_block_16(ptr: *const u8) -> u64 {
    unsafe {
        let v: uint8x16_t = vld1q_u8(ptr);
        let lf: uint8x16_t = vceqq_u8(v, vdupq_n_u8(BYTE_LF));
        let eq: uint8x16_t = vceqq_u8(v, vdupq_n_u8(BYTE_EQ));
        let spec: uint8x16_t = vorrq_u8(
            vorrq_u8(
                vceqq_u8(v, vdupq_n_u8(BYTE_HASH)),
                vceqq_u8(v, vdupq_n_u8(BYTE_DOLLAR)),
            ),
            vorrq_u8(
                vceqq_u8(v, vdupq_n_u8(BYTE_DQUOTE)),
                vceqq_u8(v, vdupq_n_u8(BYTE_SQUOTE)),
            ),
        );
        let is_digit: uint8x16_t =
            vcleq_u8(vsubq_u8(v, vdupq_n_u8(BYTE_ASCII_ZERO)), vdupq_n_u8(9));
        let lower: uint8x16_t = vorrq_u8(v, vdupq_n_u8(ASCII_CASE_BIT));
        let is_alpha: uint8x16_t =
            vcleq_u8(vsubq_u8(lower, vdupq_n_u8(BYTE_LOWER_A)), vdupq_n_u8(25));
        let is_under: uint8x16_t = vceqq_u8(v, vdupq_n_u8(BYTE_UNDERSCORE));
        let bad_key: uint8x16_t = vmvnq_u8(vorrq_u8(vorrq_u8(is_digit, is_alpha), is_under));
        let weights: uint8x16_t = vld1q_u8(NEON_BIT_WEIGHTS.as_ptr());
        let p0: uint8x16_t = vandq_u8(lf, weights);
        let p1: uint8x16_t = vandq_u8(eq, weights);
        let p2: uint8x16_t = vandq_u8(spec, weights);
        let p3: uint8x16_t = vandq_u8(bad_key, weights);
        let t0: uint8x16_t = vpaddq_u8(p0, p1);
        let t1: uint8x16_t = vpaddq_u8(p2, p3);
        let t2: uint8x16_t = vpaddq_u8(t0, t1);
        let packed: uint8x16_t = vpaddq_u8(t2, t2);
        vgetq_lane_u64::<0>(vreinterpretq_u64_u8(packed))
    }
}

/// Scans 16 contiguous bytes in one SSE2 pass and packs 4 structural 16-bit masks into a single `u64`.
///
/// # Arguments
///
/// - `*const u8` - Pointer to at least 16 readable bytes.
///
/// # Returns
///
/// - `u64` - Four packed 16-bit structural bitmasks.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn scan_block_16(ptr: *const u8) -> u64 {
    unsafe {
        let v: __m128i = _mm_loadu_si128(ptr.cast::<__m128i>());
        let lf: u64 = _mm_movemask_epi8(_mm_cmpeq_epi8(v, _mm_set1_epi8(BYTE_LF as i8))) as u64;
        let eq: u64 = _mm_movemask_epi8(_mm_cmpeq_epi8(v, _mm_set1_epi8(BYTE_EQ as i8))) as u64;
        let spec_v: __m128i = _mm_or_si128(
            _mm_or_si128(
                _mm_cmpeq_epi8(v, _mm_set1_epi8(BYTE_HASH as i8)),
                _mm_cmpeq_epi8(v, _mm_set1_epi8(BYTE_DOLLAR as i8)),
            ),
            _mm_or_si128(
                _mm_cmpeq_epi8(v, _mm_set1_epi8(BYTE_DQUOTE as i8)),
                _mm_cmpeq_epi8(v, _mm_set1_epi8(BYTE_SQUOTE as i8)),
            ),
        );
        let spec: u64 = _mm_movemask_epi8(spec_v) as u64;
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
        let ok_key: u64 =
            _mm_movemask_epi8(_mm_or_si128(_mm_or_si128(is_digit, is_alpha), is_under)) as u64;
        let bad_key: u64 = (!ok_key) & 0xFFFF;
        lf | (eq << 16) | (spec << 32) | (bad_key << 48)
    }
}

/// Scans 64 contiguous bytes in one SIMD pass into four 64-bit structural bitmasks.
///
/// # Arguments
///
/// - `*const u8` - Pointer to at least 64 readable bytes.
///
/// # Returns
///
/// - `(u64, u64, u64, u64)` - `(lf_mask, eq_mask, spec_mask, bad_key_mask)`.
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[cfg(target_endian = "little")]
#[inline(always)]
unsafe fn scan_block_64(ptr: *const u8) -> (u64, u64, u64, u64) {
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
        let spec: u64 = ((w0 >> 32) & 0xFFFF)
            | (((w1 >> 32) & 0xFFFF) << 16)
            | (((w2 >> 32) & 0xFFFF) << 32)
            | (((w3 >> 32) & 0xFFFF) << 48);
        let bad: u64 = (w0 >> 48) | ((w1 >> 48) << 16) | ((w2 >> 48) << 32) | ((w3 >> 48) << 48);
        (lf, eq, spec, bad)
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
    let ptr: *const u8 = bytes.as_ptr();
    let mut lit_start: usize = 0;
    let mut i: usize = first_dollar;
    while i < len {
        #[cfg(target_endian = "little")]
        while i + 8 <= len {
            let word: u64 = unsafe { ptr.add(i).cast::<u64>().read_unaligned() };
            let xd: u64 = word ^ SWAR_DOLLAR;
            let has_dollar: u64 = xd.wrapping_sub(SWAR_LO) & !xd & SWAR_HI;
            if has_dollar == 0 {
                i += 8;
                continue;
            }
            i += (has_dollar.trailing_zeros() as usize) >> 3;
            break;
        }
        if i >= len {
            break;
        }
        if unsafe { *bytes.get_unchecked(i) } == BYTE_DOLLAR {
            if i + 1 < len && unsafe { *bytes.get_unchecked(i + 1) } == BYTE_LBRACE {
                let mut end_brace: usize = i + 2;
                while end_brace < len && unsafe { *bytes.get_unchecked(end_brace) } != BYTE_RBRACE {
                    end_brace += 1;
                }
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
        }
        i += 1;
    }
    if lit_start < len {
        sink.push_expanded_str(unsafe { raw.get_unchecked(lit_start..) });
    }
}

/// Parses a double-quoted value supporting `\n`, `\r`, `\t`, `\"`, `\\`, and `$VAR` interpolation.
///
/// Returns zero-copy range `(val_start, val_end)` when no escapes or `$` are present.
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
    let mut has_escape: bool = false;
    let mut first_dollar: usize = usize::MAX;
    let mut close_idx: Option<usize> = None;
    while scan < len {
        scan = find_dq_special_simd(bytes, scan);
        if scan >= len {
            break;
        }
        let b: u8 = unsafe { *bytes.get_unchecked(scan) };
        if b == BYTE_DQUOTE {
            close_idx = Some(scan);
            break;
        }
        if b == BYTE_BSLASH {
            has_escape = true;
            scan += 1;
            if scan >= len {
                return Err(EnvError::InvalidSyntax {
                    line: line_no,
                    detail: ERR_UNCLOSED_QUOTE.to_owned(),
                });
            }
            let esc_b: u8 = unsafe { *bytes.get_unchecked(scan) };
            if esc_b < BYTE_UTF8_MIN {
                if esc_b == BYTE_DOLLAR {
                    first_dollar = first_dollar.min(scan);
                }
                scan += 1;
            } else {
                let next_ch: char = rest[scan..].chars().next().unwrap_or_default();
                scan += next_ch.len_utf8();
            }
            continue;
        }
        if b == BYTE_DOLLAR {
            first_dollar = first_dollar.min(scan);
        }
        scan += 1;
    }
    let Some(end) = close_idx else {
        return Err(EnvError::InvalidSyntax {
            line: line_no,
            detail: ERR_UNCLOSED_QUOTE.to_owned(),
        });
    };
    if !has_escape {
        if first_dollar == usize::MAX {
            return Ok((rest_off, rest_off + end));
        }
        let val_start: usize = sink.expanded_pos();
        interpolate_into_sink(unsafe { rest.get_unchecked(..end) }, first_dollar, sink);
        return Ok((val_start, sink.expanded_pos()));
    }
    let inner: &str = unsafe { rest.get_unchecked(..end) };
    let mut unescaped: String = String::with_capacity(end);
    let inner_bytes: &[u8] = inner.as_bytes();
    let mut lit_start: usize = 0;
    let mut i: usize = 0;
    let mut unesc_first_dollar: usize = usize::MAX;
    while i < end {
        let b: u8 = inner_bytes[i];
        if b == BYTE_BSLASH {
            if lit_start < i {
                unescaped.push_str(&inner[lit_start..i]);
            }
            let esc_ch: char = inner[i + 1..].chars().next().unwrap_or_default();
            match esc_ch {
                'n' => unescaped.push('\n'),
                'r' => unescaped.push('\r'),
                't' => unescaped.push('\t'),
                '"' => unescaped.push('"'),
                '\\' => unescaped.push('\\'),
                '$' => {
                    unescaped.push('\\');
                    unesc_first_dollar = unesc_first_dollar.min(unescaped.len());
                    unescaped.push('$');
                }
                other => unescaped.push(other),
            }
            i += 1 + esc_ch.len_utf8();
            lit_start = i;
            continue;
        }
        if b == BYTE_DOLLAR {
            unesc_first_dollar = unesc_first_dollar.min(unescaped.len() + (i - lit_start));
        }
        i += 1;
    }
    if lit_start < end {
        unescaped.push_str(&inner[lit_start..end]);
    }
    let val_start: usize = sink.expanded_pos();
    if unesc_first_dollar != usize::MAX {
        interpolate_into_sink(&unescaped, unesc_first_dollar, sink);
    } else {
        sink.push_expanded_str(&unescaped);
    }
    Ok((val_start, sink.expanded_pos()))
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

/// Parses one line whose clean bounds `[line_start..line_end)` (without `\r`/`\n`) are already known.
///
/// # Arguments
///
/// - `&str` - Full `.env` source text.
/// - `&[u8]` - Byte view of `content`.
/// - `usize` - Base virtual offset of `content`.
/// - `usize` - Start byte offset of the line.
/// - `usize` - Exclusive end byte offset of the line (after optional `\r` strip).
/// - `usize` - 1-based line number for error reporting.
/// - `&mut S` - Destination sink.
///
/// # Returns
///
/// - `Result<(), EnvError>` - `Ok(())` on success or syntax error.
#[inline]
fn parse_line_bounds<S>(
    content: &str,
    bytes: &[u8],
    base: usize,
    line_start: usize,
    line_end: usize,
    line_no: usize,
    sink: &mut S,
) -> Result<(), EnvError>
where
    S: DotenvSink,
{
    let mut s: usize = line_start;
    while s < line_end && unsafe { *bytes.get_unchecked(s) }.is_ascii_whitespace() {
        s += 1;
    }
    if s >= line_end || unsafe { *bytes.get_unchecked(s) } == BYTE_HASH {
        return Ok(());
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
    sink.upsert_entry(base + key_start, base + key_end, val_start, val_end);
    Ok(())
}

/// Emits a validated clean unquoted key-value entry from `[key_start..eq_pos)` and `[eq_pos + 1..clean_end)`.
///
/// # Arguments
///
/// - `&str` - Source `.env` text.
/// - `*const u8` - Base byte pointer of `content`.
/// - `usize` - Base virtual offset of `content`.
/// - `usize` - Start offset of key.
/// - `usize` - Offset of `=`.
/// - `usize` - Clean end offset of line (after optional `\r` strip).
/// - `&mut S` - Destination sink.
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[cfg(target_endian = "little")]
#[inline(always)]
fn emit_clean_unquoted<S>(
    content: &str,
    ptr: *const u8,
    base: usize,
    key_start: usize,
    eq_pos: usize,
    clean_end: usize,
    sink: &mut S,
) where
    S: DotenvSink,
{
    let val_start: usize = eq_pos + 1;
    let mut val_end: usize = clean_end;
    let last_b: u8 = unsafe { *ptr.add(val_end - 1) };
    if last_b.wrapping_sub(ASCII_PRINT_MIN) >= ASCII_PRINT_SPAN {
        while unsafe { *ptr.add(val_end - 1) }.is_ascii_whitespace() {
            val_end -= 1;
        }
        if unsafe { *ptr.add(val_end - 1) } >= BYTE_UTF8_MIN {
            val_end = val_start
                + unsafe { content.get_unchecked(val_start..val_end) }
                    .trim_end()
                    .len();
        }
    }
    sink.upsert_entry(
        base + key_start,
        base + eq_pos,
        base + val_start,
        base + val_end,
    );
}

/// Returns whether a non-empty line starting at `key_start` has a valid leading key byte and is not `export `.
///
/// # Arguments
///
/// - `&[u8]` - Full input byte slice.
/// - `usize` - Starting offset of the line.
/// - `usize` - Clean end offset of the line.
///
/// # Returns
///
/// - `bool` - `true` when the line begins with a valid key lead byte and not `export `.
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[cfg(target_endian = "little")]
#[inline(always)]
fn is_direct_key_start(bytes: &[u8], key_start: usize, clean_end: usize) -> bool {
    let first_b: u8 = unsafe { *bytes.get_unchecked(key_start) };
    (first_b.is_ascii_alphabetic() || first_b == BYTE_UNDERSCORE)
        && (first_b != BYTE_LOWER_E
            || (clean_end - key_start) < EXPORT_PREFIX.len()
            || unsafe { bytes.get_unchecked(key_start..key_start + EXPORT_PREFIX.len()) }
                != EXPORT_PREFIX.as_bytes())
}

/// Parses `.env` content into any [`DotenvSink`] using a non-overlapping 64-byte NEON/SSE2 structural bitmask scanner.
///
/// Every 64-byte block is loaded into SIMD registers exactly once; lines crossing a 64-byte boundary
/// carry their `=` offset and key/special flags across the block edge without re-scanning bytes.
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
#[inline]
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
    let ptr: *const u8 = bytes.as_ptr();
    let mut line_start: usize = 0;
    let mut line_no: usize = 0;
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    #[cfg(target_endian = "little")]
    {
        let mut block_off: usize = 0;
        let mut carry_eq: usize = usize::MAX;
        let mut carry_bad_key: bool = false;
        let mut carry_spec: bool = false;
        while block_off + 64 <= total_len {
            let (lf_mask, eq_mask, spec_mask, bad_key_mask): (u64, u64, u64, u64) =
                unsafe { scan_block_64(ptr.add(block_off)) };
            let mut rem_lf: u64 = lf_mask;
            while rem_lf != 0 {
                let rel_end: usize = rem_lf.trailing_zeros() as usize;
                rem_lf &= rem_lf - 1;
                line_no += 1;
                let line_end: usize = block_off + rel_end;
                let clean_end: usize =
                    if line_end > line_start && unsafe { *ptr.add(line_end - 1) } == BYTE_CR {
                        line_end - 1
                    } else {
                        line_end
                    };
                let cur_start: usize = line_start;
                line_start = line_end + 1;
                if cur_start == clean_end {
                    carry_eq = usize::MAX;
                    carry_bad_key = false;
                    carry_spec = false;
                    continue;
                }
                let first_b: u8 = unsafe { *ptr.add(cur_start) };
                if first_b == BYTE_HASH {
                    carry_eq = usize::MAX;
                    carry_bad_key = false;
                    carry_spec = false;
                    continue;
                }
                if cur_start >= block_off {
                    let rel: usize = cur_start - block_off;
                    let rel_clean_end: usize = clean_end - block_off;
                    let line_bits: u64 = ((1u64 << rel_clean_end) - 1) & !((1u64 << rel) - 1);
                    let line_eq: u64 = eq_mask & line_bits;
                    if line_eq != 0 && is_direct_key_start(bytes, cur_start, clean_end) {
                        let rel_eq: usize = line_eq.trailing_zeros() as usize;
                        let key_bits: u64 = ((1u64 << rel_eq) - 1) & !((1u64 << rel) - 1);
                        if (bad_key_mask & key_bits) == 0 {
                            let rel_val: usize = rel_eq + 1;
                            if rel_val < rel_clean_end {
                                let val_bits: u64 =
                                    ((1u64 << rel_clean_end) - 1) & !((1u64 << rel_val) - 1);
                                if unsafe { *ptr.add(block_off + rel_val) } > BYTE_SPACE
                                    && (spec_mask & val_bits) == 0
                                {
                                    emit_clean_unquoted(
                                        content,
                                        ptr,
                                        base,
                                        cur_start,
                                        block_off + rel_eq,
                                        clean_end,
                                        sink,
                                    );
                                    continue;
                                }
                            } else {
                                sink.upsert_entry(
                                    base + cur_start,
                                    base + block_off + rel_eq,
                                    0,
                                    0,
                                );
                                continue;
                            }
                        }
                    }
                } else {
                    let prev_eq: usize = carry_eq;
                    let prev_bad: bool = carry_bad_key;
                    let prev_spec: bool = carry_spec;
                    carry_eq = usize::MAX;
                    carry_bad_key = false;
                    carry_spec = false;
                    let head_len: usize = clean_end.saturating_sub(block_off);
                    let head_bits: u64 = (1u64 << head_len) - 1;
                    if prev_eq != usize::MAX {
                        if !prev_bad
                            && !prev_spec
                            && (spec_mask & head_bits) == 0
                            && is_direct_key_start(bytes, cur_start, clean_end)
                        {
                            let val_pos: usize = prev_eq + 1;
                            if val_pos < clean_end {
                                if unsafe { *ptr.add(val_pos) } > BYTE_SPACE {
                                    emit_clean_unquoted(
                                        content, ptr, base, cur_start, prev_eq, clean_end, sink,
                                    );
                                    continue;
                                }
                            } else {
                                sink.upsert_entry(base + cur_start, base + prev_eq, 0, 0);
                                continue;
                            }
                        }
                    } else if !prev_bad && is_direct_key_start(bytes, cur_start, clean_end) {
                        let head_eq: u64 = eq_mask & head_bits;
                        if head_eq != 0 {
                            let rel_eq: usize = head_eq.trailing_zeros() as usize;
                            let key_head_bits: u64 = (1u64 << rel_eq) - 1;
                            if (bad_key_mask & key_head_bits) == 0 {
                                let eq_pos: usize = block_off + rel_eq;
                                let rel_val: usize = rel_eq + 1;
                                if rel_val < head_len {
                                    let val_bits: u64 = head_bits & !((1u64 << rel_val) - 1);
                                    if unsafe { *ptr.add(eq_pos + 1) } > BYTE_SPACE
                                        && (spec_mask & val_bits) == 0
                                    {
                                        emit_clean_unquoted(
                                            content, ptr, base, cur_start, eq_pos, clean_end, sink,
                                        );
                                        continue;
                                    }
                                } else {
                                    sink.upsert_entry(base + cur_start, base + eq_pos, 0, 0);
                                    continue;
                                }
                            }
                        }
                    }
                }
                parse_line_bounds(content, bytes, base, cur_start, clean_end, line_no, sink)?;
            }
            let block_end: usize = block_off + 64;
            if line_start < block_end {
                if line_start >= block_off {
                    let rel: usize = line_start - block_off;
                    let tail_bits: u64 = !((1u64 << rel) - 1);
                    let tail_eq: u64 = eq_mask & tail_bits;
                    if tail_eq != 0 {
                        let rel_eq: usize = tail_eq.trailing_zeros() as usize;
                        carry_eq = block_off + rel_eq;
                        let key_bits: u64 = ((1u64 << rel_eq) - 1) & tail_bits;
                        carry_bad_key = (bad_key_mask & key_bits) != 0;
                        let val_tail_bits: u64 = if rel_eq + 1 < 64 {
                            !((1u64 << (rel_eq + 1)) - 1)
                        } else {
                            0
                        };
                        carry_spec = (spec_mask & val_tail_bits) != 0;
                    } else {
                        carry_eq = usize::MAX;
                        carry_bad_key = (bad_key_mask & tail_bits) != 0;
                        carry_spec = false;
                    }
                } else if carry_eq != usize::MAX {
                    carry_spec |= spec_mask != 0;
                } else if eq_mask != 0 {
                    let rel_eq: usize = eq_mask.trailing_zeros() as usize;
                    carry_eq = block_off + rel_eq;
                    let key_bits: u64 = (1u64 << rel_eq) - 1;
                    carry_bad_key |= (bad_key_mask & key_bits) != 0;
                    let val_tail_bits: u64 = if rel_eq + 1 < 64 {
                        !((1u64 << (rel_eq + 1)) - 1)
                    } else {
                        0
                    };
                    carry_spec = (spec_mask & val_tail_bits) != 0;
                } else {
                    carry_bad_key |= bad_key_mask != 0;
                }
            }
            block_off = block_end;
        }
    }
    while line_start < total_len {
        line_no += 1;
        let mut line_end: usize = find_lf(bytes, line_start);
        let next_line_start: usize = line_end + 1;
        if line_end > line_start && unsafe { *bytes.get_unchecked(line_end - 1) } == BYTE_CR {
            line_end -= 1;
        }
        parse_line_bounds(content, bytes, base, line_start, line_end, line_no, sink)?;
        line_start = next_line_start;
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
