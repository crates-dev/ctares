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

/// Packed multi-query shared-prefix group descriptor `(g_shared_off, g_shared_len, member_start, member_len)`.
#[cfg(target_endian = "little")]
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(any(target_arch = "aarch64", not(debug_assertions)))]
pub(crate) type JaccardGroupDesc = (usize, usize, usize, usize);

/// Multi-query shared-prefix group plan `(group_bits, groups, group_members, solo_pairs)`.
#[cfg(target_endian = "little")]
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(any(target_arch = "aarch64", not(debug_assertions)))]
pub(crate) type JaccardGroupPlan = (
    Vec<u16>,
    Vec<JaccardGroupDesc>,
    Vec<JaccardPairDesc>,
    Vec<JaccardPairDesc>,
);

/// Effective overlap threshold paired with precomputed SWAR fast comparison masks.
#[cfg(target_endian = "little")]
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(any(target_arch = "aarch64", not(debug_assertions)))]
pub(crate) type QueryThrMask<'a> = (u32, &'a [u64; 6]);

/// Borrowed single-query context `(fast_singles, q_flat, q_ranges)` for NEON packed32 uniform evaluation.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) type PackedSinglesCtx<'a> =
    (&'a [(usize, usize, usize)], &'a [u16], &'a [(usize, usize)]);
