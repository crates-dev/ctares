/// Leading padding sentinel for character n-grams.
pub(crate) const CHAR_PAD: char = '^';

/// Trailing padding sentinel for character n-grams.
pub(crate) const CHAR_END: char = '$';

/// Underscore character preserved inside tokens.
pub(crate) const TOKEN_US: char = '_';

/// Hyphen character preserved inside compound identifiers during grounding and text encoding.
pub(crate) const CHAR_HYPHEN: char = '-';

/// Dot character preserved inside compound identifiers such as versions and IP addresses.
pub(crate) const CHAR_DOT: char = '.';

/// Apostrophe character preserved inside English contractions.
pub(crate) const CHAR_APOSTROPHE: char = '\'';

/// Trailing possessive suffix stripped from non-negation lowercase tokens.
pub(crate) const POSSESSIVE_SUFFIX: &str = "'s";

/// Seed used when streaming FNV-1a-64 hashes for inverted text episode indexing.
pub(crate) const INDEX_HASH_SEED: u64 = 0;

/// Lowest Unicode scalar value belonging to [`CJK_CHAR_RANGES`].
pub(crate) const MIN_CJK_CODE: u32 = 0x3040;

/// Empty namespace used when encoding standalone [`EncodingMode::Category`] entries.
pub(crate) const EMPTY_NS: &str = "";

/// Domain-separation salt for raw byte n-gram hashing.
pub(crate) const SALT_BYTES: u64 = 0x4259_5445_5347_0005;

/// Domain-separation salt for scalar consistent block hashing.
pub(crate) const SALT_SCALAR: u64 = 0x5343_414C_4152_0006;

/// Domain-separation salt for atomic symbol and unigram token hashing.
pub(crate) const SALT_SYMBOL: u64 = 0x5359_4D42_4F4C_0001;

/// Domain-separation salt for negation-scoped token hashing.
pub(crate) const SALT_NEG_TOKEN: u64 = 0x4E45_4754_4F4B_0007;

/// ASCII unit separator placed between category namespace and value.
pub(crate) const CATEGORY_SEP: &str = "\x1f";

/// Medium-tier scale multiplier for multiscale scalar encoding.
pub(crate) const TIER_MED_MUL: i128 = 4;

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

/// Voting weight assigned to each deduplicated ordered adjacent bigram.
pub(crate) const WEIGHT_BIGRAM: u32 = 1;

/// Voting weight assigned to split sub-parts of compound identifiers.
pub(crate) const WEIGHT_COMPOUND_PART: u32 = 1;

/// Voting weight assigned to auxiliary CJK unigrams emitted alongside bigrams.
pub(crate) const WEIGHT_CJK_UNIGRAM: u32 = 2;

/// Voting weight assigned to tokens with 4 or more characters, CJK bigrams, or numeric/ID tokens.
pub(crate) const WEIGHT_LONG_TOKEN: u32 = 4;

/// Voting weight assigned to tokens with exactly 3 characters.
pub(crate) const WEIGHT_MED_TOKEN: u32 = 2;

/// Voting weight assigned to tokens with 1 or 2 characters.
pub(crate) const WEIGHT_SHORT_TOKEN: u32 = 1;

/// Minimum character length receiving the highest unigram vote weight.
pub(crate) const LONG_TOKEN_MIN_LEN: usize = 4;

/// Block stride reserving `k % 4 == 0` for character n-grams and `k % 4 == 1` for ordered bigrams.
pub(crate) const FEATURE_BLOCK_STRIDE: u16 = 4;

/// Block remainder modulo [`FEATURE_BLOCK_STRIDE`] reserved for ordered adjacent word bigrams.
pub(crate) const BIGRAM_BLOCK_REM: u16 = 1;

/// Number of subsequent content tokens scoped under a preceding negation marker.
pub(crate) const NEG_SCOPE_TOKENS: u8 = 4;

/// Maximum block size handled with a stack-allocated vote buffer during encoding.
pub(crate) const STACK_VOTE_BLOCK: usize = 256;

/// Minimum block count required to split scalar encoding into 3 tiers.
pub(crate) const MIN_MULTISCALE_BLOCKS: u16 = 4;

/// Golden-ratio multiplier mixing per-block indices into base hashes.
pub(crate) const BLOCK_SALT_STEP: u64 = 0x9E37_79B9_7F4A_7C15;

/// Fixed byte length of a `(block_idx: u16, bucket: i128)` scalar hash buffer.
pub(crate) const SCALAR_KEY_BYTES: usize = 18;

/// Stack byte buffer capacity for zero-allocation ASCII character n-gram hashing.
pub(crate) const ASCII_NGRAM_STACK_CAP: usize = 64;

/// Fixed 32-slot block size eligible for compact 64-byte `[u16; 32]` voting and SIMD tree-max argmax.
pub(crate) const VOTE_U16_BLOCK_SIZE_32: u16 = 32;

/// Maximum feature count per list guaranteeing `u16` vote accumulation fits signed `i16` (`5000 * 6 < 32767`).
pub(crate) const VOTE_U16_SAFE_MAX_FEATURES_32: usize = 5_000;

/// Fixed 64-slot block size eligible for compact 128-byte `[u16; 64]` voting and NEON tree-max argmax.
pub(crate) const VOTE_U16_BLOCK_SIZE: u16 = 64;

/// Maximum feature count per list guaranteeing `u16` vote accumulation cannot overflow (`8192 * 6 < 65535`).
pub(crate) const VOTE_U16_SAFE_MAX_FEATURES: usize = 8_192;

/// Bit weights collapsing 64 equal-to-max byte lanes into a single `u64` bitmask via `vpaddq_u8`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const VOTE_BIT_WEIGHTS_16: [u8; 16] =
    [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];

/// Flag in [`ASCII_CLASS_LUT`] marking bytes belonging to compound ASCII words.
pub(crate) const ASCII_WORD_BIT: u8 = 1 << 0;

/// Flag in [`ASCII_CLASS_LUT`] marking ASCII uppercase letters (`A..=Z`).
pub(crate) const ASCII_UPPER_BIT: u8 = 1 << 1;

/// Flag in [`ASCII_CLASS_LUT`] marking ASCII decimal digits (`0..=9`).
pub(crate) const ASCII_DIGIT_BIT: u8 = 1 << 2;

/// Flag in [`ASCII_CLASS_LUT`] marking compound separator bytes (`-` and `.`).
pub(crate) const ASCII_SEP_BIT: u8 = 1 << 3;

/// Flag in [`ASCII_CLASS_LUT`] marking outer word punctuation bytes (`'`, `-`, `.`).
pub(crate) const ASCII_OUTER_BIT: u8 = 1 << 4;

/// Flag in [`ASCII_CLASS_LUT`] marking ASCII bytes qualifying a token for character n-gram emission.
pub(crate) const ASCII_NGRAM_OK_BIT: u8 = 1 << 5;

/// Single-lookup 256-byte ASCII character classification table for zero-branch `scan_ascii`.
pub(crate) const ASCII_CLASS_LUT: [u8; 256] = {
    let mut lut: [u8; 256] = [0u8; 256];
    let mut b: usize = 0;
    while b < 128 {
        let ch: u8 = b as u8;
        let mut flags: u8 = 0;
        if ch.is_ascii_lowercase() {
            flags |= ASCII_WORD_BIT;
            flags |= ASCII_NGRAM_OK_BIT;
        } else if ch.is_ascii_uppercase() {
            flags |= ASCII_WORD_BIT;
            flags |= ASCII_UPPER_BIT;
            flags |= ASCII_NGRAM_OK_BIT;
        } else if ch.is_ascii_digit() {
            flags |= ASCII_WORD_BIT;
            flags |= ASCII_DIGIT_BIT;
        } else if ch == b'_' {
            flags |= ASCII_WORD_BIT;
            flags |= ASCII_NGRAM_OK_BIT;
        } else if ch == b'-' {
            flags |= ASCII_WORD_BIT;
            flags |= ASCII_SEP_BIT;
            flags |= ASCII_OUTER_BIT;
            flags |= ASCII_NGRAM_OK_BIT;
        } else if ch == b'.' {
            flags |= ASCII_WORD_BIT;
            flags |= ASCII_SEP_BIT;
            flags |= ASCII_OUTER_BIT;
        } else if ch == b'\'' {
            flags |= ASCII_WORD_BIT;
            flags |= ASCII_OUTER_BIT;
            flags |= ASCII_NGRAM_OK_BIT;
        }
        lut[b] = flags;
        b += 1;
    }
    lut
};

/// Index separating sorted ASCII English stopwords from CJK stopwords in [`STOPWORDS`].
pub(crate) const STOPWORD_ASCII_END: usize = 122;

/// Maximum byte length of any ASCII English stopword in [`STOPWORDS`].
pub(crate) const STOPWORD_ASCII_MAX_LEN: usize = 10;

/// Per-initial-letter `[start, end)` slice bounds into the ASCII prefix of [`STOPWORDS`].
pub(crate) const STOPWORD_ASCII_RANGES: [(usize, usize); 26] = [
    (0, 12),
    (12, 21),
    (21, 23),
    (23, 29),
    (29, 30),
    (30, 33),
    (0, 0),
    (33, 46),
    (46, 54),
    (54, 55),
    (0, 0),
    (0, 0),
    (55, 62),
    (62, 63),
    (63, 76),
    (0, 0),
    (0, 0),
    (0, 0),
    (76, 83),
    (83, 99),
    (99, 102),
    (102, 103),
    (103, 117),
    (0, 0),
    (117, 122),
    (0, 0),
];

/// Minimum byte length of any English negation word in [`EN_NEGATION_WORDS`].
pub(crate) const EN_NEGATION_MIN_LEN: usize = 2;

/// Maximum byte length of any English negation word in [`EN_NEGATION_WORDS`].
pub(crate) const EN_NEGATION_MAX_LEN: usize = 9;

/// Bitmask of lowercase ASCII initial letters (`a..=z`) present in [`EN_NEGATION_WORDS`].
pub(crate) const EN_NEGATION_FIRST_MASK: u32 = 0x0044_318D;

/// Sorted lowercase English and Chinese stopwords and question words (excludes `"go"` and negations).
pub(crate) const STOPWORDS: [&str; 164] = [
    "a",
    "about",
    "after",
    "all",
    "also",
    "am",
    "an",
    "and",
    "any",
    "are",
    "as",
    "at",
    "be",
    "because",
    "been",
    "before",
    "being",
    "between",
    "both",
    "but",
    "by",
    "can",
    "could",
    "did",
    "do",
    "does",
    "doing",
    "down",
    "during",
    "each",
    "for",
    "from",
    "further",
    "had",
    "has",
    "have",
    "having",
    "he",
    "her",
    "here",
    "hers",
    "herself",
    "him",
    "himself",
    "his",
    "how",
    "i",
    "if",
    "in",
    "into",
    "is",
    "it",
    "its",
    "itself",
    "just",
    "me",
    "might",
    "more",
    "most",
    "must",
    "my",
    "myself",
    "now",
    "of",
    "off",
    "on",
    "once",
    "only",
    "or",
    "other",
    "our",
    "ours",
    "ourselves",
    "out",
    "over",
    "own",
    "same",
    "shall",
    "she",
    "should",
    "so",
    "some",
    "such",
    "than",
    "that",
    "the",
    "their",
    "theirs",
    "them",
    "themselves",
    "then",
    "there",
    "these",
    "they",
    "this",
    "those",
    "through",
    "to",
    "too",
    "under",
    "until",
    "up",
    "very",
    "was",
    "we",
    "were",
    "what",
    "when",
    "where",
    "which",
    "while",
    "who",
    "whom",
    "why",
    "will",
    "with",
    "would",
    "you",
    "your",
    "yours",
    "yourself",
    "yourselves",
    "与",
    "为什么",
    "为何",
    "么",
    "也",
    "了",
    "什",
    "什么",
    "几",
    "及",
    "吗",
    "吧",
    "呀",
    "呢",
    "和",
    "哪",
    "哪个",
    "哪儿",
    "哪里",
    "啊",
    "在",
    "多少",
    "如何",
    "就",
    "怎",
    "怎么",
    "或",
    "把",
    "是",
    "有",
    "的",
    "着",
    "而",
    "被",
    "请",
    "请问",
    "谁",
    "这",
    "这个",
    "那",
    "那个",
    "都",
];

/// Sorted lowercase English negation words and contractions matched on word boundaries.
pub(crate) const EN_NEGATION_WORDS: [&str; 30] = [
    "ain't",
    "aren't",
    "can't",
    "cannot",
    "couldn't",
    "didn't",
    "doesn't",
    "don't",
    "hadn't",
    "hasn't",
    "haven't",
    "isn't",
    "mustn't",
    "needn't",
    "neither",
    "never",
    "no",
    "nobody",
    "none",
    "nor",
    "not",
    "nothing",
    "nowhere",
    "shan't",
    "shouldn't",
    "wasn't",
    "weren't",
    "without",
    "won't",
    "wouldn't",
];

/// Sorted Chinese negation characters covering single- and multi-character negation markers.
pub(crate) const ZH_NEGATION_CHARS: [char; 7] = ['不', '别', '无', '未', '没', '禁', '非'];
