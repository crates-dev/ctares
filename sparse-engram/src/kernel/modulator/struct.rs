use super::*;

/// Neuromodulatory tone representing novelty (ACh), surprise (NE), and reward prediction error (DA).
#[derive(Clone, Copy, Data, Debug, Eq, Hash, New, PartialEq)]
pub struct NeuromodulatorState {
    /// Acetylcholine level in basis points (`0..=10_000`), tracking novelty.
    #[get(type(copy))]
    pub(crate) ach_bps: u16,
    /// Norepinephrine level in basis points (`0..=10_000`), tracking surprise.
    #[get(type(copy))]
    pub(crate) ne_bps: u16,
    /// Dopamine reward prediction error in signed basis points (`-10_000..=10_000`).
    #[get(type(copy))]
    pub(crate) da_bps: i16,
}
