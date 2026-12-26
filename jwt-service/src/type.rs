use super::*;

/// Parsed flat extra-claims payload tuple: `(sub, iss, exp, iat, saw_aud, extra)`.
pub(crate) type FastExtraClaims<'a> =
    (&'a str, &'a str, usize, usize, bool, HashMap<String, Value>);

/// Zero-allocation scanned borrowed extra-claims tuple: `(sub, iss, exp, iat, saw_aud, entry_count)`.
pub(crate) type BorrowedExtraScan<'a> = (&'a str, &'a str, usize, usize, bool, usize);

/// Preloaded AArch64 NEON Base64URL decode and plain-ASCII validation register tables.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) type NeonB64DecodeLuts = (
    (uint8x16_t, uint8x16_t, uint8x16_t),
    (uint8x16_t, int8x16_t),
);

/// Preloaded AArch64 NEON Base64URL short-tail encode register tables.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) type NeonB64EncodeLuts = (
    uint8x16_t,
    uint32x4_t,
    uint32x4_t,
    int16x8_t,
    int16x8_t,
    uint8x16x4_t,
);

/// Precomputed AArch64 ARMv8 SHA-256 round-8 prefix state `(s8_abcd, s8_efgh, w1, su0(w0, w1))`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) type Sha256W01Pre = (uint32x4_t, uint32x4_t, uint32x4_t, uint32x4_t);

/// Dummy Base64URL decode table token on non-AArch64 targets.
#[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
pub(crate) type NeonB64DecodeLuts = u8;
