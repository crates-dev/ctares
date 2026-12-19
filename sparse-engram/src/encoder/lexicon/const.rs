/// Sentinel slot value marking an unoccupied bucket in the lexicon probe table.
pub(crate) const EMPTY_LEXICON_SLOT: u32 = u32::MAX;

/// Minimum power-of-two slot capacity allocated when the lexicon becomes non-empty.
pub(crate) const INITIAL_LEXICON_CAP: usize = 16;

/// Inverse maximum load factor (`len * LOAD_FACTOR_DEN <= table.len()`).
pub(crate) const LOAD_FACTOR_DEN: usize = 2;

/// Error message returned when a `(mode, text)` key appears more than once.
pub(crate) const ERR_DUPLICATE_LEXICON: &str = "duplicate lexicon (mode, text) entry";

/// Error message returned when lexicon entry identifiers are not contiguous `0..len`.
pub(crate) const ERR_NON_CONTIGUOUS_ID: &str = "lexicon entry ids must be contiguous";
