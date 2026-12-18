/// Canonical binary tag for distal dendritic segments.
pub(crate) const TAG_DISTAL: u8 = 0;

/// Canonical binary tag for apical dendritic segments.
pub(crate) const TAG_APICAL: u8 = 1;

/// Diagnostic emitted when decoding an unrecognized segment kind tag.
pub(crate) const ERR_SEGMENT_TAG: &str = "unknown dendritic segment kind tag";
