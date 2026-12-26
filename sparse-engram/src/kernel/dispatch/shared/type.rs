/// Packed 2-query Jaccard pair descriptor `(slot_a, slot_b_or_max, s_start, s_len, ua_start, ua_len, ub_start, ub_len)`.
#[cfg(target_endian = "little")]
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(any(target_arch = "aarch64", not(debug_assertions)))]
pub(crate) type JaccardPairDesc = (usize, usize, usize, usize, usize, usize, usize, usize);

/// Flat shared/unique bit-plane buffer paired with all 2-query Jaccard pair descriptors.
#[cfg(target_endian = "little")]
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(any(target_arch = "aarch64", not(debug_assertions)))]
pub(crate) type JaccardPairPlan = (Vec<u16>, Vec<JaccardPairDesc>);

/// Packed 2-level sub-group descriptor `(sg_shared_off, sg_shared_len, member_start, member_len)`.
#[cfg(target_endian = "little")]
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(any(target_arch = "aarch64", not(debug_assertions)))]
pub(crate) type JaccardSubGroupDesc = (usize, usize, usize, usize);

/// Packed 2-level root shared-prefix group descriptor `(root_off, root_len, sub_start, sub_len)`.
#[cfg(target_endian = "little")]
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(any(target_arch = "aarch64", not(debug_assertions)))]
pub(crate) type JaccardGroupDesc = (usize, usize, usize, usize);

/// Multi-query 2-level shared-prefix group plan `(group_bits, groups, sub_groups, group_members, solo_pairs)`.
#[cfg(target_endian = "little")]
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(any(target_arch = "aarch64", not(debug_assertions)))]
pub(crate) type JaccardGroupPlan = (
    Vec<u16>,
    Vec<JaccardGroupDesc>,
    Vec<JaccardSubGroupDesc>,
    Vec<JaccardPairDesc>,
    Vec<JaccardPairDesc>,
);

/// Borrowed 2-level shared-prefix group context for NEON packed32 uniform evaluation.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) type NeonGroupCtx<'a> = (
    &'a [u16],
    &'a [JaccardGroupDesc],
    &'a [JaccardSubGroupDesc],
    &'a [JaccardPairDesc],
    &'a [(usize, usize)],
    &'a [[u16; 32]],
    &'a [[usize; 4]],
);

/// Borrowed 2-level shared-prefix group context for x86_64 AVX-512F and AVX2 uniform evaluation.
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
pub(crate) type X86GroupCtx<'a> = (
    &'a [u32],
    &'a [JaccardGroupDesc],
    &'a [JaccardSubGroupDesc],
    &'a [JaccardPairDesc],
    &'a [(usize, usize)],
    &'a [[u32; 32]],
    &'a [[usize; 4]],
);

/// Borrowed packed pair context `(pair_offs, pair32_bits, pair32_slots, rem_pairs)` for NEON packed32 uniform evaluation.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) type NeonPairCtx<'a> = (
    &'a [u16],
    &'a [[u16; 64]],
    &'a [(usize, usize)],
    &'a [JaccardPairDesc],
);

/// Borrowed packed pair context `(pair_offs, pair32_bits, pair32_slots, rem_pairs)` for x86_64 AVX2 and AVX-512F uniform evaluation.
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
pub(crate) type X86PairCtx<'a> = (
    &'a [u32],
    &'a [[u32; 64]],
    &'a [(usize, usize)],
    &'a [JaccardPairDesc],
);

/// Borrowed packed singles context for x86_64 AVX2 uniform evaluation.
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
pub(crate) type X86Avx2SinglesCtx<'a> = (
    &'a [[u32; 64]],
    &'a [(usize, usize)],
    &'a [(usize, usize, usize)],
    &'a [u32],
    &'a [(usize, usize)],
);

/// Packed x86_64 SoA plan combining uniform-8 subgroup quads, packed 32-bit pairs, remaining pairs, and packed 32-bit singles.
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
pub(crate) type X86PackedSoaPlan = (
    Vec<(usize, usize)>,
    Vec<[u32; 32]>,
    Vec<[usize; 4]>,
    Vec<[u32; 64]>,
    Vec<(usize, usize)>,
    Vec<JaccardPairDesc>,
    Vec<[u32; 64]>,
    Vec<(usize, usize)>,
    Vec<(usize, usize, usize)>,
);

/// Borrowed packed singles context for x86_64 AVX-512F uniform evaluation.
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
pub(crate) type X86Avx512SinglesCtx<'a> = (
    &'a [[u32; 64]],
    &'a [(usize, usize)],
    &'a [(usize, usize, usize)],
    &'a [u32],
    &'a [u16],
    &'a [(usize, usize)],
);

/// Effective overlap threshold paired with precomputed SWAR fast comparison masks.
#[cfg(target_endian = "little")]
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(any(target_arch = "aarch64", not(debug_assertions)))]
pub(crate) type QueryThrMask<'a> = (u32, &'a [u64; 6]);

/// Borrowed single-query context `(singles32_pairs, singles32_slots, rem_singles, q_flat, q_ranges)` for NEON packed32 uniform evaluation.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) type PackedSinglesCtx<'a> = (
    &'a [[u16; 64]],
    &'a [(usize, usize)],
    &'a [(usize, usize, usize)],
    &'a [u16],
    &'a [(usize, usize)],
);
