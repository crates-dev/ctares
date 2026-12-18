use super::*;

/// Stateless deterministic sparse block-code encoder for all Engram input modalities.
#[derive(Clone, Copy, Debug, Default, Eq, Getter, New, PartialEq)]
pub struct SdrEncoder {
    /// Target SDR and sparse block-code geometry.
    pub(crate) sdr_config: SdrConfig,
    /// Deterministic hashing and feature-extraction parameters.
    pub(crate) config: EncoderConfig,
}
