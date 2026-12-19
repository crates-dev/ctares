/// Full-scale basis-point denominator (`100.00%`) as `u64`.
pub(crate) const FACADE_BPS_FULL_U64: u64 = 10_000;

/// Minimum non-zero active-bit overlap floor for sparse queries.
pub(crate) const FACADE_MIN_OVERLAP_FLOOR: u16 = 1;

/// Default canonical relation name assigned to auto-extracted key-value or copula statements.
pub(crate) const FACADE_DEFAULT_TRIPLE_RELATION: &str = "is";

/// Fallback metadata tag for neocortical semantic facts.
pub(crate) const FACADE_TAG_FACT: &str = "fact";

/// Fallback metadata tag for hippocampal text episodes.
pub(crate) const FACADE_TAG_EPISODE: &str = "episode";

/// Fallback metadata tag for hippocampal symbol episodes.
pub(crate) const FACADE_TAG_SYMBOL: &str = "symbol";

/// Fallback metadata tag for labelled hippocampal episodes.
pub(crate) const FACADE_TAG_LABELLED: &str = "labelled";

/// Whitespace-delimited English copula separator used for structured triple extraction.
pub(crate) const FACADE_TRIPLE_SEP_IS_EN: &str = " is ";

/// Equals assignment separator used for structured triple extraction.
pub(crate) const FACADE_TRIPLE_SEP_EQ: &str = "=";

/// ASCII colon separator used for structured triple extraction.
pub(crate) const FACADE_TRIPLE_SEP_COLON_ASCII: &str = ":";

/// Fullwidth CJK colon separator used for structured triple extraction.
pub(crate) const FACADE_TRIPLE_SEP_COLON_FULL: &str = "：";

/// Chinese copula separator (`是`) used for structured triple extraction.
pub(crate) const FACADE_TRIPLE_SEP_ZH_IS: &str = "是";

/// Chinese formal copula separator (`为`) used for structured triple extraction.
pub(crate) const FACADE_TRIPLE_SEP_ZH_WEI: &str = "为";

/// Double-slash URL authority prefix excluded from colon key-value splitting.
pub(crate) const FACADE_URL_SLASH_PREFIX: &str = "//";

/// Maximum Unicode scalar count allowed for an auto-extracted triple subject.
pub(crate) const FACADE_MAX_SUBJECT_CHARS: usize = 48;

/// Maximum whitespace-delimited word count allowed for an auto-extracted triple subject.
pub(crate) const FACADE_MAX_SUBJECT_WORDS: usize = 4;

/// Maximum Unicode scalar count allowed for an auto-extracted triple object.
pub(crate) const FACADE_MAX_OBJECT_CHARS: usize = 96;

/// Delimiter joining multiple competing alternatives in conflict notes.
pub(crate) const FACADE_CONFLICT_JOIN_SEP: &str = "; ";

/// Generic English demonstrative pronouns ignored as auto-extracted triple subjects.
pub(crate) const FACADE_IGNORED_SUBJECTS: &[&str] = &["this", "that", "it", "there", "here"];

/// Trailing sentence punctuation stripped from auto-extracted triple endpoints.
pub(crate) const FACADE_TRIM_PUNCT: &[char] =
    &['.', '。', ',', '，', ';', '；', '!', '！', '?', '？'];
