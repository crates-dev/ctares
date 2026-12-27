use super::*;

/// Reads the ARMv8 virtual timer count register in a single userspace instruction.
///
/// # Returns
///
/// - `u64` - Monotonic hardware counter ticks.
#[cfg(target_arch = "aarch64")]
#[cfg_attr(not(debug_assertions), inline(always))]
pub(crate) fn read_hw_counter() -> u64 {
    let ticks: u64;
    // SAFETY: `cntvct_el0` is an unprivileged read-only architectural counter on ARMv8.
    unsafe {
        asm!(
            "mrs {}, cntvct_el0",
            out(reg) ticks,
            options(nomem, nostack, preserves_flags),
        );
    }
    ticks
}

/// Reads the ARMv8 timer frequency register in Hz.
///
/// # Returns
///
/// - `u64` - Counter frequency in ticks per second.
#[cfg(target_arch = "aarch64")]
#[cold]
#[inline(never)]
pub(crate) fn read_hw_freq() -> u64 {
    let freq: u64;
    // SAFETY: `cntfrq_el0` is an unprivileged read-only architectural frequency register on ARMv8.
    unsafe {
        asm!(
            "mrs {}, cntfrq_el0",
            out(reg) freq,
            options(nomem, nostack, preserves_flags),
        );
    }
    freq.max(1_000)
}

/// Copies `len` bytes from `src` to non-overlapping `dst`, inlining `len <= 64` to avoid libc `memcpy`.
///
/// # Arguments
///
/// - `*const u8` - Source byte pointer.
/// - `*mut u8` - Non-overlapping destination byte pointer.
/// - `usize` - Number of bytes to copy.
#[inline(always)]
pub(crate) unsafe fn copy_short_bytes(src: *const u8, dst: *mut u8, len: usize) {
    // SAFETY: Caller guarantees `src` is readable for `len` and `dst` is writable for `len` without overlap.
    unsafe {
        if len > 64 {
            copy_nonoverlapping(src, dst, len);
        } else if len >= 32 {
            write_unaligned(dst.cast::<u128>(), read_unaligned(src.cast::<u128>()));
            write_unaligned(
                dst.add(16).cast::<u128>(),
                read_unaligned(src.add(16).cast::<u128>()),
            );
            write_unaligned(
                dst.add(len - 32).cast::<u128>(),
                read_unaligned(src.add(len - 32).cast::<u128>()),
            );
            write_unaligned(
                dst.add(len - 16).cast::<u128>(),
                read_unaligned(src.add(len - 16).cast::<u128>()),
            );
        } else if len >= 16 {
            write_unaligned(dst.cast::<u128>(), read_unaligned(src.cast::<u128>()));
            write_unaligned(
                dst.add(len - 16).cast::<u128>(),
                read_unaligned(src.add(len - 16).cast::<u128>()),
            );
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

/// Copies a shared prefix of `len >= 32` bytes to four non-overlapping destinations, loading each 16-byte chunk once from `src`.
///
/// # Arguments
///
/// - `*const u8` - Shared source prefix pointer.
/// - `[*mut u8; 4]` - Four non-overlapping destination pointers.
/// - `usize` - Prefix byte length (`>= 32`).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn copy_prefix_bytes_4_aarch64(src: *const u8, dsts: [*mut u8; 4], len: usize) {
    // SAFETY: Caller guarantees `len >= 32`, `src` readable for `len`, and each `dsts[k]` writable for `len` without overlap.
    unsafe {
        let mut off: usize = 0;
        while off + 64 <= len {
            let v0: uint8x16_t = vld1q_u8(src.add(off));
            let v1: uint8x16_t = vld1q_u8(src.add(off + 16));
            let v2: uint8x16_t = vld1q_u8(src.add(off + 32));
            let v3: uint8x16_t = vld1q_u8(src.add(off + 48));
            vst1q_u8(dsts[0].add(off), v0);
            vst1q_u8(dsts[0].add(off + 16), v1);
            vst1q_u8(dsts[0].add(off + 32), v2);
            vst1q_u8(dsts[0].add(off + 48), v3);
            vst1q_u8(dsts[1].add(off), v0);
            vst1q_u8(dsts[1].add(off + 16), v1);
            vst1q_u8(dsts[1].add(off + 32), v2);
            vst1q_u8(dsts[1].add(off + 48), v3);
            vst1q_u8(dsts[2].add(off), v0);
            vst1q_u8(dsts[2].add(off + 16), v1);
            vst1q_u8(dsts[2].add(off + 32), v2);
            vst1q_u8(dsts[2].add(off + 48), v3);
            vst1q_u8(dsts[3].add(off), v0);
            vst1q_u8(dsts[3].add(off + 16), v1);
            vst1q_u8(dsts[3].add(off + 32), v2);
            vst1q_u8(dsts[3].add(off + 48), v3);
            off += 64;
        }
        if off + 32 <= len {
            let v0: uint8x16_t = vld1q_u8(src.add(off));
            let v1: uint8x16_t = vld1q_u8(src.add(off + 16));
            vst1q_u8(dsts[0].add(off), v0);
            vst1q_u8(dsts[0].add(off + 16), v1);
            vst1q_u8(dsts[1].add(off), v0);
            vst1q_u8(dsts[1].add(off + 16), v1);
            vst1q_u8(dsts[2].add(off), v0);
            vst1q_u8(dsts[2].add(off + 16), v1);
            vst1q_u8(dsts[3].add(off), v0);
            vst1q_u8(dsts[3].add(off + 16), v1);
        }
        let t0: uint8x16_t = vld1q_u8(src.add(len - 32));
        let t1: uint8x16_t = vld1q_u8(src.add(len - 16));
        let off_t0: usize = len - 32;
        let off_t1: usize = len - 16;
        vst1q_u8(dsts[0].add(off_t0), t0);
        vst1q_u8(dsts[0].add(off_t1), t1);
        vst1q_u8(dsts[1].add(off_t0), t0);
        vst1q_u8(dsts[1].add(off_t1), t1);
        vst1q_u8(dsts[2].add(off_t0), t0);
        vst1q_u8(dsts[2].add(off_t1), t1);
        vst1q_u8(dsts[3].add(off_t0), t0);
        vst1q_u8(dsts[3].add(off_t1), t1);
    }
}

/// Copies `len` bytes (`>= 32`) inline using unaligned 128-bit vector loads/stores without calling libc `memcpy`.
///
/// # Arguments
///
/// - `*const u8` - Source byte pointer.
/// - `*mut u8` - Non-overlapping destination byte pointer.
/// - `usize` - Byte count (`>= 32`).
#[inline(always)]
pub(crate) unsafe fn copy_prefix_bytes_inline(src: *const u8, dst: *mut u8, len: usize) {
    // SAFETY: Caller guarantees `len >= 32`, `src` is readable for `len`, and `dst` is writable for `len` without overlap.
    unsafe {
        let mut off: usize = 0;
        while off + 32 <= len {
            write_unaligned(
                dst.add(off).cast::<u128>(),
                read_unaligned(src.add(off).cast::<u128>()),
            );
            write_unaligned(
                dst.add(off + 16).cast::<u128>(),
                read_unaligned(src.add(off + 16).cast::<u128>()),
            );
            off += 32;
        }
        write_unaligned(
            dst.add(len - 32).cast::<u128>(),
            read_unaligned(src.add(len - 32).cast::<u128>()),
        );
        write_unaligned(
            dst.add(len - 16).cast::<u128>(),
            read_unaligned(src.add(len - 16).cast::<u128>()),
        );
    }
}

/// Clones a short `&str` into an owned `String` using inline copy for `<= 64` bytes.
///
/// # Arguments
///
/// - `&str` - Source UTF-8 string slice.
///
/// # Returns
///
/// - `String` - Newly allocated owned copy.
#[inline(always)]
pub(crate) fn clone_short_str(s: &str) -> String {
    let bytes: &[u8] = s.as_bytes();
    let len: usize = bytes.len();
    let mut buf: Vec<u8> = Vec::with_capacity(len);
    // SAFETY: `buf` has capacity `len` and `bytes` is valid UTF-8.
    unsafe {
        copy_short_bytes(bytes.as_ptr(), buf.as_mut_ptr(), len);
        buf.set_len(len);
        String::from_utf8_unchecked(buf)
    }
}

/// Copies `len` bytes (`0..=63`) inline without calling libc `memcpy` so NEON registers stay live.
///
/// # Arguments
///
/// - `*const u8` - Source byte pointer.
/// - `*mut u8` - Non-overlapping destination byte pointer.
/// - `usize` - Byte count in `0..=63`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
unsafe fn copy_short_le64(src: *const u8, dst: *mut u8, len: usize) {
    // SAFETY: Caller guarantees `len <= 63`, `src` is readable for `len`, and `dst` is writable for `len`.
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
    abcd_init: uint32x4_t,
    efgh_init: uint32x4_t,
    mut m0: uint32x4_t,
    mut m1: uint32x4_t,
    mut m2: uint32x4_t,
    mut m3: uint32x4_t,
    k_ptr: *const u32,
) -> (uint32x4_t, uint32x4_t) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `k_ptr` points to 64 `u32` constants.
    unsafe {
        let mut abcd: uint32x4_t = abcd_init;
        let mut efgh: uint32x4_t = efgh_init;
        let mut round_group: usize = 0;
        while round_group < 48 {
            let wk0: uint32x4_t = vaddq_u32(m0, vld1q_u32(k_ptr.add(round_group)));
            let t0: uint32x4_t = abcd;
            abcd = vsha256hq_u32(abcd, efgh, wk0);
            efgh = vsha256h2q_u32(efgh, t0, wk0);
            m0 = vsha256su1q_u32(vsha256su0q_u32(m0, m1), m2, m3);
            let wk1: uint32x4_t = vaddq_u32(m1, vld1q_u32(k_ptr.add(round_group + 4)));
            let t1: uint32x4_t = abcd;
            abcd = vsha256hq_u32(abcd, efgh, wk1);
            efgh = vsha256h2q_u32(efgh, t1, wk1);
            m1 = vsha256su1q_u32(vsha256su0q_u32(m1, m2), m3, m0);
            let wk2: uint32x4_t = vaddq_u32(m2, vld1q_u32(k_ptr.add(round_group + 8)));
            let t2: uint32x4_t = abcd;
            abcd = vsha256hq_u32(abcd, efgh, wk2);
            efgh = vsha256h2q_u32(efgh, t2, wk2);
            m2 = vsha256su1q_u32(vsha256su0q_u32(m2, m3), m0, m1);
            let wk3: uint32x4_t = vaddq_u32(m3, vld1q_u32(k_ptr.add(round_group + 12)));
            let t3: uint32x4_t = abcd;
            abcd = vsha256hq_u32(abcd, efgh, wk3);
            efgh = vsha256h2q_u32(efgh, t3, wk3);
            m3 = vsha256su1q_u32(vsha256su0q_u32(m3, m0), m1, m2);
            round_group += 16;
        }
        let wk12: uint32x4_t = vaddq_u32(m0, vld1q_u32(k_ptr.add(48)));
        let t12: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, wk12);
        efgh = vsha256h2q_u32(efgh, t12, wk12);
        let wk13: uint32x4_t = vaddq_u32(m1, vld1q_u32(k_ptr.add(52)));
        let t13: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, wk13);
        efgh = vsha256h2q_u32(efgh, t13, wk13);
        let wk14: uint32x4_t = vaddq_u32(m2, vld1q_u32(k_ptr.add(56)));
        let t14: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, wk14);
        efgh = vsha256h2q_u32(efgh, t14, wk14);
        let wk15: uint32x4_t = vaddq_u32(m3, vld1q_u32(k_ptr.add(60)));
        let t15: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, wk15);
        efgh = vsha256h2q_u32(efgh, t15, wk15);
        (vaddq_u32(abcd, abcd_init), vaddq_u32(efgh, efgh_init))
    }
}

/// Loads one 64-byte big-endian block and compresses it in NEON registers.
///
/// # Arguments
///
/// - `uint32x4_t` - Current `[a, b, c, d]` state vector.
/// - `uint32x4_t` - Current `[e, f, g, h]` state vector.
/// - `*const u8` - Pointer to 64 readable bytes.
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
    ptr: *const u8,
    k_ptr: *const u32,
) -> (uint32x4_t, uint32x4_t) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support and 64 readable bytes at `ptr`.
    unsafe {
        let m0: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr)));
        let m1: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(16))));
        let m2: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(32))));
        let m3: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(48))));
        sha256_block_regs_aarch64(abcd, efgh, m0, m1, m2, m3, k_ptr)
    }
}

/// Compresses one 64-byte block using ARMv8 SHA-2 hardware instructions.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Mutable SHA-256 state vector.
/// - `&[u8; SHA256_BLOCK_LEN]` - Input 64-byte message block.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[inline]
unsafe fn sha256_compress_aarch64(state: &mut [u32; 8], block: &[u8; SHA256_BLOCK_LEN]) {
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
    detect_aarch64_sha2!()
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

/// Reports whether Intel SHA-NI + SSE4.1 instructions are available for release/native `x86_64` dispatch.
///
/// # Returns
///
/// - `bool` - `true` when SHA-NI + SSE4.1 are statically enabled or detected at runtime in release builds.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[inline(always)]
pub(crate) fn x86_sha_available() -> bool {
    #[cfg(all(target_feature = "sha", target_feature = "sse4.1"))]
    {
        true
    }
    #[cfg(not(all(target_feature = "sha", target_feature = "sse4.1")))]
    {
        has_x86_sha()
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
/// - `&mut [u32; 8]` - Mutable SHA-256 state vector.
/// - `&[u8; SHA256_BLOCK_LEN]` - Input 64-byte message block.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
unsafe fn sha256_compress_x86_sha(state: &mut [u32; 8], block: &[u8; SHA256_BLOCK_LEN]) {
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

/// Computes one-shot SHA-256 on x86_64 keeping `(st0, st1)` resident in XMM registers across all blocks.
///
/// # Arguments
///
/// - `[u32; 8]` - Starting 8-word SHA-256 state.
/// - `u64` - Bytes already absorbed into `state`.
/// - `&[u8]` - Remaining message bytes.
///
/// # Returns
///
/// - `[u8; SHA256_DIGEST_LEN]` - 32-byte big-endian digest.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
unsafe fn sha256_oneshot_x86_sha(
    mut state: [u32; 8],
    prefix_bytes: u64,
    data: &[u8],
) -> [u8; SHA256_DIGEST_LEN] {
    let total_bytes: u64 = prefix_bytes.wrapping_add(data.len() as u64);
    let (chunks, rem): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) = data.as_chunks::<SHA256_BLOCK_LEN>();
    unsafe {
        let shuf_mask: __m128i = _mm_set_epi8(12, 13, 14, 15, 8, 9, 10, 11, 4, 5, 6, 7, 0, 1, 2, 3);
        let k_ptr: *const __m128i = SHA256_K.as_ptr().cast::<__m128i>();
        let (mut st0, mut st1): (__m128i, __m128i) = sha256_load_state_x86_sha(&state);
        for block in chunks {
            (st0, st1) = sha256_block_regs_x86_sha(st0, st1, block.as_ptr(), k_ptr, shuf_mask);
        }
        let mut buf: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
        buf[..rem.len()].copy_from_slice(rem);
        buf[rem.len()] = 0x80;
        if rem.len() >= 56 {
            (st0, st1) = sha256_block_regs_x86_sha(st0, st1, buf.as_ptr(), k_ptr, shuf_mask);
            buf = [0u8; SHA256_BLOCK_LEN];
        }
        let bit_len: u64 = total_bytes.wrapping_mul(8);
        buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
        (st0, st1) = sha256_block_regs_x86_sha(st0, st1, buf.as_ptr(), k_ptr, shuf_mask);
        sha256_store_state_x86_sha(st0, st1, &mut state);
    }
    let mut out: [u8; SHA256_DIGEST_LEN] = [0u8; SHA256_DIGEST_LEN];
    let mut i: usize = 0;
    while i < 8 {
        let bytes: [u8; 4] = state[i].to_be_bytes();
        let off: usize = i * 4;
        out[off] = bytes[0];
        out[off + 1] = bytes[1];
        out[off + 2] = bytes[2];
        out[off + 3] = bytes[3];
        i += 1;
    }
    out
}

/// Executes one scalar SHA-256 compression round updating the 8-word working state.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Working state words `[a, b, c, d, e, f, g, h]`.
/// - `u32` - Sum `SHA256_K[i].wrapping_add(w[i])`.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
#[cfg(not(all(target_feature = "sha", target_feature = "sse4.1")))]
#[inline(always)]
fn sha256_round_scalar(v: &mut [u32; 8], kw: u32) {
    let s1: u32 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
    let ch: u32 = (v[4] & v[5]) ^ ((!v[4]) & v[6]);
    let t1: u32 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(kw);
    let s0: u32 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
    let maj: u32 = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
    let next_e: u32 = v[3].wrapping_add(t1);
    let next_a: u32 = t1.wrapping_add(s0.wrapping_add(maj));
    v[7] = v[6];
    v[6] = v[5];
    v[5] = v[4];
    v[4] = next_e;
    v[3] = v[2];
    v[2] = v[1];
    v[1] = v[0];
    v[0] = next_a;
}

/// Compresses one 64-byte block using a rolling 16-word scalar SHA-256 fallback.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Mutable SHA-256 state vector.
/// - `&[u8; SHA256_BLOCK_LEN]` - Input 64-byte message block.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
#[cfg(not(all(target_feature = "sha", target_feature = "sse4.1")))]
#[inline(always)]
fn sha256_compress_scalar(state: &mut [u32; 8], block: &[u8; SHA256_BLOCK_LEN]) {
    let mut w: [u32; 16] = [0u32; 16];
    let mut i: usize = 0;
    while i < 16 {
        let j: usize = i * 4;
        w[i] = u32::from_be_bytes([block[j], block[j + 1], block[j + 2], block[j + 3]]);
        i += 1;
    }
    let mut v: [u32; 8] = *state;
    let mut base: usize = 0;
    while base < 64 {
        if base > 0 {
            let mut k: usize = 0;
            while k < 16 {
                let w15: u32 = w[(k + 1) & 15];
                let w2: u32 = w[(k + 14) & 15];
                let s0: u32 = w15.rotate_right(7) ^ w15.rotate_right(18) ^ (w15 >> 3);
                let s1: u32 = w2.rotate_right(17) ^ w2.rotate_right(19) ^ (w2 >> 10);
                w[k] = w[k]
                    .wrapping_add(s0)
                    .wrapping_add(w[(k + 9) & 15])
                    .wrapping_add(s1);
                k += 1;
            }
        }
        let mut r: usize = 0;
        while r < 16 {
            let idx: usize = base + r;
            sha256_round_scalar(&mut v, SHA256_K[idx].wrapping_add(w[r]));
            sha256_round_scalar(&mut v, SHA256_K[idx + 1].wrapping_add(w[r + 1]));
            sha256_round_scalar(&mut v, SHA256_K[idx + 2].wrapping_add(w[r + 2]));
            sha256_round_scalar(&mut v, SHA256_K[idx + 3].wrapping_add(w[r + 3]));
            r += 4;
        }
        base += 16;
    }
    let mut s: usize = 0;
    while s < 8 {
        state[s] = state[s].wrapping_add(v[s]);
        s += 1;
    }
}

/// Compresses one 64-byte block into `state`, dispatching to hardware SHA-2 when available.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Mutable SHA-256 state vector.
/// - `&[u8; SHA256_BLOCK_LEN]` - Input 64-byte message block.
#[inline]
fn sha256_compress(state: &mut [u32; 8], block: &[u8; SHA256_BLOCK_LEN]) {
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

/// Pre-compresses all full 64-byte blocks of `prefix` into `inner_state` once per batch.
///
/// # Arguments
///
/// - `&[u32; 8]` - Base HMAC-SHA256 inner midstate after absorbing `ipad`.
/// - `&[u8]` - Shared constant signing-input prefix bytes across the batch.
///
/// # Returns
///
/// - `([u32; 8], usize)` - Advanced inner SHA-256 state and exact byte offset (`blocks * 64`) absorbed.
#[inline]
pub(crate) fn sha256_absorb_prefix_blocks(
    inner_state: &[u32; 8],
    prefix: &[u8],
) -> ([u32; 8], usize) {
    let mut state: [u32; 8] = *inner_state;
    let (chunks, _): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) = prefix.as_chunks::<SHA256_BLOCK_LEN>();
    for block in chunks {
        sha256_compress(&mut state, block);
    }
    (state, chunks.len() * SHA256_BLOCK_LEN)
}

/// Computes SHA-256 over `data` starting from a block-aligned `state` and `prefix_bytes`.
///
/// # Arguments
///
/// - `[u32; 8]` - Starting 8-word SHA-256 state.
/// - `u64` - Bytes already absorbed into `state`.
/// - `&[u8]` - Remaining message bytes.
///
/// # Returns
///
/// - `[u8; SHA256_DIGEST_LEN]` - 32-byte big-endian digest.
#[inline]
fn sha256_oneshot_from_state(
    state: [u32; 8],
    prefix_bytes: u64,
    data: &[u8],
) -> [u8; SHA256_DIGEST_LEN] {
    #[cfg(all(target_arch = "x86_64", target_feature = "sha"))]
    {
        unsafe { sha256_oneshot_x86_sha(state, prefix_bytes, data) }
    }
    #[cfg(not(all(target_arch = "x86_64", target_feature = "sha")))]
    {
        #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
        if has_x86_sha() {
            return unsafe { sha256_oneshot_x86_sha(state, prefix_bytes, data) };
        }
        let mut state: [u32; 8] = state;
        let total_bytes: u64 = prefix_bytes.wrapping_add(data.len() as u64);
        let (chunks, rem): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            data.as_chunks::<SHA256_BLOCK_LEN>();
        for block in chunks {
            sha256_compress(&mut state, block);
        }
        let mut buf: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
        buf[..rem.len()].copy_from_slice(rem);
        buf[rem.len()] = 0x80;
        if rem.len() >= 56 {
            sha256_compress(&mut state, &buf);
            buf = [0u8; SHA256_BLOCK_LEN];
        }
        let bit_len: u64 = total_bytes.wrapping_mul(8);
        buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
        sha256_compress(&mut state, &buf);
        let mut out: [u8; SHA256_DIGEST_LEN] = [0u8; SHA256_DIGEST_LEN];
        let mut i: usize = 0;
        while i < 8 {
            let bytes: [u8; 4] = state[i].to_be_bytes();
            let off: usize = i * 4;
            out[off] = bytes[0];
            out[off + 1] = bytes[1];
            out[off + 2] = bytes[2];
            out[off + 3] = bytes[3];
            i += 1;
        }
        out
    }
}

/// Compresses two independent 64-byte SHA-256 blocks from the same initial state simultaneously via interleaved ARMv8 SHA-2 pipelines.
///
/// # Arguments
///
/// - `(uint32x4_t, uint32x4_t)` - Shared initial `(abcd, efgh)` state.
/// - `[uint32x4_t; 4]` - Stream A big-endian message words `[m0, m1, m2, m3]`.
/// - `[uint32x4_t; 4]` - Stream B big-endian message words `[m0, m1, m2, m3]`.
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `((uint32x4_t, uint32x4_t), (uint32x4_t, uint32x4_t))` - Updated `(stream_a, stream_b)` state pairs.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
unsafe fn sha256_block_dual_regs_aarch64(
    init: (uint32x4_t, uint32x4_t),
    a_words: [uint32x4_t; 4],
    b_words: [uint32x4_t; 4],
    k_ptr: *const u32,
) -> ((uint32x4_t, uint32x4_t), (uint32x4_t, uint32x4_t)) {
    let (abcd_init, efgh_init): (uint32x4_t, uint32x4_t) = init;
    let [mut a0, mut a1, mut a2, mut a3]: [uint32x4_t; 4] = a_words;
    let [mut b0, mut b1, mut b2, mut b3]: [uint32x4_t; 4] = b_words;
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `k_ptr` points to 64 `u32` constants.
    unsafe {
        let mut a_abcd: uint32x4_t = abcd_init;
        let mut a_efgh: uint32x4_t = efgh_init;
        let mut b_abcd: uint32x4_t = abcd_init;
        let mut b_efgh: uint32x4_t = efgh_init;
        let mut round_group: usize = 0;
        while round_group < 48 {
            let k0: uint32x4_t = vld1q_u32(k_ptr.add(round_group));
            let wka0: uint32x4_t = vaddq_u32(a0, k0);
            let wkb0: uint32x4_t = vaddq_u32(b0, k0);
            let ta0: uint32x4_t = a_abcd;
            let tb0: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka0);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb0);
            a_efgh = vsha256h2q_u32(a_efgh, ta0, wka0);
            b_efgh = vsha256h2q_u32(b_efgh, tb0, wkb0);
            a0 = vsha256su1q_u32(vsha256su0q_u32(a0, a1), a2, a3);
            b0 = vsha256su1q_u32(vsha256su0q_u32(b0, b1), b2, b3);
            let k1: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 4));
            let wka1: uint32x4_t = vaddq_u32(a1, k1);
            let wkb1: uint32x4_t = vaddq_u32(b1, k1);
            let ta1: uint32x4_t = a_abcd;
            let tb1: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka1);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb1);
            a_efgh = vsha256h2q_u32(a_efgh, ta1, wka1);
            b_efgh = vsha256h2q_u32(b_efgh, tb1, wkb1);
            a1 = vsha256su1q_u32(vsha256su0q_u32(a1, a2), a3, a0);
            b1 = vsha256su1q_u32(vsha256su0q_u32(b1, b2), b3, b0);
            let k2: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 8));
            let wka2: uint32x4_t = vaddq_u32(a2, k2);
            let wkb2: uint32x4_t = vaddq_u32(b2, k2);
            let ta2: uint32x4_t = a_abcd;
            let tb2: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka2);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb2);
            a_efgh = vsha256h2q_u32(a_efgh, ta2, wka2);
            b_efgh = vsha256h2q_u32(b_efgh, tb2, wkb2);
            a2 = vsha256su1q_u32(vsha256su0q_u32(a2, a3), a0, a1);
            b2 = vsha256su1q_u32(vsha256su0q_u32(b2, b3), b0, b1);
            let k3: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 12));
            let wka3: uint32x4_t = vaddq_u32(a3, k3);
            let wkb3: uint32x4_t = vaddq_u32(b3, k3);
            let ta3: uint32x4_t = a_abcd;
            let tb3: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka3);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb3);
            a_efgh = vsha256h2q_u32(a_efgh, ta3, wka3);
            b_efgh = vsha256h2q_u32(b_efgh, tb3, wkb3);
            a3 = vsha256su1q_u32(vsha256su0q_u32(a3, a0), a1, a2);
            b3 = vsha256su1q_u32(vsha256su0q_u32(b3, b0), b1, b2);
            round_group += 16;
        }
        let k12: uint32x4_t = vld1q_u32(k_ptr.add(48));
        let wka12: uint32x4_t = vaddq_u32(a0, k12);
        let wkb12: uint32x4_t = vaddq_u32(b0, k12);
        let ta12: uint32x4_t = a_abcd;
        let tb12: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka12);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb12);
        a_efgh = vsha256h2q_u32(a_efgh, ta12, wka12);
        b_efgh = vsha256h2q_u32(b_efgh, tb12, wkb12);
        let k13: uint32x4_t = vld1q_u32(k_ptr.add(52));
        let wka13: uint32x4_t = vaddq_u32(a1, k13);
        let wkb13: uint32x4_t = vaddq_u32(b1, k13);
        let ta13: uint32x4_t = a_abcd;
        let tb13: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka13);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb13);
        a_efgh = vsha256h2q_u32(a_efgh, ta13, wka13);
        b_efgh = vsha256h2q_u32(b_efgh, tb13, wkb13);
        let k14: uint32x4_t = vld1q_u32(k_ptr.add(56));
        let wka14: uint32x4_t = vaddq_u32(a2, k14);
        let wkb14: uint32x4_t = vaddq_u32(b2, k14);
        let ta14: uint32x4_t = a_abcd;
        let tb14: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka14);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb14);
        a_efgh = vsha256h2q_u32(a_efgh, ta14, wka14);
        b_efgh = vsha256h2q_u32(b_efgh, tb14, wkb14);
        let k15: uint32x4_t = vld1q_u32(k_ptr.add(60));
        let wka15: uint32x4_t = vaddq_u32(a3, k15);
        let wkb15: uint32x4_t = vaddq_u32(b3, k15);
        let ta15: uint32x4_t = a_abcd;
        let tb15: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka15);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb15);
        a_efgh = vsha256h2q_u32(a_efgh, ta15, wka15);
        b_efgh = vsha256h2q_u32(b_efgh, tb15, wkb15);
        (
            (vaddq_u32(a_abcd, abcd_init), vaddq_u32(a_efgh, efgh_init)),
            (vaddq_u32(b_abcd, abcd_init), vaddq_u32(b_efgh, efgh_init)),
        )
    }
}

/// Compresses two independent 64-byte SHA-256 blocks with distinct initial states in interleaved ARMv8 SHA-2 pipelines.
///
/// # Arguments
///
/// - `(uint32x4_t, uint32x4_t)` - Stream A initial `(abcd, efgh)` state.
/// - `(uint32x4_t, uint32x4_t)` - Stream B initial `(abcd, efgh)` state.
/// - `[uint32x4_t; 4]` - Stream A big-endian message words `[m0, m1, m2, m3]`.
/// - `[uint32x4_t; 4]` - Stream B big-endian message words `[m0, m1, m2, m3]`.
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `((uint32x4_t, uint32x4_t), (uint32x4_t, uint32x4_t))` - Updated `(stream_a, stream_b)` state pairs.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
unsafe fn sha256_block_dual_distinct_regs_aarch64(
    a_init: (uint32x4_t, uint32x4_t),
    b_init: (uint32x4_t, uint32x4_t),
    a_words: [uint32x4_t; 4],
    b_words: [uint32x4_t; 4],
    k_ptr: *const u32,
) -> ((uint32x4_t, uint32x4_t), (uint32x4_t, uint32x4_t)) {
    let (a_abcd_init, a_efgh_init): (uint32x4_t, uint32x4_t) = a_init;
    let (b_abcd_init, b_efgh_init): (uint32x4_t, uint32x4_t) = b_init;
    let [mut a0, mut a1, mut a2, mut a3]: [uint32x4_t; 4] = a_words;
    let [mut b0, mut b1, mut b2, mut b3]: [uint32x4_t; 4] = b_words;
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `k_ptr` points to 64 `u32` constants.
    unsafe {
        let mut a_abcd: uint32x4_t = a_abcd_init;
        let mut a_efgh: uint32x4_t = a_efgh_init;
        let mut b_abcd: uint32x4_t = b_abcd_init;
        let mut b_efgh: uint32x4_t = b_efgh_init;
        let mut round_group: usize = 0;
        while round_group < 48 {
            let k0: uint32x4_t = vld1q_u32(k_ptr.add(round_group));
            let wka0: uint32x4_t = vaddq_u32(a0, k0);
            let wkb0: uint32x4_t = vaddq_u32(b0, k0);
            let ta0: uint32x4_t = a_abcd;
            let tb0: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka0);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb0);
            a_efgh = vsha256h2q_u32(a_efgh, ta0, wka0);
            b_efgh = vsha256h2q_u32(b_efgh, tb0, wkb0);
            a0 = vsha256su1q_u32(vsha256su0q_u32(a0, a1), a2, a3);
            b0 = vsha256su1q_u32(vsha256su0q_u32(b0, b1), b2, b3);
            let k1: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 4));
            let wka1: uint32x4_t = vaddq_u32(a1, k1);
            let wkb1: uint32x4_t = vaddq_u32(b1, k1);
            let ta1: uint32x4_t = a_abcd;
            let tb1: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka1);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb1);
            a_efgh = vsha256h2q_u32(a_efgh, ta1, wka1);
            b_efgh = vsha256h2q_u32(b_efgh, tb1, wkb1);
            a1 = vsha256su1q_u32(vsha256su0q_u32(a1, a2), a3, a0);
            b1 = vsha256su1q_u32(vsha256su0q_u32(b1, b2), b3, b0);
            let k2: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 8));
            let wka2: uint32x4_t = vaddq_u32(a2, k2);
            let wkb2: uint32x4_t = vaddq_u32(b2, k2);
            let ta2: uint32x4_t = a_abcd;
            let tb2: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka2);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb2);
            a_efgh = vsha256h2q_u32(a_efgh, ta2, wka2);
            b_efgh = vsha256h2q_u32(b_efgh, tb2, wkb2);
            a2 = vsha256su1q_u32(vsha256su0q_u32(a2, a3), a0, a1);
            b2 = vsha256su1q_u32(vsha256su0q_u32(b2, b3), b0, b1);
            let k3: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 12));
            let wka3: uint32x4_t = vaddq_u32(a3, k3);
            let wkb3: uint32x4_t = vaddq_u32(b3, k3);
            let ta3: uint32x4_t = a_abcd;
            let tb3: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka3);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb3);
            a_efgh = vsha256h2q_u32(a_efgh, ta3, wka3);
            b_efgh = vsha256h2q_u32(b_efgh, tb3, wkb3);
            a3 = vsha256su1q_u32(vsha256su0q_u32(a3, a0), a1, a2);
            b3 = vsha256su1q_u32(vsha256su0q_u32(b3, b0), b1, b2);
            round_group += 16;
        }
        let k12: uint32x4_t = vld1q_u32(k_ptr.add(48));
        let wka12: uint32x4_t = vaddq_u32(a0, k12);
        let wkb12: uint32x4_t = vaddq_u32(b0, k12);
        let ta12: uint32x4_t = a_abcd;
        let tb12: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka12);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb12);
        a_efgh = vsha256h2q_u32(a_efgh, ta12, wka12);
        b_efgh = vsha256h2q_u32(b_efgh, tb12, wkb12);
        let k13: uint32x4_t = vld1q_u32(k_ptr.add(52));
        let wka13: uint32x4_t = vaddq_u32(a1, k13);
        let wkb13: uint32x4_t = vaddq_u32(b1, k13);
        let ta13: uint32x4_t = a_abcd;
        let tb13: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka13);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb13);
        a_efgh = vsha256h2q_u32(a_efgh, ta13, wka13);
        b_efgh = vsha256h2q_u32(b_efgh, tb13, wkb13);
        let k14: uint32x4_t = vld1q_u32(k_ptr.add(56));
        let wka14: uint32x4_t = vaddq_u32(a2, k14);
        let wkb14: uint32x4_t = vaddq_u32(b2, k14);
        let ta14: uint32x4_t = a_abcd;
        let tb14: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka14);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb14);
        a_efgh = vsha256h2q_u32(a_efgh, ta14, wka14);
        b_efgh = vsha256h2q_u32(b_efgh, tb14, wkb14);
        let k15: uint32x4_t = vld1q_u32(k_ptr.add(60));
        let wka15: uint32x4_t = vaddq_u32(a3, k15);
        let wkb15: uint32x4_t = vaddq_u32(b3, k15);
        let ta15: uint32x4_t = a_abcd;
        let tb15: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka15);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb15);
        a_efgh = vsha256h2q_u32(a_efgh, ta15, wka15);
        b_efgh = vsha256h2q_u32(b_efgh, tb15, wkb15);
        (
            (
                vaddq_u32(a_abcd, a_abcd_init),
                vaddq_u32(a_efgh, a_efgh_init),
            ),
            (
                vaddq_u32(b_abcd, b_abcd_init),
                vaddq_u32(b_efgh, b_efgh_init),
            ),
        )
    }
}

/// Absorbs remaining full blocks and final SHA-256 padding for one ARMv8 SHA-2 stream.
///
/// # Arguments
///
/// - `uint32x4_t` - Current `[a, b, c, d]` state vector.
/// - `uint32x4_t` - Current `[e, f, g, h]` state vector.
/// - `u64` - Total message length in bits (including 64-byte HMAC ipad prefix).
/// - `&[u8]` - Remaining tail bytes not yet absorbed.
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `(uint32x4_t, uint32x4_t)` - Finalized inner SHA-256 `(abcd, efgh)` words.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
unsafe fn sha256_absorb_tail_aarch64(
    mut abcd: uint32x4_t,
    mut efgh: uint32x4_t,
    total_bits: u64,
    tail: &[u8],
    k_ptr: *const u32,
) -> (uint32x4_t, uint32x4_t) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `k_ptr` points to 64 `u32` constants.
    unsafe {
        let (chunks, rem): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            tail.as_chunks::<SHA256_BLOCK_LEN>();
        for block in chunks {
            (abcd, efgh) = sha256_block_ptr_aarch64(abcd, efgh, block.as_ptr(), k_ptr);
        }
        let rem_len: usize = rem.len();
        let mut buf: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
        copy_short_le64(rem.as_ptr(), buf.as_mut_ptr(), rem_len);
        buf[rem_len] = 0x80;
        if rem_len >= 56 {
            (abcd, efgh) = sha256_block_ptr_aarch64(abcd, efgh, buf.as_ptr(), k_ptr);
            let zero: uint32x4_t = vdupq_n_u32(0);
            let p3: uint32x4_t = vsetq_lane_u32(
                total_bits as u32,
                vsetq_lane_u32((total_bits >> 32) as u32, zero, 2),
                3,
            );
            sha256_block_regs_aarch64(abcd, efgh, zero, zero, zero, p3, k_ptr)
        } else {
            write_unaligned(buf.as_mut_ptr().add(56).cast::<u64>(), total_bits.to_be());
            sha256_block_ptr_aarch64(abcd, efgh, buf.as_ptr(), k_ptr)
        }
    }
}

/// Verifies two independent 43-byte Base64URL HS256 signatures in parallel via interleaved ARMv8 SHA-2 pipelines.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `[&[u8]; 2]` - Pair of signing inputs (`header_b64.payload_b64`).
/// - `[&[u8; HS256_SIGNATURE_B64_LEN]; 2]` - Pair of candidate 43-byte Base64URL signatures.
///
/// # Returns
///
/// - `[bool; 2]` - Per-token constant-time signature verification flags.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[inline]
unsafe fn hmac_sha256_verify_b64_batch_2_aarch64(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    messages: [&[u8]; 2],
    sigs: [&[u8; HS256_SIGNATURE_B64_LEN]; 2],
) -> [bool; 2] {
    // SAFETY: Caller guarantees ARMv8 `sha2` support; midstates hold 8 words and signatures hold 43 bytes.
    unsafe {
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let in_abcd: uint32x4_t = vld1q_u32(inner_state.as_ptr());
        let in_efgh: uint32x4_t = vld1q_u32(inner_state.as_ptr().add(4));
        let (chunks_a, rem_a): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            messages[0].as_chunks::<SHA256_BLOCK_LEN>();
        let (chunks_b, rem_b): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            messages[1].as_chunks::<SHA256_BLOCK_LEN>();
        let common: usize = chunks_a.len().min(chunks_b.len());
        let mut a_abcd: uint32x4_t = in_abcd;
        let mut a_efgh: uint32x4_t = in_efgh;
        let mut b_abcd: uint32x4_t = in_abcd;
        let mut b_efgh: uint32x4_t = in_efgh;
        let mut idx: usize = 0;
        while idx < common {
            let pa: *const u8 = chunks_a[idx].as_ptr();
            let pb: *const u8 = chunks_b[idx].as_ptr();
            let wa: [uint32x4_t; 4] = [
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pa))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pa.add(16)))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pa.add(32)))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pa.add(48)))),
            ];
            let wb: [uint32x4_t; 4] = [
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pb))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pb.add(16)))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pb.add(32)))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pb.add(48)))),
            ];
            ((a_abcd, a_efgh), (b_abcd, b_efgh)) = sha256_block_dual_distinct_regs_aarch64(
                (a_abcd, a_efgh),
                (b_abcd, b_efgh),
                wa,
                wb,
                k_ptr,
            );
            idx += 1;
        }
        let bits_a: u64 = ((SHA256_BLOCK_LEN + messages[0].len()) as u64).wrapping_mul(8);
        let bits_b: u64 = ((SHA256_BLOCK_LEN + messages[1].len()) as u64).wrapping_mul(8);
        if chunks_a.len() == common
            && chunks_b.len() == common
            && rem_a.len() < 56
            && rem_b.len() < 56
        {
            let mut ba: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
            copy_short_le64(rem_a.as_ptr(), ba.as_mut_ptr(), rem_a.len());
            ba[rem_a.len()] = 0x80;
            write_unaligned(ba.as_mut_ptr().add(56).cast::<u64>(), bits_a.to_be());
            let mut bb: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
            copy_short_le64(rem_b.as_ptr(), bb.as_mut_ptr(), rem_b.len());
            bb[rem_b.len()] = 0x80;
            write_unaligned(bb.as_mut_ptr().add(56).cast::<u64>(), bits_b.to_be());
            let pa: *const u8 = ba.as_ptr();
            let pb: *const u8 = bb.as_ptr();
            let wa: [uint32x4_t; 4] = [
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pa))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pa.add(16)))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pa.add(32)))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pa.add(48)))),
            ];
            let wb: [uint32x4_t; 4] = [
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pb))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pb.add(16)))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pb.add(32)))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pb.add(48)))),
            ];
            ((a_abcd, a_efgh), (b_abcd, b_efgh)) = sha256_block_dual_distinct_regs_aarch64(
                (a_abcd, a_efgh),
                (b_abcd, b_efgh),
                wa,
                wb,
                k_ptr,
            );
        } else {
            let tail_off: usize = common * SHA256_BLOCK_LEN;
            (a_abcd, a_efgh) =
                sha256_absorb_tail_aarch64(a_abcd, a_efgh, bits_a, &messages[0][tail_off..], k_ptr);
            (b_abcd, b_efgh) =
                sha256_absorb_tail_aarch64(b_abcd, b_efgh, bits_b, &messages[1][tail_off..], k_ptr);
        }
        let out_abcd: uint32x4_t = vld1q_u32(outer_state.as_ptr());
        let out_efgh: uint32x4_t = vld1q_u32(outer_state.as_ptr().add(4));
        let zero: uint32x4_t = vdupq_n_u32(0);
        let pad2: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
        let pad3: uint32x4_t = vsetq_lane_u32(768, zero, 3);
        let ((fa_abcd, fa_efgh), (fb_abcd, fb_efgh)): (
            (uint32x4_t, uint32x4_t),
            (uint32x4_t, uint32x4_t),
        ) = sha256_block_dual_regs_aarch64(
            (out_abcd, out_efgh),
            [a_abcd, a_efgh, pad2, pad3],
            [b_abcd, b_efgh, pad2, pad3],
            k_ptr,
        );
        b64url_verify_sig_pair_regs_aarch64((fa_abcd, fa_efgh), (fb_abcd, fb_efgh), sigs)
    }
}

/// Compresses four independent 64-byte SHA-256 blocks sharing one initial state in 4-way interleaved ARMv8 SHA-2 pipelines.
///
/// # Arguments
///
/// - `(uint32x4_t, uint32x4_t)` - Shared initial `(abcd, efgh)` state for all four streams.
/// - `[[uint32x4_t; 4]; 4]` - Four sets of big-endian message words `[m0, m1, m2, m3]`.
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `[(uint32x4_t, uint32x4_t); 4]` - Updated `(abcd, efgh)` state pairs for all four streams.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
unsafe fn sha256_block_quad_shared_regs_aarch64(
    init: (uint32x4_t, uint32x4_t),
    words: [[uint32x4_t; 4]; 4],
    k_ptr: *const u32,
) -> [(uint32x4_t, uint32x4_t); 4] {
    let (abcd_init, efgh_init): (uint32x4_t, uint32x4_t) = init;
    let [
        [mut a0, mut a1, mut a2, mut a3],
        [mut b0, mut b1, mut b2, mut b3],
        [mut c0, mut c1, mut c2, mut c3],
        [mut d0, mut d1, mut d2, mut d3],
    ]: [[uint32x4_t; 4]; 4] = words;
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `k_ptr` points to 64 `u32` constants.
    unsafe {
        let mut a_abcd: uint32x4_t = abcd_init;
        let mut a_efgh: uint32x4_t = efgh_init;
        let mut b_abcd: uint32x4_t = abcd_init;
        let mut b_efgh: uint32x4_t = efgh_init;
        let mut c_abcd: uint32x4_t = abcd_init;
        let mut c_efgh: uint32x4_t = efgh_init;
        let mut d_abcd: uint32x4_t = abcd_init;
        let mut d_efgh: uint32x4_t = efgh_init;
        let mut round_group: usize = 0;
        while round_group < 48 {
            let k0: uint32x4_t = vld1q_u32(k_ptr.add(round_group));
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
            a0 = vsha256su1q_u32(vsha256su0q_u32(a0, a1), a2, a3);
            b0 = vsha256su1q_u32(vsha256su0q_u32(b0, b1), b2, b3);
            c0 = vsha256su1q_u32(vsha256su0q_u32(c0, c1), c2, c3);
            d0 = vsha256su1q_u32(vsha256su0q_u32(d0, d1), d2, d3);
            let k1: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 4));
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
            a1 = vsha256su1q_u32(vsha256su0q_u32(a1, a2), a3, a0);
            b1 = vsha256su1q_u32(vsha256su0q_u32(b1, b2), b3, b0);
            c1 = vsha256su1q_u32(vsha256su0q_u32(c1, c2), c3, c0);
            d1 = vsha256su1q_u32(vsha256su0q_u32(d1, d2), d3, d0);
            let k2: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 8));
            let wka2: uint32x4_t = vaddq_u32(a2, k2);
            let wkb2: uint32x4_t = vaddq_u32(b2, k2);
            let ta2: uint32x4_t = a_abcd;
            let tb2: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka2);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb2);
            a_efgh = vsha256h2q_u32(a_efgh, ta2, wka2);
            b_efgh = vsha256h2q_u32(b_efgh, tb2, wkb2);
            let wkc2: uint32x4_t = vaddq_u32(c2, k2);
            let wkd2: uint32x4_t = vaddq_u32(d2, k2);
            let tc2: uint32x4_t = c_abcd;
            let td2: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc2);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd2);
            c_efgh = vsha256h2q_u32(c_efgh, tc2, wkc2);
            d_efgh = vsha256h2q_u32(d_efgh, td2, wkd2);
            a2 = vsha256su1q_u32(vsha256su0q_u32(a2, a3), a0, a1);
            b2 = vsha256su1q_u32(vsha256su0q_u32(b2, b3), b0, b1);
            c2 = vsha256su1q_u32(vsha256su0q_u32(c2, c3), c0, c1);
            d2 = vsha256su1q_u32(vsha256su0q_u32(d2, d3), d0, d1);
            let k3: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 12));
            let wka3: uint32x4_t = vaddq_u32(a3, k3);
            let wkb3: uint32x4_t = vaddq_u32(b3, k3);
            let ta3: uint32x4_t = a_abcd;
            let tb3: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka3);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb3);
            a_efgh = vsha256h2q_u32(a_efgh, ta3, wka3);
            b_efgh = vsha256h2q_u32(b_efgh, tb3, wkb3);
            let wkc3: uint32x4_t = vaddq_u32(c3, k3);
            let wkd3: uint32x4_t = vaddq_u32(d3, k3);
            let tc3: uint32x4_t = c_abcd;
            let td3: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc3);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd3);
            c_efgh = vsha256h2q_u32(c_efgh, tc3, wkc3);
            d_efgh = vsha256h2q_u32(d_efgh, td3, wkd3);
            a3 = vsha256su1q_u32(vsha256su0q_u32(a3, a0), a1, a2);
            b3 = vsha256su1q_u32(vsha256su0q_u32(b3, b0), b1, b2);
            c3 = vsha256su1q_u32(vsha256su0q_u32(c3, c0), c1, c2);
            d3 = vsha256su1q_u32(vsha256su0q_u32(d3, d0), d1, d2);
            round_group += 16;
        }
        let k12: uint32x4_t = vld1q_u32(k_ptr.add(48));
        let wka12: uint32x4_t = vaddq_u32(a0, k12);
        let wkb12: uint32x4_t = vaddq_u32(b0, k12);
        let wkc12: uint32x4_t = vaddq_u32(c0, k12);
        let wkd12: uint32x4_t = vaddq_u32(d0, k12);
        let ta12: uint32x4_t = a_abcd;
        let tb12: uint32x4_t = b_abcd;
        let tc12: uint32x4_t = c_abcd;
        let td12: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka12);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb12);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc12);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd12);
        a_efgh = vsha256h2q_u32(a_efgh, ta12, wka12);
        b_efgh = vsha256h2q_u32(b_efgh, tb12, wkb12);
        c_efgh = vsha256h2q_u32(c_efgh, tc12, wkc12);
        d_efgh = vsha256h2q_u32(d_efgh, td12, wkd12);
        let k13: uint32x4_t = vld1q_u32(k_ptr.add(52));
        let wka13: uint32x4_t = vaddq_u32(a1, k13);
        let wkb13: uint32x4_t = vaddq_u32(b1, k13);
        let wkc13: uint32x4_t = vaddq_u32(c1, k13);
        let wkd13: uint32x4_t = vaddq_u32(d1, k13);
        let ta13: uint32x4_t = a_abcd;
        let tb13: uint32x4_t = b_abcd;
        let tc13: uint32x4_t = c_abcd;
        let td13: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka13);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb13);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc13);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd13);
        a_efgh = vsha256h2q_u32(a_efgh, ta13, wka13);
        b_efgh = vsha256h2q_u32(b_efgh, tb13, wkb13);
        c_efgh = vsha256h2q_u32(c_efgh, tc13, wkc13);
        d_efgh = vsha256h2q_u32(d_efgh, td13, wkd13);
        let k14: uint32x4_t = vld1q_u32(k_ptr.add(56));
        let wka14: uint32x4_t = vaddq_u32(a2, k14);
        let wkb14: uint32x4_t = vaddq_u32(b2, k14);
        let wkc14: uint32x4_t = vaddq_u32(c2, k14);
        let wkd14: uint32x4_t = vaddq_u32(d2, k14);
        let ta14: uint32x4_t = a_abcd;
        let tb14: uint32x4_t = b_abcd;
        let tc14: uint32x4_t = c_abcd;
        let td14: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka14);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb14);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc14);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd14);
        a_efgh = vsha256h2q_u32(a_efgh, ta14, wka14);
        b_efgh = vsha256h2q_u32(b_efgh, tb14, wkb14);
        c_efgh = vsha256h2q_u32(c_efgh, tc14, wkc14);
        d_efgh = vsha256h2q_u32(d_efgh, td14, wkd14);
        let k15: uint32x4_t = vld1q_u32(k_ptr.add(60));
        let wka15: uint32x4_t = vaddq_u32(a3, k15);
        let wkb15: uint32x4_t = vaddq_u32(b3, k15);
        let wkc15: uint32x4_t = vaddq_u32(c3, k15);
        let wkd15: uint32x4_t = vaddq_u32(d3, k15);
        let ta15: uint32x4_t = a_abcd;
        let tb15: uint32x4_t = b_abcd;
        let tc15: uint32x4_t = c_abcd;
        let td15: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka15);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb15);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc15);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd15);
        a_efgh = vsha256h2q_u32(a_efgh, ta15, wka15);
        b_efgh = vsha256h2q_u32(b_efgh, tb15, wkb15);
        c_efgh = vsha256h2q_u32(c_efgh, tc15, wkc15);
        d_efgh = vsha256h2q_u32(d_efgh, td15, wkd15);
        [
            (vaddq_u32(a_abcd, abcd_init), vaddq_u32(a_efgh, efgh_init)),
            (vaddq_u32(b_abcd, abcd_init), vaddq_u32(b_efgh, efgh_init)),
            (vaddq_u32(c_abcd, abcd_init), vaddq_u32(c_efgh, efgh_init)),
            (vaddq_u32(d_abcd, abcd_init), vaddq_u32(d_efgh, efgh_init)),
        ]
    }
}

/// Precomputes SHA-256 rounds `0..3` for a shared 16-byte block prefix (`w0`) on ARMv8 SHA-2.
///
/// # Arguments
///
/// - `(uint32x4_t, uint32x4_t)` - Shared initial `(abcd, efgh)` state.
/// - `*const u8` - Pointer to 16 readable shared prefix bytes (`w0`).
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `Sha256W0Pre` - `(s4_abcd, s4_efgh, w0)` ready for [`sha256_block_quad_shared_w0_aarch64`].
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn sha256_precompute_w0_aarch64(
    init: (uint32x4_t, uint32x4_t),
    ptr: *const u8,
    k_ptr: *const u32,
) -> Sha256W0Pre {
    let (mut abcd, mut efgh): (uint32x4_t, uint32x4_t) = init;
    // SAFETY: Caller guarantees ARMv8 `sha2` support, 16 readable bytes at `ptr`, and 64 `u32` words at `k_ptr`.
    unsafe {
        let w0: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr)));
        let wk0: uint32x4_t = vaddq_u32(w0, vld1q_u32(k_ptr));
        let t0: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, wk0);
        efgh = vsha256h2q_u32(efgh, t0, wk0);
        (abcd, efgh, w0)
    }
}

/// Compresses four SHA-256 blocks sharing initial state and first 16 bytes (`w0`), resuming directly at round 4.
///
/// # Arguments
///
/// - `(uint32x4_t, uint32x4_t)` - Original block-entry `(abcd, efgh)` state for final feed-forward addition.
/// - `Sha256W0Pre` - Precomputed `(s4_abcd, s4_efgh, w0)` from [`sha256_precompute_w0_aarch64`].
/// - `[[uint32x4_t; 3]; 4]` - Per-stream trailing message words `[w1, w2, w3]` for all four lanes.
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `[(uint32x4_t, uint32x4_t); 4]` - Updated `(abcd, efgh)` states for all four streams.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn sha256_block_quad_shared_w0_aarch64(
    init: (uint32x4_t, uint32x4_t),
    pre: Sha256W0Pre,
    w123: [[uint32x4_t; 3]; 4],
    k_ptr: *const u32,
) -> [(uint32x4_t, uint32x4_t); 4] {
    let (abcd_init, efgh_init): (uint32x4_t, uint32x4_t) = init;
    let (s4_abcd, s4_efgh, w0_sh): Sha256W0Pre = pre;
    let [
        [mut a1, mut a2, mut a3],
        [mut b1, mut b2, mut b3],
        [mut c1, mut c2, mut c3],
        [mut d1, mut d2, mut d3],
    ]: [[uint32x4_t; 3]; 4] = w123;
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `k_ptr` points to 64 `u32` constants.
    unsafe {
        let mut a_abcd: uint32x4_t = s4_abcd;
        let mut a_efgh: uint32x4_t = s4_efgh;
        let mut b_abcd: uint32x4_t = s4_abcd;
        let mut b_efgh: uint32x4_t = s4_efgh;
        let mut c_abcd: uint32x4_t = s4_abcd;
        let mut c_efgh: uint32x4_t = s4_efgh;
        let mut d_abcd: uint32x4_t = s4_abcd;
        let mut d_efgh: uint32x4_t = s4_efgh;
        let mut a0: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(w0_sh, a1), a2, a3);
        let mut b0: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(w0_sh, b1), b2, b3);
        let mut c0: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(w0_sh, c1), c2, c3);
        let mut d0: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(w0_sh, d1), d2, d3);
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
        a1 = vsha256su1q_u32(vsha256su0q_u32(a1, a2), a3, a0);
        b1 = vsha256su1q_u32(vsha256su0q_u32(b1, b2), b3, b0);
        c1 = vsha256su1q_u32(vsha256su0q_u32(c1, c2), c3, c0);
        d1 = vsha256su1q_u32(vsha256su0q_u32(d1, d2), d3, d0);
        let k2: uint32x4_t = vld1q_u32(k_ptr.add(8));
        let wka2: uint32x4_t = vaddq_u32(a2, k2);
        let wkb2: uint32x4_t = vaddq_u32(b2, k2);
        let ta2: uint32x4_t = a_abcd;
        let tb2: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka2);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb2);
        a_efgh = vsha256h2q_u32(a_efgh, ta2, wka2);
        b_efgh = vsha256h2q_u32(b_efgh, tb2, wkb2);
        let wkc2: uint32x4_t = vaddq_u32(c2, k2);
        let wkd2: uint32x4_t = vaddq_u32(d2, k2);
        let tc2: uint32x4_t = c_abcd;
        let td2: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc2);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd2);
        c_efgh = vsha256h2q_u32(c_efgh, tc2, wkc2);
        d_efgh = vsha256h2q_u32(d_efgh, td2, wkd2);
        a2 = vsha256su1q_u32(vsha256su0q_u32(a2, a3), a0, a1);
        b2 = vsha256su1q_u32(vsha256su0q_u32(b2, b3), b0, b1);
        c2 = vsha256su1q_u32(vsha256su0q_u32(c2, c3), c0, c1);
        d2 = vsha256su1q_u32(vsha256su0q_u32(d2, d3), d0, d1);
        let k3: uint32x4_t = vld1q_u32(k_ptr.add(12));
        let wka3: uint32x4_t = vaddq_u32(a3, k3);
        let wkb3: uint32x4_t = vaddq_u32(b3, k3);
        let ta3: uint32x4_t = a_abcd;
        let tb3: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka3);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb3);
        a_efgh = vsha256h2q_u32(a_efgh, ta3, wka3);
        b_efgh = vsha256h2q_u32(b_efgh, tb3, wkb3);
        let wkc3: uint32x4_t = vaddq_u32(c3, k3);
        let wkd3: uint32x4_t = vaddq_u32(d3, k3);
        let tc3: uint32x4_t = c_abcd;
        let td3: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc3);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd3);
        c_efgh = vsha256h2q_u32(c_efgh, tc3, wkc3);
        d_efgh = vsha256h2q_u32(d_efgh, td3, wkd3);
        a3 = vsha256su1q_u32(vsha256su0q_u32(a3, a0), a1, a2);
        b3 = vsha256su1q_u32(vsha256su0q_u32(b3, b0), b1, b2);
        c3 = vsha256su1q_u32(vsha256su0q_u32(c3, c0), c1, c2);
        d3 = vsha256su1q_u32(vsha256su0q_u32(d3, d0), d1, d2);
        let mut round_group: usize = 16;
        while round_group < 48 {
            let kr0: uint32x4_t = vld1q_u32(k_ptr.add(round_group));
            let wka0: uint32x4_t = vaddq_u32(a0, kr0);
            let wkb0: uint32x4_t = vaddq_u32(b0, kr0);
            let ta0: uint32x4_t = a_abcd;
            let tb0: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka0);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb0);
            a_efgh = vsha256h2q_u32(a_efgh, ta0, wka0);
            b_efgh = vsha256h2q_u32(b_efgh, tb0, wkb0);
            let wkc0: uint32x4_t = vaddq_u32(c0, kr0);
            let wkd0: uint32x4_t = vaddq_u32(d0, kr0);
            let tc0: uint32x4_t = c_abcd;
            let td0: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc0);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd0);
            c_efgh = vsha256h2q_u32(c_efgh, tc0, wkc0);
            d_efgh = vsha256h2q_u32(d_efgh, td0, wkd0);
            a0 = vsha256su1q_u32(vsha256su0q_u32(a0, a1), a2, a3);
            b0 = vsha256su1q_u32(vsha256su0q_u32(b0, b1), b2, b3);
            c0 = vsha256su1q_u32(vsha256su0q_u32(c0, c1), c2, c3);
            d0 = vsha256su1q_u32(vsha256su0q_u32(d0, d1), d2, d3);
            let kr1: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 4));
            let wka1r: uint32x4_t = vaddq_u32(a1, kr1);
            let wkb1r: uint32x4_t = vaddq_u32(b1, kr1);
            let ta1r: uint32x4_t = a_abcd;
            let tb1r: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka1r);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb1r);
            a_efgh = vsha256h2q_u32(a_efgh, ta1r, wka1r);
            b_efgh = vsha256h2q_u32(b_efgh, tb1r, wkb1r);
            let wkc1r: uint32x4_t = vaddq_u32(c1, kr1);
            let wkd1r: uint32x4_t = vaddq_u32(d1, kr1);
            let tc1r: uint32x4_t = c_abcd;
            let td1r: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc1r);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd1r);
            c_efgh = vsha256h2q_u32(c_efgh, tc1r, wkc1r);
            d_efgh = vsha256h2q_u32(d_efgh, td1r, wkd1r);
            a1 = vsha256su1q_u32(vsha256su0q_u32(a1, a2), a3, a0);
            b1 = vsha256su1q_u32(vsha256su0q_u32(b1, b2), b3, b0);
            c1 = vsha256su1q_u32(vsha256su0q_u32(c1, c2), c3, c0);
            d1 = vsha256su1q_u32(vsha256su0q_u32(d1, d2), d3, d0);
            let kr2: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 8));
            let wka2r: uint32x4_t = vaddq_u32(a2, kr2);
            let wkb2r: uint32x4_t = vaddq_u32(b2, kr2);
            let ta2r: uint32x4_t = a_abcd;
            let tb2r: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka2r);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb2r);
            a_efgh = vsha256h2q_u32(a_efgh, ta2r, wka2r);
            b_efgh = vsha256h2q_u32(b_efgh, tb2r, wkb2r);
            let wkc2r: uint32x4_t = vaddq_u32(c2, kr2);
            let wkd2r: uint32x4_t = vaddq_u32(d2, kr2);
            let tc2r: uint32x4_t = c_abcd;
            let td2r: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc2r);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd2r);
            c_efgh = vsha256h2q_u32(c_efgh, tc2r, wkc2r);
            d_efgh = vsha256h2q_u32(d_efgh, td2r, wkd2r);
            a2 = vsha256su1q_u32(vsha256su0q_u32(a2, a3), a0, a1);
            b2 = vsha256su1q_u32(vsha256su0q_u32(b2, b3), b0, b1);
            c2 = vsha256su1q_u32(vsha256su0q_u32(c2, c3), c0, c1);
            d2 = vsha256su1q_u32(vsha256su0q_u32(d2, d3), d0, d1);
            let kr3: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 12));
            let wka3r: uint32x4_t = vaddq_u32(a3, kr3);
            let wkb3r: uint32x4_t = vaddq_u32(b3, kr3);
            let ta3r: uint32x4_t = a_abcd;
            let tb3r: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka3r);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb3r);
            a_efgh = vsha256h2q_u32(a_efgh, ta3r, wka3r);
            b_efgh = vsha256h2q_u32(b_efgh, tb3r, wkb3r);
            let wkc3r: uint32x4_t = vaddq_u32(c3, kr3);
            let wkd3r: uint32x4_t = vaddq_u32(d3, kr3);
            let tc3r: uint32x4_t = c_abcd;
            let td3r: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc3r);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd3r);
            c_efgh = vsha256h2q_u32(c_efgh, tc3r, wkc3r);
            d_efgh = vsha256h2q_u32(d_efgh, td3r, wkd3r);
            a3 = vsha256su1q_u32(vsha256su0q_u32(a3, a0), a1, a2);
            b3 = vsha256su1q_u32(vsha256su0q_u32(b3, b0), b1, b2);
            c3 = vsha256su1q_u32(vsha256su0q_u32(c3, c0), c1, c2);
            d3 = vsha256su1q_u32(vsha256su0q_u32(d3, d0), d1, d2);
            round_group += 16;
        }
        let k12: uint32x4_t = vld1q_u32(k_ptr.add(48));
        let wka12: uint32x4_t = vaddq_u32(a0, k12);
        let wkb12: uint32x4_t = vaddq_u32(b0, k12);
        let wkc12: uint32x4_t = vaddq_u32(c0, k12);
        let wkd12: uint32x4_t = vaddq_u32(d0, k12);
        let ta12: uint32x4_t = a_abcd;
        let tb12: uint32x4_t = b_abcd;
        let tc12: uint32x4_t = c_abcd;
        let td12: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka12);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb12);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc12);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd12);
        a_efgh = vsha256h2q_u32(a_efgh, ta12, wka12);
        b_efgh = vsha256h2q_u32(b_efgh, tb12, wkb12);
        c_efgh = vsha256h2q_u32(c_efgh, tc12, wkc12);
        d_efgh = vsha256h2q_u32(d_efgh, td12, wkd12);
        let k13: uint32x4_t = vld1q_u32(k_ptr.add(52));
        let wka13: uint32x4_t = vaddq_u32(a1, k13);
        let wkb13: uint32x4_t = vaddq_u32(b1, k13);
        let wkc13: uint32x4_t = vaddq_u32(c1, k13);
        let wkd13: uint32x4_t = vaddq_u32(d1, k13);
        let ta13: uint32x4_t = a_abcd;
        let tb13: uint32x4_t = b_abcd;
        let tc13: uint32x4_t = c_abcd;
        let td13: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka13);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb13);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc13);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd13);
        a_efgh = vsha256h2q_u32(a_efgh, ta13, wka13);
        b_efgh = vsha256h2q_u32(b_efgh, tb13, wkb13);
        c_efgh = vsha256h2q_u32(c_efgh, tc13, wkc13);
        d_efgh = vsha256h2q_u32(d_efgh, td13, wkd13);
        let k14: uint32x4_t = vld1q_u32(k_ptr.add(56));
        let wka14: uint32x4_t = vaddq_u32(a2, k14);
        let wkb14: uint32x4_t = vaddq_u32(b2, k14);
        let wkc14: uint32x4_t = vaddq_u32(c2, k14);
        let wkd14: uint32x4_t = vaddq_u32(d2, k14);
        let ta14: uint32x4_t = a_abcd;
        let tb14: uint32x4_t = b_abcd;
        let tc14: uint32x4_t = c_abcd;
        let td14: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka14);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb14);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc14);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd14);
        a_efgh = vsha256h2q_u32(a_efgh, ta14, wka14);
        b_efgh = vsha256h2q_u32(b_efgh, tb14, wkb14);
        c_efgh = vsha256h2q_u32(c_efgh, tc14, wkc14);
        d_efgh = vsha256h2q_u32(d_efgh, td14, wkd14);
        let k15: uint32x4_t = vld1q_u32(k_ptr.add(60));
        let wka15: uint32x4_t = vaddq_u32(a3, k15);
        let wkb15: uint32x4_t = vaddq_u32(b3, k15);
        let wkc15: uint32x4_t = vaddq_u32(c3, k15);
        let wkd15: uint32x4_t = vaddq_u32(d3, k15);
        let ta15: uint32x4_t = a_abcd;
        let tb15: uint32x4_t = b_abcd;
        let tc15: uint32x4_t = c_abcd;
        let td15: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka15);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb15);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc15);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd15);
        a_efgh = vsha256h2q_u32(a_efgh, ta15, wka15);
        b_efgh = vsha256h2q_u32(b_efgh, tb15, wkb15);
        c_efgh = vsha256h2q_u32(c_efgh, tc15, wkc15);
        d_efgh = vsha256h2q_u32(d_efgh, td15, wkd15);
        [
            (vaddq_u32(a_abcd, abcd_init), vaddq_u32(a_efgh, efgh_init)),
            (vaddq_u32(b_abcd, abcd_init), vaddq_u32(b_efgh, efgh_init)),
            (vaddq_u32(c_abcd, abcd_init), vaddq_u32(c_efgh, efgh_init)),
            (vaddq_u32(d_abcd, abcd_init), vaddq_u32(d_efgh, efgh_init)),
        ]
    }
}

/// Precomputes SHA-256 rounds `0..7` and `su0(w0, w1)` for a shared 32-byte block prefix on ARMv8 SHA-2.
///
/// # Arguments
///
/// - `(uint32x4_t, uint32x4_t)` - Shared initial `(abcd, efgh)` state.
/// - `*const u8` - Pointer to 32 readable shared prefix bytes (`w0` and `w1`).
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `Sha256W01Pre` - `(s8_abcd, s8_efgh, w1, su0(w0, w1))` ready for [`sha256_block_quad_shared_w01_aarch64`].
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn sha256_precompute_w01_aarch64(
    init: (uint32x4_t, uint32x4_t),
    ptr: *const u8,
    k_ptr: *const u32,
) -> Sha256W01Pre {
    let (mut abcd, mut efgh): (uint32x4_t, uint32x4_t) = init;
    // SAFETY: Caller guarantees ARMv8 `sha2` support, 32 readable bytes at `ptr`, and 64 `u32` words at `k_ptr`.
    unsafe {
        let w0: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr)));
        let w1: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(16))));
        let wk0: uint32x4_t = vaddq_u32(w0, vld1q_u32(k_ptr));
        let t0: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, wk0);
        efgh = vsha256h2q_u32(efgh, t0, wk0);
        let wk1: uint32x4_t = vaddq_u32(w1, vld1q_u32(k_ptr.add(4)));
        let t1: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, wk1);
        efgh = vsha256h2q_u32(efgh, t1, wk1);
        let su0_0: uint32x4_t = vsha256su0q_u32(w0, w1);
        (abcd, efgh, w1, su0_0)
    }
}

/// Precomputes SHA-256 rounds `0..11` and schedule terms for a shared 48-byte block-1 prefix (`w0`, `w1`, `w2`) on ARMv8 `sha2`.
///
/// # Arguments
///
/// - `(uint32x4_t, uint32x4_t)` - Shared initial `(abcd, efgh)` state.
/// - `*const u8` - Pointer to 48 readable shared prefix bytes (`w0`, `w1`, `w2`).
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `Sha256W012Pre` - `(s12_abcd, s12_efgh, w2, su0(w0, w1), su0(w1, w2))` ready for [`sha256_block_quad_shared_w012_aarch64`].
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn sha256_precompute_w012_aarch64(
    init: (uint32x4_t, uint32x4_t),
    ptr: *const u8,
    k_ptr: *const u32,
) -> Sha256W012Pre {
    let (mut abcd, mut efgh): (uint32x4_t, uint32x4_t) = init;
    // SAFETY: Caller guarantees ARMv8 `sha2` support, 48 readable bytes at `ptr`, and 64 `u32` words at `k_ptr`.
    unsafe {
        let w0: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr)));
        let w1: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(16))));
        let w2: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(32))));
        let wk0: uint32x4_t = vaddq_u32(w0, vld1q_u32(k_ptr));
        let t0: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, wk0);
        efgh = vsha256h2q_u32(efgh, t0, wk0);
        let wk1: uint32x4_t = vaddq_u32(w1, vld1q_u32(k_ptr.add(4)));
        let t1: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, wk1);
        efgh = vsha256h2q_u32(efgh, t1, wk1);
        let wk2: uint32x4_t = vaddq_u32(w2, vld1q_u32(k_ptr.add(8)));
        let t2: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, wk2);
        efgh = vsha256h2q_u32(efgh, t2, wk2);
        let su0_0: uint32x4_t = vsha256su0q_u32(w0, w1);
        let su0_1: uint32x4_t = vsha256su0q_u32(w1, w2);
        (abcd, efgh, w2, su0_0, su0_1)
    }
}

/// Compresses four SHA-256 blocks sharing initial state and first 48 bytes (`w0`, `w1`, `w2`), resuming directly at round 12.
///
/// # Arguments
///
/// - `(uint32x4_t, uint32x4_t)` - Original block-entry `(abcd, efgh)` state for final feed-forward addition.
/// - `Sha256W012Pre` - Precomputed `(s12_abcd, s12_efgh, w2, su0(w0, w1), su0(w1, w2))` from [`sha256_precompute_w012_aarch64`].
/// - `[uint32x4_t; 4]` - Per-stream trailing message word `w3` for all four lanes.
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `[(uint32x4_t, uint32x4_t); 4]` - Updated `(abcd, efgh)` states for all four streams.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn sha256_block_quad_shared_w012_aarch64(
    init: (uint32x4_t, uint32x4_t),
    pre: Sha256W012Pre,
    w3s: [uint32x4_t; 4],
    k_ptr: *const u32,
) -> [(uint32x4_t, uint32x4_t); 4] {
    let (abcd_init, efgh_init): (uint32x4_t, uint32x4_t) = init;
    let (s12_abcd, s12_efgh, w2_sh, su0_0, su0_1): Sha256W012Pre = pre;
    let [mut a3, mut b3, mut c3, mut d3]: [uint32x4_t; 4] = w3s;
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `k_ptr` points to 64 `u32` constants.
    unsafe {
        let mut a_abcd: uint32x4_t = s12_abcd;
        let mut a_efgh: uint32x4_t = s12_efgh;
        let mut b_abcd: uint32x4_t = s12_abcd;
        let mut b_efgh: uint32x4_t = s12_efgh;
        let mut c_abcd: uint32x4_t = s12_abcd;
        let mut c_efgh: uint32x4_t = s12_efgh;
        let mut d_abcd: uint32x4_t = s12_abcd;
        let mut d_efgh: uint32x4_t = s12_efgh;
        let mut a0: uint32x4_t = vsha256su1q_u32(su0_0, w2_sh, a3);
        let mut b0: uint32x4_t = vsha256su1q_u32(su0_0, w2_sh, b3);
        let mut c0: uint32x4_t = vsha256su1q_u32(su0_0, w2_sh, c3);
        let mut d0: uint32x4_t = vsha256su1q_u32(su0_0, w2_sh, d3);
        let mut a1: uint32x4_t = vsha256su1q_u32(su0_1, a3, a0);
        let mut b1: uint32x4_t = vsha256su1q_u32(su0_1, b3, b0);
        let mut c1: uint32x4_t = vsha256su1q_u32(su0_1, c3, c0);
        let mut d1: uint32x4_t = vsha256su1q_u32(su0_1, d3, d0);
        let mut a2: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(w2_sh, a3), a0, a1);
        let mut b2: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(w2_sh, b3), b0, b1);
        let mut c2: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(w2_sh, c3), c0, c1);
        let mut d2: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(w2_sh, d3), d0, d1);
        let k3: uint32x4_t = vld1q_u32(k_ptr.add(12));
        let wka3: uint32x4_t = vaddq_u32(a3, k3);
        let wkb3: uint32x4_t = vaddq_u32(b3, k3);
        let ta3: uint32x4_t = a_abcd;
        let tb3: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka3);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb3);
        a_efgh = vsha256h2q_u32(a_efgh, ta3, wka3);
        b_efgh = vsha256h2q_u32(b_efgh, tb3, wkb3);
        let wkc3: uint32x4_t = vaddq_u32(c3, k3);
        let wkd3: uint32x4_t = vaddq_u32(d3, k3);
        let tc3: uint32x4_t = c_abcd;
        let td3: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc3);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd3);
        c_efgh = vsha256h2q_u32(c_efgh, tc3, wkc3);
        d_efgh = vsha256h2q_u32(d_efgh, td3, wkd3);
        a3 = vsha256su1q_u32(vsha256su0q_u32(a3, a0), a1, a2);
        b3 = vsha256su1q_u32(vsha256su0q_u32(b3, b0), b1, b2);
        c3 = vsha256su1q_u32(vsha256su0q_u32(c3, c0), c1, c2);
        d3 = vsha256su1q_u32(vsha256su0q_u32(d3, d0), d1, d2);
        let mut round_group: usize = 16;
        while round_group < 48 {
            let kr0: uint32x4_t = vld1q_u32(k_ptr.add(round_group));
            let wka0: uint32x4_t = vaddq_u32(a0, kr0);
            let wkb0: uint32x4_t = vaddq_u32(b0, kr0);
            let ta0: uint32x4_t = a_abcd;
            let tb0: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka0);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb0);
            a_efgh = vsha256h2q_u32(a_efgh, ta0, wka0);
            b_efgh = vsha256h2q_u32(b_efgh, tb0, wkb0);
            let wkc0: uint32x4_t = vaddq_u32(c0, kr0);
            let wkd0: uint32x4_t = vaddq_u32(d0, kr0);
            let tc0: uint32x4_t = c_abcd;
            let td0: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc0);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd0);
            c_efgh = vsha256h2q_u32(c_efgh, tc0, wkc0);
            d_efgh = vsha256h2q_u32(d_efgh, td0, wkd0);
            a0 = vsha256su1q_u32(vsha256su0q_u32(a0, a1), a2, a3);
            b0 = vsha256su1q_u32(vsha256su0q_u32(b0, b1), b2, b3);
            c0 = vsha256su1q_u32(vsha256su0q_u32(c0, c1), c2, c3);
            d0 = vsha256su1q_u32(vsha256su0q_u32(d0, d1), d2, d3);
            let kr1: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 4));
            let wka1: uint32x4_t = vaddq_u32(a1, kr1);
            let wkb1: uint32x4_t = vaddq_u32(b1, kr1);
            let ta1: uint32x4_t = a_abcd;
            let tb1: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka1);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb1);
            a_efgh = vsha256h2q_u32(a_efgh, ta1, wka1);
            b_efgh = vsha256h2q_u32(b_efgh, tb1, wkb1);
            let wkc1: uint32x4_t = vaddq_u32(c1, kr1);
            let wkd1: uint32x4_t = vaddq_u32(d1, kr1);
            let tc1: uint32x4_t = c_abcd;
            let td1: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc1);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd1);
            c_efgh = vsha256h2q_u32(c_efgh, tc1, wkc1);
            d_efgh = vsha256h2q_u32(d_efgh, td1, wkd1);
            a1 = vsha256su1q_u32(vsha256su0q_u32(a1, a2), a3, a0);
            b1 = vsha256su1q_u32(vsha256su0q_u32(b1, b2), b3, b0);
            c1 = vsha256su1q_u32(vsha256su0q_u32(c1, c2), c3, c0);
            d1 = vsha256su1q_u32(vsha256su0q_u32(d1, d2), d3, d0);
            let kr2: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 8));
            let wka2r: uint32x4_t = vaddq_u32(a2, kr2);
            let wkb2r: uint32x4_t = vaddq_u32(b2, kr2);
            let ta2r: uint32x4_t = a_abcd;
            let tb2r: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka2r);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb2r);
            a_efgh = vsha256h2q_u32(a_efgh, ta2r, wka2r);
            b_efgh = vsha256h2q_u32(b_efgh, tb2r, wkb2r);
            let wkc2r: uint32x4_t = vaddq_u32(c2, kr2);
            let wkd2r: uint32x4_t = vaddq_u32(d2, kr2);
            let tc2r: uint32x4_t = c_abcd;
            let td2r: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc2r);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd2r);
            c_efgh = vsha256h2q_u32(c_efgh, tc2r, wkc2r);
            d_efgh = vsha256h2q_u32(d_efgh, td2r, wkd2r);
            a2 = vsha256su1q_u32(vsha256su0q_u32(a2, a3), a0, a1);
            b2 = vsha256su1q_u32(vsha256su0q_u32(b2, b3), b0, b1);
            c2 = vsha256su1q_u32(vsha256su0q_u32(c2, c3), c0, c1);
            d2 = vsha256su1q_u32(vsha256su0q_u32(d2, d3), d0, d1);
            let kr3: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 12));
            let wka3r: uint32x4_t = vaddq_u32(a3, kr3);
            let wkb3r: uint32x4_t = vaddq_u32(b3, kr3);
            let ta3r: uint32x4_t = a_abcd;
            let tb3r: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka3r);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb3r);
            a_efgh = vsha256h2q_u32(a_efgh, ta3r, wka3r);
            b_efgh = vsha256h2q_u32(b_efgh, tb3r, wkb3r);
            let wkc3r: uint32x4_t = vaddq_u32(c3, kr3);
            let wkd3r: uint32x4_t = vaddq_u32(d3, kr3);
            let tc3r: uint32x4_t = c_abcd;
            let td3r: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc3r);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd3r);
            c_efgh = vsha256h2q_u32(c_efgh, tc3r, wkc3r);
            d_efgh = vsha256h2q_u32(d_efgh, td3r, wkd3r);
            a3 = vsha256su1q_u32(vsha256su0q_u32(a3, a0), a1, a2);
            b3 = vsha256su1q_u32(vsha256su0q_u32(b3, b0), b1, b2);
            c3 = vsha256su1q_u32(vsha256su0q_u32(c3, c0), c1, c2);
            d3 = vsha256su1q_u32(vsha256su0q_u32(d3, d0), d1, d2);
            round_group += 16;
        }
        let k12: uint32x4_t = vld1q_u32(k_ptr.add(48));
        let wka12: uint32x4_t = vaddq_u32(a0, k12);
        let wkb12: uint32x4_t = vaddq_u32(b0, k12);
        let wkc12: uint32x4_t = vaddq_u32(c0, k12);
        let wkd12: uint32x4_t = vaddq_u32(d0, k12);
        let ta12: uint32x4_t = a_abcd;
        let tb12: uint32x4_t = b_abcd;
        let tc12: uint32x4_t = c_abcd;
        let td12: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka12);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb12);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc12);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd12);
        a_efgh = vsha256h2q_u32(a_efgh, ta12, wka12);
        b_efgh = vsha256h2q_u32(b_efgh, tb12, wkb12);
        c_efgh = vsha256h2q_u32(c_efgh, tc12, wkc12);
        d_efgh = vsha256h2q_u32(d_efgh, td12, wkd12);
        let k13: uint32x4_t = vld1q_u32(k_ptr.add(52));
        let wka13: uint32x4_t = vaddq_u32(a1, k13);
        let wkb13: uint32x4_t = vaddq_u32(b1, k13);
        let wkc13: uint32x4_t = vaddq_u32(c1, k13);
        let wkd13: uint32x4_t = vaddq_u32(d1, k13);
        let ta13: uint32x4_t = a_abcd;
        let tb13: uint32x4_t = b_abcd;
        let tc13: uint32x4_t = c_abcd;
        let td13: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka13);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb13);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc13);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd13);
        a_efgh = vsha256h2q_u32(a_efgh, ta13, wka13);
        b_efgh = vsha256h2q_u32(b_efgh, tb13, wkb13);
        c_efgh = vsha256h2q_u32(c_efgh, tc13, wkc13);
        d_efgh = vsha256h2q_u32(d_efgh, td13, wkd13);
        let k14: uint32x4_t = vld1q_u32(k_ptr.add(56));
        let wka14: uint32x4_t = vaddq_u32(a2, k14);
        let wkb14: uint32x4_t = vaddq_u32(b2, k14);
        let wkc14: uint32x4_t = vaddq_u32(c2, k14);
        let wkd14: uint32x4_t = vaddq_u32(d2, k14);
        let ta14: uint32x4_t = a_abcd;
        let tb14: uint32x4_t = b_abcd;
        let tc14: uint32x4_t = c_abcd;
        let td14: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka14);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb14);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc14);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd14);
        a_efgh = vsha256h2q_u32(a_efgh, ta14, wka14);
        b_efgh = vsha256h2q_u32(b_efgh, tb14, wkb14);
        c_efgh = vsha256h2q_u32(c_efgh, tc14, wkc14);
        d_efgh = vsha256h2q_u32(d_efgh, td14, wkd14);
        let k15: uint32x4_t = vld1q_u32(k_ptr.add(60));
        let wka15: uint32x4_t = vaddq_u32(a3, k15);
        let wkb15: uint32x4_t = vaddq_u32(b3, k15);
        let wkc15: uint32x4_t = vaddq_u32(c3, k15);
        let wkd15: uint32x4_t = vaddq_u32(d3, k15);
        let ta15: uint32x4_t = a_abcd;
        let tb15: uint32x4_t = b_abcd;
        let tc15: uint32x4_t = c_abcd;
        let td15: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka15);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb15);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc15);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd15);
        a_efgh = vsha256h2q_u32(a_efgh, ta15, wka15);
        b_efgh = vsha256h2q_u32(b_efgh, tb15, wkb15);
        c_efgh = vsha256h2q_u32(c_efgh, tc15, wkc15);
        d_efgh = vsha256h2q_u32(d_efgh, td15, wkd15);
        [
            (vaddq_u32(a_abcd, abcd_init), vaddq_u32(a_efgh, efgh_init)),
            (vaddq_u32(b_abcd, abcd_init), vaddq_u32(b_efgh, efgh_init)),
            (vaddq_u32(c_abcd, abcd_init), vaddq_u32(c_efgh, efgh_init)),
            (vaddq_u32(d_abcd, abcd_init), vaddq_u32(d_efgh, efgh_init)),
        ]
    }
}

/// Compresses four final padded SHA-256 blocks whose tails fit in `< 16` bytes (`w1 == 0`, `w2 == 0`), skipping zero-word adds and `su0(0, 0)`.
///
/// # Arguments
///
/// - `&mut [(uint32x4_t, uint32x4_t); 4]` - Four distinct stream states updated in place.
/// - `[[uint32x4_t; 2]; 4]` - Per-stream `[w0, w3]` message words (with `w1 = w2 = 0`).
/// - `*const u32` - Pointer to `SHA256_K`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn sha256_block_quad_short16_aarch64(
    states: &mut [(uint32x4_t, uint32x4_t); 4],
    w0_w3: [[uint32x4_t; 2]; 4],
    k_ptr: *const u32,
) {
    let [
        [mut a0, mut a3],
        [mut b0, mut b3],
        [mut c0, mut c3],
        [mut d0, mut d3],
    ]: [[uint32x4_t; 2]; 4] = w0_w3;
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `k_ptr` points to 64 `u32` constants.
    unsafe {
        let zero: uint32x4_t = vdupq_n_u32(0);
        let mut a_abcd: uint32x4_t = states[0].0;
        let mut a_efgh: uint32x4_t = states[0].1;
        let mut b_abcd: uint32x4_t = states[1].0;
        let mut b_efgh: uint32x4_t = states[1].1;
        let mut c_abcd: uint32x4_t = states[2].0;
        let mut c_efgh: uint32x4_t = states[2].1;
        let mut d_abcd: uint32x4_t = states[3].0;
        let mut d_efgh: uint32x4_t = states[3].1;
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
        a0 = vsha256su1q_u32(vsha256su0q_u32(a0, zero), zero, a3);
        b0 = vsha256su1q_u32(vsha256su0q_u32(b0, zero), zero, b3);
        c0 = vsha256su1q_u32(vsha256su0q_u32(c0, zero), zero, c3);
        d0 = vsha256su1q_u32(vsha256su0q_u32(d0, zero), zero, d3);
        let k1: uint32x4_t = vld1q_u32(k_ptr.add(4));
        let ta1: uint32x4_t = a_abcd;
        let tb1: uint32x4_t = b_abcd;
        let tc1: uint32x4_t = c_abcd;
        let td1: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, k1);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, k1);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, k1);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, k1);
        a_efgh = vsha256h2q_u32(a_efgh, ta1, k1);
        b_efgh = vsha256h2q_u32(b_efgh, tb1, k1);
        c_efgh = vsha256h2q_u32(c_efgh, tc1, k1);
        d_efgh = vsha256h2q_u32(d_efgh, td1, k1);
        let mut a1: uint32x4_t = vsha256su1q_u32(zero, a3, a0);
        let mut b1: uint32x4_t = vsha256su1q_u32(zero, b3, b0);
        let mut c1: uint32x4_t = vsha256su1q_u32(zero, c3, c0);
        let mut d1: uint32x4_t = vsha256su1q_u32(zero, d3, d0);
        let k2: uint32x4_t = vld1q_u32(k_ptr.add(8));
        let ta2: uint32x4_t = a_abcd;
        let tb2: uint32x4_t = b_abcd;
        let tc2: uint32x4_t = c_abcd;
        let td2: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, k2);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, k2);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, k2);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, k2);
        a_efgh = vsha256h2q_u32(a_efgh, ta2, k2);
        b_efgh = vsha256h2q_u32(b_efgh, tb2, k2);
        c_efgh = vsha256h2q_u32(c_efgh, tc2, k2);
        d_efgh = vsha256h2q_u32(d_efgh, td2, k2);
        let mut a2: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(zero, a3), a0, a1);
        let mut b2: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(zero, b3), b0, b1);
        let mut c2: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(zero, c3), c0, c1);
        let mut d2: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(zero, d3), d0, d1);
        let k3: uint32x4_t = vld1q_u32(k_ptr.add(12));
        let wka3: uint32x4_t = vaddq_u32(a3, k3);
        let wkb3: uint32x4_t = vaddq_u32(b3, k3);
        let ta3: uint32x4_t = a_abcd;
        let tb3: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka3);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb3);
        a_efgh = vsha256h2q_u32(a_efgh, ta3, wka3);
        b_efgh = vsha256h2q_u32(b_efgh, tb3, wkb3);
        let wkc3: uint32x4_t = vaddq_u32(c3, k3);
        let wkd3: uint32x4_t = vaddq_u32(d3, k3);
        let tc3: uint32x4_t = c_abcd;
        let td3: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc3);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd3);
        c_efgh = vsha256h2q_u32(c_efgh, tc3, wkc3);
        d_efgh = vsha256h2q_u32(d_efgh, td3, wkd3);
        a3 = vsha256su1q_u32(vsha256su0q_u32(a3, a0), a1, a2);
        b3 = vsha256su1q_u32(vsha256su0q_u32(b3, b0), b1, b2);
        c3 = vsha256su1q_u32(vsha256su0q_u32(c3, c0), c1, c2);
        d3 = vsha256su1q_u32(vsha256su0q_u32(d3, d0), d1, d2);
        let mut round_group: usize = 16;
        while round_group < 48 {
            let kr0: uint32x4_t = vld1q_u32(k_ptr.add(round_group));
            let wka0r: uint32x4_t = vaddq_u32(a0, kr0);
            let wkb0r: uint32x4_t = vaddq_u32(b0, kr0);
            let ta0r: uint32x4_t = a_abcd;
            let tb0r: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka0r);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb0r);
            a_efgh = vsha256h2q_u32(a_efgh, ta0r, wka0r);
            b_efgh = vsha256h2q_u32(b_efgh, tb0r, wkb0r);
            let wkc0r: uint32x4_t = vaddq_u32(c0, kr0);
            let wkd0r: uint32x4_t = vaddq_u32(d0, kr0);
            let tc0r: uint32x4_t = c_abcd;
            let td0r: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc0r);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd0r);
            c_efgh = vsha256h2q_u32(c_efgh, tc0r, wkc0r);
            d_efgh = vsha256h2q_u32(d_efgh, td0r, wkd0r);
            a0 = vsha256su1q_u32(vsha256su0q_u32(a0, a1), a2, a3);
            b0 = vsha256su1q_u32(vsha256su0q_u32(b0, b1), b2, b3);
            c0 = vsha256su1q_u32(vsha256su0q_u32(c0, c1), c2, c3);
            d0 = vsha256su1q_u32(vsha256su0q_u32(d0, d1), d2, d3);
            let kr1: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 4));
            let wka1r: uint32x4_t = vaddq_u32(a1, kr1);
            let wkb1r: uint32x4_t = vaddq_u32(b1, kr1);
            let ta1r: uint32x4_t = a_abcd;
            let tb1r: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka1r);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb1r);
            a_efgh = vsha256h2q_u32(a_efgh, ta1r, wka1r);
            b_efgh = vsha256h2q_u32(b_efgh, tb1r, wkb1r);
            let wkc1r: uint32x4_t = vaddq_u32(c1, kr1);
            let wkd1r: uint32x4_t = vaddq_u32(d1, kr1);
            let tc1r: uint32x4_t = c_abcd;
            let td1r: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc1r);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd1r);
            c_efgh = vsha256h2q_u32(c_efgh, tc1r, wkc1r);
            d_efgh = vsha256h2q_u32(d_efgh, td1r, wkd1r);
            a1 = vsha256su1q_u32(vsha256su0q_u32(a1, a2), a3, a0);
            b1 = vsha256su1q_u32(vsha256su0q_u32(b1, b2), b3, b0);
            c1 = vsha256su1q_u32(vsha256su0q_u32(c1, c2), c3, c0);
            d1 = vsha256su1q_u32(vsha256su0q_u32(d1, d2), d3, d0);
            let kr2: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 8));
            let wka2r: uint32x4_t = vaddq_u32(a2, kr2);
            let wkb2r: uint32x4_t = vaddq_u32(b2, kr2);
            let ta2r: uint32x4_t = a_abcd;
            let tb2r: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka2r);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb2r);
            a_efgh = vsha256h2q_u32(a_efgh, ta2r, wka2r);
            b_efgh = vsha256h2q_u32(b_efgh, tb2r, wkb2r);
            let wkc2r: uint32x4_t = vaddq_u32(c2, kr2);
            let wkd2r: uint32x4_t = vaddq_u32(d2, kr2);
            let tc2r: uint32x4_t = c_abcd;
            let td2r: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc2r);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd2r);
            c_efgh = vsha256h2q_u32(c_efgh, tc2r, wkc2r);
            d_efgh = vsha256h2q_u32(d_efgh, td2r, wkd2r);
            a2 = vsha256su1q_u32(vsha256su0q_u32(a2, a3), a0, a1);
            b2 = vsha256su1q_u32(vsha256su0q_u32(b2, b3), b0, b1);
            c2 = vsha256su1q_u32(vsha256su0q_u32(c2, c3), c0, c1);
            d2 = vsha256su1q_u32(vsha256su0q_u32(d2, d3), d0, d1);
            let kr3: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 12));
            let wka3r: uint32x4_t = vaddq_u32(a3, kr3);
            let wkb3r: uint32x4_t = vaddq_u32(b3, kr3);
            let ta3r: uint32x4_t = a_abcd;
            let tb3r: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka3r);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb3r);
            a_efgh = vsha256h2q_u32(a_efgh, ta3r, wka3r);
            b_efgh = vsha256h2q_u32(b_efgh, tb3r, wkb3r);
            let wkc3r: uint32x4_t = vaddq_u32(c3, kr3);
            let wkd3r: uint32x4_t = vaddq_u32(d3, kr3);
            let tc3r: uint32x4_t = c_abcd;
            let td3r: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc3r);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd3r);
            c_efgh = vsha256h2q_u32(c_efgh, tc3r, wkc3r);
            d_efgh = vsha256h2q_u32(d_efgh, td3r, wkd3r);
            a3 = vsha256su1q_u32(vsha256su0q_u32(a3, a0), a1, a2);
            b3 = vsha256su1q_u32(vsha256su0q_u32(b3, b0), b1, b2);
            c3 = vsha256su1q_u32(vsha256su0q_u32(c3, c0), c1, c2);
            d3 = vsha256su1q_u32(vsha256su0q_u32(d3, d0), d1, d2);
            round_group += 16;
        }
        let k12: uint32x4_t = vld1q_u32(k_ptr.add(48));
        let wka12: uint32x4_t = vaddq_u32(a0, k12);
        let wkb12: uint32x4_t = vaddq_u32(b0, k12);
        let wkc12: uint32x4_t = vaddq_u32(c0, k12);
        let wkd12: uint32x4_t = vaddq_u32(d0, k12);
        let ta12: uint32x4_t = a_abcd;
        let tb12: uint32x4_t = b_abcd;
        let tc12: uint32x4_t = c_abcd;
        let td12: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka12);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb12);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc12);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd12);
        a_efgh = vsha256h2q_u32(a_efgh, ta12, wka12);
        b_efgh = vsha256h2q_u32(b_efgh, tb12, wkb12);
        c_efgh = vsha256h2q_u32(c_efgh, tc12, wkc12);
        d_efgh = vsha256h2q_u32(d_efgh, td12, wkd12);
        let k13: uint32x4_t = vld1q_u32(k_ptr.add(52));
        let wka13: uint32x4_t = vaddq_u32(a1, k13);
        let wkb13: uint32x4_t = vaddq_u32(b1, k13);
        let wkc13: uint32x4_t = vaddq_u32(c1, k13);
        let wkd13: uint32x4_t = vaddq_u32(d1, k13);
        let ta13: uint32x4_t = a_abcd;
        let tb13: uint32x4_t = b_abcd;
        let tc13: uint32x4_t = c_abcd;
        let td13: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka13);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb13);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc13);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd13);
        a_efgh = vsha256h2q_u32(a_efgh, ta13, wka13);
        b_efgh = vsha256h2q_u32(b_efgh, tb13, wkb13);
        c_efgh = vsha256h2q_u32(c_efgh, tc13, wkc13);
        d_efgh = vsha256h2q_u32(d_efgh, td13, wkd13);
        let k14: uint32x4_t = vld1q_u32(k_ptr.add(56));
        let wka14: uint32x4_t = vaddq_u32(a2, k14);
        let wkb14: uint32x4_t = vaddq_u32(b2, k14);
        let wkc14: uint32x4_t = vaddq_u32(c2, k14);
        let wkd14: uint32x4_t = vaddq_u32(d2, k14);
        let ta14: uint32x4_t = a_abcd;
        let tb14: uint32x4_t = b_abcd;
        let tc14: uint32x4_t = c_abcd;
        let td14: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka14);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb14);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc14);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd14);
        a_efgh = vsha256h2q_u32(a_efgh, ta14, wka14);
        b_efgh = vsha256h2q_u32(b_efgh, tb14, wkb14);
        c_efgh = vsha256h2q_u32(c_efgh, tc14, wkc14);
        d_efgh = vsha256h2q_u32(d_efgh, td14, wkd14);
        let k15: uint32x4_t = vld1q_u32(k_ptr.add(60));
        let wka15: uint32x4_t = vaddq_u32(a3, k15);
        let wkb15: uint32x4_t = vaddq_u32(b3, k15);
        let wkc15: uint32x4_t = vaddq_u32(c3, k15);
        let wkd15: uint32x4_t = vaddq_u32(d3, k15);
        let ta15: uint32x4_t = a_abcd;
        let tb15: uint32x4_t = b_abcd;
        let tc15: uint32x4_t = c_abcd;
        let td15: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka15);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb15);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc15);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd15);
        a_efgh = vsha256h2q_u32(a_efgh, ta15, wka15);
        b_efgh = vsha256h2q_u32(b_efgh, tb15, wkb15);
        c_efgh = vsha256h2q_u32(c_efgh, tc15, wkc15);
        d_efgh = vsha256h2q_u32(d_efgh, td15, wkd15);
        states[0] = (
            vaddq_u32(a_abcd, states[0].0),
            vaddq_u32(a_efgh, states[0].1),
        );
        states[1] = (
            vaddq_u32(b_abcd, states[1].0),
            vaddq_u32(b_efgh, states[1].1),
        );
        states[2] = (
            vaddq_u32(c_abcd, states[2].0),
            vaddq_u32(c_efgh, states[2].1),
        );
        states[3] = (
            vaddq_u32(d_abcd, states[3].0),
            vaddq_u32(d_efgh, states[3].1),
        );
    }
}

/// Compresses four final padded SHA-256 blocks whose tails fit in `< 32` bytes (`w2 == 0`), skipping zero-word `w2` adds.
///
/// # Arguments
///
/// - `&mut [(uint32x4_t, uint32x4_t); 4]` - Four distinct stream states updated in place.
/// - `[[uint32x4_t; 3]; 4]` - Per-stream `[w0, w1, w3]` message words (with `w2 = 0`).
/// - `*const u32` - Pointer to `SHA256_K`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn sha256_block_quad_short32_aarch64(
    states: &mut [(uint32x4_t, uint32x4_t); 4],
    w013: [[uint32x4_t; 3]; 4],
    k_ptr: *const u32,
) {
    let [
        [mut a0, mut a1, mut a3],
        [mut b0, mut b1, mut b3],
        [mut c0, mut c1, mut c3],
        [mut d0, mut d1, mut d3],
    ]: [[uint32x4_t; 3]; 4] = w013;
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `k_ptr` points to 64 `u32` constants.
    unsafe {
        let zero: uint32x4_t = vdupq_n_u32(0);
        let mut a_abcd: uint32x4_t = states[0].0;
        let mut a_efgh: uint32x4_t = states[0].1;
        let mut b_abcd: uint32x4_t = states[1].0;
        let mut b_efgh: uint32x4_t = states[1].1;
        let mut c_abcd: uint32x4_t = states[2].0;
        let mut c_efgh: uint32x4_t = states[2].1;
        let mut d_abcd: uint32x4_t = states[3].0;
        let mut d_efgh: uint32x4_t = states[3].1;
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
        a0 = vsha256su1q_u32(vsha256su0q_u32(a0, a1), zero, a3);
        b0 = vsha256su1q_u32(vsha256su0q_u32(b0, b1), zero, b3);
        c0 = vsha256su1q_u32(vsha256su0q_u32(c0, c1), zero, c3);
        d0 = vsha256su1q_u32(vsha256su0q_u32(d0, d1), zero, d3);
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
        a1 = vsha256su1q_u32(vsha256su0q_u32(a1, zero), a3, a0);
        b1 = vsha256su1q_u32(vsha256su0q_u32(b1, zero), b3, b0);
        c1 = vsha256su1q_u32(vsha256su0q_u32(c1, zero), c3, c0);
        d1 = vsha256su1q_u32(vsha256su0q_u32(d1, zero), d3, d0);
        let k2: uint32x4_t = vld1q_u32(k_ptr.add(8));
        let ta2: uint32x4_t = a_abcd;
        let tb2: uint32x4_t = b_abcd;
        let tc2: uint32x4_t = c_abcd;
        let td2: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, k2);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, k2);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, k2);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, k2);
        a_efgh = vsha256h2q_u32(a_efgh, ta2, k2);
        b_efgh = vsha256h2q_u32(b_efgh, tb2, k2);
        c_efgh = vsha256h2q_u32(c_efgh, tc2, k2);
        d_efgh = vsha256h2q_u32(d_efgh, td2, k2);
        let mut a2: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(zero, a3), a0, a1);
        let mut b2: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(zero, b3), b0, b1);
        let mut c2: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(zero, c3), c0, c1);
        let mut d2: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(zero, d3), d0, d1);
        let k3: uint32x4_t = vld1q_u32(k_ptr.add(12));
        let wka3: uint32x4_t = vaddq_u32(a3, k3);
        let wkb3: uint32x4_t = vaddq_u32(b3, k3);
        let ta3: uint32x4_t = a_abcd;
        let tb3: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka3);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb3);
        a_efgh = vsha256h2q_u32(a_efgh, ta3, wka3);
        b_efgh = vsha256h2q_u32(b_efgh, tb3, wkb3);
        let wkc3: uint32x4_t = vaddq_u32(c3, k3);
        let wkd3: uint32x4_t = vaddq_u32(d3, k3);
        let tc3: uint32x4_t = c_abcd;
        let td3: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc3);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd3);
        c_efgh = vsha256h2q_u32(c_efgh, tc3, wkc3);
        d_efgh = vsha256h2q_u32(d_efgh, td3, wkd3);
        a3 = vsha256su1q_u32(vsha256su0q_u32(a3, a0), a1, a2);
        b3 = vsha256su1q_u32(vsha256su0q_u32(b3, b0), b1, b2);
        c3 = vsha256su1q_u32(vsha256su0q_u32(c3, c0), c1, c2);
        d3 = vsha256su1q_u32(vsha256su0q_u32(d3, d0), d1, d2);
        let mut round_group: usize = 16;
        while round_group < 48 {
            let kr0: uint32x4_t = vld1q_u32(k_ptr.add(round_group));
            let wka0r: uint32x4_t = vaddq_u32(a0, kr0);
            let wkb0r: uint32x4_t = vaddq_u32(b0, kr0);
            let ta0r: uint32x4_t = a_abcd;
            let tb0r: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka0r);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb0r);
            a_efgh = vsha256h2q_u32(a_efgh, ta0r, wka0r);
            b_efgh = vsha256h2q_u32(b_efgh, tb0r, wkb0r);
            let wkc0r: uint32x4_t = vaddq_u32(c0, kr0);
            let wkd0r: uint32x4_t = vaddq_u32(d0, kr0);
            let tc0r: uint32x4_t = c_abcd;
            let td0r: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc0r);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd0r);
            c_efgh = vsha256h2q_u32(c_efgh, tc0r, wkc0r);
            d_efgh = vsha256h2q_u32(d_efgh, td0r, wkd0r);
            a0 = vsha256su1q_u32(vsha256su0q_u32(a0, a1), a2, a3);
            b0 = vsha256su1q_u32(vsha256su0q_u32(b0, b1), b2, b3);
            c0 = vsha256su1q_u32(vsha256su0q_u32(c0, c1), c2, c3);
            d0 = vsha256su1q_u32(vsha256su0q_u32(d0, d1), d2, d3);
            let kr1: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 4));
            let wka1r: uint32x4_t = vaddq_u32(a1, kr1);
            let wkb1r: uint32x4_t = vaddq_u32(b1, kr1);
            let ta1r: uint32x4_t = a_abcd;
            let tb1r: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka1r);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb1r);
            a_efgh = vsha256h2q_u32(a_efgh, ta1r, wka1r);
            b_efgh = vsha256h2q_u32(b_efgh, tb1r, wkb1r);
            let wkc1r: uint32x4_t = vaddq_u32(c1, kr1);
            let wkd1r: uint32x4_t = vaddq_u32(d1, kr1);
            let tc1r: uint32x4_t = c_abcd;
            let td1r: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc1r);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd1r);
            c_efgh = vsha256h2q_u32(c_efgh, tc1r, wkc1r);
            d_efgh = vsha256h2q_u32(d_efgh, td1r, wkd1r);
            a1 = vsha256su1q_u32(vsha256su0q_u32(a1, a2), a3, a0);
            b1 = vsha256su1q_u32(vsha256su0q_u32(b1, b2), b3, b0);
            c1 = vsha256su1q_u32(vsha256su0q_u32(c1, c2), c3, c0);
            d1 = vsha256su1q_u32(vsha256su0q_u32(d1, d2), d3, d0);
            let kr2: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 8));
            let wka2r: uint32x4_t = vaddq_u32(a2, kr2);
            let wkb2r: uint32x4_t = vaddq_u32(b2, kr2);
            let ta2r: uint32x4_t = a_abcd;
            let tb2r: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka2r);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb2r);
            a_efgh = vsha256h2q_u32(a_efgh, ta2r, wka2r);
            b_efgh = vsha256h2q_u32(b_efgh, tb2r, wkb2r);
            let wkc2r: uint32x4_t = vaddq_u32(c2, kr2);
            let wkd2r: uint32x4_t = vaddq_u32(d2, kr2);
            let tc2r: uint32x4_t = c_abcd;
            let td2r: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc2r);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd2r);
            c_efgh = vsha256h2q_u32(c_efgh, tc2r, wkc2r);
            d_efgh = vsha256h2q_u32(d_efgh, td2r, wkd2r);
            a2 = vsha256su1q_u32(vsha256su0q_u32(a2, a3), a0, a1);
            b2 = vsha256su1q_u32(vsha256su0q_u32(b2, b3), b0, b1);
            c2 = vsha256su1q_u32(vsha256su0q_u32(c2, c3), c0, c1);
            d2 = vsha256su1q_u32(vsha256su0q_u32(d2, d3), d0, d1);
            let kr3: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 12));
            let wka3r: uint32x4_t = vaddq_u32(a3, kr3);
            let wkb3r: uint32x4_t = vaddq_u32(b3, kr3);
            let ta3r: uint32x4_t = a_abcd;
            let tb3r: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka3r);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb3r);
            a_efgh = vsha256h2q_u32(a_efgh, ta3r, wka3r);
            b_efgh = vsha256h2q_u32(b_efgh, tb3r, wkb3r);
            let wkc3r: uint32x4_t = vaddq_u32(c3, kr3);
            let wkd3r: uint32x4_t = vaddq_u32(d3, kr3);
            let tc3r: uint32x4_t = c_abcd;
            let td3r: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc3r);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd3r);
            c_efgh = vsha256h2q_u32(c_efgh, tc3r, wkc3r);
            d_efgh = vsha256h2q_u32(d_efgh, td3r, wkd3r);
            a3 = vsha256su1q_u32(vsha256su0q_u32(a3, a0), a1, a2);
            b3 = vsha256su1q_u32(vsha256su0q_u32(b3, b0), b1, b2);
            c3 = vsha256su1q_u32(vsha256su0q_u32(c3, c0), c1, c2);
            d3 = vsha256su1q_u32(vsha256su0q_u32(d3, d0), d1, d2);
            round_group += 16;
        }
        let k12: uint32x4_t = vld1q_u32(k_ptr.add(48));
        let wka12: uint32x4_t = vaddq_u32(a0, k12);
        let wkb12: uint32x4_t = vaddq_u32(b0, k12);
        let wkc12: uint32x4_t = vaddq_u32(c0, k12);
        let wkd12: uint32x4_t = vaddq_u32(d0, k12);
        let ta12: uint32x4_t = a_abcd;
        let tb12: uint32x4_t = b_abcd;
        let tc12: uint32x4_t = c_abcd;
        let td12: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka12);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb12);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc12);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd12);
        a_efgh = vsha256h2q_u32(a_efgh, ta12, wka12);
        b_efgh = vsha256h2q_u32(b_efgh, tb12, wkb12);
        c_efgh = vsha256h2q_u32(c_efgh, tc12, wkc12);
        d_efgh = vsha256h2q_u32(d_efgh, td12, wkd12);
        let k13: uint32x4_t = vld1q_u32(k_ptr.add(52));
        let wka13: uint32x4_t = vaddq_u32(a1, k13);
        let wkb13: uint32x4_t = vaddq_u32(b1, k13);
        let wkc13: uint32x4_t = vaddq_u32(c1, k13);
        let wkd13: uint32x4_t = vaddq_u32(d1, k13);
        let ta13: uint32x4_t = a_abcd;
        let tb13: uint32x4_t = b_abcd;
        let tc13: uint32x4_t = c_abcd;
        let td13: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka13);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb13);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc13);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd13);
        a_efgh = vsha256h2q_u32(a_efgh, ta13, wka13);
        b_efgh = vsha256h2q_u32(b_efgh, tb13, wkb13);
        c_efgh = vsha256h2q_u32(c_efgh, tc13, wkc13);
        d_efgh = vsha256h2q_u32(d_efgh, td13, wkd13);
        let k14: uint32x4_t = vld1q_u32(k_ptr.add(56));
        let wka14: uint32x4_t = vaddq_u32(a2, k14);
        let wkb14: uint32x4_t = vaddq_u32(b2, k14);
        let wkc14: uint32x4_t = vaddq_u32(c2, k14);
        let wkd14: uint32x4_t = vaddq_u32(d2, k14);
        let ta14: uint32x4_t = a_abcd;
        let tb14: uint32x4_t = b_abcd;
        let tc14: uint32x4_t = c_abcd;
        let td14: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka14);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb14);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc14);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd14);
        a_efgh = vsha256h2q_u32(a_efgh, ta14, wka14);
        b_efgh = vsha256h2q_u32(b_efgh, tb14, wkb14);
        c_efgh = vsha256h2q_u32(c_efgh, tc14, wkc14);
        d_efgh = vsha256h2q_u32(d_efgh, td14, wkd14);
        let k15: uint32x4_t = vld1q_u32(k_ptr.add(60));
        let wka15: uint32x4_t = vaddq_u32(a3, k15);
        let wkb15: uint32x4_t = vaddq_u32(b3, k15);
        let wkc15: uint32x4_t = vaddq_u32(c3, k15);
        let wkd15: uint32x4_t = vaddq_u32(d3, k15);
        let ta15: uint32x4_t = a_abcd;
        let tb15: uint32x4_t = b_abcd;
        let tc15: uint32x4_t = c_abcd;
        let td15: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka15);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb15);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc15);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd15);
        a_efgh = vsha256h2q_u32(a_efgh, ta15, wka15);
        b_efgh = vsha256h2q_u32(b_efgh, tb15, wkb15);
        c_efgh = vsha256h2q_u32(c_efgh, tc15, wkc15);
        d_efgh = vsha256h2q_u32(d_efgh, td15, wkd15);
        states[0] = (
            vaddq_u32(a_abcd, states[0].0),
            vaddq_u32(a_efgh, states[0].1),
        );
        states[1] = (
            vaddq_u32(b_abcd, states[1].0),
            vaddq_u32(b_efgh, states[1].1),
        );
        states[2] = (
            vaddq_u32(c_abcd, states[2].0),
            vaddq_u32(c_efgh, states[2].1),
        );
        states[3] = (
            vaddq_u32(d_abcd, states[3].0),
            vaddq_u32(d_efgh, states[3].1),
        );
    }
}

/// Compresses four SHA-256 blocks sharing initial state and first 32 bytes (`w0`, `w1`), resuming directly at round 8.
///
/// # Arguments
///
/// - `(uint32x4_t, uint32x4_t)` - Original block-entry `(abcd, efgh)` state for final feed-forward addition.
/// - `Sha256W01Pre` - Precomputed `(s8_abcd, s8_efgh, w1, su0(w0, w1))` from [`sha256_precompute_w01_aarch64`].
/// - `[[uint32x4_t; 2]; 4]` - Per-stream trailing message words `[w2, w3]` for all four lanes.
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `[(uint32x4_t, uint32x4_t); 4]` - Updated `(abcd, efgh)` states for all four streams.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn sha256_block_quad_shared_w01_aarch64(
    init: (uint32x4_t, uint32x4_t),
    pre: Sha256W01Pre,
    w2_w3: [[uint32x4_t; 2]; 4],
    k_ptr: *const u32,
) -> [(uint32x4_t, uint32x4_t); 4] {
    let (abcd_init, efgh_init): (uint32x4_t, uint32x4_t) = init;
    let (s8_abcd, s8_efgh, w1_sh, su0_0): Sha256W01Pre = pre;
    let [
        [mut a2, mut a3],
        [mut b2, mut b3],
        [mut c2, mut c3],
        [mut d2, mut d3],
    ]: [[uint32x4_t; 2]; 4] = w2_w3;
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `k_ptr` points to 64 `u32` constants.
    unsafe {
        let mut a_abcd: uint32x4_t = s8_abcd;
        let mut a_efgh: uint32x4_t = s8_efgh;
        let mut b_abcd: uint32x4_t = s8_abcd;
        let mut b_efgh: uint32x4_t = s8_efgh;
        let mut c_abcd: uint32x4_t = s8_abcd;
        let mut c_efgh: uint32x4_t = s8_efgh;
        let mut d_abcd: uint32x4_t = s8_abcd;
        let mut d_efgh: uint32x4_t = s8_efgh;
        let mut a0: uint32x4_t = vsha256su1q_u32(su0_0, a2, a3);
        let mut b0: uint32x4_t = vsha256su1q_u32(su0_0, b2, b3);
        let mut c0: uint32x4_t = vsha256su1q_u32(su0_0, c2, c3);
        let mut d0: uint32x4_t = vsha256su1q_u32(su0_0, d2, d3);
        let mut a1: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(w1_sh, a2), a3, a0);
        let mut b1: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(w1_sh, b2), b3, b0);
        let mut c1: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(w1_sh, c2), c3, c0);
        let mut d1: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(w1_sh, d2), d3, d0);
        let k2: uint32x4_t = vld1q_u32(k_ptr.add(8));
        let wka2: uint32x4_t = vaddq_u32(a2, k2);
        let wkb2: uint32x4_t = vaddq_u32(b2, k2);
        let ta2: uint32x4_t = a_abcd;
        let tb2: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka2);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb2);
        a_efgh = vsha256h2q_u32(a_efgh, ta2, wka2);
        b_efgh = vsha256h2q_u32(b_efgh, tb2, wkb2);
        let wkc2: uint32x4_t = vaddq_u32(c2, k2);
        let wkd2: uint32x4_t = vaddq_u32(d2, k2);
        let tc2: uint32x4_t = c_abcd;
        let td2: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc2);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd2);
        c_efgh = vsha256h2q_u32(c_efgh, tc2, wkc2);
        d_efgh = vsha256h2q_u32(d_efgh, td2, wkd2);
        a2 = vsha256su1q_u32(vsha256su0q_u32(a2, a3), a0, a1);
        b2 = vsha256su1q_u32(vsha256su0q_u32(b2, b3), b0, b1);
        c2 = vsha256su1q_u32(vsha256su0q_u32(c2, c3), c0, c1);
        d2 = vsha256su1q_u32(vsha256su0q_u32(d2, d3), d0, d1);
        let k3: uint32x4_t = vld1q_u32(k_ptr.add(12));
        let wka3: uint32x4_t = vaddq_u32(a3, k3);
        let wkb3: uint32x4_t = vaddq_u32(b3, k3);
        let ta3: uint32x4_t = a_abcd;
        let tb3: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka3);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb3);
        a_efgh = vsha256h2q_u32(a_efgh, ta3, wka3);
        b_efgh = vsha256h2q_u32(b_efgh, tb3, wkb3);
        let wkc3: uint32x4_t = vaddq_u32(c3, k3);
        let wkd3: uint32x4_t = vaddq_u32(d3, k3);
        let tc3: uint32x4_t = c_abcd;
        let td3: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc3);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd3);
        c_efgh = vsha256h2q_u32(c_efgh, tc3, wkc3);
        d_efgh = vsha256h2q_u32(d_efgh, td3, wkd3);
        a3 = vsha256su1q_u32(vsha256su0q_u32(a3, a0), a1, a2);
        b3 = vsha256su1q_u32(vsha256su0q_u32(b3, b0), b1, b2);
        c3 = vsha256su1q_u32(vsha256su0q_u32(c3, c0), c1, c2);
        d3 = vsha256su1q_u32(vsha256su0q_u32(d3, d0), d1, d2);
        let mut round_group: usize = 16;
        while round_group < 48 {
            let kr0: uint32x4_t = vld1q_u32(k_ptr.add(round_group));
            let wka0: uint32x4_t = vaddq_u32(a0, kr0);
            let wkb0: uint32x4_t = vaddq_u32(b0, kr0);
            let ta0: uint32x4_t = a_abcd;
            let tb0: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka0);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb0);
            a_efgh = vsha256h2q_u32(a_efgh, ta0, wka0);
            b_efgh = vsha256h2q_u32(b_efgh, tb0, wkb0);
            let wkc0: uint32x4_t = vaddq_u32(c0, kr0);
            let wkd0: uint32x4_t = vaddq_u32(d0, kr0);
            let tc0: uint32x4_t = c_abcd;
            let td0: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc0);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd0);
            c_efgh = vsha256h2q_u32(c_efgh, tc0, wkc0);
            d_efgh = vsha256h2q_u32(d_efgh, td0, wkd0);
            a0 = vsha256su1q_u32(vsha256su0q_u32(a0, a1), a2, a3);
            b0 = vsha256su1q_u32(vsha256su0q_u32(b0, b1), b2, b3);
            c0 = vsha256su1q_u32(vsha256su0q_u32(c0, c1), c2, c3);
            d0 = vsha256su1q_u32(vsha256su0q_u32(d0, d1), d2, d3);
            let kr1: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 4));
            let wka1: uint32x4_t = vaddq_u32(a1, kr1);
            let wkb1: uint32x4_t = vaddq_u32(b1, kr1);
            let ta1: uint32x4_t = a_abcd;
            let tb1: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka1);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb1);
            a_efgh = vsha256h2q_u32(a_efgh, ta1, wka1);
            b_efgh = vsha256h2q_u32(b_efgh, tb1, wkb1);
            let wkc1: uint32x4_t = vaddq_u32(c1, kr1);
            let wkd1: uint32x4_t = vaddq_u32(d1, kr1);
            let tc1: uint32x4_t = c_abcd;
            let td1: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc1);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd1);
            c_efgh = vsha256h2q_u32(c_efgh, tc1, wkc1);
            d_efgh = vsha256h2q_u32(d_efgh, td1, wkd1);
            a1 = vsha256su1q_u32(vsha256su0q_u32(a1, a2), a3, a0);
            b1 = vsha256su1q_u32(vsha256su0q_u32(b1, b2), b3, b0);
            c1 = vsha256su1q_u32(vsha256su0q_u32(c1, c2), c3, c0);
            d1 = vsha256su1q_u32(vsha256su0q_u32(d1, d2), d3, d0);
            let kr2: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 8));
            let wka2r: uint32x4_t = vaddq_u32(a2, kr2);
            let wkb2r: uint32x4_t = vaddq_u32(b2, kr2);
            let ta2r: uint32x4_t = a_abcd;
            let tb2r: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka2r);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb2r);
            a_efgh = vsha256h2q_u32(a_efgh, ta2r, wka2r);
            b_efgh = vsha256h2q_u32(b_efgh, tb2r, wkb2r);
            let wkc2r: uint32x4_t = vaddq_u32(c2, kr2);
            let wkd2r: uint32x4_t = vaddq_u32(d2, kr2);
            let tc2r: uint32x4_t = c_abcd;
            let td2r: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc2r);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd2r);
            c_efgh = vsha256h2q_u32(c_efgh, tc2r, wkc2r);
            d_efgh = vsha256h2q_u32(d_efgh, td2r, wkd2r);
            a2 = vsha256su1q_u32(vsha256su0q_u32(a2, a3), a0, a1);
            b2 = vsha256su1q_u32(vsha256su0q_u32(b2, b3), b0, b1);
            c2 = vsha256su1q_u32(vsha256su0q_u32(c2, c3), c0, c1);
            d2 = vsha256su1q_u32(vsha256su0q_u32(d2, d3), d0, d1);
            let kr3: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 12));
            let wka3r: uint32x4_t = vaddq_u32(a3, kr3);
            let wkb3r: uint32x4_t = vaddq_u32(b3, kr3);
            let ta3r: uint32x4_t = a_abcd;
            let tb3r: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka3r);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb3r);
            a_efgh = vsha256h2q_u32(a_efgh, ta3r, wka3r);
            b_efgh = vsha256h2q_u32(b_efgh, tb3r, wkb3r);
            let wkc3r: uint32x4_t = vaddq_u32(c3, kr3);
            let wkd3r: uint32x4_t = vaddq_u32(d3, kr3);
            let tc3r: uint32x4_t = c_abcd;
            let td3r: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc3r);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd3r);
            c_efgh = vsha256h2q_u32(c_efgh, tc3r, wkc3r);
            d_efgh = vsha256h2q_u32(d_efgh, td3r, wkd3r);
            a3 = vsha256su1q_u32(vsha256su0q_u32(a3, a0), a1, a2);
            b3 = vsha256su1q_u32(vsha256su0q_u32(b3, b0), b1, b2);
            c3 = vsha256su1q_u32(vsha256su0q_u32(c3, c0), c1, c2);
            d3 = vsha256su1q_u32(vsha256su0q_u32(d3, d0), d1, d2);
            round_group += 16;
        }
        let k12: uint32x4_t = vld1q_u32(k_ptr.add(48));
        let wka12: uint32x4_t = vaddq_u32(a0, k12);
        let wkb12: uint32x4_t = vaddq_u32(b0, k12);
        let wkc12: uint32x4_t = vaddq_u32(c0, k12);
        let wkd12: uint32x4_t = vaddq_u32(d0, k12);
        let ta12: uint32x4_t = a_abcd;
        let tb12: uint32x4_t = b_abcd;
        let tc12: uint32x4_t = c_abcd;
        let td12: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka12);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb12);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc12);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd12);
        a_efgh = vsha256h2q_u32(a_efgh, ta12, wka12);
        b_efgh = vsha256h2q_u32(b_efgh, tb12, wkb12);
        c_efgh = vsha256h2q_u32(c_efgh, tc12, wkc12);
        d_efgh = vsha256h2q_u32(d_efgh, td12, wkd12);
        let k13: uint32x4_t = vld1q_u32(k_ptr.add(52));
        let wka13: uint32x4_t = vaddq_u32(a1, k13);
        let wkb13: uint32x4_t = vaddq_u32(b1, k13);
        let wkc13: uint32x4_t = vaddq_u32(c1, k13);
        let wkd13: uint32x4_t = vaddq_u32(d1, k13);
        let ta13: uint32x4_t = a_abcd;
        let tb13: uint32x4_t = b_abcd;
        let tc13: uint32x4_t = c_abcd;
        let td13: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka13);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb13);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc13);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd13);
        a_efgh = vsha256h2q_u32(a_efgh, ta13, wka13);
        b_efgh = vsha256h2q_u32(b_efgh, tb13, wkb13);
        c_efgh = vsha256h2q_u32(c_efgh, tc13, wkc13);
        d_efgh = vsha256h2q_u32(d_efgh, td13, wkd13);
        let k14: uint32x4_t = vld1q_u32(k_ptr.add(56));
        let wka14: uint32x4_t = vaddq_u32(a2, k14);
        let wkb14: uint32x4_t = vaddq_u32(b2, k14);
        let wkc14: uint32x4_t = vaddq_u32(c2, k14);
        let wkd14: uint32x4_t = vaddq_u32(d2, k14);
        let ta14: uint32x4_t = a_abcd;
        let tb14: uint32x4_t = b_abcd;
        let tc14: uint32x4_t = c_abcd;
        let td14: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka14);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb14);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc14);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd14);
        a_efgh = vsha256h2q_u32(a_efgh, ta14, wka14);
        b_efgh = vsha256h2q_u32(b_efgh, tb14, wkb14);
        c_efgh = vsha256h2q_u32(c_efgh, tc14, wkc14);
        d_efgh = vsha256h2q_u32(d_efgh, td14, wkd14);
        let k15: uint32x4_t = vld1q_u32(k_ptr.add(60));
        let wka15: uint32x4_t = vaddq_u32(a3, k15);
        let wkb15: uint32x4_t = vaddq_u32(b3, k15);
        let wkc15: uint32x4_t = vaddq_u32(c3, k15);
        let wkd15: uint32x4_t = vaddq_u32(d3, k15);
        let ta15: uint32x4_t = a_abcd;
        let tb15: uint32x4_t = b_abcd;
        let tc15: uint32x4_t = c_abcd;
        let td15: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka15);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb15);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc15);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd15);
        a_efgh = vsha256h2q_u32(a_efgh, ta15, wka15);
        b_efgh = vsha256h2q_u32(b_efgh, tb15, wkb15);
        c_efgh = vsha256h2q_u32(c_efgh, tc15, wkc15);
        d_efgh = vsha256h2q_u32(d_efgh, td15, wkd15);
        [
            (vaddq_u32(a_abcd, abcd_init), vaddq_u32(a_efgh, efgh_init)),
            (vaddq_u32(b_abcd, abcd_init), vaddq_u32(b_efgh, efgh_init)),
            (vaddq_u32(c_abcd, abcd_init), vaddq_u32(c_efgh, efgh_init)),
            (vaddq_u32(d_abcd, abcd_init), vaddq_u32(d_efgh, efgh_init)),
        ]
    }
}

/// Compresses four outer HMAC-SHA256 blocks sharing `pad2` and `pad3` across all four ARMv8 SHA-2 pipelines.
///
/// # Arguments
///
/// - `(uint32x4_t, uint32x4_t)` - Shared outer midstate `(abcd, efgh)`.
/// - `[(uint32x4_t, uint32x4_t); 4]` - Four inner 256-bit digests `[m0, m1]`.
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `[(uint32x4_t, uint32x4_t); 4]` - Four final HMAC-SHA256 digests.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn sha256_block_quad_outer_aarch64(
    init: (uint32x4_t, uint32x4_t),
    inner: [(uint32x4_t, uint32x4_t); 4],
    k_ptr: *const u32,
) -> [(uint32x4_t, uint32x4_t); 4] {
    let (abcd_init, efgh_init): (uint32x4_t, uint32x4_t) = init;
    let [
        (mut a0, mut a1),
        (mut b0, mut b1),
        (mut c0, mut c1),
        (mut d0, mut d1),
    ]: [(uint32x4_t, uint32x4_t); 4] = inner;
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `k_ptr` points to 64 `u32` constants.
    unsafe {
        let zero: uint32x4_t = vdupq_n_u32(0);
        let pad2: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
        let pad3: uint32x4_t = vsetq_lane_u32(768, zero, 3);
        let mut a_abcd: uint32x4_t = abcd_init;
        let mut a_efgh: uint32x4_t = efgh_init;
        let mut b_abcd: uint32x4_t = abcd_init;
        let mut b_efgh: uint32x4_t = efgh_init;
        let mut c_abcd: uint32x4_t = abcd_init;
        let mut c_efgh: uint32x4_t = efgh_init;
        let mut d_abcd: uint32x4_t = abcd_init;
        let mut d_efgh: uint32x4_t = efgh_init;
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
        let mut round_group: usize = 16;
        while round_group < 48 {
            let kr0: uint32x4_t = vld1q_u32(k_ptr.add(round_group));
            let wka0r: uint32x4_t = vaddq_u32(a0, kr0);
            let wkb0r: uint32x4_t = vaddq_u32(b0, kr0);
            let ta0r: uint32x4_t = a_abcd;
            let tb0r: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka0r);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb0r);
            a_efgh = vsha256h2q_u32(a_efgh, ta0r, wka0r);
            b_efgh = vsha256h2q_u32(b_efgh, tb0r, wkb0r);
            let wkc0r: uint32x4_t = vaddq_u32(c0, kr0);
            let wkd0r: uint32x4_t = vaddq_u32(d0, kr0);
            let tc0r: uint32x4_t = c_abcd;
            let td0r: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc0r);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd0r);
            c_efgh = vsha256h2q_u32(c_efgh, tc0r, wkc0r);
            d_efgh = vsha256h2q_u32(d_efgh, td0r, wkd0r);
            a0 = vsha256su1q_u32(vsha256su0q_u32(a0, a1), a2, a3);
            b0 = vsha256su1q_u32(vsha256su0q_u32(b0, b1), b2, b3);
            c0 = vsha256su1q_u32(vsha256su0q_u32(c0, c1), c2, c3);
            d0 = vsha256su1q_u32(vsha256su0q_u32(d0, d1), d2, d3);
            let kr1: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 4));
            let wka1r: uint32x4_t = vaddq_u32(a1, kr1);
            let wkb1r: uint32x4_t = vaddq_u32(b1, kr1);
            let ta1r: uint32x4_t = a_abcd;
            let tb1r: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka1r);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb1r);
            a_efgh = vsha256h2q_u32(a_efgh, ta1r, wka1r);
            b_efgh = vsha256h2q_u32(b_efgh, tb1r, wkb1r);
            let wkc1r: uint32x4_t = vaddq_u32(c1, kr1);
            let wkd1r: uint32x4_t = vaddq_u32(d1, kr1);
            let tc1r: uint32x4_t = c_abcd;
            let td1r: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc1r);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd1r);
            c_efgh = vsha256h2q_u32(c_efgh, tc1r, wkc1r);
            d_efgh = vsha256h2q_u32(d_efgh, td1r, wkd1r);
            a1 = vsha256su1q_u32(vsha256su0q_u32(a1, a2), a3, a0);
            b1 = vsha256su1q_u32(vsha256su0q_u32(b1, b2), b3, b0);
            c1 = vsha256su1q_u32(vsha256su0q_u32(c1, c2), c3, c0);
            d1 = vsha256su1q_u32(vsha256su0q_u32(d1, d2), d3, d0);
            let kr2: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 8));
            let wka2r: uint32x4_t = vaddq_u32(a2, kr2);
            let wkb2r: uint32x4_t = vaddq_u32(b2, kr2);
            let ta2r: uint32x4_t = a_abcd;
            let tb2r: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka2r);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb2r);
            a_efgh = vsha256h2q_u32(a_efgh, ta2r, wka2r);
            b_efgh = vsha256h2q_u32(b_efgh, tb2r, wkb2r);
            let wkc2r: uint32x4_t = vaddq_u32(c2, kr2);
            let wkd2r: uint32x4_t = vaddq_u32(d2, kr2);
            let tc2r: uint32x4_t = c_abcd;
            let td2r: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc2r);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd2r);
            c_efgh = vsha256h2q_u32(c_efgh, tc2r, wkc2r);
            d_efgh = vsha256h2q_u32(d_efgh, td2r, wkd2r);
            a2 = vsha256su1q_u32(vsha256su0q_u32(a2, a3), a0, a1);
            b2 = vsha256su1q_u32(vsha256su0q_u32(b2, b3), b0, b1);
            c2 = vsha256su1q_u32(vsha256su0q_u32(c2, c3), c0, c1);
            d2 = vsha256su1q_u32(vsha256su0q_u32(d2, d3), d0, d1);
            let kr3: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 12));
            let wka3r: uint32x4_t = vaddq_u32(a3, kr3);
            let wkb3r: uint32x4_t = vaddq_u32(b3, kr3);
            let ta3r: uint32x4_t = a_abcd;
            let tb3r: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka3r);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb3r);
            a_efgh = vsha256h2q_u32(a_efgh, ta3r, wka3r);
            b_efgh = vsha256h2q_u32(b_efgh, tb3r, wkb3r);
            let wkc3r: uint32x4_t = vaddq_u32(c3, kr3);
            let wkd3r: uint32x4_t = vaddq_u32(d3, kr3);
            let tc3r: uint32x4_t = c_abcd;
            let td3r: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc3r);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd3r);
            c_efgh = vsha256h2q_u32(c_efgh, tc3r, wkc3r);
            d_efgh = vsha256h2q_u32(d_efgh, td3r, wkd3r);
            a3 = vsha256su1q_u32(vsha256su0q_u32(a3, a0), a1, a2);
            b3 = vsha256su1q_u32(vsha256su0q_u32(b3, b0), b1, b2);
            c3 = vsha256su1q_u32(vsha256su0q_u32(c3, c0), c1, c2);
            d3 = vsha256su1q_u32(vsha256su0q_u32(d3, d0), d1, d2);
            round_group += 16;
        }
        let k12: uint32x4_t = vld1q_u32(k_ptr.add(48));
        let wka12: uint32x4_t = vaddq_u32(a0, k12);
        let wkb12: uint32x4_t = vaddq_u32(b0, k12);
        let wkc12: uint32x4_t = vaddq_u32(c0, k12);
        let wkd12: uint32x4_t = vaddq_u32(d0, k12);
        let ta12: uint32x4_t = a_abcd;
        let tb12: uint32x4_t = b_abcd;
        let tc12: uint32x4_t = c_abcd;
        let td12: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka12);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb12);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc12);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd12);
        a_efgh = vsha256h2q_u32(a_efgh, ta12, wka12);
        b_efgh = vsha256h2q_u32(b_efgh, tb12, wkb12);
        c_efgh = vsha256h2q_u32(c_efgh, tc12, wkc12);
        d_efgh = vsha256h2q_u32(d_efgh, td12, wkd12);
        let k13: uint32x4_t = vld1q_u32(k_ptr.add(52));
        let wka13: uint32x4_t = vaddq_u32(a1, k13);
        let wkb13: uint32x4_t = vaddq_u32(b1, k13);
        let wkc13: uint32x4_t = vaddq_u32(c1, k13);
        let wkd13: uint32x4_t = vaddq_u32(d1, k13);
        let ta13: uint32x4_t = a_abcd;
        let tb13: uint32x4_t = b_abcd;
        let tc13: uint32x4_t = c_abcd;
        let td13: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka13);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb13);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc13);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd13);
        a_efgh = vsha256h2q_u32(a_efgh, ta13, wka13);
        b_efgh = vsha256h2q_u32(b_efgh, tb13, wkb13);
        c_efgh = vsha256h2q_u32(c_efgh, tc13, wkc13);
        d_efgh = vsha256h2q_u32(d_efgh, td13, wkd13);
        let k14: uint32x4_t = vld1q_u32(k_ptr.add(56));
        let wka14: uint32x4_t = vaddq_u32(a2, k14);
        let wkb14: uint32x4_t = vaddq_u32(b2, k14);
        let wkc14: uint32x4_t = vaddq_u32(c2, k14);
        let wkd14: uint32x4_t = vaddq_u32(d2, k14);
        let ta14: uint32x4_t = a_abcd;
        let tb14: uint32x4_t = b_abcd;
        let tc14: uint32x4_t = c_abcd;
        let td14: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka14);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb14);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc14);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd14);
        a_efgh = vsha256h2q_u32(a_efgh, ta14, wka14);
        b_efgh = vsha256h2q_u32(b_efgh, tb14, wkb14);
        c_efgh = vsha256h2q_u32(c_efgh, tc14, wkc14);
        d_efgh = vsha256h2q_u32(d_efgh, td14, wkd14);
        let k15: uint32x4_t = vld1q_u32(k_ptr.add(60));
        let wka15: uint32x4_t = vaddq_u32(a3, k15);
        let wkb15: uint32x4_t = vaddq_u32(b3, k15);
        let wkc15: uint32x4_t = vaddq_u32(c3, k15);
        let wkd15: uint32x4_t = vaddq_u32(d3, k15);
        let ta15: uint32x4_t = a_abcd;
        let tb15: uint32x4_t = b_abcd;
        let tc15: uint32x4_t = c_abcd;
        let td15: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka15);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb15);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc15);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd15);
        a_efgh = vsha256h2q_u32(a_efgh, ta15, wka15);
        b_efgh = vsha256h2q_u32(b_efgh, tb15, wkb15);
        c_efgh = vsha256h2q_u32(c_efgh, tc15, wkc15);
        d_efgh = vsha256h2q_u32(d_efgh, td15, wkd15);
        [
            (vaddq_u32(a_abcd, abcd_init), vaddq_u32(a_efgh, efgh_init)),
            (vaddq_u32(b_abcd, abcd_init), vaddq_u32(b_efgh, efgh_init)),
            (vaddq_u32(c_abcd, abcd_init), vaddq_u32(c_efgh, efgh_init)),
            (vaddq_u32(d_abcd, abcd_init), vaddq_u32(d_efgh, efgh_init)),
        ]
    }
}

/// Compresses four distinct SHA-256 states against a single shared 64-byte message block on ARMv8 SHA-2.
///
/// Computes the 64-round message schedule once instead of four times, cutting schedule instructions by 4x and
/// halving NEON register pressure whenever all four lanes share an identical block.
///
/// # Arguments
///
/// - `&mut [(uint32x4_t, uint32x4_t); 4]` - Four distinct active SHA-256 `(abcd, efgh)` states updated in place.
/// - `[uint32x4_t; 4]` - Shared 16-word message block `[w0, w1, w2, w3]`.
/// - `*const u32` - Pointer to `SHA256_K`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
unsafe fn sha256_block_quad_shared_msg_aarch64(
    states: &mut [(uint32x4_t, uint32x4_t); 4],
    words: [uint32x4_t; 4],
    k_ptr: *const u32,
) {
    let [mut w0, mut w1, mut w2, mut w3]: [uint32x4_t; 4] = words;
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `k_ptr` points to 64 `u32` constants.
    unsafe {
        let mut a_abcd: uint32x4_t = states[0].0;
        let mut a_efgh: uint32x4_t = states[0].1;
        let mut b_abcd: uint32x4_t = states[1].0;
        let mut b_efgh: uint32x4_t = states[1].1;
        let mut c_abcd: uint32x4_t = states[2].0;
        let mut c_efgh: uint32x4_t = states[2].1;
        let mut d_abcd: uint32x4_t = states[3].0;
        let mut d_efgh: uint32x4_t = states[3].1;
        let mut round_group: usize = 0;
        while round_group < 48 {
            let wk0: uint32x4_t = vaddq_u32(w0, vld1q_u32(k_ptr.add(round_group)));
            let ta0: uint32x4_t = a_abcd;
            let tb0: uint32x4_t = b_abcd;
            let tc0: uint32x4_t = c_abcd;
            let td0: uint32x4_t = d_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wk0);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wk0);
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wk0);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wk0);
            a_efgh = vsha256h2q_u32(a_efgh, ta0, wk0);
            b_efgh = vsha256h2q_u32(b_efgh, tb0, wk0);
            c_efgh = vsha256h2q_u32(c_efgh, tc0, wk0);
            d_efgh = vsha256h2q_u32(d_efgh, td0, wk0);
            w0 = vsha256su1q_u32(vsha256su0q_u32(w0, w1), w2, w3);
            let wk1: uint32x4_t = vaddq_u32(w1, vld1q_u32(k_ptr.add(round_group + 4)));
            let ta1: uint32x4_t = a_abcd;
            let tb1: uint32x4_t = b_abcd;
            let tc1: uint32x4_t = c_abcd;
            let td1: uint32x4_t = d_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wk1);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wk1);
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wk1);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wk1);
            a_efgh = vsha256h2q_u32(a_efgh, ta1, wk1);
            b_efgh = vsha256h2q_u32(b_efgh, tb1, wk1);
            c_efgh = vsha256h2q_u32(c_efgh, tc1, wk1);
            d_efgh = vsha256h2q_u32(d_efgh, td1, wk1);
            w1 = vsha256su1q_u32(vsha256su0q_u32(w1, w2), w3, w0);
            let wk2: uint32x4_t = vaddq_u32(w2, vld1q_u32(k_ptr.add(round_group + 8)));
            let ta2: uint32x4_t = a_abcd;
            let tb2: uint32x4_t = b_abcd;
            let tc2: uint32x4_t = c_abcd;
            let td2: uint32x4_t = d_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wk2);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wk2);
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wk2);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wk2);
            a_efgh = vsha256h2q_u32(a_efgh, ta2, wk2);
            b_efgh = vsha256h2q_u32(b_efgh, tb2, wk2);
            c_efgh = vsha256h2q_u32(c_efgh, tc2, wk2);
            d_efgh = vsha256h2q_u32(d_efgh, td2, wk2);
            w2 = vsha256su1q_u32(vsha256su0q_u32(w2, w3), w0, w1);
            let wk3: uint32x4_t = vaddq_u32(w3, vld1q_u32(k_ptr.add(round_group + 12)));
            let ta3: uint32x4_t = a_abcd;
            let tb3: uint32x4_t = b_abcd;
            let tc3: uint32x4_t = c_abcd;
            let td3: uint32x4_t = d_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wk3);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wk3);
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wk3);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wk3);
            a_efgh = vsha256h2q_u32(a_efgh, ta3, wk3);
            b_efgh = vsha256h2q_u32(b_efgh, tb3, wk3);
            c_efgh = vsha256h2q_u32(c_efgh, tc3, wk3);
            d_efgh = vsha256h2q_u32(d_efgh, td3, wk3);
            w3 = vsha256su1q_u32(vsha256su0q_u32(w3, w0), w1, w2);
            round_group += 16;
        }
        let wk12: uint32x4_t = vaddq_u32(w0, vld1q_u32(k_ptr.add(48)));
        let ta12: uint32x4_t = a_abcd;
        let tb12: uint32x4_t = b_abcd;
        let tc12: uint32x4_t = c_abcd;
        let td12: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wk12);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wk12);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wk12);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wk12);
        a_efgh = vsha256h2q_u32(a_efgh, ta12, wk12);
        b_efgh = vsha256h2q_u32(b_efgh, tb12, wk12);
        c_efgh = vsha256h2q_u32(c_efgh, tc12, wk12);
        d_efgh = vsha256h2q_u32(d_efgh, td12, wk12);
        let wk13: uint32x4_t = vaddq_u32(w1, vld1q_u32(k_ptr.add(52)));
        let ta13: uint32x4_t = a_abcd;
        let tb13: uint32x4_t = b_abcd;
        let tc13: uint32x4_t = c_abcd;
        let td13: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wk13);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wk13);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wk13);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wk13);
        a_efgh = vsha256h2q_u32(a_efgh, ta13, wk13);
        b_efgh = vsha256h2q_u32(b_efgh, tb13, wk13);
        c_efgh = vsha256h2q_u32(c_efgh, tc13, wk13);
        d_efgh = vsha256h2q_u32(d_efgh, td13, wk13);
        let wk14: uint32x4_t = vaddq_u32(w2, vld1q_u32(k_ptr.add(56)));
        let ta14: uint32x4_t = a_abcd;
        let tb14: uint32x4_t = b_abcd;
        let tc14: uint32x4_t = c_abcd;
        let td14: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wk14);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wk14);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wk14);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wk14);
        a_efgh = vsha256h2q_u32(a_efgh, ta14, wk14);
        b_efgh = vsha256h2q_u32(b_efgh, tb14, wk14);
        c_efgh = vsha256h2q_u32(c_efgh, tc14, wk14);
        d_efgh = vsha256h2q_u32(d_efgh, td14, wk14);
        let wk15: uint32x4_t = vaddq_u32(w3, vld1q_u32(k_ptr.add(60)));
        let ta15: uint32x4_t = a_abcd;
        let tb15: uint32x4_t = b_abcd;
        let tc15: uint32x4_t = c_abcd;
        let td15: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wk15);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wk15);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wk15);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wk15);
        a_efgh = vsha256h2q_u32(a_efgh, ta15, wk15);
        b_efgh = vsha256h2q_u32(b_efgh, tb15, wk15);
        c_efgh = vsha256h2q_u32(c_efgh, tc15, wk15);
        d_efgh = vsha256h2q_u32(d_efgh, td15, wk15);
        states[0].0 = vaddq_u32(a_abcd, states[0].0);
        states[0].1 = vaddq_u32(a_efgh, states[0].1);
        states[1].0 = vaddq_u32(b_abcd, states[1].0);
        states[1].1 = vaddq_u32(b_efgh, states[1].1);
        states[2].0 = vaddq_u32(c_abcd, states[2].0);
        states[2].1 = vaddq_u32(c_efgh, states[2].1);
        states[3].0 = vaddq_u32(d_abcd, states[3].0);
        states[3].1 = vaddq_u32(d_efgh, states[3].1);
    }
}

/// Compresses four independent 64-byte SHA-256 blocks with distinct states in 4-way interleaved ARMv8 SHA-2 pipelines.
///
/// # Arguments
///
/// - `&mut [(uint32x4_t, uint32x4_t); 4]` - Mutable per-stream `(abcd, efgh)` states updated in place.
/// - `[[uint32x4_t; 4]; 4]` - Four sets of big-endian message words `[m0, m1, m2, m3]`.
/// - `*const u32` - Pointer to `SHA256_K`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
unsafe fn sha256_block_quad_distinct_regs_aarch64(
    states: &mut [(uint32x4_t, uint32x4_t); 4],
    words: [[uint32x4_t; 4]; 4],
    k_ptr: *const u32,
) {
    let [
        [mut a0, mut a1, mut a2, mut a3],
        [mut b0, mut b1, mut b2, mut b3],
        [mut c0, mut c1, mut c2, mut c3],
        [mut d0, mut d1, mut d2, mut d3],
    ]: [[uint32x4_t; 4]; 4] = words;
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `k_ptr` points to 64 `u32` constants.
    unsafe {
        let mut a_abcd: uint32x4_t = states[0].0;
        let mut a_efgh: uint32x4_t = states[0].1;
        let mut b_abcd: uint32x4_t = states[1].0;
        let mut b_efgh: uint32x4_t = states[1].1;
        let mut c_abcd: uint32x4_t = states[2].0;
        let mut c_efgh: uint32x4_t = states[2].1;
        let mut d_abcd: uint32x4_t = states[3].0;
        let mut d_efgh: uint32x4_t = states[3].1;
        let mut round_group: usize = 0;
        while round_group < 48 {
            let k0: uint32x4_t = vld1q_u32(k_ptr.add(round_group));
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
            a0 = vsha256su1q_u32(vsha256su0q_u32(a0, a1), a2, a3);
            b0 = vsha256su1q_u32(vsha256su0q_u32(b0, b1), b2, b3);
            c0 = vsha256su1q_u32(vsha256su0q_u32(c0, c1), c2, c3);
            d0 = vsha256su1q_u32(vsha256su0q_u32(d0, d1), d2, d3);
            let k1: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 4));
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
            a1 = vsha256su1q_u32(vsha256su0q_u32(a1, a2), a3, a0);
            b1 = vsha256su1q_u32(vsha256su0q_u32(b1, b2), b3, b0);
            c1 = vsha256su1q_u32(vsha256su0q_u32(c1, c2), c3, c0);
            d1 = vsha256su1q_u32(vsha256su0q_u32(d1, d2), d3, d0);
            let k2: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 8));
            let wka2: uint32x4_t = vaddq_u32(a2, k2);
            let wkb2: uint32x4_t = vaddq_u32(b2, k2);
            let ta2: uint32x4_t = a_abcd;
            let tb2: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka2);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb2);
            a_efgh = vsha256h2q_u32(a_efgh, ta2, wka2);
            b_efgh = vsha256h2q_u32(b_efgh, tb2, wkb2);
            let wkc2: uint32x4_t = vaddq_u32(c2, k2);
            let wkd2: uint32x4_t = vaddq_u32(d2, k2);
            let tc2: uint32x4_t = c_abcd;
            let td2: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc2);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd2);
            c_efgh = vsha256h2q_u32(c_efgh, tc2, wkc2);
            d_efgh = vsha256h2q_u32(d_efgh, td2, wkd2);
            a2 = vsha256su1q_u32(vsha256su0q_u32(a2, a3), a0, a1);
            b2 = vsha256su1q_u32(vsha256su0q_u32(b2, b3), b0, b1);
            c2 = vsha256su1q_u32(vsha256su0q_u32(c2, c3), c0, c1);
            d2 = vsha256su1q_u32(vsha256su0q_u32(d2, d3), d0, d1);
            let k3: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 12));
            let wka3: uint32x4_t = vaddq_u32(a3, k3);
            let wkb3: uint32x4_t = vaddq_u32(b3, k3);
            let ta3: uint32x4_t = a_abcd;
            let tb3: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka3);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb3);
            a_efgh = vsha256h2q_u32(a_efgh, ta3, wka3);
            b_efgh = vsha256h2q_u32(b_efgh, tb3, wkb3);
            let wkc3: uint32x4_t = vaddq_u32(c3, k3);
            let wkd3: uint32x4_t = vaddq_u32(d3, k3);
            let tc3: uint32x4_t = c_abcd;
            let td3: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc3);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd3);
            c_efgh = vsha256h2q_u32(c_efgh, tc3, wkc3);
            d_efgh = vsha256h2q_u32(d_efgh, td3, wkd3);
            a3 = vsha256su1q_u32(vsha256su0q_u32(a3, a0), a1, a2);
            b3 = vsha256su1q_u32(vsha256su0q_u32(b3, b0), b1, b2);
            c3 = vsha256su1q_u32(vsha256su0q_u32(c3, c0), c1, c2);
            d3 = vsha256su1q_u32(vsha256su0q_u32(d3, d0), d1, d2);
            round_group += 16;
        }
        let k12: uint32x4_t = vld1q_u32(k_ptr.add(48));
        let wka12: uint32x4_t = vaddq_u32(a0, k12);
        let wkb12: uint32x4_t = vaddq_u32(b0, k12);
        let wkc12: uint32x4_t = vaddq_u32(c0, k12);
        let wkd12: uint32x4_t = vaddq_u32(d0, k12);
        let ta12: uint32x4_t = a_abcd;
        let tb12: uint32x4_t = b_abcd;
        let tc12: uint32x4_t = c_abcd;
        let td12: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka12);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb12);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc12);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd12);
        a_efgh = vsha256h2q_u32(a_efgh, ta12, wka12);
        b_efgh = vsha256h2q_u32(b_efgh, tb12, wkb12);
        c_efgh = vsha256h2q_u32(c_efgh, tc12, wkc12);
        d_efgh = vsha256h2q_u32(d_efgh, td12, wkd12);
        let k13: uint32x4_t = vld1q_u32(k_ptr.add(52));
        let wka13: uint32x4_t = vaddq_u32(a1, k13);
        let wkb13: uint32x4_t = vaddq_u32(b1, k13);
        let wkc13: uint32x4_t = vaddq_u32(c1, k13);
        let wkd13: uint32x4_t = vaddq_u32(d1, k13);
        let ta13: uint32x4_t = a_abcd;
        let tb13: uint32x4_t = b_abcd;
        let tc13: uint32x4_t = c_abcd;
        let td13: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka13);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb13);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc13);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd13);
        a_efgh = vsha256h2q_u32(a_efgh, ta13, wka13);
        b_efgh = vsha256h2q_u32(b_efgh, tb13, wkb13);
        c_efgh = vsha256h2q_u32(c_efgh, tc13, wkc13);
        d_efgh = vsha256h2q_u32(d_efgh, td13, wkd13);
        let k14: uint32x4_t = vld1q_u32(k_ptr.add(56));
        let wka14: uint32x4_t = vaddq_u32(a2, k14);
        let wkb14: uint32x4_t = vaddq_u32(b2, k14);
        let wkc14: uint32x4_t = vaddq_u32(c2, k14);
        let wkd14: uint32x4_t = vaddq_u32(d2, k14);
        let ta14: uint32x4_t = a_abcd;
        let tb14: uint32x4_t = b_abcd;
        let tc14: uint32x4_t = c_abcd;
        let td14: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka14);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb14);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc14);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd14);
        a_efgh = vsha256h2q_u32(a_efgh, ta14, wka14);
        b_efgh = vsha256h2q_u32(b_efgh, tb14, wkb14);
        c_efgh = vsha256h2q_u32(c_efgh, tc14, wkc14);
        d_efgh = vsha256h2q_u32(d_efgh, td14, wkd14);
        let k15: uint32x4_t = vld1q_u32(k_ptr.add(60));
        let wka15: uint32x4_t = vaddq_u32(a3, k15);
        let wkb15: uint32x4_t = vaddq_u32(b3, k15);
        let wkc15: uint32x4_t = vaddq_u32(c3, k15);
        let wkd15: uint32x4_t = vaddq_u32(d3, k15);
        let ta15: uint32x4_t = a_abcd;
        let tb15: uint32x4_t = b_abcd;
        let tc15: uint32x4_t = c_abcd;
        let td15: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka15);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb15);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc15);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd15);
        a_efgh = vsha256h2q_u32(a_efgh, ta15, wka15);
        b_efgh = vsha256h2q_u32(b_efgh, tb15, wkb15);
        c_efgh = vsha256h2q_u32(c_efgh, tc15, wkc15);
        d_efgh = vsha256h2q_u32(d_efgh, td15, wkd15);
        states[0] = (
            vaddq_u32(a_abcd, states[0].0),
            vaddq_u32(a_efgh, states[0].1),
        );
        states[1] = (
            vaddq_u32(b_abcd, states[1].0),
            vaddq_u32(b_efgh, states[1].1),
        );
        states[2] = (
            vaddq_u32(c_abcd, states[2].0),
            vaddq_u32(c_efgh, states[2].1),
        );
        states[3] = (
            vaddq_u32(d_abcd, states[3].0),
            vaddq_u32(d_efgh, states[3].1),
        );
    }
}

/// Loads one 64-byte big-endian block at `ptr` into four NEON `uint32x4_t` message word vectors.
///
/// # Arguments
///
/// - `*const u8` - Pointer to 64 readable bytes.
///
/// # Returns
///
/// - `[uint32x4_t; 4]` - Big-endian SHA-256 message words `[m0, m1, m2, m3]`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
unsafe fn sha256_load_words_aarch64(ptr: *const u8) -> [uint32x4_t; 4] {
    // SAFETY: Caller guarantees 64 readable bytes at `ptr`.
    unsafe {
        [
            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr))),
            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(16)))),
            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(32)))),
            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(48)))),
        ]
    }
}

/// Builds a 4-word big-endian NEON vector for a partial `0..=15`-byte SHA-256 tail chunk with `0x80` padding in registers.
///
/// # Arguments
///
/// - `*const u8` - Pointer to the start of the partial chunk (`rem` readable bytes).
/// - `usize` - Remaining byte count (`0..=15`).
///
/// # Returns
///
/// - `uint32x4_t` - Four big-endian 32-bit words holding the tail bytes followed by `0x80` and zero padding.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
unsafe fn sha256_pack_partial_16_aarch64(ptr: *const u8, rem: usize) -> uint32x4_t {
    let mut hi: u64 = 0;
    let mut lo: u64 = 0;
    // SAFETY: Caller guarantees `rem <= 15` readable bytes at `ptr`.
    unsafe {
        if rem >= 8 {
            hi = u64::from_be(read_unaligned(ptr.cast::<u64>()));
            let r2: usize = rem - 8;
            let mut idx: usize = 0;
            while idx < r2 {
                lo |= u64::from(*ptr.add(8 + idx)) << ((7 - idx) * 8);
                idx += 1;
            }
            lo |= 0x80u64 << ((7 - r2) * 8);
        } else {
            let mut idx: usize = 0;
            while idx < rem {
                hi |= u64::from(*ptr.add(idx)) << ((7 - idx) * 8);
                idx += 1;
            }
            hi |= 0x80u64 << ((7 - rem) * 8);
        }
        let mut v: uint32x4_t = vdupq_n_u32(0);
        v = vsetq_lane_u32((hi >> 32) as u32, v, 0);
        v = vsetq_lane_u32(hi as u32, v, 1);
        v = vsetq_lane_u32((lo >> 32) as u32, v, 2);
        vsetq_lane_u32(lo as u32, v, 3)
    }
}

/// Loads the trailing 32 bytes (`w2`, `w3`) of a 64-byte SHA-256 block into two big-endian NEON vectors.
///
/// # Arguments
///
/// - `*const u8` - Pointer to the start of the 64-byte block (reads bytes `32..64`).
///
/// # Returns
///
/// - `[uint32x4_t; 2]` - Big-endian SHA-256 message words `[m2, m3]`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
pub(crate) unsafe fn sha256_load_words_23_aarch64(ptr: *const u8) -> [uint32x4_t; 2] {
    // SAFETY: Caller guarantees 64 readable bytes at `ptr`.
    unsafe {
        [
            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(32)))),
            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(48)))),
        ]
    }
}

/// Loads the final 16 bytes (`w3`) of a 64-byte SHA-256 block into a big-endian NEON vector.
///
/// # Arguments
///
/// - `*const u8` - Pointer to the start of the 64-byte block (reads bytes `48..64`).
///
/// # Returns
///
/// - `uint32x4_t` - Big-endian SHA-256 message word `m3`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
pub(crate) unsafe fn sha256_load_word_3_aarch64(ptr: *const u8) -> uint32x4_t {
    // SAFETY: Caller guarantees 64 readable bytes at `ptr`.
    unsafe { vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(48)))) }
}

/// Packs `rem` (`0..=15`) trailing bytes plus `0x80` padding into a big-endian `uint32x4_t` using a single 16-byte load from the slice end and `vqtbl1q_u8`.
///
/// # Arguments
///
/// - `*const u8` - Pointer to the final 16 readable bytes of the slice (`tail.as_ptr().add(tail.len() - 16)`).
/// - `usize` - Number of trailing bytes to keep (`0..=15`).
///
/// # Returns
///
/// - `uint32x4_t` - Big-endian 4-word SHA-256 vector with `0x80` appended at byte `rem` and trailing zeros.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
unsafe fn sha256_pack_tail_from_last16_aarch64(last16_ptr: *const u8, rem: usize) -> uint32x4_t {
    // SAFETY: Caller guarantees 16 readable bytes at `last16_ptr` and `rem < 16`.
    unsafe {
        let raw: uint8x16_t = vld1q_u8(last16_ptr);
        let shuf: uint8x16_t = vld1q_u8(SHA256_TAIL_SHUF_16.get_unchecked(rem).as_ptr());
        let pad: uint8x16_t = vld1q_u8(SHA256_TAIL_PAD80_16.get_unchecked(rem).as_ptr());
        vreinterpretq_u32_u8(vorrq_u8(vqtbl1q_u8(raw, shuf), pad))
    }
}

/// Packs a `< 16`-byte SHA-256 tail and bit length into `[w0, w3]` for [`sha256_block_quad_short16_aarch64`].
///
/// # Arguments
///
/// - `&[u8]` - Tail bytes (`len < 16`).
/// - `u64` - Total SHA-256 message bit length.
///
/// # Returns
///
/// - `[uint32x4_t; 2]` - `[w0, w3]` big-endian message words (with implicit `w1 = w2 = 0`).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
pub(crate) unsafe fn sha256_load_padded_short16_aarch64(tail: &[u8], bits: u64) -> [uint32x4_t; 2] {
    // SAFETY: Caller guarantees `tail.len() < 16` and NEON is baseline on little-endian aarch64.
    unsafe {
        let w0: uint32x4_t = sha256_pack_partial_16_aarch64(tail.as_ptr(), tail.len());
        let w3: uint32x4_t =
            vreinterpretq_u32_u64(vsetq_lane_u64(bits.rotate_left(32), vdupq_n_u64(0), 1));
        [w0, w3]
    }
}

/// Packs a `< 32`-byte SHA-256 tail and bit length into `[w0, w1, w3]` for [`sha256_block_quad_short32_aarch64`].
///
/// # Arguments
///
/// - `&[u8]` - Tail bytes (`len < 32`).
/// - `u64` - Total SHA-256 message bit length.
///
/// # Returns
///
/// - `[uint32x4_t; 3]` - `[w0, w1, w3]` big-endian message words (with implicit `w2 = 0`).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
pub(crate) unsafe fn sha256_load_padded_short32_aarch64(tail: &[u8], bits: u64) -> [uint32x4_t; 3] {
    let len: usize = tail.len();
    let ptr: *const u8 = tail.as_ptr();
    // SAFETY: Caller guarantees `len < 32` and NEON is baseline on little-endian aarch64.
    unsafe {
        let zero64: uint64x2_t = vdupq_n_u64(0);
        let w3: uint32x4_t = vreinterpretq_u32_u64(vsetq_lane_u64(bits.rotate_left(32), zero64, 1));
        if len >= 16 {
            let w0: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr)));
            let w1: uint32x4_t = sha256_pack_tail_from_last16_aarch64(ptr.add(len - 16), len - 16);
            [w0, w1, w3]
        } else {
            let w0: uint32x4_t = sha256_pack_partial_16_aarch64(ptr, len);
            [w0, vreinterpretq_u32_u64(zero64), w3]
        }
    }
}

/// Loads a short (`< 56` byte) SHA-256 tail directly into four big-endian `uint32x4_t` message vectors without stack store-forwarding stalls.
///
/// # Arguments
///
/// - `&[u8]` - Tail bytes (`len < 56`).
/// - `u64` - Total SHA-256 message bit length.
///
/// # Returns
///
/// - `[uint32x4_t; 4]` - Complete padded 16-word SHA-256 block.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
unsafe fn sha256_load_padded_short_aarch64(tail: &[u8], bits: u64) -> [uint32x4_t; 4] {
    let len: usize = tail.len();
    let ptr: *const u8 = tail.as_ptr();
    // SAFETY: Caller guarantees `len < 56` and NEON is baseline on little-endian aarch64.
    unsafe {
        let zero64: uint64x2_t = vdupq_n_u64(0);
        let w3_len: uint32x4_t =
            vreinterpretq_u32_u64(vsetq_lane_u64(bits.rotate_left(32), zero64, 1));
        if len >= 48 {
            let w0: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr)));
            let w1: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(16))));
            let w2: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(32))));
            let w3_hi: uint32x4_t =
                sha256_pack_tail_from_last16_aarch64(ptr.add(len - 16), len - 48);
            let w3: uint32x4_t = vorrq_u32(w3_hi, w3_len);
            [w0, w1, w2, w3]
        } else if len >= 32 {
            let w0: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr)));
            let w1: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(16))));
            let w2: uint32x4_t = sha256_pack_tail_from_last16_aarch64(ptr.add(len - 16), len - 32);
            [w0, w1, w2, w3_len]
        } else if len >= 16 {
            let w0: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr)));
            let w1: uint32x4_t = sha256_pack_tail_from_last16_aarch64(ptr.add(len - 16), len - 16);
            [w0, w1, vreinterpretq_u32_u64(zero64), w3_len]
        } else {
            let w0: uint32x4_t = sha256_pack_partial_16_aarch64(ptr, len);
            let zero: uint32x4_t = vreinterpretq_u32_u64(zero64);
            [w0, zero, zero, w3_len]
        }
    }
}

/// Finalizes four in-flight ARMv8 SHA-2 states with their remaining tail slices using `short16`, `short32`, `<56`, or multi-block absorption.
///
/// # Arguments
///
/// - `&mut [(uint32x4_t, uint32x4_t); 4]` - Four active `(abcd, efgh)` SHA-256 states after `common` full blocks.
/// - `usize` - Number of 64-byte full blocks already absorbed across all four lanes.
/// - `usize` - Maximum number of 64-byte full blocks across the four lanes.
/// - `[&[u8]; 4]` - Per-lane remainder slices after their full blocks.
/// - `[&[u8]; 4]` - Full per-lane tail slices starting at `prefix_bytes`.
/// - `[u64; 4]` - Total SHA-256 bit lengths for the four messages.
/// - `*const u32` - Pointer to `SHA256_K`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
unsafe fn sha256_finalize_quad_tails_aarch64(
    st: &mut [(uint32x4_t, uint32x4_t); 4],
    common: usize,
    max_chunks: usize,
    rems: [&[u8]; 4],
    messages: [&[u8]; 4],
    bits: [u64; 4],
    k_ptr: *const u32,
) {
    let [r0, r1, r2, r3]: [&[u8]; 4] = rems;
    let max_rem: usize = r0.len().max(r1.len()).max(r2.len().max(r3.len()));
    // SAFETY: Caller guarantees ARMv8 `sha2` support and valid tail slices.
    unsafe {
        if max_chunks == common && max_rem < 56 {
            if max_rem < 16 {
                sha256_block_quad_short16_aarch64(
                    st,
                    [
                        sha256_load_padded_short16_aarch64(r0, bits[0]),
                        sha256_load_padded_short16_aarch64(r1, bits[1]),
                        sha256_load_padded_short16_aarch64(r2, bits[2]),
                        sha256_load_padded_short16_aarch64(r3, bits[3]),
                    ],
                    k_ptr,
                );
            } else if max_rem < 32 {
                let r0_len: usize = r0.len();
                if r0_len >= 16
                    && ((r0_len ^ r1.len()) | (r1.len() ^ r2.len()) | (r2.len() ^ r3.len())) == 0
                {
                    let rem_b: usize = r0_len - 16;
                    let shuf: uint8x16_t =
                        vld1q_u8(SHA256_TAIL_SHUF_16.get_unchecked(rem_b).as_ptr());
                    let pad: uint8x16_t =
                        vld1q_u8(SHA256_TAIL_PAD80_16.get_unchecked(rem_b).as_ptr());
                    let zero64: uint64x2_t = vdupq_n_u64(0);
                    let w3_len: uint32x4_t =
                        vreinterpretq_u32_u64(vsetq_lane_u64(bits[0].rotate_left(32), zero64, 1));
                    let p0: *const u8 = r0.as_ptr();
                    let p1: *const u8 = r1.as_ptr();
                    let p2: *const u8 = r2.as_ptr();
                    let p3: *const u8 = r3.as_ptr();
                    sha256_block_quad_short32_aarch64(
                        st,
                        [
                            [
                                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p0))),
                                vreinterpretq_u32_u8(vorrq_u8(
                                    vqtbl1q_u8(vld1q_u8(p0.add(rem_b)), shuf),
                                    pad,
                                )),
                                w3_len,
                            ],
                            [
                                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p1))),
                                vreinterpretq_u32_u8(vorrq_u8(
                                    vqtbl1q_u8(vld1q_u8(p1.add(rem_b)), shuf),
                                    pad,
                                )),
                                w3_len,
                            ],
                            [
                                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p2))),
                                vreinterpretq_u32_u8(vorrq_u8(
                                    vqtbl1q_u8(vld1q_u8(p2.add(rem_b)), shuf),
                                    pad,
                                )),
                                w3_len,
                            ],
                            [
                                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p3))),
                                vreinterpretq_u32_u8(vorrq_u8(
                                    vqtbl1q_u8(vld1q_u8(p3.add(rem_b)), shuf),
                                    pad,
                                )),
                                w3_len,
                            ],
                        ],
                        k_ptr,
                    );
                } else {
                    sha256_block_quad_short32_aarch64(
                        st,
                        [
                            sha256_load_padded_short32_aarch64(r0, bits[0]),
                            sha256_load_padded_short32_aarch64(r1, bits[1]),
                            sha256_load_padded_short32_aarch64(r2, bits[2]),
                            sha256_load_padded_short32_aarch64(r3, bits[3]),
                        ],
                        k_ptr,
                    );
                }
            } else {
                sha256_block_quad_distinct_regs_aarch64(
                    st,
                    [
                        sha256_load_padded_short_aarch64(r0, bits[0]),
                        sha256_load_padded_short_aarch64(r1, bits[1]),
                        sha256_load_padded_short_aarch64(r2, bits[2]),
                        sha256_load_padded_short_aarch64(r3, bits[3]),
                    ],
                    k_ptr,
                );
            }
        } else {
            let tail_off: usize = common * SHA256_BLOCK_LEN;
            let mut lane: usize = 0;
            while lane < 4 {
                st[lane] = sha256_absorb_tail_aarch64(
                    st[lane].0,
                    st[lane].1,
                    bits[lane],
                    &messages[lane][tail_off..],
                    k_ptr,
                );
                lane += 1;
            }
        }
    }
}

/// Verifies four 43-byte Base64URL HS256 signatures in parallel starting from a pre-compressed prefix midstate via 4-way ARMv8 SHA-2.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate after `ipad` and `prefix_bytes`.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `usize` - Number of shared prefix bytes already absorbed into `inner_state` (multiple of 64).
/// - `[&[u8]; 4]` - Four remaining signing input tails after `prefix_bytes`.
/// - `[&[u8; HS256_SIGNATURE_B64_LEN]; 4]` - Four candidate 43-byte Base64URL signatures.
///
/// # Returns
///
/// - `[bool; 4]` - Per-token constant-time signature verification flags.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[inline]
unsafe fn hmac_sha256_verify_b64_batch_4_prefixed_aarch64(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    prefix_bytes: usize,
    messages: [&[u8]; 4],
    sigs: [&[u8; HS256_SIGNATURE_B64_LEN]; 4],
) -> [bool; 4] {
    // SAFETY: Caller guarantees ARMv8 `sha2` support; midstates hold 8 words and signatures hold 43 bytes.
    unsafe {
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let in_abcd: uint32x4_t = vld1q_u32(inner_state.as_ptr());
        let in_efgh: uint32x4_t = vld1q_u32(inner_state.as_ptr().add(4));
        let base_bytes: usize = SHA256_BLOCK_LEN + prefix_bytes;
        let bits: [u64; 4] = [
            ((base_bytes + messages[0].len()) as u64).wrapping_mul(8),
            ((base_bytes + messages[1].len()) as u64).wrapping_mul(8),
            ((base_bytes + messages[2].len()) as u64).wrapping_mul(8),
            ((base_bytes + messages[3].len()) as u64).wrapping_mul(8),
        ];
        let max_len: usize = messages[0]
            .len()
            .max(messages[1].len())
            .max(messages[2].len())
            .max(messages[3].len());
        let mut states: [(uint32x4_t, uint32x4_t); 4] = if max_len < 56 {
            sha256_block_quad_shared_regs_aarch64(
                (in_abcd, in_efgh),
                [
                    sha256_load_padded_short_aarch64(messages[0], bits[0]),
                    sha256_load_padded_short_aarch64(messages[1], bits[1]),
                    sha256_load_padded_short_aarch64(messages[2], bits[2]),
                    sha256_load_padded_short_aarch64(messages[3], bits[3]),
                ],
                k_ptr,
            )
        } else {
            let (c0, r0): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
                messages[0].as_chunks::<SHA256_BLOCK_LEN>();
            let (c1, r1): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
                messages[1].as_chunks::<SHA256_BLOCK_LEN>();
            let (c2, r2): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
                messages[2].as_chunks::<SHA256_BLOCK_LEN>();
            let (c3, r3): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
                messages[3].as_chunks::<SHA256_BLOCK_LEN>();
            let common: usize = c0.len().min(c1.len()).min(c2.len()).min(c3.len());
            let mut st: [(uint32x4_t, uint32x4_t); 4] = if common > 0 {
                let mut s: [(uint32x4_t, uint32x4_t); 4] = sha256_block_quad_shared_regs_aarch64(
                    (in_abcd, in_efgh),
                    [
                        sha256_load_words_aarch64(c0[0].as_ptr()),
                        sha256_load_words_aarch64(c1[0].as_ptr()),
                        sha256_load_words_aarch64(c2[0].as_ptr()),
                        sha256_load_words_aarch64(c3[0].as_ptr()),
                    ],
                    k_ptr,
                );
                let mut idx: usize = 1;
                while idx < common {
                    let p0: *const u8 = c0[idx].as_ptr();
                    let p1: *const u8 = c1[idx].as_ptr();
                    let p2: *const u8 = c2[idx].as_ptr();
                    let p3: *const u8 = c3[idx].as_ptr();
                    if eq_64_bytes(p0, p1) & eq_64_bytes(p0, p2) & eq_64_bytes(p0, p3) {
                        sha256_block_quad_shared_msg_aarch64(
                            &mut s,
                            sha256_load_words_aarch64(p0),
                            k_ptr,
                        );
                    } else {
                        sha256_block_quad_distinct_regs_aarch64(
                            &mut s,
                            [
                                sha256_load_words_aarch64(p0),
                                sha256_load_words_aarch64(p1),
                                sha256_load_words_aarch64(p2),
                                sha256_load_words_aarch64(p3),
                            ],
                            k_ptr,
                        );
                    }
                    idx += 1;
                }
                s
            } else {
                [(in_abcd, in_efgh); 4]
            };
            let max_chunks: usize = c0.len().max(c1.len()).max(c2.len().max(c3.len()));
            sha256_finalize_quad_tails_aarch64(
                &mut st,
                common,
                max_chunks,
                [r0, r1, r2, r3],
                messages,
                bits,
                k_ptr,
            );
            st
        };
        let out_abcd: uint32x4_t = vld1q_u32(outer_state.as_ptr());
        let out_efgh: uint32x4_t = vld1q_u32(outer_state.as_ptr().add(4));
        let finals: [(uint32x4_t, uint32x4_t); 4] =
            sha256_block_quad_outer_aarch64((out_abcd, out_efgh), states, k_ptr);
        let _: &mut [(uint32x4_t, uint32x4_t); 4] = &mut states;
        b64url_verify_sig_quad_regs_aarch64(finals, sigs)
    }
}

/// Absorbs four signing tails sharing an extra 32-byte block-1 prefix (`w0`, `w1`) into four inner SHA-256 digests on ARMv8 SHA-2.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate after `ipad` and `prefix_bytes`.
/// - `Sha256W01Pre` - Precomputed round-8 state for the shared 32-byte block-1 prefix.
/// - `usize` - Number of shared prefix bytes already absorbed into `inner_state` (multiple of 64).
/// - `[&[u8]; 4]` - Four remaining signing input tails after `prefix_bytes` (each `>= 64` bytes sharing `0..32`).
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `[(uint32x4_t, uint32x4_t); 4]` - Four finalized inner SHA-256 digests.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
unsafe fn sha256_absorb_quad_prefixed_w01_aarch64(
    inner_state: &[u32; 8],
    pre: Sha256W01Pre,
    prefix_bytes: usize,
    messages: [&[u8]; 4],
    k_ptr: *const u32,
) -> [(uint32x4_t, uint32x4_t); 4] {
    // SAFETY: Caller guarantees ARMv8 `sha2` support and all four tails are `>= 64` bytes sharing `0..32`.
    unsafe {
        let in_abcd: uint32x4_t = vld1q_u32(inner_state.as_ptr());
        let in_efgh: uint32x4_t = vld1q_u32(inner_state.as_ptr().add(4));
        let base_bytes: usize = SHA256_BLOCK_LEN + prefix_bytes;
        let bits: [u64; 4] = [
            ((base_bytes + messages[0].len()) as u64).wrapping_mul(8),
            ((base_bytes + messages[1].len()) as u64).wrapping_mul(8),
            ((base_bytes + messages[2].len()) as u64).wrapping_mul(8),
            ((base_bytes + messages[3].len()) as u64).wrapping_mul(8),
        ];
        let (c0, r0): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            messages[0].as_chunks::<SHA256_BLOCK_LEN>();
        let (c1, r1): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            messages[1].as_chunks::<SHA256_BLOCK_LEN>();
        let (c2, r2): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            messages[2].as_chunks::<SHA256_BLOCK_LEN>();
        let (c3, r3): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            messages[3].as_chunks::<SHA256_BLOCK_LEN>();
        let common: usize = c0.len().min(c1.len()).min(c2.len().min(c3.len()));
        let mut st: [(uint32x4_t, uint32x4_t); 4] = sha256_block_quad_shared_w01_aarch64(
            (in_abcd, in_efgh),
            pre,
            [
                sha256_load_words_23_aarch64(c0[0].as_ptr()),
                sha256_load_words_23_aarch64(c1[0].as_ptr()),
                sha256_load_words_23_aarch64(c2[0].as_ptr()),
                sha256_load_words_23_aarch64(c3[0].as_ptr()),
            ],
            k_ptr,
        );
        let mut idx: usize = 1;
        while idx < common {
            let p0: *const u8 = c0[idx].as_ptr();
            let p1: *const u8 = c1[idx].as_ptr();
            let p2: *const u8 = c2[idx].as_ptr();
            let p3: *const u8 = c3[idx].as_ptr();
            if eq_64_bytes(p0, p1) & eq_64_bytes(p0, p2) & eq_64_bytes(p0, p3) {
                sha256_block_quad_shared_msg_aarch64(&mut st, sha256_load_words_aarch64(p0), k_ptr);
            } else {
                sha256_block_quad_distinct_regs_aarch64(
                    &mut st,
                    [
                        sha256_load_words_aarch64(p0),
                        sha256_load_words_aarch64(p1),
                        sha256_load_words_aarch64(p2),
                        sha256_load_words_aarch64(p3),
                    ],
                    k_ptr,
                );
            }
            idx += 1;
        }
        let max_chunks: usize = c0.len().max(c1.len()).max(c2.len().max(c3.len()));
        sha256_finalize_quad_tails_aarch64(
            &mut st,
            common,
            max_chunks,
            [r0, r1, r2, r3],
            messages,
            bits,
            k_ptr,
        );
        st
    }
}

/// Absorbs four inner HMAC-SHA256 tails sharing a 48-byte prefix (`w0`, `w1`, `w2`) in block 1 using ARMv8 SHA-2.
///
/// # Arguments
///
/// - `(uint32x4_t, uint32x4_t)` - Preloaded inner midstate `(in_abcd, in_efgh)` after `ipad` and `prefix_bytes`.
/// - `Sha256W012Pre` - Precomputed round-12 state for the shared 48-byte block-1 prefix.
/// - `usize` - Number of shared prefix bytes already absorbed into `inner_state` (multiple of 64).
/// - `[&[u8]; 4]` - Four remaining signing input tails after `prefix_bytes` (each `>= 64` bytes sharing `0..48`).
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `[(uint32x4_t, uint32x4_t); 4]` - Four finalized inner SHA-256 digests.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn sha256_absorb_quad_prefixed_w012_regs_aarch64(
    in_state: (uint32x4_t, uint32x4_t),
    pre: Sha256W012Pre,
    prefix_bytes: usize,
    messages: [&[u8]; 4],
    k_ptr: *const u32,
) -> [(uint32x4_t, uint32x4_t); 4] {
    // SAFETY: Caller guarantees ARMv8 `sha2` support and all four tails are `>= 64` bytes sharing `0..48`.
    unsafe {
        let base_bytes: usize = SHA256_BLOCK_LEN + prefix_bytes;
        let bits: [u64; 4] = [
            ((base_bytes + messages[0].len()) as u64).wrapping_mul(8),
            ((base_bytes + messages[1].len()) as u64).wrapping_mul(8),
            ((base_bytes + messages[2].len()) as u64).wrapping_mul(8),
            ((base_bytes + messages[3].len()) as u64).wrapping_mul(8),
        ];
        let (c0, r0): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            messages[0].as_chunks::<SHA256_BLOCK_LEN>();
        let (c1, r1): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            messages[1].as_chunks::<SHA256_BLOCK_LEN>();
        let (c2, r2): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            messages[2].as_chunks::<SHA256_BLOCK_LEN>();
        let (c3, r3): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            messages[3].as_chunks::<SHA256_BLOCK_LEN>();
        let common: usize = c0.len().min(c1.len()).min(c2.len().min(c3.len()));
        let mut st: [(uint32x4_t, uint32x4_t); 4] = sha256_block_quad_shared_w012_aarch64(
            in_state,
            pre,
            [
                sha256_load_word_3_aarch64(c0[0].as_ptr()),
                sha256_load_word_3_aarch64(c1[0].as_ptr()),
                sha256_load_word_3_aarch64(c2[0].as_ptr()),
                sha256_load_word_3_aarch64(c3[0].as_ptr()),
            ],
            k_ptr,
        );
        let mut idx: usize = 1;
        while idx < common {
            let p0: *const u8 = c0[idx].as_ptr();
            let p1: *const u8 = c1[idx].as_ptr();
            let p2: *const u8 = c2[idx].as_ptr();
            let p3: *const u8 = c3[idx].as_ptr();
            if eq_64_bytes(p0, p1) & eq_64_bytes(p0, p2) & eq_64_bytes(p0, p3) {
                sha256_block_quad_shared_msg_aarch64(&mut st, sha256_load_words_aarch64(p0), k_ptr);
            } else {
                sha256_block_quad_distinct_regs_aarch64(
                    &mut st,
                    [
                        sha256_load_words_aarch64(p0),
                        sha256_load_words_aarch64(p1),
                        sha256_load_words_aarch64(p2),
                        sha256_load_words_aarch64(p3),
                    ],
                    k_ptr,
                );
            }
            idx += 1;
        }
        let max_chunks: usize = c0.len().max(c1.len()).max(c2.len().max(c3.len()));
        sha256_finalize_quad_tails_aarch64(
            &mut st,
            common,
            max_chunks,
            [r0, r1, r2, r3],
            messages,
            bits,
            k_ptr,
        );
        st
    }
}

/// Verifies four 43-byte Base64URL HS256 signatures sharing an extra 48-byte prefix (`w0`, `w1`, `w2`) in block 1 via ARMv8 SHA-2.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate after `ipad` and `prefix_bytes`.
/// - `Sha256W012Pre` - Precomputed round-12 state for the shared 48-byte block-1 prefix.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `usize` - Number of shared prefix bytes already absorbed into `inner_state` (multiple of 64).
/// - `[&[u8]; 4]` - Four remaining signing input tails after `prefix_bytes` (each `>= 64` bytes sharing `0..48`).
/// - `[&[u8; HS256_SIGNATURE_B64_LEN]; 4]` - Four candidate 43-byte Base64URL signatures.
///
/// # Returns
///
/// - `[bool; 4]` - Per-token constant-time signature verification flags.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[inline(never)]
pub(crate) unsafe fn hmac_sha256_verify_b64_batch_4_prefixed_w012_aarch64(
    inner_state: &[u32; 8],
    pre: Sha256W012Pre,
    outer_state: &[u32; 8],
    prefix_bytes: usize,
    messages: [&[u8]; 4],
    sigs: [&[u8; HS256_SIGNATURE_B64_LEN]; 4],
) -> [bool; 4] {
    // SAFETY: Caller guarantees ARMv8 `sha2` support; all four tails are `>= 64` bytes sharing `0..48`.
    unsafe {
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let in_abcd: uint32x4_t = vld1q_u32(inner_state.as_ptr());
        let in_efgh: uint32x4_t = vld1q_u32(inner_state.as_ptr().add(4));
        let st: [(uint32x4_t, uint32x4_t); 4] = sha256_absorb_quad_prefixed_w012_regs_aarch64(
            (in_abcd, in_efgh),
            pre,
            prefix_bytes,
            messages,
            k_ptr,
        );
        let out_abcd: uint32x4_t = vld1q_u32(outer_state.as_ptr());
        let out_efgh: uint32x4_t = vld1q_u32(outer_state.as_ptr().add(4));
        let finals: [(uint32x4_t, uint32x4_t); 4] =
            sha256_block_quad_outer_aarch64((out_abcd, out_efgh), st, k_ptr);
        b64url_verify_sig_quad_regs_aarch64(finals, sigs)
    }
}

/// Cold out-of-line wrapper for `sha256_block_quad_shared_w0_aarch64` keeping hot uniform `w01` loops compact in I-cache and register pressure.
///
/// # Arguments
///
/// - `(uint32x4_t, uint32x4_t)` - Inner SHA-256 midstate `(abcd, efgh)`.
/// - `Sha256W0Pre` - Precomputed round-4 state for shared word `w0`.
/// - `[[uint32x4_t; 3]; 4]` - Four distinct `(w1, w2, w3)` message word triples.
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `[(uint32x4_t, uint32x4_t); 4]` - Four inner SHA-256 digests.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[cold]
#[inline(never)]
unsafe fn sha256_block_quad_shared_w0_cold_aarch64(
    init: (uint32x4_t, uint32x4_t),
    pre: Sha256W0Pre,
    w123: [[uint32x4_t; 3]; 4],
    k_ptr: *const u32,
) -> [(uint32x4_t, uint32x4_t); 4] {
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `k_ptr` points to 64 `u32` constants.
    unsafe { sha256_block_quad_shared_w0_aarch64(init, pre, w123, k_ptr) }
}

/// Verifies four 43-byte Base64URL HS256 signatures sharing an extra 32-byte prefix (`w0`, `w1`) in block 1 via ARMv8 SHA-2.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate after `ipad` and `prefix_bytes`.
/// - `Sha256W01Pre` - Precomputed round-8 state for the shared 32-byte block-1 prefix.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `usize` - Number of shared prefix bytes already absorbed into `inner_state` (multiple of 64).
/// - `[&[u8]; 4]` - Four remaining signing input tails after `prefix_bytes` (each sharing bytes `0..32`).
/// - `[&[u8; HS256_SIGNATURE_B64_LEN]; 4]` - Four candidate 43-byte Base64URL signatures.
///
/// # Returns
///
/// - `[bool; 4]` - Per-token constant-time signature verification flags.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[inline(never)]
pub(crate) unsafe fn hmac_sha256_verify_b64_batch_4_prefixed_w01_aarch64(
    inner_state: &[u32; 8],
    pre: Sha256W01Pre,
    outer_state: &[u32; 8],
    prefix_bytes: usize,
    messages: [&[u8]; 4],
    sigs: [&[u8; HS256_SIGNATURE_B64_LEN]; 4],
) -> [bool; 4] {
    // SAFETY: Caller guarantees ARMv8 `sha2` support; all four tails are `>= 64` bytes sharing `0..32`.
    unsafe {
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let st: [(uint32x4_t, uint32x4_t); 4] = sha256_absorb_quad_prefixed_w01_aarch64(
            inner_state,
            pre,
            prefix_bytes,
            messages,
            k_ptr,
        );
        let out_abcd: uint32x4_t = vld1q_u32(outer_state.as_ptr());
        let out_efgh: uint32x4_t = vld1q_u32(outer_state.as_ptr().add(4));
        let finals: [(uint32x4_t, uint32x4_t); 4] =
            sha256_block_quad_outer_aarch64((out_abcd, out_efgh), st, k_ptr);
        b64url_verify_sig_quad_regs_aarch64(finals, sigs)
    }
}

/// Verifies four independent 43-byte Base64URL HS256 signatures in parallel via 4-way interleaved ARMv8 SHA-2 pipelines.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `[&[u8]; 4]` - Four signing inputs (`header_b64.payload_b64`).
/// - `[&[u8; HS256_SIGNATURE_B64_LEN]; 4]` - Four candidate 43-byte Base64URL signatures.
///
/// # Returns
///
/// - `[bool; 4]` - Per-token constant-time signature verification flags.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[inline]
unsafe fn hmac_sha256_verify_b64_batch_4_aarch64(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    messages: [&[u8]; 4],
    sigs: [&[u8; HS256_SIGNATURE_B64_LEN]; 4],
) -> [bool; 4] {
    // SAFETY: Caller guarantees ARMv8 `sha2` support; delegates with `prefix_bytes = 0`.
    unsafe {
        hmac_sha256_verify_b64_batch_4_prefixed_aarch64(inner_state, outer_state, 0, messages, sigs)
    }
}

/// Computes precomputed HMAC-SHA256 inner and outer midstates via dual-stream ARMv8 SHA-2.
///
/// # Arguments
///
/// - `&[u8; SHA256_BLOCK_LEN]` - Normalized 64-byte HMAC key block.
///
/// # Returns
///
/// - `([u32; 8], [u32; 8])` - Precomputed `(inner_state, outer_state)` midstates.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
unsafe fn hmac_midstate_dual_aarch64(block: &[u8; SHA256_BLOCK_LEN]) -> ([u32; 8], [u32; 8]) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `block` holds 64 bytes.
    unsafe {
        let iv_abcd: uint32x4_t = vld1q_u32(SHA256_INIT_STATE.as_ptr());
        let iv_efgh: uint32x4_t = vld1q_u32(SHA256_INIT_STATE.as_ptr().add(4));
        let ptr: *const u8 = block.as_ptr();
        let k0: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr)));
        let k1: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(16))));
        let k2: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(32))));
        let k3: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(48))));
        let ipad_word: uint32x4_t = vdupq_n_u32(u32::from_ne_bytes([HMAC_IPAD_BYTE; 4]));
        let opad_word: uint32x4_t = vdupq_n_u32(u32::from_ne_bytes([HMAC_OPAD_BYTE; 4]));
        let ((in_abcd, in_efgh), (out_abcd, out_efgh)): (
            (uint32x4_t, uint32x4_t),
            (uint32x4_t, uint32x4_t),
        ) = sha256_block_dual_regs_aarch64(
            (iv_abcd, iv_efgh),
            [
                veorq_u32(k0, ipad_word),
                veorq_u32(k1, ipad_word),
                veorq_u32(k2, ipad_word),
                veorq_u32(k3, ipad_word),
            ],
            [
                veorq_u32(k0, opad_word),
                veorq_u32(k1, opad_word),
                veorq_u32(k2, opad_word),
                veorq_u32(k3, opad_word),
            ],
            SHA256_K.as_ptr(),
        );
        let mut inner_state: [u32; 8] = [0u32; 8];
        let mut outer_state: [u32; 8] = [0u32; 8];
        vst1q_u32(inner_state.as_mut_ptr(), in_abcd);
        vst1q_u32(inner_state.as_mut_ptr().add(4), in_efgh);
        vst1q_u32(outer_state.as_mut_ptr(), out_abcd);
        vst1q_u32(outer_state.as_mut_ptr().add(4), out_efgh);
        (inner_state, outer_state)
    }
}

/// Precomputes the inner and outer SHA-256 midstates for an HS256 secret key.
///
/// # Arguments
///
/// - `&[u8]` - Raw secret key bytes.
///
/// # Returns
///
/// - `([u32; 8], [u32; 8])` - Precomputed `(inner_state, outer_state)` midstate pair.
pub(crate) fn hmac_sha256_midstate(key: &[u8]) -> ([u32; 8], [u32; 8]) {
    let mut block: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
    if key.len() > SHA256_BLOCK_LEN {
        let digest: [u8; SHA256_DIGEST_LEN] = sha256_oneshot_from_state(SHA256_INIT_STATE, 0, key);
        block[..SHA256_DIGEST_LEN].copy_from_slice(&digest);
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(any(target_feature = "sha2", target_os = "macos"))]
    {
        // SAFETY: ARMv8 `sha2` is guaranteed on this target.
        unsafe { hmac_midstate_dual_aarch64(&block) }
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
    {
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(not(debug_assertions))]
        if has_aarch64_sha2() {
            // SAFETY: Runtime check confirmed ARMv8 `sha2` support.
            return unsafe { hmac_midstate_dual_aarch64(&block) };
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
        (inner_state, outer_state)
    }
}

/// Computes an HS256 digest in NEON registers directly from precomputed inner/outer midstates.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `&[u8]` - Signing input (`header_b64.payload_b64`).
///
/// # Returns
///
/// - `(uint32x4_t, uint32x4_t)` - Final HMAC-SHA256 `(abcd, efgh)` words.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[inline]
unsafe fn hmac_sha256_regs_aarch64(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    message: &[u8],
) -> (uint32x4_t, uint32x4_t) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support; both midstates have 8 `u32` words.
    unsafe {
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let mut abcd: uint32x4_t = vld1q_u32(inner_state.as_ptr());
        let mut efgh: uint32x4_t = vld1q_u32(inner_state.as_ptr().add(4));
        let total_bits: u64 = ((SHA256_BLOCK_LEN + message.len()) as u64).wrapping_mul(8);
        let (chunks, rem): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            message.as_chunks::<SHA256_BLOCK_LEN>();
        for block in chunks {
            (abcd, efgh) = sha256_block_ptr_aarch64(abcd, efgh, block.as_ptr(), k_ptr);
        }
        let rem_len: usize = rem.len();
        if rem_len == 0 {
            let zero: uint32x4_t = vdupq_n_u32(0);
            let p0: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
            let p3: uint32x4_t = vsetq_lane_u32(
                total_bits as u32,
                vsetq_lane_u32((total_bits >> 32) as u32, zero, 2),
                3,
            );
            (abcd, efgh) = sha256_block_regs_aarch64(abcd, efgh, p0, zero, zero, p3, k_ptr);
        } else {
            let mut buf: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
            copy_short_le64(rem.as_ptr(), buf.as_mut_ptr(), rem_len);
            buf[rem_len] = 0x80;
            if rem_len >= 56 {
                (abcd, efgh) = sha256_block_ptr_aarch64(abcd, efgh, buf.as_ptr(), k_ptr);
                let zero: uint32x4_t = vdupq_n_u32(0);
                let p3: uint32x4_t = vsetq_lane_u32(
                    total_bits as u32,
                    vsetq_lane_u32((total_bits >> 32) as u32, zero, 2),
                    3,
                );
                (abcd, efgh) = sha256_block_regs_aarch64(abcd, efgh, zero, zero, zero, p3, k_ptr);
            } else {
                write_unaligned(buf.as_mut_ptr().add(56).cast::<u64>(), total_bits.to_be());
                (abcd, efgh) = sha256_block_ptr_aarch64(abcd, efgh, buf.as_ptr(), k_ptr);
            }
        }
        let out_abcd: uint32x4_t = vld1q_u32(outer_state.as_ptr());
        let out_efgh: uint32x4_t = vld1q_u32(outer_state.as_ptr().add(4));
        let zero: uint32x4_t = vdupq_n_u32(0);
        let pad2: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
        let pad3: uint32x4_t = vsetq_lane_u32(768, zero, 3);
        sha256_block_regs_aarch64(out_abcd, out_efgh, abcd, efgh, pad2, pad3, k_ptr)
    }
}

/// Compresses one 64-byte SHA-256 block starting from a precomputed 8-round `w0..w1` prefix state.
///
/// # Arguments
///
/// - `(uint32x4_t, uint32x4_t)` - Block initial `(abcd, efgh)` state before round 0.
/// - `Sha256W01Pre` - Precomputed `(s8_abcd, s8_efgh, w1_sh, su0_0)` after rounds `0..8`.
/// - `uint32x4_t` - Big-endian block words `w[8..12]`.
/// - `uint32x4_t` - Big-endian block words `w[12..16]`.
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `(uint32x4_t, uint32x4_t)` - Updated `(abcd, efgh)` state vectors.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
unsafe fn sha256_block_shared_w01_single_aarch64(
    init: (uint32x4_t, uint32x4_t),
    pre: Sha256W01Pre,
    mut m2: uint32x4_t,
    mut m3: uint32x4_t,
    k_ptr: *const u32,
) -> (uint32x4_t, uint32x4_t) {
    let (abcd_init, efgh_init): (uint32x4_t, uint32x4_t) = init;
    let (mut abcd, mut efgh, w1_sh, su0_0): Sha256W01Pre = pre;
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `k_ptr` points to 64 `u32` constants.
    unsafe {
        let mut m0: uint32x4_t = vsha256su1q_u32(su0_0, m2, m3);
        let mut m1: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(w1_sh, m2), m3, m0);
        let wk2: uint32x4_t = vaddq_u32(m2, vld1q_u32(k_ptr.add(8)));
        let t2: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, wk2);
        efgh = vsha256h2q_u32(efgh, t2, wk2);
        m2 = vsha256su1q_u32(vsha256su0q_u32(m2, m3), m0, m1);
        let wk3: uint32x4_t = vaddq_u32(m3, vld1q_u32(k_ptr.add(12)));
        let t3: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, wk3);
        efgh = vsha256h2q_u32(efgh, t3, wk3);
        m3 = vsha256su1q_u32(vsha256su0q_u32(m3, m0), m1, m2);
        let mut round_group: usize = 16;
        while round_group < 48 {
            let wk0r: uint32x4_t = vaddq_u32(m0, vld1q_u32(k_ptr.add(round_group)));
            let t0r: uint32x4_t = abcd;
            abcd = vsha256hq_u32(abcd, efgh, wk0r);
            efgh = vsha256h2q_u32(efgh, t0r, wk0r);
            m0 = vsha256su1q_u32(vsha256su0q_u32(m0, m1), m2, m3);
            let wk1r: uint32x4_t = vaddq_u32(m1, vld1q_u32(k_ptr.add(round_group + 4)));
            let t1r: uint32x4_t = abcd;
            abcd = vsha256hq_u32(abcd, efgh, wk1r);
            efgh = vsha256h2q_u32(efgh, t1r, wk1r);
            m1 = vsha256su1q_u32(vsha256su0q_u32(m1, m2), m3, m0);
            let wk2r: uint32x4_t = vaddq_u32(m2, vld1q_u32(k_ptr.add(round_group + 8)));
            let t2r: uint32x4_t = abcd;
            abcd = vsha256hq_u32(abcd, efgh, wk2r);
            efgh = vsha256h2q_u32(efgh, t2r, wk2r);
            m2 = vsha256su1q_u32(vsha256su0q_u32(m2, m3), m0, m1);
            let wk3r: uint32x4_t = vaddq_u32(m3, vld1q_u32(k_ptr.add(round_group + 12)));
            let t3r: uint32x4_t = abcd;
            abcd = vsha256hq_u32(abcd, efgh, wk3r);
            efgh = vsha256h2q_u32(efgh, t3r, wk3r);
            m3 = vsha256su1q_u32(vsha256su0q_u32(m3, m0), m1, m2);
            round_group += 16;
        }
        let wk12: uint32x4_t = vaddq_u32(m0, vld1q_u32(k_ptr.add(48)));
        let t12: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, wk12);
        efgh = vsha256h2q_u32(efgh, t12, wk12);
        let wk13: uint32x4_t = vaddq_u32(m1, vld1q_u32(k_ptr.add(52)));
        let t13: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, wk13);
        efgh = vsha256h2q_u32(efgh, t13, wk13);
        let wk14: uint32x4_t = vaddq_u32(m2, vld1q_u32(k_ptr.add(56)));
        let t14: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, wk14);
        efgh = vsha256h2q_u32(efgh, t14, wk14);
        let wk15: uint32x4_t = vaddq_u32(m3, vld1q_u32(k_ptr.add(60)));
        let t15: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, wk15);
        efgh = vsha256h2q_u32(efgh, t15, wk15);
        (vaddq_u32(abcd, abcd_init), vaddq_u32(efgh, efgh_init))
    }
}

/// Finishes remaining 64-byte blocks, zero-stack NEON SHA-256 tail padding, and outer HMAC compression on ARMv8 `sha2`.
///
/// # Arguments
///
/// - `(uint32x4_t, uint32x4_t)` - Running inner SHA-256 `(abcd, efgh)` state after absorbing `message[..start_off]`.
/// - `&[u32; 8]` - Precomputed outer midstate `SHA256(key ^ opad)`.
/// - `&[u8]` - Complete signing input (`len >= start_off`, `len >= 16`).
/// - `usize` - Number of leading bytes already absorbed (`start_off % 64 == 0`).
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `(uint32x4_t, uint32x4_t)` - Final HMAC-SHA256 `(abcd, efgh)` words.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn hmac_sha256_finish_tail_aarch64(
    state: (uint32x4_t, uint32x4_t),
    outer_state: &[u32; 8],
    message: &[u8],
    start_off: usize,
    k_ptr: *const u32,
) -> (uint32x4_t, uint32x4_t) {
    let len: usize = message.len();
    let p: *const u8 = message.as_ptr();
    let (mut abcd, mut efgh): (uint32x4_t, uint32x4_t) = state;
    // SAFETY: Caller guarantees ARMv8 `sha2` support, `start_off <= len`, and `len >= 16`.
    unsafe {
        let mut off: usize = start_off;
        while off + SHA256_BLOCK_LEN <= len {
            (abcd, efgh) = sha256_block_ptr_aarch64(abcd, efgh, p.add(off), k_ptr);
            off += SHA256_BLOCK_LEN;
        }
        let rem_len: usize = len - off;
        let total_bits: u64 = ((SHA256_BLOCK_LEN + len) as u64).wrapping_mul(8);
        let zero: uint32x4_t = vdupq_n_u32(0);
        let w3_len: uint32x4_t = vreinterpretq_u32_u64(vsetq_lane_u64(
            total_bits.rotate_left(32),
            vdupq_n_u64(0),
            1,
        ));
        if rem_len == 0 {
            let p0: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
            (abcd, efgh) = sha256_block_regs_aarch64(abcd, efgh, p0, zero, zero, w3_len, k_ptr);
        } else {
            let rp: *const u8 = p.add(off);
            let last16: *const u8 = p.add(len - 16);
            if rem_len < 16 {
                let w0: uint32x4_t = sha256_pack_tail_from_last16_aarch64(last16, rem_len);
                (abcd, efgh) = sha256_block_regs_aarch64(abcd, efgh, w0, zero, zero, w3_len, k_ptr);
            } else if rem_len < 32 {
                let w0: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(rp)));
                let w1: uint32x4_t = sha256_pack_tail_from_last16_aarch64(last16, rem_len - 16);
                (abcd, efgh) = sha256_block_regs_aarch64(abcd, efgh, w0, w1, zero, w3_len, k_ptr);
            } else if rem_len < 48 {
                let w0: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(rp)));
                let w1: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(rp.add(16))));
                let w2: uint32x4_t = sha256_pack_tail_from_last16_aarch64(last16, rem_len - 32);
                (abcd, efgh) = sha256_block_regs_aarch64(abcd, efgh, w0, w1, w2, w3_len, k_ptr);
            } else if rem_len < 56 {
                let w0: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(rp)));
                let w1: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(rp.add(16))));
                let w2: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(rp.add(32))));
                let w3: uint32x4_t = vorrq_u32(
                    sha256_pack_tail_from_last16_aarch64(last16, rem_len - 48),
                    w3_len,
                );
                (abcd, efgh) = sha256_block_regs_aarch64(abcd, efgh, w0, w1, w2, w3, k_ptr);
            } else {
                let w0: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(rp)));
                let w1: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(rp.add(16))));
                let w2: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(rp.add(32))));
                let w3: uint32x4_t = sha256_pack_tail_from_last16_aarch64(last16, rem_len - 48);
                (abcd, efgh) = sha256_block_regs_aarch64(abcd, efgh, w0, w1, w2, w3, k_ptr);
                (abcd, efgh) =
                    sha256_block_regs_aarch64(abcd, efgh, zero, zero, zero, w3_len, k_ptr);
            }
        }
        let out_abcd: uint32x4_t = vld1q_u32(outer_state.as_ptr());
        let out_efgh: uint32x4_t = vld1q_u32(outer_state.as_ptr().add(4));
        let pad2: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
        let pad3: uint32x4_t = vsetq_lane_u32(768, zero, 3);
        sha256_block_regs_aarch64(out_abcd, out_efgh, abcd, efgh, pad2, pad3, k_ptr)
    }
}

/// Computes single-stream HMAC-SHA256 for an HS256 JWT signing input (`len >= 64`) using the precomputed 8-round header prefix state and zero-stack NEON tail padding.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate `SHA256(key ^ ipad)`.
/// - `&Sha256W01Pre` - Precomputed 8-round state for `HS256_HEADER_PREFIX[0..32]`.
/// - `&[u32; 8]` - Precomputed outer midstate `SHA256(key ^ opad)`.
/// - `&[u8]` - Signing input guaranteed to start with `HS256_HEADER_PREFIX` and have `len >= 64`.
///
/// # Returns
///
/// - `(uint32x4_t, uint32x4_t)` - Final HMAC-SHA256 `(abcd, efgh)` words.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[inline]
unsafe fn hmac_sha256_regs_hdr_aarch64(
    inner_state: &[u32; 8],
    hdr_w01_pre: &Sha256W01Pre,
    outer_state: &[u32; 8],
    message: &[u8],
) -> (uint32x4_t, uint32x4_t) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support, `message.len() >= 64`, and `message[..32] == HS256_HEADER_PREFIX[..32]`.
    unsafe {
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let p: *const u8 = message.as_ptr();
        let in_abcd: uint32x4_t = vld1q_u32(inner_state.as_ptr());
        let in_efgh: uint32x4_t = vld1q_u32(inner_state.as_ptr().add(4));
        let m2_0: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p.add(32))));
        let m3_0: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p.add(48))));
        let state: (uint32x4_t, uint32x4_t) = sha256_block_shared_w01_single_aarch64(
            (in_abcd, in_efgh),
            *hdr_w01_pre,
            m2_0,
            m3_0,
            k_ptr,
        );
        hmac_sha256_finish_tail_aarch64(state, outer_state, message, SHA256_BLOCK_LEN, k_ptr)
    }
}

/// Computes and writes a 43-byte Base64URL HS256 signature starting from a pre-absorbed multi-block prefix midstate on ARMv8 `sha2`.
///
/// # Arguments
///
/// - `&[u32; 8]` - Inner midstate after absorbing `ipad` and `message[..prefix_byte_off]`.
/// - `&[u32; 8]` - Precomputed outer midstate `SHA256(key ^ opad)`.
/// - `&[u8]` - Complete signing input (`len >= prefix_byte_off`, `len >= 16`).
/// - `usize` - Number of leading prefix bytes already absorbed (`prefix_byte_off % 64 == 0`).
/// - `*mut u8` - Destination pointer holding at least 43 writable bytes.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg(any(target_feature = "sha2", target_os = "macos"))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[inline]
pub(crate) unsafe fn hmac_sha256_b64_into_prefixed_aarch64(
    prefix_inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    message: &[u8],
    prefix_byte_off: usize,
    out_ptr: *mut u8,
) {
    // SAFETY: ARMv8 `sha2` is guaranteed on this target; caller guarantees 43 writable bytes at `out_ptr`.
    unsafe {
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let st: (uint32x4_t, uint32x4_t) = (
            vld1q_u32(prefix_inner_state.as_ptr()),
            vld1q_u32(prefix_inner_state.as_ptr().add(4)),
        );
        let (abcd, efgh): (uint32x4_t, uint32x4_t) =
            hmac_sha256_finish_tail_aarch64(st, outer_state, message, prefix_byte_off, k_ptr);
        b64url_encode_sig_regs_into_aarch64(abcd, efgh, out_ptr);
    }
}

/// Computes and writes a 43-byte Base64URL HS256 signature using the cached 8-round header prefix state.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate.
/// - `&Sha256W01Pre` - Precomputed 8-round state for `HS256_HEADER_PREFIX[0..32]`.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `&[u8]` - Signing input starting with `HS256_HEADER_PREFIX`.
/// - `*mut u8` - Destination pointer holding at least 43 writable bytes.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg(any(target_feature = "sha2", target_os = "macos"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn hmac_sha256_b64_into_hdr_aarch64(
    inner_state: &[u32; 8],
    hdr_w01_pre: &Sha256W01Pre,
    outer_state: &[u32; 8],
    message: &[u8],
    out_ptr: *mut u8,
) {
    // SAFETY: ARMv8 `sha2` is guaranteed on this target; caller guarantees 43 writable bytes at `out_ptr`.
    unsafe {
        let (abcd, efgh): (uint32x4_t, uint32x4_t) =
            hmac_sha256_regs_hdr_aarch64(inner_state, hdr_w01_pre, outer_state, message);
        b64url_encode_sig_regs_into_aarch64(abcd, efgh, out_ptr);
    }
}

/// Verifies a 43-byte Base64URL HS256 signature using precomputed header `W[0..8]` midstate on ARMv8 `sha2`.
///
/// # Arguments
///
/// - `&[u32; 8]` - Inner HMAC-SHA256 midstate (`SHA256(key ^ ipad)`).
/// - `&Sha256W01Pre` - Precomputed 8-round SHA-256 state for `HS256_HEADER_PREFIX[..32]`.
/// - `&[u32; 8]` - Outer HMAC-SHA256 midstate (`SHA256(key ^ opad)`).
/// - `&[u8]` - Signing input starting with `HS256_HEADER_PREFIX`.
/// - `&[u8; HS256_SIGNATURE_B64_LEN]` - Candidate 43-byte Base64URL signature.
///
/// # Returns
///
/// - `bool` - `true` iff all 43 signature bytes match in constant time.
#[cfg(target_arch = "aarch64")]
#[cfg(target_endian = "little")]
#[cfg(any(target_feature = "sha2", target_os = "macos"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn hmac_sha256_verify_b64_hdr_aarch64(
    inner_state: &[u32; 8],
    hdr_w01_pre: &Sha256W01Pre,
    outer_state: &[u32; 8],
    message: &[u8],
    sig_b64: &[u8; HS256_SIGNATURE_B64_LEN],
) -> bool {
    // SAFETY: ARMv8 `sha2` is guaranteed on this target and `message` starts with `HS256_HEADER_PREFIX`.
    unsafe {
        let (abcd, efgh): (uint32x4_t, uint32x4_t) = if message.len() >= SHA256_BLOCK_LEN {
            hmac_sha256_regs_hdr_aarch64(inner_state, hdr_w01_pre, outer_state, message)
        } else {
            hmac_sha256_regs_aarch64(inner_state, outer_state, message)
        };
        b64url_verify_sig_regs_aarch64(abcd, efgh, sig_b64)
    }
}

/// Verifies a 43-byte Base64URL HS256 signature from raw midstates on ARMv8 `sha2`.
///
/// # Arguments
///
/// - `&[u32; 8]` - Inner HMAC-SHA256 midstate.
/// - `&[u32; 8]` - Outer HMAC-SHA256 midstate.
/// - `&[u8]` - Signing input bytes.
/// - `&[u8; HS256_SIGNATURE_B64_LEN]` - Candidate 43-byte Base64URL signature.
///
/// # Returns
///
/// - `bool` - `true` iff all 43 signature bytes match in constant time.
#[cfg(target_arch = "aarch64")]
#[cfg(target_endian = "little")]
#[cfg(any(target_feature = "sha2", target_os = "macos"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn hmac_sha256_verify_b64_raw_aarch64(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    message: &[u8],
    sig_b64: &[u8; HS256_SIGNATURE_B64_LEN],
) -> bool {
    // SAFETY: ARMv8 `sha2` is guaranteed on this target.
    unsafe {
        let (abcd, efgh): (uint32x4_t, uint32x4_t) =
            hmac_sha256_regs_aarch64(inner_state, outer_state, message);
        b64url_verify_sig_regs_aarch64(abcd, efgh, sig_b64)
    }
}

/// Verifies a 43-byte Base64URL HS256 signature in constant time using a 2-block thread-local SHA-256 prefix midstate cache on ARMv8 `sha2`.
///
/// Reuses the cached block-0 midstate (`message[0..64]`) whenever the same issuer/header prefix recurs across
/// tokens, and reuses the cached block-1 midstate (`message[0..128]`) when both leading SHA-256 blocks match.
///
/// # Arguments
///
/// - `&mut JwtTlsScratch` - Thread-local scratch buffer holding initialized HMAC states and prefix cache.
/// - `&[u8]` - Signing input starting with `HS256_HEADER_PREFIX`.
/// - `&[u8; HS256_SIGNATURE_B64_LEN]` - Candidate 43-byte Base64URL signature.
///
/// # Returns
///
/// - `bool` - `true` iff all 43 signature bytes match in constant time.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg(any(target_feature = "sha2", target_os = "macos"))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[inline(never)]
pub(crate) unsafe fn hmac_sha256_verify_b64_cached_aarch64(
    scratch: &mut JwtTlsScratch,
    message: &[u8],
    sig_b64: &[u8; HS256_SIGNATURE_B64_LEN],
) -> bool {
    let JwtTlsScratch {
        inner_state,
        outer_state,
        hdr_w01_pre,
        verify_prefix_bytes,
        verify_blk0_state,
        verify_blk1_state,
        verify_blk2_state,
        verify_prefix_blocks,
        ..
    } = scratch;
    let len: usize = message.len();
    if len < SHA256_BLOCK_LEN {
        // SAFETY: ARMv8 `sha2` is guaranteed on this target.
        return unsafe {
            let (abcd, efgh): (uint32x4_t, uint32x4_t) =
                hmac_sha256_regs_aarch64(inner_state, outer_state, message);
            b64url_verify_sig_regs_aarch64(abcd, efgh, sig_b64)
        };
    }
    // SAFETY: ARMv8 `sha2` is guaranteed on this target, `len >= 64`, and `message[..32] == HS256_HEADER_PREFIX[..32]`.
    unsafe {
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let p: *const u8 = message.as_ptr();
        let vp: *mut u8 = verify_prefix_bytes.as_mut_ptr();
        let m2_raw: uint8x16_t = vld1q_u8(p.add(32));
        let m3_raw: uint8x16_t = vld1q_u8(p.add(48));
        let blk0_hit: bool = *verify_prefix_blocks >= 1
            && vmaxvq_u8(vorrq_u8(
                veorq_u8(m2_raw, vld1q_u8(vp)),
                veorq_u8(m3_raw, vld1q_u8(vp.add(16))),
            )) == 0;
        let (state, start_off): ((uint32x4_t, uint32x4_t), usize) = if blk0_hit {
            if len >= 2 * SHA256_BLOCK_LEN {
                let b1_0: uint8x16_t = vld1q_u8(p.add(64));
                let b1_1: uint8x16_t = vld1q_u8(p.add(80));
                let b1_2: uint8x16_t = vld1q_u8(p.add(96));
                let b1_3: uint8x16_t = vld1q_u8(p.add(112));
                let blk1_hit: bool = *verify_prefix_blocks >= 2
                    && vmaxvq_u8(vorrq_u8(
                        vorrq_u8(
                            veorq_u8(b1_0, vld1q_u8(vp.add(32))),
                            veorq_u8(b1_1, vld1q_u8(vp.add(48))),
                        ),
                        vorrq_u8(
                            veorq_u8(b1_2, vld1q_u8(vp.add(64))),
                            veorq_u8(b1_3, vld1q_u8(vp.add(80))),
                        ),
                    )) == 0;
                if blk1_hit {
                    if len >= 3 * SHA256_BLOCK_LEN {
                        let b2_0: uint8x16_t = vld1q_u8(p.add(128));
                        let b2_1: uint8x16_t = vld1q_u8(p.add(144));
                        let b2_2: uint8x16_t = vld1q_u8(p.add(160));
                        let b2_3: uint8x16_t = vld1q_u8(p.add(176));
                        let blk2_hit: bool = *verify_prefix_blocks >= 3
                            && vmaxvq_u8(vorrq_u8(
                                vorrq_u8(
                                    veorq_u8(b2_0, vld1q_u8(vp.add(96))),
                                    veorq_u8(b2_1, vld1q_u8(vp.add(112))),
                                ),
                                vorrq_u8(
                                    veorq_u8(b2_2, vld1q_u8(vp.add(128))),
                                    veorq_u8(b2_3, vld1q_u8(vp.add(144))),
                                ),
                            )) == 0;
                        if blk2_hit {
                            (
                                (
                                    vld1q_u32(verify_blk2_state.as_ptr()),
                                    vld1q_u32(verify_blk2_state.as_ptr().add(4)),
                                ),
                                3 * SHA256_BLOCK_LEN,
                            )
                        } else {
                            let b1_abcd: uint32x4_t = vld1q_u32(verify_blk1_state.as_ptr());
                            let b1_efgh: uint32x4_t = vld1q_u32(verify_blk1_state.as_ptr().add(4));
                            let (b2_abcd, b2_efgh): (uint32x4_t, uint32x4_t) =
                                sha256_block_ptr_aarch64(b1_abcd, b1_efgh, p.add(128), k_ptr);
                            vst1q_u8(vp.add(96), b2_0);
                            vst1q_u8(vp.add(112), b2_1);
                            vst1q_u8(vp.add(128), b2_2);
                            vst1q_u8(vp.add(144), b2_3);
                            vst1q_u32(verify_blk2_state.as_mut_ptr(), b2_abcd);
                            vst1q_u32(verify_blk2_state.as_mut_ptr().add(4), b2_efgh);
                            *verify_prefix_blocks = 3;
                            ((b2_abcd, b2_efgh), 3 * SHA256_BLOCK_LEN)
                        }
                    } else {
                        (
                            (
                                vld1q_u32(verify_blk1_state.as_ptr()),
                                vld1q_u32(verify_blk1_state.as_ptr().add(4)),
                            ),
                            2 * SHA256_BLOCK_LEN,
                        )
                    }
                } else {
                    let b0_abcd: uint32x4_t = vld1q_u32(verify_blk0_state.as_ptr());
                    let b0_efgh: uint32x4_t = vld1q_u32(verify_blk0_state.as_ptr().add(4));
                    let (b1_abcd, b1_efgh): (uint32x4_t, uint32x4_t) =
                        sha256_block_ptr_aarch64(b0_abcd, b0_efgh, p.add(64), k_ptr);
                    vst1q_u8(vp.add(32), b1_0);
                    vst1q_u8(vp.add(48), b1_1);
                    vst1q_u8(vp.add(64), b1_2);
                    vst1q_u8(vp.add(80), b1_3);
                    vst1q_u32(verify_blk1_state.as_mut_ptr(), b1_abcd);
                    vst1q_u32(verify_blk1_state.as_mut_ptr().add(4), b1_efgh);
                    *verify_prefix_blocks = 2;
                    ((b1_abcd, b1_efgh), 2 * SHA256_BLOCK_LEN)
                }
            } else {
                (
                    (
                        vld1q_u32(verify_blk0_state.as_ptr()),
                        vld1q_u32(verify_blk0_state.as_ptr().add(4)),
                    ),
                    SHA256_BLOCK_LEN,
                )
            }
        } else {
            let in_abcd: uint32x4_t = vld1q_u32(inner_state.as_ptr());
            let in_efgh: uint32x4_t = vld1q_u32(inner_state.as_ptr().add(4));
            let m2_0: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(m2_raw));
            let m3_0: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(m3_raw));
            let (b0_abcd, b0_efgh): (uint32x4_t, uint32x4_t) =
                sha256_block_shared_w01_single_aarch64(
                    (in_abcd, in_efgh),
                    *hdr_w01_pre,
                    m2_0,
                    m3_0,
                    k_ptr,
                );
            vst1q_u8(vp, m2_raw);
            vst1q_u8(vp.add(16), m3_raw);
            vst1q_u32(verify_blk0_state.as_mut_ptr(), b0_abcd);
            vst1q_u32(verify_blk0_state.as_mut_ptr().add(4), b0_efgh);
            if len >= 2 * SHA256_BLOCK_LEN {
                let b1_0: uint8x16_t = vld1q_u8(p.add(64));
                let b1_1: uint8x16_t = vld1q_u8(p.add(80));
                let b1_2: uint8x16_t = vld1q_u8(p.add(96));
                let b1_3: uint8x16_t = vld1q_u8(p.add(112));
                let (b1_abcd, b1_efgh): (uint32x4_t, uint32x4_t) =
                    sha256_block_ptr_aarch64(b0_abcd, b0_efgh, p.add(64), k_ptr);
                vst1q_u8(vp.add(32), b1_0);
                vst1q_u8(vp.add(48), b1_1);
                vst1q_u8(vp.add(64), b1_2);
                vst1q_u8(vp.add(80), b1_3);
                vst1q_u32(verify_blk1_state.as_mut_ptr(), b1_abcd);
                vst1q_u32(verify_blk1_state.as_mut_ptr().add(4), b1_efgh);
                *verify_prefix_blocks = 2;
                ((b1_abcd, b1_efgh), 2 * SHA256_BLOCK_LEN)
            } else {
                *verify_prefix_blocks = 1;
                ((b0_abcd, b0_efgh), SHA256_BLOCK_LEN)
            }
        };
        let (abcd, efgh): (uint32x4_t, uint32x4_t) =
            hmac_sha256_finish_tail_aarch64(state, outer_state, message, start_off, k_ptr);
        b64url_verify_sig_regs_aarch64(abcd, efgh, sig_b64)
    }
}

/// Encodes the first 12 bytes of `chunk` into 16 Base64URL ASCII bytes purely in NEON registers.
///
/// # Arguments
///
/// - `uint8x16_t` - Input vector holding 12 bytes in lanes `0..12`.
/// - `uint8x16_t` - Shuffle table `B64URL_SIG_SHUF`.
/// - `uint32x4_t` - Even-field bit mask `0x0FC0_FC00`.
/// - `uint32x4_t` - Odd-field bit mask `0x003F_03F0`.
/// - `int16x8_t` - Even-field right-shift vector `[-10, -6, ...]`.
/// - `int16x8_t` - Odd-field left-shift vector `[4, 8, ...]`.
/// - `uint8x16x4_t` - 64-byte Base64URL ASCII lookup table.
///
/// # Returns
///
/// - `uint8x16_t` - 16 Base64URL ASCII bytes.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
unsafe fn b64url_encode_12_aarch64(
    chunk: uint8x16_t,
    shuf: uint8x16_t,
    mask_even: uint32x4_t,
    mask_odd: uint32x4_t,
    shift_even: int16x8_t,
    shift_odd: int16x8_t,
    tbl: uint8x16x4_t,
) -> uint8x16_t {
    // SAFETY: Pure NEON register arithmetic; baseline on aarch64.
    unsafe {
        let words: uint32x4_t = vreinterpretq_u32_u8(vqtbl1q_u8(chunk, shuf));
        let even_u16: uint16x8_t = vreinterpretq_u16_u32(vandq_u32(words, mask_even));
        let odd_u16: uint16x8_t = vreinterpretq_u16_u32(vandq_u32(words, mask_odd));
        let even_idx: uint8x16_t = vreinterpretq_u8_u16(vshlq_u16(even_u16, shift_even));
        let odd_idx: uint8x16_t = vreinterpretq_u8_u16(vshlq_u16(odd_u16, shift_odd));
        vqtbl4q_u8(tbl, vorrq_u8(even_idx, odd_idx))
    }
}

/// Encodes finalized NEON `(abcd, efgh)` words into three 16-byte vectors covering bytes `0..16`, `16..32`, and `27..43`.
///
/// # Arguments
///
/// - `uint32x4_t` - Final `[a, b, c, d]` state vector.
/// - `uint32x4_t` - Final `[e, f, g, h]` state vector.
///
/// # Returns
///
/// - `(uint8x16_t, uint8x16_t, uint8x16_t)` - Base64URL vectors for offsets `0..16`, `16..32`, and `27..43`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
unsafe fn b64url_encode_sig_regs_vecs_aarch64(
    abcd: uint32x4_t,
    efgh: uint32x4_t,
) -> (uint8x16_t, uint8x16_t, uint8x16_t) {
    // SAFETY: Constant NEON tables have 16/64 readable bytes; all operations are pure NEON registers.
    unsafe {
        let b0: uint8x16_t = vrev32q_u8(vreinterpretq_u8_u32(abcd));
        let b1: uint8x16_t = vrev32q_u8(vreinterpretq_u8_u32(efgh));
        let zero: uint8x16_t = vdupq_n_u8(0);
        let c1: uint8x16_t = vextq_u8(b0, b1, 12);
        let c2: uint8x16_t = vextq_u8(b1, zero, 8);
        let shuf: uint8x16_t = vld1q_u8(B64URL_SIG_SHUF.as_ptr());
        let mask_even: uint32x4_t = vdupq_n_u32(0x0FC0_FC00);
        let mask_odd: uint32x4_t = vdupq_n_u32(0x003F_03F0);
        let shift_even: int16x8_t = vld1q_s16(B64URL_SIG_SHIFT_EVEN.as_ptr());
        let shift_odd: int16x8_t = vld1q_s16(B64URL_SIG_SHIFT_ODD.as_ptr());
        let tbl_ptr: *const u8 = B64URL_ENCODE_TABLE.as_ptr();
        let tbl: uint8x16x4_t = uint8x16x4_t(
            vld1q_u8(tbl_ptr),
            vld1q_u8(tbl_ptr.add(16)),
            vld1q_u8(tbl_ptr.add(32)),
            vld1q_u8(tbl_ptr.add(48)),
        );
        let e0: uint8x16_t =
            b64url_encode_12_aarch64(b0, shuf, mask_even, mask_odd, shift_even, shift_odd, tbl);
        let e1: uint8x16_t =
            b64url_encode_12_aarch64(c1, shuf, mask_even, mask_odd, shift_even, shift_odd, tbl);
        let e2: uint8x16_t =
            b64url_encode_12_aarch64(c2, shuf, mask_even, mask_odd, shift_even, shift_odd, tbl);
        (e0, e1, vextq_u8(e1, e2, 11))
    }
}

/// Encodes finalized NEON `(abcd, efgh)` words directly into `out_ptr` (43 writable bytes).
///
/// # Arguments
///
/// - `uint32x4_t` - Final `[a, b, c, d]` state vector.
/// - `uint32x4_t` - Final `[e, f, g, h]` state vector.
/// - `*mut u8` - Destination pointer with at least 43 writable bytes.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
unsafe fn b64url_encode_sig_regs_into_aarch64(
    abcd: uint32x4_t,
    efgh: uint32x4_t,
    out_ptr: *mut u8,
) {
    // SAFETY: Caller guarantees 43 writable bytes at `out_ptr`.
    unsafe {
        let (e0, e1, e2_tail): (uint8x16_t, uint8x16_t, uint8x16_t) =
            b64url_encode_sig_regs_vecs_aarch64(abcd, efgh);
        vst1q_u8(out_ptr, e0);
        vst1q_u8(out_ptr.add(16), e1);
        vst1q_u8(out_ptr.add(HS256_SIGNATURE_B64_LEN - 16), e2_tail);
    }
}

/// Compares finalized NEON `(abcd, efgh)` words directly against a 43-byte Base64URL signature in constant time.
///
/// # Arguments
///
/// - `uint32x4_t` - Final `[a, b, c, d]` state vector.
/// - `uint32x4_t` - Final `[e, f, g, h]` state vector.
/// - `&[u8; HS256_SIGNATURE_B64_LEN]` - Candidate 43-byte Base64URL signature slice.
///
/// # Returns
///
/// - `bool` - `true` iff all 43 Base64URL signature bytes match in constant time.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
unsafe fn b64url_verify_sig_regs_aarch64(
    abcd: uint32x4_t,
    efgh: uint32x4_t,
    sig_b64: &[u8; HS256_SIGNATURE_B64_LEN],
) -> bool {
    // SAFETY: `sig_b64` has exact length 43 (`>= 32`).
    unsafe {
        let (e0, e1, e2_tail): (uint8x16_t, uint8x16_t, uint8x16_t) =
            b64url_encode_sig_regs_vecs_aarch64(abcd, efgh);
        let bp: *const u8 = sig_b64.as_ptr();
        let d0: uint8x16_t = veorq_u8(e0, vld1q_u8(bp));
        let d1: uint8x16_t = veorq_u8(e1, vld1q_u8(bp.add(16)));
        let d2: uint8x16_t = veorq_u8(e2_tail, vld1q_u8(bp.add(HS256_SIGNATURE_B64_LEN - 16)));
        let diff: uint8x16_t = vorrq_u8(vorrq_u8(d0, d1), d2);
        black_box(vmaxvq_u8(diff)) == 0
    }
}

/// Compares two finalized NEON `(abcd, efgh)` digests against two 43-byte Base64URL signatures in constant time, sharing all NEON lookup tables.
///
/// # Arguments
///
/// - `(uint32x4_t, uint32x4_t)` - First finalized `(abcd, efgh)` state pair.
/// - `(uint32x4_t, uint32x4_t)` - Second finalized `(abcd, efgh)` state pair.
/// - `[&[u8; HS256_SIGNATURE_B64_LEN]; 2]` - Pair of candidate 43-byte Base64URL signatures.
///
/// # Returns
///
/// - `[bool; 2]` - Per-signature constant-time verification flags.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
unsafe fn b64url_verify_sig_pair_regs_aarch64(
    a: (uint32x4_t, uint32x4_t),
    b: (uint32x4_t, uint32x4_t),
    sigs: [&[u8; HS256_SIGNATURE_B64_LEN]; 2],
) -> [bool; 2] {
    // SAFETY: Constant NEON tables have 16/64 readable bytes and both signatures have exact length 43.
    unsafe {
        let zero: uint8x16_t = vdupq_n_u8(0);
        let shuf: uint8x16_t = vld1q_u8(B64URL_SIG_SHUF.as_ptr());
        let mask_even: uint32x4_t = vdupq_n_u32(0x0FC0_FC00);
        let mask_odd: uint32x4_t = vdupq_n_u32(0x003F_03F0);
        let shift_even: int16x8_t = vld1q_s16(B64URL_SIG_SHIFT_EVEN.as_ptr());
        let shift_odd: int16x8_t = vld1q_s16(B64URL_SIG_SHIFT_ODD.as_ptr());
        let tbl_ptr: *const u8 = B64URL_ENCODE_TABLE.as_ptr();
        let tbl: uint8x16x4_t = uint8x16x4_t(
            vld1q_u8(tbl_ptr),
            vld1q_u8(tbl_ptr.add(16)),
            vld1q_u8(tbl_ptr.add(32)),
            vld1q_u8(tbl_ptr.add(48)),
        );
        let a_b0: uint8x16_t = vrev32q_u8(vreinterpretq_u8_u32(a.0));
        let a_b1: uint8x16_t = vrev32q_u8(vreinterpretq_u8_u32(a.1));
        let a_c1: uint8x16_t = vextq_u8(a_b0, a_b1, 12);
        let a_c2: uint8x16_t = vextq_u8(a_b1, zero, 8);
        let b_b0: uint8x16_t = vrev32q_u8(vreinterpretq_u8_u32(b.0));
        let b_b1: uint8x16_t = vrev32q_u8(vreinterpretq_u8_u32(b.1));
        let b_c1: uint8x16_t = vextq_u8(b_b0, b_b1, 12);
        let b_c2: uint8x16_t = vextq_u8(b_b1, zero, 8);
        let ae0: uint8x16_t =
            b64url_encode_12_aarch64(a_b0, shuf, mask_even, mask_odd, shift_even, shift_odd, tbl);
        let ae1: uint8x16_t =
            b64url_encode_12_aarch64(a_c1, shuf, mask_even, mask_odd, shift_even, shift_odd, tbl);
        let ae2: uint8x16_t =
            b64url_encode_12_aarch64(a_c2, shuf, mask_even, mask_odd, shift_even, shift_odd, tbl);
        let be0: uint8x16_t =
            b64url_encode_12_aarch64(b_b0, shuf, mask_even, mask_odd, shift_even, shift_odd, tbl);
        let be1: uint8x16_t =
            b64url_encode_12_aarch64(b_c1, shuf, mask_even, mask_odd, shift_even, shift_odd, tbl);
        let be2: uint8x16_t =
            b64url_encode_12_aarch64(b_c2, shuf, mask_even, mask_odd, shift_even, shift_odd, tbl);
        let pa: *const u8 = sigs[0].as_ptr();
        let pb: *const u8 = sigs[1].as_ptr();
        let da: uint8x16_t = vorrq_u8(
            vorrq_u8(
                veorq_u8(ae0, vld1q_u8(pa)),
                veorq_u8(ae1, vld1q_u8(pa.add(16))),
            ),
            veorq_u8(
                vextq_u8(ae1, ae2, 11),
                vld1q_u8(pa.add(HS256_SIGNATURE_B64_LEN - 16)),
            ),
        );
        let db: uint8x16_t = vorrq_u8(
            vorrq_u8(
                veorq_u8(be0, vld1q_u8(pb)),
                veorq_u8(be1, vld1q_u8(pb.add(16))),
            ),
            veorq_u8(
                vextq_u8(be1, be2, 11),
                vld1q_u8(pb.add(HS256_SIGNATURE_B64_LEN - 16)),
            ),
        );
        [black_box(vmaxvq_u8(da)) == 0, black_box(vmaxvq_u8(db)) == 0]
    }
}

/// Compares four finalized NEON `(abcd, efgh)` digests against four 43-byte Base64URL signatures in constant time using preloaded NEON lookup tables.
///
/// # Arguments
///
/// - `[(uint32x4_t, uint32x4_t); 4]` - Four finalized `(abcd, efgh)` state pairs.
/// - `[&[u8; HS256_SIGNATURE_B64_LEN]; 4]` - Four candidate 43-byte Base64URL signatures.
/// - `NeonB64EncodeLuts` - Preloaded NEON Base64URL encode register tables.
///
/// # Returns
///
/// - `[bool; 4]` - Per-signature constant-time verification flags.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn b64url_verify_sig_quad_regs_with_luts_aarch64(
    digests: [(uint32x4_t, uint32x4_t); 4],
    sigs: [&[u8; HS256_SIGNATURE_B64_LEN]; 4],
    luts: NeonB64EncodeLuts,
) -> [bool; 4] {
    let (shuf, mask_even, mask_odd, shift_even, shift_odd, tbl): NeonB64EncodeLuts = luts;
    // SAFETY: Constant NEON tables have 16/64 readable bytes and all four signatures have exact length 43.
    unsafe {
        let zero: uint8x16_t = vdupq_n_u8(0);
        let mut out: [bool; 4] = [false; 4];
        let mut lane: usize = 0;
        while lane < 4 {
            let b0: uint8x16_t = vrev32q_u8(vreinterpretq_u8_u32(digests[lane].0));
            let b1: uint8x16_t = vrev32q_u8(vreinterpretq_u8_u32(digests[lane].1));
            let c1: uint8x16_t = vextq_u8(b0, b1, 12);
            let c2: uint8x16_t = vextq_u8(b1, zero, 8);
            let e0: uint8x16_t =
                b64url_encode_12_aarch64(b0, shuf, mask_even, mask_odd, shift_even, shift_odd, tbl);
            let e1: uint8x16_t =
                b64url_encode_12_aarch64(c1, shuf, mask_even, mask_odd, shift_even, shift_odd, tbl);
            let e2: uint8x16_t =
                b64url_encode_12_aarch64(c2, shuf, mask_even, mask_odd, shift_even, shift_odd, tbl);
            let p: *const u8 = sigs[lane].as_ptr();
            let diff: uint8x16_t = vorrq_u8(
                vorrq_u8(veorq_u8(e0, vld1q_u8(p)), veorq_u8(e1, vld1q_u8(p.add(16)))),
                veorq_u8(
                    vextq_u8(e1, e2, 11),
                    vld1q_u8(p.add(HS256_SIGNATURE_B64_LEN - 16)),
                ),
            );
            out[lane] = black_box(vmaxvq_u8(diff)) == 0;
            lane += 1;
        }
        out
    }
}

/// Compares four finalized NEON `(abcd, efgh)` digests against four 43-byte Base64URL signatures in constant time, sharing all NEON lookup tables.
///
/// # Arguments
///
/// - `[(uint32x4_t, uint32x4_t); 4]` - Four finalized `(abcd, efgh)` state pairs.
/// - `[&[u8; HS256_SIGNATURE_B64_LEN]; 4]` - Four candidate 43-byte Base64URL signatures.
///
/// # Returns
///
/// - `[bool; 4]` - Per-signature constant-time verification flags.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
unsafe fn b64url_verify_sig_quad_regs_aarch64(
    digests: [(uint32x4_t, uint32x4_t); 4],
    sigs: [&[u8; HS256_SIGNATURE_B64_LEN]; 4],
) -> [bool; 4] {
    // SAFETY: Constant NEON tables have 16/64 readable bytes and all four signatures have exact length 43.
    unsafe {
        let luts: NeonB64EncodeLuts = load_b64url_encode_luts_aarch64();
        b64url_verify_sig_quad_regs_with_luts_aarch64(digests, sigs, luts)
    }
}

/// Encodes four finalized NEON `(abcd, efgh)` digests directly into `out_ptrs` (each 43 writable bytes), sharing preloaded Base64URL shuffle and LUT registers across all four signatures.
///
/// # Arguments
///
/// - `[(uint32x4_t, uint32x4_t); 4]` - Four finalized `(abcd, efgh)` HMAC-SHA256 digests.
/// - `[*mut u8; 4]` - Four destination pointers each holding at least 43 writable bytes.
/// - `NeonB64EncodeLuts` - Preloaded Base64URL encode register tables.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
pub(crate) unsafe fn b64url_encode_sig_quad_regs_with_luts_aarch64(
    digests: [(uint32x4_t, uint32x4_t); 4],
    out_ptrs: [*mut u8; 4],
    luts: NeonB64EncodeLuts,
) {
    let (shuf, mask_even, mask_odd, shift_even, shift_odd, tbl): NeonB64EncodeLuts = luts;
    // SAFETY: Each destination pointer has at least 43 writable bytes.
    unsafe {
        let zero: uint8x16_t = vdupq_n_u8(0);
        let mut lane: usize = 0;
        while lane < 4 {
            let b0: uint8x16_t = vrev32q_u8(vreinterpretq_u8_u32(digests[lane].0));
            let b1: uint8x16_t = vrev32q_u8(vreinterpretq_u8_u32(digests[lane].1));
            let c1: uint8x16_t = vextq_u8(b0, b1, 12);
            let c2: uint8x16_t = vextq_u8(b1, zero, 8);
            let e0: uint8x16_t =
                b64url_encode_12_aarch64(b0, shuf, mask_even, mask_odd, shift_even, shift_odd, tbl);
            let e1: uint8x16_t =
                b64url_encode_12_aarch64(c1, shuf, mask_even, mask_odd, shift_even, shift_odd, tbl);
            let e2: uint8x16_t =
                b64url_encode_12_aarch64(c2, shuf, mask_even, mask_odd, shift_even, shift_odd, tbl);
            let dst: *mut u8 = out_ptrs[lane];
            vst1q_u8(dst, e0);
            vst1q_u8(dst.add(16), e1);
            vst1q_u8(dst.add(HS256_SIGNATURE_B64_LEN - 16), vextq_u8(e1, e2, 11));
            lane += 1;
        }
    }
}

/// Encodes four finalized NEON `(abcd, efgh)` digests directly into `out_ptrs` (each 43 writable bytes).
///
/// # Arguments
///
/// - `[(uint32x4_t, uint32x4_t); 4]` - Four finalized `(abcd, efgh)` HMAC-SHA256 digests.
/// - `[*mut u8; 4]` - Four destination pointers each holding at least 43 writable bytes.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
unsafe fn b64url_encode_sig_quad_regs_into_aarch64(
    digests: [(uint32x4_t, uint32x4_t); 4],
    out_ptrs: [*mut u8; 4],
) {
    // SAFETY: Constant NEON tables have 16/64 readable bytes and each pointer has 43 writable bytes.
    unsafe {
        let luts: NeonB64EncodeLuts = load_b64url_encode_luts_aarch64();
        b64url_encode_sig_quad_regs_with_luts_aarch64(digests, out_ptrs, luts);
    }
}

/// Computes four 43-byte Base64URL HS256 signatures in parallel via 4-way interleaved ARMv8 SHA-2 and shared-LUT NEON Base64URL encoding.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `usize` - Pre-compressed shared prefix byte count.
/// - `[&[u8]; 4]` - Four signing input tails after the shared prefix.
/// - `[*mut u8; 4]` - Four destination pointers each holding at least 43 writable bytes.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[inline]
unsafe fn hmac_sha256_sign_b64_batch_4_prefixed_aarch64(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    prefix_bytes: usize,
    tails: [&[u8]; 4],
    out_ptrs: [*mut u8; 4],
) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support; midstates hold 8 words and each output holds 43 bytes.
    unsafe {
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let in_abcd: uint32x4_t = vld1q_u32(inner_state.as_ptr());
        let in_efgh: uint32x4_t = vld1q_u32(inner_state.as_ptr().add(4));
        let base_bytes: usize = SHA256_BLOCK_LEN + prefix_bytes;
        let bits: [u64; 4] = [
            ((base_bytes + tails[0].len()) as u64).wrapping_mul(8),
            ((base_bytes + tails[1].len()) as u64).wrapping_mul(8),
            ((base_bytes + tails[2].len()) as u64).wrapping_mul(8),
            ((base_bytes + tails[3].len()) as u64).wrapping_mul(8),
        ];
        let mut states: [(uint32x4_t, uint32x4_t); 4] = if tails[0].len() < 56
            && tails[1].len() < 56
            && tails[2].len() < 56
            && tails[3].len() < 56
        {
            sha256_block_quad_shared_regs_aarch64(
                (in_abcd, in_efgh),
                [
                    sha256_load_padded_short_aarch64(tails[0], bits[0]),
                    sha256_load_padded_short_aarch64(tails[1], bits[1]),
                    sha256_load_padded_short_aarch64(tails[2], bits[2]),
                    sha256_load_padded_short_aarch64(tails[3], bits[3]),
                ],
                k_ptr,
            )
        } else {
            let (c0, r0): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
                tails[0].as_chunks::<SHA256_BLOCK_LEN>();
            let (c1, r1): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
                tails[1].as_chunks::<SHA256_BLOCK_LEN>();
            let (c2, r2): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
                tails[2].as_chunks::<SHA256_BLOCK_LEN>();
            let (c3, r3): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
                tails[3].as_chunks::<SHA256_BLOCK_LEN>();
            let common: usize = c0.len().min(c1.len()).min(c2.len()).min(c3.len());
            let mut st: [(uint32x4_t, uint32x4_t); 4] = if common > 0 {
                let mut s: [(uint32x4_t, uint32x4_t); 4] = sha256_block_quad_shared_regs_aarch64(
                    (in_abcd, in_efgh),
                    [
                        sha256_load_words_aarch64(c0[0].as_ptr()),
                        sha256_load_words_aarch64(c1[0].as_ptr()),
                        sha256_load_words_aarch64(c2[0].as_ptr()),
                        sha256_load_words_aarch64(c3[0].as_ptr()),
                    ],
                    k_ptr,
                );
                let mut idx: usize = 1;
                while idx < common {
                    let p0: *const u8 = c0[idx].as_ptr();
                    let p1: *const u8 = c1[idx].as_ptr();
                    let p2: *const u8 = c2[idx].as_ptr();
                    let p3: *const u8 = c3[idx].as_ptr();
                    if eq_64_bytes(p0, p1) & eq_64_bytes(p0, p2) & eq_64_bytes(p0, p3) {
                        sha256_block_quad_shared_msg_aarch64(
                            &mut s,
                            sha256_load_words_aarch64(p0),
                            k_ptr,
                        );
                    } else {
                        sha256_block_quad_distinct_regs_aarch64(
                            &mut s,
                            [
                                sha256_load_words_aarch64(p0),
                                sha256_load_words_aarch64(p1),
                                sha256_load_words_aarch64(p2),
                                sha256_load_words_aarch64(p3),
                            ],
                            k_ptr,
                        );
                    }
                    idx += 1;
                }
                s
            } else {
                [(in_abcd, in_efgh); 4]
            };
            let max_chunks: usize = c0.len().max(c1.len()).max(c2.len().max(c3.len()));
            sha256_finalize_quad_tails_aarch64(
                &mut st,
                common,
                max_chunks,
                [r0, r1, r2, r3],
                tails,
                bits,
                k_ptr,
            );
            st
        };
        let out_abcd: uint32x4_t = vld1q_u32(outer_state.as_ptr());
        let out_efgh: uint32x4_t = vld1q_u32(outer_state.as_ptr().add(4));
        let finals: [(uint32x4_t, uint32x4_t); 4] =
            sha256_block_quad_outer_aarch64((out_abcd, out_efgh), states, k_ptr);
        let _: &mut [(uint32x4_t, uint32x4_t); 4] = &mut states;
        b64url_encode_sig_quad_regs_into_aarch64(finals, out_ptrs);
    }
}

/// Computes four 43-byte Base64URL HS256 signatures for short (`< 56`-byte) tails after a shared prefix using preloaded NEON Base64URL tables.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate after `ipad` and `prefix_bytes`.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `usize` - Number of shared prefix bytes already absorbed into `inner_state` (multiple of 64).
/// - `[&[u8]; 4]` - Four signing input tails after `prefix_bytes`, each strictly shorter than 56 bytes.
/// - `[*mut u8; 4]` - Four destination pointers each holding at least 43 writable bytes.
/// - `NeonB64EncodeLuts` - Preloaded NEON Base64URL encode register tables.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[inline(never)]
pub(crate) unsafe fn hmac_sha256_sign_b64_batch_4_prefixed_short56_luts_aarch64(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    prefix_bytes: usize,
    tails: [&[u8]; 4],
    out_ptrs: [*mut u8; 4],
    luts: NeonB64EncodeLuts,
) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support, all four tails `< 56` bytes, and 43 writable bytes per output pointer.
    unsafe {
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let in_abcd: uint32x4_t = vld1q_u32(inner_state.as_ptr());
        let in_efgh: uint32x4_t = vld1q_u32(inner_state.as_ptr().add(4));
        let base_bytes: usize = SHA256_BLOCK_LEN + prefix_bytes;
        let l0: usize = tails[0].len();
        let l1: usize = tails[1].len();
        let l2: usize = tails[2].len();
        let l3: usize = tails[3].len();
        let mut st: [(uint32x4_t, uint32x4_t); 4] = if ((l0 ^ l1) | (l1 ^ l2) | (l2 ^ l3)) == 0 {
            let bits: u64 = ((base_bytes + l0) as u64).wrapping_mul(8);
            let zero64: uint64x2_t = vdupq_n_u64(0);
            let w3_len: uint32x4_t =
                vreinterpretq_u32_u64(vsetq_lane_u64(bits.rotate_left(32), zero64, 1));
            if (32..48).contains(&l0) {
                let rem: usize = l0 - 32;
                let shuf: uint8x16_t = vld1q_u8(SHA256_TAIL_SHUF_16.get_unchecked(rem).as_ptr());
                let pad: uint8x16_t = vld1q_u8(SHA256_TAIL_PAD80_16.get_unchecked(rem).as_ptr());
                let last_off: usize = l0 - 16;
                let p0: *const u8 = tails[0].as_ptr();
                let p1: *const u8 = tails[1].as_ptr();
                let p2: *const u8 = tails[2].as_ptr();
                let p3: *const u8 = tails[3].as_ptr();
                sha256_block_quad_shared_regs_aarch64(
                    (in_abcd, in_efgh),
                    [
                        [
                            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p0))),
                            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p0.add(16)))),
                            vreinterpretq_u32_u8(vorrq_u8(
                                vqtbl1q_u8(vld1q_u8(p0.add(last_off)), shuf),
                                pad,
                            )),
                            w3_len,
                        ],
                        [
                            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p1))),
                            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p1.add(16)))),
                            vreinterpretq_u32_u8(vorrq_u8(
                                vqtbl1q_u8(vld1q_u8(p1.add(last_off)), shuf),
                                pad,
                            )),
                            w3_len,
                        ],
                        [
                            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p2))),
                            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p2.add(16)))),
                            vreinterpretq_u32_u8(vorrq_u8(
                                vqtbl1q_u8(vld1q_u8(p2.add(last_off)), shuf),
                                pad,
                            )),
                            w3_len,
                        ],
                        [
                            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p3))),
                            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p3.add(16)))),
                            vreinterpretq_u32_u8(vorrq_u8(
                                vqtbl1q_u8(vld1q_u8(p3.add(last_off)), shuf),
                                pad,
                            )),
                            w3_len,
                        ],
                    ],
                    k_ptr,
                )
            } else if l0 < 16 {
                let mut s: [(uint32x4_t, uint32x4_t); 4] = [(in_abcd, in_efgh); 4];
                sha256_block_quad_short16_aarch64(
                    &mut s,
                    [
                        [
                            sha256_pack_partial_16_aarch64(tails[0].as_ptr(), l0),
                            w3_len,
                        ],
                        [
                            sha256_pack_partial_16_aarch64(tails[1].as_ptr(), l0),
                            w3_len,
                        ],
                        [
                            sha256_pack_partial_16_aarch64(tails[2].as_ptr(), l0),
                            w3_len,
                        ],
                        [
                            sha256_pack_partial_16_aarch64(tails[3].as_ptr(), l0),
                            w3_len,
                        ],
                    ],
                    k_ptr,
                );
                s
            } else if l0 < 32 {
                let rem: usize = l0 - 16;
                let shuf: uint8x16_t = vld1q_u8(SHA256_TAIL_SHUF_16.get_unchecked(rem).as_ptr());
                let pad: uint8x16_t = vld1q_u8(SHA256_TAIL_PAD80_16.get_unchecked(rem).as_ptr());
                let last_off: usize = l0 - 16;
                let p0: *const u8 = tails[0].as_ptr();
                let p1: *const u8 = tails[1].as_ptr();
                let p2: *const u8 = tails[2].as_ptr();
                let p3: *const u8 = tails[3].as_ptr();
                let mut s: [(uint32x4_t, uint32x4_t); 4] = [(in_abcd, in_efgh); 4];
                sha256_block_quad_short32_aarch64(
                    &mut s,
                    [
                        [
                            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p0))),
                            vreinterpretq_u32_u8(vorrq_u8(
                                vqtbl1q_u8(vld1q_u8(p0.add(last_off)), shuf),
                                pad,
                            )),
                            w3_len,
                        ],
                        [
                            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p1))),
                            vreinterpretq_u32_u8(vorrq_u8(
                                vqtbl1q_u8(vld1q_u8(p1.add(last_off)), shuf),
                                pad,
                            )),
                            w3_len,
                        ],
                        [
                            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p2))),
                            vreinterpretq_u32_u8(vorrq_u8(
                                vqtbl1q_u8(vld1q_u8(p2.add(last_off)), shuf),
                                pad,
                            )),
                            w3_len,
                        ],
                        [
                            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p3))),
                            vreinterpretq_u32_u8(vorrq_u8(
                                vqtbl1q_u8(vld1q_u8(p3.add(last_off)), shuf),
                                pad,
                            )),
                            w3_len,
                        ],
                    ],
                    k_ptr,
                );
                s
            } else {
                sha256_block_quad_shared_regs_aarch64(
                    (in_abcd, in_efgh),
                    [
                        sha256_load_padded_short_aarch64(tails[0], bits),
                        sha256_load_padded_short_aarch64(tails[1], bits),
                        sha256_load_padded_short_aarch64(tails[2], bits),
                        sha256_load_padded_short_aarch64(tails[3], bits),
                    ],
                    k_ptr,
                )
            }
        } else {
            let bits: [u64; 4] = [
                ((base_bytes + l0) as u64).wrapping_mul(8),
                ((base_bytes + l1) as u64).wrapping_mul(8),
                ((base_bytes + l2) as u64).wrapping_mul(8),
                ((base_bytes + l3) as u64).wrapping_mul(8),
            ];
            sha256_block_quad_shared_regs_aarch64(
                (in_abcd, in_efgh),
                [
                    sha256_load_padded_short_aarch64(tails[0], bits[0]),
                    sha256_load_padded_short_aarch64(tails[1], bits[1]),
                    sha256_load_padded_short_aarch64(tails[2], bits[2]),
                    sha256_load_padded_short_aarch64(tails[3], bits[3]),
                ],
                k_ptr,
            )
        };
        let out_abcd: uint32x4_t = vld1q_u32(outer_state.as_ptr());
        let out_efgh: uint32x4_t = vld1q_u32(outer_state.as_ptr().add(4));
        let finals: [(uint32x4_t, uint32x4_t); 4] =
            sha256_block_quad_outer_aarch64((out_abcd, out_efgh), st, k_ptr);
        let _: &mut [(uint32x4_t, uint32x4_t); 4] = &mut st;
        b64url_encode_sig_quad_regs_with_luts_aarch64(finals, out_ptrs, luts);
    }
}

/// Compresses four SHA-256 blocks sharing `w0..w1` AND constant `w3_c` across all four lanes, saving 3 NEON registers and 3 vector adds in rounds `8..16`.
///
/// # Arguments
///
/// - `(uint32x4_t, uint32x4_t)` - Block initial `(abcd, efgh)` state before round 0.
/// - `Sha256W01Pre` - Precomputed 8-round state for shared `w0..w1`.
/// - `[uint32x4_t; 4]` - Four distinct `w2` message vectors.
/// - `uint32x4_t` - Shared constant `w3_c` vector across all four lanes.
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `[(uint32x4_t, uint32x4_t); 4]` - Four updated `(abcd, efgh)` state pairs.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
unsafe fn sha256_block_quad_shared_w01_constw3_aarch64(
    init: (uint32x4_t, uint32x4_t),
    pre: Sha256W01Pre,
    w2s: [uint32x4_t; 4],
    w3_c: uint32x4_t,
    k_ptr: *const u32,
) -> [(uint32x4_t, uint32x4_t); 4] {
    let (abcd_init, efgh_init): (uint32x4_t, uint32x4_t) = init;
    let (s8_abcd, s8_efgh, w1_sh, su0_0): Sha256W01Pre = pre;
    let [mut a2, mut b2, mut c2, mut d2]: [uint32x4_t; 4] = w2s;
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `k_ptr` points to 64 `u32` constants.
    unsafe {
        let mut a_abcd: uint32x4_t = s8_abcd;
        let mut a_efgh: uint32x4_t = s8_efgh;
        let mut b_abcd: uint32x4_t = s8_abcd;
        let mut b_efgh: uint32x4_t = s8_efgh;
        let mut c_abcd: uint32x4_t = s8_abcd;
        let mut c_efgh: uint32x4_t = s8_efgh;
        let mut d_abcd: uint32x4_t = s8_abcd;
        let mut d_efgh: uint32x4_t = s8_efgh;
        let mut a0: uint32x4_t = vsha256su1q_u32(su0_0, a2, w3_c);
        let mut b0: uint32x4_t = vsha256su1q_u32(su0_0, b2, w3_c);
        let mut c0: uint32x4_t = vsha256su1q_u32(su0_0, c2, w3_c);
        let mut d0: uint32x4_t = vsha256su1q_u32(su0_0, d2, w3_c);
        let mut a1: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(w1_sh, a2), w3_c, a0);
        let mut b1: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(w1_sh, b2), w3_c, b0);
        let mut c1: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(w1_sh, c2), w3_c, c0);
        let mut d1: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(w1_sh, d2), w3_c, d0);
        let k2: uint32x4_t = vld1q_u32(k_ptr.add(8));
        let wka2: uint32x4_t = vaddq_u32(a2, k2);
        let wkb2: uint32x4_t = vaddq_u32(b2, k2);
        let ta2: uint32x4_t = a_abcd;
        let tb2: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka2);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb2);
        a_efgh = vsha256h2q_u32(a_efgh, ta2, wka2);
        b_efgh = vsha256h2q_u32(b_efgh, tb2, wkb2);
        let wkc2: uint32x4_t = vaddq_u32(c2, k2);
        let wkd2: uint32x4_t = vaddq_u32(d2, k2);
        let tc2: uint32x4_t = c_abcd;
        let td2: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc2);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd2);
        c_efgh = vsha256h2q_u32(c_efgh, tc2, wkc2);
        d_efgh = vsha256h2q_u32(d_efgh, td2, wkd2);
        a2 = vsha256su1q_u32(vsha256su0q_u32(a2, w3_c), a0, a1);
        b2 = vsha256su1q_u32(vsha256su0q_u32(b2, w3_c), b0, b1);
        c2 = vsha256su1q_u32(vsha256su0q_u32(c2, w3_c), c0, c1);
        d2 = vsha256su1q_u32(vsha256su0q_u32(d2, w3_c), d0, d1);
        let wk3: uint32x4_t = vaddq_u32(w3_c, vld1q_u32(k_ptr.add(12)));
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
        let mut a3: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(w3_c, a0), a1, a2);
        let mut b3: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(w3_c, b0), b1, b2);
        let mut c3: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(w3_c, c0), c1, c2);
        let mut d3: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(w3_c, d0), d1, d2);
        let mut round_group: usize = 16;
        while round_group < 48 {
            let kr0: uint32x4_t = vld1q_u32(k_ptr.add(round_group));
            let wka0: uint32x4_t = vaddq_u32(a0, kr0);
            let wkb0: uint32x4_t = vaddq_u32(b0, kr0);
            let ta0: uint32x4_t = a_abcd;
            let tb0: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka0);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb0);
            a_efgh = vsha256h2q_u32(a_efgh, ta0, wka0);
            b_efgh = vsha256h2q_u32(b_efgh, tb0, wkb0);
            let wkc0: uint32x4_t = vaddq_u32(c0, kr0);
            let wkd0: uint32x4_t = vaddq_u32(d0, kr0);
            let tc0: uint32x4_t = c_abcd;
            let td0: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc0);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd0);
            c_efgh = vsha256h2q_u32(c_efgh, tc0, wkc0);
            d_efgh = vsha256h2q_u32(d_efgh, td0, wkd0);
            a0 = vsha256su1q_u32(vsha256su0q_u32(a0, a1), a2, a3);
            b0 = vsha256su1q_u32(vsha256su0q_u32(b0, b1), b2, b3);
            c0 = vsha256su1q_u32(vsha256su0q_u32(c0, c1), c2, c3);
            d0 = vsha256su1q_u32(vsha256su0q_u32(d0, d1), d2, d3);
            let kr1: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 4));
            let wka1: uint32x4_t = vaddq_u32(a1, kr1);
            let wkb1: uint32x4_t = vaddq_u32(b1, kr1);
            let ta1: uint32x4_t = a_abcd;
            let tb1: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka1);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb1);
            a_efgh = vsha256h2q_u32(a_efgh, ta1, wka1);
            b_efgh = vsha256h2q_u32(b_efgh, tb1, wkb1);
            let wkc1: uint32x4_t = vaddq_u32(c1, kr1);
            let wkd1: uint32x4_t = vaddq_u32(d1, kr1);
            let tc1: uint32x4_t = c_abcd;
            let td1: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc1);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd1);
            c_efgh = vsha256h2q_u32(c_efgh, tc1, wkc1);
            d_efgh = vsha256h2q_u32(d_efgh, td1, wkd1);
            a1 = vsha256su1q_u32(vsha256su0q_u32(a1, a2), a3, a0);
            b1 = vsha256su1q_u32(vsha256su0q_u32(b1, b2), b3, b0);
            c1 = vsha256su1q_u32(vsha256su0q_u32(c1, c2), c3, c0);
            d1 = vsha256su1q_u32(vsha256su0q_u32(d1, d2), d3, d0);
            let kr2: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 8));
            let wka2r: uint32x4_t = vaddq_u32(a2, kr2);
            let wkb2r: uint32x4_t = vaddq_u32(b2, kr2);
            let ta2r: uint32x4_t = a_abcd;
            let tb2r: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka2r);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb2r);
            a_efgh = vsha256h2q_u32(a_efgh, ta2r, wka2r);
            b_efgh = vsha256h2q_u32(b_efgh, tb2r, wkb2r);
            let wkc2r: uint32x4_t = vaddq_u32(c2, kr2);
            let wkd2r: uint32x4_t = vaddq_u32(d2, kr2);
            let tc2r: uint32x4_t = c_abcd;
            let td2r: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc2r);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd2r);
            c_efgh = vsha256h2q_u32(c_efgh, tc2r, wkc2r);
            d_efgh = vsha256h2q_u32(d_efgh, td2r, wkd2r);
            a2 = vsha256su1q_u32(vsha256su0q_u32(a2, a3), a0, a1);
            b2 = vsha256su1q_u32(vsha256su0q_u32(b2, b3), b0, b1);
            c2 = vsha256su1q_u32(vsha256su0q_u32(c2, c3), c0, c1);
            d2 = vsha256su1q_u32(vsha256su0q_u32(d2, d3), d0, d1);
            let kr3: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 12));
            let wka3r: uint32x4_t = vaddq_u32(a3, kr3);
            let wkb3r: uint32x4_t = vaddq_u32(b3, kr3);
            let ta3r: uint32x4_t = a_abcd;
            let tb3r: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka3r);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb3r);
            a_efgh = vsha256h2q_u32(a_efgh, ta3r, wka3r);
            b_efgh = vsha256h2q_u32(b_efgh, tb3r, wkb3r);
            let wkc3r: uint32x4_t = vaddq_u32(c3, kr3);
            let wkd3r: uint32x4_t = vaddq_u32(d3, kr3);
            let tc3r: uint32x4_t = c_abcd;
            let td3r: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc3r);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd3r);
            c_efgh = vsha256h2q_u32(c_efgh, tc3r, wkc3r);
            d_efgh = vsha256h2q_u32(d_efgh, td3r, wkd3r);
            a3 = vsha256su1q_u32(vsha256su0q_u32(a3, a0), a1, a2);
            b3 = vsha256su1q_u32(vsha256su0q_u32(b3, b0), b1, b2);
            c3 = vsha256su1q_u32(vsha256su0q_u32(c3, c0), c1, c2);
            d3 = vsha256su1q_u32(vsha256su0q_u32(d3, d0), d1, d2);
            round_group += 16;
        }
        let k12: uint32x4_t = vld1q_u32(k_ptr.add(48));
        let wka12: uint32x4_t = vaddq_u32(a0, k12);
        let wkb12: uint32x4_t = vaddq_u32(b0, k12);
        let wkc12: uint32x4_t = vaddq_u32(c0, k12);
        let wkd12: uint32x4_t = vaddq_u32(d0, k12);
        let ta12: uint32x4_t = a_abcd;
        let tb12: uint32x4_t = b_abcd;
        let tc12: uint32x4_t = c_abcd;
        let td12: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka12);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb12);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc12);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd12);
        a_efgh = vsha256h2q_u32(a_efgh, ta12, wka12);
        b_efgh = vsha256h2q_u32(b_efgh, tb12, wkb12);
        c_efgh = vsha256h2q_u32(c_efgh, tc12, wkc12);
        d_efgh = vsha256h2q_u32(d_efgh, td12, wkd12);
        let k13: uint32x4_t = vld1q_u32(k_ptr.add(52));
        let wka13: uint32x4_t = vaddq_u32(a1, k13);
        let wkb13: uint32x4_t = vaddq_u32(b1, k13);
        let wkc13: uint32x4_t = vaddq_u32(c1, k13);
        let wkd13: uint32x4_t = vaddq_u32(d1, k13);
        let ta13: uint32x4_t = a_abcd;
        let tb13: uint32x4_t = b_abcd;
        let tc13: uint32x4_t = c_abcd;
        let td13: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka13);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb13);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc13);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd13);
        a_efgh = vsha256h2q_u32(a_efgh, ta13, wka13);
        b_efgh = vsha256h2q_u32(b_efgh, tb13, wkb13);
        c_efgh = vsha256h2q_u32(c_efgh, tc13, wkc13);
        d_efgh = vsha256h2q_u32(d_efgh, td13, wkd13);
        let k14: uint32x4_t = vld1q_u32(k_ptr.add(56));
        let wka14: uint32x4_t = vaddq_u32(a2, k14);
        let wkb14: uint32x4_t = vaddq_u32(b2, k14);
        let wkc14: uint32x4_t = vaddq_u32(c2, k14);
        let wkd14: uint32x4_t = vaddq_u32(d2, k14);
        let ta14: uint32x4_t = a_abcd;
        let tb14: uint32x4_t = b_abcd;
        let tc14: uint32x4_t = c_abcd;
        let td14: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka14);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb14);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc14);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd14);
        a_efgh = vsha256h2q_u32(a_efgh, ta14, wka14);
        b_efgh = vsha256h2q_u32(b_efgh, tb14, wkb14);
        c_efgh = vsha256h2q_u32(c_efgh, tc14, wkc14);
        d_efgh = vsha256h2q_u32(d_efgh, td14, wkd14);
        let k15: uint32x4_t = vld1q_u32(k_ptr.add(60));
        let wka15: uint32x4_t = vaddq_u32(a3, k15);
        let wkb15: uint32x4_t = vaddq_u32(b3, k15);
        let wkc15: uint32x4_t = vaddq_u32(c3, k15);
        let wkd15: uint32x4_t = vaddq_u32(d3, k15);
        let ta15: uint32x4_t = a_abcd;
        let tb15: uint32x4_t = b_abcd;
        let tc15: uint32x4_t = c_abcd;
        let td15: uint32x4_t = d_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka15);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb15);
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc15);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd15);
        a_efgh = vsha256h2q_u32(a_efgh, ta15, wka15);
        b_efgh = vsha256h2q_u32(b_efgh, tb15, wkb15);
        c_efgh = vsha256h2q_u32(c_efgh, tc15, wkc15);
        d_efgh = vsha256h2q_u32(d_efgh, td15, wkd15);
        [
            (vaddq_u32(a_abcd, abcd_init), vaddq_u32(a_efgh, efgh_init)),
            (vaddq_u32(b_abcd, abcd_init), vaddq_u32(b_efgh, efgh_init)),
            (vaddq_u32(c_abcd, abcd_init), vaddq_u32(c_efgh, efgh_init)),
            (vaddq_u32(d_abcd, abcd_init), vaddq_u32(d_efgh, efgh_init)),
        ]
    }
}

/// Encodes and signs groups of four equal-length short subjects (`16..=22` with `raw_l <= 24` and single-block tail `< 56`) directly in NEON registers, fusing JSON escape checks, Base64URL encoding, `w0`-precomputed single-block inner SHA-256, outer HMAC, and signature Base64URL encoding without stack staging or output reloads.
///
/// # Arguments
///
/// - `&[S]` - Subject slice (`len >= 4`).
/// - `(&[u32; 8], &[u32; 8])` - `(prefix_inner_state, outer_state)` HMAC midstates.
/// - `FlatUniformPrefixInfo<'_>` - `(b64_prefix, rem_raw, prefix_byte_off, b64_prefix_len, rem_raw_len)`.
/// - `usize` - Uniform subject byte length (`16..=22`).
/// - `&mut Vec<u8>` - Pre-reserved flat output byte buffer.
/// - `&mut Vec<Range<usize>>` - Pre-reserved per-token byte range vector.
///
/// # Returns
///
/// - `usize` - Number of leading subjects encoded and signed in groups of four.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[inline(never)]
pub(crate) unsafe fn encode_sign_flat_uniform_w0_short56_aarch64<S>(
    subjects: &[S],
    hmac_states: (&[u32; 8], &[u32; 8]),
    prefix_info: FlatUniformPrefixInfo<'_>,
    sub_len: usize,
    out_buf: &mut Vec<u8>,
    out_ranges: &mut Vec<Range<usize>>,
) -> usize
where
    S: AsRef<str>,
{
    let (prefix_inner_state, outer_state): (&[u32; 8], &[u32; 8]) = hmac_states;
    let (b64_prefix, rem_raw, prefix_byte_off, b64_prefix_len, rem_raw_len): (
        &[u8; BATCH_B64_PREFIX_BUF_LEN],
        &[u8; 2],
        usize,
        usize,
        usize,
    ) = prefix_info;
    let raw_l: usize = rem_raw_len + sub_len + JSON_SUB_LAST_SUFFIX.len();
    let rem3: usize = raw_l % 3;
    let enc_len: usize = (raw_l / 3) * 4 + if rem3 == 0 { 0 } else { rem3 + 1 };
    let signed_l: usize = b64_prefix_len + enc_len;
    let stride: usize = signed_l + 1 + HS256_SIGNATURE_B64_LEN;
    let prefix_rem: usize = b64_prefix_len - prefix_byte_off;
    let tail_len: usize = prefix_rem + enc_len;
    let pref1: usize = prefix_rem - 16;
    let e0_in_w1: usize = 16 - pref1;
    let k: usize = rem_raw_len + sub_len - 12;
    let mut shuf_r0_arr: [u8; 16] = [0x80u8; 16];
    let mut rem_lo_arr: [u8; 16] = [0u8; 16];
    let mut shuf_r1_arr: [u8; 16] = [0x80u8; 16];
    let mut suf_r1_arr: [u8; 16] = [0u8; 16];
    let mut shuf_w1_arr: [u8; 16] = [0u8; 16];
    let mut shuf_w2_arr: [u8; 16] = [0x80u8; 16];
    let mut shuf_w3_arr: [u8; 16] = [0x80u8; 16];
    let is_ge48: bool = tail_len >= 48;
    let rem2_b: usize = if is_ge48 { 16 } else { tail_len - 32 };
    let rem3_b: usize = if is_ge48 { tail_len - 48 } else { 0 };
    let mut j: usize = 0;
    while j < 16 {
        if j < rem_raw_len {
            rem_lo_arr[j] = rem_raw[j];
        } else {
            shuf_r0_arr[j] = (j - rem_raw_len) as u8;
        }
        if j < k {
            shuf_r1_arr[j] = (16 - k + j) as u8;
        }
        let orig: usize = j ^ 3;
        shuf_w1_arr[j] = if orig < pref1 {
            orig as u8
        } else {
            (16 + orig - pref1) as u8
        };
        if orig < rem2_b {
            shuf_w2_arr[j] = (e0_in_w1 + orig) as u8;
        }
        if orig < rem3_b {
            shuf_w3_arr[j] = (e0_in_w1 + orig) as u8;
        }
        j += 1;
    }
    suf_r1_arr[k] = JSON_SUB_LAST_SUFFIX[0];
    suf_r1_arr[k + 1] = JSON_SUB_LAST_SUFFIX[1];
    // SAFETY: Caller guarantees ARMv8 `sha2`, `sub_len in 16..=22`, `raw_l <= 24`, `16 <= prefix_rem < 32`, `tail_len < 56`, and pre-reserved `out_buf`/`out_ranges`.
    unsafe {
        let shuf_r0: uint8x16_t = vld1q_u8(shuf_r0_arr.as_ptr());
        let rem_lo: uint8x16_t = vld1q_u8(rem_lo_arr.as_ptr());
        let shuf_r1: uint8x16_t = vld1q_u8(shuf_r1_arr.as_ptr());
        let suf_r1: uint8x16_t = vld1q_u8(suf_r1_arr.as_ptr());
        let shuf_w1: uint8x16_t = vld1q_u8(shuf_w1_arr.as_ptr());
        let shuf_w2: uint8x16_t = vld1q_u8(shuf_w2_arr.as_ptr());
        let shuf_w3: uint8x16_t = vld1q_u8(shuf_w3_arr.as_ptr());
        let bits: u64 = ((SHA256_BLOCK_LEN + signed_l) as u64).wrapping_mul(8);
        let w3_len_u8: uint8x16_t = vreinterpretq_u8_u32(vreinterpretq_u32_u64(vsetq_lane_u64(
            bits.rotate_left(32),
            vdupq_n_u64(0),
            1,
        )));
        let (pad_w2, pad_w3_len): (uint8x16_t, uint8x16_t) = if is_ge48 {
            (
                vdupq_n_u8(0),
                vorrq_u8(
                    vld1q_u8(SHA256_TAIL_PAD80_16.get_unchecked(rem3_b).as_ptr()),
                    w3_len_u8,
                ),
            )
        } else {
            (
                vld1q_u8(SHA256_TAIL_PAD80_16.get_unchecked(rem2_b).as_ptr()),
                w3_len_u8,
            )
        };
        let w1_pref_raw: uint8x16_t = vld1q_u8(b64_prefix.as_ptr().add(prefix_byte_off + 16));
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let in_state: (uint32x4_t, uint32x4_t) = (
            vld1q_u32(prefix_inner_state.as_ptr()),
            vld1q_u32(prefix_inner_state.as_ptr().add(4)),
        );
        let out_state: (uint32x4_t, uint32x4_t) = (
            vld1q_u32(outer_state.as_ptr()),
            vld1q_u32(outer_state.as_ptr().add(4)),
        );
        let w0_pre: Sha256W0Pre =
            sha256_precompute_w0_aarch64(in_state, b64_prefix.as_ptr().add(prefix_byte_off), k_ptr);
        let luts: NeonB64EncodeLuts = load_b64url_encode_luts_aarch64();
        let (shuf_b64, mask_even, mask_odd, shift_even, shift_odd, tbl): NeonB64EncodeLuts = luts;
        let vq: uint8x16_t = vdupq_n_u8(JSON_QUOTE);
        let vb: uint8x16_t = vdupq_n_u8(JSON_BACKSLASH);
        let vctrl: uint8x16_t = vdupq_n_u8(JSON_CONTROL_LIMIT);
        let mut has_w01: bool = false;
        let mut cached_a0: uint8x16_t = vdupq_n_u8(0);
        let mut cached_e0: uint8x16_t = vdupq_n_u8(0);
        let mut cached_w01_pre: Sha256W01Pre = (in_state.0, in_state.1, w0_pre.2, w0_pre.2);
        let len: usize = subjects.len();
        let tail_off: usize = sub_len - 16;
        let base_ptr: *mut u8 = out_buf.as_mut_ptr();
        let base_off: usize = out_buf.len();
        let mut cur_off: usize = base_off;
        let base_r_len: usize = out_ranges.len();
        let pref_src: *const u8 = b64_prefix.as_ptr();
        let mut i: usize = 0;
        while i + 4 <= len {
            let s0: &[u8] = subjects.get_unchecked(i).as_ref().as_bytes();
            let s1: &[u8] = subjects.get_unchecked(i + 1).as_ref().as_bytes();
            let s2: &[u8] = subjects.get_unchecked(i + 2).as_ref().as_bytes();
            let s3: &[u8] = subjects.get_unchecked(i + 3).as_ref().as_bytes();
            if ((s0.len() ^ sub_len)
                | (s1.len() ^ sub_len)
                | (s2.len() ^ sub_len)
                | (s3.len() ^ sub_len))
                != 0
            {
                break;
            }
            let a0: uint8x16_t = vld1q_u8(s0.as_ptr());
            let a1: uint8x16_t = vld1q_u8(s0.as_ptr().add(tail_off));
            let b0: uint8x16_t = vld1q_u8(s1.as_ptr());
            let b1: uint8x16_t = vld1q_u8(s1.as_ptr().add(tail_off));
            let c0: uint8x16_t = vld1q_u8(s2.as_ptr());
            let c1: uint8x16_t = vld1q_u8(s2.as_ptr().add(tail_off));
            let d0: uint8x16_t = vld1q_u8(s3.as_ptr());
            let d1: uint8x16_t = vld1q_u8(s3.as_ptr().add(tail_off));
            let shared_a0: bool = vmaxvq_u8(vorrq_u8(
                veorq_u8(a0, b0),
                vorrq_u8(veorq_u8(a0, c0), veorq_u8(a0, d0)),
            )) == 0;
            let (e0_0, e0_1, e0_2, e0_3): (uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t) =
                if shared_a0 {
                    let hit_w01: bool = has_w01 && vmaxvq_u8(veorq_u8(a0, cached_a0)) == 0;
                    let min_t: uint8x16_t = vminq_u8(vminq_u8(a1, b1), vminq_u8(c1, d1));
                    let min_chk: uint8x16_t = if hit_w01 { min_t } else { vminq_u8(min_t, a0) };
                    let h_t: uint8x16_t = vorrq_u8(
                        vorrq_u8(
                            vorrq_u8(vceqq_u8(a1, vq), vceqq_u8(a1, vb)),
                            vorrq_u8(vceqq_u8(b1, vq), vceqq_u8(b1, vb)),
                        ),
                        vorrq_u8(
                            vorrq_u8(vceqq_u8(c1, vq), vceqq_u8(c1, vb)),
                            vorrq_u8(vceqq_u8(d1, vq), vceqq_u8(d1, vb)),
                        ),
                    );
                    let h_chk: uint8x16_t = if hit_w01 {
                        h_t
                    } else {
                        vorrq_u8(h_t, vorrq_u8(vceqq_u8(a0, vq), vceqq_u8(a0, vb)))
                    };
                    if vmaxvq_u8(vorrq_u8(h_chk, vcltq_u8(min_chk, vctrl))) != 0 {
                        break;
                    }
                    if !hit_w01 {
                        cached_a0 = a0;
                        cached_e0 = b64url_encode_12_aarch64(
                            vorrq_u8(vqtbl1q_u8(a0, shuf_r0), rem_lo),
                            shuf_b64,
                            mask_even,
                            mask_odd,
                            shift_even,
                            shift_odd,
                            tbl,
                        );
                        let w1_sh: uint32x4_t = vreinterpretq_u32_u8(vqtbl2q_u8(
                            uint8x16x2_t(w1_pref_raw, cached_e0),
                            shuf_w1,
                        ));
                        let (s4_abcd, s4_efgh, w0_sh): Sha256W0Pre = w0_pre;
                        let wk1: uint32x4_t = vaddq_u32(w1_sh, vld1q_u32(k_ptr.add(4)));
                        let s8_abcd: uint32x4_t = vsha256hq_u32(s4_abcd, s4_efgh, wk1);
                        let s8_efgh: uint32x4_t = vsha256h2q_u32(s4_efgh, s4_abcd, wk1);
                        let su0_0: uint32x4_t = vsha256su0q_u32(w0_sh, w1_sh);
                        cached_w01_pre = (s8_abcd, s8_efgh, w1_sh, su0_0);
                        has_w01 = true;
                    }
                    (cached_e0, cached_e0, cached_e0, cached_e0)
                } else {
                    let min_all: uint8x16_t = vminq_u8(
                        vminq_u8(vminq_u8(a0, a1), vminq_u8(b0, b1)),
                        vminq_u8(vminq_u8(c0, c1), vminq_u8(d0, d1)),
                    );
                    let h: uint8x16_t = vorrq_u8(
                        vorrq_u8(
                            vorrq_u8(vceqq_u8(a0, vq), vceqq_u8(a0, vb)),
                            vorrq_u8(vceqq_u8(a1, vq), vceqq_u8(a1, vb)),
                        ),
                        vorrq_u8(
                            vorrq_u8(
                                vorrq_u8(vceqq_u8(b0, vq), vceqq_u8(b0, vb)),
                                vorrq_u8(vceqq_u8(b1, vq), vceqq_u8(b1, vb)),
                            ),
                            vorrq_u8(
                                vorrq_u8(
                                    vorrq_u8(vceqq_u8(c0, vq), vceqq_u8(c0, vb)),
                                    vorrq_u8(vceqq_u8(c1, vq), vceqq_u8(c1, vb)),
                                ),
                                vorrq_u8(
                                    vorrq_u8(vceqq_u8(d0, vq), vceqq_u8(d0, vb)),
                                    vorrq_u8(vceqq_u8(d1, vq), vceqq_u8(d1, vb)),
                                ),
                            ),
                        ),
                    );
                    if vmaxvq_u8(vorrq_u8(h, vcltq_u8(min_all, vctrl))) != 0 {
                        break;
                    }
                    (
                        b64url_encode_12_aarch64(
                            vorrq_u8(vqtbl1q_u8(a0, shuf_r0), rem_lo),
                            shuf_b64,
                            mask_even,
                            mask_odd,
                            shift_even,
                            shift_odd,
                            tbl,
                        ),
                        b64url_encode_12_aarch64(
                            vorrq_u8(vqtbl1q_u8(b0, shuf_r0), rem_lo),
                            shuf_b64,
                            mask_even,
                            mask_odd,
                            shift_even,
                            shift_odd,
                            tbl,
                        ),
                        b64url_encode_12_aarch64(
                            vorrq_u8(vqtbl1q_u8(c0, shuf_r0), rem_lo),
                            shuf_b64,
                            mask_even,
                            mask_odd,
                            shift_even,
                            shift_odd,
                            tbl,
                        ),
                        b64url_encode_12_aarch64(
                            vorrq_u8(vqtbl1q_u8(d0, shuf_r0), rem_lo),
                            shuf_b64,
                            mask_even,
                            mask_odd,
                            shift_even,
                            shift_odd,
                            tbl,
                        ),
                    )
                };
            let e1_0: uint8x16_t = b64url_encode_12_aarch64(
                vorrq_u8(vqtbl1q_u8(a1, shuf_r1), suf_r1),
                shuf_b64,
                mask_even,
                mask_odd,
                shift_even,
                shift_odd,
                tbl,
            );
            let e1_1: uint8x16_t = b64url_encode_12_aarch64(
                vorrq_u8(vqtbl1q_u8(b1, shuf_r1), suf_r1),
                shuf_b64,
                mask_even,
                mask_odd,
                shift_even,
                shift_odd,
                tbl,
            );
            let e1_2: uint8x16_t = b64url_encode_12_aarch64(
                vorrq_u8(vqtbl1q_u8(c1, shuf_r1), suf_r1),
                shuf_b64,
                mask_even,
                mask_odd,
                shift_even,
                shift_odd,
                tbl,
            );
            let e1_3: uint8x16_t = b64url_encode_12_aarch64(
                vorrq_u8(vqtbl1q_u8(d1, shuf_r1), suf_r1),
                shuf_b64,
                mask_even,
                mask_odd,
                shift_even,
                shift_odd,
                tbl,
            );
            let o0: usize = cur_off;
            let o1: usize = o0 + stride;
            let o2: usize = o1 + stride;
            let o3: usize = o2 + stride;
            let p0: *mut u8 = base_ptr.add(o0);
            let p1: *mut u8 = base_ptr.add(o1);
            let p2: *mut u8 = base_ptr.add(o2);
            let p3: *mut u8 = base_ptr.add(o3);
            copy_prefix_bytes_4_aarch64(pref_src, [p0, p1, p2, p3], b64_prefix_len);
            vst1q_u8(p0.add(b64_prefix_len), e0_0);
            vst1q_u8(p0.add(b64_prefix_len + 16), e1_0);
            *p0.add(signed_l) = JWT_DOT_BYTE;
            vst1q_u8(p1.add(b64_prefix_len), e0_1);
            vst1q_u8(p1.add(b64_prefix_len + 16), e1_1);
            *p1.add(signed_l) = JWT_DOT_BYTE;
            vst1q_u8(p2.add(b64_prefix_len), e0_2);
            vst1q_u8(p2.add(b64_prefix_len + 16), e1_2);
            *p2.add(signed_l) = JWT_DOT_BYTE;
            vst1q_u8(p3.add(b64_prefix_len), e0_3);
            vst1q_u8(p3.add(b64_prefix_len + 16), e1_3);
            *p3.add(signed_l) = JWT_DOT_BYTE;
            let st: [(uint32x4_t, uint32x4_t); 4] = if shared_a0 {
                let w2_0: uint32x4_t = vreinterpretq_u32_u8(vorrq_u8(
                    vqtbl2q_u8(uint8x16x2_t(e0_0, e1_0), shuf_w2),
                    pad_w2,
                ));
                let w2_1: uint32x4_t = vreinterpretq_u32_u8(vorrq_u8(
                    vqtbl2q_u8(uint8x16x2_t(e0_1, e1_1), shuf_w2),
                    pad_w2,
                ));
                let w2_2: uint32x4_t = vreinterpretq_u32_u8(vorrq_u8(
                    vqtbl2q_u8(uint8x16x2_t(e0_2, e1_2), shuf_w2),
                    pad_w2,
                ));
                let w2_3: uint32x4_t = vreinterpretq_u32_u8(vorrq_u8(
                    vqtbl2q_u8(uint8x16x2_t(e0_3, e1_3), shuf_w2),
                    pad_w2,
                ));
                if rem3_b == 0 {
                    sha256_block_quad_shared_w01_constw3_aarch64(
                        in_state,
                        cached_w01_pre,
                        [w2_0, w2_1, w2_2, w2_3],
                        vreinterpretq_u32_u8(pad_w3_len),
                        k_ptr,
                    )
                } else {
                    let [w3_0, w3_1, w3_2, w3_3]: [uint32x4_t; 4] = [
                        vreinterpretq_u32_u8(vorrq_u8(vqtbl1q_u8(e1_0, shuf_w3), pad_w3_len)),
                        vreinterpretq_u32_u8(vorrq_u8(vqtbl1q_u8(e1_1, shuf_w3), pad_w3_len)),
                        vreinterpretq_u32_u8(vorrq_u8(vqtbl1q_u8(e1_2, shuf_w3), pad_w3_len)),
                        vreinterpretq_u32_u8(vorrq_u8(vqtbl1q_u8(e1_3, shuf_w3), pad_w3_len)),
                    ];
                    sha256_block_quad_shared_w01_aarch64(
                        in_state,
                        cached_w01_pre,
                        [[w2_0, w3_0], [w2_1, w3_1], [w2_2, w3_2], [w2_3, w3_3]],
                        k_ptr,
                    )
                }
            } else {
                sha256_block_quad_shared_w0_cold_aarch64(
                    in_state,
                    w0_pre,
                    [
                        [
                            vreinterpretq_u32_u8(vqtbl2q_u8(
                                uint8x16x2_t(w1_pref_raw, e0_0),
                                shuf_w1,
                            )),
                            vreinterpretq_u32_u8(vorrq_u8(
                                vqtbl2q_u8(uint8x16x2_t(e0_0, e1_0), shuf_w2),
                                pad_w2,
                            )),
                            vreinterpretq_u32_u8(vorrq_u8(vqtbl1q_u8(e1_0, shuf_w3), pad_w3_len)),
                        ],
                        [
                            vreinterpretq_u32_u8(vqtbl2q_u8(
                                uint8x16x2_t(w1_pref_raw, e0_1),
                                shuf_w1,
                            )),
                            vreinterpretq_u32_u8(vorrq_u8(
                                vqtbl2q_u8(uint8x16x2_t(e0_1, e1_1), shuf_w2),
                                pad_w2,
                            )),
                            vreinterpretq_u32_u8(vorrq_u8(vqtbl1q_u8(e1_1, shuf_w3), pad_w3_len)),
                        ],
                        [
                            vreinterpretq_u32_u8(vqtbl2q_u8(
                                uint8x16x2_t(w1_pref_raw, e0_2),
                                shuf_w1,
                            )),
                            vreinterpretq_u32_u8(vorrq_u8(
                                vqtbl2q_u8(uint8x16x2_t(e0_2, e1_2), shuf_w2),
                                pad_w2,
                            )),
                            vreinterpretq_u32_u8(vorrq_u8(vqtbl1q_u8(e1_2, shuf_w3), pad_w3_len)),
                        ],
                        [
                            vreinterpretq_u32_u8(vqtbl2q_u8(
                                uint8x16x2_t(w1_pref_raw, e0_3),
                                shuf_w1,
                            )),
                            vreinterpretq_u32_u8(vorrq_u8(
                                vqtbl2q_u8(uint8x16x2_t(e0_3, e1_3), shuf_w2),
                                pad_w2,
                            )),
                            vreinterpretq_u32_u8(vorrq_u8(vqtbl1q_u8(e1_3, shuf_w3), pad_w3_len)),
                        ],
                    ],
                    k_ptr,
                )
            };
            let finals: [(uint32x4_t, uint32x4_t); 4] =
                sha256_block_quad_outer_aarch64(out_state, st, k_ptr);
            b64url_encode_sig_quad_regs_with_luts_aarch64(
                finals,
                [
                    p0.add(signed_l + 1),
                    p1.add(signed_l + 1),
                    p2.add(signed_l + 1),
                    p3.add(signed_l + 1),
                ],
                luts,
            );
            cur_off = o3 + stride;
            i += 4;
        }
        let r_ptr: *mut Range<usize> = out_ranges.as_mut_ptr().add(base_r_len);
        let mut ro: usize = base_off;
        let mut ri: usize = 0;
        while ri < i {
            let next_ro: usize = ro + stride;
            r_ptr.add(ri).write(ro..next_ro);
            ro = next_ro;
            ri += 1;
        }
        out_buf.set_len(cur_off);
        out_ranges.set_len(base_r_len + i);
        i
    }
}

/// Fused ARMv8 NEON + SHA-2 flat HS256 batch encoder for uniform-length subjects (`1..=22` bytes, `raw_l <= 24`) whose Base64URL tail fits in a single `w01`-shared SHA-256 block (`prefix_rem in 32..48`, `tail_len < 56`).
///
/// # Arguments
///
/// - `&[S]` - Subject slice (`len >= 4`).
/// - `(&[u32; 8], &[u32; 8])` - Precomputed `(prefix_inner_state, outer_state)` HMAC midstates.
/// - `FlatUniformPrefixInfo<'_>` - `(b64_prefix, rem_raw, prefix_byte_off, b64_prefix_len, rem_raw_len)` prefix descriptor.
/// - `usize` - Expected uniform subject byte length (`1 <= sub_len <= 22`).
/// - `&mut Vec<u8>` - Pre-reserved flat output buffer.
/// - `&mut Vec<Range<usize>>` - Pre-reserved per-token byte range vector.
///
/// # Returns
///
/// - `usize` - Number of leading subjects encoded and signed in groups of four.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[inline(never)]
pub(crate) unsafe fn encode_sign_flat_uniform_w01_short56_aarch64<S>(
    subjects: &[S],
    hmac_states: (&[u32; 8], &[u32; 8]),
    prefix_info: FlatUniformPrefixInfo<'_>,
    sub_len: usize,
    out_buf: &mut Vec<u8>,
    out_ranges: &mut Vec<Range<usize>>,
) -> usize
where
    S: AsRef<str>,
{
    let (prefix_inner_state, outer_state): (&[u32; 8], &[u32; 8]) = hmac_states;
    let (b64_prefix, rem_raw, prefix_byte_off, b64_prefix_len, rem_raw_len): (
        &[u8; BATCH_B64_PREFIX_BUF_LEN],
        &[u8; 2],
        usize,
        usize,
        usize,
    ) = prefix_info;
    let raw_l: usize = rem_raw_len + sub_len + JSON_SUB_LAST_SUFFIX.len();
    let rem3: usize = raw_l % 3;
    let enc_len: usize = (raw_l / 3) * 4 + if rem3 == 0 { 0 } else { rem3 + 1 };
    let signed_l: usize = b64_prefix_len + enc_len;
    let stride: usize = signed_l + 1 + HS256_SIGNATURE_B64_LEN;
    let prefix_rem: usize = b64_prefix_len - prefix_byte_off;
    let tail_len: usize = prefix_rem + enc_len;
    let pref2: usize = prefix_rem - 32;
    let e0_in_w2: usize = 16 - pref2;
    let is_ge48: bool = tail_len >= 48;
    let rem2_b: usize = if is_ge48 { 16 } else { tail_len - 32 };
    let rem3_b: usize = if is_ge48 { tail_len - 48 } else { 0 };
    let mut shuf_w2_arr: [u8; 16] = [0x80u8; 16];
    let mut shuf_w3_arr: [u8; 16] = [0x80u8; 16];
    let mut j: usize = 0;
    while j < 16 {
        let orig: usize = j ^ 3;
        if orig < rem2_b {
            shuf_w2_arr[j] = if orig < pref2 {
                orig as u8
            } else {
                (16 + orig - pref2) as u8
            };
        }
        if orig < rem3_b {
            shuf_w3_arr[j] = (e0_in_w2 + orig) as u8;
        }
        j += 1;
    }
    // SAFETY: Caller guarantees ARMv8 `sha2`, `1 <= sub_len <= 22`, `raw_l <= 24`, `32 <= prefix_rem < 48`, `tail_len < 56`, and pre-reserved `out_buf`/`out_ranges`.
    unsafe {
        let shuf_w2: uint8x16_t = vld1q_u8(shuf_w2_arr.as_ptr());
        let shuf_w3: uint8x16_t = vld1q_u8(shuf_w3_arr.as_ptr());
        let bits: u64 = ((SHA256_BLOCK_LEN + signed_l) as u64).wrapping_mul(8);
        let w3_len_u8: uint8x16_t = vreinterpretq_u8_u32(vreinterpretq_u32_u64(vsetq_lane_u64(
            bits.rotate_left(32),
            vdupq_n_u64(0),
            1,
        )));
        let (pad_w2, pad_w3_len): (uint8x16_t, uint8x16_t) = if is_ge48 {
            (
                vdupq_n_u8(0),
                vorrq_u8(
                    vld1q_u8(SHA256_TAIL_PAD80_16.get_unchecked(rem3_b).as_ptr()),
                    w3_len_u8,
                ),
            )
        } else {
            (
                vld1q_u8(SHA256_TAIL_PAD80_16.get_unchecked(rem2_b).as_ptr()),
                w3_len_u8,
            )
        };
        let w2_pref_raw: uint8x16_t = vld1q_u8(b64_prefix.as_ptr().add(prefix_byte_off + 32));
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let in_state: (uint32x4_t, uint32x4_t) = (
            vld1q_u32(prefix_inner_state.as_ptr()),
            vld1q_u32(prefix_inner_state.as_ptr().add(4)),
        );
        let out_state: (uint32x4_t, uint32x4_t) = (
            vld1q_u32(outer_state.as_ptr()),
            vld1q_u32(outer_state.as_ptr().add(4)),
        );
        let w01_pre: Sha256W01Pre = sha256_precompute_w01_aarch64(
            in_state,
            b64_prefix.as_ptr().add(prefix_byte_off),
            k_ptr,
        );
        let luts: NeonB64EncodeLuts = load_b64url_encode_luts_aarch64();
        let (shuf_b64, mask_even, mask_odd, shift_even, shift_odd, tbl): NeonB64EncodeLuts = luts;
        let len: usize = subjects.len();
        let base_ptr: *mut u8 = out_buf.as_mut_ptr();
        let mut cur_off: usize = out_buf.len();
        let base_r_len: usize = out_ranges.len();
        let mut r_ptr: *mut Range<usize> = out_ranges.as_mut_ptr().add(base_r_len);
        let mut raw_buf: [[u8; 32]; 4] = [[0u8; 32]; 4];
        let mut lane_init: usize = 0;
        while lane_init < 4 {
            let mut r: usize = 0;
            while r < rem_raw_len {
                raw_buf[lane_init][r] = rem_raw[r];
                r += 1;
            }
            raw_buf[lane_init][rem_raw_len + sub_len] = JSON_SUB_LAST_SUFFIX[0];
            raw_buf[lane_init][rem_raw_len + sub_len + 1] = JSON_SUB_LAST_SUFFIX[1];
            lane_init += 1;
        }
        let mut i: usize = 0;
        while i + 4 <= len {
            let s0: &[u8] = subjects.get_unchecked(i).as_ref().as_bytes();
            let s1: &[u8] = subjects.get_unchecked(i + 1).as_ref().as_bytes();
            let s2: &[u8] = subjects.get_unchecked(i + 2).as_ref().as_bytes();
            let s3: &[u8] = subjects.get_unchecked(i + 3).as_ref().as_bytes();
            if ((s0.len() ^ sub_len)
                | (s1.len() ^ sub_len)
                | (s2.len() ^ sub_len)
                | (s3.len() ^ sub_len))
                != 0
            {
                break;
            }
            if JwtTlsScratch::needs_json_escape(s0)
                || JwtTlsScratch::needs_json_escape(s1)
                || JwtTlsScratch::needs_json_escape(s2)
                || JwtTlsScratch::needs_json_escape(s3)
            {
                break;
            }
            copy_short_bytes(
                s0.as_ptr(),
                raw_buf[0].as_mut_ptr().add(rem_raw_len),
                sub_len,
            );
            copy_short_bytes(
                s1.as_ptr(),
                raw_buf[1].as_mut_ptr().add(rem_raw_len),
                sub_len,
            );
            copy_short_bytes(
                s2.as_ptr(),
                raw_buf[2].as_mut_ptr().add(rem_raw_len),
                sub_len,
            );
            copy_short_bytes(
                s3.as_ptr(),
                raw_buf[3].as_mut_ptr().add(rem_raw_len),
                sub_len,
            );
            let e0_0: uint8x16_t = b64url_encode_12_aarch64(
                vld1q_u8(raw_buf[0].as_ptr()),
                shuf_b64,
                mask_even,
                mask_odd,
                shift_even,
                shift_odd,
                tbl,
            );
            let e1_0: uint8x16_t = b64url_encode_12_aarch64(
                vld1q_u8(raw_buf[0].as_ptr().add(12)),
                shuf_b64,
                mask_even,
                mask_odd,
                shift_even,
                shift_odd,
                tbl,
            );
            let e0_1: uint8x16_t = b64url_encode_12_aarch64(
                vld1q_u8(raw_buf[1].as_ptr()),
                shuf_b64,
                mask_even,
                mask_odd,
                shift_even,
                shift_odd,
                tbl,
            );
            let e1_1: uint8x16_t = b64url_encode_12_aarch64(
                vld1q_u8(raw_buf[1].as_ptr().add(12)),
                shuf_b64,
                mask_even,
                mask_odd,
                shift_even,
                shift_odd,
                tbl,
            );
            let e0_2: uint8x16_t = b64url_encode_12_aarch64(
                vld1q_u8(raw_buf[2].as_ptr()),
                shuf_b64,
                mask_even,
                mask_odd,
                shift_even,
                shift_odd,
                tbl,
            );
            let e1_2: uint8x16_t = b64url_encode_12_aarch64(
                vld1q_u8(raw_buf[2].as_ptr().add(12)),
                shuf_b64,
                mask_even,
                mask_odd,
                shift_even,
                shift_odd,
                tbl,
            );
            let e0_3: uint8x16_t = b64url_encode_12_aarch64(
                vld1q_u8(raw_buf[3].as_ptr()),
                shuf_b64,
                mask_even,
                mask_odd,
                shift_even,
                shift_odd,
                tbl,
            );
            let e1_3: uint8x16_t = b64url_encode_12_aarch64(
                vld1q_u8(raw_buf[3].as_ptr().add(12)),
                shuf_b64,
                mask_even,
                mask_odd,
                shift_even,
                shift_odd,
                tbl,
            );
            let o0: usize = cur_off;
            let o1: usize = o0 + stride;
            let o2: usize = o1 + stride;
            let o3: usize = o2 + stride;
            let p0: *mut u8 = base_ptr.add(o0);
            let p1: *mut u8 = base_ptr.add(o1);
            let p2: *mut u8 = base_ptr.add(o2);
            let p3: *mut u8 = base_ptr.add(o3);
            copy_prefix_bytes_4_aarch64(b64_prefix.as_ptr(), [p0, p1, p2, p3], b64_prefix_len);
            vst1q_u8(p0.add(b64_prefix_len), e0_0);
            if enc_len > 16 {
                vst1q_u8(p0.add(b64_prefix_len + 16), e1_0);
            }
            *p0.add(signed_l) = JWT_DOT_BYTE;
            vst1q_u8(p1.add(b64_prefix_len), e0_1);
            if enc_len > 16 {
                vst1q_u8(p1.add(b64_prefix_len + 16), e1_1);
            }
            *p1.add(signed_l) = JWT_DOT_BYTE;
            vst1q_u8(p2.add(b64_prefix_len), e0_2);
            if enc_len > 16 {
                vst1q_u8(p2.add(b64_prefix_len + 16), e1_2);
            }
            *p2.add(signed_l) = JWT_DOT_BYTE;
            vst1q_u8(p3.add(b64_prefix_len), e0_3);
            if enc_len > 16 {
                vst1q_u8(p3.add(b64_prefix_len + 16), e1_3);
            }
            *p3.add(signed_l) = JWT_DOT_BYTE;
            let st: [(uint32x4_t, uint32x4_t); 4] = sha256_block_quad_shared_w01_aarch64(
                in_state,
                w01_pre,
                [
                    [
                        vreinterpretq_u32_u8(vorrq_u8(
                            vqtbl2q_u8(uint8x16x2_t(w2_pref_raw, e0_0), shuf_w2),
                            pad_w2,
                        )),
                        vreinterpretq_u32_u8(vorrq_u8(
                            vqtbl2q_u8(uint8x16x2_t(e0_0, e1_0), shuf_w3),
                            pad_w3_len,
                        )),
                    ],
                    [
                        vreinterpretq_u32_u8(vorrq_u8(
                            vqtbl2q_u8(uint8x16x2_t(w2_pref_raw, e0_1), shuf_w2),
                            pad_w2,
                        )),
                        vreinterpretq_u32_u8(vorrq_u8(
                            vqtbl2q_u8(uint8x16x2_t(e0_1, e1_1), shuf_w3),
                            pad_w3_len,
                        )),
                    ],
                    [
                        vreinterpretq_u32_u8(vorrq_u8(
                            vqtbl2q_u8(uint8x16x2_t(w2_pref_raw, e0_2), shuf_w2),
                            pad_w2,
                        )),
                        vreinterpretq_u32_u8(vorrq_u8(
                            vqtbl2q_u8(uint8x16x2_t(e0_2, e1_2), shuf_w3),
                            pad_w3_len,
                        )),
                    ],
                    [
                        vreinterpretq_u32_u8(vorrq_u8(
                            vqtbl2q_u8(uint8x16x2_t(w2_pref_raw, e0_3), shuf_w2),
                            pad_w2,
                        )),
                        vreinterpretq_u32_u8(vorrq_u8(
                            vqtbl2q_u8(uint8x16x2_t(e0_3, e1_3), shuf_w3),
                            pad_w3_len,
                        )),
                    ],
                ],
                k_ptr,
            );
            let finals: [(uint32x4_t, uint32x4_t); 4] =
                sha256_block_quad_outer_aarch64(out_state, st, k_ptr);
            b64url_encode_sig_quad_regs_with_luts_aarch64(
                finals,
                [
                    p0.add(signed_l + 1),
                    p1.add(signed_l + 1),
                    p2.add(signed_l + 1),
                    p3.add(signed_l + 1),
                ],
                luts,
            );
            cur_off = o3 + stride;
            r_ptr.write(o0..o1);
            r_ptr.add(1).write(o1..o2);
            r_ptr.add(2).write(o2..o3);
            r_ptr.add(3).write(o3..cur_off);
            r_ptr = r_ptr.add(4);
            i += 4;
        }
        out_buf.set_len(cur_off);
        out_ranges.set_len(base_r_len + i);
        i
    }
}

/// Ensures `out` contains at least `i + 4` initialized `JwtToken` slots with pre-reserved capacity `total_l`.
///
/// # Arguments
///
/// - `&mut Vec<JwtToken>` - Destination token buffer.
/// - `usize` - Current quad base index.
/// - `usize` - Required token byte capacity per slot.
/// - `u64` - Token expiration duration in seconds.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cold]
#[inline(never)]
fn ensure_jwt_token_quad_slots(
    out: &mut Vec<JwtToken>,
    i: usize,
    total_l: usize,
    expiration_seconds: u64,
) {
    out.truncate(i);
    out.reserve(4);
    let mut k: usize = 0;
    while k < 4 {
        out.push(JwtToken {
            token: String::with_capacity(total_l),
            token_type: clone_short_str(BEARER),
            expires_in: expiration_seconds,
        });
        k += 1;
    }
}

/// Fused ARMv8 NEON + SHA-2 `JwtToken` batch encoder for uniform-length subjects (`16..=22` bytes, `raw_l <= 24`) whose Base64URL tail fits in a single `w0`-shared SHA-256 block (`prefix_rem in 16..32`, `tail_len < 56`).
///
/// # Arguments
///
/// - `&[S]` - Subject slice (`len >= 4`).
/// - `(&[u32; 8], &[u32; 8])` - Precomputed `(prefix_inner_state, outer_state)` HMAC midstates.
/// - `FlatUniformPrefixInfo<'_>` - `(b64_prefix, rem_raw, prefix_byte_off, b64_prefix_len, rem_raw_len)` prefix descriptor.
/// - `(usize, u64)` - `(sub_len, expiration_seconds)` pair.
/// - `&mut Vec<JwtToken>` - Pre-reserved destination token vector.
///
/// # Returns
///
/// - `usize` - Number of leading subjects encoded and signed in groups of four.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[inline(never)]
pub(crate) unsafe fn encode_sign_tokens_uniform_w0_short56_aarch64<S>(
    subjects: &[S],
    hmac_states: (&[u32; 8], &[u32; 8]),
    prefix_info: FlatUniformPrefixInfo<'_>,
    sub_exp: (usize, u64),
    out: &mut Vec<JwtToken>,
) -> usize
where
    S: AsRef<str>,
{
    let (prefix_inner_state, outer_state): (&[u32; 8], &[u32; 8]) = hmac_states;
    let (b64_prefix, rem_raw, prefix_byte_off, b64_prefix_len, rem_raw_len): (
        &[u8; BATCH_B64_PREFIX_BUF_LEN],
        &[u8; 2],
        usize,
        usize,
        usize,
    ) = prefix_info;
    let (sub_len, expiration_seconds): (usize, u64) = sub_exp;
    let raw_l: usize = rem_raw_len + sub_len + JSON_SUB_LAST_SUFFIX.len();
    let rem3: usize = raw_l % 3;
    let enc_len: usize = (raw_l / 3) * 4 + if rem3 == 0 { 0 } else { rem3 + 1 };
    let signed_l: usize = b64_prefix_len + enc_len;
    let total_l: usize = signed_l + 1 + HS256_SIGNATURE_B64_LEN;
    let prefix_rem: usize = b64_prefix_len - prefix_byte_off;
    let tail_len: usize = prefix_rem + enc_len;
    let pref1: usize = prefix_rem - 16;
    let e0_in_w1: usize = 16 - pref1;
    let k: usize = rem_raw_len + sub_len - 12;
    let mut shuf_r0_arr: [u8; 16] = [0x80u8; 16];
    let mut rem_lo_arr: [u8; 16] = [0u8; 16];
    let mut shuf_r1_arr: [u8; 16] = [0x80u8; 16];
    let mut suf_r1_arr: [u8; 16] = [0u8; 16];
    let mut shuf_w1_arr: [u8; 16] = [0u8; 16];
    let mut shuf_w2_arr: [u8; 16] = [0x80u8; 16];
    let mut shuf_w3_arr: [u8; 16] = [0x80u8; 16];
    let is_ge48: bool = tail_len >= 48;
    let rem2_b: usize = if is_ge48 { 16 } else { tail_len - 32 };
    let rem3_b: usize = if is_ge48 { tail_len - 48 } else { 0 };
    let mut j: usize = 0;
    while j < 16 {
        if j < rem_raw_len {
            rem_lo_arr[j] = rem_raw[j];
        } else {
            shuf_r0_arr[j] = (j - rem_raw_len) as u8;
        }
        if j < k {
            shuf_r1_arr[j] = (16 - k + j) as u8;
        }
        let orig: usize = j ^ 3;
        shuf_w1_arr[j] = if orig < pref1 {
            orig as u8
        } else {
            (16 + orig - pref1) as u8
        };
        if orig < rem2_b {
            shuf_w2_arr[j] = (e0_in_w1 + orig) as u8;
        }
        if orig < rem3_b {
            shuf_w3_arr[j] = (e0_in_w1 + orig) as u8;
        }
        j += 1;
    }
    suf_r1_arr[k] = JSON_SUB_LAST_SUFFIX[0];
    suf_r1_arr[k + 1] = JSON_SUB_LAST_SUFFIX[1];
    // SAFETY: Caller guarantees ARMv8 `sha2`, `sub_len in 16..=22`, `raw_l <= 24`, `16 <= prefix_rem < 32`, and `tail_len < 56`.
    unsafe {
        let shuf_r0: uint8x16_t = vld1q_u8(shuf_r0_arr.as_ptr());
        let rem_lo: uint8x16_t = vld1q_u8(rem_lo_arr.as_ptr());
        let shuf_r1: uint8x16_t = vld1q_u8(shuf_r1_arr.as_ptr());
        let suf_r1: uint8x16_t = vld1q_u8(suf_r1_arr.as_ptr());
        let shuf_w1: uint8x16_t = vld1q_u8(shuf_w1_arr.as_ptr());
        let shuf_w2: uint8x16_t = vld1q_u8(shuf_w2_arr.as_ptr());
        let shuf_w3: uint8x16_t = vld1q_u8(shuf_w3_arr.as_ptr());
        let bits: u64 = ((SHA256_BLOCK_LEN + signed_l) as u64).wrapping_mul(8);
        let w3_len_u8: uint8x16_t = vreinterpretq_u8_u32(vreinterpretq_u32_u64(vsetq_lane_u64(
            bits.rotate_left(32),
            vdupq_n_u64(0),
            1,
        )));
        let (pad_w2, pad_w3_len): (uint8x16_t, uint8x16_t) = if is_ge48 {
            (
                vdupq_n_u8(0),
                vorrq_u8(
                    vld1q_u8(SHA256_TAIL_PAD80_16.get_unchecked(rem3_b).as_ptr()),
                    w3_len_u8,
                ),
            )
        } else {
            (
                vld1q_u8(SHA256_TAIL_PAD80_16.get_unchecked(rem2_b).as_ptr()),
                w3_len_u8,
            )
        };
        let w1_pref_raw: uint8x16_t = vld1q_u8(b64_prefix.as_ptr().add(prefix_byte_off + 16));
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let in_state: (uint32x4_t, uint32x4_t) = (
            vld1q_u32(prefix_inner_state.as_ptr()),
            vld1q_u32(prefix_inner_state.as_ptr().add(4)),
        );
        let out_state: (uint32x4_t, uint32x4_t) = (
            vld1q_u32(outer_state.as_ptr()),
            vld1q_u32(outer_state.as_ptr().add(4)),
        );
        let w0_pre: Sha256W0Pre =
            sha256_precompute_w0_aarch64(in_state, b64_prefix.as_ptr().add(prefix_byte_off), k_ptr);
        let luts: NeonB64EncodeLuts = load_b64url_encode_luts_aarch64();
        let (shuf_b64, mask_even, mask_odd, shift_even, shift_odd, tbl): NeonB64EncodeLuts = luts;
        let vq: uint8x16_t = vdupq_n_u8(JSON_QUOTE);
        let vb: uint8x16_t = vdupq_n_u8(JSON_BACKSLASH);
        let vctrl: uint8x16_t = vdupq_n_u8(JSON_CONTROL_LIMIT);
        let mut has_w01: bool = false;
        let mut cached_a0: uint8x16_t = vdupq_n_u8(0);
        let mut cached_e0: uint8x16_t = vdupq_n_u8(0);
        let mut cached_w01_pre: Sha256W01Pre = (in_state.0, in_state.1, w0_pre.2, w0_pre.2);
        let len: usize = subjects.len();
        let tail_off: usize = sub_len - 16;
        let mut i: usize = 0;
        while i + 4 <= len {
            let s0: &[u8] = subjects.get_unchecked(i).as_ref().as_bytes();
            let s1: &[u8] = subjects.get_unchecked(i + 1).as_ref().as_bytes();
            let s2: &[u8] = subjects.get_unchecked(i + 2).as_ref().as_bytes();
            let s3: &[u8] = subjects.get_unchecked(i + 3).as_ref().as_bytes();
            if ((s0.len() ^ sub_len)
                | (s1.len() ^ sub_len)
                | (s2.len() ^ sub_len)
                | (s3.len() ^ sub_len))
                != 0
            {
                break;
            }
            let a0: uint8x16_t = vld1q_u8(s0.as_ptr());
            let a1: uint8x16_t = vld1q_u8(s0.as_ptr().add(tail_off));
            let b0: uint8x16_t = vld1q_u8(s1.as_ptr());
            let b1: uint8x16_t = vld1q_u8(s1.as_ptr().add(tail_off));
            let c0: uint8x16_t = vld1q_u8(s2.as_ptr());
            let c1: uint8x16_t = vld1q_u8(s2.as_ptr().add(tail_off));
            let d0: uint8x16_t = vld1q_u8(s3.as_ptr());
            let d1: uint8x16_t = vld1q_u8(s3.as_ptr().add(tail_off));
            let shared_a0: bool = vmaxvq_u8(vorrq_u8(
                veorq_u8(a0, b0),
                vorrq_u8(veorq_u8(a0, c0), veorq_u8(a0, d0)),
            )) == 0;
            let (e0_0, e0_1, e0_2, e0_3): (uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t) =
                if shared_a0 {
                    let hit_w01: bool = has_w01 && vmaxvq_u8(veorq_u8(a0, cached_a0)) == 0;
                    let min_t: uint8x16_t = vminq_u8(vminq_u8(a1, b1), vminq_u8(c1, d1));
                    let min_chk: uint8x16_t = if hit_w01 { min_t } else { vminq_u8(min_t, a0) };
                    let h_t: uint8x16_t = vorrq_u8(
                        vorrq_u8(
                            vorrq_u8(vceqq_u8(a1, vq), vceqq_u8(a1, vb)),
                            vorrq_u8(vceqq_u8(b1, vq), vceqq_u8(b1, vb)),
                        ),
                        vorrq_u8(
                            vorrq_u8(vceqq_u8(c1, vq), vceqq_u8(c1, vb)),
                            vorrq_u8(vceqq_u8(d1, vq), vceqq_u8(d1, vb)),
                        ),
                    );
                    let h_chk: uint8x16_t = if hit_w01 {
                        h_t
                    } else {
                        vorrq_u8(h_t, vorrq_u8(vceqq_u8(a0, vq), vceqq_u8(a0, vb)))
                    };
                    if vmaxvq_u8(vorrq_u8(h_chk, vcltq_u8(min_chk, vctrl))) != 0 {
                        break;
                    }
                    if !hit_w01 {
                        cached_a0 = a0;
                        cached_e0 = b64url_encode_12_aarch64(
                            vorrq_u8(vqtbl1q_u8(a0, shuf_r0), rem_lo),
                            shuf_b64,
                            mask_even,
                            mask_odd,
                            shift_even,
                            shift_odd,
                            tbl,
                        );
                        let w1_sh: uint32x4_t = vreinterpretq_u32_u8(vqtbl2q_u8(
                            uint8x16x2_t(w1_pref_raw, cached_e0),
                            shuf_w1,
                        ));
                        let (s4_abcd, s4_efgh, w0_sh): Sha256W0Pre = w0_pre;
                        let wk1: uint32x4_t = vaddq_u32(w1_sh, vld1q_u32(k_ptr.add(4)));
                        let s8_abcd: uint32x4_t = vsha256hq_u32(s4_abcd, s4_efgh, wk1);
                        let s8_efgh: uint32x4_t = vsha256h2q_u32(s4_efgh, s4_abcd, wk1);
                        let su0_0: uint32x4_t = vsha256su0q_u32(w0_sh, w1_sh);
                        cached_w01_pre = (s8_abcd, s8_efgh, w1_sh, su0_0);
                        has_w01 = true;
                    }
                    (cached_e0, cached_e0, cached_e0, cached_e0)
                } else {
                    let min_all: uint8x16_t = vminq_u8(
                        vminq_u8(vminq_u8(a0, a1), vminq_u8(b0, b1)),
                        vminq_u8(vminq_u8(c0, c1), vminq_u8(d0, d1)),
                    );
                    let h: uint8x16_t = vorrq_u8(
                        vorrq_u8(
                            vorrq_u8(vceqq_u8(a0, vq), vceqq_u8(a0, vb)),
                            vorrq_u8(vceqq_u8(a1, vq), vceqq_u8(a1, vb)),
                        ),
                        vorrq_u8(
                            vorrq_u8(
                                vorrq_u8(vceqq_u8(b0, vq), vceqq_u8(b0, vb)),
                                vorrq_u8(vceqq_u8(b1, vq), vceqq_u8(b1, vb)),
                            ),
                            vorrq_u8(
                                vorrq_u8(
                                    vorrq_u8(vceqq_u8(c0, vq), vceqq_u8(c0, vb)),
                                    vorrq_u8(vceqq_u8(c1, vq), vceqq_u8(c1, vb)),
                                ),
                                vorrq_u8(
                                    vorrq_u8(vceqq_u8(d0, vq), vceqq_u8(d0, vb)),
                                    vorrq_u8(vceqq_u8(d1, vq), vceqq_u8(d1, vb)),
                                ),
                            ),
                        ),
                    );
                    if vmaxvq_u8(vorrq_u8(h, vcltq_u8(min_all, vctrl))) != 0 {
                        break;
                    }
                    (
                        b64url_encode_12_aarch64(
                            vorrq_u8(vqtbl1q_u8(a0, shuf_r0), rem_lo),
                            shuf_b64,
                            mask_even,
                            mask_odd,
                            shift_even,
                            shift_odd,
                            tbl,
                        ),
                        b64url_encode_12_aarch64(
                            vorrq_u8(vqtbl1q_u8(b0, shuf_r0), rem_lo),
                            shuf_b64,
                            mask_even,
                            mask_odd,
                            shift_even,
                            shift_odd,
                            tbl,
                        ),
                        b64url_encode_12_aarch64(
                            vorrq_u8(vqtbl1q_u8(c0, shuf_r0), rem_lo),
                            shuf_b64,
                            mask_even,
                            mask_odd,
                            shift_even,
                            shift_odd,
                            tbl,
                        ),
                        b64url_encode_12_aarch64(
                            vorrq_u8(vqtbl1q_u8(d0, shuf_r0), rem_lo),
                            shuf_b64,
                            mask_even,
                            mask_odd,
                            shift_even,
                            shift_odd,
                            tbl,
                        ),
                    )
                };
            let e1_0: uint8x16_t = b64url_encode_12_aarch64(
                vorrq_u8(vqtbl1q_u8(a1, shuf_r1), suf_r1),
                shuf_b64,
                mask_even,
                mask_odd,
                shift_even,
                shift_odd,
                tbl,
            );
            let e1_1: uint8x16_t = b64url_encode_12_aarch64(
                vorrq_u8(vqtbl1q_u8(b1, shuf_r1), suf_r1),
                shuf_b64,
                mask_even,
                mask_odd,
                shift_even,
                shift_odd,
                tbl,
            );
            let e1_2: uint8x16_t = b64url_encode_12_aarch64(
                vorrq_u8(vqtbl1q_u8(c1, shuf_r1), suf_r1),
                shuf_b64,
                mask_even,
                mask_odd,
                shift_even,
                shift_odd,
                tbl,
            );
            let e1_3: uint8x16_t = b64url_encode_12_aarch64(
                vorrq_u8(vqtbl1q_u8(d1, shuf_r1), suf_r1),
                shuf_b64,
                mask_even,
                mask_odd,
                shift_even,
                shift_odd,
                tbl,
            );
            let pref_src: *const u8 = b64_prefix.as_ptr();
            if i + 4 > out.len() {
                ensure_jwt_token_quad_slots(out, i, total_l, expiration_seconds);
            }
            let s_ptr: *mut JwtToken = out.as_mut_ptr().add(i);
            let [p0, p1, p2, p3]: [*mut u8; 4] = [
                (*s_ptr).prepare_reuse_ptr(total_l, expiration_seconds),
                (*s_ptr.add(1)).prepare_reuse_ptr(total_l, expiration_seconds),
                (*s_ptr.add(2)).prepare_reuse_ptr(total_l, expiration_seconds),
                (*s_ptr.add(3)).prepare_reuse_ptr(total_l, expiration_seconds),
            ];
            copy_prefix_bytes_4_aarch64(pref_src, [p0, p1, p2, p3], b64_prefix_len);
            vst1q_u8(p0.add(b64_prefix_len), e0_0);
            vst1q_u8(p0.add(b64_prefix_len + 16), e1_0);
            *p0.add(signed_l) = JWT_DOT_BYTE;
            vst1q_u8(p1.add(b64_prefix_len), e0_1);
            vst1q_u8(p1.add(b64_prefix_len + 16), e1_1);
            *p1.add(signed_l) = JWT_DOT_BYTE;
            vst1q_u8(p2.add(b64_prefix_len), e0_2);
            vst1q_u8(p2.add(b64_prefix_len + 16), e1_2);
            *p2.add(signed_l) = JWT_DOT_BYTE;
            vst1q_u8(p3.add(b64_prefix_len), e0_3);
            vst1q_u8(p3.add(b64_prefix_len + 16), e1_3);
            *p3.add(signed_l) = JWT_DOT_BYTE;
            let st: [(uint32x4_t, uint32x4_t); 4] = if shared_a0 {
                let w2_0: uint32x4_t = vreinterpretq_u32_u8(vorrq_u8(
                    vqtbl2q_u8(uint8x16x2_t(e0_0, e1_0), shuf_w2),
                    pad_w2,
                ));
                let w2_1: uint32x4_t = vreinterpretq_u32_u8(vorrq_u8(
                    vqtbl2q_u8(uint8x16x2_t(e0_1, e1_1), shuf_w2),
                    pad_w2,
                ));
                let w2_2: uint32x4_t = vreinterpretq_u32_u8(vorrq_u8(
                    vqtbl2q_u8(uint8x16x2_t(e0_2, e1_2), shuf_w2),
                    pad_w2,
                ));
                let w2_3: uint32x4_t = vreinterpretq_u32_u8(vorrq_u8(
                    vqtbl2q_u8(uint8x16x2_t(e0_3, e1_3), shuf_w2),
                    pad_w2,
                ));
                if rem3_b == 0 {
                    sha256_block_quad_shared_w01_constw3_aarch64(
                        in_state,
                        cached_w01_pre,
                        [w2_0, w2_1, w2_2, w2_3],
                        vreinterpretq_u32_u8(pad_w3_len),
                        k_ptr,
                    )
                } else {
                    let [w3_0, w3_1, w3_2, w3_3]: [uint32x4_t; 4] = [
                        vreinterpretq_u32_u8(vorrq_u8(vqtbl1q_u8(e1_0, shuf_w3), pad_w3_len)),
                        vreinterpretq_u32_u8(vorrq_u8(vqtbl1q_u8(e1_1, shuf_w3), pad_w3_len)),
                        vreinterpretq_u32_u8(vorrq_u8(vqtbl1q_u8(e1_2, shuf_w3), pad_w3_len)),
                        vreinterpretq_u32_u8(vorrq_u8(vqtbl1q_u8(e1_3, shuf_w3), pad_w3_len)),
                    ];
                    sha256_block_quad_shared_w01_aarch64(
                        in_state,
                        cached_w01_pre,
                        [[w2_0, w3_0], [w2_1, w3_1], [w2_2, w3_2], [w2_3, w3_3]],
                        k_ptr,
                    )
                }
            } else {
                sha256_block_quad_shared_w0_cold_aarch64(
                    in_state,
                    w0_pre,
                    [
                        [
                            vreinterpretq_u32_u8(vqtbl2q_u8(
                                uint8x16x2_t(w1_pref_raw, e0_0),
                                shuf_w1,
                            )),
                            vreinterpretq_u32_u8(vorrq_u8(
                                vqtbl2q_u8(uint8x16x2_t(e0_0, e1_0), shuf_w2),
                                pad_w2,
                            )),
                            vreinterpretq_u32_u8(vorrq_u8(vqtbl1q_u8(e1_0, shuf_w3), pad_w3_len)),
                        ],
                        [
                            vreinterpretq_u32_u8(vqtbl2q_u8(
                                uint8x16x2_t(w1_pref_raw, e0_1),
                                shuf_w1,
                            )),
                            vreinterpretq_u32_u8(vorrq_u8(
                                vqtbl2q_u8(uint8x16x2_t(e0_1, e1_1), shuf_w2),
                                pad_w2,
                            )),
                            vreinterpretq_u32_u8(vorrq_u8(vqtbl1q_u8(e1_1, shuf_w3), pad_w3_len)),
                        ],
                        [
                            vreinterpretq_u32_u8(vqtbl2q_u8(
                                uint8x16x2_t(w1_pref_raw, e0_2),
                                shuf_w1,
                            )),
                            vreinterpretq_u32_u8(vorrq_u8(
                                vqtbl2q_u8(uint8x16x2_t(e0_2, e1_2), shuf_w2),
                                pad_w2,
                            )),
                            vreinterpretq_u32_u8(vorrq_u8(vqtbl1q_u8(e1_2, shuf_w3), pad_w3_len)),
                        ],
                        [
                            vreinterpretq_u32_u8(vqtbl2q_u8(
                                uint8x16x2_t(w1_pref_raw, e0_3),
                                shuf_w1,
                            )),
                            vreinterpretq_u32_u8(vorrq_u8(
                                vqtbl2q_u8(uint8x16x2_t(e0_3, e1_3), shuf_w2),
                                pad_w2,
                            )),
                            vreinterpretq_u32_u8(vorrq_u8(vqtbl1q_u8(e1_3, shuf_w3), pad_w3_len)),
                        ],
                    ],
                    k_ptr,
                )
            };
            let finals: [(uint32x4_t, uint32x4_t); 4] =
                sha256_block_quad_outer_aarch64(out_state, st, k_ptr);
            b64url_encode_sig_quad_regs_with_luts_aarch64(
                finals,
                [
                    p0.add(signed_l + 1),
                    p1.add(signed_l + 1),
                    p2.add(signed_l + 1),
                    p3.add(signed_l + 1),
                ],
                luts,
            );
            (*s_ptr).finish_reuse_len(total_l);
            (*s_ptr.add(1)).finish_reuse_len(total_l);
            (*s_ptr.add(2)).finish_reuse_len(total_l);
            (*s_ptr.add(3)).finish_reuse_len(total_l);
            i += 4;
        }
        i
    }
}

/// Computes four 43-byte Base64URL HS256 signatures sharing an extra 48-byte block-1 prefix (`w0`, `w1`, `w2`) using preloaded NEON Base64URL tables.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate after `ipad` and `prefix_bytes`.
/// - `&Sha256W012Pre` - Precomputed round-12 state for the shared 48-byte block-1 prefix.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `usize` - Number of shared prefix bytes already absorbed into `inner_state` (multiple of 64).
/// - `[&[u8]; 4]` - Four signing input tails after `prefix_bytes` (each `>= 64` bytes sharing `0..48`).
/// - `[*mut u8; 4]` - Four destination pointers each holding at least 43 writable bytes.
/// - `NeonB64EncodeLuts` - Preloaded NEON Base64URL encode register tables.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[inline(never)]
pub(crate) unsafe fn hmac_sha256_sign_b64_batch_4_prefixed_w012_luts_aarch64(
    inner_state: &[u32; 8],
    pre: &Sha256W012Pre,
    outer_state: &[u32; 8],
    prefix_bytes: usize,
    tails: [&[u8]; 4],
    out_ptrs: [*mut u8; 4],
    luts: NeonB64EncodeLuts,
) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support, all four tails `>= 64` bytes sharing `0..48`, and 43 writable bytes per output pointer.
    unsafe {
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let in_abcd: uint32x4_t = vld1q_u32(inner_state.as_ptr());
        let in_efgh: uint32x4_t = vld1q_u32(inner_state.as_ptr().add(4));
        let st: [(uint32x4_t, uint32x4_t); 4] = sha256_absorb_quad_prefixed_w012_regs_aarch64(
            (in_abcd, in_efgh),
            *pre,
            prefix_bytes,
            tails,
            k_ptr,
        );
        let out_abcd: uint32x4_t = vld1q_u32(outer_state.as_ptr());
        let out_efgh: uint32x4_t = vld1q_u32(outer_state.as_ptr().add(4));
        let finals: [(uint32x4_t, uint32x4_t); 4] =
            sha256_block_quad_outer_aarch64((out_abcd, out_efgh), st, k_ptr);
        b64url_encode_sig_quad_regs_with_luts_aarch64(finals, out_ptrs, luts);
    }
}

/// Computes four 43-byte Base64URL HS256 signatures sharing an extra 32-byte block-1 prefix (`w0`, `w1`) using preloaded NEON Base64URL tables.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate after `ipad` and `prefix_bytes`.
/// - `Sha256W01Pre` - Precomputed round-8 state for the shared 32-byte block-1 prefix.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `usize` - Number of shared prefix bytes already absorbed into `inner_state` (multiple of 64).
/// - `[&[u8]; 4]` - Four signing input tails after `prefix_bytes` (each `>= 64` bytes sharing `0..32`).
/// - `[*mut u8; 4]` - Four destination pointers each holding at least 43 writable bytes.
/// - `NeonB64EncodeLuts` - Preloaded NEON Base64URL encode register tables.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[inline(never)]
pub(crate) unsafe fn hmac_sha256_sign_b64_batch_4_prefixed_w01_luts_aarch64(
    inner_state: &[u32; 8],
    pre: Sha256W01Pre,
    outer_state: &[u32; 8],
    prefix_bytes: usize,
    tails: [&[u8]; 4],
    out_ptrs: [*mut u8; 4],
    luts: NeonB64EncodeLuts,
) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support, all four tails `>= 64` bytes sharing `0..32`, and 43 writable bytes per output pointer.
    unsafe {
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let st: [(uint32x4_t, uint32x4_t); 4] =
            sha256_absorb_quad_prefixed_w01_aarch64(inner_state, pre, prefix_bytes, tails, k_ptr);
        let out_abcd: uint32x4_t = vld1q_u32(outer_state.as_ptr());
        let out_efgh: uint32x4_t = vld1q_u32(outer_state.as_ptr().add(4));
        let finals: [(uint32x4_t, uint32x4_t); 4] =
            sha256_block_quad_outer_aarch64((out_abcd, out_efgh), st, k_ptr);
        b64url_encode_sig_quad_regs_with_luts_aarch64(finals, out_ptrs, luts);
    }
}

/// Precomputes the x86_64 SHA-NI round-4 prefix state `(s4_abef, s4_cdgh, w0)` for blocks sharing their first 16 bytes.
///
/// # Arguments
///
/// - `(__m128i, __m128i)` - Initial block-entry `(abef, cdgh)` state.
/// - `*const __m128i` - Pointer to the shared 16-byte prefix.
/// - `*const __m128i` - Pointer to `SHA256_K`.
/// - `__m128i` - Big-endian 32-bit byte-swap shuffle mask.
///
/// # Returns
///
/// - `Sha256W0PreX86` - `(s4_abef, s4_cdgh, w0)` ready for [`sha256_block_dual_shared_w0_x86_sha`].
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
unsafe fn sha256_precompute_w0_x86_sha(
    init: (__m128i, __m128i),
    ptr: *const __m128i,
    k_ptr: *const __m128i,
    shuf_mask: __m128i,
) -> Sha256W0PreX86 {
    let (mut s0, mut s1): (__m128i, __m128i) = init;
    unsafe {
        let m0: __m128i = _mm_shuffle_epi8(_mm_loadu_si128(ptr), shuf_mask);
        let mut msg0: __m128i = _mm_add_epi32(m0, _mm_loadu_si128(k_ptr));
        s1 = _mm_sha256rnds2_epu32(s1, s0, msg0);
        msg0 = _mm_shuffle_epi32(msg0, 0x0E);
        s0 = _mm_sha256rnds2_epu32(s0, s1, msg0);
        (s0, s1, m0)
    }
}

/// Compresses two SHA-256 blocks sharing initial state and first 16 bytes (`w0`) via x86_64 Intel SHA-NI, resuming at round 4.
///
/// # Arguments
///
/// - `(__m128i, __m128i)` - Original block-entry `(abef, cdgh)` state for feed-forward addition.
/// - `Sha256W0PreX86` - Precomputed `(s4_abef, s4_cdgh, w0)` from [`sha256_precompute_w0_x86_sha`].
/// - `[__m128i; 3]` - First stream trailing words `[w1, w2, w3]`.
/// - `[__m128i; 3]` - Second stream trailing words `[w1, w2, w3]`.
/// - `*const __m128i` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `((__m128i, __m128i), (__m128i, __m128i))` - Updated `(abef, cdgh)` pairs for both streams.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
unsafe fn sha256_block_dual_shared_w0_x86_sha(
    init: (__m128i, __m128i),
    pre: Sha256W0PreX86,
    w123_a: [__m128i; 3],
    w123_b: [__m128i; 3],
    k_ptr: *const __m128i,
) -> ((__m128i, __m128i), (__m128i, __m128i)) {
    let (save0, save1): (__m128i, __m128i) = init;
    let (s4_0, s4_1, m0_sh): Sha256W0PreX86 = pre;
    let [mut ma1, mut ma2, mut ma3]: [__m128i; 3] = w123_a;
    let [mut mb1, mut mb2, mut mb3]: [__m128i; 3] = w123_b;
    unsafe {
        let mut sa0: __m128i = s4_0;
        let mut sa1: __m128i = s4_1;
        let mut sb0: __m128i = s4_0;
        let mut sb1: __m128i = s4_1;
        let k1: __m128i = _mm_loadu_si128(k_ptr.add(1));
        let mut msga1: __m128i = _mm_add_epi32(ma1, k1);
        let mut msgb1: __m128i = _mm_add_epi32(mb1, k1);
        sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga1);
        sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb1);
        msga1 = _mm_shuffle_epi32(msga1, 0x0E);
        msgb1 = _mm_shuffle_epi32(msgb1, 0x0E);
        sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga1);
        sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb1);
        let mut ma0: __m128i = _mm_sha256msg2_epu32(
            _mm_add_epi32(
                _mm_sha256msg1_epu32(m0_sh, ma1),
                _mm_alignr_epi8(ma3, ma2, 4),
            ),
            ma3,
        );
        let mut mb0: __m128i = _mm_sha256msg2_epu32(
            _mm_add_epi32(
                _mm_sha256msg1_epu32(m0_sh, mb1),
                _mm_alignr_epi8(mb3, mb2, 4),
            ),
            mb3,
        );
        ma1 = _mm_sha256msg2_epu32(
            _mm_add_epi32(_mm_sha256msg1_epu32(ma1, ma2), _mm_alignr_epi8(ma0, ma3, 4)),
            ma0,
        );
        mb1 = _mm_sha256msg2_epu32(
            _mm_add_epi32(_mm_sha256msg1_epu32(mb1, mb2), _mm_alignr_epi8(mb0, mb3, 4)),
            mb0,
        );
        let k2: __m128i = _mm_loadu_si128(k_ptr.add(2));
        let mut msga2: __m128i = _mm_add_epi32(ma2, k2);
        let mut msgb2: __m128i = _mm_add_epi32(mb2, k2);
        sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga2);
        sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb2);
        msga2 = _mm_shuffle_epi32(msga2, 0x0E);
        msgb2 = _mm_shuffle_epi32(msgb2, 0x0E);
        sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga2);
        sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb2);
        ma2 = _mm_sha256msg1_epu32(ma2, ma3);
        mb2 = _mm_sha256msg1_epu32(mb2, mb3);
        ma2 = _mm_sha256msg2_epu32(_mm_add_epi32(ma2, _mm_alignr_epi8(ma1, ma0, 4)), ma1);
        mb2 = _mm_sha256msg2_epu32(_mm_add_epi32(mb2, _mm_alignr_epi8(mb1, mb0, 4)), mb1);
        let k3: __m128i = _mm_loadu_si128(k_ptr.add(3));
        let mut msga3: __m128i = _mm_add_epi32(ma3, k3);
        let mut msgb3: __m128i = _mm_add_epi32(mb3, k3);
        sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga3);
        sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb3);
        msga3 = _mm_shuffle_epi32(msga3, 0x0E);
        msgb3 = _mm_shuffle_epi32(msgb3, 0x0E);
        sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga3);
        sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb3);
        ma3 = _mm_sha256msg1_epu32(ma3, ma0);
        mb3 = _mm_sha256msg1_epu32(mb3, mb0);
        ma3 = _mm_sha256msg2_epu32(_mm_add_epi32(ma3, _mm_alignr_epi8(ma2, ma1, 4)), ma2);
        mb3 = _mm_sha256msg2_epu32(_mm_add_epi32(mb3, _mm_alignr_epi8(mb2, mb1, 4)), mb2);
        let mut rg: usize = 4;
        while rg < 12 {
            let kr0: __m128i = _mm_loadu_si128(k_ptr.add(rg));
            let mut msga0: __m128i = _mm_add_epi32(ma0, kr0);
            let mut msgb0: __m128i = _mm_add_epi32(mb0, kr0);
            sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga0);
            sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb0);
            msga0 = _mm_shuffle_epi32(msga0, 0x0E);
            msgb0 = _mm_shuffle_epi32(msgb0, 0x0E);
            sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga0);
            sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb0);
            ma0 = _mm_sha256msg1_epu32(ma0, ma1);
            mb0 = _mm_sha256msg1_epu32(mb0, mb1);
            ma0 = _mm_sha256msg2_epu32(_mm_add_epi32(ma0, _mm_alignr_epi8(ma3, ma2, 4)), ma3);
            mb0 = _mm_sha256msg2_epu32(_mm_add_epi32(mb0, _mm_alignr_epi8(mb3, mb2, 4)), mb3);
            let kr1: __m128i = _mm_loadu_si128(k_ptr.add(rg + 1));
            let mut msga1r: __m128i = _mm_add_epi32(ma1, kr1);
            let mut msgb1r: __m128i = _mm_add_epi32(mb1, kr1);
            sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga1r);
            sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb1r);
            msga1r = _mm_shuffle_epi32(msga1r, 0x0E);
            msgb1r = _mm_shuffle_epi32(msgb1r, 0x0E);
            sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga1r);
            sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb1r);
            ma1 = _mm_sha256msg1_epu32(ma1, ma2);
            mb1 = _mm_sha256msg1_epu32(mb1, mb2);
            ma1 = _mm_sha256msg2_epu32(_mm_add_epi32(ma1, _mm_alignr_epi8(ma0, ma3, 4)), ma0);
            mb1 = _mm_sha256msg2_epu32(_mm_add_epi32(mb1, _mm_alignr_epi8(mb0, mb3, 4)), mb0);
            let kr2: __m128i = _mm_loadu_si128(k_ptr.add(rg + 2));
            let mut msga2r: __m128i = _mm_add_epi32(ma2, kr2);
            let mut msgb2r: __m128i = _mm_add_epi32(mb2, kr2);
            sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga2r);
            sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb2r);
            msga2r = _mm_shuffle_epi32(msga2r, 0x0E);
            msgb2r = _mm_shuffle_epi32(msgb2r, 0x0E);
            sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga2r);
            sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb2r);
            ma2 = _mm_sha256msg1_epu32(ma2, ma3);
            mb2 = _mm_sha256msg1_epu32(mb2, mb3);
            ma2 = _mm_sha256msg2_epu32(_mm_add_epi32(ma2, _mm_alignr_epi8(ma1, ma0, 4)), ma1);
            mb2 = _mm_sha256msg2_epu32(_mm_add_epi32(mb2, _mm_alignr_epi8(mb1, mb0, 4)), mb1);
            let kr3: __m128i = _mm_loadu_si128(k_ptr.add(rg + 3));
            let mut msga3r: __m128i = _mm_add_epi32(ma3, kr3);
            let mut msgb3r: __m128i = _mm_add_epi32(mb3, kr3);
            sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga3r);
            sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb3r);
            msga3r = _mm_shuffle_epi32(msga3r, 0x0E);
            msgb3r = _mm_shuffle_epi32(msgb3r, 0x0E);
            sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga3r);
            sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb3r);
            ma3 = _mm_sha256msg1_epu32(ma3, ma0);
            mb3 = _mm_sha256msg1_epu32(mb3, mb0);
            ma3 = _mm_sha256msg2_epu32(_mm_add_epi32(ma3, _mm_alignr_epi8(ma2, ma1, 4)), ma2);
            mb3 = _mm_sha256msg2_epu32(_mm_add_epi32(mb3, _mm_alignr_epi8(mb2, mb1, 4)), mb2);
            rg += 4;
        }
        let k12: __m128i = _mm_loadu_si128(k_ptr.add(12));
        let mut msga12: __m128i = _mm_add_epi32(ma0, k12);
        let mut msgb12: __m128i = _mm_add_epi32(mb0, k12);
        sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga12);
        sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb12);
        msga12 = _mm_shuffle_epi32(msga12, 0x0E);
        msgb12 = _mm_shuffle_epi32(msgb12, 0x0E);
        sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga12);
        sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb12);
        let k13: __m128i = _mm_loadu_si128(k_ptr.add(13));
        let mut msga13: __m128i = _mm_add_epi32(ma1, k13);
        let mut msgb13: __m128i = _mm_add_epi32(mb1, k13);
        sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga13);
        sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb13);
        msga13 = _mm_shuffle_epi32(msga13, 0x0E);
        msgb13 = _mm_shuffle_epi32(msgb13, 0x0E);
        sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga13);
        sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb13);
        let k14: __m128i = _mm_loadu_si128(k_ptr.add(14));
        let mut msga14: __m128i = _mm_add_epi32(ma2, k14);
        let mut msgb14: __m128i = _mm_add_epi32(mb2, k14);
        sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga14);
        sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb14);
        msga14 = _mm_shuffle_epi32(msga14, 0x0E);
        msgb14 = _mm_shuffle_epi32(msgb14, 0x0E);
        sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga14);
        sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb14);
        let k15: __m128i = _mm_loadu_si128(k_ptr.add(15));
        let mut msga15: __m128i = _mm_add_epi32(ma3, k15);
        let mut msgb15: __m128i = _mm_add_epi32(mb3, k15);
        sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga15);
        sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb15);
        msga15 = _mm_shuffle_epi32(msga15, 0x0E);
        msgb15 = _mm_shuffle_epi32(msgb15, 0x0E);
        sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga15);
        sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb15);
        (
            (_mm_add_epi32(sa0, save0), _mm_add_epi32(sa1, save1)),
            (_mm_add_epi32(sb0, save0), _mm_add_epi32(sb1, save1)),
        )
    }
}

/// Precomputes the x86_64 SHA-NI round-8 prefix state directly from an 8-word midstate and 32-byte shared block prefix.
///
/// # Arguments
///
/// - `&[u32; 8]` - Block-entry SHA-256 midstate.
/// - `*const u8` - Pointer to the shared 32-byte block prefix (`w0`, `w1`).
///
/// # Returns
///
/// - `Sha256W01PreX86` - Precomputed `(s8_abef, s8_cdgh, w1, sha256msg1(w0, w1))`.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
pub(crate) unsafe fn sha256_precompute_w01_from_state_x86_sha(
    inner_state: &[u32; 8],
    ptr: *const u8,
) -> Sha256W01PreX86 {
    unsafe {
        let shuf_mask: __m128i = _mm_set_epi8(12, 13, 14, 15, 8, 9, 10, 11, 4, 5, 6, 7, 0, 1, 2, 3);
        let k_ptr: *const __m128i = SHA256_K.as_ptr().cast::<__m128i>();
        let init: (__m128i, __m128i) = sha256_load_state_x86_sha(inner_state);
        sha256_precompute_w01_x86_sha(init, ptr.cast::<__m128i>(), k_ptr, shuf_mask)
    }
}

/// Signs four uniform short-tail (`tail_len < 56`, `16 <= prefix_rem < 32`) HS256 messages sharing `w0` via Intel SHA-NI.
///
/// # Arguments
///
/// - `(__m128i, __m128i)` - Precomputed inner midstate `(abef, cdgh)`.
/// - `Sha256W0PreX86` - Precomputed round-4 state for the shared 16-byte `w0` prefix.
/// - `(__m128i, __m128i)` - Precomputed outer midstate `(abef, cdgh)`.
/// - `[(*const u8, *mut u8); 4]` - Four `(tail_start_ptr, sig_out_ptr)` pairs (`tail_len` bytes readable from `tail_start_ptr`).
/// - `(usize, u64)` - `(tail_len, total_bits)` for single-block SHA-256 padding.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
unsafe fn sign_quad_uniform_w0_short56_x86_sha(
    in_state: (__m128i, __m128i),
    w0_pre: Sha256W0PreX86,
    outer_state: (__m128i, __m128i),
    lanes: [(*const u8, *mut u8); 4],
    tail_bits: (usize, u64),
) {
    let (tail_len, total_bits): (usize, u64) = tail_bits;
    let rem_after_w0: usize = tail_len - 16;
    unsafe {
        let shuf_mask: __m128i = _mm_set_epi8(12, 13, 14, 15, 8, 9, 10, 11, 4, 5, 6, 7, 0, 1, 2, 3);
        let k_ptr: *const __m128i = SHA256_K.as_ptr().cast::<__m128i>();
        let m2_out: __m128i = _mm_set_epi32(0, 0, 0, 0x8000_0000u32 as i32);
        let m3_out: __m128i = _mm_set_epi32(768, 0, 0, 0);
        let bits_be: u64 = total_bits.to_be();
        let mut pair: usize = 0;
        while pair < 4 {
            let mut ba: [u8; 48] = [0u8; 48];
            let mut bb: [u8; 48] = [0u8; 48];
            copy_short_bytes(lanes[pair].0.add(16), ba.as_mut_ptr(), rem_after_w0);
            ba[rem_after_w0] = 0x80;
            write_unaligned(ba.as_mut_ptr().add(40).cast::<u64>(), bits_be);
            copy_short_bytes(lanes[pair + 1].0.add(16), bb.as_mut_ptr(), rem_after_w0);
            bb[rem_after_w0] = 0x80;
            write_unaligned(bb.as_mut_ptr().add(40).cast::<u64>(), bits_be);
            let pa: *const __m128i = ba.as_ptr().cast::<__m128i>();
            let pb: *const __m128i = bb.as_ptr().cast::<__m128i>();
            let w123_a: [__m128i; 3] = [
                _mm_shuffle_epi8(_mm_loadu_si128(pa), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pa.add(1)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pa.add(2)), shuf_mask),
            ];
            let w123_b: [__m128i; 3] = [
                _mm_shuffle_epi8(_mm_loadu_si128(pb), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pb.add(1)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pb.add(2)), shuf_mask),
            ];
            let (sa, sb): ((__m128i, __m128i), (__m128i, __m128i)) =
                sha256_block_dual_shared_w0_x86_sha(in_state, w0_pre, w123_a, w123_b, k_ptr);
            let ta_tmp: __m128i = _mm_shuffle_epi32(sa.0, 0x1B);
            let ta_st1: __m128i = _mm_shuffle_epi32(sa.1, 0xB1);
            let wa: [__m128i; 4] = [
                _mm_blend_epi16(ta_tmp, ta_st1, 0xF0),
                _mm_alignr_epi8(ta_st1, ta_tmp, 8),
                m2_out,
                m3_out,
            ];
            let tb_tmp: __m128i = _mm_shuffle_epi32(sb.0, 0x1B);
            let tb_st1: __m128i = _mm_shuffle_epi32(sb.1, 0xB1);
            let wb: [__m128i; 4] = [
                _mm_blend_epi16(tb_tmp, tb_st1, 0xF0),
                _mm_alignr_epi8(tb_st1, tb_tmp, 8),
                m2_out,
                m3_out,
            ];
            let ((fa0, fa1), (fb0, fb1)): ((__m128i, __m128i), (__m128i, __m128i)) =
                sha256_block_dual_words_x86_sha(outer_state, outer_state, wa, wb, k_ptr);
            for (sub_lane, (f0, f1)) in [(fa0, fa1), (fb0, fb1)].into_iter().enumerate() {
                let mut st_words: [u32; 8] = [0u32; 8];
                sha256_store_state_x86_sha(f0, f1, &mut st_words);
                let mut raw: [u8; SHA256_DIGEST_LEN] = [0u8; SHA256_DIGEST_LEN];
                let mut wi: usize = 0;
                while wi < 8 {
                    let bytes: [u8; 4] = st_words[wi].to_be_bytes();
                    let off: usize = wi * 4;
                    raw[off] = bytes[0];
                    raw[off + 1] = bytes[1];
                    raw[off + 2] = bytes[2];
                    raw[off + 3] = bytes[3];
                    wi += 1;
                }
                b64url_encode_raw(&raw, lanes[pair + sub_lane].1);
            }
            pair += 2;
        }
    }
}

/// Fused x86_64 Intel SHA-NI `w0`-precomputed encoder for uniform short-tail (`tail_len < 56`) `JwtToken` batches.
///
/// # Arguments
///
/// - `&[S]` - Subject identifiers.
/// - `(&[u32; 8], &[u32; 8])` - `(prefix_inner_state, outer_state)` HMAC midstates.
/// - `FlatUniformPrefixInfo<'_>` - `(b64_prefix, rem_raw, prefix_byte_off, b64_prefix_len, rem_raw_len)`.
/// - `(usize, u64)` - `(sub_len, expiration_seconds)`.
/// - `&mut Vec<JwtToken>` - Destination vector receiving encoded tokens.
///
/// # Returns
///
/// - `usize` - Number of leading subjects encoded and signed in groups of four.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
pub(crate) unsafe fn encode_sign_tokens_uniform_w0_short56_x86_sha<S>(
    subjects: &[S],
    hmac_states: (&[u32; 8], &[u32; 8]),
    prefix_info: FlatUniformPrefixInfo<'_>,
    sub_exp: (usize, u64),
    out: &mut Vec<JwtToken>,
) -> usize
where
    S: AsRef<str>,
{
    let (prefix_inner_state, outer_state): (&[u32; 8], &[u32; 8]) = hmac_states;
    let (b64_prefix, rem_raw, prefix_byte_off, b64_prefix_len, rem_raw_len): FlatUniformPrefixInfo<
        '_,
    > = prefix_info;
    let (sub_len, expiration_seconds): (usize, u64) = sub_exp;
    let raw_l: usize = rem_raw_len + sub_len + JSON_SUB_LAST_SUFFIX.len();
    let rem3: usize = raw_l % 3;
    let enc_len: usize = (raw_l / 3) * 4 + if rem3 == 0 { 0 } else { rem3 + 1 };
    let signed_l: usize = b64_prefix_len + enc_len;
    let total_l: usize = signed_l + 1 + HS256_SIGNATURE_B64_LEN;
    let tail_len: usize = signed_l - prefix_byte_off;
    let total_bits: u64 = ((SHA256_BLOCK_LEN + signed_l) as u64).wrapping_mul(8);
    unsafe {
        let shuf_mask: __m128i = _mm_set_epi8(12, 13, 14, 15, 8, 9, 10, 11, 4, 5, 6, 7, 0, 1, 2, 3);
        let k_ptr: *const __m128i = SHA256_K.as_ptr().cast::<__m128i>();
        let in_state: (__m128i, __m128i) = sha256_load_state_x86_sha(prefix_inner_state);
        let out_state: (__m128i, __m128i) = sha256_load_state_x86_sha(outer_state);
        let w0_pre: Sha256W0PreX86 = sha256_precompute_w0_x86_sha(
            in_state,
            b64_prefix.as_ptr().add(prefix_byte_off).cast::<__m128i>(),
            k_ptr,
            shuf_mask,
        );
        let mut tail_raw: [u8; 32] = [0u8; 32];
        let mut r: usize = 0;
        while r < rem_raw_len {
            tail_raw[r] = rem_raw[r];
            r += 1;
        }
        let len: usize = subjects.len();
        let mut i: usize = 0;
        while i + 4 <= len {
            let s0: &[u8] = subjects.get_unchecked(i).as_ref().as_bytes();
            let s1: &[u8] = subjects.get_unchecked(i + 1).as_ref().as_bytes();
            let s2: &[u8] = subjects.get_unchecked(i + 2).as_ref().as_bytes();
            let s3: &[u8] = subjects.get_unchecked(i + 3).as_ref().as_bytes();
            if ((s0.len() ^ sub_len)
                | (s1.len() ^ sub_len)
                | (s2.len() ^ sub_len)
                | (s3.len() ^ sub_len))
                != 0
                || JwtTlsScratch::needs_json_escape(s0)
                || JwtTlsScratch::needs_json_escape(s1)
                || JwtTlsScratch::needs_json_escape(s2)
                || JwtTlsScratch::needs_json_escape(s3)
            {
                break;
            }
            let subs: [&[u8]; 4] = [s0, s1, s2, s3];
            let reuse_quad: bool = i + 4 <= out.len();
            let mut fresh_vecs: [Vec<u8>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
            let [p0, p1, p2, p3]: [*mut u8; 4] = if reuse_quad {
                let s_ptr: *mut JwtToken = out.as_mut_ptr().add(i);
                [
                    (*s_ptr).prepare_reuse_ptr(total_l, expiration_seconds),
                    (*s_ptr.add(1)).prepare_reuse_ptr(total_l, expiration_seconds),
                    (*s_ptr.add(2)).prepare_reuse_ptr(total_l, expiration_seconds),
                    (*s_ptr.add(3)).prepare_reuse_ptr(total_l, expiration_seconds),
                ]
            } else {
                out.truncate(i);
                fresh_vecs[0] = Vec::with_capacity(total_l);
                fresh_vecs[1] = Vec::with_capacity(total_l);
                fresh_vecs[2] = Vec::with_capacity(total_l);
                fresh_vecs[3] = Vec::with_capacity(total_l);
                [
                    fresh_vecs[0].as_mut_ptr(),
                    fresh_vecs[1].as_mut_ptr(),
                    fresh_vecs[2].as_mut_ptr(),
                    fresh_vecs[3].as_mut_ptr(),
                ]
            };
            let dsts: [*mut u8; 4] = [p0, p1, p2, p3];
            let mut lane: usize = 0;
            while lane < 4 {
                let dst: *mut u8 = dsts[lane];
                copy_short_bytes(
                    subs[lane].as_ptr(),
                    tail_raw.as_mut_ptr().add(rem_raw_len),
                    sub_len,
                );
                tail_raw[rem_raw_len + sub_len] = JSON_SUB_LAST_SUFFIX[0];
                tail_raw[rem_raw_len + sub_len + 1] = JSON_SUB_LAST_SUFFIX[1];
                copy_prefix_bytes_inline(b64_prefix.as_ptr(), dst, b64_prefix_len);
                b64url_encode_raw(&tail_raw[..raw_l], dst.add(b64_prefix_len));
                *dst.add(signed_l) = JWT_DOT_BYTE;
                lane += 1;
            }
            let lanes: [(*const u8, *mut u8); 4] = [
                (p0.add(prefix_byte_off), p0.add(signed_l + 1)),
                (p1.add(prefix_byte_off), p1.add(signed_l + 1)),
                (p2.add(prefix_byte_off), p2.add(signed_l + 1)),
                (p3.add(prefix_byte_off), p3.add(signed_l + 1)),
            ];
            sign_quad_uniform_w0_short56_x86_sha(
                in_state,
                w0_pre,
                out_state,
                lanes,
                (tail_len, total_bits),
            );
            if reuse_quad {
                let s_ptr: *mut JwtToken = out.as_mut_ptr().add(i);
                (*s_ptr).finish_reuse_len(total_l);
                (*s_ptr.add(1)).finish_reuse_len(total_l);
                (*s_ptr.add(2)).finish_reuse_len(total_l);
                (*s_ptr.add(3)).finish_reuse_len(total_l);
            } else {
                let [mut b0, mut b1, mut b2, mut b3]: [Vec<u8>; 4] = fresh_vecs;
                b0.set_len(total_l);
                b1.set_len(total_l);
                b2.set_len(total_l);
                b3.set_len(total_l);
                out.push(JwtToken {
                    token: String::from_utf8_unchecked(b0),
                    token_type: clone_short_str(BEARER),
                    expires_in: expiration_seconds,
                });
                out.push(JwtToken {
                    token: String::from_utf8_unchecked(b1),
                    token_type: clone_short_str(BEARER),
                    expires_in: expiration_seconds,
                });
                out.push(JwtToken {
                    token: String::from_utf8_unchecked(b2),
                    token_type: clone_short_str(BEARER),
                    expires_in: expiration_seconds,
                });
                out.push(JwtToken {
                    token: String::from_utf8_unchecked(b3),
                    token_type: clone_short_str(BEARER),
                    expires_in: expiration_seconds,
                });
            }
            i += 4;
        }
        i
    }
}

/// Fused x86_64 Intel SHA-NI `w0`-precomputed encoder for uniform short-tail (`tail_len < 56`) flat token batches.
///
/// # Arguments
///
/// - `&[S]` - Subject identifiers.
/// - `(&[u32; 8], &[u32; 8])` - `(prefix_inner_state, outer_state)` HMAC midstates.
/// - `FlatUniformPrefixInfo<'_>` - `(b64_prefix, rem_raw, prefix_byte_off, b64_prefix_len, rem_raw_len)`.
/// - `usize` - Uniform subject byte length.
/// - `&mut Vec<u8>` - Flat output byte buffer.
/// - `&mut Vec<Range<usize>>` - Per-token byte range vector.
///
/// # Returns
///
/// - `usize` - Number of leading subjects encoded and signed in groups of four.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
pub(crate) unsafe fn encode_sign_flat_uniform_w0_short56_x86_sha<S>(
    subjects: &[S],
    hmac_states: (&[u32; 8], &[u32; 8]),
    prefix_info: FlatUniformPrefixInfo<'_>,
    sub_len: usize,
    out_buf: &mut Vec<u8>,
    out_ranges: &mut Vec<Range<usize>>,
) -> usize
where
    S: AsRef<str>,
{
    let (prefix_inner_state, outer_state): (&[u32; 8], &[u32; 8]) = hmac_states;
    let (b64_prefix, rem_raw, prefix_byte_off, b64_prefix_len, rem_raw_len): FlatUniformPrefixInfo<
        '_,
    > = prefix_info;
    let raw_l: usize = rem_raw_len + sub_len + JSON_SUB_LAST_SUFFIX.len();
    let rem3: usize = raw_l % 3;
    let enc_len: usize = (raw_l / 3) * 4 + if rem3 == 0 { 0 } else { rem3 + 1 };
    let signed_l: usize = b64_prefix_len + enc_len;
    let total_l: usize = signed_l + 1 + HS256_SIGNATURE_B64_LEN;
    let tail_len: usize = signed_l - prefix_byte_off;
    let total_bits: u64 = ((SHA256_BLOCK_LEN + signed_l) as u64).wrapping_mul(8);
    let group_bytes: usize = total_l * 4;
    unsafe {
        let shuf_mask: __m128i = _mm_set_epi8(12, 13, 14, 15, 8, 9, 10, 11, 4, 5, 6, 7, 0, 1, 2, 3);
        let k_ptr: *const __m128i = SHA256_K.as_ptr().cast::<__m128i>();
        let in_state: (__m128i, __m128i) = sha256_load_state_x86_sha(prefix_inner_state);
        let out_state: (__m128i, __m128i) = sha256_load_state_x86_sha(outer_state);
        let w0_pre: Sha256W0PreX86 = sha256_precompute_w0_x86_sha(
            in_state,
            b64_prefix.as_ptr().add(prefix_byte_off).cast::<__m128i>(),
            k_ptr,
            shuf_mask,
        );
        let mut tail_raw: [u8; 32] = [0u8; 32];
        let mut r: usize = 0;
        while r < rem_raw_len {
            tail_raw[r] = rem_raw[r];
            r += 1;
        }
        let len: usize = subjects.len();
        let mut i: usize = 0;
        while i + 4 <= len {
            let s0: &[u8] = subjects.get_unchecked(i).as_ref().as_bytes();
            let s1: &[u8] = subjects.get_unchecked(i + 1).as_ref().as_bytes();
            let s2: &[u8] = subjects.get_unchecked(i + 2).as_ref().as_bytes();
            let s3: &[u8] = subjects.get_unchecked(i + 3).as_ref().as_bytes();
            if ((s0.len() ^ sub_len)
                | (s1.len() ^ sub_len)
                | (s2.len() ^ sub_len)
                | (s3.len() ^ sub_len))
                != 0
                || JwtTlsScratch::needs_json_escape(s0)
                || JwtTlsScratch::needs_json_escape(s1)
                || JwtTlsScratch::needs_json_escape(s2)
                || JwtTlsScratch::needs_json_escape(s3)
            {
                break;
            }
            let base_off: usize = out_buf.len();
            if out_buf.capacity() - base_off < group_bytes {
                out_buf.reserve(group_bytes);
            }
            let base_ptr: *mut u8 = out_buf.as_mut_ptr();
            let offs: [usize; 4] = [
                base_off,
                base_off + total_l,
                base_off + total_l * 2,
                base_off + total_l * 3,
            ];
            let subs: [&[u8]; 4] = [s0, s1, s2, s3];
            let mut lane: usize = 0;
            while lane < 4 {
                let dst: *mut u8 = base_ptr.add(offs[lane]);
                copy_short_bytes(
                    subs[lane].as_ptr(),
                    tail_raw.as_mut_ptr().add(rem_raw_len),
                    sub_len,
                );
                tail_raw[rem_raw_len + sub_len] = JSON_SUB_LAST_SUFFIX[0];
                tail_raw[rem_raw_len + sub_len + 1] = JSON_SUB_LAST_SUFFIX[1];
                copy_prefix_bytes_inline(b64_prefix.as_ptr(), dst, b64_prefix_len);
                b64url_encode_raw(&tail_raw[..raw_l], dst.add(b64_prefix_len));
                *dst.add(signed_l) = JWT_DOT_BYTE;
                lane += 1;
            }
            let lanes: [(*const u8, *mut u8); 4] = [
                (
                    base_ptr.add(offs[0] + prefix_byte_off),
                    base_ptr.add(offs[0] + signed_l + 1),
                ),
                (
                    base_ptr.add(offs[1] + prefix_byte_off),
                    base_ptr.add(offs[1] + signed_l + 1),
                ),
                (
                    base_ptr.add(offs[2] + prefix_byte_off),
                    base_ptr.add(offs[2] + signed_l + 1),
                ),
                (
                    base_ptr.add(offs[3] + prefix_byte_off),
                    base_ptr.add(offs[3] + signed_l + 1),
                ),
            ];
            sign_quad_uniform_w0_short56_x86_sha(
                in_state,
                w0_pre,
                out_state,
                lanes,
                (tail_len, total_bits),
            );
            out_buf.set_len(base_off + group_bytes);
            let r_len: usize = out_ranges.len();
            let r_ptr: *mut Range<usize> = out_ranges.as_mut_ptr().add(r_len);
            r_ptr.write(offs[0]..offs[1]);
            r_ptr.add(1).write(offs[1]..offs[2]);
            r_ptr.add(2).write(offs[2]..offs[3]);
            r_ptr.add(3).write(offs[3]..base_off + group_bytes);
            out_ranges.set_len(r_len + 4);
            i += 4;
        }
        i
    }
}

/// Verifies four HS256 signatures sharing `w0` and `w1` of the first tail block via cached x86_64 Intel SHA-NI state.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate after `ipad` and `prefix_bytes`.
/// - `Sha256W01PreX86` - Cached round-8 state for the shared 32-byte first-block prefix.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `usize` - Number of shared prefix bytes already absorbed into `inner_state` (multiple of 64).
/// - `[&[u8]; 4]` - Four signing input tails after `prefix_bytes` (each `>= 64` bytes sharing `0..32`).
/// - `[&[u8; HS256_SIGNATURE_B64_LEN]; 4]` - Four candidate 43-byte Base64URL signatures.
///
/// # Returns
///
/// - `[bool; 4]` - Per-token constant-time verification flags.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
pub(crate) unsafe fn hmac_sha256_verify_b64_batch_4_prefixed_w01_x86_sha(
    inner_state: &[u32; 8],
    pre: Sha256W01PreX86,
    outer_state: &[u32; 8],
    prefix_bytes: usize,
    messages: [&[u8]; 4],
    sigs: [&[u8; HS256_SIGNATURE_B64_LEN]; 4],
) -> [bool; 4] {
    unsafe {
        let shuf_mask: __m128i = _mm_set_epi8(12, 13, 14, 15, 8, 9, 10, 11, 4, 5, 6, 7, 0, 1, 2, 3);
        let k_ptr: *const __m128i = SHA256_K.as_ptr().cast::<__m128i>();
        let init: (__m128i, __m128i) = sha256_load_state_x86_sha(inner_state);
        let outer: (__m128i, __m128i) = sha256_load_state_x86_sha(outer_state);
        let m2_out: __m128i = _mm_set_epi32(0, 0, 0, 0x8000_0000u32 as i32);
        let m3_out: __m128i = _mm_set_epi32(768, 0, 0, 0);
        let base_bytes: usize = SHA256_BLOCK_LEN + prefix_bytes;
        let mut results: [bool; 4] = [false; 4];
        let mut pair: usize = 0;
        while pair < 4 {
            let ma: &[u8] = messages[pair];
            let mb: &[u8] = messages[pair + 1];
            let (ca, ra): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) = ma.as_chunks::<SHA256_BLOCK_LEN>();
            let (cb, rb): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) = mb.as_chunks::<SHA256_BLOCK_LEN>();
            let pa0: *const __m128i = ca[0].as_ptr().cast::<__m128i>();
            let pb0: *const __m128i = cb[0].as_ptr().cast::<__m128i>();
            let w23_a: [__m128i; 2] = [
                _mm_shuffle_epi8(_mm_loadu_si128(pa0.add(2)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pa0.add(3)), shuf_mask),
            ];
            let w23_b: [__m128i; 2] = [
                _mm_shuffle_epi8(_mm_loadu_si128(pb0.add(2)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pb0.add(3)), shuf_mask),
            ];
            let (mut sa, mut sb): ((__m128i, __m128i), (__m128i, __m128i)) =
                sha256_block_dual_shared_w01_x86_sha(init, pre, w23_a, w23_b, k_ptr);
            let common: usize = ca.len().min(cb.len());
            let mut idx: usize = 1;
            while idx < common {
                let pa: *const __m128i = ca[idx].as_ptr().cast::<__m128i>();
                let pb: *const __m128i = cb[idx].as_ptr().cast::<__m128i>();
                let wa: [__m128i; 4] = [
                    _mm_shuffle_epi8(_mm_loadu_si128(pa), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pa.add(1)), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pa.add(2)), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pa.add(3)), shuf_mask),
                ];
                let wb: [__m128i; 4] = [
                    _mm_shuffle_epi8(_mm_loadu_si128(pb), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pb.add(1)), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pb.add(2)), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pb.add(3)), shuf_mask),
                ];
                (sa, sb) = sha256_block_dual_words_x86_sha(sa, sb, wa, wb, k_ptr);
                idx += 1;
            }
            let bits_a: u64 = ((base_bytes + ma.len()) as u64).wrapping_mul(8);
            let bits_b: u64 = ((base_bytes + mb.len()) as u64).wrapping_mul(8);
            if ca.len() == common && cb.len() == common && ra.len() < 56 && rb.len() < 56 {
                let mut ba: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
                copy_short_bytes(ra.as_ptr(), ba.as_mut_ptr(), ra.len());
                ba[ra.len()] = 0x80;
                write_unaligned(ba.as_mut_ptr().add(56).cast::<u64>(), bits_a.to_be());
                let mut bb: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
                copy_short_bytes(rb.as_ptr(), bb.as_mut_ptr(), rb.len());
                bb[rb.len()] = 0x80;
                write_unaligned(bb.as_mut_ptr().add(56).cast::<u64>(), bits_b.to_be());
                let pa: *const __m128i = ba.as_ptr().cast::<__m128i>();
                let pb: *const __m128i = bb.as_ptr().cast::<__m128i>();
                let wa: [__m128i; 4] = [
                    _mm_shuffle_epi8(_mm_loadu_si128(pa), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pa.add(1)), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pa.add(2)), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pa.add(3)), shuf_mask),
                ];
                let wb: [__m128i; 4] = [
                    _mm_shuffle_epi8(_mm_loadu_si128(pb), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pb.add(1)), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pb.add(2)), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pb.add(3)), shuf_mask),
                ];
                (sa, sb) = sha256_block_dual_words_x86_sha(sa, sb, wa, wb, k_ptr);
            } else {
                let tail_off: usize = common * SHA256_BLOCK_LEN;
                for (st, msg, bits) in [
                    (&mut sa, &ma[tail_off..], bits_a),
                    (&mut sb, &mb[tail_off..], bits_b),
                ] {
                    let (tc, tr): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
                        msg.as_chunks::<SHA256_BLOCK_LEN>();
                    for blk in tc {
                        *st = sha256_block_regs_x86_sha(st.0, st.1, blk.as_ptr(), k_ptr, shuf_mask);
                    }
                    let mut buf: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
                    copy_short_bytes(tr.as_ptr(), buf.as_mut_ptr(), tr.len());
                    buf[tr.len()] = 0x80;
                    if tr.len() >= 56 {
                        *st = sha256_block_regs_x86_sha(st.0, st.1, buf.as_ptr(), k_ptr, shuf_mask);
                        buf = [0u8; SHA256_BLOCK_LEN];
                    }
                    write_unaligned(buf.as_mut_ptr().add(56).cast::<u64>(), bits.to_be());
                    *st = sha256_block_regs_x86_sha(st.0, st.1, buf.as_ptr(), k_ptr, shuf_mask);
                }
            }
            let ta_tmp: __m128i = _mm_shuffle_epi32(sa.0, 0x1B);
            let ta_st1: __m128i = _mm_shuffle_epi32(sa.1, 0xB1);
            let wa: [__m128i; 4] = [
                _mm_blend_epi16(ta_tmp, ta_st1, 0xF0),
                _mm_alignr_epi8(ta_st1, ta_tmp, 8),
                m2_out,
                m3_out,
            ];
            let tb_tmp: __m128i = _mm_shuffle_epi32(sb.0, 0x1B);
            let tb_st1: __m128i = _mm_shuffle_epi32(sb.1, 0xB1);
            let wb: [__m128i; 4] = [
                _mm_blend_epi16(tb_tmp, tb_st1, 0xF0),
                _mm_alignr_epi8(tb_st1, tb_tmp, 8),
                m2_out,
                m3_out,
            ];
            let ((fa0, fa1), (fb0, fb1)): ((__m128i, __m128i), (__m128i, __m128i)) =
                sha256_block_dual_words_x86_sha(outer, outer, wa, wb, k_ptr);
            for (sub_lane, (f0, f1)) in [(fa0, fa1), (fb0, fb1)].into_iter().enumerate() {
                let mut st_words: [u32; 8] = [0u32; 8];
                sha256_store_state_x86_sha(f0, f1, &mut st_words);
                let mut raw: [u8; SHA256_DIGEST_LEN] = [0u8; SHA256_DIGEST_LEN];
                let mut wi: usize = 0;
                while wi < 8 {
                    let bytes: [u8; 4] = st_words[wi].to_be_bytes();
                    let off: usize = wi * 4;
                    raw[off] = bytes[0];
                    raw[off + 1] = bytes[1];
                    raw[off + 2] = bytes[2];
                    raw[off + 3] = bytes[3];
                    wi += 1;
                }
                let mut enc: [u8; HS256_SIGNATURE_B64_LEN] = [0u8; HS256_SIGNATURE_B64_LEN];
                b64url_encode_raw(&raw, enc.as_mut_ptr());
                let mut diff: u8 = 0;
                let mut bi: usize = 0;
                while bi < HS256_SIGNATURE_B64_LEN {
                    diff |= enc[bi] ^ sigs[pair + sub_lane][bi];
                    bi += 1;
                }
                results[pair + sub_lane] = black_box(diff) == 0;
            }
            pair += 2;
        }
        results
    }
}

/// Precomputes SHA-256 rounds `0..7` and `msg1(w0, w1)` for a shared 32-byte prefix on x86_64 Intel SHA-NI.
///
/// # Arguments
///
/// - `(__m128i, __m128i)` - Shared initial `(abef, cdgh)` state.
/// - `*const __m128i` - Pointer to 32 readable shared prefix bytes (`w0`, `w1`).
/// - `*const __m128i` - Pointer to `SHA256_K`.
/// - `__m128i` - Big-endian byte-swap shuffle mask.
///
/// # Returns
///
/// - `Sha256W01PreX86` - `(s8_abef, s8_cdgh, w1, sha256msg1(w0, w1))` ready for [`sha256_block_dual_shared_w01_x86_sha`].
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
unsafe fn sha256_precompute_w01_x86_sha(
    init: (__m128i, __m128i),
    ptr: *const __m128i,
    k_ptr: *const __m128i,
    shuf_mask: __m128i,
) -> Sha256W01PreX86 {
    let (mut s0, mut s1): (__m128i, __m128i) = init;
    unsafe {
        let m0: __m128i = _mm_shuffle_epi8(_mm_loadu_si128(ptr), shuf_mask);
        let m1: __m128i = _mm_shuffle_epi8(_mm_loadu_si128(ptr.add(1)), shuf_mask);
        let mut msg0: __m128i = _mm_add_epi32(m0, _mm_loadu_si128(k_ptr));
        s1 = _mm_sha256rnds2_epu32(s1, s0, msg0);
        msg0 = _mm_shuffle_epi32(msg0, 0x0E);
        s0 = _mm_sha256rnds2_epu32(s0, s1, msg0);
        let m0_msg1: __m128i = _mm_sha256msg1_epu32(m0, m1);
        let mut msg1: __m128i = _mm_add_epi32(m1, _mm_loadu_si128(k_ptr.add(1)));
        s1 = _mm_sha256rnds2_epu32(s1, s0, msg1);
        msg1 = _mm_shuffle_epi32(msg1, 0x0E);
        s0 = _mm_sha256rnds2_epu32(s0, s1, msg1);
        (s0, s1, m1, m0_msg1)
    }
}

/// Compresses two SHA-256 blocks sharing initial state and first 32 bytes (`w0`, `w1`) via x86_64 Intel SHA-NI, resuming at round 8.
///
/// # Arguments
///
/// - `(__m128i, __m128i)` - Original block-entry `(abef, cdgh)` state for feed-forward addition.
/// - `Sha256W01PreX86` - Precomputed `(s8_abef, s8_cdgh, w1, sha256msg1(w0, w1))` from [`sha256_precompute_w01_x86_sha`].
/// - `[__m128i; 2]` - First stream trailing words `[w2, w3]`.
/// - `[__m128i; 2]` - Second stream trailing words `[w2, w3]`.
/// - `*const __m128i` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `((__m128i, __m128i), (__m128i, __m128i))` - Updated `(abef, cdgh)` pairs for both streams.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
unsafe fn sha256_block_dual_shared_w01_x86_sha(
    init: (__m128i, __m128i),
    pre: Sha256W01PreX86,
    w23_a: [__m128i; 2],
    w23_b: [__m128i; 2],
    k_ptr: *const __m128i,
) -> ((__m128i, __m128i), (__m128i, __m128i)) {
    let (save0, save1): (__m128i, __m128i) = init;
    let (s8_0, s8_1, m1_sh, m0_msg1): Sha256W01PreX86 = pre;
    let [mut ma2, mut ma3]: [__m128i; 2] = w23_a;
    let [mut mb2, mut mb3]: [__m128i; 2] = w23_b;
    unsafe {
        let mut sa0: __m128i = s8_0;
        let mut sa1: __m128i = s8_1;
        let mut sb0: __m128i = s8_0;
        let mut sb1: __m128i = s8_1;
        let mut ma0: __m128i =
            _mm_sha256msg2_epu32(_mm_add_epi32(m0_msg1, _mm_alignr_epi8(ma3, ma2, 4)), ma3);
        let mut mb0: __m128i =
            _mm_sha256msg2_epu32(_mm_add_epi32(m0_msg1, _mm_alignr_epi8(mb3, mb2, 4)), mb3);
        let mut ma1: __m128i = _mm_sha256msg2_epu32(
            _mm_add_epi32(
                _mm_sha256msg1_epu32(m1_sh, ma2),
                _mm_alignr_epi8(ma0, ma3, 4),
            ),
            ma0,
        );
        let mut mb1: __m128i = _mm_sha256msg2_epu32(
            _mm_add_epi32(
                _mm_sha256msg1_epu32(m1_sh, mb2),
                _mm_alignr_epi8(mb0, mb3, 4),
            ),
            mb0,
        );
        let k2: __m128i = _mm_loadu_si128(k_ptr.add(2));
        let mut msga2: __m128i = _mm_add_epi32(ma2, k2);
        let mut msgb2: __m128i = _mm_add_epi32(mb2, k2);
        sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga2);
        sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb2);
        msga2 = _mm_shuffle_epi32(msga2, 0x0E);
        msgb2 = _mm_shuffle_epi32(msgb2, 0x0E);
        sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga2);
        sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb2);
        ma2 = _mm_sha256msg1_epu32(ma2, ma3);
        mb2 = _mm_sha256msg1_epu32(mb2, mb3);
        ma2 = _mm_sha256msg2_epu32(_mm_add_epi32(ma2, _mm_alignr_epi8(ma1, ma0, 4)), ma1);
        mb2 = _mm_sha256msg2_epu32(_mm_add_epi32(mb2, _mm_alignr_epi8(mb1, mb0, 4)), mb1);
        let k3: __m128i = _mm_loadu_si128(k_ptr.add(3));
        let mut msga3: __m128i = _mm_add_epi32(ma3, k3);
        let mut msgb3: __m128i = _mm_add_epi32(mb3, k3);
        sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga3);
        sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb3);
        msga3 = _mm_shuffle_epi32(msga3, 0x0E);
        msgb3 = _mm_shuffle_epi32(msgb3, 0x0E);
        sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga3);
        sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb3);
        ma3 = _mm_sha256msg1_epu32(ma3, ma0);
        mb3 = _mm_sha256msg1_epu32(mb3, mb0);
        ma3 = _mm_sha256msg2_epu32(_mm_add_epi32(ma3, _mm_alignr_epi8(ma2, ma1, 4)), ma2);
        mb3 = _mm_sha256msg2_epu32(_mm_add_epi32(mb3, _mm_alignr_epi8(mb2, mb1, 4)), mb2);
        let mut rg: usize = 4;
        while rg < 12 {
            let kr0: __m128i = _mm_loadu_si128(k_ptr.add(rg));
            let mut msga0: __m128i = _mm_add_epi32(ma0, kr0);
            let mut msgb0: __m128i = _mm_add_epi32(mb0, kr0);
            sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga0);
            sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb0);
            msga0 = _mm_shuffle_epi32(msga0, 0x0E);
            msgb0 = _mm_shuffle_epi32(msgb0, 0x0E);
            sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga0);
            sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb0);
            ma0 = _mm_sha256msg1_epu32(ma0, ma1);
            mb0 = _mm_sha256msg1_epu32(mb0, mb1);
            ma0 = _mm_sha256msg2_epu32(_mm_add_epi32(ma0, _mm_alignr_epi8(ma3, ma2, 4)), ma3);
            mb0 = _mm_sha256msg2_epu32(_mm_add_epi32(mb0, _mm_alignr_epi8(mb3, mb2, 4)), mb3);
            let kr1: __m128i = _mm_loadu_si128(k_ptr.add(rg + 1));
            let mut msga1: __m128i = _mm_add_epi32(ma1, kr1);
            let mut msgb1: __m128i = _mm_add_epi32(mb1, kr1);
            sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga1);
            sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb1);
            msga1 = _mm_shuffle_epi32(msga1, 0x0E);
            msgb1 = _mm_shuffle_epi32(msgb1, 0x0E);
            sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga1);
            sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb1);
            ma1 = _mm_sha256msg1_epu32(ma1, ma2);
            mb1 = _mm_sha256msg1_epu32(mb1, mb2);
            ma1 = _mm_sha256msg2_epu32(_mm_add_epi32(ma1, _mm_alignr_epi8(ma0, ma3, 4)), ma0);
            mb1 = _mm_sha256msg2_epu32(_mm_add_epi32(mb1, _mm_alignr_epi8(mb0, mb3, 4)), mb0);
            let kr2: __m128i = _mm_loadu_si128(k_ptr.add(rg + 2));
            let mut msga2r: __m128i = _mm_add_epi32(ma2, kr2);
            let mut msgb2r: __m128i = _mm_add_epi32(mb2, kr2);
            sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga2r);
            sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb2r);
            msga2r = _mm_shuffle_epi32(msga2r, 0x0E);
            msgb2r = _mm_shuffle_epi32(msgb2r, 0x0E);
            sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga2r);
            sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb2r);
            ma2 = _mm_sha256msg1_epu32(ma2, ma3);
            mb2 = _mm_sha256msg1_epu32(mb2, mb3);
            ma2 = _mm_sha256msg2_epu32(_mm_add_epi32(ma2, _mm_alignr_epi8(ma1, ma0, 4)), ma1);
            mb2 = _mm_sha256msg2_epu32(_mm_add_epi32(mb2, _mm_alignr_epi8(mb1, mb0, 4)), mb1);
            let kr3: __m128i = _mm_loadu_si128(k_ptr.add(rg + 3));
            let mut msga3r: __m128i = _mm_add_epi32(ma3, kr3);
            let mut msgb3r: __m128i = _mm_add_epi32(mb3, kr3);
            sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga3r);
            sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb3r);
            msga3r = _mm_shuffle_epi32(msga3r, 0x0E);
            msgb3r = _mm_shuffle_epi32(msgb3r, 0x0E);
            sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga3r);
            sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb3r);
            ma3 = _mm_sha256msg1_epu32(ma3, ma0);
            mb3 = _mm_sha256msg1_epu32(mb3, mb0);
            ma3 = _mm_sha256msg2_epu32(_mm_add_epi32(ma3, _mm_alignr_epi8(ma2, ma1, 4)), ma2);
            mb3 = _mm_sha256msg2_epu32(_mm_add_epi32(mb3, _mm_alignr_epi8(mb2, mb1, 4)), mb2);
            rg += 4;
        }
        let k12: __m128i = _mm_loadu_si128(k_ptr.add(12));
        let mut msga12: __m128i = _mm_add_epi32(ma0, k12);
        let mut msgb12: __m128i = _mm_add_epi32(mb0, k12);
        sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga12);
        sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb12);
        msga12 = _mm_shuffle_epi32(msga12, 0x0E);
        msgb12 = _mm_shuffle_epi32(msgb12, 0x0E);
        sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga12);
        sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb12);
        let k13: __m128i = _mm_loadu_si128(k_ptr.add(13));
        let mut msga13: __m128i = _mm_add_epi32(ma1, k13);
        let mut msgb13: __m128i = _mm_add_epi32(mb1, k13);
        sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga13);
        sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb13);
        msga13 = _mm_shuffle_epi32(msga13, 0x0E);
        msgb13 = _mm_shuffle_epi32(msgb13, 0x0E);
        sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga13);
        sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb13);
        let k14: __m128i = _mm_loadu_si128(k_ptr.add(14));
        let mut msga14: __m128i = _mm_add_epi32(ma2, k14);
        let mut msgb14: __m128i = _mm_add_epi32(mb2, k14);
        sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga14);
        sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb14);
        msga14 = _mm_shuffle_epi32(msga14, 0x0E);
        msgb14 = _mm_shuffle_epi32(msgb14, 0x0E);
        sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga14);
        sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb14);
        let k15: __m128i = _mm_loadu_si128(k_ptr.add(15));
        let mut msga15: __m128i = _mm_add_epi32(ma3, k15);
        let mut msgb15: __m128i = _mm_add_epi32(mb3, k15);
        sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga15);
        sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb15);
        msga15 = _mm_shuffle_epi32(msga15, 0x0E);
        msgb15 = _mm_shuffle_epi32(msgb15, 0x0E);
        sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga15);
        sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb15);
        (
            (_mm_add_epi32(sa0, save0), _mm_add_epi32(sa1, save1)),
            (_mm_add_epi32(sb0, save0), _mm_add_epi32(sb1, save1)),
        )
    }
}

/// Compresses two independent 16-word SHA-256 blocks in parallel using dual-stream x86_64 Intel SHA-NI.
///
/// # Arguments
///
/// - `(__m128i, __m128i)` - First stream `(abef, cdgh)` state.
/// - `(__m128i, __m128i)` - Second stream `(abef, cdgh)` state.
/// - `[__m128i; 4]` - First stream 16 big-endian words.
/// - `[__m128i; 4]` - Second stream 16 big-endian words.
/// - `*const __m128i` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `((__m128i, __m128i), (__m128i, __m128i))` - Updated `(abef, cdgh)` pairs for both streams.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
unsafe fn sha256_block_dual_words_x86_sha(
    init_a: (__m128i, __m128i),
    init_b: (__m128i, __m128i),
    words_a: [__m128i; 4],
    words_b: [__m128i; 4],
    k_ptr: *const __m128i,
) -> ((__m128i, __m128i), (__m128i, __m128i)) {
    let (a0_save, a1_save): (__m128i, __m128i) = init_a;
    let (b0_save, b1_save): (__m128i, __m128i) = init_b;
    let [mut ma0, mut ma1, mut ma2, mut ma3]: [__m128i; 4] = words_a;
    let [mut mb0, mut mb1, mut mb2, mut mb3]: [__m128i; 4] = words_b;
    unsafe {
        let mut sa0: __m128i = a0_save;
        let mut sa1: __m128i = a1_save;
        let mut sb0: __m128i = b0_save;
        let mut sb1: __m128i = b1_save;
        let mut rg: usize = 0;
        while rg < 12 {
            let k0: __m128i = _mm_loadu_si128(k_ptr.add(rg));
            let mut msga0: __m128i = _mm_add_epi32(ma0, k0);
            let mut msgb0: __m128i = _mm_add_epi32(mb0, k0);
            sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga0);
            sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb0);
            msga0 = _mm_shuffle_epi32(msga0, 0x0E);
            msgb0 = _mm_shuffle_epi32(msgb0, 0x0E);
            sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga0);
            sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb0);
            ma0 = _mm_sha256msg1_epu32(ma0, ma1);
            mb0 = _mm_sha256msg1_epu32(mb0, mb1);
            ma0 = _mm_sha256msg2_epu32(_mm_add_epi32(ma0, _mm_alignr_epi8(ma3, ma2, 4)), ma3);
            mb0 = _mm_sha256msg2_epu32(_mm_add_epi32(mb0, _mm_alignr_epi8(mb3, mb2, 4)), mb3);
            let k1: __m128i = _mm_loadu_si128(k_ptr.add(rg + 1));
            let mut msga1: __m128i = _mm_add_epi32(ma1, k1);
            let mut msgb1: __m128i = _mm_add_epi32(mb1, k1);
            sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga1);
            sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb1);
            msga1 = _mm_shuffle_epi32(msga1, 0x0E);
            msgb1 = _mm_shuffle_epi32(msgb1, 0x0E);
            sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga1);
            sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb1);
            ma1 = _mm_sha256msg1_epu32(ma1, ma2);
            mb1 = _mm_sha256msg1_epu32(mb1, mb2);
            ma1 = _mm_sha256msg2_epu32(_mm_add_epi32(ma1, _mm_alignr_epi8(ma0, ma3, 4)), ma0);
            mb1 = _mm_sha256msg2_epu32(_mm_add_epi32(mb1, _mm_alignr_epi8(mb0, mb3, 4)), mb0);
            let k2: __m128i = _mm_loadu_si128(k_ptr.add(rg + 2));
            let mut msga2: __m128i = _mm_add_epi32(ma2, k2);
            let mut msgb2: __m128i = _mm_add_epi32(mb2, k2);
            sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga2);
            sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb2);
            msga2 = _mm_shuffle_epi32(msga2, 0x0E);
            msgb2 = _mm_shuffle_epi32(msgb2, 0x0E);
            sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga2);
            sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb2);
            ma2 = _mm_sha256msg1_epu32(ma2, ma3);
            mb2 = _mm_sha256msg1_epu32(mb2, mb3);
            ma2 = _mm_sha256msg2_epu32(_mm_add_epi32(ma2, _mm_alignr_epi8(ma1, ma0, 4)), ma1);
            mb2 = _mm_sha256msg2_epu32(_mm_add_epi32(mb2, _mm_alignr_epi8(mb1, mb0, 4)), mb1);
            let k3: __m128i = _mm_loadu_si128(k_ptr.add(rg + 3));
            let mut msga3: __m128i = _mm_add_epi32(ma3, k3);
            let mut msgb3: __m128i = _mm_add_epi32(mb3, k3);
            sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga3);
            sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb3);
            msga3 = _mm_shuffle_epi32(msga3, 0x0E);
            msgb3 = _mm_shuffle_epi32(msgb3, 0x0E);
            sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga3);
            sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb3);
            ma3 = _mm_sha256msg1_epu32(ma3, ma0);
            mb3 = _mm_sha256msg1_epu32(mb3, mb0);
            ma3 = _mm_sha256msg2_epu32(_mm_add_epi32(ma3, _mm_alignr_epi8(ma2, ma1, 4)), ma2);
            mb3 = _mm_sha256msg2_epu32(_mm_add_epi32(mb3, _mm_alignr_epi8(mb2, mb1, 4)), mb2);
            rg += 4;
        }
        let k12: __m128i = _mm_loadu_si128(k_ptr.add(12));
        let mut msga12: __m128i = _mm_add_epi32(ma0, k12);
        let mut msgb12: __m128i = _mm_add_epi32(mb0, k12);
        sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga12);
        sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb12);
        msga12 = _mm_shuffle_epi32(msga12, 0x0E);
        msgb12 = _mm_shuffle_epi32(msgb12, 0x0E);
        sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga12);
        sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb12);
        let k13: __m128i = _mm_loadu_si128(k_ptr.add(13));
        let mut msga13: __m128i = _mm_add_epi32(ma1, k13);
        let mut msgb13: __m128i = _mm_add_epi32(mb1, k13);
        sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga13);
        sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb13);
        msga13 = _mm_shuffle_epi32(msga13, 0x0E);
        msgb13 = _mm_shuffle_epi32(msgb13, 0x0E);
        sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga13);
        sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb13);
        let k14: __m128i = _mm_loadu_si128(k_ptr.add(14));
        let mut msga14: __m128i = _mm_add_epi32(ma2, k14);
        let mut msgb14: __m128i = _mm_add_epi32(mb2, k14);
        sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga14);
        sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb14);
        msga14 = _mm_shuffle_epi32(msga14, 0x0E);
        msgb14 = _mm_shuffle_epi32(msgb14, 0x0E);
        sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga14);
        sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb14);
        let k15: __m128i = _mm_loadu_si128(k_ptr.add(15));
        let mut msga15: __m128i = _mm_add_epi32(ma3, k15);
        let mut msgb15: __m128i = _mm_add_epi32(mb3, k15);
        sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga15);
        sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb15);
        msga15 = _mm_shuffle_epi32(msga15, 0x0E);
        msgb15 = _mm_shuffle_epi32(msgb15, 0x0E);
        sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga15);
        sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb15);
        (
            (_mm_add_epi32(sa0, a0_save), _mm_add_epi32(sa1, a1_save)),
            (_mm_add_epi32(sb0, b0_save), _mm_add_epi32(sb1, b1_save)),
        )
    }
}

/// Computes two 43-byte Base64URL HS256 signatures in parallel using 2-stream interleaved x86_64 Intel SHA-NI from a prefixed midstate.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate after `ipad` and `prefix_bytes`.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `usize` - Number of shared prefix bytes already absorbed into `inner_state` (multiple of 64).
/// - `[&[u8]; 2]` - Two signing input tails after `prefix_bytes`.
/// - `[*mut u8; 2]` - Two destination pointers each holding at least 43 writable bytes.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
unsafe fn hmac_sha256_sign_b64_batch_2_prefixed_x86_sha(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    prefix_bytes: usize,
    tails: [&[u8]; 2],
    out_ptrs: [*mut u8; 2],
) {
    unsafe {
        let shuf_mask: __m128i = _mm_set_epi8(12, 13, 14, 15, 8, 9, 10, 11, 4, 5, 6, 7, 0, 1, 2, 3);
        let k_ptr: *const __m128i = SHA256_K.as_ptr().cast::<__m128i>();
        let (in0, in1): (__m128i, __m128i) = sha256_load_state_x86_sha(inner_state);
        let (ca, ra): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) = tails[0].as_chunks::<SHA256_BLOCK_LEN>();
        let (cb, rb): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) = tails[1].as_chunks::<SHA256_BLOCK_LEN>();
        let common: usize = ca.len().min(cb.len());
        let mut sa: (__m128i, __m128i) = (in0, in1);
        let mut sb: (__m128i, __m128i) = (in0, in1);
        let mut idx: usize = 0;
        if common > 0 && eq_32_bytes(ca[0].as_ptr(), cb[0].as_ptr()) {
            let pa: *const __m128i = ca[0].as_ptr().cast::<__m128i>();
            let pb: *const __m128i = cb[0].as_ptr().cast::<__m128i>();
            let pre: Sha256W01PreX86 =
                sha256_precompute_w01_x86_sha((in0, in1), pa, k_ptr, shuf_mask);
            let w23_a: [__m128i; 2] = [
                _mm_shuffle_epi8(_mm_loadu_si128(pa.add(2)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pa.add(3)), shuf_mask),
            ];
            let w23_b: [__m128i; 2] = [
                _mm_shuffle_epi8(_mm_loadu_si128(pb.add(2)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pb.add(3)), shuf_mask),
            ];
            (sa, sb) = sha256_block_dual_shared_w01_x86_sha((in0, in1), pre, w23_a, w23_b, k_ptr);
            idx = 1;
        }
        while idx < common {
            let pa: *const __m128i = ca[idx].as_ptr().cast::<__m128i>();
            let pb: *const __m128i = cb[idx].as_ptr().cast::<__m128i>();
            let wa: [__m128i; 4] = [
                _mm_shuffle_epi8(_mm_loadu_si128(pa), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pa.add(1)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pa.add(2)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pa.add(3)), shuf_mask),
            ];
            let wb: [__m128i; 4] = [
                _mm_shuffle_epi8(_mm_loadu_si128(pb), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pb.add(1)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pb.add(2)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pb.add(3)), shuf_mask),
            ];
            (sa, sb) = sha256_block_dual_words_x86_sha(sa, sb, wa, wb, k_ptr);
            idx += 1;
        }
        let base_bytes: usize = SHA256_BLOCK_LEN + prefix_bytes;
        let bits_a: u64 = ((base_bytes + tails[0].len()) as u64).wrapping_mul(8);
        let bits_b: u64 = ((base_bytes + tails[1].len()) as u64).wrapping_mul(8);
        if ca.len() == common && cb.len() == common && ra.len() < 56 && rb.len() < 56 {
            let mut ba: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
            copy_short_bytes(ra.as_ptr(), ba.as_mut_ptr(), ra.len());
            ba[ra.len()] = 0x80;
            write_unaligned(ba.as_mut_ptr().add(56).cast::<u64>(), bits_a.to_be());
            let mut bb: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
            copy_short_bytes(rb.as_ptr(), bb.as_mut_ptr(), rb.len());
            bb[rb.len()] = 0x80;
            write_unaligned(bb.as_mut_ptr().add(56).cast::<u64>(), bits_b.to_be());
            let pa: *const __m128i = ba.as_ptr().cast::<__m128i>();
            let pb: *const __m128i = bb.as_ptr().cast::<__m128i>();
            let wa: [__m128i; 4] = [
                _mm_shuffle_epi8(_mm_loadu_si128(pa), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pa.add(1)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pa.add(2)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pa.add(3)), shuf_mask),
            ];
            let wb: [__m128i; 4] = [
                _mm_shuffle_epi8(_mm_loadu_si128(pb), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pb.add(1)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pb.add(2)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pb.add(3)), shuf_mask),
            ];
            (sa, sb) = sha256_block_dual_words_x86_sha(sa, sb, wa, wb, k_ptr);
        } else {
            let tail_off: usize = common * SHA256_BLOCK_LEN;
            for (st, msg, bits) in [
                (&mut sa, &tails[0][tail_off..], bits_a),
                (&mut sb, &tails[1][tail_off..], bits_b),
            ] {
                let (tc, tr): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
                    msg.as_chunks::<SHA256_BLOCK_LEN>();
                for blk in tc {
                    *st = sha256_block_regs_x86_sha(st.0, st.1, blk.as_ptr(), k_ptr, shuf_mask);
                }
                let mut buf: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
                copy_short_bytes(tr.as_ptr(), buf.as_mut_ptr(), tr.len());
                buf[tr.len()] = 0x80;
                if tr.len() >= 56 {
                    *st = sha256_block_regs_x86_sha(st.0, st.1, buf.as_ptr(), k_ptr, shuf_mask);
                    buf = [0u8; SHA256_BLOCK_LEN];
                }
                write_unaligned(buf.as_mut_ptr().add(56).cast::<u64>(), bits.to_be());
                *st = sha256_block_regs_x86_sha(st.0, st.1, buf.as_ptr(), k_ptr, shuf_mask);
            }
        }
        let m2: __m128i = _mm_set_epi32(0, 0, 0, 0x8000_0000u32 as i32);
        let m3: __m128i = _mm_set_epi32(768, 0, 0, 0);
        let ta_tmp: __m128i = _mm_shuffle_epi32(sa.0, 0x1B);
        let ta_st1: __m128i = _mm_shuffle_epi32(sa.1, 0xB1);
        let wa: [__m128i; 4] = [
            _mm_blend_epi16(ta_tmp, ta_st1, 0xF0),
            _mm_alignr_epi8(ta_st1, ta_tmp, 8),
            m2,
            m3,
        ];
        let tb_tmp: __m128i = _mm_shuffle_epi32(sb.0, 0x1B);
        let tb_st1: __m128i = _mm_shuffle_epi32(sb.1, 0xB1);
        let wb: [__m128i; 4] = [
            _mm_blend_epi16(tb_tmp, tb_st1, 0xF0),
            _mm_alignr_epi8(tb_st1, tb_tmp, 8),
            m2,
            m3,
        ];
        let outer: (__m128i, __m128i) = sha256_load_state_x86_sha(outer_state);
        let ((fa0, fa1), (fb0, fb1)): ((__m128i, __m128i), (__m128i, __m128i)) =
            sha256_block_dual_words_x86_sha(outer, outer, wa, wb, k_ptr);
        for (lane, (f0, f1)) in [(fa0, fa1), (fb0, fb1)].into_iter().enumerate() {
            let mut st_words: [u32; 8] = [0u32; 8];
            sha256_store_state_x86_sha(f0, f1, &mut st_words);
            let mut raw: [u8; SHA256_DIGEST_LEN] = [0u8; SHA256_DIGEST_LEN];
            let mut wi: usize = 0;
            while wi < 8 {
                let bytes: [u8; 4] = st_words[wi].to_be_bytes();
                let off: usize = wi * 4;
                raw[off] = bytes[0];
                raw[off + 1] = bytes[1];
                raw[off + 2] = bytes[2];
                raw[off + 3] = bytes[3];
                wi += 1;
            }
            b64url_encode_raw(&raw, out_ptrs[lane]);
        }
    }
}

/// Computes four 43-byte Base64URL HS256 signatures via two 2-stream interleaved x86_64 Intel SHA-NI passes.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate after `ipad` and `prefix_bytes`.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `usize` - Number of shared prefix bytes already absorbed into `inner_state` (multiple of 64).
/// - `[&[u8]; 4]` - Four signing input tails after `prefix_bytes`.
/// - `[*mut u8; 4]` - Four destination pointers each holding at least 43 writable bytes.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
unsafe fn hmac_sha256_sign_b64_batch_4_prefixed_x86_sha(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    prefix_bytes: usize,
    tails: [&[u8]; 4],
    out_ptrs: [*mut u8; 4],
) {
    unsafe {
        hmac_sha256_sign_b64_batch_2_prefixed_x86_sha(
            inner_state,
            outer_state,
            prefix_bytes,
            [tails[0], tails[1]],
            [out_ptrs[0], out_ptrs[1]],
        );
        hmac_sha256_sign_b64_batch_2_prefixed_x86_sha(
            inner_state,
            outer_state,
            prefix_bytes,
            [tails[2], tails[3]],
            [out_ptrs[2], out_ptrs[3]],
        );
    }
}

/// Rotates eight 32-bit lanes right by compile-time constant `R` (`L = 32 - R`) in an AVX2 YMM vector.
///
/// # Arguments
///
/// - `__m256i` - Input vector of eight 32-bit words.
///
/// # Returns
///
/// - `__m256i` - Lane-wise right-rotated vector.
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "sha"))]
#[cfg(any(target_feature = "avx2", not(debug_assertions)))]
#[target_feature(enable = "avx2")]
unsafe fn sha256_rotr_avx2<const R: i32, const L: i32>(x: __m256i) -> __m256i {
    _mm256_or_si256(_mm256_srli_epi32::<R>(x), _mm256_slli_epi32::<L>(x))
}

/// Compresses eight independent 16-word SHA-256 blocks vertically in parallel across the 8 `u32` lanes of AVX2 YMM registers.
///
/// # Arguments
///
/// - `&mut [__m256i; 8]` - Eight-word vertical state `[a..h]` across 8 independent streams.
/// - `&[__m256i; 16]` - Sixteen transposed big-endian message word vectors across 8 independent streams.
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "sha"))]
#[cfg(any(target_feature = "avx2", not(debug_assertions)))]
#[target_feature(enable = "avx2")]
unsafe fn sha256_block_8way_avx2(state: &mut [__m256i; 8], init_w: &[__m256i; 16]) {
    let mut w: [__m256i; 16] = *init_w;
    let mut a: __m256i = state[0];
    let mut b: __m256i = state[1];
    let mut c: __m256i = state[2];
    let mut d: __m256i = state[3];
    let mut e: __m256i = state[4];
    let mut f: __m256i = state[5];
    let mut g: __m256i = state[6];
    let mut h: __m256i = state[7];
    let mut round: usize = 0;
    while round < 64 {
        let wi: __m256i = if round < 16 {
            w[round]
        } else {
            let w15: __m256i = w[(round + 1) & 15];
            let w2: __m256i = w[(round + 14) & 15];
            let s0: __m256i = _mm256_xor_si256(
                _mm256_xor_si256(unsafe { sha256_rotr_avx2::<7, 25>(w15) }, unsafe {
                    sha256_rotr_avx2::<18, 14>(w15)
                }),
                _mm256_srli_epi32::<3>(w15),
            );
            let s1: __m256i = _mm256_xor_si256(
                _mm256_xor_si256(unsafe { sha256_rotr_avx2::<17, 15>(w2) }, unsafe {
                    sha256_rotr_avx2::<19, 13>(w2)
                }),
                _mm256_srli_epi32::<10>(w2),
            );
            let next: __m256i = _mm256_add_epi32(
                _mm256_add_epi32(w[round & 15], s0),
                _mm256_add_epi32(w[(round + 9) & 15], s1),
            );
            w[round & 15] = next;
            next
        };
        let sig1: __m256i = _mm256_xor_si256(
            _mm256_xor_si256(unsafe { sha256_rotr_avx2::<6, 26>(e) }, unsafe {
                sha256_rotr_avx2::<11, 21>(e)
            }),
            unsafe { sha256_rotr_avx2::<25, 7>(e) },
        );
        let ch: __m256i = _mm256_xor_si256(_mm256_and_si256(e, f), _mm256_andnot_si256(e, g));
        let k_vec: __m256i = _mm256_set1_epi32(SHA256_K[round] as i32);
        let t1: __m256i = _mm256_add_epi32(
            _mm256_add_epi32(_mm256_add_epi32(h, sig1), ch),
            _mm256_add_epi32(k_vec, wi),
        );
        let sig0: __m256i = _mm256_xor_si256(
            _mm256_xor_si256(unsafe { sha256_rotr_avx2::<2, 30>(a) }, unsafe {
                sha256_rotr_avx2::<13, 19>(a)
            }),
            unsafe { sha256_rotr_avx2::<22, 10>(a) },
        );
        let maj: __m256i = _mm256_xor_si256(
            _mm256_xor_si256(_mm256_and_si256(a, b), _mm256_and_si256(a, c)),
            _mm256_and_si256(b, c),
        );
        let t2: __m256i = _mm256_add_epi32(sig0, maj);
        h = g;
        g = f;
        f = e;
        e = _mm256_add_epi32(d, t1);
        d = c;
        c = b;
        b = a;
        a = _mm256_add_epi32(t1, t2);
        round += 1;
    }
    state[0] = _mm256_add_epi32(state[0], a);
    state[1] = _mm256_add_epi32(state[1], b);
    state[2] = _mm256_add_epi32(state[2], c);
    state[3] = _mm256_add_epi32(state[3], d);
    state[4] = _mm256_add_epi32(state[4], e);
    state[5] = _mm256_add_epi32(state[5], f);
    state[6] = _mm256_add_epi32(state[6], g);
    state[7] = _mm256_add_epi32(state[7], h);
}

/// Computes four 43-byte Base64URL HS256 signatures in parallel using vertical AVX2 SHA-256 YMM SIMD from a prefixed midstate.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate after `ipad` and `prefix_bytes`.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `usize` - Number of shared prefix bytes already absorbed into `inner_state` (multiple of 64).
/// - `[&[u8]; 4]` - Four signing input tails after `prefix_bytes`.
/// - `[*mut u8; 4]` - Four destination pointers each holding at least 43 writable bytes.
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "sha"))]
#[cfg(any(target_feature = "avx2", not(debug_assertions)))]
#[target_feature(enable = "avx2")]
unsafe fn hmac_sha256_sign_b64_batch_4_prefixed_x86_avx2(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    prefix_bytes: usize,
    tails: [&[u8]; 4],
    out_ptrs: [*mut u8; 4],
) {
    let all_short: bool =
        tails[0].len() < 56 && tails[1].len() < 56 && tails[2].len() < 56 && tails[3].len() < 56;
    if !all_short {
        let mut lane: usize = 0;
        while lane < 4 {
            let digest: [u8; SHA256_DIGEST_LEN] = hmac_sha256_from_midstate_portable(
                inner_state,
                outer_state,
                prefix_bytes,
                tails[lane],
            );
            unsafe {
                b64url_encode_raw(&digest, out_ptrs[lane]);
            }
            lane += 1;
        }
        return;
    }
    let base_bytes: usize = SHA256_BLOCK_LEN + prefix_bytes;
    let mut bufs: [[u8; SHA256_BLOCK_LEN]; 4] = [[0u8; SHA256_BLOCK_LEN]; 4];
    let mut lane: usize = 0;
    while lane < 4 {
        let tail_s: &[u8] = tails[lane];
        let bits: u64 = ((base_bytes + tail_s.len()) as u64).wrapping_mul(8);
        unsafe {
            copy_short_bytes(tail_s.as_ptr(), bufs[lane].as_mut_ptr(), tail_s.len());
            bufs[lane][tail_s.len()] = 0x80;
            write_unaligned(bufs[lane].as_mut_ptr().add(56).cast::<u64>(), bits.to_be());
        }
        lane += 1;
    }
    let mut w_in: [__m256i; 16] = [_mm256_set1_epi32(0); 16];
    let mut wi: usize = 0;
    while wi < 16 {
        let off: usize = wi * 4;
        let w0: i32 = u32::from_be_bytes([
            bufs[0][off],
            bufs[0][off + 1],
            bufs[0][off + 2],
            bufs[0][off + 3],
        ]) as i32;
        let w1: i32 = u32::from_be_bytes([
            bufs[1][off],
            bufs[1][off + 1],
            bufs[1][off + 2],
            bufs[1][off + 3],
        ]) as i32;
        let w2: i32 = u32::from_be_bytes([
            bufs[2][off],
            bufs[2][off + 1],
            bufs[2][off + 2],
            bufs[2][off + 3],
        ]) as i32;
        let w3: i32 = u32::from_be_bytes([
            bufs[3][off],
            bufs[3][off + 1],
            bufs[3][off + 2],
            bufs[3][off + 3],
        ]) as i32;
        w_in[wi] = _mm256_setr_epi32(w0, w1, w2, w3, 0, 0, 0, 0);
        wi += 1;
    }
    let mut in_st: [__m256i; 8] = [
        _mm256_set1_epi32(inner_state[0] as i32),
        _mm256_set1_epi32(inner_state[1] as i32),
        _mm256_set1_epi32(inner_state[2] as i32),
        _mm256_set1_epi32(inner_state[3] as i32),
        _mm256_set1_epi32(inner_state[4] as i32),
        _mm256_set1_epi32(inner_state[5] as i32),
        _mm256_set1_epi32(inner_state[6] as i32),
        _mm256_set1_epi32(inner_state[7] as i32),
    ];
    unsafe {
        sha256_block_8way_avx2(&mut in_st, &w_in);
    }
    let zero_v: __m256i = _mm256_set1_epi32(0);
    let w_out: [__m256i; 16] = [
        in_st[0],
        in_st[1],
        in_st[2],
        in_st[3],
        in_st[4],
        in_st[5],
        in_st[6],
        in_st[7],
        _mm256_set1_epi32(0x8000_0000u32 as i32),
        zero_v,
        zero_v,
        zero_v,
        zero_v,
        zero_v,
        zero_v,
        _mm256_set1_epi32(768),
    ];
    let mut out_st: [__m256i; 8] = [
        _mm256_set1_epi32(outer_state[0] as i32),
        _mm256_set1_epi32(outer_state[1] as i32),
        _mm256_set1_epi32(outer_state[2] as i32),
        _mm256_set1_epi32(outer_state[3] as i32),
        _mm256_set1_epi32(outer_state[4] as i32),
        _mm256_set1_epi32(outer_state[5] as i32),
        _mm256_set1_epi32(outer_state[6] as i32),
        _mm256_set1_epi32(outer_state[7] as i32),
    ];
    unsafe {
        sha256_block_8way_avx2(&mut out_st, &w_out);
    }
    let mut words: [[u32; 8]; 8] = [[0u32; 8]; 8];
    let mut si: usize = 0;
    while si < 8 {
        unsafe {
            _mm256_storeu_si256(words[si].as_mut_ptr().cast::<__m256i>(), out_st[si]);
        }
        si += 1;
    }
    let mut out_lane: usize = 0;
    while out_lane < 4 {
        let mut raw: [u8; SHA256_DIGEST_LEN] = [0u8; SHA256_DIGEST_LEN];
        let mut w_idx: usize = 0;
        while w_idx < 8 {
            let bytes: [u8; 4] = words[w_idx][out_lane].to_be_bytes();
            let off: usize = w_idx * 4;
            raw[off] = bytes[0];
            raw[off + 1] = bytes[1];
            raw[off + 2] = bytes[2];
            raw[off + 3] = bytes[3];
            w_idx += 1;
        }
        unsafe {
            b64url_encode_raw(&raw, out_ptrs[out_lane]);
        }
        out_lane += 1;
    }
}

/// Verifies two 43-byte Base64URL HS256 signatures in parallel via dual-stream Intel SHA-NI from a prefixed midstate.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate after `ipad` and `prefix_bytes`.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `usize` - Number of shared prefix bytes already absorbed into `inner_state` (multiple of 64).
/// - `[&[u8]; 2]` - Pair of signing input tails after `prefix_bytes`.
/// - `[&[u8; HS256_SIGNATURE_B64_LEN]; 2]` - Pair of candidate 43-byte Base64URL signatures.
///
/// # Returns
///
/// - `[bool; 2]` - Per-token constant-time verification flags.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
unsafe fn hmac_sha256_verify_b64_batch_2_prefixed_x86_sha(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    prefix_bytes: usize,
    messages: [&[u8]; 2],
    sigs: [&[u8; HS256_SIGNATURE_B64_LEN]; 2],
) -> [bool; 2] {
    unsafe {
        let shuf_mask: __m128i = _mm_set_epi8(12, 13, 14, 15, 8, 9, 10, 11, 4, 5, 6, 7, 0, 1, 2, 3);
        let k_ptr: *const __m128i = SHA256_K.as_ptr().cast::<__m128i>();
        let (in0, in1): (__m128i, __m128i) = sha256_load_state_x86_sha(inner_state);
        let (ca, ra): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            messages[0].as_chunks::<SHA256_BLOCK_LEN>();
        let (cb, rb): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            messages[1].as_chunks::<SHA256_BLOCK_LEN>();
        let common: usize = ca.len().min(cb.len());
        let mut sa: (__m128i, __m128i) = (in0, in1);
        let mut sb: (__m128i, __m128i) = (in0, in1);
        let mut idx: usize = 0;
        if common > 0 && eq_32_bytes(ca[0].as_ptr(), cb[0].as_ptr()) {
            let pa: *const __m128i = ca[0].as_ptr().cast::<__m128i>();
            let pb: *const __m128i = cb[0].as_ptr().cast::<__m128i>();
            let pre: Sha256W01PreX86 =
                sha256_precompute_w01_x86_sha((in0, in1), pa, k_ptr, shuf_mask);
            let w23_a: [__m128i; 2] = [
                _mm_shuffle_epi8(_mm_loadu_si128(pa.add(2)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pa.add(3)), shuf_mask),
            ];
            let w23_b: [__m128i; 2] = [
                _mm_shuffle_epi8(_mm_loadu_si128(pb.add(2)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pb.add(3)), shuf_mask),
            ];
            (sa, sb) = sha256_block_dual_shared_w01_x86_sha((in0, in1), pre, w23_a, w23_b, k_ptr);
            idx = 1;
        }
        while idx < common {
            let pa: *const __m128i = ca[idx].as_ptr().cast::<__m128i>();
            let pb: *const __m128i = cb[idx].as_ptr().cast::<__m128i>();
            let wa: [__m128i; 4] = [
                _mm_shuffle_epi8(_mm_loadu_si128(pa), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pa.add(1)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pa.add(2)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pa.add(3)), shuf_mask),
            ];
            let wb: [__m128i; 4] = [
                _mm_shuffle_epi8(_mm_loadu_si128(pb), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pb.add(1)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pb.add(2)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pb.add(3)), shuf_mask),
            ];
            (sa, sb) = sha256_block_dual_words_x86_sha(sa, sb, wa, wb, k_ptr);
            idx += 1;
        }
        let base_bytes: usize = SHA256_BLOCK_LEN + prefix_bytes;
        let bits_a: u64 = ((base_bytes + messages[0].len()) as u64).wrapping_mul(8);
        let bits_b: u64 = ((base_bytes + messages[1].len()) as u64).wrapping_mul(8);
        if ca.len() == common && cb.len() == common && ra.len() < 56 && rb.len() < 56 {
            let mut ba: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
            copy_short_bytes(ra.as_ptr(), ba.as_mut_ptr(), ra.len());
            ba[ra.len()] = 0x80;
            write_unaligned(ba.as_mut_ptr().add(56).cast::<u64>(), bits_a.to_be());
            let mut bb: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
            copy_short_bytes(rb.as_ptr(), bb.as_mut_ptr(), rb.len());
            bb[rb.len()] = 0x80;
            write_unaligned(bb.as_mut_ptr().add(56).cast::<u64>(), bits_b.to_be());
            let pa: *const __m128i = ba.as_ptr().cast::<__m128i>();
            let pb: *const __m128i = bb.as_ptr().cast::<__m128i>();
            let wa: [__m128i; 4] = [
                _mm_shuffle_epi8(_mm_loadu_si128(pa), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pa.add(1)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pa.add(2)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pa.add(3)), shuf_mask),
            ];
            let wb: [__m128i; 4] = [
                _mm_shuffle_epi8(_mm_loadu_si128(pb), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pb.add(1)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pb.add(2)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pb.add(3)), shuf_mask),
            ];
            (sa, sb) = sha256_block_dual_words_x86_sha(sa, sb, wa, wb, k_ptr);
        } else {
            let tail_off: usize = common * SHA256_BLOCK_LEN;
            for (st, msg, bits) in [
                (&mut sa, &messages[0][tail_off..], bits_a),
                (&mut sb, &messages[1][tail_off..], bits_b),
            ] {
                let (tc, tr): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
                    msg.as_chunks::<SHA256_BLOCK_LEN>();
                for blk in tc {
                    *st = sha256_block_regs_x86_sha(st.0, st.1, blk.as_ptr(), k_ptr, shuf_mask);
                }
                let mut buf: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
                copy_short_bytes(tr.as_ptr(), buf.as_mut_ptr(), tr.len());
                buf[tr.len()] = 0x80;
                if tr.len() >= 56 {
                    *st = sha256_block_regs_x86_sha(st.0, st.1, buf.as_ptr(), k_ptr, shuf_mask);
                    buf = [0u8; SHA256_BLOCK_LEN];
                }
                write_unaligned(buf.as_mut_ptr().add(56).cast::<u64>(), bits.to_be());
                *st = sha256_block_regs_x86_sha(st.0, st.1, buf.as_ptr(), k_ptr, shuf_mask);
            }
        }
        let m2: __m128i = _mm_set_epi32(0, 0, 0, 0x8000_0000u32 as i32);
        let m3: __m128i = _mm_set_epi32(768, 0, 0, 0);
        let ta_tmp: __m128i = _mm_shuffle_epi32(sa.0, 0x1B);
        let ta_st1: __m128i = _mm_shuffle_epi32(sa.1, 0xB1);
        let wa: [__m128i; 4] = [
            _mm_blend_epi16(ta_tmp, ta_st1, 0xF0),
            _mm_alignr_epi8(ta_st1, ta_tmp, 8),
            m2,
            m3,
        ];
        let tb_tmp: __m128i = _mm_shuffle_epi32(sb.0, 0x1B);
        let tb_st1: __m128i = _mm_shuffle_epi32(sb.1, 0xB1);
        let wb: [__m128i; 4] = [
            _mm_blend_epi16(tb_tmp, tb_st1, 0xF0),
            _mm_alignr_epi8(tb_st1, tb_tmp, 8),
            m2,
            m3,
        ];
        let outer: (__m128i, __m128i) = sha256_load_state_x86_sha(outer_state);
        let ((fa0, fa1), (fb0, fb1)): ((__m128i, __m128i), (__m128i, __m128i)) =
            sha256_block_dual_words_x86_sha(outer, outer, wa, wb, k_ptr);
        let mut results: [bool; 2] = [false; 2];
        for (lane, (f0, f1)) in [(fa0, fa1), (fb0, fb1)].into_iter().enumerate() {
            let mut st_words: [u32; 8] = [0u32; 8];
            sha256_store_state_x86_sha(f0, f1, &mut st_words);
            let mut raw: [u8; SHA256_DIGEST_LEN] = [0u8; SHA256_DIGEST_LEN];
            let mut wi: usize = 0;
            while wi < 8 {
                let bytes: [u8; 4] = st_words[wi].to_be_bytes();
                let off: usize = wi * 4;
                raw[off] = bytes[0];
                raw[off + 1] = bytes[1];
                raw[off + 2] = bytes[2];
                raw[off + 3] = bytes[3];
                wi += 1;
            }
            let mut enc: [u8; HS256_SIGNATURE_B64_LEN] = [0u8; HS256_SIGNATURE_B64_LEN];
            b64url_encode_raw(&raw, enc.as_mut_ptr());
            let mut diff: u8 = 0;
            let mut bi: usize = 0;
            while bi < HS256_SIGNATURE_B64_LEN {
                diff |= enc[bi] ^ sigs[lane][bi];
                bi += 1;
            }
            results[lane] = black_box(diff) == 0;
        }
        results
    }
}

/// Verifies two 43-byte Base64URL HS256 signatures in parallel via dual-stream x86_64 Intel SHA-NI in constant time.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `[&[u8]; 2]` - Pair of signing inputs (`header_b64.payload_b64`).
/// - `[&[u8; HS256_SIGNATURE_B64_LEN]; 2]` - Pair of candidate 43-byte Base64URL signatures.
///
/// # Returns
///
/// - `[bool; 2]` - Per-token constant-time verification flags.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
unsafe fn hmac_sha256_verify_b64_batch_2_x86_sha(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    messages: [&[u8]; 2],
    sigs: [&[u8; HS256_SIGNATURE_B64_LEN]; 2],
) -> [bool; 2] {
    unsafe {
        hmac_sha256_verify_b64_batch_2_prefixed_x86_sha(inner_state, outer_state, 0, messages, sigs)
    }
}

/// Fused x86_64 Intel SHA-NI inner+outer HMAC-SHA256 keeping state resident in XMM registers.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate (after `ipad` and `prefix_bytes`).
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `usize` - Message prefix bytes already absorbed into `inner_state` (multiple of 64).
/// - `&[u8]` - Remaining signing input tail bytes.
///
/// # Returns
///
/// - `[u8; SHA256_DIGEST_LEN]` - 32-byte big-endian HMAC-SHA256 digest.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
unsafe fn hmac_sha256_x86_sha(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    prefix_bytes: usize,
    message: &[u8],
) -> [u8; SHA256_DIGEST_LEN] {
    let total_bytes: u64 =
        ((SHA256_BLOCK_LEN + prefix_bytes) as u64).wrapping_add(message.len() as u64);
    let (chunks, rem): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) = message.as_chunks::<SHA256_BLOCK_LEN>();
    let mut final_state: [u32; 8] = [0u32; 8];
    unsafe {
        let shuf_mask: __m128i = _mm_set_epi8(12, 13, 14, 15, 8, 9, 10, 11, 4, 5, 6, 7, 0, 1, 2, 3);
        let k_ptr: *const __m128i = SHA256_K.as_ptr().cast::<__m128i>();
        let (mut st0, mut st1): (__m128i, __m128i) = sha256_load_state_x86_sha(inner_state);
        for block in chunks {
            (st0, st1) = sha256_block_regs_x86_sha(st0, st1, block.as_ptr(), k_ptr, shuf_mask);
        }
        let mut buf: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
        copy_short_bytes(rem.as_ptr(), buf.as_mut_ptr(), rem.len());
        buf[rem.len()] = 0x80;
        if rem.len() >= 56 {
            (st0, st1) = sha256_block_regs_x86_sha(st0, st1, buf.as_ptr(), k_ptr, shuf_mask);
            buf = [0u8; SHA256_BLOCK_LEN];
        }
        let bit_len: u64 = total_bytes.wrapping_mul(8);
        write_unaligned(buf.as_mut_ptr().add(56).cast::<u64>(), bit_len.to_be());
        (st0, st1) = sha256_block_regs_x86_sha(st0, st1, buf.as_ptr(), k_ptr, shuf_mask);
        let out_tmp: __m128i = _mm_shuffle_epi32(st0, 0x1B);
        let out_st1: __m128i = _mm_shuffle_epi32(st1, 0xB1);
        let mut m0: __m128i = _mm_blend_epi16(out_tmp, out_st1, 0xF0);
        let mut m1: __m128i = _mm_alignr_epi8(out_st1, out_tmp, 8);
        let mut m2: __m128i = _mm_set_epi32(0, 0, 0, 0x8000_0000u32 as i32);
        let mut m3: __m128i = _mm_set_epi32(768, 0, 0, 0);
        let (ost0_save, ost1_save): (__m128i, __m128i) = sha256_load_state_x86_sha(outer_state);
        let mut ost0: __m128i = ost0_save;
        let mut ost1: __m128i = ost1_save;
        let mut round_group: usize = 0;
        while round_group < 12 {
            let mut msg0: __m128i = _mm_add_epi32(m0, _mm_loadu_si128(k_ptr.add(round_group)));
            ost1 = _mm_sha256rnds2_epu32(ost1, ost0, msg0);
            msg0 = _mm_shuffle_epi32(msg0, 0x0E);
            ost0 = _mm_sha256rnds2_epu32(ost0, ost1, msg0);
            m0 = _mm_sha256msg1_epu32(m0, m1);
            m0 = _mm_sha256msg2_epu32(_mm_add_epi32(m0, _mm_alignr_epi8(m3, m2, 4)), m3);
            let mut msg1: __m128i = _mm_add_epi32(m1, _mm_loadu_si128(k_ptr.add(round_group + 1)));
            ost1 = _mm_sha256rnds2_epu32(ost1, ost0, msg1);
            msg1 = _mm_shuffle_epi32(msg1, 0x0E);
            ost0 = _mm_sha256rnds2_epu32(ost0, ost1, msg1);
            m1 = _mm_sha256msg1_epu32(m1, m2);
            m1 = _mm_sha256msg2_epu32(_mm_add_epi32(m1, _mm_alignr_epi8(m0, m3, 4)), m0);
            let mut msg2: __m128i = _mm_add_epi32(m2, _mm_loadu_si128(k_ptr.add(round_group + 2)));
            ost1 = _mm_sha256rnds2_epu32(ost1, ost0, msg2);
            msg2 = _mm_shuffle_epi32(msg2, 0x0E);
            ost0 = _mm_sha256rnds2_epu32(ost0, ost1, msg2);
            m2 = _mm_sha256msg1_epu32(m2, m3);
            m2 = _mm_sha256msg2_epu32(_mm_add_epi32(m2, _mm_alignr_epi8(m1, m0, 4)), m1);
            let mut msg3: __m128i = _mm_add_epi32(m3, _mm_loadu_si128(k_ptr.add(round_group + 3)));
            ost1 = _mm_sha256rnds2_epu32(ost1, ost0, msg3);
            msg3 = _mm_shuffle_epi32(msg3, 0x0E);
            ost0 = _mm_sha256rnds2_epu32(ost0, ost1, msg3);
            m3 = _mm_sha256msg1_epu32(m3, m0);
            m3 = _mm_sha256msg2_epu32(_mm_add_epi32(m3, _mm_alignr_epi8(m2, m1, 4)), m2);
            round_group += 4;
        }
        let mut msg12: __m128i = _mm_add_epi32(m0, _mm_loadu_si128(k_ptr.add(12)));
        ost1 = _mm_sha256rnds2_epu32(ost1, ost0, msg12);
        msg12 = _mm_shuffle_epi32(msg12, 0x0E);
        ost0 = _mm_sha256rnds2_epu32(ost0, ost1, msg12);
        let mut msg13: __m128i = _mm_add_epi32(m1, _mm_loadu_si128(k_ptr.add(13)));
        ost1 = _mm_sha256rnds2_epu32(ost1, ost0, msg13);
        msg13 = _mm_shuffle_epi32(msg13, 0x0E);
        ost0 = _mm_sha256rnds2_epu32(ost0, ost1, msg13);
        let mut msg14: __m128i = _mm_add_epi32(m2, _mm_loadu_si128(k_ptr.add(14)));
        ost1 = _mm_sha256rnds2_epu32(ost1, ost0, msg14);
        msg14 = _mm_shuffle_epi32(msg14, 0x0E);
        ost0 = _mm_sha256rnds2_epu32(ost0, ost1, msg14);
        let mut msg15: __m128i = _mm_add_epi32(m3, _mm_loadu_si128(k_ptr.add(15)));
        ost1 = _mm_sha256rnds2_epu32(ost1, ost0, msg15);
        msg15 = _mm_shuffle_epi32(msg15, 0x0E);
        ost0 = _mm_sha256rnds2_epu32(ost0, ost1, msg15);
        sha256_store_state_x86_sha(
            _mm_add_epi32(ost0, ost0_save),
            _mm_add_epi32(ost1, ost1_save),
            &mut final_state,
        );
    }
    let mut out: [u8; SHA256_DIGEST_LEN] = [0u8; SHA256_DIGEST_LEN];
    let mut i: usize = 0;
    while i < 8 {
        let bytes: [u8; 4] = final_state[i].to_be_bytes();
        let off: usize = i * 4;
        out[off] = bytes[0];
        out[off + 1] = bytes[1];
        out[off + 2] = bytes[2];
        out[off + 3] = bytes[3];
        i += 1;
    }
    out
}

/// Computes an HS256 tag directly onto the stack from precomputed inner/outer midstates (portable).
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate (after `ipad` and `prefix_bytes`).
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `usize` - Message prefix bytes already absorbed into `inner_state` (multiple of 64).
/// - `&[u8]` - Remaining signing input bytes.
///
/// # Returns
///
/// - `[u8; SHA256_DIGEST_LEN]` - 32-byte HMAC-SHA256 digest.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
#[inline]
fn hmac_sha256_from_midstate_portable(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    prefix_bytes: usize,
    message: &[u8],
) -> [u8; SHA256_DIGEST_LEN] {
    #[cfg(all(target_arch = "x86_64", target_feature = "sha"))]
    {
        return unsafe { hmac_sha256_x86_sha(inner_state, outer_state, prefix_bytes, message) };
    }
    #[cfg(not(all(target_arch = "x86_64", target_feature = "sha")))]
    {
        #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
        if has_x86_sha() {
            return unsafe { hmac_sha256_x86_sha(inner_state, outer_state, prefix_bytes, message) };
        }
        let inner_digest: [u8; SHA256_DIGEST_LEN] = sha256_oneshot_from_state(
            *inner_state,
            (SHA256_BLOCK_LEN + prefix_bytes) as u64,
            message,
        );
        let mut outer_block: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
        outer_block[..SHA256_DIGEST_LEN].copy_from_slice(&inner_digest);
        outer_block[SHA256_DIGEST_LEN..SHA256_BLOCK_LEN].copy_from_slice(&SHA256_OUTER_PAD_TAIL);
        let mut state: [u32; 8] = *outer_state;
        sha256_compress(&mut state, &outer_block);
        let mut out: [u8; SHA256_DIGEST_LEN] = [0u8; SHA256_DIGEST_LEN];
        let mut i: usize = 0;
        while i < 8 {
            let bytes: [u8; 4] = state[i].to_be_bytes();
            let off: usize = i * 4;
            out[off] = bytes[0];
            out[off + 1] = bytes[1];
            out[off + 2] = bytes[2];
            out[off + 3] = bytes[3];
            i += 1;
        }
        out
    }
}

/// Computes the canonical 43-byte Base64URL HS256 signature directly into `out_ptr`.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `&[u8]` - Signing input (`header_b64.payload_b64`).
/// - `*mut u8` - Destination pointer with at least 43 writable bytes.
#[cfg_attr(all(target_arch = "aarch64", target_os = "macos"), cfg(test))]
#[cfg_attr(all(target_arch = "aarch64", target_feature = "sha2"), cfg(test))]
#[inline]
pub(crate) unsafe fn hmac_sha256_b64_into(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    message: &[u8],
    out_ptr: *mut u8,
) {
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(any(target_feature = "sha2", target_os = "macos"))]
    {
        // SAFETY: ARMv8 `sha2` is guaranteed on this target; caller guarantees 43 writable bytes at `out_ptr`.
        unsafe {
            let (abcd, efgh): (uint32x4_t, uint32x4_t) =
                hmac_sha256_regs_aarch64(inner_state, outer_state, message);
            b64url_encode_sig_regs_into_aarch64(abcd, efgh, out_ptr);
        }
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
    {
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(not(debug_assertions))]
        if has_aarch64_sha2() {
            // SAFETY: Runtime check confirmed ARMv8 `sha2` support; caller guarantees 43 writable bytes.
            unsafe {
                let (abcd, efgh): (uint32x4_t, uint32x4_t) =
                    hmac_sha256_regs_aarch64(inner_state, outer_state, message);
                b64url_encode_sig_regs_into_aarch64(abcd, efgh, out_ptr);
            }
            return;
        }
        let digest: [u8; SHA256_DIGEST_LEN] =
            hmac_sha256_from_midstate_portable(inner_state, outer_state, 0, message);
        // SAFETY: Caller guarantees 43 writable bytes at `out_ptr`.
        unsafe {
            b64url_encode_raw(&digest, out_ptr);
        }
    }
}

/// Computes and writes a 43-byte Base64URL HS256 signature starting from a pre-absorbed multi-block prefix midstate on portable targets.
///
/// # Arguments
///
/// - `&[u32; 8]` - Inner midstate after absorbing `ipad` and `message[..prefix_byte_off]`.
/// - `&[u32; 8]` - Precomputed outer midstate `SHA256(key ^ opad)`.
/// - `&[u8]` - Complete signing input (`len >= prefix_byte_off`).
/// - `usize` - Number of leading prefix bytes already absorbed (`prefix_byte_off % 64 == 0`).
/// - `*mut u8` - Destination pointer holding at least 43 writable bytes.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
#[inline]
pub(crate) unsafe fn hmac_sha256_b64_into_prefixed_portable(
    prefix_inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    message: &[u8],
    prefix_byte_off: usize,
    out_ptr: *mut u8,
) {
    let digest: [u8; SHA256_DIGEST_LEN] = hmac_sha256_from_midstate_portable(
        prefix_inner_state,
        outer_state,
        prefix_byte_off,
        &message[prefix_byte_off..],
    );
    // SAFETY: Caller guarantees 43 writable bytes at `out_ptr`.
    unsafe {
        b64url_encode_raw(&digest, out_ptr);
    }
}

/// Computes four canonical 43-byte Base64URL HS256 signatures in parallel starting from a pre-hashed constant prefix.
///
/// # Arguments
///
/// - `&[u32; 8]` - Inner midstate after absorbing `ipad` and `prefix_bytes` shared prefix blocks.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `usize` - Number of shared prefix bytes already absorbed into `inner_state` (multiple of 64).
/// - `[&[u8]; 4]` - Four remaining signing-input tail slices after `prefix_bytes`.
/// - `[*mut u8; 4]` - Four destination pointers each holding at least 43 writable bytes.
#[inline]
pub(crate) unsafe fn hmac_sha256_sign_b64_batch_4_prefixed(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    prefix_bytes: usize,
    tails: [&[u8]; 4],
    out_ptrs: [*mut u8; 4],
) {
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(any(target_feature = "sha2", target_os = "macos"))]
    {
        // SAFETY: ARMv8 `sha2` is guaranteed on this target; caller guarantees 43 writable bytes per pointer.
        unsafe {
            hmac_sha256_sign_b64_batch_4_prefixed_aarch64(
                inner_state,
                outer_state,
                prefix_bytes,
                tails,
                out_ptrs,
            );
        }
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
    {
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(not(debug_assertions))]
        if has_aarch64_sha2() {
            // SAFETY: Runtime check confirmed ARMv8 `sha2` support.
            unsafe {
                hmac_sha256_sign_b64_batch_4_prefixed_aarch64(
                    inner_state,
                    outer_state,
                    prefix_bytes,
                    tails,
                    out_ptrs,
                );
            }
            return;
        }
        #[cfg(all(target_arch = "x86_64", target_feature = "sha"))]
        {
            unsafe {
                hmac_sha256_sign_b64_batch_4_prefixed_x86_sha(
                    inner_state,
                    outer_state,
                    prefix_bytes,
                    tails,
                    out_ptrs,
                );
            }
            return;
        }
        #[cfg(not(all(target_arch = "x86_64", target_feature = "sha")))]
        {
            #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
            if has_x86_sha() {
                unsafe {
                    hmac_sha256_sign_b64_batch_4_prefixed_x86_sha(
                        inner_state,
                        outer_state,
                        prefix_bytes,
                        tails,
                        out_ptrs,
                    );
                }
                return;
            }
            #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
            {
                unsafe {
                    hmac_sha256_sign_b64_batch_4_prefixed_x86_avx2(
                        inner_state,
                        outer_state,
                        prefix_bytes,
                        tails,
                        out_ptrs,
                    );
                }
                return;
            }
            #[cfg(target_arch = "x86_64")]
            #[cfg(not(target_feature = "avx2"))]
            #[cfg(not(debug_assertions))]
            if has_x86_avx2() {
                unsafe {
                    hmac_sha256_sign_b64_batch_4_prefixed_x86_avx2(
                        inner_state,
                        outer_state,
                        prefix_bytes,
                        tails,
                        out_ptrs,
                    );
                }
                return;
            }
            let mut lane: usize = 0;
            while lane < 4 {
                let digest: [u8; SHA256_DIGEST_LEN] = hmac_sha256_from_midstate_portable(
                    inner_state,
                    outer_state,
                    prefix_bytes,
                    tails[lane],
                );
                // SAFETY: Caller guarantees 43 writable bytes at `out_ptrs[lane]`.
                unsafe {
                    b64url_encode_raw(&digest, out_ptrs[lane]);
                }
                lane += 1;
            }
        }
    }
}

/// Verifies four 43-byte Base64URL HS256 signatures in parallel starting from a pre-compressed shared prefix midstate.
///
/// # Arguments
///
/// - `&[u32; 8]` - Inner midstate after absorbing `ipad` and `prefix_bytes`.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `usize` - Number of shared prefix bytes already absorbed into `inner_state` (multiple of 64).
/// - `[&[u8]; 4]` - Four remaining signing input tails after `prefix_bytes`.
/// - `[&[u8; HS256_SIGNATURE_B64_LEN]; 4]` - Four candidate 43-byte Base64URL signature arrays.
///
/// # Returns
///
/// - `[bool; 4]` - Per-token constant-time verification flags.
#[inline]
pub(crate) fn hmac_sha256_verify_b64_batch_4_prefixed(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    prefix_bytes: usize,
    tails: [&[u8]; 4],
    sigs: [&[u8; HS256_SIGNATURE_B64_LEN]; 4],
) -> [bool; 4] {
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(any(target_feature = "sha2", target_os = "macos"))]
    {
        // SAFETY: ARMv8 `sha2` is guaranteed on this target.
        unsafe {
            hmac_sha256_verify_b64_batch_4_prefixed_aarch64(
                inner_state,
                outer_state,
                prefix_bytes,
                tails,
                sigs,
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
            // SAFETY: Runtime check confirmed ARMv8 `sha2` support.
            return unsafe {
                hmac_sha256_verify_b64_batch_4_prefixed_aarch64(
                    inner_state,
                    outer_state,
                    prefix_bytes,
                    tails,
                    sigs,
                )
            };
        }
        #[cfg(all(target_arch = "x86_64", target_feature = "sha"))]
        {
            let lo: [bool; 2] = unsafe {
                hmac_sha256_verify_b64_batch_2_prefixed_x86_sha(
                    inner_state,
                    outer_state,
                    prefix_bytes,
                    [tails[0], tails[1]],
                    [sigs[0], sigs[1]],
                )
            };
            let hi: [bool; 2] = unsafe {
                hmac_sha256_verify_b64_batch_2_prefixed_x86_sha(
                    inner_state,
                    outer_state,
                    prefix_bytes,
                    [tails[2], tails[3]],
                    [sigs[2], sigs[3]],
                )
            };
            return [lo[0], lo[1], hi[0], hi[1]];
        }
        #[cfg(not(all(target_arch = "x86_64", target_feature = "sha")))]
        {
            #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
            if has_x86_sha() {
                let lo: [bool; 2] = unsafe {
                    hmac_sha256_verify_b64_batch_2_prefixed_x86_sha(
                        inner_state,
                        outer_state,
                        prefix_bytes,
                        [tails[0], tails[1]],
                        [sigs[0], sigs[1]],
                    )
                };
                let hi: [bool; 2] = unsafe {
                    hmac_sha256_verify_b64_batch_2_prefixed_x86_sha(
                        inner_state,
                        outer_state,
                        prefix_bytes,
                        [tails[2], tails[3]],
                        [sigs[2], sigs[3]],
                    )
                };
                return [lo[0], lo[1], hi[0], hi[1]];
            }
            let mut res: [bool; 4] = [false; 4];
            let mut lane: usize = 0;
            while lane < 4 {
                let digest: [u8; SHA256_DIGEST_LEN] = hmac_sha256_from_midstate_portable(
                    inner_state,
                    outer_state,
                    prefix_bytes,
                    tails[lane],
                );
                let mut expected: [u8; HS256_SIGNATURE_B64_LEN] = [0u8; HS256_SIGNATURE_B64_LEN];
                unsafe {
                    b64url_encode_raw(&digest, expected.as_mut_ptr());
                }
                res[lane] = constant_time_eq_43(&expected, sigs[lane]);
                lane += 1;
            }
            res
        }
    }
}

/// Checks whether two 128-byte slices are byte-for-byte equal using inline NEON SIMD on `aarch64`.
///
/// # Arguments
///
/// - `*const u8` - First 128-byte readable pointer.
/// - `*const u8` - Second 128-byte readable pointer.
///
/// # Returns
///
/// - `bool` - `true` iff all 128 bytes match.
#[inline(always)]
pub(crate) unsafe fn eq_128_bytes(a: *const u8, b: *const u8) -> bool {
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    {
        // SAFETY: Caller guarantees 128 readable bytes at `a` and `b`.
        unsafe {
            let d0: uint8x16_t = veorq_u8(vld1q_u8(a), vld1q_u8(b));
            let d1: uint8x16_t = veorq_u8(vld1q_u8(a.add(16)), vld1q_u8(b.add(16)));
            let d2: uint8x16_t = veorq_u8(vld1q_u8(a.add(32)), vld1q_u8(b.add(32)));
            let d3: uint8x16_t = veorq_u8(vld1q_u8(a.add(48)), vld1q_u8(b.add(48)));
            let d4: uint8x16_t = veorq_u8(vld1q_u8(a.add(64)), vld1q_u8(b.add(64)));
            let d5: uint8x16_t = veorq_u8(vld1q_u8(a.add(80)), vld1q_u8(b.add(80)));
            let d6: uint8x16_t = veorq_u8(vld1q_u8(a.add(96)), vld1q_u8(b.add(96)));
            let d7: uint8x16_t = veorq_u8(vld1q_u8(a.add(112)), vld1q_u8(b.add(112)));
            let lo: uint8x16_t = vorrq_u8(vorrq_u8(d0, d1), vorrq_u8(d2, d3));
            let hi: uint8x16_t = vorrq_u8(vorrq_u8(d4, d5), vorrq_u8(d6, d7));
            vmaxvq_u8(vorrq_u8(lo, hi)) == 0
        }
    }
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    {
        // SAFETY: Caller guarantees 128 readable bytes at `a` and `b`.
        unsafe {
            let mut diff: u64 = 0;
            let mut off: usize = 0;
            while off < 128 {
                diff |= read_unaligned(a.add(off).cast::<u64>())
                    ^ read_unaligned(b.add(off).cast::<u64>());
                off += 8;
            }
            diff == 0
        }
    }
}

/// Checks whether two 16-byte slices are byte-for-byte equal using inline SIMD on `aarch64`.
///
/// # Arguments
///
/// - `*const u8` - First 16-byte readable pointer.
/// - `*const u8` - Second 16-byte readable pointer.
///
/// # Returns
///
/// - `bool` - `true` iff all 16 bytes match.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn eq_16_bytes(a: *const u8, b: *const u8) -> bool {
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    {
        // SAFETY: Caller guarantees 16 readable bytes at `a` and `b`.
        unsafe { vmaxvq_u8(veorq_u8(vld1q_u8(a), vld1q_u8(b))) == 0 }
    }
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    {
        // SAFETY: Caller guarantees 16 readable bytes at `a` and `b`.
        unsafe {
            let d0: u64 = read_unaligned(a.cast::<u64>()) ^ read_unaligned(b.cast::<u64>());
            let d1: u64 =
                read_unaligned(a.add(8).cast::<u64>()) ^ read_unaligned(b.add(8).cast::<u64>());
            (d0 | d1) == 0
        }
    }
}

/// Checks whether two 32-byte slices are byte-for-byte equal using inline SIMD on `aarch64`.
///
/// # Arguments
///
/// - `*const u8` - First 32-byte readable pointer.
/// - `*const u8` - Second 32-byte readable pointer.
///
/// # Returns
///
/// - `bool` - `true` iff all 32 bytes match.
#[inline(always)]
pub(crate) unsafe fn eq_32_bytes(a: *const u8, b: *const u8) -> bool {
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    {
        // SAFETY: Caller guarantees 32 readable bytes at `a` and `b`.
        unsafe {
            let d0: uint8x16_t = veorq_u8(vld1q_u8(a), vld1q_u8(b));
            let d1: uint8x16_t = veorq_u8(vld1q_u8(a.add(16)), vld1q_u8(b.add(16)));
            vmaxvq_u8(vorrq_u8(d0, d1)) == 0
        }
    }
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    {
        // SAFETY: Caller guarantees 32 readable bytes at `a` and `b`.
        unsafe {
            let d0: u64 = read_unaligned(a.cast::<u64>()) ^ read_unaligned(b.cast::<u64>());
            let d1: u64 =
                read_unaligned(a.add(8).cast::<u64>()) ^ read_unaligned(b.add(8).cast::<u64>());
            let d2: u64 =
                read_unaligned(a.add(16).cast::<u64>()) ^ read_unaligned(b.add(16).cast::<u64>());
            let d3: u64 =
                read_unaligned(a.add(24).cast::<u64>()) ^ read_unaligned(b.add(24).cast::<u64>());
            ((d0 | d1) | (d2 | d3)) == 0
        }
    }
}

/// Checks whether two 64-byte slices are byte-for-byte equal using inline SIMD on `aarch64`.
///
/// # Arguments
///
/// - `*const u8` - First 64-byte readable pointer.
/// - `*const u8` - Second 64-byte readable pointer.
///
/// # Returns
///
/// - `bool` - `true` iff all 64 bytes match.
#[inline(always)]
pub(crate) unsafe fn eq_64_bytes(a: *const u8, b: *const u8) -> bool {
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    {
        // SAFETY: Caller guarantees 64 readable bytes at `a` and `b`.
        unsafe {
            let d0: uint8x16_t = veorq_u8(vld1q_u8(a), vld1q_u8(b));
            let d1: uint8x16_t = veorq_u8(vld1q_u8(a.add(16)), vld1q_u8(b.add(16)));
            let d2: uint8x16_t = veorq_u8(vld1q_u8(a.add(32)), vld1q_u8(b.add(32)));
            let d3: uint8x16_t = veorq_u8(vld1q_u8(a.add(48)), vld1q_u8(b.add(48)));
            vmaxvq_u8(vorrq_u8(vorrq_u8(d0, d1), vorrq_u8(d2, d3))) == 0
        }
    }
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    {
        // SAFETY: Caller guarantees 64 readable bytes at `a` and `b`.
        unsafe {
            let mut diff: u64 = 0;
            let mut off: usize = 0;
            while off < 64 {
                diff |= read_unaligned(a.add(off).cast::<u64>())
                    ^ read_unaligned(b.add(off).cast::<u64>());
                off += 8;
            }
            diff == 0
        }
    }
}

/// Verifies four 43-byte Base64URL HS256 signatures in parallel against precomputed midstates in constant time.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `[&[u8]; 4]` - Four signing inputs (`header_b64.payload_b64`).
/// - `[&[u8; HS256_SIGNATURE_B64_LEN]; 4]` - Four candidate 43-byte Base64URL signature arrays.
///
/// # Returns
///
/// - `[bool; 4]` - Per-token constant-time verification flags.
#[inline]
pub(crate) fn hmac_sha256_verify_b64_batch_4(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    messages: [&[u8]; 4],
    sigs: [&[u8; HS256_SIGNATURE_B64_LEN]; 4],
) -> [bool; 4] {
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(any(target_feature = "sha2", target_os = "macos"))]
    {
        // SAFETY: ARMv8 `sha2` is guaranteed on this target.
        unsafe { hmac_sha256_verify_b64_batch_4_aarch64(inner_state, outer_state, messages, sigs) }
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
    {
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(not(debug_assertions))]
        if has_aarch64_sha2() {
            // SAFETY: Runtime check confirmed ARMv8 `sha2` support.
            return unsafe {
                hmac_sha256_verify_b64_batch_4_aarch64(inner_state, outer_state, messages, sigs)
            };
        }
        let lo: [bool; 2] = hmac_sha256_verify_b64_batch_2(
            inner_state,
            outer_state,
            [messages[0], messages[1]],
            [sigs[0], sigs[1]],
        );
        let hi: [bool; 2] = hmac_sha256_verify_b64_batch_2(
            inner_state,
            outer_state,
            [messages[2], messages[3]],
            [sigs[2], sigs[3]],
        );
        [lo[0], lo[1], hi[0], hi[1]]
    }
}

/// Verifies two 43-byte Base64URL HS256 signatures in parallel against precomputed midstates in constant time.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `[&[u8]; 2]` - Pair of signing inputs (`header_b64.payload_b64`).
/// - `[&[u8; HS256_SIGNATURE_B64_LEN]; 2]` - Pair of candidate 43-byte Base64URL signature arrays.
///
/// # Returns
///
/// - `[bool; 2]` - Per-token constant-time verification flags.
#[inline]
pub(crate) fn hmac_sha256_verify_b64_batch_2(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    messages: [&[u8]; 2],
    sigs: [&[u8; HS256_SIGNATURE_B64_LEN]; 2],
) -> [bool; 2] {
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(any(target_feature = "sha2", target_os = "macos"))]
    {
        // SAFETY: ARMv8 `sha2` is guaranteed on this target.
        unsafe { hmac_sha256_verify_b64_batch_2_aarch64(inner_state, outer_state, messages, sigs) }
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
    {
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(not(debug_assertions))]
        if has_aarch64_sha2() {
            // SAFETY: Runtime check confirmed ARMv8 `sha2` support.
            return unsafe {
                hmac_sha256_verify_b64_batch_2_aarch64(inner_state, outer_state, messages, sigs)
            };
        }
        #[cfg(all(target_arch = "x86_64", target_feature = "sha"))]
        {
            return unsafe {
                hmac_sha256_verify_b64_batch_2_x86_sha(inner_state, outer_state, messages, sigs)
            };
        }
        #[cfg(not(all(target_arch = "x86_64", target_feature = "sha")))]
        {
            #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
            if has_x86_sha() {
                return unsafe {
                    hmac_sha256_verify_b64_batch_2_x86_sha(inner_state, outer_state, messages, sigs)
                };
            }
            [
                hmac_sha256_verify_b64(inner_state, outer_state, messages[0], sigs[0]),
                hmac_sha256_verify_b64(inner_state, outer_state, messages[1], sigs[1]),
            ]
        }
    }
}

/// Verifies a 43-byte Base64URL HS256 signature in constant time using a 2-block prefix midstate cache on portable targets.
///
/// # Arguments
///
/// - `&mut JwtTlsScratch` - Thread-local scratch buffer holding initialized HMAC states and prefix cache.
/// - `&[u8]` - Signing input starting with `HS256_HEADER_PREFIX`.
/// - `&[u8; HS256_SIGNATURE_B64_LEN]` - Candidate 43-byte Base64URL signature.
///
/// # Returns
///
/// - `bool` - `true` iff all 43 signature bytes match in constant time.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
#[inline]
pub(crate) fn hmac_sha256_verify_b64_cached_portable(
    scratch: &mut JwtTlsScratch,
    message: &[u8],
    sig_b64: &[u8; HS256_SIGNATURE_B64_LEN],
) -> bool {
    let JwtTlsScratch {
        inner_state,
        outer_state,
        verify_prefix_bytes,
        verify_blk0_state,
        verify_blk1_state,
        verify_blk2_state,
        verify_prefix_blocks,
        ..
    } = scratch;
    let len: usize = message.len();
    if len < SHA256_BLOCK_LEN {
        return hmac_sha256_verify_b64(inner_state, outer_state, message, sig_b64);
    }
    let blk0_hit: bool =
        *verify_prefix_blocks >= 1 && verify_prefix_bytes[..32] == message[32..SHA256_BLOCK_LEN];
    let (state, start_off): ([u32; 8], usize) = if blk0_hit {
        if len >= 2 * SHA256_BLOCK_LEN {
            if *verify_prefix_blocks >= 2
                && verify_prefix_bytes[32..96] == message[SHA256_BLOCK_LEN..(2 * SHA256_BLOCK_LEN)]
            {
                if len >= 3 * SHA256_BLOCK_LEN {
                    if *verify_prefix_blocks >= 3
                        && verify_prefix_bytes[96..160]
                            == message[(2 * SHA256_BLOCK_LEN)..(3 * SHA256_BLOCK_LEN)]
                    {
                        (*verify_blk2_state, 3 * SHA256_BLOCK_LEN)
                    } else {
                        let mut s: [u32; 8] = *verify_blk1_state;
                        let mut b2: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
                        b2.copy_from_slice(
                            &message[(2 * SHA256_BLOCK_LEN)..(3 * SHA256_BLOCK_LEN)],
                        );
                        sha256_compress(&mut s, &b2);
                        verify_prefix_bytes[96..160].copy_from_slice(&b2);
                        *verify_blk2_state = s;
                        *verify_prefix_blocks = 3;
                        (s, 3 * SHA256_BLOCK_LEN)
                    }
                } else {
                    (*verify_blk1_state, 2 * SHA256_BLOCK_LEN)
                }
            } else {
                let mut s: [u32; 8] = *verify_blk0_state;
                let mut b1: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
                b1.copy_from_slice(&message[SHA256_BLOCK_LEN..(2 * SHA256_BLOCK_LEN)]);
                sha256_compress(&mut s, &b1);
                verify_prefix_bytes[32..96].copy_from_slice(&b1);
                *verify_blk1_state = s;
                *verify_prefix_blocks = 2;
                (s, 2 * SHA256_BLOCK_LEN)
            }
        } else {
            (*verify_blk0_state, SHA256_BLOCK_LEN)
        }
    } else {
        let mut s: [u32; 8] = *inner_state;
        let mut b0: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
        b0.copy_from_slice(&message[..SHA256_BLOCK_LEN]);
        sha256_compress(&mut s, &b0);
        verify_prefix_bytes[..32].copy_from_slice(&b0[32..]);
        *verify_blk0_state = s;
        if len >= 2 * SHA256_BLOCK_LEN {
            let mut b1: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
            b1.copy_from_slice(&message[SHA256_BLOCK_LEN..(2 * SHA256_BLOCK_LEN)]);
            sha256_compress(&mut s, &b1);
            verify_prefix_bytes[32..96].copy_from_slice(&b1);
            *verify_blk1_state = s;
            *verify_prefix_blocks = 2;
            (s, 2 * SHA256_BLOCK_LEN)
        } else {
            *verify_prefix_blocks = 1;
            (s, SHA256_BLOCK_LEN)
        }
    };
    let digest: [u8; SHA256_DIGEST_LEN] =
        hmac_sha256_from_midstate_portable(&state, outer_state, start_off, &message[start_off..]);
    let mut expected: [u8; HS256_SIGNATURE_B64_LEN] = [0u8; HS256_SIGNATURE_B64_LEN];
    // SAFETY: `expected` holds 43 writable bytes.
    unsafe {
        b64url_encode_raw(&digest, expected.as_mut_ptr());
    }
    constant_time_eq_43(&expected, sig_b64)
}

/// Verifies a 43-byte Base64URL HS256 signature directly against precomputed midstates in constant time.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `&[u8]` - Signing input (`header_b64.payload_b64`).
/// - `&[u8; HS256_SIGNATURE_B64_LEN]` - Candidate 43-byte Base64URL signature array.
///
/// # Returns
///
/// - `bool` - `true` iff all 43 Base64URL signature bytes match in constant time.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
#[inline]
pub(crate) fn hmac_sha256_verify_b64(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    message: &[u8],
    sig_b64: &[u8; HS256_SIGNATURE_B64_LEN],
) -> bool {
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(any(target_feature = "sha2", target_os = "macos"))]
    {
        // SAFETY: ARMv8 `sha2` is guaranteed on this target.
        unsafe {
            let (abcd, efgh): (uint32x4_t, uint32x4_t) =
                hmac_sha256_regs_aarch64(inner_state, outer_state, message);
            b64url_verify_sig_regs_aarch64(abcd, efgh, sig_b64)
        }
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
    {
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(not(debug_assertions))]
        if has_aarch64_sha2() {
            // SAFETY: Runtime check confirmed ARMv8 `sha2` support.
            return unsafe {
                let (abcd, efgh): (uint32x4_t, uint32x4_t) =
                    hmac_sha256_regs_aarch64(inner_state, outer_state, message);
                b64url_verify_sig_regs_aarch64(abcd, efgh, sig_b64)
            };
        }
        let digest: [u8; SHA256_DIGEST_LEN] =
            hmac_sha256_from_midstate_portable(inner_state, outer_state, 0, message);
        let mut expected: [u8; HS256_SIGNATURE_B64_LEN] = [0u8; HS256_SIGNATURE_B64_LEN];
        // SAFETY: `expected` holds 43 writable bytes.
        unsafe {
            b64url_encode_raw(&digest, expected.as_mut_ptr());
        }
        constant_time_eq_43(&expected, sig_b64)
    }
}

/// Compares two 43-byte Base64URL HS256 signatures in constant time.
///
/// # Arguments
///
/// - `&[u8; HS256_SIGNATURE_B64_LEN]` - Computed canonical Base64URL signature.
/// - `&[u8; HS256_SIGNATURE_B64_LEN]` - Candidate 43-byte Base64URL signature array.
///
/// # Returns
///
/// - `bool` - `true` iff all 43 bytes match in constant time.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
#[inline(always)]
fn constant_time_eq_43(
    a: &[u8; HS256_SIGNATURE_B64_LEN],
    b: &[u8; HS256_SIGNATURE_B64_LEN],
) -> bool {
    let (a_chunks, a_rem): (&[[u8; 8]], &[u8]) = a.as_chunks::<8>();
    let (b_chunks, b_rem): (&[[u8; 8]], &[u8]) = b.as_chunks::<8>();
    let mut diff64: u64 = 0;
    let mut i: usize = 0;
    while i < 5 {
        diff64 |= u64::from_ne_bytes(a_chunks[i]) ^ u64::from_ne_bytes(b_chunks[i]);
        i += 1;
    }
    let diff8: u8 = (a_rem[0] ^ b_rem[0]) | (a_rem[1] ^ b_rem[1]) | (a_rem[2] ^ b_rem[2]);
    black_box(diff64 | u64::from(diff8)) == 0
}

/// Compares two equally-sized byte slices inline using NEON / byte loops without libc `bcmp` calls.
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

/// Checks whether `bytes` contains `needle`, accelerated with NEON on aarch64.
///
/// # Arguments
///
/// - `&[u8]` - Byte slice to scan.
/// - `u8` - Target byte.
///
/// # Returns
///
/// - `bool` - `true` iff `needle` occurs at least once in `bytes`.
#[inline(always)]
pub(crate) fn contains_byte_fast(bytes: &[u8], needle: u8) -> bool {
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    {
        let len: usize = bytes.len();
        if len >= 16 {
            let ptr: *const u8 = bytes.as_ptr();
            // SAFETY: `len >= 16` guarantees all 16-byte loads within `0..len` are in bounds.
            unsafe {
                let target: uint8x16_t = vdupq_n_u8(needle);
                let mut acc: uint8x16_t = vceqq_u8(vld1q_u8(ptr.add(len - 16)), target);
                let mut off: usize = 0;
                while off + 16 < len {
                    acc = vorrq_u8(acc, vceqq_u8(vld1q_u8(ptr.add(off)), target));
                    off += 16;
                }
                return vmaxvq_u8(acc) != 0;
            }
        }
        for &b in bytes {
            if b == needle {
                return true;
            }
        }
        false
    }
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    {
        bytes.contains(&needle)
    }
}

/// Encodes 3-byte chunks of `input` as Base64URL directly at `dst` using the scalar pair table.
///
/// # Arguments
///
/// - `&[u8]` - Raw input bytes.
/// - `*mut u8` - Destination pointer with sufficient capacity.
///
/// # Returns
///
/// - `(&[u8], *mut u8)` - Remaining trailing bytes (`0..3`) and advanced destination pointer.
#[inline(always)]
unsafe fn b64url_encode_scalar_chunks(input: &[u8], mut dst: *mut u8) -> (&[u8], *mut u8) {
    let (chunks, rem_tail): (&[[u8; 3]], &[u8]) = input.as_chunks::<3>();
    for chunk in chunks {
        let n: usize =
            ((chunk[0] as usize) << 16) | ((chunk[1] as usize) << 8) | (chunk[2] as usize);
        let p0: [u8; 2] = B64URL_PAIRS[n >> 12];
        let p1: [u8; 2] = B64URL_PAIRS[n & 0xfff];
        // SAFETY: Caller guarantees sufficient capacity at `dst`.
        unsafe {
            *dst = p0[0];
            *dst.add(1) = p0[1];
            *dst.add(2) = p1[0];
            *dst.add(3) = p1[1];
            dst = dst.add(4);
        }
    }
    (rem_tail, dst)
}

/// Loads AArch64 NEON Base64URL short-tail encode register tables once for reuse across a batch.
///
/// # Returns
///
/// - `NeonB64EncodeLuts` - Preloaded `(shuf, mask_even, mask_odd, shift_even, shift_odd, tbl)` tuple.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
pub(crate) unsafe fn load_b64url_encode_luts_aarch64() -> NeonB64EncodeLuts {
    // SAFETY: Constant NEON tables hold 16/64 readable bytes and NEON is baseline on aarch64.
    unsafe {
        let tbl_ptr: *const u8 = B64URL_ENCODE_TABLE.as_ptr();
        (
            vld1q_u8(B64URL_SIG_SHUF.as_ptr()),
            vdupq_n_u32(0x0FC0_FC00),
            vdupq_n_u32(0x003F_03F0),
            vld1q_s16(B64URL_SIG_SHIFT_EVEN.as_ptr()),
            vld1q_s16(B64URL_SIG_SHIFT_ODD.as_ptr()),
            uint8x16x4_t(
                vld1q_u8(tbl_ptr),
                vld1q_u8(tbl_ptr.add(16)),
                vld1q_u8(tbl_ptr.add(32)),
                vld1q_u8(tbl_ptr.add(48)),
            ),
        )
    }
}

/// Encodes four zero-padded short Base64URL payloads (`1..=36` raw bytes each) using preloaded NEON LUT registers.
///
/// # Arguments
///
/// - `[*const u8; 4]` - Four pointers to zero-padded raw buffers with at least 4 zero bytes after each lane's `raw_lens[lane]`.
/// - `[usize; 4]` - Exact raw byte lengths (`1..=36`) for each lane.
/// - `[*mut u8; 4]` - Four destination pointers each holding at least 48 writable bytes.
/// - `NeonB64EncodeLuts` - Preloaded NEON encode tables from [`load_b64url_encode_luts_aarch64`].
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
pub(crate) unsafe fn b64url_encode_quad_short_aarch64(
    raw_ptrs: [*const u8; 4],
    raw_lens: [usize; 4],
    dsts: [*mut u8; 4],
    luts: NeonB64EncodeLuts,
) {
    let (shuf, mask_even, mask_odd, shift_even, shift_odd, tbl): NeonB64EncodeLuts = luts;
    // SAFETY: Each `raw_ptrs[lane]` has 40 readable bytes with trailing zeros past `raw_lens[lane] <= 36`, and caller guarantees headroom at `dsts[lane]`.
    unsafe {
        let max_len: usize = raw_lens[0]
            .max(raw_lens[1])
            .max(raw_lens[2])
            .max(raw_lens[3]);
        let mut lane: usize = 0;
        while lane < 4 {
            let src: *const u8 = raw_ptrs[lane];
            let dst: *mut u8 = dsts[lane];
            let e0: uint8x16_t = b64url_encode_12_aarch64(
                vld1q_u8(src),
                shuf,
                mask_even,
                mask_odd,
                shift_even,
                shift_odd,
                tbl,
            );
            vst1q_u8(dst, e0);
            if max_len > 12 {
                let e1: uint8x16_t = b64url_encode_12_aarch64(
                    vld1q_u8(src.add(12)),
                    shuf,
                    mask_even,
                    mask_odd,
                    shift_even,
                    shift_odd,
                    tbl,
                );
                vst1q_u8(dst.add(16), e1);
                if raw_lens[lane] > 24 {
                    let e2: uint8x16_t = b64url_encode_12_aarch64(
                        vld1q_u8(src.add(24)),
                        shuf,
                        mask_even,
                        mask_odd,
                        shift_even,
                        shift_odd,
                        tbl,
                    );
                    vst1q_u8(dst.add(32), e2);
                }
            }
            lane += 1;
        }
    }
}

/// Encodes `input` as unpadded Base64URL directly at `dst` using NEON when available.
///
/// # Arguments
///
/// - `&[u8]` - Raw input bytes of any length.
/// - `*mut u8` - Destination pointer with capacity for `JwtTlsScratch::b64url_encoded_len(input.len())` bytes.
#[inline(always)]
pub(crate) unsafe fn b64url_encode_raw(input: &[u8], mut dst: *mut u8) {
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    let rem: &[u8] = {
        let len: usize = input.len();
        let aligned: usize = len - (len % 3);
        if aligned >= 48 {
            let dst_base: *mut u8 = dst;
            let src_base: *const u8 = input.as_ptr();
            // SAFETY: `aligned >= 48`, caller guarantees sufficient capacity at `dst`, and NEON is baseline on aarch64.
            unsafe {
                let tbl_ptr: *const u8 = B64URL_ENCODE_TABLE.as_ptr();
                let tbl: uint8x16x4_t = uint8x16x4_t(
                    vld1q_u8(tbl_ptr),
                    vld1q_u8(tbl_ptr.add(16)),
                    vld1q_u8(tbl_ptr.add(32)),
                    vld1q_u8(tbl_ptr.add(48)),
                );
                let mask_3f: uint8x16_t = vdupq_n_u8(0x3f);
                let mut src_off: usize = 0;
                while src_off + 48 <= aligned {
                    let raw: uint8x16x3_t = vld3q_u8(src_base.add(src_off));
                    let i0: uint8x16_t = vshrq_n_u8(raw.0, 2);
                    let i1: uint8x16_t =
                        vandq_u8(vsliq_n_u8(vshrq_n_u8(raw.1, 4), raw.0, 4), mask_3f);
                    let i2: uint8x16_t =
                        vandq_u8(vsliq_n_u8(vshrq_n_u8(raw.2, 6), raw.1, 2), mask_3f);
                    let i3: uint8x16_t = vandq_u8(raw.2, mask_3f);
                    vst4q_u8(
                        dst,
                        uint8x16x4_t(
                            vqtbl4q_u8(tbl, i0),
                            vqtbl4q_u8(tbl, i1),
                            vqtbl4q_u8(tbl, i2),
                            vqtbl4q_u8(tbl, i3),
                        ),
                    );
                    src_off += 48;
                    dst = dst.add(64);
                }
                if src_off < aligned {
                    let tail_src: usize = aligned - 48;
                    let tail_dst: usize = (tail_src / 3) * 4;
                    let raw: uint8x16x3_t = vld3q_u8(src_base.add(tail_src));
                    let i0: uint8x16_t = vshrq_n_u8(raw.0, 2);
                    let i1: uint8x16_t =
                        vandq_u8(vsliq_n_u8(vshrq_n_u8(raw.1, 4), raw.0, 4), mask_3f);
                    let i2: uint8x16_t =
                        vandq_u8(vsliq_n_u8(vshrq_n_u8(raw.2, 6), raw.1, 2), mask_3f);
                    let i3: uint8x16_t = vandq_u8(raw.2, mask_3f);
                    vst4q_u8(
                        dst_base.add(tail_dst),
                        uint8x16x4_t(
                            vqtbl4q_u8(tbl, i0),
                            vqtbl4q_u8(tbl, i1),
                            vqtbl4q_u8(tbl, i2),
                            vqtbl4q_u8(tbl, i3),
                        ),
                    );
                    dst = dst_base.add((aligned / 3) * 4);
                }
            }
            &input[aligned..]
        } else if len >= 16 {
            let src_base: *const u8 = input.as_ptr();
            // SAFETY: `len >= 16` guarantees 16 readable bytes at `src_base` and caller guarantees encoded capacity at `dst`.
            unsafe {
                let shuf: uint8x16_t = vld1q_u8(B64URL_SIG_SHUF.as_ptr());
                let mask_even: uint32x4_t = vdupq_n_u32(0x0FC0_FC00);
                let mask_odd: uint32x4_t = vdupq_n_u32(0x003F_03F0);
                let shift_even: int16x8_t = vld1q_s16(B64URL_SIG_SHIFT_EVEN.as_ptr());
                let shift_odd: int16x8_t = vld1q_s16(B64URL_SIG_SHIFT_ODD.as_ptr());
                let tbl_ptr: *const u8 = B64URL_ENCODE_TABLE.as_ptr();
                let tbl: uint8x16x4_t = uint8x16x4_t(
                    vld1q_u8(tbl_ptr),
                    vld1q_u8(tbl_ptr.add(16)),
                    vld1q_u8(tbl_ptr.add(32)),
                    vld1q_u8(tbl_ptr.add(48)),
                );
                let mut src_off: usize = 0;
                while src_off + 16 <= len {
                    let e: uint8x16_t = b64url_encode_12_aarch64(
                        vld1q_u8(src_base.add(src_off)),
                        shuf,
                        mask_even,
                        mask_odd,
                        shift_even,
                        shift_odd,
                        tbl,
                    );
                    vst1q_u8(dst, e);
                    src_off += 12;
                    dst = dst.add(16);
                }
                let (rem_tail, next_dst): (&[u8], *mut u8) =
                    b64url_encode_scalar_chunks(&input[src_off..], dst);
                dst = next_dst;
                rem_tail
            }
        } else {
            let (rem_tail, next_dst): (&[u8], *mut u8) =
                unsafe { b64url_encode_scalar_chunks(input, dst) };
            dst = next_dst;
            rem_tail
        }
    };
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    let rem: &[u8] = {
        let (rem_tail, next_dst): (&[u8], *mut u8) =
            unsafe { b64url_encode_scalar_chunks(input, dst) };
        dst = next_dst;
        rem_tail
    };
    if rem.len() == 1 {
        let b0: usize = rem[0] as usize;
        // SAFETY: Caller guarantees 2 trailing bytes fit at `dst`.
        unsafe {
            *dst = B64URL_ENCODE_TABLE[b0 >> 2];
            *dst.add(1) = B64URL_ENCODE_TABLE[(b0 & 0x03) << 4];
        }
    } else if rem.len() == 2 {
        let n: usize = ((rem[0] as usize) << 4) | ((rem[1] as usize) >> 4);
        let p0: [u8; 2] = B64URL_PAIRS[n];
        // SAFETY: Caller guarantees 3 trailing bytes fit at `dst`.
        unsafe {
            *dst = p0[0];
            *dst.add(1) = p0[1];
            *dst.add(2) = B64URL_ENCODE_TABLE[((rem[1] as usize) & 0x0F) << 2];
        }
    }
}

/// Decodes 16 Base64URL ASCII bytes via 2-table `vqtbl4q_u8`/`vqtbl1q_u8` lookup returning `0x80 | val6` for valid lanes and `0x00` for invalid lanes.
///
/// # Arguments
///
/// - `uint8x16_t` - Input 16 Base64URL ASCII bytes.
/// - `(uint8x16x4_t, uint8x16_t)` - Preloaded `(B64URL_NEON_DEC_LO64, B64URL_NEON_DEC_HI16)` lookup tables.
///
/// # Returns
///
/// - `uint8x16_t` - Per-lane `0x80 | val6` on valid bytes, or `0x00` on invalid bytes.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn b64url_decode_16_aarch64(v: uint8x16_t, luts: (uint8x16x4_t, uint8x16_t)) -> uint8x16_t {
    let (lo64, hi16): (uint8x16x4_t, uint8x16_t) = luts;
    // SAFETY: Pure NEON register arithmetic; baseline on little-endian aarch64.
    unsafe {
        let lo: uint8x16_t = vqtbl4q_u8(lo64, vsubq_u8(v, vdupq_n_u8(0x2D)));
        let hi: uint8x16_t = vqtbl1q_u8(hi16, vsubq_u8(v, vdupq_n_u8(0x6D)));
        vorrq_u8(lo, hi)
    }
}

/// Decodes 64 Base64URL ASCII bytes at `src` into 48 decoded bytes at `dst`, returning an accumulated validity mask (bit 7 set on all lanes iff valid).
///
/// # Arguments
///
/// - `*const u8` - Pointer to 64 readable Base64URL ASCII bytes.
/// - `*mut u8` - Pointer to 48 writable output bytes.
/// - `(uint8x16x4_t, uint8x16_t)` - Preloaded `(lo64, hi16)` lookup tables.
///
/// # Returns
///
/// - `uint8x16_t` - Per-lane AND of decoded `0x80 | val6` bytes (all lanes `>= 0x80` iff valid).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn b64url_decode_64_aarch64(
    src: *const u8,
    dst: *mut u8,
    luts: (uint8x16x4_t, uint8x16_t),
) -> uint8x16_t {
    // SAFETY: Caller guarantees 64 readable bytes at `src` and 48 writable bytes at `dst`.
    unsafe {
        let raw: uint8x16x4_t = vld4q_u8(src);
        let d0: uint8x16_t = b64url_decode_16_aarch64(raw.0, luts);
        let d1: uint8x16_t = b64url_decode_16_aarch64(raw.1, luts);
        let d2: uint8x16_t = b64url_decode_16_aarch64(raw.2, luts);
        let d3: uint8x16_t = b64url_decode_16_aarch64(raw.3, luts);
        let b0: uint8x16_t = vsliq_n_u8(vshrq_n_u8(d1, 4), d0, 2);
        let b1: uint8x16_t = vsliq_n_u8(vshrq_n_u8(d2, 2), d1, 4);
        let b2: uint8x16_t = vsliq_n_u8(d3, d2, 6);
        vst3q_u8(dst, uint8x16x3_t(b0, b1, b2));
        vandq_u8(vandq_u8(d0, d1), vandq_u8(d2, d3))
    }
}

/// Decodes 64 Base64URL ASCII bytes into 48 bytes at `dst`, fusing in-register plain-ASCII validation (`!= '\\'` and signed `>= 0x20`).
///
/// # Arguments
///
/// - `*const u8` - Pointer to 64 readable Base64URL ASCII bytes.
/// - `*mut u8` - Pointer to 48 writable output bytes.
/// - `(uint8x16x4_t, uint8x16_t)` - Preloaded `(lo64, hi16)` decode tables.
/// - `(uint8x16_t, int8x16_t)` - Preloaded `(vbackslash, vctrl_s8)` validation constants.
///
/// # Returns
///
/// - `(uint8x16_t, uint8x16_t)` - `(b64_ok_mask, plain_bad_mask)`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn b64url_decode_64_plain_aarch64(
    src: *const u8,
    dst: *mut u8,
    luts: (uint8x16x4_t, uint8x16_t),
    ascii_consts: (uint8x16_t, int8x16_t),
) -> (uint8x16_t, uint8x16_t) {
    let (vbs, vctrl): (uint8x16_t, int8x16_t) = ascii_consts;
    // SAFETY: Caller guarantees 64 readable bytes at `src` and 48 writable bytes at `dst`.
    unsafe {
        let raw: uint8x16x4_t = vld4q_u8(src);
        let d0: uint8x16_t = b64url_decode_16_aarch64(raw.0, luts);
        let d1: uint8x16_t = b64url_decode_16_aarch64(raw.1, luts);
        let d2: uint8x16_t = b64url_decode_16_aarch64(raw.2, luts);
        let d3: uint8x16_t = b64url_decode_16_aarch64(raw.3, luts);
        let b0: uint8x16_t = vsliq_n_u8(vshrq_n_u8(d1, 4), d0, 2);
        let b1: uint8x16_t = vsliq_n_u8(vshrq_n_u8(d2, 2), d1, 4);
        let b2: uint8x16_t = vsliq_n_u8(d3, d2, 6);
        vst3q_u8(dst, uint8x16x3_t(b0, b1, b2));
        let bs: uint8x16_t = vorrq_u8(
            vorrq_u8(vceqq_u8(b0, vbs), vceqq_u8(b1, vbs)),
            vceqq_u8(b2, vbs),
        );
        let ct: uint8x16_t = vorrq_u8(
            vorrq_u8(
                vcltq_s8(vreinterpretq_s8_u8(b0), vctrl),
                vcltq_s8(vreinterpretq_s8_u8(b1), vctrl),
            ),
            vcltq_s8(vreinterpretq_s8_u8(b2), vctrl),
        );
        (
            vandq_u8(vandq_u8(d0, d1), vandq_u8(d2, d3)),
            vorrq_u8(bs, ct),
        )
    }
}

/// Loads Base64URL decode and plain-ASCII validation register tables once for reuse across a batch.
///
/// # Returns
///
/// - `NeonB64DecodeLuts` - Preloaded register tables on AArch64, or `0` on other targets.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn load_b64url_decode_plain_luts() -> NeonB64DecodeLuts {
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    // SAFETY: Constant lookup tables hold 64/16 readable bytes and NEON is baseline on aarch64.
    unsafe {
        let p64: *const u8 = B64URL_NEON_DEC_LO64.as_ptr();
        (
            (
                uint8x16x4_t(
                    vld1q_u8(p64),
                    vld1q_u8(p64.add(16)),
                    vld1q_u8(p64.add(32)),
                    vld1q_u8(p64.add(48)),
                ),
                vld1q_u8(B64URL_NEON_DEC_HI16.as_ptr()),
            ),
            (
                vdupq_n_u8(JSON_BACKSLASH),
                vdupq_n_s8(JSON_CONTROL_LIMIT as i8),
            ),
        )
    }
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    {
        0
    }
}

/// Decodes unpadded Base64URL `input` directly at `dst` using preloaded decode tables and an optional pre-decoded 48-byte plain-ASCII prefix for the first 64 input bytes.
///
/// # Arguments
///
/// - `&[u8]` - Unpadded Base64URL ASCII bytes.
/// - `*mut u8` - Destination pointer with capacity for decoded bytes.
/// - `NeonB64DecodeLuts` - Preloaded decode tables from [`load_b64url_decode_plain_luts`].
/// - `Option<&[u8]>` - Optional pre-decoded plain-ASCII bytes matching `input[..64]` (48B) or `input[..128]` (96B).
/// - `bool` - When `true` and `cached_dec.is_some()`, skips copying `dec` because `dst[..dec.len()]` already holds it.
///
/// # Returns
///
/// - `Option<(usize, bool)>` - `(decoded_len, plain_ascii)` on valid Base64URL, else `None`.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn b64url_decode_raw_plain_prefix_with_luts(
    input: &[u8],
    dst: *mut u8,
    preloaded: NeonB64DecodeLuts,
    cached_dec: Option<&[u8]>,
    skip_prefix_copy: bool,
) -> Option<(usize, bool)> {
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    {
        let len: usize = input.len();
        let rem: usize = len & 3;
        if rem == 1 {
            return None;
        }
        let decoded_len: usize = (len >> 2) * 3 + if rem == 0 { 0 } else { rem - 1 };
        let mut bad: u8 = 0;
        let mut plain_bad: u8 = 0;
        let mut out_pos: usize = 0;
        let rest: &[u8] = if len >= 64 {
            let aligned: usize = len & !3;
            let src_base: *const u8 = input.as_ptr();
            let (luts, ascii_consts): NeonB64DecodeLuts = preloaded;
            let mut src_off: usize = 0;
            // SAFETY: Caller guarantees `dst` holds `decoded_len` writable bytes and NEON is baseline on aarch64.
            unsafe {
                let mut ok_acc: uint8x16_t = vdupq_n_u8(0x80);
                let mut pbad: uint8x16_t = vdupq_n_u8(0);
                if let Some(dec) = cached_dec {
                    if dec.len() == 96 {
                        if !skip_prefix_copy {
                            let p: *const u8 = dec.as_ptr();
                            vst1q_u8(dst, vld1q_u8(p));
                            vst1q_u8(dst.add(16), vld1q_u8(p.add(16)));
                            vst1q_u8(dst.add(32), vld1q_u8(p.add(32)));
                            vst1q_u8(dst.add(48), vld1q_u8(p.add(48)));
                            vst1q_u8(dst.add(64), vld1q_u8(p.add(64)));
                            vst1q_u8(dst.add(80), vld1q_u8(p.add(80)));
                        }
                        src_off = 128;
                        out_pos = 96;
                    } else {
                        if !skip_prefix_copy {
                            let p: *const u8 = dec.as_ptr();
                            vst1q_u8(dst, vld1q_u8(p));
                            vst1q_u8(dst.add(16), vld1q_u8(p.add(16)));
                            vst1q_u8(dst.add(32), vld1q_u8(p.add(32)));
                        }
                        src_off = 64;
                        out_pos = 48;
                    }
                }
                while src_off + 64 <= aligned {
                    let (ok, pb): (uint8x16_t, uint8x16_t) = b64url_decode_64_plain_aarch64(
                        src_base.add(src_off),
                        dst.add(out_pos),
                        luts,
                        ascii_consts,
                    );
                    ok_acc = vandq_u8(ok_acc, ok);
                    pbad = vorrq_u8(pbad, pb);
                    src_off += 64;
                    out_pos += 48;
                }
                if aligned - src_off >= 20 {
                    let tail_src: usize = aligned - 64;
                    let tail_dst: usize = (tail_src >> 2) * 3;
                    let (ok, pb): (uint8x16_t, uint8x16_t) = b64url_decode_64_plain_aarch64(
                        src_base.add(tail_src),
                        dst.add(tail_dst),
                        luts,
                        ascii_consts,
                    );
                    ok_acc = vandq_u8(ok_acc, ok);
                    pbad = vorrq_u8(pbad, pb);
                    src_off = aligned;
                    out_pos = (aligned >> 2) * 3;
                }
                if vminvq_u8(ok_acc) < 0x80 {
                    bad |= 0x80;
                }
                plain_bad |= vmaxvq_u8(pbad);
            }
            &input[src_off..]
        } else {
            input
        };
        let (chunks, tail): (&[[u8; 4]], &[u8]) = rest.as_chunks::<4>();
        for chunk in chunks {
            let v0: u8 = B64URL_DECODE_TABLE[chunk[0] as usize];
            let v1: u8 = B64URL_DECODE_TABLE[chunk[1] as usize];
            let v2: u8 = B64URL_DECODE_TABLE[chunk[2] as usize];
            let v3: u8 = B64URL_DECODE_TABLE[chunk[3] as usize];
            bad |= (v0 | v1) | (v2 | v3);
            let b0: u8 = (v0 << 2) | (v1 >> 4);
            let b1: u8 = (v1 << 4) | (v2 >> 2);
            let b2: u8 = (v2 << 6) | v3;
            // SAFETY: `out_pos + 3 <= decoded_len`.
            unsafe {
                *dst.add(out_pos) = b0;
                *dst.add(out_pos + 1) = b1;
                *dst.add(out_pos + 2) = b2;
            }
            plain_bad |=
                (u8::from(b0 == JSON_BACKSLASH || (b0 as i8) < (JSON_CONTROL_LIMIT as i8))
                    | u8::from(b1 == JSON_BACKSLASH || (b1 as i8) < (JSON_CONTROL_LIMIT as i8)))
                    | u8::from(b2 == JSON_BACKSLASH || (b2 as i8) < (JSON_CONTROL_LIMIT as i8));
            out_pos += 3;
        }
        if rem == 2 {
            let v0: u8 = B64URL_DECODE_TABLE[tail[0] as usize];
            let v1: u8 = B64URL_DECODE_TABLE[tail[1] as usize];
            bad |= v0 | v1;
            if (bad & 0x80) != 0 || (v1 & 0x0F) != 0 {
                return None;
            }
            let b0: u8 = (v0 << 2) | (v1 >> 4);
            // SAFETY: `out_pos < decoded_len`.
            unsafe {
                *dst.add(out_pos) = b0;
            }
            plain_bad |= u8::from(b0 == JSON_BACKSLASH || (b0 as i8) < (JSON_CONTROL_LIMIT as i8));
            return Some((decoded_len, plain_bad == 0));
        }
        if rem == 3 {
            let v0: u8 = B64URL_DECODE_TABLE[tail[0] as usize];
            let v1: u8 = B64URL_DECODE_TABLE[tail[1] as usize];
            let v2: u8 = B64URL_DECODE_TABLE[tail[2] as usize];
            bad |= (v0 | v1) | v2;
            if (bad & 0x80) != 0 || (v2 & 0x03) != 0 {
                return None;
            }
            let b0: u8 = (v0 << 2) | (v1 >> 4);
            let b1: u8 = (v1 << 4) | (v2 >> 2);
            // SAFETY: `out_pos + 2 <= decoded_len`.
            unsafe {
                *dst.add(out_pos) = b0;
                *dst.add(out_pos + 1) = b1;
            }
            plain_bad |= u8::from(b0 == JSON_BACKSLASH || (b0 as i8) < (JSON_CONTROL_LIMIT as i8))
                | u8::from(b1 == JSON_BACKSLASH || (b1 as i8) < (JSON_CONTROL_LIMIT as i8));
            return Some((decoded_len, plain_bad == 0));
        }
        if (bad & 0x80) != 0 {
            return None;
        }
        Some((decoded_len, plain_bad == 0))
    }
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    {
        let _: (u8, Option<&[u8]>, bool) = (preloaded, cached_dec, skip_prefix_copy);
        unsafe { b64url_decode_raw_plain(input, dst) }
    }
}

/// Decodes 32-byte AVX2 Base64URL chunks directly into `dst` while fusing plain-ASCII validation (`0x20..=0x7F` and `!= '\\'`).
///
/// # Arguments
///
/// - `*const u8` - Base pointer to Base64URL ASCII bytes.
/// - `usize` - 4-byte-aligned input length (`len & !3`).
/// - `*mut u8` - Destination pointer with capacity for decoded bytes.
///
/// # Returns
///
/// - `(usize, u8, u8)` - `(consumed_input_bytes, error_mask_or_zero, plain_bad_or_zero)`.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "avx2", not(debug_assertions)))]
#[target_feature(enable = "avx2")]
unsafe fn b64url_decode_avx2_plain_chunks(
    src_base: *const u8,
    aligned: usize,
    mut dst: *mut u8,
) -> (usize, u8, u8) {
    let mut src_off: usize = 0;
    let hi_lut: __m256i = _mm256_broadcastsi128_si256(unsafe {
        _mm_loadu_si128(B64URL_SIMD_HI_VALID.as_ptr().cast())
    });
    let lo_lut: __m256i = _mm256_broadcastsi128_si256(unsafe {
        _mm_loadu_si128(B64URL_SIMD_LO_VALID.as_ptr().cast())
    });
    let shift_lut: __m256i =
        _mm256_broadcastsi128_si256(unsafe { _mm_loadu_si128(B64URL_SIMD_SHIFT.as_ptr().cast()) });
    let pack_shuf: __m256i = _mm256_broadcastsi128_si256(unsafe {
        _mm_loadu_si128(B64URL_SSSE3_PACK_SHUF.as_ptr().cast())
    });
    let lane_mask: __m256i = _mm256_broadcastsi128_si256(unsafe {
        _mm_loadu_si128(B64URL_AVX2_PLAIN_LANE_MASK.as_ptr().cast())
    });
    let v0f: __m256i = _mm256_set1_epi8(0x0F);
    let v5f: __m256i = _mm256_set1_epi8(0x5F);
    let v33: __m256i = _mm256_set1_epi8(33);
    let zero: __m256i = _mm256_set1_epi8(0);
    let vbs: __m256i = _mm256_set1_epi8(JSON_BACKSLASH as i8);
    let vctrl: __m256i = _mm256_set1_epi8(JSON_CONTROL_LIMIT as i8);
    let mul12: __m256i = _mm256_set1_epi32(0x0140_0140);
    let mul24: __m256i = _mm256_set1_epi32(0x0001_1000);
    let mut err: __m256i = zero;
    let mut pbad: __m256i = zero;
    while src_off + 40 <= aligned {
        let v: __m256i = unsafe { _mm256_loadu_si256(src_base.add(src_off).cast()) };
        let hi_nib: __m256i = _mm256_and_si256(_mm256_srli_epi16(v, 4), v0f);
        let lo_nib: __m256i = _mm256_and_si256(v, v0f);
        let ok: __m256i = _mm256_and_si256(
            _mm256_shuffle_epi8(lo_lut, lo_nib),
            _mm256_shuffle_epi8(hi_lut, hi_nib),
        );
        err = _mm256_or_si256(err, _mm256_cmpeq_epi8(ok, zero));
        let shift: __m256i = _mm256_shuffle_epi8(shift_lut, hi_nib);
        let under: __m256i = _mm256_and_si256(_mm256_cmpeq_epi8(v, v5f), v33);
        let d: __m256i = _mm256_add_epi8(_mm256_add_epi8(v, shift), under);
        let merged12: __m256i = _mm256_maddubs_epi16(d, mul12);
        let merged24: __m256i = _mm256_madd_epi16(merged12, mul24);
        let packed: __m256i = _mm256_shuffle_epi8(merged24, pack_shuf);
        let is_bs: __m256i = _mm256_cmpeq_epi8(packed, vbs);
        let is_ctrl: __m256i = _mm256_cmpgt_epi8(vctrl, packed);
        pbad = _mm256_or_si256(
            pbad,
            _mm256_and_si256(_mm256_or_si256(is_bs, is_ctrl), lane_mask),
        );
        unsafe {
            _mm_storeu_si128(dst.cast(), _mm256_castsi256_si128(packed));
            _mm_storeu_si128(dst.add(12).cast(), _mm256_extracti128_si256::<1>(packed));
            dst = dst.add(24);
        }
        src_off += 32;
    }
    let bad_flag: u8 = if _mm256_movemask_epi8(err) != 0 {
        0x80
    } else {
        0
    };
    let plain_flag: u8 = u8::from(_mm256_movemask_epi8(pbad) != 0);
    (src_off, bad_flag, plain_flag)
}

/// Decodes unpadded Base64URL `input` directly at `dst`, fusing plain-ASCII validation (`0x20..=0x7F` and `!= '\\'`).
///
/// # Arguments
///
/// - `&[u8]` - Unpadded Base64URL ASCII bytes.
/// - `*mut u8` - Destination pointer with capacity for decoded bytes.
///
/// # Returns
///
/// - `Option<(usize, bool)>` - `(decoded_len, plain_ascii)` on valid Base64URL, else `None`.
#[inline(always)]
pub(crate) unsafe fn b64url_decode_raw_plain(input: &[u8], dst: *mut u8) -> Option<(usize, bool)> {
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    {
        // SAFETY: Caller guarantees `dst` holds decoded capacity and NEON is baseline on aarch64.
        unsafe {
            let preloaded: NeonB64DecodeLuts = load_b64url_decode_plain_luts();
            b64url_decode_raw_plain_prefix_with_luts(input, dst, preloaded, None, false)
        }
    }
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    {
        #[cfg(target_arch = "x86_64")]
        #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
        {
            let len: usize = input.len();
            let rem: usize = len & 3;
            let avx2_ok: bool = {
                #[cfg(target_feature = "avx2")]
                {
                    true
                }
                #[cfg(not(target_feature = "avx2"))]
                {
                    has_x86_avx2()
                }
            };
            if rem != 1 && len >= 40 && avx2_ok {
                let aligned: usize = len & !3;
                let decoded_len: usize = (len >> 2) * 3 + if rem == 0 { 0 } else { rem - 1 };
                let (consumed, mut bad, mut plain_bad): (usize, u8, u8) =
                    unsafe { b64url_decode_avx2_plain_chunks(input.as_ptr(), aligned, dst) };
                let mut out_pos: usize = (consumed >> 2) * 3;
                let (chunks, tail): (&[[u8; 4]], &[u8]) = input[consumed..].as_chunks::<4>();
                for chunk in chunks {
                    let v0: u8 = B64URL_DECODE_TABLE[chunk[0] as usize];
                    let v1: u8 = B64URL_DECODE_TABLE[chunk[1] as usize];
                    let v2: u8 = B64URL_DECODE_TABLE[chunk[2] as usize];
                    let v3: u8 = B64URL_DECODE_TABLE[chunk[3] as usize];
                    bad |= (v0 | v1) | (v2 | v3);
                    let b0: u8 = (v0 << 2) | (v1 >> 4);
                    let b1: u8 = (v1 << 4) | (v2 >> 2);
                    let b2: u8 = (v2 << 6) | v3;
                    unsafe {
                        *dst.add(out_pos) = b0;
                        *dst.add(out_pos + 1) = b1;
                        *dst.add(out_pos + 2) = b2;
                    }
                    plain_bad |=
                        (u8::from(b0 == JSON_BACKSLASH || (b0 as i8) < (JSON_CONTROL_LIMIT as i8))
                            | u8::from(
                                b1 == JSON_BACKSLASH || (b1 as i8) < (JSON_CONTROL_LIMIT as i8),
                            ))
                            | u8::from(
                                b2 == JSON_BACKSLASH || (b2 as i8) < (JSON_CONTROL_LIMIT as i8),
                            );
                    out_pos += 3;
                }
                if rem == 2 {
                    let v0: u8 = B64URL_DECODE_TABLE[tail[0] as usize];
                    let v1: u8 = B64URL_DECODE_TABLE[tail[1] as usize];
                    bad |= v0 | v1;
                    if (bad & 0x80) != 0 || (v1 & 0x0F) != 0 {
                        return None;
                    }
                    let b0: u8 = (v0 << 2) | (v1 >> 4);
                    unsafe {
                        *dst.add(out_pos) = b0;
                    }
                    plain_bad |=
                        u8::from(b0 == JSON_BACKSLASH || (b0 as i8) < (JSON_CONTROL_LIMIT as i8));
                    return Some((decoded_len, plain_bad == 0));
                }
                if rem == 3 {
                    let v0: u8 = B64URL_DECODE_TABLE[tail[0] as usize];
                    let v1: u8 = B64URL_DECODE_TABLE[tail[1] as usize];
                    let v2: u8 = B64URL_DECODE_TABLE[tail[2] as usize];
                    bad |= (v0 | v1) | v2;
                    if (bad & 0x80) != 0 || (v2 & 0x03) != 0 {
                        return None;
                    }
                    let b0: u8 = (v0 << 2) | (v1 >> 4);
                    let b1: u8 = (v1 << 4) | (v2 >> 2);
                    unsafe {
                        *dst.add(out_pos) = b0;
                        *dst.add(out_pos + 1) = b1;
                    }
                    plain_bad |=
                        u8::from(b0 == JSON_BACKSLASH || (b0 as i8) < (JSON_CONTROL_LIMIT as i8))
                            | u8::from(
                                b1 == JSON_BACKSLASH || (b1 as i8) < (JSON_CONTROL_LIMIT as i8),
                            );
                    return Some((decoded_len, plain_bad == 0));
                }
                if (bad & 0x80) != 0 {
                    return None;
                }
                return Some((decoded_len, plain_bad == 0));
            }
        }
        let decoded_len: usize = unsafe { b64url_decode_raw(input, dst) }?;
        let slice: &[u8] = unsafe { slice::from_raw_parts(dst, decoded_len) };
        let mut plain_ascii: bool = true;
        let mut i: usize = 0;
        while i < decoded_len {
            let b: u8 = slice[i];
            if b == JSON_BACKSLASH || (b as i8) < (JSON_CONTROL_LIMIT as i8) {
                plain_ascii = false;
                break;
            }
            i += 1;
        }
        Some((decoded_len, plain_ascii))
    }
}

/// Returns `true` if the host `x86_64` CPU supports AVX2 instructions.
///
/// # Returns
///
/// - `bool` - Whether AVX2 Base64URL decoding is available at runtime.
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "avx2"))]
#[cfg(not(debug_assertions))]
#[inline(always)]
fn has_x86_avx2() -> bool {
    is_x86_feature_detected!("avx2")
}

/// Decodes 32-byte AVX2 Base64URL chunks directly into `dst`, returning `(consumed_input_bytes, error_flag)`.
///
/// # Arguments
///
/// - `*const u8` - Base pointer to Base64URL ASCII bytes.
/// - `usize` - 4-byte-aligned input length (`len & !3`).
/// - `*mut u8` - Destination pointer with capacity for decoded bytes.
///
/// # Returns
///
/// - `(usize, u8)` - `(consumed_input_bytes, error_mask_or_zero)`.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "avx2", not(debug_assertions)))]
#[target_feature(enable = "avx2")]
unsafe fn b64url_decode_avx2_chunks(
    src_base: *const u8,
    aligned: usize,
    mut dst: *mut u8,
) -> (usize, u8) {
    let mut src_off: usize = 0;
    let hi_lut: __m256i = _mm256_broadcastsi128_si256(unsafe {
        _mm_loadu_si128(B64URL_SIMD_HI_VALID.as_ptr().cast())
    });
    let lo_lut: __m256i = _mm256_broadcastsi128_si256(unsafe {
        _mm_loadu_si128(B64URL_SIMD_LO_VALID.as_ptr().cast())
    });
    let shift_lut: __m256i =
        _mm256_broadcastsi128_si256(unsafe { _mm_loadu_si128(B64URL_SIMD_SHIFT.as_ptr().cast()) });
    let pack_shuf: __m256i = _mm256_broadcastsi128_si256(unsafe {
        _mm_loadu_si128(B64URL_SSSE3_PACK_SHUF.as_ptr().cast())
    });
    let v0f: __m256i = _mm256_set1_epi8(0x0F);
    let v5f: __m256i = _mm256_set1_epi8(0x5F);
    let v33: __m256i = _mm256_set1_epi8(33);
    let zero: __m256i = _mm256_set1_epi8(0);
    let mul12: __m256i = _mm256_set1_epi32(0x0140_0140);
    let mul24: __m256i = _mm256_set1_epi32(0x0001_1000);
    let mut err: __m256i = zero;
    while src_off + 36 <= aligned {
        let v: __m256i = unsafe { _mm256_loadu_si256(src_base.add(src_off).cast()) };
        let hi_nib: __m256i = _mm256_and_si256(_mm256_srli_epi16(v, 4), v0f);
        let lo_nib: __m256i = _mm256_and_si256(v, v0f);
        let ok: __m256i = _mm256_and_si256(
            _mm256_shuffle_epi8(lo_lut, lo_nib),
            _mm256_shuffle_epi8(hi_lut, hi_nib),
        );
        err = _mm256_or_si256(err, _mm256_cmpeq_epi8(ok, zero));
        let shift: __m256i = _mm256_shuffle_epi8(shift_lut, hi_nib);
        let under: __m256i = _mm256_and_si256(_mm256_cmpeq_epi8(v, v5f), v33);
        let d: __m256i = _mm256_add_epi8(_mm256_add_epi8(v, shift), under);
        let merged12: __m256i = _mm256_maddubs_epi16(d, mul12);
        let merged24: __m256i = _mm256_madd_epi16(merged12, mul24);
        let packed: __m256i = _mm256_shuffle_epi8(merged24, pack_shuf);
        unsafe {
            _mm_storeu_si128(dst.cast(), _mm256_castsi256_si128(packed));
            _mm_storeu_si128(dst.add(12).cast(), _mm256_extracti128_si256::<1>(packed));
            dst = dst.add(24);
        }
        src_off += 32;
    }
    let bad_flag: u8 = if _mm256_movemask_epi8(err) != 0 {
        0x80
    } else {
        0
    };
    (src_off, bad_flag)
}

/// Decodes unpadded Base64URL `input` directly at `dst`, returning written byte length on success.
///
/// # Arguments
///
/// - `&[u8]` - Unpadded Base64URL ASCII bytes.
/// - `*mut u8` - Destination pointer with capacity for decoded bytes.
///
/// # Returns
///
/// - `Option<usize>` - Decoded byte count, or `None` if malformed or non-canonical trailing bits.
#[inline(always)]
pub(crate) unsafe fn b64url_decode_raw(input: &[u8], mut dst: *mut u8) -> Option<usize> {
    let len: usize = input.len();
    let rem: usize = len & 3;
    if rem == 1 {
        return None;
    }
    let decoded_len: usize = (len >> 2) * 3 + if rem == 0 { 0 } else { rem - 1 };
    let mut bad: u8 = 0;
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    let rest_after_simd: &[u8] = {
        if len >= 64 {
            let aligned: usize = len & !3;
            let dst_base: *mut u8 = dst;
            let src_base: *const u8 = input.as_ptr();
            // SAFETY: Caller guarantees `dst` can hold `decoded_len` bytes and NEON is baseline on aarch64.
            unsafe {
                let p64: *const u8 = B64URL_NEON_DEC_LO64.as_ptr();
                let luts: (uint8x16x4_t, uint8x16_t) = (
                    uint8x16x4_t(
                        vld1q_u8(p64),
                        vld1q_u8(p64.add(16)),
                        vld1q_u8(p64.add(32)),
                        vld1q_u8(p64.add(48)),
                    ),
                    vld1q_u8(B64URL_NEON_DEC_HI16.as_ptr()),
                );
                let mut ok_acc: uint8x16_t = vdupq_n_u8(0x80);
                let mut src_off: usize = 0;
                while src_off + 64 <= aligned {
                    let ok: uint8x16_t = b64url_decode_64_aarch64(src_base.add(src_off), dst, luts);
                    ok_acc = vandq_u8(ok_acc, ok);
                    src_off += 64;
                    dst = dst.add(48);
                }
                if src_off < aligned {
                    let tail_src: usize = aligned - 64;
                    let tail_dst: usize = (tail_src >> 2) * 3;
                    let ok: uint8x16_t = b64url_decode_64_aarch64(
                        src_base.add(tail_src),
                        dst_base.add(tail_dst),
                        luts,
                    );
                    ok_acc = vandq_u8(ok_acc, ok);
                    dst = dst_base.add((aligned >> 2) * 3);
                }
                if vminvq_u8(ok_acc) < 0x80 {
                    bad |= 0x80;
                }
            }
            &input[aligned..]
        } else {
            input
        }
    };
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    let rest_after_simd: &[u8] = {
        let aligned: usize = len & !3;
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
        if use_avx2 && aligned >= 36 {
            let (consumed, err_flag): (usize, u8) =
                unsafe { b64url_decode_avx2_chunks(input.as_ptr(), aligned, dst) };
            bad |= err_flag;
            unsafe {
                dst = dst.add((consumed >> 2) * 3);
            }
            &input[consumed..]
        } else {
            #[cfg(target_feature = "ssse3")]
            {
                if aligned >= 20 {
                    let src_base: *const u8 = input.as_ptr();
                    let mut src_off: usize = 0;
                    unsafe {
                        let hi_lut: __m128i = _mm_loadu_si128(B64URL_SIMD_HI_VALID.as_ptr().cast());
                        let lo_lut: __m128i = _mm_loadu_si128(B64URL_SIMD_LO_VALID.as_ptr().cast());
                        let shift_lut: __m128i = _mm_loadu_si128(B64URL_SIMD_SHIFT.as_ptr().cast());
                        let pack_shuf: __m128i =
                            _mm_loadu_si128(B64URL_SSSE3_PACK_SHUF.as_ptr().cast());
                        let v0f: __m128i = _mm_set1_epi8(0x0F);
                        let v5f: __m128i = _mm_set1_epi8(0x5F);
                        let v33: __m128i = _mm_set1_epi8(33);
                        let zero: __m128i = _mm_set1_epi8(0);
                        let mul12: __m128i = _mm_set1_epi32(0x0140_0140);
                        let mul24: __m128i = _mm_set1_epi32(0x0001_1000);
                        let mut err: __m128i = zero;
                        while src_off + 20 <= aligned {
                            let v: __m128i = _mm_loadu_si128(src_base.add(src_off).cast());
                            let hi_nib: __m128i = _mm_and_si128(_mm_srli_epi16(v, 4), v0f);
                            let lo_nib: __m128i = _mm_and_si128(v, v0f);
                            let ok: __m128i = _mm_and_si128(
                                _mm_shuffle_epi8(lo_lut, lo_nib),
                                _mm_shuffle_epi8(hi_lut, hi_nib),
                            );
                            err = _mm_or_si128(err, _mm_cmpeq_epi8(ok, zero));
                            let shift: __m128i = _mm_shuffle_epi8(shift_lut, hi_nib);
                            let under: __m128i = _mm_and_si128(_mm_cmpeq_epi8(v, v5f), v33);
                            let d: __m128i = _mm_add_epi8(_mm_add_epi8(v, shift), under);
                            let merged12: __m128i = _mm_maddubs_epi16(d, mul12);
                            let merged24: __m128i = _mm_madd_epi16(merged12, mul24);
                            let packed: __m128i = _mm_shuffle_epi8(merged24, pack_shuf);
                            _mm_storeu_si128(dst.cast(), packed);
                            src_off += 16;
                            dst = dst.add(12);
                        }
                        if _mm_movemask_epi8(err) != 0 {
                            bad |= 0x80;
                        }
                    }
                    &input[src_off..]
                } else {
                    input
                }
            }
            #[cfg(not(target_feature = "ssse3"))]
            {
                input
            }
        }
    };
    #[cfg(target_arch = "x86_64")]
    #[cfg(target_feature = "ssse3")]
    #[cfg(not(target_feature = "avx2"))]
    #[cfg(debug_assertions)]
    let rest_after_simd: &[u8] = {
        let aligned: usize = len & !3;
        if aligned >= 20 {
            let src_base: *const u8 = input.as_ptr();
            let mut src_off: usize = 0;
            // SAFETY: SSSE3 is guaranteed by `target_feature = "ssse3"` and `src_off + 20 <= aligned` ensures 16-byte stores stay inside `decoded_len`.
            unsafe {
                let hi_lut: __m128i = _mm_loadu_si128(B64URL_SIMD_HI_VALID.as_ptr().cast());
                let lo_lut: __m128i = _mm_loadu_si128(B64URL_SIMD_LO_VALID.as_ptr().cast());
                let shift_lut: __m128i = _mm_loadu_si128(B64URL_SIMD_SHIFT.as_ptr().cast());
                let pack_shuf: __m128i = _mm_loadu_si128(B64URL_SSSE3_PACK_SHUF.as_ptr().cast());
                let v0f: __m128i = _mm_set1_epi8(0x0F);
                let v5f: __m128i = _mm_set1_epi8(0x5F);
                let v33: __m128i = _mm_set1_epi8(33);
                let zero: __m128i = _mm_set1_epi8(0);
                let mul12: __m128i = _mm_set1_epi32(0x0140_0140);
                let mul24: __m128i = _mm_set1_epi32(0x0001_1000);
                let mut err: __m128i = zero;
                while src_off + 20 <= aligned {
                    let v: __m128i = _mm_loadu_si128(src_base.add(src_off).cast());
                    let hi_nib: __m128i = _mm_and_si128(_mm_srli_epi16(v, 4), v0f);
                    let lo_nib: __m128i = _mm_and_si128(v, v0f);
                    let ok: __m128i = _mm_and_si128(
                        _mm_shuffle_epi8(lo_lut, lo_nib),
                        _mm_shuffle_epi8(hi_lut, hi_nib),
                    );
                    err = _mm_or_si128(err, _mm_cmpeq_epi8(ok, zero));
                    let shift: __m128i = _mm_shuffle_epi8(shift_lut, hi_nib);
                    let under: __m128i = _mm_and_si128(_mm_cmpeq_epi8(v, v5f), v33);
                    let d: __m128i = _mm_add_epi8(_mm_add_epi8(v, shift), under);
                    let merged12: __m128i = _mm_maddubs_epi16(d, mul12);
                    let merged24: __m128i = _mm_madd_epi16(merged12, mul24);
                    let packed: __m128i = _mm_shuffle_epi8(merged24, pack_shuf);
                    _mm_storeu_si128(dst.cast(), packed);
                    src_off += 16;
                    dst = dst.add(12);
                }
                if _mm_movemask_epi8(err) != 0 {
                    bad |= 0x80;
                }
            }
            &input[src_off..]
        } else {
            input
        }
    };
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    #[cfg(not(all(target_arch = "x86_64", target_feature = "ssse3")))]
    #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
    #[cfg(not(all(target_arch = "x86_64", not(debug_assertions))))]
    let rest_after_simd: &[u8] = input;
    let (chunks, tail): (&[[u8; 4]], &[u8]) = rest_after_simd.as_chunks::<4>();
    for chunk in chunks {
        let c0: u8 = B64URL_DECODE_TABLE[chunk[0] as usize];
        let c1: u8 = B64URL_DECODE_TABLE[chunk[1] as usize];
        let c2: u8 = B64URL_DECODE_TABLE[chunk[2] as usize];
        let c3: u8 = B64URL_DECODE_TABLE[chunk[3] as usize];
        bad |= (c0 | c1) | (c2 | c3);
        // SAFETY: Caller guarantees `dst` has room for `decoded_len` bytes.
        unsafe {
            *dst = (c0 << 2) | (c1 >> 4);
            *dst.add(1) = (c1 << 4) | (c2 >> 2);
            *dst.add(2) = (c2 << 6) | c3;
            dst = dst.add(3);
        }
    }
    if rem == 2 {
        let c0: u8 = B64URL_DECODE_TABLE[tail[0] as usize];
        let c1: u8 = B64URL_DECODE_TABLE[tail[1] as usize];
        bad |= c0 | c1;
        if (c1 & 0x0F) != 0 {
            return None;
        }
        // SAFETY: Caller guarantees 1 trailing byte fits at `dst`.
        unsafe {
            *dst = (c0 << 2) | (c1 >> 4);
        }
    } else if rem == 3 {
        let c0: u8 = B64URL_DECODE_TABLE[tail[0] as usize];
        let c1: u8 = B64URL_DECODE_TABLE[tail[1] as usize];
        let c2: u8 = B64URL_DECODE_TABLE[tail[2] as usize];
        bad |= c0 | c1;
        bad |= c2;
        if (c2 & 0x03) != 0 {
            return None;
        }
        // SAFETY: Caller guarantees 2 trailing bytes fit at `dst`.
        unsafe {
            *dst = (c0 << 2) | (c1 >> 4);
            *dst.add(1) = (c1 << 4) | (c2 >> 2);
        }
    }
    if (bad & 0x80) != 0 {
        return None;
    }
    Some(decoded_len)
}

/// Validates whether a 43-byte array is well-formed canonical Base64URL for a 32-byte digest.
///
/// # Arguments
///
/// - `&[u8; HS256_SIGNATURE_B64_LEN]` - Candidate Base64URL signature bytes.
///
/// # Returns
///
/// - `bool` - `true` iff all 43 bytes are valid Base64URL with zero trailing padding bits.
#[cold]
#[inline(never)]
pub(crate) fn is_valid_b64url_sig_43(input: &[u8; HS256_SIGNATURE_B64_LEN]) -> bool {
    let mut bad: u8 = 0;
    for &b in input {
        bad |= B64URL_DECODE_TABLE[b as usize];
    }
    let last: u8 = B64URL_DECODE_TABLE[input[42] as usize];
    (bad & 0x80) == 0 && (last & 0x03) == 0
}

/// Packs a 16-lane NEON byte comparison result into a 64-bit mask with one bit per lane at `4 * lane`.
///
/// # Arguments
///
/// - `uint8x16_t` - Comparison mask where each lane is `0x00` or `0xFF`.
///
/// # Returns
///
/// - `u64` - Bitmask with bit `4 * lane` set iff lane `lane` matched.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
pub(crate) unsafe fn neon_byte_mask(cmp: uint8x16_t) -> u64 {
    // SAFETY: Pure NEON register arithmetic on little-endian aarch64.
    unsafe {
        vget_lane_u64(
            vreinterpret_u64_u8(vshrn_n_u16(vreinterpretq_u16_u8(cmp), 4)),
            0,
        ) & NEON_NIBBLE_LO
    }
}

/// Scans an unescaped JSON string literal starting after its opening quote.
///
/// # Arguments
///
/// - `&[u8]` - Full JSON payload bytes.
/// - `usize` - Starting index immediately after the opening `"`.
///
/// # Returns
///
/// - `Option<(&str, usize)>` - Borrowed string slice and index of closing `"`, or `None`.
#[inline(always)]
pub(crate) fn scan_plain_json_str(bytes: &[u8], start: usize) -> Option<(&str, usize)> {
    let mut idx: usize = start;
    let len: usize = bytes.len();
    let mut ascii_or: u8 = 0;
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    if len >= 16 {
        let ptr: *const u8 = bytes.as_ptr();
        // SAFETY: NEON is baseline on little-endian aarch64 and `len >= 16` keeps every 16-byte load in bounds.
        unsafe {
            let vquote: uint8x16_t = vdupq_n_u8(JSON_QUOTE);
            let vbackslash: uint8x16_t = vdupq_n_u8(JSON_BACKSLASH);
            let vctrl_s8: int8x16_t = vdupq_n_s8(JSON_CONTROL_LIMIT as i8);
            while idx + 16 <= len {
                let chunk: uint8x16_t = vld1q_u8(ptr.add(idx));
                let special: uint8x16_t = vorrq_u8(
                    vorrq_u8(vceqq_u8(chunk, vquote), vceqq_u8(chunk, vbackslash)),
                    vcltq_s8(vreinterpretq_s8_u8(chunk), vctrl_s8),
                );
                let mask: u64 = neon_byte_mask(special);
                if mask != 0 {
                    let pos: usize = idx + ((mask.trailing_zeros() as usize) >> 2);
                    let hit: u8 = *ptr.add(pos);
                    if hit == JSON_QUOTE {
                        // SAFETY: Every byte in `start..pos` passed signed `>= 0x20`, hence pure ASCII (`0x20..=0x7F`).
                        return Some((from_utf8_unchecked(&bytes[start..pos]), pos));
                    }
                    if hit < JSON_CONTROL_LIMIT || hit == JSON_BACKSLASH {
                        return None;
                    }
                    ascii_or = hit;
                    idx = pos + 1;
                    break;
                }
                idx += 16;
            }
            if ascii_or == 0 && idx < len {
                let tail_start: usize = len - 16;
                let skip: usize = idx - tail_start;
                let chunk: uint8x16_t = vld1q_u8(ptr.add(tail_start));
                let special: uint8x16_t = vorrq_u8(
                    vorrq_u8(vceqq_u8(chunk, vquote), vceqq_u8(chunk, vbackslash)),
                    vcltq_s8(vreinterpretq_s8_u8(chunk), vctrl_s8),
                );
                let mask: u64 = neon_byte_mask(special) >> (skip << 2);
                if mask != 0 {
                    let pos: usize = idx + ((mask.trailing_zeros() as usize) >> 2);
                    let hit: u8 = *ptr.add(pos);
                    if hit == JSON_QUOTE {
                        // SAFETY: Every byte in `start..pos` passed signed `>= 0x20`, hence pure ASCII (`0x20..=0x7F`).
                        return Some((from_utf8_unchecked(&bytes[start..pos]), pos));
                    }
                    if hit < JSON_CONTROL_LIMIT || hit == JSON_BACKSLASH {
                        return None;
                    }
                    ascii_or = hit;
                    idx = pos + 1;
                } else {
                    return None;
                }
            }
        }
    }
    while idx < len {
        let b: u8 = bytes[idx];
        if b == JSON_QUOTE {
            let slice: &[u8] = &bytes[start..idx];
            if (ascii_or & 0x80) == 0 {
                // SAFETY: Every byte in `slice` has its high bit clear (`< 0x80`), hence valid ASCII/UTF-8.
                return Some((unsafe { from_utf8_unchecked(slice) }, idx));
            }
            let s: &str = from_utf8(slice).ok()?;
            return Some((s, idx));
        }
        if b < JSON_CONTROL_LIMIT || b == JSON_BACKSLASH {
            return None;
        }
        ascii_or |= b;
        idx += 1;
    }
    None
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
unsafe fn parse_8_digits_swar(ptr: *const u8) -> Option<u64> {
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

/// Scans a non-negative ASCII JSON integer starting at `start` up to `terminator`.
///
/// # Arguments
///
/// - `&[u8]` - Full JSON payload bytes.
/// - `usize` - Starting digit index.
/// - `u8` - Expected byte immediately following the integer.
///
/// # Returns
///
/// - `Option<(usize, usize)>` - Parsed integer value and index of `terminator`, or `None`.
#[inline(always)]
pub(crate) fn scan_json_usize(
    bytes: &[u8],
    start: usize,
    terminator: u8,
) -> Option<(usize, usize)> {
    let len: usize = bytes.len();
    if start >= len {
        return None;
    }
    let first: u8 = bytes[start];
    let d0: u8 = first.wrapping_sub(ASCII_DIGIT_ZERO);
    if d0 > 9 {
        return None;
    }
    let mut idx: usize = start + 1;
    if d0 == 0 {
        if idx < len && bytes[idx] == terminator {
            return Some((0, idx));
        }
        return None;
    }
    let mut val: usize = d0 as usize;
    if start + 10 < len && unsafe { *bytes.get_unchecked(start + 10) } == terminator {
        // SAFETY: `start + 10 < len` guarantees 10 readable bytes starting at `start`.
        if let Some(chunk8) = unsafe { parse_8_digits_swar(bytes.as_ptr().add(start)) } {
            let d8: u8 = unsafe { *bytes.get_unchecked(start + 8) }.wrapping_sub(ASCII_DIGIT_ZERO);
            let d9: u8 = unsafe { *bytes.get_unchecked(start + 9) }.wrapping_sub(ASCII_DIGIT_ZERO);
            if d8 <= 9 && d9 <= 9 {
                return Some((
                    (chunk8 as usize) * 100 + (d8 as usize) * 10 + (d9 as usize),
                    start + 10,
                ));
            }
        }
    }
    if start + 8 <= len {
        // SAFETY: `start + 8 <= len` guarantees 8 readable bytes at `bytes.as_ptr().add(start)`.
        if let Some(chunk8) = unsafe { parse_8_digits_swar(bytes.as_ptr().add(start)) } {
            val = chunk8 as usize;
            idx = start + 8;
        }
    }
    let fast_end: usize = len.min(start + 18);
    while idx < fast_end {
        let b: u8 = bytes[idx];
        if b == terminator {
            return Some((val, idx));
        }
        let d: u8 = b.wrapping_sub(ASCII_DIGIT_ZERO);
        if d > 9 {
            return None;
        }
        val = val * 10 + (d as usize);
        idx += 1;
    }
    while idx < len {
        let b: u8 = bytes[idx];
        if b == terminator {
            return Some((val, idx));
        }
        let d: u8 = b.wrapping_sub(ASCII_DIGIT_ZERO);
        if d > 9 {
            return None;
        }
        val = val.checked_mul(10)?.checked_add(d as usize)?;
        idx += 1;
    }
    None
}

/// Fast-parses legacy `sub`-first canonical JWT claims (`{"sub":"...","iss":"...","exp":N,"iat":N,"nbf":N}`).
///
/// Outlined so callers only inline the primary `iss`-first schema emitted by standard token generation.
///
/// # Arguments
///
/// - `&[u8]` - Decoded JSON payload bytes starting with `{"sub":"`.
///
/// # Returns
///
/// - `Option<(&str, &str, usize, usize, usize)>` - `(sub, iss, exp, iat, nbf)` or `None`.
#[inline(never)]
fn parse_standard_claims_sub_first(bytes: &[u8]) -> Option<(&str, &str, usize, usize, usize)> {
    let (sub, sub_end): (&str, usize) = scan_plain_json_str(bytes, JSON_SUB_PREFIX.len())?;
    let iss_prefix_start: usize = sub_end;
    if !bytes[iss_prefix_start..].starts_with(JSON_ISS_PREFIX) {
        return None;
    }
    let (iss, iss_end): (&str, usize) =
        scan_plain_json_str(bytes, iss_prefix_start + JSON_ISS_PREFIX.len())?;
    if !bytes[iss_end..].starts_with(JSON_EXP_PREFIX) {
        return None;
    }
    let (exp, exp_end): (usize, usize) =
        scan_json_usize(bytes, iss_end + JSON_EXP_PREFIX.len(), JSON_COMMA)?;
    if !bytes[exp_end..].starts_with(JSON_IAT_PREFIX) {
        return None;
    }
    let (iat, iat_end): (usize, usize) =
        scan_json_usize(bytes, exp_end + JSON_IAT_PREFIX.len(), JSON_COMMA)?;
    if !bytes[iat_end..].starts_with(JSON_NBF_PREFIX) {
        return None;
    }
    let (nbf, nbf_end): (usize, usize) =
        scan_json_usize(bytes, iat_end + JSON_NBF_PREFIX.len(), JSON_CLOSE_BRACE)?;
    if nbf_end + 1 != bytes.len() {
        return None;
    }
    Some((sub, iss, exp, iat, nbf))
}

/// Fast-parses canonical standard JWT claims (`{"iss":"...","exp":N,"iat":N,"nbf":N,"sub":"..."}` or `sub`-first).
///
/// Returns `None` on any escaped string, whitespace, reordered keys, or extra fields so callers
/// seamlessly fall back to full `serde_json` deserialization.
///
/// # Arguments
///
/// - `&[u8]` - Decoded JSON payload bytes.
///
/// # Returns
///
/// - `Option<(&str, &str, usize, usize, usize)>` - `(sub, iss, exp, iat, nbf)` or `None`.
#[inline(always)]
pub(crate) fn parse_standard_claims_fast(
    bytes: &[u8],
) -> Option<(&str, &str, usize, usize, usize)> {
    if bytes.starts_with(JSON_ISS_FIRST_PREFIX) {
        let (iss, iss_end): (&str, usize) =
            scan_plain_json_str(bytes, JSON_ISS_FIRST_PREFIX.len())?;
        if !bytes[iss_end..].starts_with(JSON_EXP_PREFIX) {
            return None;
        }
        let (exp, exp_end): (usize, usize) =
            scan_json_usize(bytes, iss_end + JSON_EXP_PREFIX.len(), JSON_COMMA)?;
        if !bytes[exp_end..].starts_with(JSON_IAT_PREFIX) {
            return None;
        }
        let (iat, iat_end): (usize, usize) =
            scan_json_usize(bytes, exp_end + JSON_IAT_PREFIX.len(), JSON_COMMA)?;
        if !bytes[iat_end..].starts_with(JSON_NBF_PREFIX) {
            return None;
        }
        let (nbf, nbf_end): (usize, usize) =
            scan_json_usize(bytes, iat_end + JSON_NBF_PREFIX.len(), JSON_COMMA)?;
        if !bytes[nbf_end..].starts_with(JSON_SUB_LAST_PREFIX) {
            return None;
        }
        let (sub, sub_end): (&str, usize) =
            scan_plain_json_str(bytes, nbf_end + JSON_SUB_LAST_PREFIX.len())?;
        if &bytes[sub_end..] != JSON_SUB_LAST_SUFFIX {
            return None;
        }
        return Some((sub, iss, exp, iat, nbf));
    }
    if bytes.starts_with(JSON_SUB_PREFIX) {
        return parse_standard_claims_sub_first(bytes);
    }
    None
}

/// Scans a non-negative ASCII JSON integer starting at `start` up to `,` or `}` using SWAR 8-digit chunks.
///
/// # Arguments
///
/// - `&[u8]` - Full JSON payload bytes (guaranteed to end with `}`).
/// - `usize` - Starting digit index (`< bytes.len()`).
///
/// # Returns
///
/// - `Option<(u64, usize)>` - Parsed integer value and delimiter index, or `None`.
#[inline(always)]
fn scan_json_u64_delim(bytes: &[u8], start: usize) -> Option<(u64, usize)> {
    let len: usize = bytes.len();
    let d0: u8 = bytes[start].wrapping_sub(ASCII_DIGIT_ZERO);
    if d0 > 9 {
        return None;
    }
    let mut idx: usize = start + 1;
    if d0 == 0 {
        let next: u8 = bytes[idx];
        if next == JSON_COMMA || next == JSON_CLOSE_BRACE {
            return Some((0, idx));
        }
        return None;
    }
    let mut val: u64 = u64::from(d0);
    if start + 10 < len {
        let delim10: u8 = unsafe { *bytes.get_unchecked(start + 10) };
        if delim10 == JSON_COMMA || delim10 == JSON_CLOSE_BRACE {
            // SAFETY: `start + 10 < len` guarantees 10 readable bytes starting at `start`.
            if let Some(chunk8) = unsafe { parse_8_digits_swar(bytes.as_ptr().add(start)) } {
                let d8: u8 =
                    unsafe { *bytes.get_unchecked(start + 8) }.wrapping_sub(ASCII_DIGIT_ZERO);
                let d9: u8 =
                    unsafe { *bytes.get_unchecked(start + 9) }.wrapping_sub(ASCII_DIGIT_ZERO);
                if d8 <= 9 && d9 <= 9 {
                    return Some((
                        chunk8 * 100 + u64::from(d8) * 10 + u64::from(d9),
                        start + 10,
                    ));
                }
            }
        }
    }
    if start + 8 <= len {
        // SAFETY: `start + 8 <= len` guarantees 8 readable bytes at `bytes.as_ptr().add(start)`.
        if let Some(chunk8) = unsafe { parse_8_digits_swar(bytes.as_ptr().add(start)) } {
            val = chunk8;
            idx = start + 8;
        }
    }
    let fast_end: usize = len.min(start + 18);
    while idx < fast_end {
        let b: u8 = bytes[idx];
        if b == JSON_COMMA || b == JSON_CLOSE_BRACE {
            return Some((val, idx));
        }
        let d: u8 = b.wrapping_sub(ASCII_DIGIT_ZERO);
        if d > 9 {
            return None;
        }
        val = val * 10 + u64::from(d);
        idx += 1;
    }
    loop {
        let b: u8 = bytes[idx];
        if b == JSON_COMMA || b == JSON_CLOSE_BRACE {
            return Some((val, idx));
        }
        let d: u8 = b.wrapping_sub(ASCII_DIGIT_ZERO);
        if d > 9 {
            return None;
        }
        val = val.checked_mul(10)?.checked_add(u64::from(d))?;
        idx += 1;
    }
}

/// Fast-scans a flat compact JSON claims object for standard claims plus one target extra claim.
///
/// Returns `None` on escapes, whitespace, nested containers, floats, or duplicate keys so callers
/// seamlessly fall back to `serde_json`.
///
/// # Arguments
///
/// - `&'a [u8]` - Decoded JSON payload bytes.
/// - `&str` - Target extra claim key.
///
/// # Returns
///
/// - `Option<(&'a str, &'a str, usize, bool, Option<Value>)>` - `(sub, iss, exp, saw_aud, target)`.
#[inline]
pub(crate) fn extract_extra_claim_fast<'a, const PLAIN_ASCII: bool>(
    bytes: &'a [u8],
    target_key: &str,
) -> Option<(&'a str, &'a str, usize, bool, Option<Value>)> {
    let len: usize = bytes.len();
    if len < 2 || bytes[0] != JSON_OPEN_BRACE || bytes[len - 1] != JSON_CLOSE_BRACE {
        return None;
    }
    let mut sub: Option<&'a str> = None;
    let mut iss: Option<&'a str> = None;
    let mut exp: usize = 0;
    let mut has_exp: bool = false;
    let mut has_iat: bool = false;
    let mut saw_aud: bool = false;
    let mut target_val: Option<Value> = None;
    let mut idx: usize = 1;
    if idx == len - 1 {
        return None;
    }
    if bytes.starts_with(JSON_ISS_FIRST_PREFIX)
        && let Some((i_val, iss_end)) =
            scan_json_str_mode::<PLAIN_ASCII>(bytes, JSON_ISS_FIRST_PREFIX.len())
        && bytes[iss_end..].starts_with(JSON_EXP_PREFIX)
        && let Some((exp_u64, exp_end)) =
            scan_json_u64_delim(bytes, iss_end + JSON_EXP_PREFIX.len())
        && bytes[exp_end..].starts_with(JSON_IAT_PREFIX)
        && let Some((_, iat_end)) = scan_json_u64_delim(bytes, exp_end + JSON_IAT_PREFIX.len())
        && bytes[iat_end..].starts_with(JSON_SUB_LAST_PREFIX)
        && let Some((s_val, sub_end)) =
            scan_json_str_mode::<PLAIN_ASCII>(bytes, iat_end + JSON_SUB_LAST_PREFIX.len())
    {
        sub = Some(s_val);
        iss = Some(i_val);
        exp = usize::try_from(exp_u64).ok()?;
        has_exp = true;
        has_iat = true;
        let sep: u8 = bytes[sub_end + 1];
        if sep == JSON_CLOSE_BRACE && sub_end + 2 == len {
            return Some((s_val, i_val, exp, false, None));
        }
        if sep != JSON_COMMA {
            return None;
        }
        idx = sub_end + 2;
    } else if bytes.starts_with(JSON_SUB_PREFIX)
        && let Some((s_val, sub_end)) =
            scan_json_str_mode::<PLAIN_ASCII>(bytes, JSON_SUB_PREFIX.len())
        && bytes[sub_end..].starts_with(JSON_ISS_PREFIX)
        && let Some((i_val, iss_end)) =
            scan_json_str_mode::<PLAIN_ASCII>(bytes, sub_end + JSON_ISS_PREFIX.len())
        && bytes[iss_end..].starts_with(JSON_EXP_PREFIX)
        && let Some((exp_u64, exp_end)) =
            scan_json_u64_delim(bytes, iss_end + JSON_EXP_PREFIX.len())
        && bytes[exp_end..].starts_with(JSON_IAT_PREFIX)
        && let Some((_, iat_end)) = scan_json_u64_delim(bytes, exp_end + JSON_IAT_PREFIX.len())
    {
        sub = Some(s_val);
        iss = Some(i_val);
        exp = usize::try_from(exp_u64).ok()?;
        has_exp = true;
        has_iat = true;
        let sep: u8 = bytes[iat_end];
        if sep == JSON_CLOSE_BRACE && iat_end + 1 == len {
            return Some((s_val, i_val, exp, false, None));
        }
        if sep != JSON_COMMA {
            return None;
        }
        idx = iat_end + 1;
    }
    loop {
        if bytes[idx] != JSON_QUOTE {
            return None;
        }
        let (key_str, key_end): (&'a str, usize) =
            scan_json_str_mode::<PLAIN_ASCII>(bytes, idx + 1)?;
        idx = key_end + 1;
        if bytes[idx] != JSON_COLON {
            return None;
        }
        idx += 1;
        if key_str.len() == 3 && key_str == CLAIM_SUB {
            if sub.is_some() || bytes[idx] != JSON_QUOTE {
                return None;
            }
            let (s, s_end): (&'a str, usize) = scan_json_str_mode::<PLAIN_ASCII>(bytes, idx + 1)?;
            sub = Some(s);
            idx = s_end + 1;
        } else if key_str.len() == 3 && key_str == CLAIM_ISS {
            if iss.is_some() || bytes[idx] != JSON_QUOTE {
                return None;
            }
            let (s, s_end): (&'a str, usize) = scan_json_str_mode::<PLAIN_ASCII>(bytes, idx + 1)?;
            iss = Some(s);
            idx = s_end + 1;
        } else if key_str.len() == 3 && key_str == CLAIM_EXP {
            if has_exp {
                return None;
            }
            let (val, end_idx): (u64, usize) = scan_json_u64_delim(bytes, idx)?;
            exp = usize::try_from(val).ok()?;
            idx = end_idx;
            has_exp = true;
        } else if key_str.len() == 3 && key_str == CLAIM_IAT {
            if has_iat {
                return None;
            }
            let (_, end_idx): (u64, usize) = scan_json_u64_delim(bytes, idx)?;
            idx = end_idx;
            has_iat = true;
        } else {
            let is_target: bool = key_str == target_key;
            if key_str.len() == 3 && key_str == CLAIM_AUD {
                saw_aud = true;
            }
            let vb: u8 = bytes[idx];
            if vb == JSON_QUOTE {
                let (s, s_end): (&'a str, usize) =
                    scan_json_str_mode::<PLAIN_ASCII>(bytes, idx + 1)?;
                if is_target {
                    target_val = Some(Value::String(clone_short_str(s)));
                }
                idx = s_end + 1;
            } else if vb.is_ascii_digit() {
                let (acc, end_idx): (u64, usize) = scan_json_u64_delim(bytes, idx)?;
                idx = end_idx;
                if is_target {
                    target_val = Some(Value::from(acc));
                }
            } else if bytes[idx..].starts_with(JSON_TRUE_BYTES) {
                if is_target {
                    target_val = Some(Value::Bool(true));
                }
                idx += 4;
            } else if bytes[idx..].starts_with(JSON_FALSE_BYTES) {
                if is_target {
                    target_val = Some(Value::Bool(false));
                }
                idx += 5;
            } else if bytes[idx..].starts_with(JSON_NULL_BYTES) {
                if is_target {
                    target_val = Some(Value::Null);
                }
                idx += 4;
            } else {
                return None;
            }
        }
        let sep: u8 = bytes[idx];
        if sep == JSON_COMMA {
            idx += 1;
            continue;
        }
        if sep == JSON_CLOSE_BRACE && idx + 1 == len {
            break;
        }
        return None;
    }
    if !has_exp || !has_iat {
        return None;
    }
    Some((sub?, iss?, exp, saw_aud, target_val))
}

/// Converts a stack-staged [`FastExtraVal`] into an owned `serde_json::Value`.
///
/// # Arguments
///
/// - `FastExtraVal<'_>` - Staged flat claim value.
///
/// # Returns
///
/// - `Value` - Owned JSON value.
#[inline(always)]
fn materialize_fast_extra_val(val: FastExtraVal<'_>) -> Value {
    match val {
        FastExtraVal::Str(s) => Value::String(clone_short_str(s)),
        FastExtraVal::U64(n) => Value::from(n),
        FastExtraVal::Bool(b) => Value::Bool(b),
        FastExtraVal::Null => Value::Null,
    }
}

/// Scans a flat JSON primitive value at `bytes[idx..]` without heap allocation.
///
/// # Arguments
///
/// - `&'a [u8]` - Full JSON payload bytes.
/// - `usize` - Index of the first value byte.
///
/// # Returns
///
/// - `Option<(FastExtraVal<'a>, usize)>` - Parsed staged value and next byte index, or `None`.
#[inline(always)]
fn scan_fast_extra_val<'a>(bytes: &'a [u8], idx: usize) -> Option<(FastExtraVal<'a>, usize)> {
    let vb: u8 = bytes[idx];
    if vb == JSON_QUOTE {
        let (s, s_end): (&'a str, usize) = scan_plain_json_str(bytes, idx + 1)?;
        Some((FastExtraVal::Str(s), s_end + 1))
    } else if vb.is_ascii_digit() {
        let (acc, end_idx): (u64, usize) = scan_json_u64_delim(bytes, idx)?;
        Some((FastExtraVal::U64(acc), end_idx))
    } else if bytes[idx..].starts_with(JSON_TRUE_BYTES) {
        Some((FastExtraVal::Bool(true), idx + 4))
    } else if bytes[idx..].starts_with(JSON_FALSE_BYTES) {
        Some((FastExtraVal::Bool(false), idx + 5))
    } else if bytes[idx..].starts_with(JSON_NULL_BYTES) {
        Some((FastExtraVal::Null, idx + 4))
    } else {
        None
    }
}

/// Parses a flat unescaped extra-claims JSON payload in a single pass with exact-capacity deferred `HashMap` construction.
///
/// Fast-skips the canonical `{"sub":"...","iss":"...","exp":N,"iat":N` prefix when present and stages
/// up to `EXTRA_STACK_SLOTS` flat claims on the stack before allocating an exact-capacity `HashMap`.
///
/// # Arguments
///
/// - `&'a [u8]` - Decoded JSON payload bytes.
///
/// # Returns
///
/// - `Option<FastExtraClaims<'a>>` - `(sub, iss, exp, iat, saw_aud, extra)`.
#[inline]
pub(crate) fn parse_extra_claims_fast<'a, const PLAIN_ASCII: bool>(
    bytes: &'a [u8],
) -> Option<FastExtraClaims<'a>> {
    let len: usize = bytes.len();
    if len < 2 || bytes[0] != JSON_OPEN_BRACE || bytes[len - 1] != JSON_CLOSE_BRACE {
        return None;
    }
    let mut sub: Option<&'a str> = None;
    let mut iss: Option<&'a str> = None;
    let mut exp: usize = 0;
    let mut iat: usize = 0;
    let mut has_exp: bool = false;
    let mut has_iat: bool = false;
    let mut saw_aud: bool = false;
    let mut staged: [MaybeUninit<(&'a str, FastExtraVal<'a>)>; EXTRA_STACK_SLOTS] =
        [const { MaybeUninit::uninit() }; EXTRA_STACK_SLOTS];
    let mut staged_len: usize = 0;
    let mut overflow: Option<HashMap<String, Value>> = None;
    let mut idx: usize = 1;
    if idx == len - 1 {
        return None;
    }
    if bytes.starts_with(JSON_ISS_FIRST_PREFIX)
        && let Some((i_val, iss_end)) =
            scan_json_str_mode::<PLAIN_ASCII>(bytes, JSON_ISS_FIRST_PREFIX.len())
        && bytes[iss_end..].starts_with(JSON_EXP_PREFIX)
        && let Some((exp_u64, exp_end)) =
            scan_json_u64_delim(bytes, iss_end + JSON_EXP_PREFIX.len())
        && bytes[exp_end..].starts_with(JSON_IAT_PREFIX)
        && let Some((iat_u64, iat_end)) =
            scan_json_u64_delim(bytes, exp_end + JSON_IAT_PREFIX.len())
        && bytes[iat_end..].starts_with(JSON_SUB_LAST_PREFIX)
        && let Some((s_val, sub_end)) =
            scan_json_str_mode::<PLAIN_ASCII>(bytes, iat_end + JSON_SUB_LAST_PREFIX.len())
    {
        sub = Some(s_val);
        iss = Some(i_val);
        exp = usize::try_from(exp_u64).ok()?;
        iat = usize::try_from(iat_u64).ok()?;
        has_exp = true;
        has_iat = true;
        let sep: u8 = bytes[sub_end + 1];
        if sep == JSON_CLOSE_BRACE && sub_end + 2 == len {
            return Some((s_val, i_val, exp, iat, false, HashMap::new()));
        }
        if sep != JSON_COMMA {
            return None;
        }
        idx = sub_end + 2;
    } else if bytes.starts_with(JSON_SUB_PREFIX)
        && let Some((s_val, sub_end)) =
            scan_json_str_mode::<PLAIN_ASCII>(bytes, JSON_SUB_PREFIX.len())
        && bytes[sub_end..].starts_with(JSON_ISS_PREFIX)
        && let Some((i_val, iss_end)) =
            scan_json_str_mode::<PLAIN_ASCII>(bytes, sub_end + JSON_ISS_PREFIX.len())
        && bytes[iss_end..].starts_with(JSON_EXP_PREFIX)
        && let Some((exp_u64, exp_end)) =
            scan_json_u64_delim(bytes, iss_end + JSON_EXP_PREFIX.len())
        && bytes[exp_end..].starts_with(JSON_IAT_PREFIX)
        && let Some((iat_u64, iat_end)) =
            scan_json_u64_delim(bytes, exp_end + JSON_IAT_PREFIX.len())
    {
        sub = Some(s_val);
        iss = Some(i_val);
        exp = usize::try_from(exp_u64).ok()?;
        iat = usize::try_from(iat_u64).ok()?;
        has_exp = true;
        has_iat = true;
        let sep: u8 = bytes[iat_end];
        if sep == JSON_CLOSE_BRACE && iat_end + 1 == len {
            return Some((s_val, i_val, exp, iat, false, HashMap::new()));
        }
        if sep != JSON_COMMA {
            return None;
        }
        idx = iat_end + 1;
    }
    loop {
        if bytes[idx] != JSON_QUOTE {
            return None;
        }
        let (key_str, key_end): (&'a str, usize) =
            scan_json_str_mode::<PLAIN_ASCII>(bytes, idx + 1)?;
        idx = key_end + 1;
        if bytes[idx] != JSON_COLON {
            return None;
        }
        idx += 1;
        if key_str == CLAIM_SUB {
            if sub.is_some() || bytes[idx] != JSON_QUOTE {
                return None;
            }
            let (s, s_end): (&'a str, usize) = scan_json_str_mode::<PLAIN_ASCII>(bytes, idx + 1)?;
            sub = Some(s);
            idx = s_end + 1;
        } else if key_str == CLAIM_ISS {
            if iss.is_some() || bytes[idx] != JSON_QUOTE {
                return None;
            }
            let (s, s_end): (&'a str, usize) = scan_json_str_mode::<PLAIN_ASCII>(bytes, idx + 1)?;
            iss = Some(s);
            idx = s_end + 1;
        } else if key_str == CLAIM_EXP {
            if has_exp {
                return None;
            }
            let (val, end_idx): (u64, usize) = scan_json_u64_delim(bytes, idx)?;
            exp = usize::try_from(val).ok()?;
            idx = end_idx;
            has_exp = true;
        } else if key_str == CLAIM_IAT {
            if has_iat {
                return None;
            }
            let (val, end_idx): (u64, usize) = scan_json_u64_delim(bytes, idx)?;
            iat = usize::try_from(val).ok()?;
            idx = end_idx;
            has_iat = true;
        } else {
            if key_str == CLAIM_AUD {
                saw_aud = true;
            }
            let (parsed_val, next_idx): (FastExtraVal<'a>, usize) =
                if PLAIN_ASCII && bytes[idx] == JSON_QUOTE {
                    let (s, s_end): (&'a str, usize) = scan_ascii_quote_swar(bytes, idx + 1)?;
                    (FastExtraVal::Str(s), s_end + 1)
                } else {
                    scan_fast_extra_val(bytes, idx)?
                };
            idx = next_idx;
            if let Some(ref mut map) = overflow {
                let _: Option<Value> = map.insert(
                    clone_short_str(key_str),
                    materialize_fast_extra_val(parsed_val),
                );
            } else if staged_len < EXTRA_STACK_SLOTS {
                let _: &mut (&'a str, FastExtraVal<'a>) =
                    staged[staged_len].write((key_str, parsed_val));
                staged_len += 1;
            } else {
                let mut map: HashMap<String, Value> = HashMap::with_capacity(EXTRA_STACK_SLOTS + 4);
                let mut j: usize = 0;
                while j < staged_len {
                    // SAFETY: Indices `0..staged_len` were initialized above.
                    let (k, v): (&'a str, FastExtraVal<'a>) = unsafe { staged[j].assume_init() };
                    let _: Option<Value> =
                        map.insert(clone_short_str(k), materialize_fast_extra_val(v));
                    j += 1;
                }
                let _: Option<Value> = map.insert(
                    clone_short_str(key_str),
                    materialize_fast_extra_val(parsed_val),
                );
                overflow = Some(map);
            }
        }
        let sep: u8 = bytes[idx];
        if sep == JSON_COMMA {
            idx += 1;
            continue;
        }
        if sep == JSON_CLOSE_BRACE && idx + 1 == len {
            break;
        }
        return None;
    }
    if !has_exp || !has_iat {
        return None;
    }
    let sub_str: &'a str = sub?;
    let iss_str: &'a str = iss?;
    let extra: HashMap<String, Value> = match overflow {
        Some(map) => map,
        None => {
            if staged_len == 0 {
                HashMap::new()
            } else {
                let mut map: HashMap<String, Value> = HashMap::with_capacity(staged_len);
                let mut j: usize = 0;
                while j < staged_len {
                    // SAFETY: Indices `0..staged_len` were initialized above.
                    let (k, v): (&'a str, FastExtraVal<'a>) = unsafe { staged[j].assume_init() };
                    let _: Option<Value> =
                        map.insert(clone_short_str(k), materialize_fast_extra_val(v));
                    j += 1;
                }
                map
            }
        }
    };
    Some((sub_str, iss_str, exp, iat, saw_aud, extra))
}

/// Scans a JSON string according to the `PLAIN_ASCII` compile-time guarantee.
///
/// # Arguments
///
/// - `&[u8]` - Decoded JSON payload bytes.
/// - `usize` - Starting index immediately after the opening `"`.
///
/// # Returns
///
/// - `Option<(&str, usize)>` - Borrowed string slice and index of closing `"`, or `None`.
#[inline(always)]
fn scan_json_str_mode<const PLAIN_ASCII: bool>(
    bytes: &[u8],
    start: usize,
) -> Option<(&str, usize)> {
    if PLAIN_ASCII {
        scan_ascii_quote_swar(bytes, start)
    } else {
        scan_plain_json_str(bytes, start)
    }
}

/// Converts a borrowed `serde_json::Value` into a borrowed [`ExtraClaimValueRef`].
///
/// # Arguments
///
/// - `&'a Value` - Owned JSON value reference.
///
/// # Returns
///
/// - `ExtraClaimValueRef<'a>` - Equivalent borrowed claim value.
#[inline(always)]
pub(crate) fn value_to_extra_ref<'a>(val: &'a Value) -> ExtraClaimValueRef<'a> {
    match val {
        Value::String(s) => ExtraClaimValueRef::Str(s.as_str()),
        Value::Number(n) => {
            if let Some(u) = n.as_u64() {
                ExtraClaimValueRef::U64(u)
            } else if let Some(i) = n.as_i64() {
                ExtraClaimValueRef::I64(i)
            } else {
                ExtraClaimValueRef::F64(n.as_f64().unwrap_or(0.0))
            }
        }
        Value::Bool(b) => ExtraClaimValueRef::Bool(*b),
        Value::Null => ExtraClaimValueRef::Null,
        Value::Array(_) | Value::Object(_) => ExtraClaimValueRef::Json(val),
    }
}

/// Scans a flat unescaped extra-claims JSON payload directly into caller-owned stack slots with zero heap allocation.
///
/// When `PLAIN_ASCII` is `true`, the caller guarantees every byte in `bytes` is printable ASCII (`0x20..=0x7F`, no `'\\'`),
/// bypassing per-string UTF-8 and escape checks via SWAR quote scanning.
///
/// # Arguments
///
/// - `&'a [u8]` - Decoded JSON payload bytes.
/// - `&mut [MaybeUninit<(&'a str, ExtraClaimValueRef<'a>)>; EXTRA_STACK_SLOTS]` - Stack buffer receiving borrowed extra entries.
///
/// # Returns
///
/// - `Option<BorrowedExtraScan<'a>>` - `(sub, iss, exp, iat, saw_aud, entry_count)` on fast-path hit, else `None`.
#[inline]
pub(crate) fn scan_extra_claims_borrowed<'a, const PLAIN_ASCII: bool>(
    bytes: &'a [u8],
    staged: &mut [MaybeUninit<(&'a str, ExtraClaimValueRef<'a>)>; EXTRA_STACK_SLOTS],
) -> Option<BorrowedExtraScan<'a>> {
    let len: usize = bytes.len();
    if len < 2 || bytes[0] != JSON_OPEN_BRACE || bytes[len - 1] != JSON_CLOSE_BRACE {
        return None;
    }
    let mut sub: Option<&'a str> = None;
    let mut iss: Option<&'a str> = None;
    let mut exp: usize = 0;
    let mut iat: usize = 0;
    let mut has_exp: bool = false;
    let mut has_iat: bool = false;
    let mut saw_aud: bool = false;
    let mut staged_len: usize = 0;
    let mut idx: usize = 1;
    if idx == len - 1 {
        return None;
    }
    if bytes.starts_with(JSON_ISS_FIRST_PREFIX)
        && let Some((i_val, iss_end)) =
            scan_json_str_mode::<PLAIN_ASCII>(bytes, JSON_ISS_FIRST_PREFIX.len())
        && bytes[iss_end..].starts_with(JSON_EXP_PREFIX)
        && let Some((exp_u64, exp_end)) =
            scan_json_u64_delim(bytes, iss_end + JSON_EXP_PREFIX.len())
        && bytes[exp_end..].starts_with(JSON_IAT_PREFIX)
        && let Some((iat_u64, iat_end)) =
            scan_json_u64_delim(bytes, exp_end + JSON_IAT_PREFIX.len())
        && bytes[iat_end..].starts_with(JSON_SUB_LAST_PREFIX)
        && let Some((s_val, sub_end)) =
            scan_json_str_mode::<PLAIN_ASCII>(bytes, iat_end + JSON_SUB_LAST_PREFIX.len())
    {
        sub = Some(s_val);
        iss = Some(i_val);
        exp = usize::try_from(exp_u64).ok()?;
        iat = usize::try_from(iat_u64).ok()?;
        has_exp = true;
        has_iat = true;
        let sep: u8 = bytes[sub_end + 1];
        if sep == JSON_CLOSE_BRACE && sub_end + 2 == len {
            return Some((s_val, i_val, exp, iat, false, 0));
        }
        if sep != JSON_COMMA {
            return None;
        }
        idx = sub_end + 2;
    } else if bytes.starts_with(JSON_SUB_PREFIX)
        && let Some((s_val, sub_end)) =
            scan_json_str_mode::<PLAIN_ASCII>(bytes, JSON_SUB_PREFIX.len())
        && bytes[sub_end..].starts_with(JSON_ISS_PREFIX)
        && let Some((i_val, iss_end)) =
            scan_json_str_mode::<PLAIN_ASCII>(bytes, sub_end + JSON_ISS_PREFIX.len())
        && bytes[iss_end..].starts_with(JSON_EXP_PREFIX)
        && let Some((exp_u64, exp_end)) =
            scan_json_u64_delim(bytes, iss_end + JSON_EXP_PREFIX.len())
        && bytes[exp_end..].starts_with(JSON_IAT_PREFIX)
        && let Some((iat_u64, iat_end)) =
            scan_json_u64_delim(bytes, exp_end + JSON_IAT_PREFIX.len())
    {
        sub = Some(s_val);
        iss = Some(i_val);
        exp = usize::try_from(exp_u64).ok()?;
        iat = usize::try_from(iat_u64).ok()?;
        has_exp = true;
        has_iat = true;
        let sep: u8 = bytes[iat_end];
        if sep == JSON_CLOSE_BRACE && iat_end + 1 == len {
            return Some((s_val, i_val, exp, iat, false, 0));
        }
        if sep != JSON_COMMA {
            return None;
        }
        idx = iat_end + 1;
    } else if PLAIN_ASCII
        && let Some((s_val, i_val, e_val, iat_val, next_idx)) = try_scan_exp_first_prefix(bytes)
    {
        sub = Some(s_val);
        iss = Some(i_val);
        exp = e_val;
        iat = iat_val;
        has_exp = true;
        has_iat = true;
        let sep: u8 = bytes[next_idx];
        if sep == JSON_CLOSE_BRACE && next_idx + 1 == len {
            return Some((s_val, i_val, exp, iat, false, 0));
        }
        if sep != JSON_COMMA {
            return None;
        }
        idx = next_idx + 1;
    }
    loop {
        if bytes[idx] != JSON_QUOTE {
            return None;
        }
        let (key_str, key_end): (&'a str, usize) =
            scan_json_str_mode::<PLAIN_ASCII>(bytes, idx + 1)?;
        idx = key_end + 1;
        if bytes[idx] != JSON_COLON {
            return None;
        }
        idx += 1;
        let mut handled: bool = false;
        if key_str.len() == 3 {
            let kb: &[u8] = key_str.as_bytes();
            let k3: u32 = u32::from_le_bytes([kb[0], kb[1], kb[2], 0]);
            if k3 == CLAIM_SUB_U32 {
                if sub.is_some() || bytes[idx] != JSON_QUOTE {
                    return None;
                }
                let (s, s_end): (&'a str, usize) =
                    scan_json_str_mode::<PLAIN_ASCII>(bytes, idx + 1)?;
                sub = Some(s);
                idx = s_end + 1;
                handled = true;
            } else if k3 == CLAIM_ISS_U32 {
                if iss.is_some() || bytes[idx] != JSON_QUOTE {
                    return None;
                }
                let (s, s_end): (&'a str, usize) =
                    scan_json_str_mode::<PLAIN_ASCII>(bytes, idx + 1)?;
                iss = Some(s);
                idx = s_end + 1;
                handled = true;
            } else if k3 == CLAIM_EXP_U32 {
                if has_exp {
                    return None;
                }
                let (val, end_idx): (u64, usize) = scan_json_u64_delim(bytes, idx)?;
                exp = usize::try_from(val).ok()?;
                idx = end_idx;
                has_exp = true;
                handled = true;
            } else if k3 == CLAIM_IAT_U32 {
                if has_iat {
                    return None;
                }
                let (val, end_idx): (u64, usize) = scan_json_u64_delim(bytes, idx)?;
                iat = usize::try_from(val).ok()?;
                idx = end_idx;
                has_iat = true;
                handled = true;
            } else if k3 == CLAIM_AUD_U32 {
                saw_aud = true;
            }
        }
        if !handled {
            let vb: u8 = bytes[idx];
            let val_ref: ExtraClaimValueRef<'a> = if vb == JSON_QUOTE {
                let (s, s_end): (&'a str, usize) =
                    scan_json_str_mode::<PLAIN_ASCII>(bytes, idx + 1)?;
                idx = s_end + 1;
                ExtraClaimValueRef::Str(s)
            } else if vb.is_ascii_digit() {
                let (acc, end_idx): (u64, usize) = scan_json_u64_delim(bytes, idx)?;
                idx = end_idx;
                ExtraClaimValueRef::U64(acc)
            } else if bytes[idx..].starts_with(JSON_TRUE_BYTES) {
                idx += 4;
                ExtraClaimValueRef::Bool(true)
            } else if bytes[idx..].starts_with(JSON_FALSE_BYTES) {
                idx += 5;
                ExtraClaimValueRef::Bool(false)
            } else if bytes[idx..].starts_with(JSON_NULL_BYTES) {
                idx += 4;
                ExtraClaimValueRef::Null
            } else {
                return None;
            };
            if staged_len >= EXTRA_STACK_SLOTS {
                return None;
            }
            let _: &mut (&'a str, ExtraClaimValueRef<'a>) =
                staged[staged_len].write((key_str, val_ref));
            staged_len += 1;
        }
        let sep: u8 = bytes[idx];
        if sep == JSON_COMMA {
            idx += 1;
            continue;
        }
        if sep == JSON_CLOSE_BRACE && idx + 1 == len {
            break;
        }
        return None;
    }
    if !has_exp || !has_iat {
        return None;
    }
    Some((sub?, iss?, exp, iat, saw_aud, staged_len))
}

/// Scans a pre-validated printable-ASCII JSON string (`0x20..=0x7F`, no `'\\'`) to its closing `"` via SWAR.
///
/// # Arguments
///
/// - `&[u8]` - Pre-validated plain-ASCII JSON payload bytes.
/// - `usize` - Starting index immediately after the opening `"`.
///
/// # Returns
///
/// - `Option<(&str, usize)>` - Borrowed ASCII string slice and index of closing `"`, or `None`.
#[inline(always)]
fn scan_ascii_quote_swar(bytes: &[u8], start: usize) -> Option<(&str, usize)> {
    let mut idx: usize = start;
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    while idx + 8 <= len {
        // SAFETY: `idx + 8 <= len` guarantees 8 readable bytes at `ptr.add(idx)`.
        let word: u64 = u64::from_le(unsafe { read_unaligned(ptr.add(idx).cast::<u64>()) });
        let xor: u64 = word ^ SWAR_QUOTE;
        let has_zero: u64 = xor.wrapping_sub(SWAR_LO) & !xor & SWAR_HI;
        if has_zero != 0 {
            let pos: usize = idx + ((has_zero.trailing_zeros() as usize) >> 3);
            // SAFETY: Caller proved all bytes in `bytes` are printable ASCII (`0x20..=0x7F`).
            return Some((unsafe { from_utf8_unchecked(&bytes[start..pos]) }, pos));
        }
        idx += 8;
    }
    while idx < len {
        if unsafe { *ptr.add(idx) } == JSON_QUOTE {
            // SAFETY: Caller proved all bytes in `bytes` are printable ASCII (`0x20..=0x7F`).
            return Some((unsafe { from_utf8_unchecked(&bytes[start..idx]) }, idx));
        }
        idx += 1;
    }
    None
}

/// Compares two byte slices of length `>= 16` inline using NEON on `aarch64` and unaligned word loads elsewhere.
///
/// # Arguments
///
/// - `*const u8` - First byte pointer with at least `len` readable bytes.
/// - `*const u8` - Second byte pointer with at least `len` readable bytes.
/// - `usize` - Byte length to compare (`>= 16`).
///
/// # Returns
///
/// - `bool` - `true` iff all `len` bytes are identical.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn eq_bytes_ge16(a: *const u8, b: *const u8, len: usize) -> bool {
    unsafe {
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            let mut i: usize = 0;
            let mut acc: uint8x16_t = vdupq_n_u8(0);
            while i + 16 <= len {
                acc = vorrq_u8(acc, veorq_u8(vld1q_u8(a.add(i)), vld1q_u8(b.add(i))));
                i += 16;
            }
            let tail: usize = len - 16;
            acc = vorrq_u8(acc, veorq_u8(vld1q_u8(a.add(tail)), vld1q_u8(b.add(tail))));
            vmaxvq_u8(acc) == 0
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        {
            let mut i: usize = 0;
            let mut diff: u64 = 0;
            while i + 8 <= len {
                let wa: u64 = read_unaligned(a.add(i).cast::<u64>());
                let wb: u64 = read_unaligned(b.add(i).cast::<u64>());
                diff |= wa ^ wb;
                i += 8;
            }
            let tail: usize = len - 8;
            let wa: u64 = read_unaligned(a.add(tail).cast::<u64>());
            let wb: u64 = read_unaligned(b.add(tail).cast::<u64>());
            (diff | (wa ^ wb)) == 0
        }
    }
}

/// Scans a compact non-negative ASCII JSON integer (`bytes` guaranteed to end with `}` and start on an ASCII digit `'0'..='9'`) without wasted 8-digit SWAR probes on short integers.
///
/// # Arguments
///
/// - `&[u8]` - Full JSON payload bytes (ending with `}`).
/// - `usize` - Starting ASCII digit index (`< bytes.len()`).
///
/// # Returns
///
/// - `Option<(u64, usize)>` - Parsed integer value and delimiter index, or `None`.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
fn scan_json_u64_short(bytes: &[u8], start: usize) -> Option<(u64, usize)> {
    let ptr: *const u8 = bytes.as_ptr();
    let len: usize = bytes.len();
    let d0: u8 = unsafe { *ptr.add(start) }.wrapping_sub(ASCII_DIGIT_ZERO);
    let mut idx: usize = start + 1;
    if d0 == 0 {
        let next: u8 = unsafe { *ptr.add(idx) };
        if next == JSON_COMMA || next == JSON_CLOSE_BRACE {
            return Some((0, idx));
        }
        return None;
    }
    let mut val: u64 = u64::from(d0);
    let fast_end: usize = len.min(start + 18);
    while idx < fast_end {
        let b: u8 = unsafe { *ptr.add(idx) };
        if b == JSON_COMMA || b == JSON_CLOSE_BRACE {
            return Some((val, idx));
        }
        let d: u8 = b.wrapping_sub(ASCII_DIGIT_ZERO);
        if d > 9 {
            return None;
        }
        val = val * 10 + u64::from(d);
        idx += 1;
    }
    scan_json_u64_delim(bytes, start)
}

/// Attempts direct fixed-order scanning of `{"exp":...,"iat":...,"iss":"...","sub":"..."}` in a plain-ASCII JSON payload.
///
/// # Arguments
///
/// - `&'a [u8]` - Pre-validated plain-ASCII JSON payload bytes.
///
/// # Returns
///
/// - `Option<(&'a str, &'a str, usize, usize, usize)>` - `(sub, iss, exp, iat, next_delimiter_index)` on match.
#[cold]
#[inline(never)]
fn try_scan_exp_first_prefix<'a>(
    bytes: &'a [u8],
) -> Option<(&'a str, &'a str, usize, usize, usize)> {
    if !bytes.starts_with(JSON_EXP_FIRST_PREFIX) {
        return None;
    }
    let (exp_u64, exp_end): (u64, usize) = scan_json_u64_delim(bytes, JSON_EXP_FIRST_PREFIX.len())?;
    if !bytes[exp_end..].starts_with(JSON_IAT_PREFIX) {
        return None;
    }
    let (iat_u64, iat_end): (u64, usize) =
        scan_json_u64_delim(bytes, exp_end + JSON_IAT_PREFIX.len())?;
    if !bytes[iat_end..].starts_with(JSON_ISS_AFTER_NUM_PREFIX) {
        return None;
    }
    let (i_val, iss_end): (&'a str, usize) =
        scan_ascii_quote_swar(bytes, iat_end + JSON_ISS_AFTER_NUM_PREFIX.len())?;
    if !bytes[iss_end..].starts_with(JSON_SUB_AFTER_STR_PREFIX) {
        return None;
    }
    let (s_val, sub_end): (&'a str, usize) =
        scan_ascii_quote_swar(bytes, iss_end + JSON_SUB_AFTER_STR_PREFIX.len())?;
    Some((
        s_val,
        i_val,
        exp_u64 as usize,
        iat_u64 as usize,
        sub_end + 1,
    ))
}

/// Scans a plain-ASCII extra-claims JSON payload against a learned [`ExtraBatchSchemaCache`] standard-prefix template.
///
/// Matches the shared `{"sub":"...` prefix and `","iss":"...","exp":...,"iat":...` middle via inline SIMD/word
/// comparisons and scans trailing extra claims using SWAR quote search and branchless unaligned literal checks.
///
/// # Arguments
///
/// - `&'a [u8]` - Pre-validated plain-ASCII JSON payload bytes.
/// - `usize` - Number of leading decoded bytes guaranteed to match the batch Base64URL prefix cache (`0`, `48`, or `96`).
/// - `&ExtraBatchSchemaCache` - Valid learned batch schema cache.
/// - `&mut [MaybeUninit<(&'a str, ExtraClaimValueRef<'a>)>; EXTRA_STACK_SLOTS]` - Stack buffer receiving borrowed extra entries.
///
/// # Returns
///
/// - `Option<BorrowedExtraScan<'a>>` - `(sub, iss, exp, iat, saw_aud, entry_count)` when the prefix matches, else `None`.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) fn scan_extra_claims_with_schema<'a>(
    bytes: &'a [u8],
    prefix_dec_len: usize,
    schema: &ExtraBatchSchemaCache,
    staged: &mut [MaybeUninit<(&'a str, ExtraClaimValueRef<'a>)>; EXTRA_STACK_SLOTS],
) -> Option<BorrowedExtraScan<'a>> {
    let len: usize = bytes.len();
    let mid_len: usize = schema.mid_len;
    let ptr: *const u8 = bytes.as_ptr();
    let (sub_str, iss_str, tail_sep_pos): (&'a str, &'a str, usize) = if schema.iss_first {
        if mid_len >= len {
            return None;
        }
        let matched: bool = if prefix_dec_len >= mid_len {
            true
        } else if prefix_dec_len >= 48 {
            bytes_eq_inline(&bytes[48..mid_len], &schema.mid[48..mid_len])
        } else {
            // SAFETY: `mid_len >= 33 >= 16` and `mid_len < len` ensures both pointers have `mid_len` readable bytes.
            unsafe { eq_bytes_ge16(ptr, schema.mid.as_ptr(), mid_len) }
        };
        if !matched {
            return None;
        }
        let (s_val, sub_end): (&'a str, usize) = scan_ascii_quote_swar(bytes, mid_len)?;
        // SAFETY: Caller guarantees plain ASCII; `mid` starts with `JSON_ISS_FIRST_PREFIX` followed by `schema.iss_len` bytes.
        let i_val: &'a str = unsafe {
            from_utf8_unchecked(
                &bytes[JSON_ISS_FIRST_PREFIX.len()..JSON_ISS_FIRST_PREFIX.len() + schema.iss_len],
            )
        };
        (s_val, i_val, sub_end + 1)
    } else {
        let (s_val, sub_end): (&'a str, usize) = if prefix_dec_len >= 48 && schema.sub_ge_48 {
            let (_, end): (&'a str, usize) = scan_ascii_quote_swar(bytes, 48)?;
            // SAFETY: Caller guarantees `bytes` is plain printable ASCII and `prefix_hit` matches `JSON_SUB_PREFIX`.
            (
                unsafe { from_utf8_unchecked(&bytes[JSON_SUB_PREFIX.len()..end]) },
                end,
            )
        } else {
            if !bytes.starts_with(JSON_SUB_PREFIX) {
                return None;
            }
            scan_ascii_quote_swar(bytes, JSON_SUB_PREFIX.len())?
        };
        let mid_end: usize = sub_end + mid_len;
        // SAFETY: `mid_len >= 26 >= 16` and `mid_end < len` ensures both pointers have `mid_len` readable bytes.
        if mid_end >= len
            || !unsafe { eq_bytes_ge16(ptr.add(sub_end), schema.mid.as_ptr(), mid_len) }
        {
            return None;
        }
        let iss_start: usize = sub_end + JSON_ISS_PREFIX.len();
        // SAFETY: Caller guarantees plain ASCII; `mid` starts with `JSON_ISS_PREFIX` followed by `schema.iss_len` bytes.
        let i_val: &'a str =
            unsafe { from_utf8_unchecked(&bytes[iss_start..iss_start + schema.iss_len]) };
        (s_val, i_val, mid_end)
    };
    let first_sep: u8 = bytes[tail_sep_pos];
    if first_sep == JSON_CLOSE_BRACE && tail_sep_pos + 1 == len {
        return Some((sub_str, iss_str, schema.exp, schema.iat, false, 0));
    }
    if first_sep != JSON_COMMA {
        return None;
    }
    let mut idx: usize = tail_sep_pos + 1;
    let mut saw_aud: bool = false;
    let mut staged_len: usize = 0;
    loop {
        if bytes[idx] != JSON_QUOTE {
            return None;
        }
        let (key_str, key_end): (&'a str, usize) = scan_ascii_quote_swar(bytes, idx + 1)?;
        idx = key_end + 1;
        if bytes[idx] != JSON_COLON {
            return None;
        }
        idx += 1;
        if key_str.len() == 3 {
            let kb: &[u8] = key_str.as_bytes();
            let k3: u32 = u32::from_le_bytes([kb[0], kb[1], kb[2], 0]);
            if k3 == CLAIM_SUB_U32
                || k3 == CLAIM_ISS_U32
                || k3 == CLAIM_EXP_U32
                || k3 == CLAIM_IAT_U32
            {
                return None;
            }
            if k3 == CLAIM_AUD_U32 {
                saw_aud = true;
            }
        }
        let vb: u8 = bytes[idx];
        let val_ref: ExtraClaimValueRef<'a> = if vb == JSON_QUOTE {
            let (s, s_end): (&'a str, usize) = scan_ascii_quote_swar(bytes, idx + 1)?;
            idx = s_end + 1;
            ExtraClaimValueRef::Str(s)
        } else if vb.is_ascii_digit() {
            let (acc, end_idx): (u64, usize) = scan_json_u64_short(bytes, idx)?;
            idx = end_idx;
            ExtraClaimValueRef::U64(acc)
        } else if vb == b't'
            && idx + 4 < len
            && unsafe { u32::from_le(read_unaligned(ptr.add(idx).cast::<u32>())) } == JSON_TRUE_U32
        {
            idx += 4;
            ExtraClaimValueRef::Bool(true)
        } else if vb == b'f'
            && idx + 5 < len
            && unsafe { u32::from_le(read_unaligned(ptr.add(idx).cast::<u32>())) } == JSON_FALS_U32
            && bytes[idx + 4] == b'e'
        {
            idx += 5;
            ExtraClaimValueRef::Bool(false)
        } else if vb == b'n'
            && idx + 4 < len
            && unsafe { u32::from_le(read_unaligned(ptr.add(idx).cast::<u32>())) } == JSON_NULL_U32
        {
            idx += 4;
            ExtraClaimValueRef::Null
        } else {
            return None;
        };
        if staged_len >= EXTRA_STACK_SLOTS {
            return None;
        }
        let _: &mut (&'a str, ExtraClaimValueRef<'a>) =
            staged[staged_len].write((key_str, val_ref));
        staged_len += 1;
        let sep: u8 = bytes[idx];
        if sep == JSON_COMMA {
            idx += 1;
            continue;
        }
        if sep == JSON_CLOSE_BRACE && idx + 1 == len {
            break;
        }
        return None;
    }
    Some((
        sub_str, iss_str, schema.exp, schema.iat, saw_aud, staged_len,
    ))
}

/// Learns a reusable [`ExtraBatchSchemaCache`] standard-prefix template from the first plain-ASCII token scanned in a batch.
///
/// # Arguments
///
/// - `&[u8]` - Pre-validated plain-ASCII JSON payload bytes.
/// - `&BorrowedExtraScan<'_>` - Successfully scanned standard and extra claim metadata.
/// - `bool` - Whether standard claims (`exp`, `iss`) already passed validation with no `sub` constraint.
/// - `&mut ExtraBatchSchemaCache` - Destination schema cache populated when eligible.
#[cold]
#[inline(never)]
pub(crate) fn learn_extra_batch_schema(
    bytes: &[u8],
    scanned: &BorrowedExtraScan<'_>,
    std_claims_ok: bool,
    schema: &mut ExtraBatchSchemaCache,
) {
    let (sub, iss, exp, iat, _, _): BorrowedExtraScan<'_> = *scanned;
    if bytes.starts_with(JSON_ISS_FIRST_PREFIX) {
        let iss_end: usize = JSON_ISS_FIRST_PREFIX.len() + iss.len();
        if !bytes[iss_end..].starts_with(JSON_EXP_PREFIX) {
            return;
        }
        let mut exp_end: usize = iss_end + JSON_EXP_PREFIX.len();
        while bytes[exp_end].is_ascii_digit() {
            exp_end += 1;
        }
        if !bytes[exp_end..].starts_with(JSON_IAT_PREFIX) {
            return;
        }
        let mut iat_end: usize = exp_end + JSON_IAT_PREFIX.len();
        while bytes[iat_end].is_ascii_digit() {
            iat_end += 1;
        }
        if !bytes[iat_end..].starts_with(JSON_SUB_LAST_PREFIX) {
            return;
        }
        let mid_len: usize = iat_end + JSON_SUB_LAST_PREFIX.len();
        if mid_len > EXTRA_SCHEMA_MID_CAP {
            return;
        }
        schema.mid[..mid_len].copy_from_slice(&bytes[..mid_len]);
        schema.mid_len = mid_len;
        schema.iss_len = iss.len();
        schema.exp = exp;
        schema.iat = iat;
        schema.iss_first = true;
        schema.sub_ge_48 = mid_len >= 48;
        schema.std_claims_ok = std_claims_ok;
        schema.valid = true;
        return;
    }
    if !bytes.starts_with(JSON_SUB_PREFIX) {
        return;
    }
    let sub_end: usize = JSON_SUB_PREFIX.len() + sub.len();
    if !bytes[sub_end..].starts_with(JSON_ISS_PREFIX) {
        return;
    }
    let iss_end: usize = sub_end + JSON_ISS_PREFIX.len() + iss.len();
    if !bytes[iss_end..].starts_with(JSON_EXP_PREFIX) {
        return;
    }
    let mut exp_end: usize = iss_end + JSON_EXP_PREFIX.len();
    while bytes[exp_end].is_ascii_digit() {
        exp_end += 1;
    }
    if !bytes[exp_end..].starts_with(JSON_IAT_PREFIX) {
        return;
    }
    let mut iat_end: usize = exp_end + JSON_IAT_PREFIX.len();
    while bytes[iat_end].is_ascii_digit() {
        iat_end += 1;
    }
    let mid_len: usize = iat_end - sub_end;
    if mid_len > EXTRA_SCHEMA_MID_CAP {
        return;
    }
    schema.mid[..mid_len].copy_from_slice(&bytes[sub_end..iat_end]);
    schema.mid_len = mid_len;
    schema.iss_len = iss.len();
    schema.exp = exp;
    schema.iat = iat;
    schema.iss_first = false;
    schema.sub_ge_48 = sub_end >= 48;
    schema.std_claims_ok = std_claims_ok;
    schema.valid = true;
}

#[cfg(test)]
#[path = "../tests/b64_short/mod.rs"]
mod tests;
