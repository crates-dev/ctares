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

/// Effective overlap threshold paired with precomputed SWAR fast comparison masks.
#[cfg(target_endian = "little")]
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(any(target_arch = "aarch64", not(debug_assertions)))]
pub(crate) type QueryThrMask<'a> = (u32, &'a [u64; 6]);
