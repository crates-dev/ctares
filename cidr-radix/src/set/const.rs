/// Number of first-octet radix buckets (`0..=255`).
pub(crate) const RADIX_BUCKET_COUNT: usize = 256;

/// Packed bucket sentinel indicating no CIDR ranges intersect the bucket.
pub(crate) const BUCKET_EMPTY: u64 = 0;

/// Packed bucket sentinel indicating the entire `/8` bucket is covered.
pub(crate) const BUCKET_FULL: u64 = u64::MAX;

/// Mask extracting the lower 32-bit start index from a packed bucket entry.
pub(crate) const BUCKET_LO_MASK: u64 = 0xFFFF_FFFF;

/// Bit shift for packing the upper 32-bit end index into a bucket entry.
pub(crate) const BUCKET_HI_SHIFT: u32 = 32;

/// Bit shift to extract the first octet of an IPv4 address.
pub(crate) const IPV4_FIRST_OCTET_SHIFT: u32 = 24;

/// Host-bit mask within a single IPv4 `/8` bucket.
pub(crate) const IPV4_BUCKET_HOST_MASK: u32 = 0x00FF_FFFF;

/// Bit shift to extract the first byte of an IPv6 address.
pub(crate) const IPV6_FIRST_BYTE_SHIFT: u32 = 120;

/// Host-bit mask within a single IPv6 `/8` bucket.
pub(crate) const IPV6_BUCKET_HOST_MASK: u128 = (1u128 << 120) - 1;

/// Threshold below which linear scan beats binary search inside a radix bucket.
pub(crate) const LINEAR_SCAN_THRESHOLD: usize = 4;
