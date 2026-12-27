use super::*;

/// Parsed flat extra-claims payload tuple: `(sub, iss, exp, iat, saw_aud, extra)`.
pub(crate) type FastExtraClaims<'a> =
    (&'a str, &'a str, usize, usize, bool, HashMap<String, Value>);

/// Zero-allocation scanned borrowed extra-claims tuple: `(sub, iss, exp, iat, saw_aud, entry_count)`.
pub(crate) type BorrowedExtraScan<'a> = (&'a str, &'a str, usize, usize, bool, usize);

/// Preloaded AArch64 NEON Base64URL decode and plain-ASCII validation register tables.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) type NeonB64DecodeLuts = ((uint8x16x4_t, uint8x16_t), (uint8x16_t, int8x16_t));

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

/// Precomputed AArch64 ARMv8 SHA-256 round-4 prefix state `(s4_abcd, s4_efgh, w0)`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) type Sha256W0Pre = (uint32x4_t, uint32x4_t, uint32x4_t);

/// Prefix descriptor tuple for uniform flat HS256 batch encoding.
#[cfg(any(
    all(target_arch = "aarch64", target_endian = "little"),
    all(
        target_arch = "x86_64",
        any(target_feature = "sha", not(debug_assertions))
    )
))]
pub(crate) type FlatUniformPrefixInfo<'a> = (
    &'a [u8; BATCH_B64_PREFIX_BUF_LEN],
    &'a [u8; 2],
    usize,
    usize,
    usize,
);

/// Precomputed AArch64 ARMv8 SHA-256 round-8 prefix state `(s8_abcd, s8_efgh, w1, su0(w0, w1))`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) type Sha256W01Pre = (uint32x4_t, uint32x4_t, uint32x4_t, uint32x4_t);

/// Precomputed AArch64 ARMv8 SHA-256 round-12 prefix state `(s12_abcd, s12_efgh, w2, su0(w0, w1), su0(w1, w2))`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) type Sha256W012Pre = (uint32x4_t, uint32x4_t, uint32x4_t, uint32x4_t, uint32x4_t);

/// Precomputed x86_64 SHA-NI round-4 prefix state `(s4_abef, s4_cdgh, w0)`.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
pub(crate) type Sha256W0PreX86 = (__m128i, __m128i, __m128i);

/// Precomputed x86_64 SHA-NI round-8 prefix state `(s8_abef, s8_cdgh, w1, sha256msg1(w0, w1))`.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
pub(crate) type Sha256W01PreX86 = (__m128i, __m128i, __m128i, __m128i);

/// Dummy Base64URL decode table token on non-AArch64 targets.
#[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
pub(crate) type NeonB64DecodeLuts = u8;

/// Borrowed Base64URL decode tables, 128-byte prefix cache (`(b64, dec96, cached_blocks, stack_blocks)`), and schema cache for extra-claims batch validation.
pub(crate) type ExtraBatchB64Ctx<'a> = (
    NeonB64DecodeLuts,
    &'a mut ([u8; 128], [u8; 96], u8, u8),
    &'a mut ExtraBatchSchemaCache,
);

/// Reusable stack-local standard-claims batch prefix cache: `(valid, std_ok, prefix, prefix_len, iss_len, exp, iat, nbf)`.
pub(crate) type StdBatchPrefixCache = (bool, bool, [u8; 128], usize, usize, usize, usize, usize);

/// Borrowed Base64URL decode tables, 64-byte prefix cache, and learned standard-claims prefix cache.
pub(crate) type StdBatchB64Ctx<'a> = (
    NeonB64DecodeLuts,
    &'a mut ([u8; 64], [u8; 48], bool, bool),
    &'a mut StdBatchPrefixCache,
);

/// Pre-extracted issuer validation rule hoisted out of per-token verification loops.
pub(crate) type HoistedIss<'a> = Option<Result<&'a [u8], &'a HashSet<String>>>;
