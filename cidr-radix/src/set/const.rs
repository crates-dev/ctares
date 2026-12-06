/// Number of first-octet radix buckets (`0..=255`).
pub(crate) const RADIX_BUCKET_COUNT: usize = 256;

/// Packed IPv6 general-index sentinel indicating no CIDR ranges intersect the bucket.
pub(crate) const BUCKET_EMPTY: u64 = 0;

/// Packed IPv6 general-index sentinel indicating the entire bucket is covered.
pub(crate) const BUCKET_FULL: u64 = 1u64 << 61;

/// Tag bit indicating an IPv4 L1 entry points to an adaptive L2 sub-table (sign bit for single-instruction test).
pub(crate) const V4_SUBTABLE_FLAG: u64 = 1u64 << 63;

/// Tag bit indicating an IPv4 or IPv6 fast-table entry points to a range slice `[lo..hi)`.
pub(crate) const BUCKET_SLICE_FLAG: u64 = 1u64 << 62;

/// Tag bit indicating a general IPv6 `/8` bucket points to an adaptive L2 sub-table.
pub(crate) const BUCKET_SUBTABLE_FLAG: u64 = 1u64 << 62;

/// Unified branchless IPv4 leaf sentinel for an empty bucket (`lo = 0x0100_0000`, `span = 0`).
pub(crate) const V4_LEAF_EMPTY: u64 = 0x0100_0000;

/// Unified branchless IPv4 leaf sentinel for a full bucket (`lo = 0`, `span = 0x00FF_FFFF`).
pub(crate) const V4_LEAF_FULL: u64 = 0x00FF_FFFFu64 << 25;

/// Mask extracting the 25-bit leaf lower bound from a unified IPv4 leaf word.
pub(crate) const V4_LEAF_LO_MASK: u32 = 0x01FF_FFFF;

/// Bit shift for the 24-bit leaf span field inside a unified IPv4 leaf word.
pub(crate) const V4_LEAF_SPAN_SHIFT: u32 = 25;

/// Mask extracting the 24-bit leaf span from a unified IPv4 leaf word.
pub(crate) const V4_LEAF_SPAN_MASK: u32 = 0x00FF_FFFF;

/// Mask extracting the 31-bit lower index from a `BUCKET_SLICE_FLAG` entry.
pub(crate) const SLICE_LO_MASK: u64 = 0x7FFF_FFFF;

/// Bit shift for the 31-bit upper index inside a `BUCKET_SLICE_FLAG` entry.
pub(crate) const SLICE_HI_SHIFT: u32 = 31;

/// Mask extracting the lower 32-bit start index or sub-table offset from a packed bucket entry.
pub(crate) const BUCKET_LO_MASK: u64 = 0xFFFF_FFFF;

/// Bit shift for packing the upper 32-bit end index into a general IPv6 slice bucket entry.
pub(crate) const BUCKET_HI_SHIFT: u32 = 32;

/// Bit shift to extract the first octet of an IPv4 address.
pub(crate) const IPV4_FIRST_OCTET_SHIFT: u32 = 24;

/// Host-bit mask within a single IPv4 `/8` bucket.
pub(crate) const IPV4_BUCKET_HOST_MASK: u32 = 0x00FF_FFFF;

/// Minimum range count inside an IPv4 `/8` bucket required to promote to an L2 `/16` sub-table.
pub(crate) const V4_SUBTABLE_MIN_RANGES: usize = 5;

/// Minimum range count inside a general IPv6 `/8` bucket required to promote to an L2 sub-table.
pub(crate) const SUBTABLE_MIN_RANGES: usize = 8;

/// Range-count threshold selecting a medium 256-entry L2 sub-table.
pub(crate) const SUBTABLE_MEDIUM_RANGES: usize = 64;

/// Range-count threshold selecting a large L2 sub-table.
pub(crate) const SUBTABLE_LARGE_RANGES: usize = 512;

/// Bit shift to extract the second octet of an IPv4 address for `/16` L2 sub-tables.
pub(crate) const IPV4_SECOND_OCTET_SHIFT: u32 = 16;

/// Mask extracting the second octet (`0..=255`) for `/16` L2 sub-tables.
pub(crate) const IPV4_SECOND_OCTET_MASK: usize = 0xFF;

/// Stride bits for a small 16-entry L2 sub-table (`2^4`).
pub(crate) const SUBTABLE_SMALL_BITS: u32 = 4;

/// Stride bits for a medium 256-entry L2 sub-table (`2^8`).
pub(crate) const SUBTABLE_MEDIUM_BITS: u32 = 8;

/// Stride bits for a large 1024-entry IPv6 L2 sub-table (`2^10`).
pub(crate) const SUBTABLE_LARGE_BITS_V6: u32 = 10;

/// Maximum varying upper-64-bit span eligible for the single-level flat IPv6 fast table (`30 + 12`).
pub(crate) const V6_FAST_MAX_VARYING_BITS: u32 = 42;

/// Maximum inline host bit width in the flat IPv6 fast table (`30` bits for `lo` and `30` bits for `span`).
pub(crate) const V6_FAST_MAX_REM_BITS: u32 = 30;

/// Maximum flat IPv6 fast-table stride bits (`2^12 = 4096` entries = 32 KB).
pub(crate) const V6_FAST_LARGE_BITS: u32 = 12;

/// Medium flat IPv6 fast-table stride bits (`2^10 = 1024` entries = 8 KB).
pub(crate) const V6_FAST_MEDIUM_BITS: u32 = 10;

/// Small flat IPv6 fast-table stride bits (`2^8 = 256` entries = 2 KB).
pub(crate) const V6_FAST_SMALL_BITS: u32 = 8;

/// Unified branchless IPv6 fast-table empty leaf sentinel (`lo = 1 << 30`, `span = 0`).
pub(crate) const V6_LEAF_EMPTY: u64 = 1u64 << 30;

/// Maximum inline 30-bit span `(1 << 30) - 1`.
pub(crate) const V6_LEAF_MAX_SPAN: u64 = (1u64 << 30) - 1;

/// Unified branchless IPv6 fast-table full leaf sentinel (`lo = 0`, `span = V6_LEAF_MAX_SPAN`).
pub(crate) const V6_LEAF_FULL: u64 = V6_LEAF_MAX_SPAN << 31;

/// Mask extracting the 31-bit lower bound from a unified IPv6 fast-table leaf word.
pub(crate) const V6_LEAF_LO_MASK: u64 = 0x7FFF_FFFF;

/// Bit shift for the 31-bit span field inside a unified IPv6 fast-table leaf word.
pub(crate) const V6_LEAF_SPAN_SHIFT: u32 = 31;

/// Mask extracting the 31-bit span from a unified IPv6 fast-table leaf word.
pub(crate) const V6_LEAF_SPAN_MASK: u64 = 0x7FFF_FFFF;

/// Bit shift to extract the first byte of an IPv6 address.
pub(crate) const IPV6_FIRST_BYTE_SHIFT: u32 = 120;

/// Host-bit mask within a single IPv6 `/8` bucket.
pub(crate) const IPV6_BUCKET_HOST_MASK: u128 = (1u128 << 120) - 1;

/// Mask extracting the 8-bit shift value from packed IPv6 sub-table metadata.
pub(crate) const IPV6_META_SHIFT_MASK: u32 = 0xFF;

/// Bit position of the sub-table index mask in packed IPv6 sub-table metadata.
pub(crate) const IPV6_META_MASK_POS: u32 = 8;

/// Threshold below which linear scan beats binary search inside a radix bucket.
pub(crate) const LINEAR_SCAN_THRESHOLD: usize = 4;
