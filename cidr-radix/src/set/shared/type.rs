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

/// Compact side-leaf route set `([(extra_len, net32, mask32, val_plus_one); 4], count)`.
pub(crate) type CompactRoutes = ([(u8, u32, u32, u32); TBM_LEAF_MAX_ROUTES], usize);

/// Single deep IPv6 route `(net_hi, net_lo, mask_hi, mask_lo, val_plus_one)` for full-128 side-leaf packing.
pub(crate) type Full128Route = (u64, u64, u64, u64, u32);

/// Read-only Tree-Bitmap arena base pointers `(nodes_ptr, pool_ptr, leaves_ptr)`.
pub(crate) type TbmArena = (*const TbmNode, *const u32, *const TbmLeaf);

/// Bundled read-only context for tagged IPv6 quad resolution `(arena, safe_ext_ptr, ext_ptr, leaves_ptr, values)`.
pub(crate) type V6BatchCtx<'a, V> = (
    TbmArena,
    *const u64,
    *const u64,
    *const TbmLeaf,
    &'a [Option<V>],
);
