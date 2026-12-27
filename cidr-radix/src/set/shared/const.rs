/// Minimum raw IPv4 range count activating 8-bit MSD radix bucket sort in [`IpCidrSet::coalesce_v4`].
pub(crate) const V4_COALESCE_RADIX_THRESHOLD: usize = 512;

/// Minimum raw IPv6 range count activating adaptive 8-bit MSD radix bucket sort in [`IpCidrSet::coalesce_v6`].
pub(crate) const V6_COALESCE_RADIX_THRESHOLD: usize = 512;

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

/// Stride bit width (`4` bits = 16 children, 15 internal prefix slots) for `IpCidrMap` Tree-Bitmap nodes.
pub(crate) const TBM_STRIDE_BITS: u8 = 4;

/// Bitmask extracting one 4-bit Tree-Bitmap nibble (`0..=15`).
pub(crate) const TBM_NIBBLE_MASK: u128 = 0xF;

/// Direct root lookup prefix length for IPv4 `IpCidrMap` (`2^16 = 65536` entries = 512 KB flat DIR-16 root).
pub(crate) const TBM_V4_DIR_BITS: u8 = 16;

/// High-bit tag in the 128 KiB L1-resident IPv4 hot prefix table (`dir_v4_hot`) indicating cold lookup in `dir`.
pub(crate) const TBM_V4_HOT_EXT_FLAG: u16 = 0x8000;

/// Direct root lookup prefix length for IPv6 `IpCidrMap` (`2^16 = 65536` entries = 512 KB flat DIR-16 root).
pub(crate) const TBM_V6_DIR_BITS: u8 = 16;

/// Maximum IPv4 prefix bit width (`32`).
pub(crate) const TBM_V4_MAX_BITS: u8 = 32;

/// Maximum IPv6 prefix bit width (`128`).
pub(crate) const TBM_V6_MAX_BITS: u8 = 128;

/// Right shift extracting the 16-bit IPv4 direct root index from a host-order `u32`.
pub(crate) const TBM_V4_DIR_SHIFT: u32 = 16;

/// Initial nibble shift for IPv4 Tree-Bitmap traversal immediately below the flat DIR-16 root (`32 - 16 - 4`).
pub(crate) const TBM_V4_START_SHIFT: u32 = 12;

/// Right shift extracting the 16-bit IPv6 direct root index from the upper 64 bits of an IPv6 address.
pub(crate) const TBM_V6_HI_DIR_SHIFT: u32 = 48;

/// Initial nibble shift for IPv6 Tree-Bitmap traversal immediately below the flat DIR-16 root (`128 - 16 - 4`).
pub(crate) const TBM_V6_START_SHIFT: u32 = 108;

/// Tag bit on a 64-bit direct root or L2/L3 entry indicating a non-inline target (L2/L3 sub-table or `TbmNode`; sign bit for single-instruction test).
pub(crate) const TBM_DIR_EXT_FLAG: u64 = 1u64 << 63;

/// Secondary tag bit combined with `TBM_DIR_EXT_FLAG` indicating a non-subtable target (`TbmLeaf` or `TbmNode`).
pub(crate) const TBM_DIR_NODE_FLAG: u64 = 1u64 << 62;

/// Tertiary tag bit combined with `TBM_DIR_NODE_TAG` indicating a 64-byte compact 4-route side-leaf (`TbmLeaf`).
pub(crate) const TBM_DIR_LEAF_FLAG: u64 = 1u64 << 61;

/// Combined tag for a 64-bit Tree-Bitmap node entry (`bits 63..61 == 110`).
pub(crate) const TBM_DIR_NODE_TAG: u64 = TBM_DIR_EXT_FLAG | TBM_DIR_NODE_FLAG;

/// Combined tag for a 64-bit compact side-leaf entry (`bits 63..61 == 111`).
pub(crate) const TBM_DIR_LEAF_TAG: u64 = TBM_DIR_NODE_TAG | TBM_DIR_LEAF_FLAG;

/// Combined tag for a 64-bit direct IPv6 `/16 -> /32` entry (`bits 63..61 == 101`), skipping L2 `/24` indirection.
pub(crate) const TBM_DIR_L32_TAG: u64 = TBM_DIR_EXT_FLAG | TBM_DIR_LEAF_FLAG;

/// Flag on a `TBM_DIR_L32_TAG` entry selecting a flat 65536-entry `/32` table (`1`) vs a compressed single-`/24` jump (`0`).
pub(crate) const TBM_DIR_L32_FLAT_FLAG: u64 = 1u64 << 60;

/// Combined tag matching a flat 65536-entry `/32` or `/48` directory entry (`TBM_DIR_L32_TAG | TBM_DIR_L32_FLAT_FLAG`).
pub(crate) const TBM_DIR_L32_FLAT_TAG: u64 = TBM_DIR_L32_TAG | TBM_DIR_L32_FLAT_FLAG;

/// Bitmask isolating the 3-bit directory tag plus `TBM_DIR_L32_FLAT_FLAG` (`bits 63..60`).
pub(crate) const TBM_DIR_L32_FLAT_MASK: u64 = TBM_DIR_TAG_MASK | TBM_DIR_L32_FLAT_FLAG;

/// Flag on a 64-bit IPv6 `TBM_DIR_LEAF_TAG` entry indicating a single full-128-bit route stored in [`TbmLeaf`].
pub(crate) const TBM_V6_LEAF_FULL128_FLAG: u64 = 1u64 << 60;

/// Maximum `dir_v4_hot` extended-slot count (`25%` of 65536) for selecting the L1D-resident hot-tag IPv4 batch path.
pub(crate) const TBM_V4_HOT_BATCH_MAX_EXT: u32 = 16_384;

/// Bit shift of the expected `byte2` (`/24` selector) inside a compressed single-`/24` `TBM_DIR_L32_TAG` entry.
pub(crate) const TBM_DIR_L32_BYTE2_SHIFT: u32 = 52;

/// Bit shift of the 21-bit fallback route handle inside a compressed single-`/24` `TBM_DIR_L32_TAG` entry.
pub(crate) const TBM_DIR_L32_FB_SHIFT: u32 = 31;

/// 31-bit mask extracting the target 256-entry L3 table slot from a compressed single-`/24` `TBM_DIR_L32_TAG` entry.
pub(crate) const TBM_DIR_L32_L3_MASK: u64 = 0x7FFF_FFFF;

/// Number of entries in each flat IPv6 `/32` direct table (`2^16 = 65536` 32-bit entries = 256 KiB).
pub(crate) const TBM_V6_L32_ENTRIES: usize = 65_536;

/// Sign-bit tag on a 32-bit flat IPv6 `/32` table entry indicating a non-direct target (`dir_l32_ext` or [`TbmLeaf`]).
pub(crate) const TBM_L32_EXT_TAG: u32 = 1u32 << 31;

/// Secondary tag bit on a 32-bit flat IPv6 `/32` table entry selecting a compact [`TbmLeaf`] (`11`) over `dir_l32_ext` (`10`).
pub(crate) const TBM_L32_LEAF_FLAG: u32 = 1u32 << 30;

/// Combined 2-bit tag for a 32-bit flat IPv6 `/32` entry pointing to a compact [`TbmLeaf`] (`bits 31..30 == 11`).
pub(crate) const TBM_L32_LEAF_TAG: u32 = TBM_L32_EXT_TAG | TBM_L32_LEAF_FLAG;

/// 30-bit payload mask extracting a `dir_l32_ext` or [`TbmLeaf`] index from a tagged 32-bit flat IPv6 `/32` entry.
pub(crate) const TBM_L32_PAYLOAD_MASK: u32 = 0x3FFF_FFFF;

/// Sentinel 32-bit entry referenced by non-flat IPv6 batch slots to eliminate per-lane null pointer checks.
pub(crate) const TBM_L32_FALLBACK_SENTINEL: u32 = u32::MAX;

/// Right shift extracting the 19-bit IPv4 expanded directory index (`dir_v4_19`) from a host-order `u32`.
pub(crate) const TBM_V4_DIR19_SHIFT: u32 = 13;

/// Number of entries in the expanded 19-bit 32-bit IPv4 batch directory (`2^19 = 524288` entries = 2 MiB).
pub(crate) const TBM_V4_DIR19_ENTRIES: usize = 1usize << 19;

/// Sign-bit tag on a 32-bit `dir_v4_19` entry indicating an overflow `dir_v4_19_ext` index (`bit 31 == 1`).
pub(crate) const TBM_DIR19_EXT_FLAG: u32 = 1u32 << 31;

/// 31-bit payload mask extracting a `dir_v4_19_ext` index from a tagged 32-bit `dir_v4_19` entry.
pub(crate) const TBM_DIR19_PAYLOAD_MASK: u32 = 0x7FFF_FFFF;

/// Minimum `leaves_v4` side-leaf count required to lazily materialize the expanded `dir_v4_19` table.
pub(crate) const TBM_V4_DIR19_MIN_LEAVES: usize = 512;

/// Minimum L3 child tables under an IPv6 `/16` L2 table required to promote directly to a flat `/32` table.
pub(crate) const TBM_V6_L32_PROMOTE_L3_COUNT: usize = 16;

/// Bitmask isolating the 3-bit directory entry tag (`bits 63..61`).
pub(crate) const TBM_DIR_TAG_MASK: u64 = TBM_DIR_NODE_TAG | TBM_DIR_LEAF_FLAG;

/// Maximum additional prefix bits (`32`) compressed into a single 64-byte [`TbmLeaf`] side-table entry.
pub(crate) const TBM_LEAF_MAX_EXTRA_BITS: u8 = 32;

/// Maximum number of deeper routes stored inside one 64-byte [`TbmLeaf`] or 32-byte [`TbmLeafV4`] side-table entry.
pub(crate) const TBM_LEAF_MAX_ROUTES: usize = 4;

/// Bit shift of the 21-bit fallback route handle packed inside a 64-bit IPv4 `TBM_DIR_LEAF_TAG` root entry.
pub(crate) const TBM_V4_LEAF_FB_SHIFT: u32 = 32;

/// 32-bit payload mask extracting a sub-table index or Tree-Bitmap node index from a tagged 64-bit direct entry.
pub(crate) const TBM_DIR_PAYLOAD_MASK: u64 = 0xFFFF_FFFF;

/// Bit shift of the matched route handle (`val_id + 1`) inside a 64-bit inline leaf entry.
pub(crate) const TBM_INLINE_VAL_SHIFT: u32 = 21;

/// 21-bit mask extracting either `fallback_best` or `val_plus_one` from a 64-bit inline leaf entry.
pub(crate) const TBM_INLINE_VAL_MASK: u64 = 0x1F_FFFF;

/// Bit shift of the 16-bit masked sub-prefix inside a 64-bit inline leaf entry.
pub(crate) const TBM_INLINE_NET_SHIFT: u32 = 42;

/// Bit shift of the 4-bit host-bit shift (`0..=15`) inside a 64-bit inline leaf entry.
pub(crate) const TBM_INLINE_REM_SHIFT: u32 = 58;

/// Flag on a 64-bit inline leaf entry (`bit 63 == 0`) encoding a `17..=32`-bit deeper route whose low 16 sub-prefix bits are zero.
pub(crate) const TBM_INLINE_WIDE32_FLAG: u64 = 1u64 << 62;

/// Maximum additional prefix bits (`16`) compressed inline directly inside a 64-bit direct entry.
pub(crate) const TBM_INLINE_MAX_EXTRA_BITS: u8 = 16;

/// Number of entries in each 8-bit direct sub-table (`2^8 = 256` entries = 2 KiB).
pub(crate) const TBM_V6_L2_ENTRIES: usize = 256;

/// Prefix bit depth covered by an L2 `/24` sub-table (`16 + 8 = 24`) for IPv4 DIR-24-8 and IPv6 DIR-16+8.
pub(crate) const TBM_V6_L2_DEPTH: u8 = 24;

/// Prefix bit depth covered by an IPv6 L3 `/32` sub-table (`16 + 8 + 8 = 32`) in DIR-16+8+8.
pub(crate) const TBM_V6_L3_DEPTH: u8 = 32;

/// Number of entries in each 8-bit IPv6 L4 `/48` direct sub-table (`2^8 = 256` entries = 2 KiB).
pub(crate) const TBM_V6_L48_ENTRIES: usize = 256;

/// Prefix bit depth covered by an IPv6 L4 `/48` sub-table (`32 + 8 + 8 = 48`).
pub(crate) const TBM_V6_L48_DEPTH: u8 = 48;

/// Right shift extracting the 8-bit `byte4` (`/40` selector, bits `32..40`) from the upper 64 bits of an IPv6 address.
pub(crate) const TBM_V6_L40_SHIFT: u32 = 24;

/// Right shift extracting the 8-bit `byte5` (`/48` index, bits `40..48`) from the upper 64 bits of an IPv6 address.
pub(crate) const TBM_V6_L48_SHIFT: u32 = 16;

/// Initial nibble shift for IPv6 Tree-Bitmap traversal immediately below an L4 `/48` sub-table (`128 - 48 - 4`).
pub(crate) const TBM_V6_L48_START_SHIFT: u32 = 76;

/// Right shift extracting the 8-bit IPv4 L2 index (bits `16..24`, third octet) from a host-order `u32`.
pub(crate) const TBM_V4_L2_SHIFT: u32 = 8;

/// Initial nibble shift for IPv4 Tree-Bitmap traversal immediately below an L2 `/24` sub-table (`32 - 24 - 4`).
pub(crate) const TBM_V4_L2_START_SHIFT: u32 = 4;

/// Right shift extracting the 8-bit L2 index (bits `16..24`) from the upper 64 bits of an IPv6 address.
pub(crate) const TBM_V6_L2_SHIFT: u32 = 40;

/// Right shift extracting the 8-bit IPv6 L3 index (bits `24..32`) from the upper 64 bits of an IPv6 address.
pub(crate) const TBM_V6_L3_SHIFT: u32 = 32;

/// Bitmask extracting an 8-bit direct sub-table index (`0..=255`).
pub(crate) const TBM_V6_L2_INDEX_MASK: u64 = 0xFF;

/// Initial nibble shift for IPv6 Tree-Bitmap traversal immediately below an L2 `/24` sub-table (`128 - 24 - 4`).
pub(crate) const TBM_V6_L2_START_SHIFT: u32 = 100;

/// Initial nibble shift for IPv6 Tree-Bitmap traversal immediately below an L3 `/32` sub-table (`128 - 32 - 4`).
pub(crate) const TBM_V6_L3_START_SHIFT: u32 = 92;

/// Minimum nibble children at depth 16 required to promote a dense IPv4 `/16` bucket into a compact 1 KiB L2 `/24` table (`DIR-24-8`).
pub(crate) const TBM_V4_L2_MIN_CHILDREN: u32 = 2;

/// Minimum nibble children at depth 16 or depth 24 required to promote a dense IPv6 bucket into a 256-entry direct sub-table.
pub(crate) const TBM_V6_L2_MIN_CHILDREN: u32 = 2;

/// Minimum nibble children at depth 32 required to promote a dense multi-`/40` IPv6 `/32` block into a flat 65536-entry `/48` direct table.
pub(crate) const TBM_V6_L48_FLAT_MIN_CHILDREN: u32 = 4;

/// Bit position of the highest valid bit in a 16-bit internal Tree-Bitmap word.
pub(crate) const TBM_BITMAP_TOP_BIT: u32 = 15;

/// Stage-1 software prefetch lookahead distance for batched CIDR lookups (`power of two`).
pub(crate) const BATCH_PREFETCH_AHEAD: usize = 16;

/// Number of independent Tree-Bitmap walks interleaved simultaneously in batch LPM lookups to saturate L2 MSHRs.
pub(crate) const TBM_INTERLEAVE_WIDTH: usize = 32;

/// Priority tags `[4<<29, 3<<29, 2<<29, 1<<29]` enforcing longest-prefix-first selection via NEON horizontal max.
#[cfg(target_arch = "aarch64")]
pub(crate) const TBM_LEAF_PRIO_TAGS: [u32; 4] = [4u32 << 29, 3u32 << 29, 2u32 << 29, 1u32 << 29];

/// 29-bit mask stripping the priority tag added by [`TBM_LEAF_PRIO_TAGS`].
#[cfg(target_arch = "aarch64")]
pub(crate) const TBM_LEAF_VAL_MASK: u32 = 0x1FFF_FFFF;

/// Precomputed internal-prefix ancestor bitmasks for each 4-bit nibble `0..=15` in a Tree-Bitmap node.
pub(crate) const TBM_PREFIX_MASKS: [u16; 16] = {
    let mut table: [u16; 16] = [0; 16];
    let mut n: usize = 0;
    while n < 16 {
        let m0: u16 = 1u16;
        let m1: u16 = 1u16 << (1 + (n >> 3));
        let m2: u16 = 1u16 << (3 + (n >> 2));
        let m3: u16 = 1u16 << (7 + (n >> 1));
        table[n] = (m0 | m1) | (m2 | m3);
        n += 1;
    }
    table
};
