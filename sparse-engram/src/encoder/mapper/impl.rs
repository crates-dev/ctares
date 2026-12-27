use super::*;

/// Stateless deterministic encoding methods for [`SdrEncoder`].
impl SdrEncoder {
    /// Normalizes a token by keeping Unicode alphanumeric characters and `_`, lowercased.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw token slice.
    ///
    /// # Returns
    ///
    /// - `String` - Lowercased normalized token.
    #[must_use]
    pub fn normalize_token(token: &str) -> String {
        token
            .chars()
            .filter(|ch: &char| ch.is_alphanumeric() || *ch == TOKEN_US)
            .collect::<String>()
            .to_lowercase()
    }

    /// Returns `true` when `ch` is a CJK ideograph, Hiragana, or Katakana character.
    ///
    /// # Arguments
    ///
    /// - `char` - Unicode scalar value to classify.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether `ch` belongs to a supported CJK or Kana Unicode block.
    #[inline(always)]
    #[must_use]
    pub(crate) fn is_cjk_char(ch: char) -> bool {
        let code: u32 = u32::from(ch);
        if code < MIN_CJK_CODE {
            return false;
        }
        for (start, end) in CJK_CHAR_RANGES {
            if (start..=end).contains(&code) {
                return true;
            }
        }
        false
    }

    /// Splits text into lowercased non-CJK word tokens and overlapping CJK/Kana bigrams.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input UTF-8 text.
    ///
    /// # Returns
    ///
    /// - `Vec<String>` - Non-empty normalized tokens in order of appearance.
    #[must_use]
    pub fn tokenize(text: &str) -> Vec<String> {
        if text.is_ascii() {
            let bytes: &[u8] = text.as_bytes();
            let len: usize = bytes.len();
            let mut tokens: Vec<String> = Vec::with_capacity((len >> 3) + 4);
            let mut idx: usize = 0;
            while idx < len {
                let mut flags: u8 = ASCII_CLASS_LUT[usize::from(bytes[idx])];
                if (flags & (ASCII_WORD_BIT | ASCII_OUTER_BIT)) != ASCII_WORD_BIT {
                    idx += 1;
                    continue;
                }
                let start: usize = idx;
                idx += 1;
                while idx < len {
                    let f: u8 = ASCII_CLASS_LUT[usize::from(bytes[idx])];
                    if (f & (ASCII_WORD_BIT | ASCII_OUTER_BIT)) != ASCII_WORD_BIT {
                        break;
                    }
                    flags |= f;
                    idx += 1;
                }
                if (flags & ASCII_UPPER_BIT) == 0 {
                    tokens.push(text[start..idx].to_owned());
                } else {
                    let word_len: usize = idx - start;
                    let mut lower: Vec<u8> = Vec::with_capacity(word_len);
                    let mut k: usize = start;
                    while k < idx {
                        lower.push(bytes[k].to_ascii_lowercase());
                        k += 1;
                    }
                    // SAFETY: Every byte in `bytes[start..idx]` is ASCII, so lowercasing stays valid UTF-8.
                    tokens.push(unsafe { String::from_utf8_unchecked(lower) });
                }
            }
            return tokens;
        }
        let mut tokens: Vec<String> = Vec::new();
        let mut cjk_run: Vec<char> = Vec::new();
        let mut word_run: String = String::new();
        for ch in text.chars() {
            if Self::is_cjk_char(ch) {
                Self::flush_word_run(&mut word_run, &mut tokens);
                cjk_run.push(ch);
            } else if ch.is_alphanumeric() || ch == TOKEN_US {
                Self::flush_cjk_run(&mut cjk_run, &mut tokens);
                word_run.push(ch);
            } else {
                Self::flush_cjk_run(&mut cjk_run, &mut tokens);
                Self::flush_word_run(&mut word_run, &mut tokens);
            }
        }
        Self::flush_cjk_run(&mut cjk_run, &mut tokens);
        Self::flush_word_run(&mut word_run, &mut tokens);
        tokens
    }

    /// Returns `true` when lowercase `token` is a stopword or question word.
    ///
    /// # Arguments
    ///
    /// - `&str` - Lowercased token slice.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether `token` appears in the English/Chinese stopword table.
    #[must_use]
    pub(crate) fn is_stopword(token: &str) -> bool {
        let bytes: &[u8] = token.as_bytes();
        let first: u8 = bytes.first().copied().unwrap_or(0);
        if first < 0x80 {
            if bytes.len() > STOPWORD_ASCII_MAX_LEN || !first.is_ascii_lowercase() {
                return false;
            }
            let (start, end): (usize, usize) = STOPWORD_ASCII_RANGES[usize::from(first - b'a')];
            return start < end && STOPWORDS[start..end].binary_search(&token).is_ok();
        }
        STOPWORDS[STOPWORD_ASCII_END..]
            .binary_search(&token)
            .is_ok()
    }

    /// Returns `true` when `token` contains at least one ASCII digit.
    ///
    /// # Arguments
    ///
    /// - `&str` - Token slice to inspect.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether `token` represents a number or digit-bearing identifier.
    #[inline(always)]
    #[must_use]
    pub(crate) fn is_numeric_or_id(token: &str) -> bool {
        token.bytes().any(|byte: u8| byte.is_ascii_digit())
    }

    /// Returns `true` when `text` contains an English negation word/contraction or Chinese negation marker.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw UTF-8 text to inspect.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether `text` carries explicit negation polarity.
    #[must_use]
    pub(crate) fn text_has_negation(text: &str) -> bool {
        if text.is_ascii() {
            let bytes: &[u8] = text.as_bytes();
            let len: usize = bytes.len();
            let mut idx: usize = 0;
            while idx < len {
                let b: u8 = bytes[idx];
                if b.is_ascii_alphanumeric() || b == b'_' || b == b'\'' {
                    let start: usize = idx;
                    idx += 1;
                    while idx < len {
                        let nb: u8 = bytes[idx];
                        if nb.is_ascii_alphanumeric() || nb == b'_' || nb == b'\'' {
                            idx += 1;
                        } else {
                            break;
                        }
                    }
                    let trimmed: &str = text[start..idx].trim_matches(CHAR_APOSTROPHE);
                    if !trimmed.is_empty() && Self::is_en_negation_raw(trimmed) {
                        return true;
                    }
                } else {
                    idx += 1;
                }
            }
            return false;
        }
        let mut word: String = String::new();
        for ch in text.chars() {
            if Self::is_zh_negation_char(ch) {
                return true;
            }
            if ch.is_alphanumeric() || ch == TOKEN_US || ch == CHAR_APOSTROPHE {
                word.push(ch);
            } else if !word.is_empty() {
                let trimmed: &str = word.trim_matches(CHAR_APOSTROPHE);
                if !trimmed.is_empty() && Self::is_en_negation_raw(trimmed) {
                    return true;
                }
                word.clear();
            }
        }
        let trimmed: &str = word.trim_matches(CHAR_APOSTROPHE);
        !trimmed.is_empty() && Self::is_en_negation_raw(trimmed)
    }

    /// Extracts ordered lowercased content terms, preserving compound IDs, contractions, and CJK bigrams/unigrams.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input UTF-8 text.
    ///
    /// # Returns
    ///
    /// - `Vec<String>` - Ordered non-stopword, non-negation content terms.
    #[must_use]
    pub(crate) fn extract_grounding_terms(text: &str) -> Vec<String> {
        let mut terms: Vec<String> = Vec::new();
        Self::for_each_grounding_term(text, |term: &str, _| {
            terms.push(term.to_string());
        });
        terms
    }

    /// Extracts deduplicated lowercased compound tokens containing `-` or `.` and an ASCII alphanumeric character.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input UTF-8 text.
    ///
    /// # Returns
    ///
    /// - `Vec<String>` - Unique compound identifiers in order of appearance.
    #[must_use]
    pub(crate) fn extract_compound_ids(text: &str) -> Vec<String> {
        if !text.bytes().any(|b: u8| b == b'-' || b == b'.') {
            return Vec::new();
        }
        let mut ids: Vec<String> = Vec::new();
        let mut word_run: String = String::new();
        for ch in text.chars() {
            if !Self::is_cjk_char(ch) && Self::is_compound_id_char(ch) {
                word_run.push(ch);
            } else {
                Self::flush_compound_id(&mut word_run, &mut ids);
            }
        }
        Self::flush_compound_id(&mut word_run, &mut ids);
        ids
    }

    /// Streams sorted deduplicated FNV-1a-64 index token hashes for `text` into `buf` without per-token `String` allocations.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input UTF-8 text.
    /// - `&mut Vec<u64>` - Reusable output buffer, cleared and populated with sorted unique hashes.
    pub(crate) fn extract_index_token_hashes_into(text: &str, buf: &mut Vec<u64>) {
        buf.clear();
        let base_state: u64 = SeededRng::hash_init_seeded(INDEX_HASH_SEED);
        Self::for_each_index_term(text, |term: &str| {
            buf.push(SeededRng::hash_finish(SeededRng::hash_update(
                base_state,
                term.as_bytes(),
            )));
        });
        buf.sort_unstable();
        buf.dedup();
    }

    /// Encodes a symbol after trimming outer whitespace and lowercasing (preserving inner spaces).
    ///
    /// # Arguments
    ///
    /// - `&str` - Symbol text to encode.
    ///
    /// # Returns
    ///
    /// - `Sdr` - Full sparse block code, or empty SDR on blank input or invalid geometry.
    #[must_use]
    pub fn encode_symbol(&self, symbol: &str) -> Sdr {
        let width: u16 = self.get_sdr_config().get_width();
        let Some((_, block_size, num_blocks)) = self.geometry() else {
            return Sdr::empty(width);
        };
        let trimmed: &str = symbol.trim();
        if trimmed.is_empty() {
            return Sdr::empty(width);
        }
        let seed_state: u64 =
            SeededRng::hash_init_seeded(self.get_config().get_seed() ^ SALT_SYMBOL);
        let base_hash: u64 =
            SeededRng::hash_finish(Self::hash_update_lowercase(seed_state, trimmed));
        Self::hash_to_full_sdr(base_hash, width, block_size, num_blocks)
    }

    /// Encodes a namespaced category `(namespace, value)` after trimming and lowercasing both.
    ///
    /// # Arguments
    ///
    /// - `&str` - Category namespace (may be empty).
    /// - `&str` - Category value.
    ///
    /// # Returns
    ///
    /// - `Sdr` - Full sparse block code, or empty SDR when both inputs are blank or geometry is invalid.
    #[must_use]
    pub fn encode_category(&self, namespace: &str, value: &str) -> Sdr {
        let width: u16 = self.get_sdr_config().get_width();
        let Some((_, block_size, num_blocks)) = self.geometry() else {
            return Sdr::empty(width);
        };
        let ns: &str = namespace.trim();
        let val: &str = value.trim();
        if ns.is_empty() && val.is_empty() {
            return Sdr::empty(width);
        }
        let mut state: u64 =
            SeededRng::hash_init_seeded(self.get_config().get_seed() ^ SALT_CATEGORY);
        state = Self::hash_update_lowercase(state, ns);
        state = SeededRng::hash_update(state, CATEGORY_SEP.as_bytes());
        state = Self::hash_update_lowercase(state, val);
        let base_hash: u64 = SeededRng::hash_finish(state);
        Self::hash_to_full_sdr(base_hash, width, block_size, num_blocks)
    }

    /// Encodes UTF-8 text via deduplicated weighted unigrams, negation scoping, dedicated bigram blocks, and char n-grams.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input text to encode.
    ///
    /// # Returns
    ///
    /// - `Sdr` - Block-voted sparse block code, or empty SDR if no tokens remain or geometry is invalid.
    #[inline(always)]
    #[must_use]
    pub fn encode_text(&self, text: &str) -> Sdr {
        let cfg: &EncoderConfig = self.get_config();
        let num_blocks: u16 = self
            .geometry()
            .map_or(0, |(_, _, blocks): (u16, u16, u16)| blocks);
        let seed: u64 = cfg.get_seed();
        let use_char: bool = cfg.get_use_char_ngrams() && num_blocks >= FEATURE_BLOCK_STRIDE;
        let ngram_len: usize = usize::from(cfg.get_char_ngram_len().max(1));
        THREAD_TEXT_ACC.with(|cell: &RefCell<TextFeatureAcc>| {
            let mut acc: RefMut<'_, TextFeatureAcc> = cell.borrow_mut();
            acc.reconfigure(seed, use_char, ngram_len);
            self.encode_text_with_acc(text, &mut acc)
        })
    }

    /// Encodes a batch of UTF-8 query strings reusing the thread-local [`TextFeatureAcc`] without per-batch heap allocations.
    ///
    /// # Arguments
    ///
    /// - `&[&str]` - Slice of UTF-8 query strings.
    ///
    /// # Returns
    ///
    /// - `Vec<Sdr>` - Encoded sparse block codes aligned with `queries`.
    #[must_use]
    pub(crate) fn encode_text_batch_with_tls(&self, queries: &[&str]) -> Vec<Sdr> {
        let cfg: &EncoderConfig = self.get_config();
        let seed: u64 = cfg.get_seed();
        let use_char: bool = cfg.get_use_char_ngrams();
        let ngram_len: usize = usize::from(cfg.get_char_ngram_len().max(1));
        THREAD_TEXT_ACC.with(|cell: &RefCell<TextFeatureAcc>| {
            let mut acc: RefMut<'_, TextFeatureAcc> = cell.borrow_mut();
            acc.reconfigure(seed, use_char, ngram_len);
            let mut out: Vec<Sdr> = Vec::with_capacity(queries.len());
            for &query in queries {
                out.push(self.encode_text_with_acc(query, &mut acc));
            }
            out
        })
    }

    /// Allocates a reusable [`TextFeatureAcc`] configured for this encoder's geometry and seed.
    ///
    /// # Returns
    ///
    /// - `TextFeatureAcc` - Scratch accumulator suitable for repeated [`Self::encode_text_with_acc`] calls.
    #[inline(always)]
    #[must_use]
    pub(crate) fn new_text_acc(&self) -> TextFeatureAcc {
        let cfg: &EncoderConfig = self.get_config();
        let num_blocks: u16 = self
            .geometry()
            .map_or(0, |(_, _, blocks): (u16, u16, u16)| blocks);
        TextFeatureAcc::with_config(
            cfg.get_seed(),
            cfg.get_use_char_ngrams() && num_blocks >= FEATURE_BLOCK_STRIDE,
            usize::from(cfg.get_char_ngram_len().max(1)),
        )
    }

    /// Encodes UTF-8 `text` reusing all heap scratch buffers inside `acc`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input text to encode.
    /// - `&mut TextFeatureAcc` - Reusable feature accumulator reset before scanning.
    ///
    /// # Returns
    ///
    /// - `Sdr` - Block-voted sparse block code, or empty SDR if no tokens remain or geometry is invalid.
    #[must_use]
    pub(crate) fn encode_text_with_acc(&self, text: &str, acc: &mut TextFeatureAcc) -> Sdr {
        let width: u16 = self.get_sdr_config().get_width();
        let Some((_, block_size, num_blocks)) = self.geometry() else {
            return Sdr::empty(width);
        };
        let use_bigrams: bool =
            self.get_config().get_use_bigrams() && num_blocks >= FEATURE_BLOCK_STRIDE;
        acc.reset();
        acc.scan(text);
        let has_content: bool = !acc.get_content_votes().is_empty();
        if !has_content && acc.get_fallback_votes().is_empty() {
            return Sdr::empty(width);
        }
        let mut unigrams: Vec<(u64, u32)> = if has_content {
            take(acc.get_mut_content_votes())
        } else {
            take(acc.get_mut_fallback_votes())
        };
        let seq: Vec<u64> = if has_content {
            take(acc.get_mut_content_seq())
        } else {
            take(acc.get_mut_fallback_seq())
        };
        Self::dedup_weighted(&mut unigrams);
        let mut ngram_hashes: Vec<u64> = take(acc.get_mut_ngram_hashes());
        Self::dedup_u64_fast(&mut ngram_hashes);
        let mut bigram_hashes: Vec<u64> = take(acc.get_mut_bigram_hashes());
        if use_bigrams && seq.len() >= 2 {
            bigram_hashes.reserve(seq.len() - 1);
            for pair in seq.windows(2) {
                if pair[0] != pair[1] {
                    bigram_hashes.push(SeededRng::mix64(
                        pair[0].wrapping_mul(BLOCK_SALT_STEP) ^ pair[1],
                    ));
                }
            }
            Self::dedup_u64_fast(&mut bigram_hashes);
        }
        let sdr: Sdr = Self::vote_text_blocks(
            width,
            block_size,
            num_blocks,
            unigrams.as_slice(),
            bigram_hashes.as_slice(),
            ngram_hashes.as_slice(),
        );
        if has_content {
            *acc.get_mut_content_votes() = unigrams;
            *acc.get_mut_content_seq() = seq;
        } else {
            *acc.get_mut_fallback_votes() = unigrams;
            *acc.get_mut_fallback_seq() = seq;
        }
        *acc.get_mut_ngram_hashes() = ngram_hashes;
        *acc.get_mut_bigram_hashes() = bigram_hashes;
        sdr
    }

    /// Encodes raw bytes via block-voted sliding 3-grams (or 1-grams when shorter than 3 bytes).
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw byte slice.
    ///
    /// # Returns
    ///
    /// - `Sdr` - Block-voted sparse block code, or empty SDR on empty input or invalid geometry.
    #[must_use]
    pub fn encode_bytes(&self, bytes: &[u8]) -> Sdr {
        let width: u16 = self.get_sdr_config().get_width();
        let Some((_, block_size, num_blocks)) = self.geometry() else {
            return Sdr::empty(width);
        };
        if bytes.is_empty() {
            return Sdr::empty(width);
        }
        let seed_state: u64 =
            SeededRng::hash_init_seeded(self.get_config().get_seed() ^ SALT_BYTES);
        let window_len: usize = if bytes.len() < BYTE_NGRAM_LEN {
            1
        } else {
            BYTE_NGRAM_LEN
        };
        let hashes: Vec<u64> = bytes
            .windows(window_len)
            .map(|window: &[u8]| SeededRng::hash_finish(SeededRng::hash_update(seed_state, window)))
            .collect();
        Self::vote_text_blocks(width, block_size, num_blocks, &[], &[], hashes.as_slice())
    }

    /// Encodes a fixed-point milli-unit scalar using exact `i128` consistent block hashing.
    ///
    /// # Arguments
    ///
    /// - `i64` - Scalar value in milli-units.
    /// - `i64` - Resolution width in milli-units; values `<= 0` fall back to config default.
    ///
    /// # Returns
    ///
    /// - `Sdr` - Full sparse block code, or empty SDR on invalid geometry.
    #[must_use]
    pub fn encode_scalar(&self, value_milli: i64, res_milli: i64) -> Sdr {
        let width: u16 = self.get_sdr_config().get_width();
        let Some((_, block_size, num_blocks)) = self.geometry() else {
            return Sdr::empty(width);
        };
        let cfg: &EncoderConfig = self.get_config();
        let effective_res: i64 = if res_milli > 0 {
            res_milli
        } else {
            cfg.get_default_scalar_resolution_milli().max(1)
        };
        let base_scale: i128 = i128::from(effective_res);
        let value: i128 = i128::from(value_milli);
        let seed_state: u64 = SeededRng::hash_init_seeded(cfg.get_seed() ^ SALT_SCALAR);
        let is_pow2: bool = block_size.is_power_of_two();
        let mask: u64 = u64::from(block_size - 1);
        let bs_u64: u64 = u64::from(block_size);
        let tiers: [(u16, u16, i128); 3] =
            if cfg.get_multiscale_scalar() && num_blocks >= MIN_MULTISCALE_BLOCKS {
                let fine: u16 = num_blocks / 2;
                let med: u16 = num_blocks / 4;
                let coarse: u16 = num_blocks - fine - med;
                [
                    (0, fine, base_scale),
                    (fine, med, base_scale * TIER_MED_MUL),
                    (fine + med, coarse, base_scale * TIER_COARSE_MUL),
                ]
            } else {
                [(0, num_blocks, base_scale), (0, 0, 1), (0, 0, 1)]
            };
        let mut bits: Vec<u16> = Vec::with_capacity(usize::from(num_blocks));
        for (start, sub_w, scale) in tiers {
            if sub_w == 0 {
                continue;
            }
            let sw: i128 = i128::from(sub_w);
            let denom: i128 = scale * sw;
            let numer: i128 = value * sw;
            let base_bucket: i128 = numer.div_euclid(denom);
            let mut rem: i128 = numer.rem_euclid(denom);
            for sub_k in 0..sub_w {
                let block_idx: u16 = start + sub_k;
                let bucket: i128 = if rem >= denom {
                    base_bucket + 1
                } else {
                    base_bucket
                };
                rem += scale;
                let mut key: [u8; SCALAR_KEY_BYTES] = [0; SCALAR_KEY_BYTES];
                key[..2].copy_from_slice(&block_idx.to_le_bytes());
                key[2..].copy_from_slice(&bucket.to_le_bytes());
                let digest: u64 = SeededRng::hash_finish(SeededRng::hash_update(seed_state, &key));
                let offset: u16 = Self::reduce_offset(digest, bs_u64, is_pow2, mask);
                bits.push(block_idx * block_size + offset);
            }
        }
        Sdr::from_sorted_unchecked(width, bits)
    }

    /// Binds a channel symbol with a permuted scalar code (`symbol(ch) ⊗ π_1(scalar)`).
    ///
    /// # Arguments
    ///
    /// - `&str` - Channel name.
    /// - `i64` - Scalar value in milli-units.
    /// - `i64` - Resolution width in milli-units (`<= 0` uses config default).
    ///
    /// # Returns
    ///
    /// - `Sdr` - Bound channel-scalar sparse block code.
    #[inline(always)]
    #[must_use]
    pub fn encode_channel_scalar(&self, channel: &str, value_milli: i64, res_milli: i64) -> Sdr {
        let block_size: u16 = self.get_sdr_config().get_block_size();
        let channel_sdr: Sdr = self.encode_symbol(channel);
        let scalar_sdr: Sdr = self.encode_scalar(value_milli, res_milli);
        channel_sdr.bind(&scalar_sdr.permute_blocks(1, block_size), block_size)
    }

    /// Binds a relational triple as `subject ⊗ π_1(relation) ⊗ π_2(object)`.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Subject SDR.
    /// - `&Sdr` - Relation SDR.
    /// - `&Sdr` - Object SDR.
    ///
    /// # Returns
    ///
    /// - `Sdr` - Role-bound triple SDR.
    #[inline(always)]
    #[must_use]
    pub fn encode_triple(&self, subject: &Sdr, relation: &Sdr, object: &Sdr) -> Sdr {
        self.encode_triple_sdrs(subject, relation, object)
    }

    /// Binds a relational triple in a single pass when all three inputs are full 1-bit-per-block SDRs.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Subject SDR.
    /// - `&Sdr` - Relation SDR.
    /// - `&Sdr` - Object SDR.
    ///
    /// # Returns
    ///
    /// - `Sdr` - Role-bound triple SDR (`subject ⊗ π_1(relation) ⊗ π_2(object)`).
    #[must_use]
    pub(crate) fn encode_triple_sdrs(&self, subject: &Sdr, relation: &Sdr, object: &Sdr) -> Sdr {
        let block_size: u16 = self.get_sdr_config().get_block_size();
        let width: u16 = subject.get_width();
        if width > 0
            && block_size > 0
            && width.is_multiple_of(block_size)
            && relation.get_width() == width
            && object.get_width() == width
        {
            let num_blocks: usize = usize::from(width / block_size);
            let s_bits: &[u16] = subject.get_bits().as_slice();
            let r_bits: &[u16] = relation.get_bits().as_slice();
            let o_bits: &[u16] = object.get_bits().as_slice();
            if s_bits.len() == num_blocks
                && r_bits.len() == num_blocks
                && o_bits.len() == num_blocks
            {
                let mut bits: Vec<u16> = Vec::with_capacity(num_blocks);
                let shift_r: usize = num_blocks - (1 % num_blocks);
                let shift_o: usize = num_blocks - (2 % num_blocks);
                let bs_u32: u32 = u32::from(block_size);
                let mut aligned: bool = true;
                for (b_idx, &sb) in s_bits.iter().enumerate() {
                    let r_idx: usize = (b_idx + shift_r) % num_blocks;
                    let o_idx: usize = (b_idx + shift_o) % num_blocks;
                    let s_base: u16 = (b_idx as u16) * block_size;
                    let r_base: u16 = (r_idx as u16) * block_size;
                    let o_base: u16 = (o_idx as u16) * block_size;
                    let rb: u16 = r_bits[r_idx];
                    let ob: u16 = o_bits[o_idx];
                    if sb < s_base
                        || sb >= s_base + block_size
                        || rb < r_base
                        || rb >= r_base + block_size
                        || ob < o_base
                        || ob >= o_base + block_size
                    {
                        aligned = false;
                        break;
                    }
                    let mut sum: u32 =
                        u32::from(sb - s_base) + u32::from(rb - r_base) + u32::from(ob - o_base);
                    while sum >= bs_u32 {
                        sum -= bs_u32;
                    }
                    bits.push(s_base + (sum as u16));
                }
                if aligned {
                    return Sdr::from_sorted_unchecked(width, bits);
                }
            }
        }
        subject
            .bind(&relation.permute_blocks(1, block_size), block_size)
            .bind(&object.permute_blocks(2, block_size), block_size)
    }

    /// Encodes an ordered sequence by bundling position-permuted items `π_i(items[i])`.
    ///
    /// # Arguments
    ///
    /// - `&[Sdr]` - Ordered slice of item SDRs.
    ///
    /// # Returns
    ///
    /// - `Sdr` - Bundled sequence SDR, or empty SDR on empty input or invalid geometry.
    #[must_use]
    pub fn encode_sequence(&self, items: &[Sdr]) -> Sdr {
        let width: u16 = self.get_sdr_config().get_width();
        let Some((_, block_size, num_blocks)) = self.geometry() else {
            return Sdr::empty(width);
        };
        if items.is_empty() {
            return Sdr::empty(width);
        }
        let cycle: usize = usize::from(num_blocks);
        let shifted: Vec<Sdr> = items
            .iter()
            .enumerate()
            .map(|(idx, item): (usize, &Sdr)| {
                let shift: i32 = (idx % cycle) as i32;
                item.permute_blocks(shift, block_size)
            })
            .collect();
        let weighted: Vec<(&Sdr, u32)> = shifted.iter().map(|sdr: &Sdr| (sdr, 1)).collect();
        Sdr::bundle_blocks(width, block_size, &weighted)
    }

    /// Encodes a [`LexiconEntry`] using its mode (`Category` uses the empty namespace `""`).
    ///
    /// # Arguments
    ///
    /// - `&LexiconEntry` - Lexicon entry to encode.
    ///
    /// # Returns
    ///
    /// - `Sdr` - Encoded sparse block code.
    #[inline(always)]
    #[must_use]
    pub fn encode_entry(&self, entry: &LexiconEntry) -> Sdr {
        match entry.get_mode() {
            EncodingMode::Symbol | EncodingMode::ScalarChannel => {
                self.encode_symbol(entry.get_text())
            }
            EncodingMode::Text => self.encode_text(entry.get_text()),
            EncodingMode::Category => self.encode_category(EMPTY_NS, entry.get_text()),
        }
    }

    /// Returns `(width, block_size, num_blocks)` when the configured SDR geometry is valid.
    ///
    /// # Returns
    ///
    /// - `Option<(u16, u16, u16)>` - Valid geometry tuple or `None`.
    #[inline(always)]
    fn geometry(&self) -> Option<(u16, u16, u16)> {
        let sdr: &SdrConfig = self.get_sdr_config();
        let width: u16 = sdr.get_width();
        let block_size: u16 = sdr.get_block_size();
        if width == 0 || block_size == 0 || !width.is_multiple_of(block_size) {
            return None;
        }
        Some((width, block_size, width / block_size))
    }

    /// Absorbs the UTF-8 lowercase form of `text` into a streaming FNV-1a-64 state without allocating.
    ///
    /// # Arguments
    ///
    /// - `u64` - Running FNV-1a-64 hash state.
    /// - `&str` - Input UTF-8 slice.
    ///
    /// # Returns
    ///
    /// - `u64` - Updated hash state identical to hashing `text.to_lowercase()`.
    #[inline(always)]
    fn hash_update_lowercase(mut state: u64, text: &str) -> u64 {
        if text.is_ascii() {
            for &byte in text.as_bytes() {
                let lowered: [u8; 1] = [byte.to_ascii_lowercase()];
                state = SeededRng::hash_update(state, &lowered);
            }
            return state;
        }
        let mut utf8_buf: [u8; 4] = [0; 4];
        for ch in text.chars() {
            for lower in ch.to_lowercase() {
                let encoded: &str = lower.encode_utf8(&mut utf8_buf);
                state = SeededRng::hash_update(state, encoded.as_bytes());
            }
        }
        state
    }

    /// Returns `true` when `ch` belongs to the Chinese negation character set.
    ///
    /// # Arguments
    ///
    /// - `char` - Unicode scalar value to test.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether `ch` is a Chinese negation marker.
    #[inline(always)]
    fn is_zh_negation_char(ch: char) -> bool {
        ZH_NEGATION_CHARS.binary_search(&ch).is_ok()
    }

    /// Returns `true` when lowercase `token` is an English negation word or contraction.
    ///
    /// # Arguments
    ///
    /// - `&str` - Lowercased token slice.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether `token` appears in `EN_NEGATION_WORDS`.
    fn is_en_negation(token: &str) -> bool {
        let bytes: &[u8] = token.as_bytes();
        if bytes.len() < EN_NEGATION_MIN_LEN || bytes.len() > EN_NEGATION_MAX_LEN {
            return false;
        }
        let first: u8 = bytes[0];
        if !first.is_ascii_lowercase() {
            return false;
        }
        if ((EN_NEGATION_FIRST_MASK >> u32::from(first - b'a')) & 1) == 0 {
            return false;
        }
        EN_NEGATION_WORDS.binary_search(&token).is_ok()
    }

    /// Returns `true` when case-insensitive `raw` matches an entry in `EN_NEGATION_WORDS`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw non-empty word slice without leading/trailing apostrophes.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether `raw` is an English negation token.
    #[inline]
    fn is_en_negation_raw(raw: &str) -> bool {
        let bytes: &[u8] = raw.as_bytes();
        let len: usize = bytes.len();
        if !(EN_NEGATION_MIN_LEN..=EN_NEGATION_MAX_LEN).contains(&len) || !bytes.is_ascii() {
            return false;
        }
        let mut buf: [u8; EN_NEGATION_MAX_LEN] = [0; EN_NEGATION_MAX_LEN];
        let mut idx: usize = 0;
        while idx < len {
            buf[idx] = bytes[idx].to_ascii_lowercase();
            idx += 1;
        }
        // SAFETY: Every byte in `buf[..len]` is valid ASCII.
        let lower: &str = unsafe { from_utf8_unchecked(&buf[..len]) };
        Self::is_en_negation(lower)
    }

    /// Returns `true` when `ch` can appear inside a grounding/encoding word including contractions and IDs.
    ///
    /// # Arguments
    ///
    /// - `char` - Non-CJK character to classify.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether `ch` stays attached to the current word run.
    #[inline(always)]
    fn is_compound_word_char(ch: char) -> bool {
        ch.is_alphanumeric()
            || ch == TOKEN_US
            || ch == CHAR_HYPHEN
            || ch == CHAR_DOT
            || ch == CHAR_APOSTROPHE
    }

    /// Returns `true` when `ch` can appear inside a compound identifier token (`-`, `.`, `_`).
    ///
    /// # Arguments
    ///
    /// - `char` - Non-CJK character to classify.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether `ch` stays attached to a compound identifier run.
    #[inline(always)]
    fn is_compound_id_char(ch: char) -> bool {
        ch.is_alphanumeric() || ch == TOKEN_US || ch == CHAR_HYPHEN || ch == CHAR_DOT
    }

    /// Returns `true` when `ch` is an outer punctuation delimiter trimmed from compound word runs.
    ///
    /// # Arguments
    ///
    /// - `char` - Boundary character to inspect.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether `ch` is `-`, `.`, or `'`.
    #[inline(always)]
    fn is_outer_word_punct(ch: char) -> bool {
        ch == CHAR_HYPHEN || ch == CHAR_DOT || ch == CHAR_APOSTROPHE
    }

    /// Returns `true` when character n-grams should be generated for `token` (skips pure digits/dots).
    ///
    /// # Arguments
    ///
    /// - `&str` - Normalized lowercase token.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether `token` contains a character other than ASCII digits and `.`.
    #[inline(always)]
    fn should_emit_char_ngrams(token: &str) -> bool {
        token
            .chars()
            .any(|ch: char| !ch.is_ascii_digit() && ch != CHAR_DOT)
    }

    /// Visits every index term for `text` (grounding terms plus split compound non-CJK parts) without deduplication.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input UTF-8 text.
    /// - `F` - Callback receiving each borrowed lowercase term slice.
    fn for_each_index_term<F>(text: &str, mut emit: F)
    where
        F: FnMut(&str),
    {
        Self::for_each_grounding_term(text, |term: &str, is_cjk: bool| {
            emit(term);
            if !is_cjk && term.contains([CHAR_HYPHEN, CHAR_DOT, CHAR_APOSTROPHE]) {
                for part in term.split([CHAR_HYPHEN, CHAR_DOT, CHAR_APOSTROPHE]) {
                    if !part.is_empty() && !Self::is_stopword(part) && !Self::is_en_negation(part) {
                        emit(part);
                    }
                }
            }
        });
    }

    /// Visits ordered non-stopword, non-negation grounding terms in `text`, stripping trailing `'s` on non-negation words.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input UTF-8 text.
    /// - `F` - Callback receiving `(term, is_cjk)` for each emitted term slice.
    pub(crate) fn for_each_grounding_term<F>(text: &str, mut emit: F)
    where
        F: FnMut(&str, bool),
    {
        if text.is_ascii() {
            let bytes: &[u8] = text.as_bytes();
            let len: usize = bytes.len();
            let mut stack_lower: [u8; ASCII_NGRAM_STACK_CAP] = [0u8; ASCII_NGRAM_STACK_CAP];
            let mut heap_lower: Vec<u8> = Vec::new();
            let mut idx: usize = 0;
            while idx < len {
                let mut flags: u8 = ASCII_CLASS_LUT[usize::from(bytes[idx])];
                if (flags & ASCII_WORD_BIT) == 0 {
                    idx += 1;
                    continue;
                }
                let start: usize = idx;
                idx += 1;
                while idx < len {
                    let f: u8 = ASCII_CLASS_LUT[usize::from(bytes[idx])];
                    if (f & ASCII_WORD_BIT) == 0 {
                        break;
                    }
                    flags |= f;
                    idx += 1;
                }
                let mut s: usize = start;
                let mut e: usize = idx;
                if (flags & ASCII_OUTER_BIT) != 0 {
                    while s < e && (ASCII_CLASS_LUT[usize::from(bytes[s])] & ASCII_OUTER_BIT) != 0 {
                        s += 1;
                    }
                    while e > s
                        && (ASCII_CLASS_LUT[usize::from(bytes[e - 1])] & ASCII_OUTER_BIT) != 0
                    {
                        e -= 1;
                    }
                }
                if s == e {
                    continue;
                }
                let trimmed_len: usize = e - s;
                let lower: &str = if (flags & ASCII_UPPER_BIT) == 0 {
                    &text[s..e]
                } else if trimmed_len <= ASCII_NGRAM_STACK_CAP {
                    let mut k: usize = 0;
                    while k < trimmed_len {
                        stack_lower[k] = bytes[s + k].to_ascii_lowercase();
                        k += 1;
                    }
                    // SAFETY: Pure ASCII bytes remain valid UTF-8 after lowercasing.
                    unsafe { from_utf8_unchecked(&stack_lower[..trimmed_len]) }
                } else {
                    heap_lower.clear();
                    heap_lower.reserve(trimmed_len);
                    let mut k: usize = s;
                    while k < e {
                        heap_lower.push(bytes[k].to_ascii_lowercase());
                        k += 1;
                    }
                    // SAFETY: Pure ASCII bytes remain valid UTF-8 after lowercasing.
                    unsafe { from_utf8_unchecked(heap_lower.as_slice()) }
                };
                if Self::is_en_negation(lower) {
                    continue;
                }
                let stem: &str = lower.strip_suffix(POSSESSIVE_SUFFIX).unwrap_or(lower);
                if !Self::is_stopword(stem) {
                    emit(stem, false);
                }
            }
            return;
        }
        let mut word_start: Option<usize> = None;
        let mut word_needs_lower: bool = false;
        let mut word_buf: String = String::new();
        let mut cjk_run: Vec<char> = Vec::new();
        let mut gram_buf: String = String::new();
        let mut utf8_buf: [u8; 4] = [0; 4];
        for (byte_idx, ch) in text.char_indices() {
            if Self::is_cjk_char(ch) {
                if let Some(start) = word_start.take() {
                    Self::flush_grounding_word(
                        &text[start..byte_idx],
                        word_needs_lower,
                        &mut word_buf,
                        &mut emit,
                    );
                }
                let single: &str = ch.encode_utf8(&mut utf8_buf);
                if Self::is_zh_negation_char(ch) || Self::is_stopword(single) {
                    Self::flush_grounding_cjk(&mut cjk_run, &mut gram_buf, &mut emit);
                } else {
                    cjk_run.push(ch);
                }
            } else if Self::is_compound_word_char(ch) {
                Self::flush_grounding_cjk(&mut cjk_run, &mut gram_buf, &mut emit);
                if word_start.is_none() {
                    word_start = Some(byte_idx);
                    word_needs_lower = false;
                }
                if !ch.is_ascii() || ch.is_ascii_uppercase() {
                    word_needs_lower = true;
                }
            } else {
                Self::flush_grounding_cjk(&mut cjk_run, &mut gram_buf, &mut emit);
                if let Some(start) = word_start.take() {
                    Self::flush_grounding_word(
                        &text[start..byte_idx],
                        word_needs_lower,
                        &mut word_buf,
                        &mut emit,
                    );
                }
            }
        }
        Self::flush_grounding_cjk(&mut cjk_run, &mut gram_buf, &mut emit);
        if let Some(start) = word_start {
            Self::flush_grounding_word(&text[start..], word_needs_lower, &mut word_buf, &mut emit);
        }
    }

    /// Emits a non-CJK grounding word when it is neither a negation nor a stopword after stripping trailing `'s`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw substring slice containing compound word characters.
    /// - `bool` - Whether `raw` contains uppercase ASCII or non-ASCII characters.
    /// - `&mut String` - Reusable lowercase conversion buffer.
    /// - `&mut F` - Callback receiving `(term, false)`.
    fn flush_grounding_word<F>(raw: &str, needs_lower: bool, word_buf: &mut String, emit: &mut F)
    where
        F: FnMut(&str, bool),
    {
        let trimmed: &str = raw.trim_matches(Self::is_outer_word_punct);
        if trimmed.is_empty() {
            return;
        }
        let lower: &str = if needs_lower {
            word_buf.clear();
            for ch in trimmed.chars() {
                for lc in ch.to_lowercase() {
                    word_buf.push(lc);
                }
            }
            word_buf.as_str()
        } else {
            trimmed
        };
        if Self::is_en_negation(lower) {
            return;
        }
        let stem: &str = lower.strip_suffix(POSSESSIVE_SUFFIX).unwrap_or(lower);
        if !Self::is_stopword(stem) {
            emit(stem, false);
        }
    }

    /// Flushes a buffered CJK run as interleaved bigrams and unigrams in source order without per-term allocation.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<char>` - Buffered CJK characters, cleared on return.
    /// - `&mut String` - Reusable bigram buffer.
    /// - `&mut F` - Callback receiving `(term, true)`.
    fn flush_grounding_cjk<F>(run: &mut Vec<char>, gram_buf: &mut String, emit: &mut F)
    where
        F: FnMut(&str, bool),
    {
        let len: usize = run.len();
        let mut single_buf: [u8; 4] = [0; 4];
        for idx in 0..len {
            if idx + 1 < len {
                gram_buf.clear();
                gram_buf.push(run[idx]);
                gram_buf.push(run[idx + 1]);
                if !Self::is_stopword(gram_buf.as_str()) {
                    emit(gram_buf.as_str(), true);
                }
            }
            emit(run[idx].encode_utf8(&mut single_buf), true);
        }
        run.clear();
    }

    /// Flushes a buffered compound identifier run into `out` if it contains `-` or `.` and an ASCII alphanumeric.
    ///
    /// # Arguments
    ///
    /// - `&mut String` - Reusable raw identifier buffer, cleared on return.
    /// - `&mut Vec<String>` - Destination deduplicated identifier list.
    fn flush_compound_id(run: &mut String, out: &mut Vec<String>) {
        if run.is_empty() {
            return;
        }
        let trimmed: &str = run.trim_matches(Self::is_outer_word_punct);
        if (trimmed.contains(CHAR_HYPHEN) || trimmed.contains(CHAR_DOT))
            && trimmed.bytes().any(|byte: u8| byte.is_ascii_alphanumeric())
        {
            let lower: String = trimmed.to_lowercase();
            if !out.contains(&lower) {
                out.push(lower);
            }
        }
        run.clear();
    }

    /// Emits a single CJK/Kana token or overlapping 2-character bigrams and clears `run`.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<char>` - Buffered contiguous CJK/Kana characters.
    /// - `&mut Vec<String>` - Destination token list.
    fn flush_cjk_run(run: &mut Vec<char>, out: &mut Vec<String>) {
        if run.len() == 1 {
            out.push(run[0].to_string());
        } else if run.len() >= CJK_BIGRAM_LEN {
            for window in run.windows(CJK_BIGRAM_LEN) {
                let gram: String = window.iter().collect();
                out.push(gram);
            }
        }
        run.clear();
    }

    /// Emits a lowercased non-CJK word token when non-empty and clears `run`.
    ///
    /// # Arguments
    ///
    /// - `&mut String` - Buffered contiguous non-CJK alphanumeric/`_` characters.
    /// - `&mut Vec<String>` - Destination token list.
    #[inline(always)]
    fn flush_word_run(run: &mut String, out: &mut Vec<String>) {
        if !run.is_empty() {
            out.push(run.to_lowercase());
            run.clear();
        }
    }

    /// Streams padded character n-grams for a pure-ASCII token directly into `out` with unrolled 3-byte FNV-1a-64 hashing.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Lowercased pure-ASCII token bytes.
    /// - `u64` - Pre-initialized character n-gram FNV-1a-64 state.
    /// - `usize` - Sliding character window length (`>= 1`).
    /// - `&mut Vec<u64>` - Destination character n-gram hash vector.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when handled on the stack fast path, `false` when caller must use the heap `padded` fallback.
    fn push_char_ngrams_ascii_fast(
        bytes: &[u8],
        char_state: u64,
        ngram_len: usize,
        out: &mut Vec<u64>,
    ) -> bool {
        let len: usize = bytes.len();
        if len < ngram_len {
            out.push(SeededRng::hash_finish(SeededRng::hash_update(
                char_state, bytes,
            )));
            return true;
        }
        if len + 2 > ASCII_NGRAM_STACK_CAP {
            return false;
        }
        let mut buf: [u8; ASCII_NGRAM_STACK_CAP] = [0; ASCII_NGRAM_STACK_CAP];
        buf[0] = CHAR_PAD as u8;
        buf[1..=len].copy_from_slice(bytes);
        buf[len + 1] = CHAR_END as u8;
        let total: usize = len + 2;
        let win_count: usize = total - ngram_len + 1;
        out.reserve(win_count);
        if ngram_len == BYTE_NGRAM_LEN {
            let base_len: usize = out.len();
            let dst: *mut u64 = unsafe { out.as_mut_ptr().add(base_len) };
            let mut idx: usize = 0;
            while idx + 2 <= win_count {
                let s0a: u64 = (char_state ^ u64::from(buf[idx])).wrapping_mul(FNV_PRIME);
                let s1a: u64 = (s0a ^ u64::from(buf[idx + 1])).wrapping_mul(FNV_PRIME);
                let s2a: u64 = (s1a ^ u64::from(buf[idx + 2])).wrapping_mul(FNV_PRIME);
                let s0b: u64 = (char_state ^ u64::from(buf[idx + 1])).wrapping_mul(FNV_PRIME);
                let s1b: u64 = (s0b ^ u64::from(buf[idx + 2])).wrapping_mul(FNV_PRIME);
                let s2b: u64 = (s1b ^ u64::from(buf[idx + 3])).wrapping_mul(FNV_PRIME);
                unsafe {
                    dst.add(idx).write(SeededRng::hash_finish(s2a));
                    dst.add(idx + 1).write(SeededRng::hash_finish(s2b));
                }
                idx += 2;
            }
            if idx < win_count {
                let s0: u64 = (char_state ^ u64::from(buf[idx])).wrapping_mul(FNV_PRIME);
                let s1: u64 = (s0 ^ u64::from(buf[idx + 1])).wrapping_mul(FNV_PRIME);
                let s2: u64 = (s1 ^ u64::from(buf[idx + 2])).wrapping_mul(FNV_PRIME);
                unsafe {
                    dst.add(idx).write(SeededRng::hash_finish(s2));
                }
            }
            unsafe {
                out.set_len(base_len + win_count);
            }
        } else {
            for idx in 0..win_count {
                out.push(SeededRng::hash_finish(SeededRng::hash_update(
                    char_state,
                    &buf[idx..idx + ngram_len],
                )));
            }
        }
        true
    }

    /// Streams padded character n-grams of `token` into `out` without allocating `String` windows.
    ///
    /// # Arguments
    ///
    /// - `&str` - Lowercased token slice.
    /// - `u64` - Pre-initialized character n-gram FNV-1a-64 state.
    /// - `usize` - Sliding character window length (`>= 1`).
    /// - `&mut Vec<char>` - Reusable scratch buffer for padded characters.
    /// - `&mut Vec<u64>` - Destination character n-gram hash vector.
    fn push_char_ngrams(
        token: &str,
        char_state: u64,
        ngram_len: usize,
        padded: &mut Vec<char>,
        out: &mut Vec<u64>,
    ) {
        let bytes: &[u8] = token.as_bytes();
        if token.is_ascii() && Self::push_char_ngrams_ascii_fast(bytes, char_state, ngram_len, out)
        {
            return;
        }
        padded.clear();
        padded.push(CHAR_PAD);
        padded.extend(token.chars());
        let char_count: usize = padded.len() - 1;
        if char_count < ngram_len {
            out.push(SeededRng::hash_finish(SeededRng::hash_update(
                char_state, bytes,
            )));
            return;
        }
        padded.push(CHAR_END);
        let mut utf8_buf: [u8; 4] = [0; 4];
        for window in padded.windows(ngram_len) {
            let mut state: u64 = char_state;
            for &ch in window {
                let encoded: &str = ch.encode_utf8(&mut utf8_buf);
                state = SeededRng::hash_update(state, encoded.as_bytes());
            }
            out.push(SeededRng::hash_finish(state));
        }
    }

    /// Deduplicates unordered 64-bit feature hashes in place using an O(N) stack hash table for typical lengths.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<u64>` - Mutable feature hash buffer deduplicated in place.
    #[inline]
    fn dedup_u64_fast(items: &mut Vec<u64>) {
        let len: usize = items.len();
        if len <= 1 {
            return;
        }
        if len > 128 {
            items.sort_unstable();
            items.dedup();
            return;
        }
        let mut seen: [u64; 256] = [0; 256];
        let mut used: [u64; 4] = [0; 4];
        let mut write: usize = 0;
        let mut read: usize = 0;
        while read < len {
            let h: u64 = items[read];
            read += 1;
            let mut slot: usize = (h as usize) & 255;
            loop {
                let word: usize = slot >> 6;
                let bit: u64 = 1u64 << (slot & 63);
                if (used[word] & bit) == 0 {
                    used[word] |= bit;
                    seen[slot] = h;
                    items[write] = h;
                    write += 1;
                    break;
                }
                if seen[slot] == h {
                    break;
                }
                slot = (slot + 1) & 255;
            }
        }
        items.truncate(write);
    }

    /// Deduplicates weighted feature hashes in place, retaining the maximum weight per hash.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<(u64, u32)>` - Mutable `(hash, weight)` feature list.
    #[inline(always)]
    fn dedup_weighted(items: &mut Vec<(u64, u32)>) {
        items.sort_unstable_by_key(|&(hash, weight): &(u64, u32)| (hash, Reverse(weight)));
        items.dedup_by_key(|item: &mut (u64, u32)| item.0);
    }

    /// Returns the unigram voting weight for a non-CJK token, elevating digit-bearing IDs/numbers.
    ///
    /// # Arguments
    ///
    /// - `&str` - Lowercased non-CJK token string.
    ///
    /// # Returns
    ///
    /// - `u32` - Weight (`4` for numeric/ID tokens or length `>= 4`, `2` for `3`, `1` otherwise).
    #[inline(always)]
    fn word_weight(token: &str) -> u32 {
        if Self::is_numeric_or_id(token) {
            return WEIGHT_LONG_TOKEN;
        }
        let count: usize = token.chars().count();
        if count >= LONG_TOKEN_MIN_LEN {
            WEIGHT_LONG_TOKEN
        } else if count == MED_TOKEN_LEN {
            WEIGHT_MED_TOKEN
        } else {
            WEIGHT_SHORT_TOKEN
        }
    }

    /// Runs per-block argmax voting over unigram, ordered-bigram, and character n-gram hashes.
    ///
    /// # Arguments
    ///
    /// - `u16` - Total SDR width `N`.
    /// - `u16` - Non-zero block size `L` dividing `width`.
    /// - `u16` - Number of blocks `N / L`.
    /// - `&[(u64, u32)]` - Deduplicated `(hash, weight)` unigram features.
    /// - `&[u64]` - Deduplicated ordered adjacent bigram hashes.
    /// - `&[u64]` - Deduplicated character n-gram or raw byte n-gram hashes.
    ///
    /// # Returns
    ///
    /// - `Sdr` - Strictly sorted full sparse block code.
    fn vote_text_blocks(
        width: u16,
        block_size: u16,
        num_blocks: u16,
        unigrams: &[(u64, u32)],
        bigrams: &[u64],
        ngrams: &[u64],
    ) -> Sdr {
        let bs_usize: usize = usize::from(block_size);
        let bs_u64: u64 = u64::from(block_size);
        let is_pow2: bool = block_size.is_power_of_two();
        let mask: u64 = u64::from(block_size - 1);
        let max_features: usize = unigrams.len().max(bigrams.len()).max(ngrams.len());
        if block_size == VOTE_U16_BLOCK_SIZE_32 && max_features <= VOTE_U16_SAFE_MAX_FEATURES_32 {
            return Self::vote_text_blocks_u16_32(width, num_blocks, unigrams, bigrams, ngrams);
        }
        if block_size == VOTE_U16_BLOCK_SIZE && max_features <= VOTE_U16_SAFE_MAX_FEATURES {
            return Self::vote_text_blocks_u16_64(width, num_blocks, unigrams, bigrams, ngrams);
        }
        let mut stack_votes: [u32; STACK_VOTE_BLOCK] = [0; STACK_VOTE_BLOCK];
        let mut heap_votes: Vec<u32> = if bs_usize > STACK_VOTE_BLOCK {
            vec![0; bs_usize]
        } else {
            Vec::new()
        };
        let votes: &mut [u32] = if heap_votes.is_empty() {
            &mut stack_votes[..bs_usize]
        } else {
            heap_votes.as_mut_slice()
        };
        let mut bits: Vec<u16> = Vec::with_capacity(usize::from(num_blocks));
        if is_pow2 {
            for block_idx in 0..num_blocks {
                let salt: u64 = (u64::from(block_idx) + 1).wrapping_mul(BLOCK_SALT_STEP);
                let rem: u16 = block_idx % FEATURE_BLOCK_STRIDE;
                if (rem == 0 || unigrams.is_empty()) && !ngrams.is_empty() {
                    Self::accumulate_unit_votes_pow2(votes, ngrams, salt, mask, WEIGHT_CHAR_NGRAM);
                } else if rem == BIGRAM_BLOCK_REM && !bigrams.is_empty() {
                    Self::accumulate_unit_votes_pow2(votes, bigrams, salt, mask, WEIGHT_BIGRAM);
                } else {
                    Self::accumulate_weighted_votes_pow2(votes, unigrams, salt, mask);
                }
                bits.push(block_idx * block_size + Self::take_best_block_offset(votes));
            }
            return Sdr::from_sorted_unchecked(width, bits);
        }
        for block_idx in 0..num_blocks {
            let salt: u64 = (u64::from(block_idx) + 1).wrapping_mul(BLOCK_SALT_STEP);
            let rem: u16 = block_idx % FEATURE_BLOCK_STRIDE;
            if (rem == 0 || unigrams.is_empty()) && !ngrams.is_empty() {
                for &hash in ngrams {
                    let offset: usize = usize::from(Self::reduce_offset(
                        SeededRng::mix64(hash ^ salt),
                        bs_u64,
                        false,
                        mask,
                    ));
                    votes[offset] = votes[offset].saturating_add(WEIGHT_CHAR_NGRAM);
                }
            } else if rem == BIGRAM_BLOCK_REM && !bigrams.is_empty() {
                for &hash in bigrams {
                    let offset: usize = usize::from(Self::reduce_offset(
                        SeededRng::mix64(hash ^ salt),
                        bs_u64,
                        false,
                        mask,
                    ));
                    votes[offset] = votes[offset].saturating_add(WEIGHT_BIGRAM);
                }
            } else {
                for &(hash, weight) in unigrams {
                    let offset: usize = usize::from(Self::reduce_offset(
                        SeededRng::mix64(hash ^ salt),
                        bs_u64,
                        false,
                        mask,
                    ));
                    votes[offset] = votes[offset].saturating_add(weight);
                }
            }
            bits.push(block_idx * block_size + Self::take_best_block_offset(votes));
        }
        Sdr::from_sorted_unchecked(width, bits)
    }

    /// Runs per-block argmax voting in compact 64-byte `[u16; 32]` L1 storage with unchecked non-saturating accumulation and SIMD tree-max argmax.
    ///
    /// # Arguments
    ///
    /// - `u16` - Total SDR width `N`.
    /// - `u16` - Number of 32-slot blocks `N / 32`.
    /// - `&[(u64, u32)]` - Deduplicated `(hash, weight)` unigram features (`len <= VOTE_U16_SAFE_MAX_FEATURES_32`).
    /// - `&[u64]` - Deduplicated ordered adjacent bigram hashes (`len <= VOTE_U16_SAFE_MAX_FEATURES_32`).
    /// - `&[u64]` - Deduplicated character n-gram hashes (`len <= VOTE_U16_SAFE_MAX_FEATURES_32`).
    ///
    /// # Returns
    ///
    /// - `Sdr` - Strictly sorted full sparse block code.
    fn vote_text_blocks_u16_32(
        width: u16,
        num_blocks: u16,
        unigrams: &[(u64, u32)],
        bigrams: &[u64],
        ngrams: &[u64],
    ) -> Sdr {
        let mut votes: [u16; 32] = [0; 32];
        let mut bits: Vec<u16> = Vec::with_capacity(usize::from(num_blocks));
        for block_idx in 0..num_blocks {
            let salt: u64 = (u64::from(block_idx) + 1).wrapping_mul(BLOCK_SALT_STEP);
            let rem: u16 = block_idx % FEATURE_BLOCK_STRIDE;
            if (rem == 0 || unigrams.is_empty()) && !ngrams.is_empty() {
                Self::accumulate_unit_votes_u16_32(&mut votes, ngrams, salt);
            } else if rem == BIGRAM_BLOCK_REM && !bigrams.is_empty() {
                Self::accumulate_unit_votes_u16_32(&mut votes, bigrams, salt);
            } else {
                Self::accumulate_weighted_votes_u16_32(&mut votes, unigrams, salt);
            }
            bits.push(
                block_idx * VOTE_U16_BLOCK_SIZE_32
                    + Self::take_best_block_offset_u16_32(&mut votes),
            );
        }
        Sdr::from_sorted_unchecked(width, bits)
    }

    /// Accumulates unit-weight feature hashes into a 32-slot `u16` vote array with 4-way unrolled mixing and zero bounds checks.
    ///
    /// # Arguments
    ///
    /// - `&mut [u16; 32]` - Per-block 32-slot vote counters.
    /// - `&[u64]` - Deduplicated feature hashes (`len <= VOTE_U16_SAFE_MAX_FEATURES_32`).
    /// - `u64` - Per-block mixing salt.
    fn accumulate_unit_votes_u16_32(votes: &mut [u16; 32], hashes: &[u64], salt: u64) {
        let (quads, rem): (&[[u64; 4]], &[u64]) = hashes.as_chunks::<4>();
        for quad in quads {
            let o0: usize = (SeededRng::mix64(quad[0] ^ salt) & 31) as usize;
            let o1: usize = (SeededRng::mix64(quad[1] ^ salt) & 31) as usize;
            let o2: usize = (SeededRng::mix64(quad[2] ^ salt) & 31) as usize;
            let o3: usize = (SeededRng::mix64(quad[3] ^ salt) & 31) as usize;
            votes[o0] += 1;
            votes[o1] += 1;
            votes[o2] += 1;
            votes[o3] += 1;
        }
        for &hash in rem {
            let offset: usize = (SeededRng::mix64(hash ^ salt) & 31) as usize;
            votes[offset] += 1;
        }
    }

    /// Accumulates weighted feature hashes into a 32-slot `u16` vote array with 4-way unrolled mixing and zero bounds checks.
    ///
    /// # Arguments
    ///
    /// - `&mut [u16; 32]` - Per-block 32-slot vote counters.
    /// - `&[(u64, u32)]` - Deduplicated `(hash, weight)` entries (`len <= VOTE_U16_SAFE_MAX_FEATURES_32`).
    /// - `u64` - Per-block mixing salt.
    fn accumulate_weighted_votes_u16_32(votes: &mut [u16; 32], items: &[(u64, u32)], salt: u64) {
        let len: usize = items.len();
        let mut idx: usize = 0;
        while idx + 4 <= len {
            let (h0, w0): (u64, u32) = items[idx];
            let (h1, w1): (u64, u32) = items[idx + 1];
            let (h2, w2): (u64, u32) = items[idx + 2];
            let (h3, w3): (u64, u32) = items[idx + 3];
            let o0: usize = (SeededRng::mix64(h0 ^ salt) & 31) as usize;
            let o1: usize = (SeededRng::mix64(h1 ^ salt) & 31) as usize;
            let o2: usize = (SeededRng::mix64(h2 ^ salt) & 31) as usize;
            let o3: usize = (SeededRng::mix64(h3 ^ salt) & 31) as usize;
            votes[o0] += w0 as u16;
            votes[o1] += w1 as u16;
            votes[o2] += w2 as u16;
            votes[o3] += w3 as u16;
            idx += 4;
        }
        while idx < len {
            let (hash, weight): (u64, u32) = items[idx];
            let offset: usize = (SeededRng::mix64(hash ^ salt) & 31) as usize;
            votes[offset] += weight as u16;
            idx += 1;
        }
    }

    /// Returns the lowest offset achieving the strictly highest vote in `[u16; 32]` and clears all 32 slots to zero.
    ///
    /// # Arguments
    ///
    /// - `&mut [u16; 32]` - Per-block 32-slot vote buffer, cleared in place.
    ///
    /// # Returns
    ///
    /// - `u16` - Winning intra-block offset (`0..32`).
    fn take_best_block_offset_u16_32(votes: &mut [u16; 32]) -> u16 {
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            // SAFETY: Fixed 32-element `[u16; 32]` slice on little-endian aarch64.
            unsafe {
                let ptr: *mut u16 = votes.as_mut_ptr();
                let zero: uint16x8_t = vdupq_n_u16(0);
                let v0: uint16x8_t = vld1q_u16(ptr);
                let v1: uint16x8_t = vld1q_u16(ptr.add(8));
                let v2: uint16x8_t = vld1q_u16(ptr.add(16));
                let v3: uint16x8_t = vld1q_u16(ptr.add(24));
                vst1q_u16(ptr, zero);
                vst1q_u16(ptr.add(8), zero);
                vst1q_u16(ptr.add(16), zero);
                vst1q_u16(ptr.add(24), zero);
                let m01: uint16x8_t = vmaxq_u16(v0, v1);
                let m23: uint16x8_t = vmaxq_u16(v2, v3);
                let max_val: u16 = vmaxvq_u16(vmaxq_u16(m01, m23));
                let vm: uint16x8_t = vdupq_n_u16(max_val);
                let bw: uint8x16_t = vld1q_u8(VOTE_BIT_WEIGHTS_16.as_ptr());
                let eq01: uint8x16_t = vandq_u8(
                    vuzp1q_u8(
                        vreinterpretq_u8_u16(vceqq_u16(v0, vm)),
                        vreinterpretq_u8_u16(vceqq_u16(v1, vm)),
                    ),
                    bw,
                );
                let eq23: uint8x16_t = vandq_u8(
                    vuzp1q_u8(
                        vreinterpretq_u8_u16(vceqq_u16(v2, vm)),
                        vreinterpretq_u8_u16(vceqq_u16(v3, vm)),
                    ),
                    bw,
                );
                let p03: uint8x16_t = vpaddq_u8(eq01, eq23);
                let p03: uint8x16_t = vpaddq_u8(p03, p03);
                let mask32: u32 =
                    vgetq_lane_u64(vreinterpretq_u64_u8(vpaddq_u8(p03, p03)), 0) as u32;
                mask32.trailing_zeros() as u16
            }
        }
        #[cfg(target_arch = "x86_64")]
        {
            // SAFETY: SSE2 is baseline on x86_64 and all vote values are bounded below `i16::MAX`.
            unsafe {
                let ptr: *mut u16 = votes.as_mut_ptr();
                let zero: __m128i = _mm_setzero_si128();
                let v0: __m128i = _mm_loadu_si128(ptr.cast::<__m128i>());
                let v1: __m128i = _mm_loadu_si128(ptr.add(8).cast::<__m128i>());
                let v2: __m128i = _mm_loadu_si128(ptr.add(16).cast::<__m128i>());
                let v3: __m128i = _mm_loadu_si128(ptr.add(24).cast::<__m128i>());
                _mm_storeu_si128(ptr.cast::<__m128i>(), zero);
                _mm_storeu_si128(ptr.add(8).cast::<__m128i>(), zero);
                _mm_storeu_si128(ptr.add(16).cast::<__m128i>(), zero);
                _mm_storeu_si128(ptr.add(24).cast::<__m128i>(), zero);
                let m01: __m128i = _mm_max_epi16(v0, v1);
                let m23: __m128i = _mm_max_epi16(v2, v3);
                let m0: __m128i = _mm_max_epi16(m01, m23);
                let m1: __m128i = _mm_max_epi16(m0, _mm_shuffle_epi32::<0x4E>(m0));
                let m2: __m128i = _mm_max_epi16(m1, _mm_shuffle_epi32::<0xB1>(m1));
                let m3: __m128i = _mm_max_epi16(m2, _mm_shufflelo_epi16::<0xB1>(m2));
                let max_val: i16 = _mm_extract_epi16::<0>(m3) as i16;
                let vm: __m128i = _mm_set1_epi16(max_val);
                let eq01: __m128i =
                    _mm_packs_epi16(_mm_cmpeq_epi16(v0, vm), _mm_cmpeq_epi16(v1, vm));
                let eq23: __m128i =
                    _mm_packs_epi16(_mm_cmpeq_epi16(v2, vm), _mm_cmpeq_epi16(v3, vm));
                let mask32: u32 =
                    (_mm_movemask_epi8(eq01) as u32) | ((_mm_movemask_epi8(eq23) as u32) << 16);
                mask32.trailing_zeros() as u16
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        #[cfg(not(target_arch = "x86_64"))]
        {
            let mut best_offset: u16 = 0;
            let mut best_score: u16 = 0;
            for (offset, slot) in votes.iter_mut().enumerate() {
                let score: u16 = *slot;
                *slot = 0;
                if score > best_score {
                    best_score = score;
                    best_offset = offset as u16;
                }
            }
            best_offset
        }
    }

    /// Runs per-block argmax voting in compact 128-byte `[u16; 64]` L1 storage with unchecked non-saturating accumulation and NEON tree-max argmax.
    ///
    /// # Arguments
    ///
    /// - `u16` - Total SDR width `N`.
    /// - `u16` - Number of 64-slot blocks `N / 64`.
    /// - `&[(u64, u32)]` - Deduplicated `(hash, weight)` unigram features (`len <= VOTE_U16_SAFE_UNIGRAMS`).
    /// - `&[u64]` - Deduplicated ordered adjacent bigram hashes (`len <= VOTE_U16_SAFE_UNIT`).
    /// - `&[u64]` - Deduplicated character n-gram hashes (`len <= VOTE_U16_SAFE_UNIT`).
    ///
    /// # Returns
    ///
    /// - `Sdr` - Strictly sorted full sparse block code.
    fn vote_text_blocks_u16_64(
        width: u16,
        num_blocks: u16,
        unigrams: &[(u64, u32)],
        bigrams: &[u64],
        ngrams: &[u64],
    ) -> Sdr {
        let mut votes: [u16; 64] = [0; 64];
        let mut bits: Vec<u16> = Vec::with_capacity(usize::from(num_blocks));
        for block_idx in 0..num_blocks {
            let salt: u64 = (u64::from(block_idx) + 1).wrapping_mul(BLOCK_SALT_STEP);
            let rem: u16 = block_idx % FEATURE_BLOCK_STRIDE;
            if (rem == 0 || unigrams.is_empty()) && !ngrams.is_empty() {
                Self::accumulate_unit_votes_u16_64(&mut votes, ngrams, salt);
            } else if rem == BIGRAM_BLOCK_REM && !bigrams.is_empty() {
                Self::accumulate_unit_votes_u16_64(&mut votes, bigrams, salt);
            } else {
                Self::accumulate_weighted_votes_u16_64(&mut votes, unigrams, salt);
            }
            bits.push(
                block_idx * VOTE_U16_BLOCK_SIZE + Self::take_best_block_offset_u16_64(&mut votes),
            );
        }
        Sdr::from_sorted_unchecked(width, bits)
    }

    /// Accumulates unit-weight feature hashes into a 64-slot `u16` vote array with 4-way unrolled mixing and zero bounds checks.
    ///
    /// # Arguments
    ///
    /// - `&mut [u16; 64]` - Per-block 64-slot vote counters.
    /// - `&[u64]` - Deduplicated feature hashes (`len <= VOTE_U16_SAFE_UNIT`).
    /// - `u64` - Per-block mixing salt.
    fn accumulate_unit_votes_u16_64(votes: &mut [u16; 64], hashes: &[u64], salt: u64) {
        let (quads, rem): (&[[u64; 4]], &[u64]) = hashes.as_chunks::<4>();
        for quad in quads {
            let o0: usize = (SeededRng::mix64(quad[0] ^ salt) & 63) as usize;
            let o1: usize = (SeededRng::mix64(quad[1] ^ salt) & 63) as usize;
            let o2: usize = (SeededRng::mix64(quad[2] ^ salt) & 63) as usize;
            let o3: usize = (SeededRng::mix64(quad[3] ^ salt) & 63) as usize;
            votes[o0] += 1;
            votes[o1] += 1;
            votes[o2] += 1;
            votes[o3] += 1;
        }
        for &hash in rem {
            let offset: usize = (SeededRng::mix64(hash ^ salt) & 63) as usize;
            votes[offset] += 1;
        }
    }

    /// Accumulates weighted feature hashes into a 64-slot `u16` vote array with 4-way unrolled mixing and zero bounds checks.
    ///
    /// # Arguments
    ///
    /// - `&mut [u16; 64]` - Per-block 64-slot vote counters.
    /// - `&[(u64, u32)]` - Deduplicated `(hash, weight)` entries (`len <= VOTE_U16_SAFE_UNIGRAMS`).
    /// - `u64` - Per-block mixing salt.
    fn accumulate_weighted_votes_u16_64(votes: &mut [u16; 64], items: &[(u64, u32)], salt: u64) {
        let len: usize = items.len();
        let mut idx: usize = 0;
        while idx + 4 <= len {
            let (h0, w0): (u64, u32) = items[idx];
            let (h1, w1): (u64, u32) = items[idx + 1];
            let (h2, w2): (u64, u32) = items[idx + 2];
            let (h3, w3): (u64, u32) = items[idx + 3];
            let o0: usize = (SeededRng::mix64(h0 ^ salt) & 63) as usize;
            let o1: usize = (SeededRng::mix64(h1 ^ salt) & 63) as usize;
            let o2: usize = (SeededRng::mix64(h2 ^ salt) & 63) as usize;
            let o3: usize = (SeededRng::mix64(h3 ^ salt) & 63) as usize;
            votes[o0] += w0 as u16;
            votes[o1] += w1 as u16;
            votes[o2] += w2 as u16;
            votes[o3] += w3 as u16;
            idx += 4;
        }
        while idx < len {
            let (hash, weight): (u64, u32) = items[idx];
            let offset: usize = (SeededRng::mix64(hash ^ salt) & 63) as usize;
            votes[offset] += weight as u16;
            idx += 1;
        }
    }

    /// Returns the lowest offset achieving the strictly highest vote in `[u16; 64]` and clears all 64 slots to zero.
    ///
    /// # Arguments
    ///
    /// - `&mut [u16; 64]` - Per-block 64-slot vote buffer, cleared in place.
    ///
    /// # Returns
    ///
    /// - `u16` - Winning intra-block offset (`0..64`).
    fn take_best_block_offset_u16_64(votes: &mut [u16; 64]) -> u16 {
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            // SAFETY: Fixed 64-element `[u16; 64]` slice on little-endian aarch64.
            unsafe {
                let ptr: *mut u16 = votes.as_mut_ptr();
                let zero: uint16x8_t = vdupq_n_u16(0);
                let v0: uint16x8_t = vld1q_u16(ptr);
                let v1: uint16x8_t = vld1q_u16(ptr.add(8));
                let v2: uint16x8_t = vld1q_u16(ptr.add(16));
                let v3: uint16x8_t = vld1q_u16(ptr.add(24));
                let v4: uint16x8_t = vld1q_u16(ptr.add(32));
                let v5: uint16x8_t = vld1q_u16(ptr.add(40));
                let v6: uint16x8_t = vld1q_u16(ptr.add(48));
                let v7: uint16x8_t = vld1q_u16(ptr.add(56));
                vst1q_u16(ptr, zero);
                vst1q_u16(ptr.add(8), zero);
                vst1q_u16(ptr.add(16), zero);
                vst1q_u16(ptr.add(24), zero);
                vst1q_u16(ptr.add(32), zero);
                vst1q_u16(ptr.add(40), zero);
                vst1q_u16(ptr.add(48), zero);
                vst1q_u16(ptr.add(56), zero);
                let m01: uint16x8_t = vmaxq_u16(v0, v1);
                let m23: uint16x8_t = vmaxq_u16(v2, v3);
                let m45: uint16x8_t = vmaxq_u16(v4, v5);
                let m67: uint16x8_t = vmaxq_u16(v6, v7);
                let m03: uint16x8_t = vmaxq_u16(m01, m23);
                let m47: uint16x8_t = vmaxq_u16(m45, m67);
                let max_val: u16 = vmaxvq_u16(vmaxq_u16(m03, m47));
                let vm: uint16x8_t = vdupq_n_u16(max_val);
                let bw: uint8x16_t = vld1q_u8(VOTE_BIT_WEIGHTS_16.as_ptr());
                let eq01: uint8x16_t = vandq_u8(
                    vuzp1q_u8(
                        vreinterpretq_u8_u16(vceqq_u16(v0, vm)),
                        vreinterpretq_u8_u16(vceqq_u16(v1, vm)),
                    ),
                    bw,
                );
                let eq23: uint8x16_t = vandq_u8(
                    vuzp1q_u8(
                        vreinterpretq_u8_u16(vceqq_u16(v2, vm)),
                        vreinterpretq_u8_u16(vceqq_u16(v3, vm)),
                    ),
                    bw,
                );
                let eq45: uint8x16_t = vandq_u8(
                    vuzp1q_u8(
                        vreinterpretq_u8_u16(vceqq_u16(v4, vm)),
                        vreinterpretq_u8_u16(vceqq_u16(v5, vm)),
                    ),
                    bw,
                );
                let eq67: uint8x16_t = vandq_u8(
                    vuzp1q_u8(
                        vreinterpretq_u8_u16(vceqq_u16(v6, vm)),
                        vreinterpretq_u8_u16(vceqq_u16(v7, vm)),
                    ),
                    bw,
                );
                let p0123: uint8x16_t = vpaddq_u8(eq01, eq23);
                let p4567: uint8x16_t = vpaddq_u8(eq45, eq67);
                let p07: uint8x16_t = vpaddq_u8(p0123, p4567);
                let mask64: u64 = vgetq_lane_u64(vreinterpretq_u64_u8(vpaddq_u8(p07, p07)), 0);
                mask64.trailing_zeros() as u16
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        {
            let mut best_offset: u16 = 0;
            let mut best_score: u16 = 0;
            for (offset, slot) in votes.iter_mut().enumerate() {
                let score: u16 = *slot;
                *slot = 0;
                if score > best_score {
                    best_score = score;
                    best_offset = offset as u16;
                }
            }
            best_offset
        }
    }

    /// Accumulates constant-weight feature hashes into a power-of-two vote array with 4-way unrolled mixing.
    ///
    /// # Arguments
    ///
    /// - `&mut [u32]` - Per-block vote counters of power-of-two length `mask + 1`.
    /// - `&[u64]` - Deduplicated feature hashes.
    /// - `u64` - Per-block mixing salt.
    /// - `u64` - Bitmask `block_size - 1`.
    /// - `u32` - Constant additive weight per feature hash.
    fn accumulate_unit_votes_pow2(
        votes: &mut [u32],
        hashes: &[u64],
        salt: u64,
        mask: u64,
        weight: u32,
    ) {
        let (quads, rem): (&[[u64; 4]], &[u64]) = hashes.as_chunks::<4>();
        for quad in quads {
            let o0: usize = (SeededRng::mix64(quad[0] ^ salt) & mask) as usize;
            let o1: usize = (SeededRng::mix64(quad[1] ^ salt) & mask) as usize;
            let o2: usize = (SeededRng::mix64(quad[2] ^ salt) & mask) as usize;
            let o3: usize = (SeededRng::mix64(quad[3] ^ salt) & mask) as usize;
            votes[o0] = votes[o0].saturating_add(weight);
            votes[o1] = votes[o1].saturating_add(weight);
            votes[o2] = votes[o2].saturating_add(weight);
            votes[o3] = votes[o3].saturating_add(weight);
        }
        for &hash in rem {
            let offset: usize = (SeededRng::mix64(hash ^ salt) & mask) as usize;
            votes[offset] = votes[offset].saturating_add(weight);
        }
    }

    /// Accumulates weighted feature hashes into a power-of-two vote array with 4-way unrolled mixing.
    ///
    /// # Arguments
    ///
    /// - `&mut [u32]` - Per-block vote counters of power-of-two length `mask + 1`.
    /// - `&[(u64, u32)]` - Deduplicated `(hash, weight)` feature entries.
    /// - `u64` - Per-block mixing salt.
    /// - `u64` - Bitmask `block_size - 1`.
    fn accumulate_weighted_votes_pow2(
        votes: &mut [u32],
        items: &[(u64, u32)],
        salt: u64,
        mask: u64,
    ) {
        let len: usize = items.len();
        let mut idx: usize = 0;
        while idx + 4 <= len {
            let (h0, w0): (u64, u32) = items[idx];
            let (h1, w1): (u64, u32) = items[idx + 1];
            let (h2, w2): (u64, u32) = items[idx + 2];
            let (h3, w3): (u64, u32) = items[idx + 3];
            let o0: usize = (SeededRng::mix64(h0 ^ salt) & mask) as usize;
            let o1: usize = (SeededRng::mix64(h1 ^ salt) & mask) as usize;
            let o2: usize = (SeededRng::mix64(h2 ^ salt) & mask) as usize;
            let o3: usize = (SeededRng::mix64(h3 ^ salt) & mask) as usize;
            votes[o0] = votes[o0].saturating_add(w0);
            votes[o1] = votes[o1].saturating_add(w1);
            votes[o2] = votes[o2].saturating_add(w2);
            votes[o3] = votes[o3].saturating_add(w3);
            idx += 4;
        }
        while idx < len {
            let (hash, weight): (u64, u32) = items[idx];
            let offset: usize = (SeededRng::mix64(hash ^ salt) & mask) as usize;
            votes[offset] = votes[offset].saturating_add(weight);
            idx += 1;
        }
    }

    /// Reduces a 64-bit hash into `0..block_size`, masking directly when `block_size` is a power of two.
    ///
    /// # Arguments
    ///
    /// - `u64` - Mixed 64-bit hash digest.
    /// - `u64` - Non-zero block size `L`.
    /// - `bool` - Whether `L` is a power of two.
    /// - `u64` - Bitmask `L - 1`.
    ///
    /// # Returns
    ///
    /// - `u16` - Deterministic offset in `0..L`.
    #[inline(always)]
    fn reduce_offset(digest: u64, block_size: u64, is_pow2: bool, mask: u64) -> u16 {
        if is_pow2 {
            (digest & mask) as u16
        } else {
            (digest % block_size) as u16
        }
    }

    /// Expands a single 64-bit base hash into a full 1-bit-per-block SDR.
    ///
    /// # Arguments
    ///
    /// - `u64` - Base hash digest.
    /// - `u16` - Total SDR width `N`.
    /// - `u16` - Block size `L`.
    /// - `u16` - Block count `N / L`.
    ///
    /// # Returns
    ///
    /// - `Sdr` - Strictly sorted full sparse block code.
    fn hash_to_full_sdr(base_hash: u64, width: u16, block_size: u16, num_blocks: u16) -> Sdr {
        let bs_u64: u64 = u64::from(block_size);
        let is_pow2: bool = block_size.is_power_of_two();
        let mask: u64 = u64::from(block_size - 1);
        let mut bits: Vec<u16> = Vec::with_capacity(usize::from(num_blocks));
        for block_idx in 0..num_blocks {
            let salt: u64 = (u64::from(block_idx) + 1).wrapping_mul(BLOCK_SALT_STEP);
            let offset: u16 =
                Self::reduce_offset(SeededRng::mix64(base_hash ^ salt), bs_u64, is_pow2, mask);
            bits.push(block_idx * block_size + offset);
        }
        Sdr::from_sorted_unchecked(width, bits)
    }

    /// Returns the lowest offset with the strictly highest vote and resets `votes` to zero.
    ///
    /// # Arguments
    ///
    /// - `&mut [u32]` - Non-empty per-block intra-block vote buffer with at least one positive vote, cleared in place.
    ///
    /// # Returns
    ///
    /// - `u16` - Winning intra-block offset.
    fn take_best_block_offset(votes: &mut [u32]) -> u16 {
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        if votes.len() >= 16 && (votes.len() & 15) == 0 {
            // SAFETY: `votes.len()` is a non-zero multiple of 16 on little-endian aarch64.
            return unsafe { Self::take_best_block_offset_neon(votes) };
        }
        let mut best_offset: u16 = 0;
        let mut best_score: u32 = 0;
        for (offset, slot) in votes.iter_mut().enumerate() {
            let score: u32 = *slot;
            *slot = 0;
            if score > best_score {
                best_score = score;
                best_offset = offset as u16;
            }
        }
        best_offset
    }

    /// Vectorized NEON argmax + zero-clear for vote slices whose length is a positive multiple of 16.
    ///
    /// # Arguments
    ///
    /// - `&mut [u32]` - Vote buffer with `len >= 16` and `len % 16 == 0`, zeroed in place.
    ///
    /// # Returns
    ///
    /// - `u16` - Lowest index achieving the strictly highest vote score.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn take_best_block_offset_neon(votes: &mut [u32]) -> u16 {
        // SAFETY: Caller guarantees `votes.len()` is a non-zero multiple of 16 on aarch64.
        unsafe {
            let ptr: *mut u32 = votes.as_mut_ptr();
            let len: usize = votes.len();
            let zero: uint32x4_t = vdupq_n_u32(0);
            let step: uint32x4_t = vdupq_n_u32(4);
            let init_idx: [u32; 4] = [0, 1, 2, 3];
            let mut cur_idx: uint32x4_t = vld1q_u32(init_idx.as_ptr());
            let mut best_val: uint32x4_t = zero;
            let mut best_idx: uint32x4_t = zero;
            let mut off: usize = 0;
            while off < len {
                let v0: uint32x4_t = vld1q_u32(ptr.add(off));
                vst1q_u32(ptr.add(off), zero);
                let gt0: uint32x4_t = vcgtq_u32(v0, best_val);
                best_val = vbslq_u32(gt0, v0, best_val);
                best_idx = vbslq_u32(gt0, cur_idx, best_idx);
                cur_idx = vaddq_u32(cur_idx, step);
                let v1: uint32x4_t = vld1q_u32(ptr.add(off + 4));
                vst1q_u32(ptr.add(off + 4), zero);
                let gt1: uint32x4_t = vcgtq_u32(v1, best_val);
                best_val = vbslq_u32(gt1, v1, best_val);
                best_idx = vbslq_u32(gt1, cur_idx, best_idx);
                cur_idx = vaddq_u32(cur_idx, step);
                let v2: uint32x4_t = vld1q_u32(ptr.add(off + 8));
                vst1q_u32(ptr.add(off + 8), zero);
                let gt2: uint32x4_t = vcgtq_u32(v2, best_val);
                best_val = vbslq_u32(gt2, v2, best_val);
                best_idx = vbslq_u32(gt2, cur_idx, best_idx);
                cur_idx = vaddq_u32(cur_idx, step);
                let v3: uint32x4_t = vld1q_u32(ptr.add(off + 12));
                vst1q_u32(ptr.add(off + 12), zero);
                let gt3: uint32x4_t = vcgtq_u32(v3, best_val);
                best_val = vbslq_u32(gt3, v3, best_val);
                best_idx = vbslq_u32(gt3, cur_idx, best_idx);
                cur_idx = vaddq_u32(cur_idx, step);
                off += 16;
            }
            let mut vals: [u32; 4] = [0; 4];
            let mut idxs: [u32; 4] = [0; 4];
            vst1q_u32(vals.as_mut_ptr(), best_val);
            vst1q_u32(idxs.as_mut_ptr(), best_idx);
            let mut win_val: u32 = 0;
            let mut win_idx: u32 = 0;
            for lane in 0..4usize {
                let score: u32 = vals[lane];
                let idx: u32 = idxs[lane];
                if score > win_val || (score == win_val && score > 0 && idx < win_idx) {
                    win_val = score;
                    win_idx = idx;
                }
            }
            win_idx as u16
        }
    }
}

/// Streaming single-pass feature extraction for [`TextFeatureAcc`].
impl TextFeatureAcc {
    /// Creates an empty feature accumulator with pre-initialized domain hash states.
    ///
    /// # Arguments
    ///
    /// - `u64` - Base encoder seed.
    /// - `bool` - Whether character n-gram emission is active.
    /// - `usize` - Sliding character n-gram length (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `Self` - Initialized accumulator ready to scan text.
    fn with_config(seed: u64, use_char: bool, ngram_len: usize) -> Self {
        Self {
            sym_state: SeededRng::hash_init_seeded(seed ^ SALT_SYMBOL),
            neg_state: SeededRng::hash_init_seeded(seed ^ SALT_NEG_TOKEN),
            char_state: SeededRng::hash_init_seeded(seed ^ SALT_CHAR_NGRAM),
            use_char,
            ngram_len,
            ..Self::default()
        }
    }

    /// Updates hash seeds and n-gram settings on a reused accumulator while keeping buffer capacities.
    ///
    /// # Arguments
    ///
    /// - `u64` - Base encoder seed.
    /// - `bool` - Whether character n-gram emission is active.
    /// - `usize` - Sliding character n-gram length (`>= 1`).
    fn reconfigure(&mut self, seed: u64, use_char: bool, ngram_len: usize) {
        *self.get_mut_sym_state() = SeededRng::hash_init_seeded(seed ^ SALT_SYMBOL);
        *self.get_mut_neg_state() = SeededRng::hash_init_seeded(seed ^ SALT_NEG_TOKEN);
        *self.get_mut_char_state() = SeededRng::hash_init_seeded(seed ^ SALT_CHAR_NGRAM);
        *self.get_mut_use_char() = use_char;
        *self.get_mut_ngram_len() = ngram_len;
    }

    /// Clears all per-document scratch buffers while retaining their allocated heap capacities.
    fn reset(&mut self) {
        *self.get_mut_neg_window() = 0;
        self.get_mut_word_buf().clear();
        self.get_mut_cjk_run().clear();
        self.get_mut_padded().clear();
        self.get_mut_content_votes().clear();
        self.get_mut_fallback_votes().clear();
        self.get_mut_content_seq().clear();
        self.get_mut_fallback_seq().clear();
        self.get_mut_ngram_hashes().clear();
        self.get_mut_bigram_hashes().clear();
    }

    /// Scans `text` in one pass, populating content, fallback, sequence, and char n-gram hashes.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input UTF-8 text to scan.
    fn scan(&mut self, text: &str) {
        if text.is_ascii() {
            self.scan_ascii(text);
            return;
        }
        let mut word_start: Option<usize> = None;
        let mut word_needs_lower: bool = false;
        let mut utf8_buf: [u8; 4] = [0; 4];
        for (byte_idx, ch) in text.char_indices() {
            if SdrEncoder::is_cjk_char(ch) {
                if let Some(start) = word_start.take() {
                    self.ingest_word(&text[start..byte_idx], word_needs_lower);
                }
                let single: &str = ch.encode_utf8(&mut utf8_buf);
                if SdrEncoder::is_zh_negation_char(ch) {
                    self.ingest_cjk_run();
                    *self.get_mut_neg_window() = NEG_SCOPE_TOKENS;
                    self.push_fallback(single, WEIGHT_LONG_TOKEN);
                } else if SdrEncoder::is_stopword(single) {
                    self.ingest_cjk_run();
                    self.push_fallback(single, WEIGHT_SHORT_TOKEN);
                } else {
                    self.get_mut_cjk_run().push(ch);
                }
            } else if SdrEncoder::is_compound_word_char(ch) {
                self.ingest_cjk_run();
                if word_start.is_none() {
                    word_start = Some(byte_idx);
                    word_needs_lower = false;
                }
                if !ch.is_ascii() || ch.is_ascii_uppercase() {
                    word_needs_lower = true;
                }
            } else {
                if let Some(start) = word_start.take() {
                    self.ingest_word(&text[start..byte_idx], word_needs_lower);
                }
                self.ingest_cjk_run();
            }
        }
        if let Some(start) = word_start {
            self.ingest_word(&text[start..], word_needs_lower);
        }
        self.ingest_cjk_run();
    }

    /// Scans pure-ASCII `text` directly over bytes using [`ASCII_CLASS_LUT`] without UTF-8 decoding or repeated token scans.
    ///
    /// # Arguments
    ///
    /// - `&str` - Pure-ASCII input text (`text.is_ascii()` is `true`).
    fn scan_ascii(&mut self, text: &str) {
        let bytes: &[u8] = text.as_bytes();
        let len: usize = bytes.len();
        let mut idx: usize = 0;
        while idx < len {
            let mut flags: u8 = ASCII_CLASS_LUT[usize::from(bytes[idx])];
            if (flags & ASCII_WORD_BIT) == 0 {
                idx += 1;
                continue;
            }
            let start: usize = idx;
            idx += 1;
            while idx < len {
                let f: u8 = ASCII_CLASS_LUT[usize::from(bytes[idx])];
                if (f & ASCII_WORD_BIT) == 0 {
                    break;
                }
                flags |= f;
                idx += 1;
            }
            self.ingest_word_ascii(&bytes[start..idx], flags);
        }
    }

    /// Hashes one pure-ASCII word byte slice using pre-accumulated [`ASCII_CLASS_LUT`] flags without heap allocation.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw pure-ASCII word byte slice.
    /// - `u8` - Bitwise OR of [`ASCII_CLASS_LUT`] flags across `raw`.
    fn ingest_word_ascii(&mut self, raw: &[u8], flags: u8) {
        let mut s: usize = 0;
        let mut e: usize = raw.len();
        if (flags & ASCII_OUTER_BIT) != 0 {
            while s < e && (ASCII_CLASS_LUT[usize::from(raw[s])] & ASCII_OUTER_BIT) != 0 {
                s += 1;
            }
            while e > s && (ASCII_CLASS_LUT[usize::from(raw[e - 1])] & ASCII_OUTER_BIT) != 0 {
                e -= 1;
            }
        }
        if s == e {
            return;
        }
        let trimmed: &[u8] = &raw[s..e];
        let trimmed_len: usize = trimmed.len();
        let mut stack_lower: [u8; ASCII_NGRAM_STACK_CAP] = [0; ASCII_NGRAM_STACK_CAP];
        let mut word_buf: String = String::new();
        let used_heap: bool = (flags & ASCII_UPPER_BIT) != 0 && trimmed_len > ASCII_NGRAM_STACK_CAP;
        let token_bytes: &[u8] = if (flags & ASCII_UPPER_BIT) == 0 {
            trimmed
        } else if !used_heap {
            let mut i: usize = 0;
            while i < trimmed_len {
                stack_lower[i] = trimmed[i].to_ascii_lowercase();
                i += 1;
            }
            &stack_lower[..trimmed_len]
        } else {
            word_buf = take(self.get_mut_word_buf());
            word_buf.clear();
            for &b in trimmed {
                word_buf.push(char::from(b.to_ascii_lowercase()));
            }
            word_buf.as_bytes()
        };
        // SAFETY: `raw` is pure ASCII and lowercasing ASCII bytes produces valid UTF-8.
        let token: &str = unsafe { str::from_utf8_unchecked(token_bytes) };
        if SdrEncoder::is_en_negation(token) {
            *self.get_mut_neg_window() = NEG_SCOPE_TOKENS;
            self.push_fallback(token, WEIGHT_LONG_TOKEN);
        } else if SdrEncoder::is_stopword(token) {
            let w: u32 = if trimmed_len >= LONG_TOKEN_MIN_LEN {
                WEIGHT_LONG_TOKEN
            } else if trimmed_len == MED_TOKEN_LEN {
                WEIGHT_MED_TOKEN
            } else {
                WEIGHT_SHORT_TOKEN
            };
            self.push_fallback(token, w);
        } else {
            let is_negated: bool = self.take_negation();
            let domain_state: u64 = if is_negated {
                self.get_neg_state()
            } else {
                self.get_sym_state()
            };
            let hash: u64 =
                SeededRng::hash_finish(SeededRng::hash_update(domain_state, token_bytes));
            let weight: u32 = if (flags & ASCII_DIGIT_BIT) != 0 || trimmed_len >= LONG_TOKEN_MIN_LEN
            {
                WEIGHT_LONG_TOKEN
            } else if trimmed_len == MED_TOKEN_LEN {
                WEIGHT_MED_TOKEN
            } else {
                WEIGHT_SHORT_TOKEN
            };
            self.get_mut_content_votes().push((hash, weight));
            self.get_mut_content_seq().push(hash);
            if (flags & ASCII_SEP_BIT) != 0
                && (token_bytes.contains(&b'-') || token_bytes.contains(&b'.'))
            {
                for part in token.split([CHAR_HYPHEN, CHAR_DOT]) {
                    if !part.is_empty()
                        && part.bytes().any(|b: u8| b.is_ascii_alphabetic())
                        && !SdrEncoder::is_stopword(part)
                    {
                        let part_hash: u64 = SeededRng::hash_finish(SeededRng::hash_update(
                            domain_state,
                            part.as_bytes(),
                        ));
                        self.get_mut_content_votes()
                            .push((part_hash, WEIGHT_COMPOUND_PART));
                    }
                }
            }
            if self.get_use_char()
                && !is_negated
                && (flags & ASCII_NGRAM_OK_BIT) != 0
                && token_bytes
                    .iter()
                    .any(|&b: &u8| !b.is_ascii_digit() && b != b'.')
            {
                let char_state: u64 = self.get_char_state();
                let ngram_len: usize = self.get_ngram_len();
                if !SdrEncoder::push_char_ngrams_ascii_fast(
                    token_bytes,
                    char_state,
                    ngram_len,
                    self.get_mut_ngram_hashes(),
                ) {
                    self.record_ngrams(token);
                }
            }
        }
        if used_heap {
            *self.get_mut_word_buf() = word_buf;
        }
    }

    /// Records a fallback token hash used only when no content tokens appear in the input.
    ///
    /// # Arguments
    ///
    /// - `&str` - Lowercased stopword or negation token.
    /// - `u32` - Fallback voting weight.
    #[inline(always)]
    fn push_fallback(&mut self, token: &str, weight: u32) {
        let sym_state: u64 = self.get_sym_state();
        let hash: u64 = SeededRng::hash_finish(SeededRng::hash_update(sym_state, token.as_bytes()));
        self.get_mut_fallback_votes().push((hash, weight));
        self.get_mut_fallback_seq().push(hash);
    }

    /// Consumes one slot of the active negation window when non-zero and returns whether negated.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if the token falls inside an active negation scope.
    #[inline(always)]
    fn take_negation(&mut self) -> bool {
        let window: u8 = self.get_neg_window();
        if window > 0 {
            *self.get_mut_neg_window() = window - 1;
            true
        } else {
            false
        }
    }

    /// Appends character n-grams for `token` into the accumulator using reusable scratch buffers.
    ///
    /// # Arguments
    ///
    /// - `&str` - Lowercased token slice.
    fn record_ngrams(&mut self, token: &str) {
        let char_state: u64 = self.get_char_state();
        let ngram_len: usize = self.get_ngram_len();
        let mut padded: Vec<char> = take(self.get_mut_padded());
        SdrEncoder::push_char_ngrams(
            token,
            char_state,
            ngram_len,
            &mut padded,
            self.get_mut_ngram_hashes(),
        );
        *self.get_mut_padded() = padded;
    }

    /// Hashes one raw non-CJK word slice into the accumulator without per-token heap allocation.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw substring slice from the source text.
    /// - `bool` - Whether `raw` contains uppercase ASCII or non-ASCII characters.
    fn ingest_word(&mut self, raw: &str, needs_lower: bool) {
        let trimmed: &str = raw.trim_matches(SdrEncoder::is_outer_word_punct);
        if trimmed.is_empty() {
            return;
        }
        let mut word_buf: String = String::new();
        let token: &str = if needs_lower {
            word_buf = take(self.get_mut_word_buf());
            word_buf.clear();
            for ch in trimmed.chars() {
                for lower in ch.to_lowercase() {
                    word_buf.push(lower);
                }
            }
            word_buf.as_str()
        } else {
            trimmed
        };
        if SdrEncoder::is_en_negation(token) {
            *self.get_mut_neg_window() = NEG_SCOPE_TOKENS;
            self.push_fallback(token, WEIGHT_LONG_TOKEN);
        } else if SdrEncoder::is_stopword(token) {
            self.push_fallback(token, SdrEncoder::word_weight(token));
        } else {
            let is_negated: bool = self.take_negation();
            let domain_state: u64 = if is_negated {
                self.get_neg_state()
            } else {
                self.get_sym_state()
            };
            let hash: u64 =
                SeededRng::hash_finish(SeededRng::hash_update(domain_state, token.as_bytes()));
            let weight: u32 = SdrEncoder::word_weight(token);
            self.get_mut_content_votes().push((hash, weight));
            self.get_mut_content_seq().push(hash);
            if token.contains(CHAR_HYPHEN) || token.contains(CHAR_DOT) {
                for part in token.split([CHAR_HYPHEN, CHAR_DOT]) {
                    if !part.is_empty()
                        && part.chars().any(char::is_alphabetic)
                        && !SdrEncoder::is_stopword(part)
                    {
                        let part_hash: u64 = SeededRng::hash_finish(SeededRng::hash_update(
                            domain_state,
                            part.as_bytes(),
                        ));
                        self.get_mut_content_votes()
                            .push((part_hash, WEIGHT_COMPOUND_PART));
                    }
                }
            }
            if self.get_use_char() && !is_negated && SdrEncoder::should_emit_char_ngrams(token) {
                self.record_ngrams(token);
            }
        }
        if needs_lower {
            *self.get_mut_word_buf() = word_buf;
        }
    }

    /// Flushes and hashes the buffered CJK/Kana run into bigrams, auxiliary unigrams, and n-grams.
    fn ingest_cjk_run(&mut self) {
        let mut run: Vec<char> = take(self.get_mut_cjk_run());
        if run.is_empty() {
            *self.get_mut_cjk_run() = run;
            return;
        }
        let sym_state: u64 = self.get_sym_state();
        let neg_state: u64 = self.get_neg_state();
        let char_state: u64 = self.get_char_state();
        let use_char: bool = self.get_use_char();
        let mut buf_a: [u8; 4] = [0; 4];
        let mut buf_b: [u8; 4] = [0; 4];
        if run.len() == 1 {
            let is_negated: bool = self.take_negation();
            let domain_state: u64 = if is_negated { neg_state } else { sym_state };
            let encoded: &str = run[0].encode_utf8(&mut buf_a);
            let hash: u64 =
                SeededRng::hash_finish(SeededRng::hash_update(domain_state, encoded.as_bytes()));
            self.get_mut_content_votes().push((hash, WEIGHT_LONG_TOKEN));
            self.get_mut_content_seq().push(hash);
            if use_char && !is_negated {
                self.record_ngrams(encoded);
            }
            run.clear();
            *self.get_mut_cjk_run() = run;
            return;
        }
        let run_negated: bool = self.get_neg_window() > 0;
        let mut gram_buf: String = take(self.get_mut_word_buf());
        for window in run.windows(CJK_BIGRAM_LEN) {
            gram_buf.clear();
            gram_buf.push(window[0]);
            gram_buf.push(window[1]);
            if SdrEncoder::is_stopword(&gram_buf) {
                continue;
            }
            let is_negated: bool = self.take_negation();
            let domain_state: u64 = if is_negated { neg_state } else { sym_state };
            let s0: &str = window[0].encode_utf8(&mut buf_a);
            let s1: &str = window[1].encode_utf8(&mut buf_b);
            let st: u64 = SeededRng::hash_update(domain_state, s0.as_bytes());
            let hash: u64 = SeededRng::hash_finish(SeededRng::hash_update(st, s1.as_bytes()));
            self.get_mut_content_votes().push((hash, WEIGHT_LONG_TOKEN));
            self.get_mut_content_seq().push(hash);
            if use_char && !is_negated {
                let u0: u64 =
                    SeededRng::hash_finish(SeededRng::hash_update(char_state, s0.as_bytes()));
                let u1: u64 =
                    SeededRng::hash_finish(SeededRng::hash_update(char_state, s1.as_bytes()));
                self.get_mut_ngram_hashes().push(u0);
                self.get_mut_ngram_hashes().push(u1);
                self.record_ngrams(&gram_buf);
            }
        }
        *self.get_mut_word_buf() = gram_buf;
        let uni_state: u64 = if run_negated { neg_state } else { sym_state };
        for &ch in &run {
            let encoded: &str = ch.encode_utf8(&mut buf_a);
            let uni_hash: u64 =
                SeededRng::hash_finish(SeededRng::hash_update(uni_state, encoded.as_bytes()));
            self.get_mut_content_votes()
                .push((uni_hash, WEIGHT_CJK_UNIGRAM));
        }
        run.clear();
        *self.get_mut_cjk_run() = run;
    }
}
