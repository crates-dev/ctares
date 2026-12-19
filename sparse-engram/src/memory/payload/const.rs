/// Canonical binary tag for [`EpisodePayload::Raw`].
pub(crate) const TAG_RAW: u8 = 0;

/// Canonical binary tag for [`EpisodePayload::Text`].
pub(crate) const PAYLOAD_TAG_TEXT: u8 = 2;

/// Canonical binary tag for [`EpisodePayload::Scalar`].
pub(crate) const TAG_SCALAR: u8 = 4;

/// Canonical binary tag for [`EpisodePayload::Symbol`].
pub(crate) const PAYLOAD_TAG_SYMBOL: u8 = 1;

/// Canonical binary tag for [`EpisodePayload::Triple`].
pub(crate) const TAG_TRIPLE: u8 = 3;

/// Canonical binary tag for [`EpisodePayload::Labelled`].
pub(crate) const TAG_LABELLED: u8 = 5;
