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
        ngram_hashes.sort_unstable();
        ngram_hashes.dedup();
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
            bigram_hashes.sort_unstable();
            bigram_hashes.dedup();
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
    #[inline(always)]
    fn is_en_negation_raw(raw: &str) -> bool {
        let lower: String = raw.to_lowercase();
        Self::is_en_negation(&lower)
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
    fn for_each_grounding_term<F>(text: &str, mut emit: F)
    where
        F: FnMut(&str, bool),
    {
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
        if token.is_ascii() {
            let len: usize = bytes.len();
            if len < ngram_len {
                out.push(SeededRng::hash_finish(SeededRng::hash_update(
                    char_state, bytes,
                )));
                return;
            }
            if len + 2 <= ASCII_NGRAM_STACK_CAP {
                let mut buf: [u8; ASCII_NGRAM_STACK_CAP] = [0; ASCII_NGRAM_STACK_CAP];
                buf[0] = CHAR_PAD as u8;
                buf[1..=len].copy_from_slice(bytes);
                buf[len + 1] = CHAR_END as u8;
                let total: usize = len + 2;
                let win_count: usize = total - ngram_len + 1;
                out.reserve(win_count);
                if ngram_len == BYTE_NGRAM_LEN {
                    for idx in 0..win_count {
                        let tri: [u8; BYTE_NGRAM_LEN] = [buf[idx], buf[idx + 1], buf[idx + 2]];
                        out.push(SeededRng::hash_finish(SeededRng::hash_update(
                            char_state, &tri,
                        )));
                    }
                } else {
                    for idx in 0..win_count {
                        out.push(SeededRng::hash_finish(SeededRng::hash_update(
                            char_state,
                            &buf[idx..idx + ngram_len],
                        )));
                    }
                }
                return;
            }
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

    /// Scans pure-ASCII `text` directly over bytes without UTF-8 decoding or CJK run checks.
    ///
    /// # Arguments
    ///
    /// - `&str` - Pure-ASCII input text (`text.is_ascii()` is `true`).
    fn scan_ascii(&mut self, text: &str) {
        let bytes: &[u8] = text.as_bytes();
        let mut word_start: Option<usize> = None;
        let mut word_needs_lower: bool = false;
        for (idx, &byte) in bytes.iter().enumerate() {
            let is_word: bool = byte.is_ascii_alphanumeric()
                || byte == b'_'
                || byte == b'-'
                || byte == b'.'
                || byte == b'\'';
            if is_word {
                if word_start.is_none() {
                    word_start = Some(idx);
                    word_needs_lower = false;
                }
                if byte.is_ascii_uppercase() {
                    word_needs_lower = true;
                }
            } else if let Some(start) = word_start.take() {
                self.ingest_word(&text[start..idx], word_needs_lower);
            }
        }
        if let Some(start) = word_start {
            self.ingest_word(&text[start..], word_needs_lower);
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
