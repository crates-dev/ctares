use super::*;

/// Directed synaptic connection targeting a presynaptic cell or apical bit.
#[derive(Clone, Copy, Data, Debug, Default, Eq, Hash, New, Ord, PartialEq, PartialOrd)]
pub struct Synapse {
    /// Zero-based presynaptic cell index (distal) or SDR bit index (apical).
    #[get(type(copy))]
    pub(crate) presynaptic: u16,
    /// Quantized integer permanence in `0..=255`.
    #[get(type(copy))]
    pub(crate) permanence: u8,
}
