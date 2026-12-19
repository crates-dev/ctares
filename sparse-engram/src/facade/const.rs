/// Four-byte ASCII magic prefix identifying serialized [`TextSparseRouter`](crate::TextSparseRouter) snapshots.
pub const ROUTER_SNAPSHOT_MAGIC: [u8; 4] = *b"SERT";

/// Four-byte ASCII magic prefix identifying serialized [`GroundedMemory`](crate::GroundedMemory) envelopes.
pub const MEMORY_SNAPSHOT_MAGIC: [u8; 4] = *b"GMEN";

/// Four-byte ASCII magic prefix identifying serialized [`AliasRouter`](crate::AliasRouter) snapshots.
pub const ALIAS_SNAPSHOT_MAGIC: [u8; 4] = *b"SEAL";

/// Current canonical binary snapshot format version for facade persistence envelopes.
pub const FACADE_SNAPSHOT_VERSION: u16 = 1;

/// Full-scale basis-point denominator (`100.00%`) as `u64`.
pub(crate) const FACADE_BPS_FULL_U64: u64 = 10_000;

/// Minimum non-zero active-bit overlap floor for sparse queries.
pub(crate) const FACADE_MIN_OVERLAP_FLOOR: u16 = 1;

/// Fixed byte length of facade snapshot headers (`magic + version + flags + len + crc32`).
pub(crate) const FACADE_HEADER_LEN: usize = 16;

/// Byte offset of the 4-byte little-endian IEEE CRC32 checksum inside facade headers.
pub(crate) const FACADE_CRC_OFFSET: usize = 12;

/// Reserved header flags value for canonical facade snapshots.
pub(crate) const FACADE_SNAPSHOT_FLAGS: u16 = 0;

/// Maximum permitted string byte length decoded from a facade snapshot field (`1 MiB`).
pub(crate) const FACADE_MAX_STRING_LEN: usize = 1024 * 1024;

/// Maximum permitted entry count decoded from a facade snapshot collection.
pub(crate) const FACADE_MAX_ENTRY_COUNT: usize = 1_048_576;

/// Corruption diagnostic emitted when a router snapshot contains an empty document ID.
pub(crate) const FACADE_ERR_EMPTY_ROUTER_ID: &str = "router snapshot contains empty document id";

/// Corruption diagnostic emitted when a router snapshot contains a duplicate document ID.
pub(crate) const FACADE_ERR_DUP_ROUTER_ID: &str = "router snapshot contains duplicate document id";

/// Corruption diagnostic emitted when an alias snapshot contains an empty trigger or expansion.
pub(crate) const FACADE_ERR_EMPTY_ALIAS: &str = "alias snapshot contains empty rule field";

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
