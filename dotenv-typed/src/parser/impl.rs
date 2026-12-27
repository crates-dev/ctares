use super::*;

/// [`DotenvSink`] adapter writing parsed entries directly into an owned [`EnvConfig`] arena.
impl DotenvSink for EnvConfig {
    /// Returns whether `self` already has an active lookup index.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the lookup index is already initialized.
    #[inline(always)]
    fn is_indexed(&self) -> bool {
        let Self { index, .. } = self;
        index.get().is_some()
    }

    /// Returns mutable access to raw unindexed entries for batched pointer emission.
    ///
    /// # Returns
    ///
    /// - `&mut Vec<EnvEntry>` - Underlying entry vector.
    #[inline(always)]
    fn entries_mut(&mut self) -> &mut Vec<EnvEntry> {
        let Self { entries, .. } = self;
        entries
    }

    /// Appends a raw parsed entry directly into `self.entries` without hashing or probing.
    ///
    /// # Arguments
    ///
    /// - `usize` - Key start offset in `self.arena`.
    /// - `usize` - Key end offset in `self.arena`.
    /// - `usize` - Value start offset in `self.arena`.
    /// - `usize` - Value end offset in `self.arena`.
    #[inline(always)]
    fn push_raw_entry(
        &mut self,
        key_start: usize,
        key_end: usize,
        val_start: usize,
        val_end: usize,
    ) {
        let Self { entries, .. } = self;
        entries.push(EnvEntry {
            key_start: key_start as u32,
            key_end: key_end as u32,
            val_start: val_start as u32,
            val_end: val_end as u32,
        });
    }

    /// Marks that lazy parsing saw a potential duplicate key requiring deduplication on query.
    #[inline(always)]
    fn mark_possible_dups(&mut self) {
        let Self { possible_dups, .. } = self;
        *possible_dups = true;
    }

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
        let range: Option<(usize, usize)> = {
            let Self {
                index,
                entries,
                arena,
                ..
            } = &*self;
            if index.get().is_none() && entries.len() <= 64 {
                let target: &[u8] = var_name.as_bytes();
                let arena_bytes: &[u8] = arena.as_bytes();
                let mut found: Option<(usize, usize)> = None;
                for entry in entries.iter().rev() {
                    let k: &[u8] = unsafe {
                        arena_bytes.get_unchecked(entry.key_start as usize..entry.key_end as usize)
                    };
                    if k == target {
                        found = Some((entry.val_start as usize, entry.val_end as usize));
                        break;
                    }
                }
                found
            } else {
                self.ensure_indexed_mut();
                self.lookup_value_range(var_name)
            }
        };
        if let Some((vs, ve)) = range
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
    /// Returns whether `self` already has an active lookup index.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the lookup index is already initialized.
    #[inline(always)]
    fn is_indexed(&self) -> bool {
        let Self { index, .. } = self;
        index.get().is_some()
    }

    /// Returns mutable access to raw unindexed entries for batched pointer emission.
    ///
    /// # Returns
    ///
    /// - `&mut Vec<EnvEntry>` - Underlying entry vector.
    #[inline(always)]
    fn entries_mut(&mut self) -> &mut Vec<EnvEntry> {
        let Self { entries, .. } = self;
        entries
    }

    /// Appends a raw parsed entry directly into `self.entries` without hashing or probing.
    ///
    /// # Arguments
    ///
    /// - `usize` - Key start offset inside `self.source`.
    /// - `usize` - Key end offset inside `self.source`.
    /// - `usize` - Value start virtual offset.
    /// - `usize` - Value end virtual offset.
    #[inline(always)]
    fn push_raw_entry(
        &mut self,
        key_start: usize,
        key_end: usize,
        val_start: usize,
        val_end: usize,
    ) {
        let Self { entries, .. } = self;
        entries.push(EnvEntry {
            key_start: key_start as u32,
            key_end: key_end as u32,
            val_start: val_start as u32,
            val_end: val_end as u32,
        });
    }

    /// Marks that lazy parsing saw a potential duplicate key requiring deduplication on query.
    #[inline(always)]
    fn mark_possible_dups(&mut self) {
        let Self { possible_dups, .. } = self;
        *possible_dups = true;
    }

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
        let range: Option<(usize, usize)> = {
            let Self {
                index,
                entries,
                source,
                ..
            } = &*self;
            if index.get().is_none() && entries.len() <= 64 {
                let target: &[u8] = var_name.as_bytes();
                let src_bytes: &[u8] = source.as_bytes();
                let mut found: Option<(usize, usize)> = None;
                for entry in entries.iter().rev() {
                    let k: &[u8] = unsafe {
                        src_bytes.get_unchecked(entry.key_start as usize..entry.key_end as usize)
                    };
                    if k == target {
                        found = Some((entry.val_start as usize, entry.val_end as usize));
                        break;
                    }
                }
                found
            } else {
                self.ensure_indexed_mut();
                self.lookup_value_range(var_name)
            }
        };
        if let Some((vs, ve)) = range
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
    /// only when values contain escape sequences or `$VAR` interpolations, and the hash index
    /// is built lazily on first lookup or `$VAR` reference.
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
        let est_entries: usize = if content.is_empty() {
            0
        } else {
            (content.len() / 36).clamp(8, 256)
        };
        let mut view: Self = Self {
            source: content,
            expanded: String::new(),
            entries: Vec::with_capacity(est_entries),
            index: OnceLock::new(),
            possible_dups: false,
        };
        parse_dotenv_into_sink(content, 0, &mut view)?;
        Ok(view)
    }

    /// Returns the lazily materialized lookup index for `self`.
    ///
    /// # Returns
    ///
    /// - `&LazyIndex` - Active lookup index and optional deduplicated entry list.
    #[inline(always)]
    fn get_or_init_index(&self) -> &LazyIndex {
        let Self {
            source,
            entries,
            index,
            possible_dups,
            ..
        } = self;
        index.get_or_init(|| {
            Box::new(build_lazy_index(
                source.as_bytes(),
                entries.as_slice(),
                *possible_dups,
            ))
        })
    }

    /// Materializes `self.index` and collapses any duplicate entries into `self.entries` in place.
    #[inline(always)]
    fn ensure_indexed_mut(&mut self) {
        let Self {
            source,
            entries,
            index,
            possible_dups,
            ..
        } = self;
        if index.get_mut().is_none() {
            let mut built: LazyIndex =
                build_lazy_index(source.as_bytes(), entries.as_slice(), true);
            if let Some(dedup) = built.dedup_entries.take() {
                *entries = dedup;
            }
            *possible_dups = false;
            let _: Result<(), Box<LazyIndex>> = index.set(Box::new(built));
        }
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
            source, entries, ..
        } = self;
        if entries.is_empty() {
            return None;
        }
        let idx: &LazyIndex = self.get_or_init_index();
        let slice: &[EnvEntry] = match &idx.dedup_entries {
            Some(dedup) => dedup.as_slice(),
            None => entries.as_slice(),
        };
        lookup_buckets_exact(source.as_bytes(), slice, &idx.buckets, key.as_bytes())
    }

    /// Inserts or updates a parsed entry in `self` once eagerly indexed.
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
            index,
            ..
        } = self;
        let lazy: &mut LazyIndex = unsafe { index.get_mut().unwrap_unchecked() };
        upsert_buckets_exact(
            source.as_bytes(),
            entries,
            &mut lazy.buckets,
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
        let Self {
            entries,
            possible_dups,
            ..
        } = self;
        if !*possible_dups {
            return entries.len();
        }
        let idx: &LazyIndex = self.get_or_init_index();
        match &idx.dedup_entries {
            Some(dedup) => dedup.len(),
            None => entries.len(),
        }
    }

    /// Returns whether zero entries were parsed.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when empty.
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        let Self { entries, .. } = self;
        entries.len() == 0
    }

    /// Returns borrowed slices of all parsed keys in insertion order.
    ///
    /// # Returns
    ///
    /// - `Vec<&'a str>` - Borrowed key slices referencing the original input `&'a str`.
    #[inline]
    pub fn keys(&self) -> Vec<&'a str> {
        let Self {
            source,
            entries,
            possible_dups,
            ..
        } = self;
        let slice: &[EnvEntry] = if *possible_dups {
            let idx: &LazyIndex = self.get_or_init_index();
            match &idx.dedup_entries {
                Some(dedup) => dedup.as_slice(),
                None => entries.as_slice(),
            }
        } else {
            entries.as_slice()
        };
        let count: usize = slice.len();
        let mut out: Vec<&'a str> = Vec::with_capacity(count);
        let dst: *mut &'a str = out.as_mut_ptr();
        let mut i: usize = 0;
        while i < count {
            let entry: &EnvEntry = unsafe { slice.get_unchecked(i) };
            unsafe {
                dst.add(i)
                    .write(source.get_unchecked(entry.key_start as usize..entry.key_end as usize));
            }
            i += 1;
        }
        unsafe {
            out.set_len(count);
        }
        out
    }

    /// Materializes all entries into an owned `BTreeMap<String, String>`.
    ///
    /// Deduplicates via the lazy index when duplicate keys were observed so overwritten entries
    /// do not allocate throwaway strings or perform redundant tree insertions.
    ///
    /// # Returns
    ///
    /// - `BTreeMap<String, String>` - Ordered map of all parsed key-value pairs.
    pub fn to_btree_map(&self) -> BTreeMap<String, String> {
        let Self {
            source,
            entries,
            possible_dups,
            ..
        } = self;
        let slice: &[EnvEntry] = if *possible_dups {
            let idx: &LazyIndex = self.get_or_init_index();
            match &idx.dedup_entries {
                Some(dedup) => dedup.as_slice(),
                None => entries.as_slice(),
            }
        } else {
            entries.as_slice()
        };
        let mut map: BTreeMap<String, String> = BTreeMap::new();
        for entry in slice {
            let k: String =
                unsafe { source.get_unchecked(entry.key_start as usize..entry.key_end as usize) }
                    .to_owned();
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

    /// Scans raw `.env` bytes directly into caller-owned borrowed `(key, value)` byte slices using SIMD.
    ///
    /// Avoids intermediate `EnvEntry`, `OnceLock`, and hash-index allocations by writing borrowed
    /// `&'a [u8]` pairs directly into `out`'s reusable storage.
    ///
    /// # Arguments
    ///
    /// - `&'a [u8]` - Raw `.env` byte buffer to borrow and scan.
    /// - `&mut Vec<(&'a [u8], &'a [u8])>` - Reusable output vector cleared before populating.
    ///
    /// # Returns
    ///
    /// - `Result<(), EnvError>` - `Ok(())` on success or syntax error.
    #[inline]
    pub fn parse_bytes_into<'a>(
        input: &'a [u8],
        out: &mut Vec<(&'a [u8], &'a [u8])>,
    ) -> Result<(), EnvError> {
        parse_bytes_into_slice(input, out)
    }
}
