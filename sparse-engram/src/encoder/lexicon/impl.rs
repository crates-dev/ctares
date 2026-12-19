use super::*;

/// Interning, lookup, validation, and accounting operations for [`Lexicon`].
impl Lexicon {
    /// Creates an empty lexicon with no entries.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty [`Lexicon`] instance.
    #[inline(always)]
    #[must_use]
    pub fn new() -> Self {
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
    /// - `Result<Self, EngramError>` - Validated lexicon or [`EngramError::CorruptData`].
    pub fn from_entries(entries: Vec<LexiconEntry>) -> Result<Self, EngramError> {
        let cap: usize = Self::table_capacity(entries.len());
        let mut table: Vec<u32> = vec![EMPTY_LEXICON_SLOT; cap];
        for (expected, entry) in entries.iter().enumerate() {
            let entry_id: u32 = entry.get_id();
            if u64::from(entry_id) != (expected as u64) {
                return Err(EngramError::CorruptData(ERR_NON_CONTIGUOUS_ID.to_string()));
            }
            let mode: EncodingMode = entry.get_mode();
            let text: &str = entry.get_text().as_str();
            let hash: u64 = Self::key_hash(mode, text);
            if Self::probe_slot(&entries, &table, mode, text, hash).is_some() {
                return Err(EngramError::CorruptData(ERR_DUPLICATE_LEXICON.to_string()));
            }
            Self::insert_slot(&mut table, entry_id, hash);
        }
        Ok(Self { entries, table })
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
        let hash: u64 = Self::key_hash(mode, text);
        if let Some(existing) = Self::probe_slot(
            self.get_entries().as_slice(),
            self.get_table().as_slice(),
            mode,
            text,
            hash,
        ) {
            return existing;
        }
        let id_usize: usize = self.get_entries().len();
        let required: usize = Self::table_capacity(id_usize + 1);
        if self.get_table().len() < required {
            self.rehash(required);
        }
        let id: u32 = id_usize as u32;
        let entry: LexiconEntry = LexiconEntry::new(id, text.to_string(), mode);
        self.get_mut_entries().push(entry);
        Self::insert_slot(self.get_mut_table().as_mut_slice(), id, hash);
        id
    }

    /// Looks up the identifier for an exact `(mode, text)` pair without allocating.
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
        let hash: u64 = Self::key_hash(mode, text);
        Self::probe_slot(
            self.get_entries().as_slice(),
            self.get_table().as_slice(),
            mode,
            text,
            hash,
        )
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
        fallbacks
            .into_iter()
            .filter_map(|mode: EncodingMode| self.lookup_with_mode(text, mode))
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
        let table_bytes: usize = self.get_table().capacity() * size_of::<u32>();
        size_of::<Self>() + entry_vec + entry_strings + table_bytes
    }

    /// Returns the canonical power-of-two probe-table capacity for `count` entries at `<= 0.5` load.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of resident lexicon entries.
    ///
    /// # Returns
    ///
    /// - `usize` - Zero when empty, otherwise a power of two `>= INITIAL_LEXICON_CAP`.
    #[inline(always)]
    fn table_capacity(count: usize) -> usize {
        if count == 0 {
            0
        } else {
            (count * LOAD_FACTOR_DEN)
                .next_power_of_two()
                .max(INITIAL_LEXICON_CAP)
        }
    }

    /// Computes the deterministic 64-bit hash of a `(mode, text)` lexicon key.
    ///
    /// # Arguments
    ///
    /// - `EncodingMode` - Encoding domain tag.
    /// - `&str` - Raw UTF-8 entry text.
    ///
    /// # Returns
    ///
    /// - `u64` - Deterministic hash digest.
    #[inline(always)]
    fn key_hash(mode: EncodingMode, text: &str) -> u64 {
        let tag_byte: [u8; 1] = [mode.to_tag()];
        let state: u64 = SeededRng::hash_update(SeededRng::hash_init(), &tag_byte);
        SeededRng::hash_finish(SeededRng::hash_update(state, text.as_bytes()))
    }

    /// Probes `table` for an entry matching `(mode, text)` using linear probing with wrap-around.
    ///
    /// # Arguments
    ///
    /// - `&[LexiconEntry]` - Contiguous lexicon entries slice.
    /// - `&[u32]` - Power-of-two probe table containing entry IDs or `EMPTY_LEXICON_SLOT`.
    /// - `EncodingMode` - Expected encoding mode.
    /// - `&str` - Expected text slice.
    /// - `u64` - Precomputed digest from [`Self::key_hash`].
    ///
    /// # Returns
    ///
    /// - `Option<u32>` - Matching entry identifier, if present.
    #[inline(always)]
    fn probe_slot(
        entries: &[LexiconEntry],
        table: &[u32],
        mode: EncodingMode,
        text: &str,
        hash: u64,
    ) -> Option<u32> {
        if table.is_empty() {
            return None;
        }
        let mask: usize = table.len() - 1;
        let mut slot: usize = (hash as usize) & mask;
        loop {
            let id: u32 = table[slot];
            if id == EMPTY_LEXICON_SLOT {
                return None;
            }
            let entry: &LexiconEntry = &entries[id as usize];
            if entry.get_mode() == mode && entry.get_text() == text {
                return Some(id);
            }
            slot = (slot + 1) & mask;
        }
    }

    /// Inserts a guaranteed-absent `id` with digest `hash` into a non-full power-of-two probe table.
    ///
    /// # Arguments
    ///
    /// - `&mut [u32]` - Destination probe table with at least one `EMPTY_LEXICON_SLOT`.
    /// - `u32` - Entry identifier to store.
    /// - `u64` - Precomputed digest from [`Self::key_hash`].
    #[inline(always)]
    fn insert_slot(table: &mut [u32], id: u32, hash: u64) {
        let mask: usize = table.len() - 1;
        let mut slot: usize = (hash as usize) & mask;
        while table[slot] != EMPTY_LEXICON_SLOT {
            slot = (slot + 1) & mask;
        }
        table[slot] = id;
    }

    /// Rebuilds the probe table with `new_cap` slots by re-inserting all entries in ID order.
    ///
    /// # Arguments
    ///
    /// - `usize` - New power-of-two table capacity.
    fn rehash(&mut self, new_cap: usize) {
        let mut table: Vec<u32> = vec![EMPTY_LEXICON_SLOT; new_cap];
        for entry in self.get_entries() {
            let hash: u64 = Self::key_hash(entry.get_mode(), entry.get_text().as_str());
            Self::insert_slot(&mut table, entry.get_id(), hash);
        }
        *self.get_mut_table() = table;
    }
}
