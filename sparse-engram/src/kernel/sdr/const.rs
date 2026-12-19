/// Maximum SDR width handled on the stack during [`Sdr::bundle_blocks`].
pub(crate) const BUNDLE_STACK_WIDTH: usize = 4_096;

/// Error message returned when sparse block-code geometry parameters are invalid.
pub(crate) const ERR_INVALID_BLOCK_GEOMETRY: &str = "invalid sparse block-code geometry";
