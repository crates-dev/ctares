use super::*;

/// Interning, lookup, validation, and accounting operations for [`Lexicon`].
impl Lexicon {
    /// Creates an empty lexicon with no entries.
    #[inline(always)]
    #[must_use]
    pub fn empty() -> Self {
        Self::default()
    }

    /// Reconstructs a lexicon from entries after verifying contiguous IDs `0..len` and uniqueness.
    ///
    /// # Arguments
    ///
    /// - `Vec<LexiconEntry>` - Ordered lexicon entries whose IDs must equal their slice indices.
    ///
    /// # Returns
    ///
    /// - `EngramResult<Self>` - Validated lexicon or [`EngramError::CorruptData`].
    pub fn from_entries(entries: Vec<LexiconEntry>) -> EngramResult<Self> {
        let mut index: BTreeMap<(EncodingMode, String), u32> = BTreeMap::new();
        for (expected, entry) in entries.iter().enumerate() {
            let entry_id: u32 = entry.get_id();
            if u64::from(entry_id) != (expected as u64) {
                return Err(EngramError::CorruptData(ERR_NON_CONTIGUOUS_ID.to_string()));
            }
            let key: (EncodingMode, String) = (entry.get_mode(), entry.get_text().clone());
            if index.insert(key, entry_id).is_some() {
                return Err(EngramError::CorruptData(ERR_DUPLICATE_LEXICON.to_string()));
            }
        }
        Ok(Self { entries, index })
    }

    /// Interns `(mode, text)` and returns its existing or newly assigned contiguous `u32` ID.
    ///
    /// # Arguments
    ///
    /// - `&str` - String to intern verbatim.
    /// - `EncodingMode` - Encoding mode qualifying the string.
    ///
    /// # Returns
    ///
    /// - `u32` - Stable identifier for `(mode, text)`.
    pub fn intern(&mut self, text: &str, mode: EncodingMode) -> u32 {
        let key: (EncodingMode, String) = (mode, text.to_string());
        if let Some(&existing) = self.get_index().get(&key) {
            return existing;
        }
        let id: u32 = self.get_entries().len() as u32;
        let entry: LexiconEntry = LexiconEntry::new(id, text.to_string(), mode);
        self.get_mut_entries().push(entry);
        self.get_mut_index().insert(key, id);
        id
    }

    /// Looks up the identifier for an exact `(mode, text)` pair.
    ///
    /// # Arguments
    ///
    /// - `&str` - Exact string to find.
    /// - `EncodingMode` - Encoding mode to match.
    ///
    /// # Returns
    ///
    /// - `Option<u32>` - Matching identifier if present.
    #[inline(always)]
    #[must_use]
    pub fn lookup_with_mode(&self, text: &str, mode: EncodingMode) -> Option<u32> {
        let key: (EncodingMode, String) = (mode, text.to_string());
        self.get_index().get(&key).copied()
    }

    /// Looks up `text`, preferring [`EncodingMode::Symbol`] and falling back to the lowest ID.
    ///
    /// # Arguments
    ///
    /// - `&str` - Exact string to find.
    ///
    /// # Returns
    ///
    /// - `Option<u32>` - Preferred identifier if present in any mode.
    #[must_use]
    pub fn lookup(&self, text: &str) -> Option<u32> {
        if let Some(symbol_id) = self.lookup_with_mode(text, EncodingMode::Symbol) {
            return Some(symbol_id);
        }
        let fallbacks: [EncodingMode; 3] = [
            EncodingMode::Text,
            EncodingMode::Category,
            EncodingMode::ScalarChannel,
        ];
        let index: &BTreeMap<(EncodingMode, String), u32> = self.get_index();
        fallbacks
            .into_iter()
            .filter_map(|mode: EncodingMode| index.get(&(mode, text.to_string())).copied())
            .min()
    }

    /// Returns the lexicon entry for `id`, if it exists.
    ///
    /// # Arguments
    ///
    /// - `u32` - Entry identifier.
    ///
    /// # Returns
    ///
    /// - `Option<&LexiconEntry>` - Borrowed entry when in bounds.
    #[inline(always)]
    #[must_use]
    pub fn get(&self, id: u32) -> Option<&LexiconEntry> {
        self.get_entries().get(id as usize)
    }

    /// Resolves `id` back to its stored UTF-8 text slice, if present.
    ///
    /// # Arguments
    ///
    /// - `u32` - Entry identifier.
    ///
    /// # Returns
    ///
    /// - `Option<&str>` - Borrowed string slice when in bounds.
    #[inline(always)]
    #[must_use]
    pub fn resolve(&self, id: u32) -> Option<&str> {
        self.get(id)
            .map(|entry: &LexiconEntry| entry.get_text().as_str())
    }

    /// Returns the number of interned entries.
    ///
    /// # Returns
    ///
    /// - `usize` - Total entry count.
    #[inline(always)]
    #[must_use]
    pub fn len(&self) -> usize {
        self.get_entries().len()
    }

    /// Returns `true` when the lexicon contains no entries.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether the lexicon is empty.
    #[inline(always)]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.get_entries().is_empty()
    }

    /// Estimates the resident heap and stack footprint of this lexicon in bytes.
    ///
    /// # Returns
    ///
    /// - `usize` - Approximate allocated memory size in bytes.
    #[must_use]
    pub fn estimated_ram_bytes(&self) -> usize {
        let entries: &Vec<LexiconEntry> = self.get_entries();
        let entry_vec: usize = entries.capacity() * size_of::<LexiconEntry>();
        let entry_strings: usize = entries
            .iter()
            .map(|entry: &LexiconEntry| entry.get_text().capacity())
            .sum();
        let index: &BTreeMap<(EncodingMode, String), u32> = self.get_index();
        let index_strings: usize = index
            .keys()
            .map(|(_, text): &(EncodingMode, String)| text.capacity())
            .sum();
        let index_nodes: usize = index.len()
            * (size_of::<(EncodingMode, String)>() + size_of::<u32>() + INDEX_ENTRY_OVERHEAD);
        size_of::<Self>() + entry_vec + entry_strings + index_nodes + index_strings
    }
}
