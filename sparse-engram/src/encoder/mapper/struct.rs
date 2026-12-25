use super::*;

/// Stateless deterministic sparse block-code encoder for all Engram input modalities.
#[derive(Clone, Copy, Debug, Default, Eq, Getter, New, PartialEq)]
pub struct SdrEncoder {
    /// Target SDR and sparse block-code geometry.
    pub(crate) sdr_config: SdrConfig,
    /// Deterministic hashing and feature-extraction parameters.
    pub(crate) config: EncoderConfig,
}

/// Reusable scratch accumulators and streaming hash states used by [`SdrEncoder::encode_text`].
#[derive(Debug, Default, Getter, GetterMut)]
pub(crate) struct TextFeatureAcc {
    /// Pre-initialized FNV-1a-64 state for standard symbol/unigram hashing.
    #[get(pub(crate), type(copy))]
    #[get_mut(pub(crate))]
    pub(crate) sym_state: u64,
    /// Pre-initialized FNV-1a-64 state for negation-scoped token hashing.
    #[get(pub(crate), type(copy))]
    #[get_mut(pub(crate))]
    pub(crate) neg_state: u64,
    /// Pre-initialized FNV-1a-64 state for padded character n-gram hashing.
    #[get(pub(crate), type(copy))]
    #[get_mut(pub(crate))]
    pub(crate) char_state: u64,
    /// Whether character n-gram extraction is enabled for the active SDR geometry.
    #[get(pub(crate), type(copy))]
    #[get_mut(pub(crate))]
    pub(crate) use_char: bool,
    /// Sliding window length for padded character n-grams (`>= 1`).
    #[get(pub(crate), type(copy))]
    #[get_mut(pub(crate))]
    pub(crate) ngram_len: usize,
    /// Remaining number of subsequent content tokens scoped under negation.
    #[get(pub(crate), type(copy))]
    #[get_mut(pub(crate))]
    pub(crate) neg_window: u8,
    /// Reusable lowercase word scratch buffer.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) word_buf: String,
    /// Reusable contiguous CJK/Kana character run buffer.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) cjk_run: Vec<char>,
    /// Reusable padded character buffer for n-gram windowing.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) padded: Vec<char>,
    /// Weighted `(hash, weight)` unigram votes for content tokens.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) content_votes: Vec<(u64, u32)>,
    /// Weighted `(hash, weight)` fallback votes for stopwords and negation markers.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) fallback_votes: Vec<(u64, u32)>,
    /// Ordered content-token hashes for adjacent bigram generation.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) content_seq: Vec<u64>,
    /// Ordered fallback-token hashes for adjacent bigram generation.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) fallback_seq: Vec<u64>,
    /// Accumulated character n-gram hashes.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) ngram_hashes: Vec<u64>,
    /// Reusable deduplicated ordered adjacent bigram hashes.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) bigram_hashes: Vec<u64>,
}
