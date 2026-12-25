use super::*;

/// Inline 256-entry `/8` IPv4 radix bucket directory.
pub(crate) type V4RadixBuckets = [u64; RADIX_BUCKET_COUNT];

/// Optional 256-entry `/8` IPv6 radix bucket directory.
pub(crate) type RadixBuckets = Option<Box<[u64; RADIX_BUCKET_COUNT]>>;

/// Common-prefix L2 sub-table descriptor `(prefix_val, prefix_mask, shift_and_mask, offset)`.
pub(crate) type V6SubTableMeta = (u128, u128, u32, u32);

/// Compiled IPv4 radix index pair `(l1_buckets, l2_sub_buckets)`.
pub(crate) type V4RadixIndex = (V4RadixBuckets, Vec<u64>);

/// Compiled IPv6 radix index triple `(l1_buckets, l2_sub_meta, l2_sub_buckets)`.
pub(crate) type V6RadixIndex = (RadixBuckets, Vec<V6SubTableMeta>, Vec<u64>);

/// Compiled flat single-level IPv6 fast index `(prefix_val, prefix_mask, rem_mask, shift, idx_mask, table)`.
pub(crate) type V6FastIndex = (u64, u64, u64, u32, usize, Vec<u64>);

/// Combined fast-path and general-fallback IPv6 compiled index pair.
pub(crate) type V6CompiledIndex = (V6FastIndex, V6RadixIndex);

/// Prefix-length bucket `(prefix_len, mask, sorted (network, value))` for IPv4 LPM routing.
pub(crate) type V4MapBucket<V> = (u8, u32, Vec<(u32, V)>);

/// Prefix-length bucket `(prefix_len, mask, sorted (network, value))` for IPv6 LPM routing.
pub(crate) type V6MapBucket<V> = (u8, u128, Vec<(u128, V)>);
