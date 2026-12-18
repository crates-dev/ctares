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
    pub fn is_cjk_char(ch: char) -> bool {
        let code: u32 = u32::from(ch);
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
        let normalized: String = symbol.trim().to_lowercase();
        if normalized.is_empty() {
            return Sdr::empty(width);
        }
        let seed: u64 = self.get_config().get_seed() ^ SALT_SYMBOL;
        let base_hash: u64 = SeededRng::hash_str(seed, &normalized);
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
        let ns: String = namespace.trim().to_lowercase();
        let val: String = value.trim().to_lowercase();
        if ns.is_empty() && val.is_empty() {
            return Sdr::empty(width);
        }
        let combined: String = format!("{ns}{CATEGORY_SEP}{val}");
        let seed: u64 = self.get_config().get_seed() ^ SALT_CATEGORY;
        let base_hash: u64 = SeededRng::hash_str(seed, &combined);
        Self::hash_to_full_sdr(base_hash, width, block_size, num_blocks)
    }

    /// Encodes UTF-8 text via length-weighted unigrams, optional bigrams, and optional char n-grams.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input text to encode.
    ///
    /// # Returns
    ///
    /// - `Sdr` - Block-voted sparse block code, or empty SDR if no tokens remain or geometry is invalid.
    #[must_use]
    pub fn encode_text(&self, text: &str) -> Sdr {
        let width: u16 = self.get_sdr_config().get_width();
        let Some((_, block_size, num_blocks)) = self.geometry() else {
            return Sdr::empty(width);
        };
        let tokens: Vec<String> = Self::tokenize(text);
        if tokens.is_empty() {
            return Sdr::empty(width);
        }
        let cfg: &EncoderConfig = self.get_config();
        let sym_seed: u64 = cfg.get_seed() ^ SALT_SYMBOL;
        let char_seed: u64 = cfg.get_seed() ^ SALT_CHAR_NGRAM;
        let token_hashes: Vec<u64> = tokens
            .iter()
            .map(|token: &String| SeededRng::hash_str(sym_seed, token))
            .collect();
        let token_weights: Vec<u64> = tokens
            .iter()
            .map(|token: &String| Self::token_weight(token))
            .collect();
        let use_char: bool = cfg.get_use_char_ngrams() && num_blocks >= CHAR_BLOCK_STRIDE;
        let use_bigrams: bool = cfg.get_use_bigrams();
        let ngram_len: usize = usize::from(cfg.get_char_ngram_len().max(1));
        let modulus: u32 = u32::from(block_size);
        let ngram_hashes: Vec<u64> = if use_char {
            let mut hashes: Vec<u64> = Vec::new();
            let mut chars: Vec<char> = Vec::new();
            let mut padded: Vec<char> = Vec::new();
            for token in &tokens {
                chars.clear();
                chars.extend(token.chars());
                if chars.len() < ngram_len {
                    hashes.push(SeededRng::hash_str(char_seed, token));
                } else {
                    padded.clear();
                    padded.reserve(chars.len() + 2);
                    padded.push(CHAR_PAD);
                    padded.extend_from_slice(&chars);
                    padded.push(CHAR_END);
                    for window in padded.windows(ngram_len) {
                        let gram: String = window.iter().collect();
                        hashes.push(SeededRng::hash_str(char_seed, &gram));
                    }
                }
            }
            hashes
        } else {
            Vec::new()
        };
        let mut block_votes: Vec<u64> = vec![0; usize::from(block_size)];
        let mut bits: Vec<u16> = Vec::with_capacity(usize::from(num_blocks));
        for block_idx in 0..num_blocks {
            if use_char && block_idx.is_multiple_of(CHAR_BLOCK_STRIDE) {
                for &hash in &ngram_hashes {
                    let offset: usize =
                        usize::from(Self::hash_to_offset(hash, block_idx, block_size));
                    block_votes[offset] =
                        block_votes[offset].saturating_add(u64::from(WEIGHT_CHAR_NGRAM));
                }
            } else {
                for (idx, &hash) in token_hashes.iter().enumerate() {
                    let offset: usize =
                        usize::from(Self::hash_to_offset(hash, block_idx, block_size));
                    block_votes[offset] = block_votes[offset].saturating_add(token_weights[idx]);
                }
                if use_bigrams && token_hashes.len() >= 2 {
                    let prev_block: u16 = (block_idx + num_blocks - 1) % num_blocks;
                    for pair_idx in 0..(token_hashes.len() - 1) {
                        let off_a: u32 = u32::from(Self::hash_to_offset(
                            token_hashes[pair_idx],
                            block_idx,
                            block_size,
                        ));
                        let off_b: u32 = u32::from(Self::hash_to_offset(
                            token_hashes[pair_idx + 1],
                            prev_block,
                            block_size,
                        ));
                        let offset: usize = ((off_a + off_b) % modulus) as usize;
                        block_votes[offset] =
                            block_votes[offset].saturating_add(u64::from(WEIGHT_BIGRAM));
                    }
                }
            }
            bits.push(block_idx * block_size + Self::take_best_block_offset(&mut block_votes));
        }
        Sdr::from_bits(width, bits).unwrap_or_else(|_: EngramError| Sdr::empty(width))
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
        let seed: u64 = self.get_config().get_seed() ^ SALT_BYTES;
        let window_len: usize = if bytes.len() < BYTE_NGRAM_LEN {
            1
        } else {
            BYTE_NGRAM_LEN
        };
        let hashes: Vec<u64> = bytes
            .windows(window_len)
            .map(|window: &[u8]| SeededRng::hash_bytes(seed, window))
            .collect();
        let mut block_votes: Vec<u64> = vec![0; usize::from(block_size)];
        let mut bits: Vec<u16> = Vec::with_capacity(usize::from(num_blocks));
        for block_idx in 0..num_blocks {
            for &hash in &hashes {
                let offset: usize = usize::from(Self::hash_to_offset(hash, block_idx, block_size));
                block_votes[offset] = block_votes[offset].saturating_add(1);
            }
            bits.push(block_idx * block_size + Self::take_best_block_offset(&mut block_votes));
        }
        Sdr::from_bits(width, bits).unwrap_or_else(|_: EngramError| Sdr::empty(width))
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
        let seed: u64 = cfg.get_seed() ^ SALT_SCALAR;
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
            for sub_k in 0..sub_w {
                let block_idx: u16 = start + sub_k;
                let bucket: i128 = (value * sw + scale * i128::from(sub_k)).div_euclid(denom);
                let mut key: [u8; SCALAR_KEY_BYTES] = [0; SCALAR_KEY_BYTES];
                key[..2].copy_from_slice(&block_idx.to_le_bytes());
                key[2..].copy_from_slice(&bucket.to_le_bytes());
                let digest: u64 = SeededRng::hash_bytes(seed, &key);
                let offset: u16 = (digest % u64::from(block_size)) as u16;
                bits.push(block_idx * block_size + offset);
            }
        }
        Sdr::from_bits(width, bits).unwrap_or_else(|_: EngramError| Sdr::empty(width))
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
        let block_size: u16 = self.get_sdr_config().get_block_size();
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

    /// Returns the unigram voting weight based on script and Unicode character length.
    ///
    /// # Arguments
    ///
    /// - `&str` - Normalized token string.
    ///
    /// # Returns
    ///
    /// - `u64` - Weight (`4` for CJK/Kana tokens or length `>= 4`, `2` for `3`, `1` otherwise).
    #[inline(always)]
    fn token_weight(token: &str) -> u64 {
        let mut count: usize = 0;
        let mut has_cjk: bool = false;
        for ch in token.chars() {
            count = count.saturating_add(1);
            if Self::is_cjk_char(ch) {
                has_cjk = true;
            }
        }
        if has_cjk || count >= LONG_TOKEN_MIN_LEN {
            u64::from(WEIGHT_LONG_TOKEN)
        } else if count == MED_TOKEN_LEN {
            u64::from(WEIGHT_MED_TOKEN)
        } else {
            u64::from(WEIGHT_SHORT_TOKEN)
        }
    }

    /// Maps a base 64-bit hash and block index to an intra-block offset in `0..block_size`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Base hash digest.
    /// - `u16` - Zero-based block index.
    /// - `u16` - Non-zero block size `L`.
    ///
    /// # Returns
    ///
    /// - `u16` - Deterministic offset in `0..block_size`.
    #[inline(always)]
    fn hash_to_offset(base_hash: u64, block_idx: u16, block_size: u16) -> u16 {
        let salt: u64 = (u64::from(block_idx) + 1).wrapping_mul(BLOCK_SALT_STEP);
        (SeededRng::mix64(base_hash ^ salt) % u64::from(block_size)) as u16
    }

    /// Maps a base 64-bit hash and block index to a global bit index in `0..width`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Base hash digest.
    /// - `u16` - Zero-based block index.
    /// - `u16` - Non-zero block size `L`.
    ///
    /// # Returns
    ///
    /// - `u16` - Global bit index `block_idx * block_size + offset`.
    #[inline(always)]
    fn hash_to_block_bit(base_hash: u64, block_idx: u16, block_size: u16) -> u16 {
        block_idx * block_size + Self::hash_to_offset(base_hash, block_idx, block_size)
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
        let mut bits: Vec<u16> = Vec::with_capacity(usize::from(num_blocks));
        for block_idx in 0..num_blocks {
            bits.push(Self::hash_to_block_bit(base_hash, block_idx, block_size));
        }
        Sdr::from_bits(width, bits).unwrap_or_else(|_: EngramError| Sdr::empty(width))
    }

    /// Returns the lowest offset with the strictly highest vote and resets `votes` to zero.
    ///
    /// # Arguments
    ///
    /// - `&mut [u64]` - Non-empty per-block intra-block vote buffer with at least one positive vote, cleared in place.
    ///
    /// # Returns
    ///
    /// - `u16` - Winning intra-block offset.
    #[inline(always)]
    fn take_best_block_offset(votes: &mut [u64]) -> u16 {
        let mut best_offset: u16 = 0;
        let mut best_score: u64 = 0;
        for (offset, slot) in votes.iter_mut().enumerate() {
            let score: u64 = *slot;
            *slot = 0;
            if score > best_score {
                best_score = score;
                best_offset = offset as u16;
            }
        }
        best_offset
    }
}
