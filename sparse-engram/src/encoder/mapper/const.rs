/// Leading padding sentinel for character n-grams.
pub(crate) const CHAR_PAD: char = '^';

/// Trailing padding sentinel for character n-grams.
pub(crate) const CHAR_END: char = '$';

/// Underscore character preserved inside tokens.
pub(crate) const TOKEN_US: char = '_';

/// Empty namespace used when encoding standalone [`EncodingMode::Category`] entries.
pub(crate) const EMPTY_NS: &str = "";

/// Domain-separation salt for raw byte n-gram hashing.
pub(crate) const SALT_BYTES: u64 = 0x4259_5445_5347_0005;

/// Domain-separation salt for scalar consistent block hashing.
pub(crate) const SALT_SCALAR: u64 = 0x5343_414C_4152_0006;

/// Domain-separation salt for atomic symbol and unigram token hashing.
pub(crate) const SALT_SYMBOL: u64 = 0x5359_4D42_4F4C_0001;

/// ASCII unit separator placed between category namespace and value.
pub(crate) const CATEGORY_SEP: &str = "\x1f";

/// Medium-tier scale multiplier for multiscale scalar encoding.
pub(crate) const TIER_MED_MUL: i128 = 4;

/// Voting weight assigned to each word bigram feature.
pub(crate) const WEIGHT_BIGRAM: u32 = 2;

/// Domain-separation salt for category `(namespace, value)` hashing.
pub(crate) const SALT_CATEGORY: u64 = 0x4341_5445_474F_0002;

/// Sliding byte n-gram window size when input length is at least 3.
pub(crate) const BYTE_NGRAM_LEN: usize = 3;

/// Character window size used to segment contiguous CJK and Kana runs into bigrams.
pub(crate) const CJK_BIGRAM_LEN: usize = 2;

/// Inclusive Unicode scalar ranges for Hiragana, Katakana, and CJK ideograph blocks.
pub(crate) const CJK_CHAR_RANGES: [(u32, u32); 6] = [
    (0x3040, 0x309F),
    (0x30A0, 0x30FF),
    (0x3400, 0x4DBF),
    (0x4E00, 0x9FFF),
    (0xF900, 0xFAFF),
    (0x0002_0000, 0x0002_A6DF),
];

/// Exact character length receiving the medium unigram vote weight.
pub(crate) const MED_TOKEN_LEN: usize = 3;

/// Domain-separation salt for padded character n-gram hashing.
pub(crate) const SALT_CHAR_NGRAM: u64 = 0x4348_4152_4E47_0004;

/// Coarse-tier scale multiplier for multiscale scalar encoding.
pub(crate) const TIER_COARSE_MUL: i128 = 16;

/// Voting weight assigned to each character n-gram feature.
pub(crate) const WEIGHT_CHAR_NGRAM: u32 = 1;

/// Voting weight assigned to tokens with 4 or more characters.
pub(crate) const WEIGHT_LONG_TOKEN: u32 = 4;

/// Voting weight assigned to tokens with exactly 3 characters.
pub(crate) const WEIGHT_MED_TOKEN: u32 = 2;

/// Voting weight assigned to tokens with 1 or 2 characters.
pub(crate) const WEIGHT_SHORT_TOKEN: u32 = 1;

/// Minimum character length receiving the highest unigram vote weight.
pub(crate) const LONG_TOKEN_MIN_LEN: usize = 4;

/// Block stride reserving `k % 4 == 0` blocks for character n-grams.
pub(crate) const CHAR_BLOCK_STRIDE: u16 = 4;

/// Minimum block count required to split scalar encoding into 3 tiers.
pub(crate) const MIN_MULTISCALE_BLOCKS: u16 = 4;

/// Golden-ratio multiplier mixing per-block indices into base hashes.
pub(crate) const BLOCK_SALT_STEP: u64 = 0x9E37_79B9_7F4A_7C15;

/// Fixed byte length of a `(block_idx: u16, bucket: i128)` scalar hash buffer.
pub(crate) const SCALAR_KEY_BYTES: usize = 18;
