use super::*;

/// [`DotenvSink`] adapter writing parsed entries directly into an owned [`EnvConfig`] arena.
impl DotenvSink for EnvConfig {
    /// Returns the current end offset of `self.arena`.
    ///
    /// # Returns
    ///
    /// - `usize` - Byte length of `self.arena`.
    #[inline(always)]
    fn expanded_pos(&self) -> usize {
        let Self { arena, .. } = self;
        arena.len()
    }

    /// Appends a literal UTF-8 fragment directly into `self.arena`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Literal UTF-8 fragment to append.
    #[inline(always)]
    fn push_expanded_str(&mut self, fragment: &str) {
        let Self { arena, .. } = self;
        arena.push_str(fragment);
    }

    /// Resolves `var_name` in `self` and extends `self.arena` in place without temporary allocations.
    ///
    /// # Arguments
    ///
    /// - `&str` - Variable name to resolve.
    /// - `bool` - When `true`, rejects empty values (for `${VAR:-default}`).
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if a matching value was appended.
    #[inline(always)]
    fn append_var(&mut self, var_name: &str, non_empty_only: bool) -> bool {
        if let Some((vs, ve)) = self.lookup_value_range(var_name)
            && (!non_empty_only || vs < ve)
        {
            let Self { arena, .. } = self;
            unsafe {
                arena.as_mut_vec().extend_from_within(vs..ve);
            }
            return true;
        }
        false
    }

    /// Upserts a parsed `(key, value)` arena range into `self`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Key start offset in `self.arena`.
    /// - `usize` - Key end offset in `self.arena`.
    /// - `usize` - Value start offset in `self.arena`.
    /// - `usize` - Value end offset in `self.arena`.
    #[inline(always)]
    fn upsert_entry(&mut self, key_start: usize, key_end: usize, val_start: usize, val_end: usize) {
        self.upsert_arena_entry(key_start, key_end, val_start, val_end);
    }
}

/// [`DotenvSink`] adapter populating a zero-copy [`EnvView`] without copying raw input bytes.
impl<'a> DotenvSink for EnvView<'a> {
    /// Returns the virtual offset `source.len() + expanded.len()` for the next expanded value.
    ///
    /// # Returns
    ///
    /// - `usize` - Next virtual byte offset inside `expanded`.
    #[inline(always)]
    fn expanded_pos(&self) -> usize {
        let Self {
            source, expanded, ..
        } = self;
        source.len() + expanded.len()
    }

    /// Appends a literal UTF-8 fragment into `self.expanded`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Literal UTF-8 fragment to append.
    #[inline(always)]
    fn push_expanded_str(&mut self, fragment: &str) {
        let Self { expanded, .. } = self;
        expanded.push_str(fragment);
    }

    /// Resolves `var_name` in `self` and appends its bytes directly into `self.expanded`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Variable name to resolve.
    /// - `bool` - When `true`, rejects empty values (for `${VAR:-default}`).
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if a matching value was appended.
    #[inline(always)]
    fn append_var(&mut self, var_name: &str, non_empty_only: bool) -> bool {
        if let Some((vs, ve)) = self.lookup_value_range(var_name)
            && (!non_empty_only || vs < ve)
        {
            let Self {
                source, expanded, ..
            } = self;
            let src_len: usize = source.len();
            if vs < src_len {
                expanded.push_str(unsafe { source.get_unchecked(vs..ve) });
            } else {
                let lo: usize = vs - src_len;
                let hi: usize = ve - src_len;
                unsafe {
                    expanded.as_mut_vec().extend_from_within(lo..hi);
                }
            }
            return true;
        }
        false
    }

    /// Upserts a parsed `(key, value)` virtual byte range into `self`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Key start offset inside `self.source`.
    /// - `usize` - Key end offset inside `self.source`.
    /// - `usize` - Value start virtual offset (`< source.len()` or inside `expanded`).
    /// - `usize` - Value end virtual offset.
    #[inline(always)]
    fn upsert_entry(&mut self, key_start: usize, key_end: usize, val_start: usize, val_end: usize) {
        self.upsert_view_entry(key_start, key_end, val_start, val_end);
    }
}

/// Zero-copy borrowed lookup, iteration, and conversion methods for [`EnvView`].
impl<'a> EnvView<'a> {
    /// Parses `.env` text directly into a zero-copy [`EnvView`] borrowing `content`.
    ///
    /// Avoids copying raw input bytes into a heap arena; heap string storage is allocated
    /// only when values contain escape sequences or `$VAR` interpolations.
    ///
    /// # Arguments
    ///
    /// - `&'a str` - Raw `.env` text slice to borrow and parse.
    ///
    /// # Returns
    ///
    /// - `Result<Self, EnvError>` - Zero-copy view or syntax error.
    #[inline]
    pub fn parse(content: &'a str) -> Result<Self, EnvError> {
        let est_entries: usize = (content.len() / 36).clamp(8, 256);
        let buckets: BucketTable = if est_entries <= INLINE_TAG_CAP {
            BucketTable::InlineTags([0u8; INLINE_TAG_CAP])
        } else {
            let table_cap: usize = (est_entries * 2).next_power_of_two();
            BucketTable::Heap(vec![0u32; table_cap])
        };
        let mut view: Self = Self {
            source: content,
            expanded: String::new(),
            entries: EntryStore::with_capacity(est_entries),
            buckets,
        };
        parse_dotenv_into_sink(content, 0, &mut view)?;
        Ok(view)
    }

    /// Resolves the virtual value byte range `(val_start, val_end)` for `key`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Exact key name to locate.
    ///
    /// # Returns
    ///
    /// - `Option<(usize, usize)>` - Virtual value byte range if present.
    #[inline(always)]
    pub(crate) fn lookup_value_range(&self, key: &str) -> Option<(usize, usize)> {
        let Self {
            source,
            entries,
            buckets,
            ..
        } = self;
        lookup_buckets_exact(source.as_bytes(), entries, buckets, key.as_bytes())
    }

    /// Inserts or updates a parsed entry in `self`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Key start byte offset inside `self.source`.
    /// - `usize` - Key end byte offset inside `self.source`.
    /// - `usize` - Value start virtual byte offset.
    /// - `usize` - Value end virtual byte offset.
    #[inline(always)]
    pub(crate) fn upsert_view_entry(
        &mut self,
        key_start: usize,
        key_end: usize,
        val_start: usize,
        val_end: usize,
    ) {
        let Self {
            source,
            entries,
            buckets,
            ..
        } = self;
        upsert_buckets_exact(
            source.as_bytes(),
            entries,
            buckets,
            key_start,
            key_end,
            val_start,
            val_end,
        );
    }

    /// Resolves a virtual value range `(vs, ve)` into a borrowed string slice.
    ///
    /// # Arguments
    ///
    /// - `usize` - Virtual start offset.
    /// - `usize` - Virtual end offset.
    ///
    /// # Returns
    ///
    /// - `&str` - Borrowed value slice from `self.source` or `self.expanded`.
    #[inline(always)]
    fn slice_value(&self, vs: usize, ve: usize) -> &str {
        let Self {
            source, expanded, ..
        } = self;
        let src_len: usize = source.len();
        if vs < src_len {
            unsafe { source.get_unchecked(vs..ve) }
        } else {
            unsafe { expanded.get_unchecked(vs - src_len..ve - src_len) }
        }
    }

    /// Looks up a key and returns its borrowed value slice in O(1).
    ///
    /// # Arguments
    ///
    /// - `&str` - Environment variable name.
    ///
    /// # Returns
    ///
    /// - `Option<&str>` - Borrowed value slice if present.
    #[inline(always)]
    pub fn get(&self, key: &str) -> Option<&str> {
        let (vs, ve): (usize, usize) = self.lookup_value_range(key)?;
        Some(self.slice_value(vs, ve))
    }

    /// Returns the number of unique parsed entries.
    ///
    /// # Returns
    ///
    /// - `usize` - Entry count.
    #[inline(always)]
    pub fn len(&self) -> usize {
        let Self { entries, .. } = self;
        entries.len()
    }

    /// Returns whether zero entries were parsed.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when empty.
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns borrowed slices of all parsed keys in insertion order.
    ///
    /// # Returns
    ///
    /// - `Vec<&'a str>` - Borrowed key slices referencing the original input `&'a str`.
    #[inline]
    pub fn keys(&self) -> Vec<&'a str> {
        let Self {
            source, entries, ..
        } = self;
        let slice: &[EnvEntry] = entries.as_slice();
        let mut out: Vec<&'a str> = Vec::with_capacity(slice.len());
        for entry in slice {
            out.push(unsafe {
                source.get_unchecked(entry.key_start as usize..entry.key_end as usize)
            });
        }
        out
    }

    /// Materializes all entries into an owned `BTreeMap<String, String>`.
    ///
    /// # Returns
    ///
    /// - `BTreeMap<String, String>` - Ordered map of all parsed key-value pairs.
    pub fn to_btree_map(&self) -> BTreeMap<String, String> {
        let Self {
            source, entries, ..
        } = self;
        let mut map: BTreeMap<String, String> = BTreeMap::new();
        for entry in entries.as_slice() {
            let k: String = source[entry.key_start as usize..entry.key_end as usize].to_owned();
            let v: String = self
                .slice_value(entry.val_start as usize, entry.val_end as usize)
                .to_owned();
            map.insert(k, v);
        }
        map
    }
}

/// Stateless `.env` document parsing methods for [`DotenvParser`].
impl DotenvParser {
    /// Parses a `.env` document into an ordered map of key-value pairs.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw `.env` text content.
    ///
    /// # Returns
    ///
    /// - `Result<BTreeMap<String, String>, EnvError>` - Parsed key-value map or syntax error.
    pub fn parse_dotenv(content: &str) -> Result<BTreeMap<String, String>, EnvError> {
        let view: EnvView<'_> = EnvView::parse(content)?;
        Ok(view.to_btree_map())
    }

    /// Parses a `.env` document into a zero-copy [`EnvView`] borrowing `content`.
    ///
    /// # Arguments
    ///
    /// - `&'a str` - Raw `.env` text content.
    ///
    /// # Returns
    ///
    /// - `Result<EnvView<'a>, EnvError>` - Zero-copy borrowed view or syntax error.
    #[inline(always)]
    pub fn parse_view<'a>(content: &'a str) -> Result<EnvView<'a>, EnvError> {
        EnvView::parse(content)
    }
}
