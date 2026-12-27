/// HTTP header name for file ID in chunking operations.
pub const CHUNKIFY_FILE_ID_HEADER: &str = "x-file-id";

/// HTTP header name for chunk index in chunking operations.
pub const CHUNKIFY_CHUNK_INDEX_HEADER: &str = "x-chunk-index";

/// HTTP header name for total chunks count in chunking operations.
pub const CHUNKIFY_TOTAL_CHUNKS_HEADER: &str = "x-total-chunks";

/// HTTP header name for original file name in chunking operations.
pub const CHUNKIFY_FILE_NAME_HEADER: &str = "x-file-name";

/// Default minimum chunk size (2 KiB) for [`GearChunker`].
pub const DEFAULT_GEAR_MIN_SIZE: usize = 2048;

/// Default average target chunk size (8 KiB) for [`GearChunker`].
pub const DEFAULT_GEAR_AVG_SIZE: usize = 8192;

/// Default maximum chunk size (32 KiB) for [`GearChunker`].
pub const DEFAULT_GEAR_MAX_SIZE: usize = 32768;

/// Buffer size in bytes used by the output `BufWriter` during chunk merges.
pub(crate) const MERGE_WRITER_CAPACITY: usize = 64 * 1024;

/// Stack copy buffer size in bytes used while streaming each chunk file.
pub(crate) const MERGE_COPY_BUF_SIZE: usize = 32 * 1024;

/// Maximum per-upload in-memory cache budget (64 MiB) avoiding redundant merge reads.
pub(crate) const MAX_CACHED_MERGE_BYTES: usize = 64 * 1024 * 1024;

/// Maximum retained capacity (1 MiB) of the thread-local sequential cache buffer pool.
pub(crate) const MAX_POOLED_SEQ_CACHE_CAP: usize = 1024 * 1024;

/// Error message for a missing `X-File-Id` header.
pub(crate) const MSG_MISSING_FILE_ID_HEADER: &str = "Missing X-File-Id header";

/// Error message for an invalid `X-Chunk-Index` header.
pub(crate) const MSG_INVALID_CHUNK_INDEX_HEADER: &str = "Invalid X-Chunk-Index header";

/// Error message for a missing `X-Chunk-Index` header.
pub(crate) const MSG_MISSING_CHUNK_INDEX_HEADER: &str = "Missing X-Chunk-Index header";

/// Error message for an invalid `X-Total-Chunks` header.
pub(crate) const MSG_INVALID_TOTAL_CHUNKS_HEADER: &str = "Invalid X-Total-Chunks header";

/// Error message for a missing `X-Total-Chunks` header.
pub(crate) const MSG_MISSING_TOTAL_CHUNKS_HEADER: &str = "Missing X-Total-Chunks header";

/// Error message for a missing `X-File-Name` header.
pub(crate) const MSG_MISSING_FILE_NAME_HEADER: &str = "Missing X-File-Name header";

/// Error message for an empty chunk payload.
pub(crate) const MSG_EMPTY_CHUNK_DATA: &str = "Empty chunk data";

/// Error message for a failed file merge operation.
pub(crate) const MSG_MERGE_FAILED: &str = "Failed to complete the file merge operation";

/// Signed threshold (`-65`): bytes with `(b as i8) > -65` are UTF-8 leading bytes (not `0x80..=0xBF`).
#[cfg(any(
    all(target_arch = "aarch64", target_endian = "little"),
    target_arch = "x86_64"
))]
pub(crate) const UTF8_CONT_THRESHOLD: i8 = -65;

/// Lane bit weights packing 16 NEON byte lanes into two 8-bit masks.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const NEON_LANE_BIT_WEIGHTS: [u8; 16] =
    [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];

/// Precomputed 256×8 bit-select lookup table mapping `(byte, rank)` to the 0-based bit position (`0..8`).
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(target_endian = "little")]
pub(crate) const SELECT_BYTE_BIT_LUT: [[u8; 8]; 256] = {
    let mut lut: [[u8; 8]; 256] = [[0u8; 8]; 256];
    let mut byte_val: usize = 0;
    while byte_val < 256 {
        let mut rank: usize = 0;
        let mut bit: usize = 0;
        while bit < 8 {
            if ((byte_val >> bit) & 1) != 0 {
                lut[byte_val][rank] = bit as u8;
                rank += 1;
            }
            bit += 1;
        }
        byte_val += 1;
    }
    lut
};

/// Signed threshold (`-64`) separating UTF-8 leading bytes (`>= -64`) from continuation bytes (`< -64`).
pub(crate) const UTF8_LEAD_MIN_I8: i8 = -64;

/// 64-byte lead-byte bitmask for uniform 2-byte UTF-8 aligned at phase 0 (`0, 2, ..., 62`).
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(target_endian = "little")]
pub(crate) const UTF8_MASK_2B_P0: u64 = 0x5555_5555_5555_5555;

/// 64-byte lead-byte bitmask for uniform 2-byte UTF-8 aligned at phase 1 (`1, 3, ..., 63`).
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(target_endian = "little")]
pub(crate) const UTF8_MASK_2B_P1: u64 = 0xAAAA_AAAA_AAAA_AAAA;

/// 64-byte lead-byte bitmask for uniform 3-byte UTF-8 aligned at phase 0 (`0, 3, ..., 63`).
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(target_endian = "little")]
pub(crate) const UTF8_MASK_3B_P0: u64 = 0x9249_2492_4924_9249;

/// 64-byte lead-byte bitmask for uniform 3-byte UTF-8 aligned at phase 1 (`1, 4, ..., 61`).
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(target_endian = "little")]
pub(crate) const UTF8_MASK_3B_P1: u64 = 0x2492_4924_9249_2492;

/// 64-byte lead-byte bitmask for uniform 3-byte UTF-8 aligned at phase 2 (`2, 5, ..., 62`).
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(target_endian = "little")]
pub(crate) const UTF8_MASK_3B_P2: u64 = 0x4924_9249_2492_4924;

/// 64-byte lead-byte bitmask for uniform 4-byte UTF-8 aligned at phase 0 (`0, 4, ..., 60`).
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(target_endian = "little")]
pub(crate) const UTF8_MASK_4B_P0: u64 = 0x1111_1111_1111_1111;

/// 64-byte lead-byte bitmask for uniform 4-byte UTF-8 aligned at phase 1 (`1, 5, ..., 61`).
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(target_endian = "little")]
pub(crate) const UTF8_MASK_4B_P1: u64 = 0x2222_2222_2222_2222;

/// 64-byte lead-byte bitmask for uniform 4-byte UTF-8 aligned at phase 2 (`2, 6, ..., 62`).
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(target_endian = "little")]
pub(crate) const UTF8_MASK_4B_P2: u64 = 0x4444_4444_4444_4444;

/// 64-byte lead-byte bitmask for uniform 4-byte UTF-8 aligned at phase 3 (`3, 7, ..., 63`).
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(target_endian = "little")]
pub(crate) const UTF8_MASK_4B_P3: u64 = 0x8888_8888_8888_8888;

/// Maximum 64-byte unrolled iterations accumulated per `u8` NEON lane before horizontal reduction.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const UTF8_NEON_ACC_BATCH: usize = 255 * 64;

/// Deterministic 256-entry 64-bit SplitMix64 Gear-hash lookup table for content-defined chunking.
pub(crate) const GEAR_TABLE: [u64; 256] = {
    let mut table: [u64; 256] = [0u64; 256];
    let mut state: u64 = 0x243f_6a88_85a3_08d3;
    let mut idx: usize = 0;
    while idx < 256 {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z: u64 = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        table[idx] = z ^ (z >> 31);
        idx += 1;
    }
    table
};
