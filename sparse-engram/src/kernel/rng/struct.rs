use super::*;

/// Deterministic SplitMix64 pseudorandom number generator and 64-bit hasher.
#[derive(Clone, Copy, Data, Debug, Eq, Hash, New, PartialEq)]
pub struct SeededRng {
    /// Internal 64-bit SplitMix64 generator state.
    #[get(type(copy))]
    pub(crate) state: u64,
}
