use super::*;

/// Default empty inline entry store for [`EntryStore`].
impl Default for EntryStore {
    /// Creates an empty zero-allocation inline entry buffer.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty inline entry store.
    #[inline(always)]
    fn default() -> Self {
        Self {
            items: [EnvEntry::default(); INLINE_ENTRY_CAP],
            inline_len: 0,
            heap: Vec::new(),
        }
    }
}

/// Inline/heap entry access and promotion methods for [`EntryStore`].
impl EntryStore {
    /// Creates an [`EntryStore`] pre-sized for `cap` expected entries.
    ///
    /// # Arguments
    ///
    /// - `usize` - Estimated number of entries.
    ///
    /// # Returns
    ///
    /// - `Self` - Inline store when `cap <= 16`, or preallocated heap capacity.
    #[inline(always)]
    pub(crate) fn with_capacity(cap: usize) -> Self {
        let heap: Vec<EnvEntry> = if cap <= INLINE_ENTRY_CAP {
            Vec::new()
        } else {
            Vec::with_capacity(cap)
        };
        Self {
            items: [EnvEntry::default(); INLINE_ENTRY_CAP],
            inline_len: 0,
            heap,
        }
    }

    /// Returns the number of stored entries.
    ///
    /// # Returns
    ///
    /// - `usize` - Active entry count.
    #[inline(always)]
    pub(crate) fn len(&self) -> usize {
        let Self {
            inline_len, heap, ..
        } = self;
        if heap.is_empty() {
            *inline_len
        } else {
            heap.len()
        }
    }

    /// Returns a contiguous slice view over all stored entries.
    ///
    /// # Returns
    ///
    /// - `&[EnvEntry]` - Active entry slice.
    #[inline(always)]
    pub(crate) fn as_slice(&self) -> &[EnvEntry] {
        let Self {
            items,
            inline_len,
            heap,
        } = self;
        if heap.is_empty() {
            unsafe { items.get_unchecked(..*inline_len) }
        } else {
            heap.as_slice()
        }
    }

    /// Returns a mutable entry reference at index `idx` without bounds checking.
    ///
    /// # Arguments
    ///
    /// - `usize` - Valid entry index (`< self.len()`).
    ///
    /// # Returns
    ///
    /// - `&mut EnvEntry` - Mutable reference to the entry.
    #[inline(always)]
    pub(crate) unsafe fn get_unchecked_mut(&mut self, idx: usize) -> &mut EnvEntry {
        let Self { items, heap, .. } = self;
        if heap.is_empty() {
            unsafe { items.get_unchecked_mut(idx) }
        } else {
            unsafe { heap.get_unchecked_mut(idx) }
        }
    }

    /// Appends `entry`, promoting from inline storage to heap on the 17th entry.
    ///
    /// # Arguments
    ///
    /// - `EnvEntry` - Entry to append.
    #[inline(always)]
    pub(crate) fn push(&mut self, entry: EnvEntry) {
        let Self {
            items,
            inline_len,
            heap,
        } = self;
        if heap.is_empty() {
            if *inline_len < INLINE_ENTRY_CAP {
                unsafe {
                    *items.get_unchecked_mut(*inline_len) = entry;
                }
                *inline_len += 1;
                return;
            }
            heap.reserve(INLINE_ENTRY_CAP * 2);
            heap.extend_from_slice(items);
        }
        heap.push(entry);
    }
}

/// Default empty inline tag table for [`BucketTable`].
impl Default for BucketTable {
    /// Creates a zeroed 32-byte inline SIMD tag array without heap allocation.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty inline tag table.
    #[inline(always)]
    fn default() -> Self {
        Self::InlineTags([0u8; INLINE_TAG_CAP])
    }
}

/// Default empty inline prefix for [`KeyPrefix`].
impl Default for KeyPrefix {
    /// Creates an empty inline prefix without heap allocation.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty key prefix.
    #[inline(always)]
    fn default() -> Self {
        Self::Inline {
            buf: [0u8; INLINE_PREFIX_CAP],
            len: 0,
        }
    }
}

/// Prefix construction and byte-slice accessors for [`KeyPrefix`].
impl KeyPrefix {
    /// Builds a [`KeyPrefix`] storing up to 24 bytes inline without retaining a heap buffer.
    ///
    /// # Arguments
    ///
    /// - `String` - Prefix string.
    ///
    /// # Returns
    ///
    /// - `Self` - Inline or heap-backed key prefix.
    #[inline(always)]
    pub(crate) fn from_string(s: String) -> Self {
        let bytes: &[u8] = s.as_bytes();
        if bytes.len() <= INLINE_PREFIX_CAP {
            let mut buf: [u8; INLINE_PREFIX_CAP] = [0u8; INLINE_PREFIX_CAP];
            unsafe {
                copy_nonoverlapping(bytes.as_ptr(), buf.as_mut_ptr(), bytes.len());
            }
            return Self::Inline {
                buf,
                len: bytes.len() as u8,
            };
        }
        Self::Heap(s)
    }

    /// Returns the stored prefix as a byte slice.
    ///
    /// # Returns
    ///
    /// - `&[u8]` - Raw UTF-8 prefix bytes.
    #[inline(always)]
    pub(crate) fn as_bytes(&self) -> &[u8] {
        match self {
            Self::Inline { buf, len } => unsafe { buf.get_unchecked(..(*len as usize)) },
            Self::Heap(s) => s.as_bytes(),
        }
    }
}

/// Layering and typed extraction methods for [`EnvConfig`].
impl EnvConfig {
    /// Creates an empty [`EnvConfig`] without reading process environment variables.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty configuration map.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an [`EnvConfig`] populated from the current process environment (`std::env::vars`).
    ///
    /// # Returns
    ///
    /// - `Self` - Snapshot of process environment variables.
    pub fn from_process_env() -> Self {
        let mut cfg: Self = Self::new();
        cfg.merge_process_env();
        cfg
    }

    /// Creates an empty [`EnvConfig`] with preallocated arena and entry capacities.
    ///
    /// # Arguments
    ///
    /// - `usize` - Initial byte capacity for the string arena.
    /// - `usize` - Estimated number of distinct key-value entries.
    ///
    /// # Returns
    ///
    /// - `Self` - Preallocated empty configuration.
    #[inline(always)]
    pub(crate) fn with_capacity_hint(arena_cap: usize, entry_cap: usize) -> Self {
        let buckets: BucketTable = if entry_cap <= INLINE_TAG_CAP {
            BucketTable::InlineTags([0u8; INLINE_TAG_CAP])
        } else {
            let table_cap: usize = (entry_cap * 2).next_power_of_two();
            BucketTable::Heap(vec![0u32; table_cap])
        };
        Self {
            arena: String::with_capacity(arena_cap),
            entries: EntryStore::with_capacity(entry_cap),
            buckets,
            prefix: KeyPrefix::default(),
        }
    }

    /// Matches `needle` against 16 contiguous tag bytes, returning a 4-bit-per-lane bitmask.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to 16 readable tag bytes.
    /// - `u8` - Non-zero target tag byte.
    ///
    /// # Returns
    ///
    /// - `u64` - Bitmask with nibble `i` set to `0xf` iff `tags[i] == needle`.
    #[inline(always)]
    unsafe fn match_tags_16(tags_ptr: *const u8, needle: u8) -> u64 {
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            // SAFETY: Caller guarantees 16 readable bytes at `tags_ptr` and NEON is baseline on aarch64.
            unsafe {
                let v: uint8x16_t = vld1q_u8(tags_ptr);
                let eq: uint8x16_t = vceqq_u8(v, vdupq_n_u8(needle));
                vget_lane_u64(
                    vreinterpret_u64_u8(vshrn_n_u16(vreinterpretq_u16_u8(eq), 4)),
                    0,
                )
            }
        }
        #[cfg(target_arch = "x86_64")]
        {
            // SAFETY: Caller guarantees 16 readable bytes at `tags_ptr` and SSE2 is baseline on x86_64.
            let m16: u32 = unsafe {
                let v: __m128i = _mm_loadu_si128(tags_ptr.cast::<__m128i>());
                _mm_movemask_epi8(_mm_cmpeq_epi8(v, _mm_set1_epi8(needle as i8))) as u32
            };
            let mut mask: u64 = 0;
            let mut bits: u32 = m16;
            while bits != 0 {
                let lane: u32 = bits.trailing_zeros();
                mask |= 0xfu64 << (lane * 4);
                bits &= bits - 1;
            }
            mask
        }
        #[cfg(not(target_arch = "x86_64"))]
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        {
            let mut mask: u64 = 0;
            let mut i: usize = 0;
            while i < 16 {
                if unsafe { *tags_ptr.add(i) } == needle {
                    mask |= 0xfu64 << (i * 4);
                }
                i += 1;
            }
            mask
        }
    }

    /// Rehashes all stored entries into a power-of-two heap open-addressing bucket table.
    ///
    /// # Arguments
    ///
    /// - `usize` - New power-of-two bucket table length.
    #[cold]
    fn rehash(&mut self, new_cap: usize) {
        let Self {
            arena,
            entries,
            buckets,
            ..
        } = self;
        let cap: usize = new_cap.max(INLINE_TAG_CAP * 4).next_power_of_two();
        let mask: usize = cap - 1;
        let mut next: Vec<u32> = vec![0u32; cap];
        let arena_bytes: &[u8] = arena.as_bytes();
        let slice: &[EnvEntry] = entries.as_slice();
        let mut idx: usize = 0;
        let len: usize = slice.len();
        while idx < len {
            let entry: &EnvEntry = &slice[idx];
            let key_bytes: &[u8] = &arena_bytes[entry.key_start as usize..entry.key_end as usize];
            let hash: u64 = hash_key_bytes(key_bytes);
            let mut slot: usize = (hash as usize) & mask;
            while next[slot] != 0 {
                slot = (slot + 1) & mask;
            }
            next[slot] = (idx as u32) + 1;
            idx += 1;
        }
        *buckets = BucketTable::Heap(next);
    }

    /// Finds the entry index matching exact `key_bytes` in the 32-entry SIMD tag table.
    ///
    /// # Arguments
    ///
    /// - `&[u8; INLINE_TAG_CAP]` - 32-byte tag table.
    /// - `&[EnvEntry]` - Active entry slice.
    /// - `&[u8]` - Arena byte buffer.
    /// - `&[u8]` - Target key bytes.
    /// - `u8` - Precomputed 1-byte fingerprint of `key_bytes`.
    ///
    /// # Returns
    ///
    /// - `Option<usize>` - Matching entry index if found.
    #[inline(always)]
    fn find_in_tags_single(
        tags: &[u8; INLINE_TAG_CAP],
        entries: &[EnvEntry],
        arena_bytes: &[u8],
        key_bytes: &[u8],
        tag: u8,
    ) -> Option<usize> {
        let mut m0: u64 = unsafe { Self::match_tags_16(tags.as_ptr(), tag) };
        while m0 != 0 {
            let idx: usize = (m0.trailing_zeros() >> 2) as usize;
            m0 &= !(0xfu64 << (idx * 4));
            let entry: &EnvEntry = unsafe { entries.get_unchecked(idx) };
            if unsafe {
                arena_bytes.get_unchecked(entry.key_start as usize..entry.key_end as usize)
            } == key_bytes
            {
                return Some(idx);
            }
        }
        if entries.len() > 16 {
            let mut m1: u64 = unsafe { Self::match_tags_16(tags.as_ptr().add(16), tag) };
            while m1 != 0 {
                let rel: usize = (m1.trailing_zeros() >> 2) as usize;
                m1 &= !(0xfu64 << (rel * 4));
                let idx: usize = 16 + rel;
                let entry: &EnvEntry = unsafe { entries.get_unchecked(idx) };
                if unsafe {
                    arena_bytes.get_unchecked(entry.key_start as usize..entry.key_end as usize)
                } == key_bytes
                {
                    return Some(idx);
                }
            }
        }
        None
    }

    /// Finds the entry index matching `prefix_bytes || key_bytes` in the 32-entry SIMD tag table.
    ///
    /// # Arguments
    ///
    /// - `&[u8; INLINE_TAG_CAP]` - 32-byte tag table.
    /// - `&[EnvEntry]` - Active entry slice.
    /// - `&[u8]` - Arena byte buffer.
    /// - `&[u8]` - Non-empty prefix bytes.
    /// - `&[u8]` - Unprefixed key bytes.
    /// - `u8` - Precomputed 1-byte fingerprint of `prefix_bytes || key_bytes`.
    ///
    /// # Returns
    ///
    /// - `Option<usize>` - Matching entry index if found.
    #[inline(always)]
    fn find_in_tags_prefixed(
        tags: &[u8; INLINE_TAG_CAP],
        entries: &[EnvEntry],
        arena_bytes: &[u8],
        prefix_bytes: &[u8],
        key_bytes: &[u8],
        tag: u8,
    ) -> Option<usize> {
        let p_len: usize = prefix_bytes.len();
        let full_len: usize = p_len + key_bytes.len();
        let mut m0: u64 = unsafe { Self::match_tags_16(tags.as_ptr(), tag) };
        while m0 != 0 {
            let idx: usize = (m0.trailing_zeros() >> 2) as usize;
            m0 &= !(0xfu64 << (idx * 4));
            let entry: &EnvEntry = unsafe { entries.get_unchecked(idx) };
            let stored: &[u8] = unsafe {
                arena_bytes.get_unchecked(entry.key_start as usize..entry.key_end as usize)
            };
            if stored.len() == full_len
                && unsafe { stored.get_unchecked(..p_len) } == prefix_bytes
                && unsafe { stored.get_unchecked(p_len..) } == key_bytes
            {
                return Some(idx);
            }
        }
        if entries.len() > 16 {
            let mut m1: u64 = unsafe { Self::match_tags_16(tags.as_ptr().add(16), tag) };
            while m1 != 0 {
                let rel: usize = (m1.trailing_zeros() >> 2) as usize;
                m1 &= !(0xfu64 << (rel * 4));
                let idx: usize = 16 + rel;
                let entry: &EnvEntry = unsafe { entries.get_unchecked(idx) };
                let stored: &[u8] = unsafe {
                    arena_bytes.get_unchecked(entry.key_start as usize..entry.key_end as usize)
                };
                if stored.len() == full_len
                    && unsafe { stored.get_unchecked(..p_len) } == prefix_bytes
                    && unsafe { stored.get_unchecked(p_len..) } == key_bytes
                {
                    return Some(idx);
                }
            }
        }
        None
    }

    /// Resolves the byte range `(val_start, val_end)` in `arena` for an exact unprefixed key.
    ///
    /// # Arguments
    ///
    /// - `&str` - Exact key string to locate.
    ///
    /// # Returns
    ///
    /// - `Option<(usize, usize)>` - Value byte slice range inside `arena` if present.
    #[inline(always)]
    pub(crate) fn lookup_value_range(&self, key: &str) -> Option<(usize, usize)> {
        let Self {
            arena,
            entries,
            buckets,
            ..
        } = self;
        let slice: &[EnvEntry] = entries.as_slice();
        if slice.is_empty() {
            return None;
        }
        let arena_bytes: &[u8] = arena.as_bytes();
        let key_bytes: &[u8] = key.as_bytes();
        match buckets {
            BucketTable::InlineTags(tags) => {
                let tag: u8 = tag_single(key_bytes);
                let idx: usize =
                    Self::find_in_tags_single(tags, slice, arena_bytes, key_bytes, tag)?;
                let entry: &EnvEntry = unsafe { slice.get_unchecked(idx) };
                Some((entry.val_start as usize, entry.val_end as usize))
            }
            BucketTable::Heap(table) => {
                let hash: u64 = hash_key_bytes(key_bytes);
                let mask: usize = table.len() - 1;
                let mut slot: usize = (hash as usize) & mask;
                loop {
                    let raw: u32 = unsafe { *table.get_unchecked(slot) };
                    if raw == 0 {
                        return None;
                    }
                    let entry: &EnvEntry = unsafe { slice.get_unchecked((raw - 1) as usize) };
                    if unsafe {
                        arena_bytes.get_unchecked(entry.key_start as usize..entry.key_end as usize)
                    } == key_bytes
                    {
                        return Some((entry.val_start as usize, entry.val_end as usize));
                    }
                    slot = (slot + 1) & mask;
                }
            }
        }
    }

    /// Inserts or updates an entry whose key and value are already stored in `arena`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Start offset of the key inside `arena`.
    /// - `usize` - End offset of the key inside `arena`.
    /// - `usize` - Start offset of the value inside `arena`.
    /// - `usize` - End offset of the value inside `arena`.
    #[inline(always)]
    pub(crate) fn upsert_arena_entry(
        &mut self,
        key_start: usize,
        key_end: usize,
        val_start: usize,
        val_end: usize,
    ) {
        let rehash_to: usize = {
            let Self {
                entries, buckets, ..
            } = self;
            match buckets {
                BucketTable::InlineTags(_) => {
                    if entries.len() >= INLINE_TAG_CAP {
                        INLINE_TAG_CAP * 4
                    } else {
                        0
                    }
                }
                BucketTable::Heap(table) => {
                    if (entries.len() + 1) * 2 > table.len() {
                        table.len() * 2
                    } else {
                        0
                    }
                }
            }
        };
        if rehash_to != 0 {
            self.rehash(rehash_to);
        }
        let Self {
            arena,
            entries,
            buckets,
            ..
        } = self;
        let arena_bytes: &[u8] = arena.as_bytes();
        let key_bytes: &[u8] = unsafe { arena_bytes.get_unchecked(key_start..key_end) };
        match buckets {
            BucketTable::InlineTags(tags) => {
                let tag: u8 = tag_single(key_bytes);
                let slice: &[EnvEntry] = entries.as_slice();
                if let Some(existing_idx) =
                    Self::find_in_tags_single(tags, slice, arena_bytes, key_bytes, tag)
                {
                    let entry: &mut EnvEntry = unsafe { entries.get_unchecked_mut(existing_idx) };
                    entry.val_start = val_start as u32;
                    entry.val_end = val_end as u32;
                    return;
                }
                let idx: usize = entries.len();
                entries.push(EnvEntry {
                    key_start: key_start as u32,
                    key_end: key_end as u32,
                    val_start: val_start as u32,
                    val_end: val_end as u32,
                });
                unsafe {
                    *tags.get_unchecked_mut(idx) = tag;
                }
            }
            BucketTable::Heap(table) => {
                let key_hash: u64 = hash_key_bytes(key_bytes);
                let mask: usize = table.len() - 1;
                let mut slot: usize = (key_hash as usize) & mask;
                loop {
                    let raw: u32 = unsafe { *table.get_unchecked(slot) };
                    if raw == 0 {
                        let entry_idx: usize = entries.len();
                        entries.push(EnvEntry {
                            key_start: key_start as u32,
                            key_end: key_end as u32,
                            val_start: val_start as u32,
                            val_end: val_end as u32,
                        });
                        unsafe {
                            *table.get_unchecked_mut(slot) = (entry_idx as u32) + 1;
                        }
                        return;
                    }
                    let entry: &mut EnvEntry =
                        unsafe { entries.get_unchecked_mut((raw - 1) as usize) };
                    if unsafe {
                        arena_bytes.get_unchecked(entry.key_start as usize..entry.key_end as usize)
                    } == key_bytes
                    {
                        entry.val_start = val_start as u32;
                        entry.val_end = val_end as u32;
                        return;
                    }
                    slot = (slot + 1) & mask;
                }
            }
        }
    }

    /// Inserts or overrides a `(key, value)` pair by appending into the arena.
    ///
    /// # Arguments
    ///
    /// - `&str` - Key string slice.
    /// - `&str` - Value string slice.
    #[inline(always)]
    pub(crate) fn insert_kv(&mut self, key: &str, value: &str) {
        let (key_start, key_end, val_start, val_end): (usize, usize, usize, usize) = {
            let Self { arena, .. } = self;
            let ks: usize = arena.len();
            arena.push_str(key);
            let ke: usize = arena.len();
            arena.push_str(value);
            (ks, ke, ke, arena.len())
        };
        self.upsert_arena_entry(key_start, key_end, val_start, val_end);
    }

    /// Materializes the arena entries into a newly allocated `BTreeMap<String, String>`.
    ///
    /// # Returns
    ///
    /// - `BTreeMap<String, String>` - Ordered map of all stored key-value pairs.
    pub(crate) fn to_btree_map(&self) -> BTreeMap<String, String> {
        let Self { arena, entries, .. } = self;
        let mut map: BTreeMap<String, String> = BTreeMap::new();
        for entry in entries.as_slice() {
            let k: String = arena[entry.key_start as usize..entry.key_end as usize].to_owned();
            let v: String = arena[entry.val_start as usize..entry.val_end as usize].to_owned();
            map.insert(k, v);
        }
        map
    }

    /// Creates an [`EnvConfig`] by parsing `.env` text directly.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw `.env` content.
    ///
    /// # Returns
    ///
    /// - `Result<Self, EnvError>` - Populated config or syntax error.
    #[inline]
    pub fn from_dotenv_str(content: &str) -> Result<Self, EnvError> {
        let est_entries: usize = (content.len() / 24).clamp(8, 256);
        let arena_cap: usize = content.len() + (content.len() >> 2);
        let mut cfg: Self = Self::with_capacity_hint(arena_cap, est_entries);
        parse_dotenv_into(content, &mut cfg)?;
        Ok(cfg)
    }

    /// Sets an automatic key prefix applied to all subsequent lookups (e.g. `"APP_"`).
    ///
    /// # Arguments
    ///
    /// - `S` - Key prefix string.
    ///
    /// # Returns
    ///
    /// - `Self` - Updated configuration.
    #[inline(always)]
    pub fn with_prefix<S>(self, prefix: S) -> Self
    where
        S: Into<String>,
    {
        let stored: KeyPrefix = KeyPrefix::from_string(prefix.into());
        Self {
            prefix: stored,
            ..self
        }
    }

    /// Merges all key-value pairs from a `.env` file on disk into `self` (overwriting existing keys).
    ///
    /// # Arguments
    ///
    /// - `&Path` - Path to `.env` file.
    ///
    /// # Returns
    ///
    /// - `Result<&mut Self, EnvError>` - Mutable reference to `self` or I/O / syntax error.
    pub fn merge_dotenv_file(&mut self, path: &Path) -> Result<&mut Self, EnvError> {
        let content: String =
            fs::read_to_string(path).map_err(|e: io::Error| EnvError::Io(e.to_string()))?;
        parse_dotenv_into(&content, self)?;
        Ok(self)
    }

    /// Merges current OS environment variables on top of loaded `.env` defaults.
    ///
    /// # Returns
    ///
    /// - `&mut Self` - Mutable reference for chaining.
    pub fn merge_process_env(&mut self) -> &mut Self {
        for (k, v) in env::vars() {
            self.insert_kv(&k, &v);
        }
        self
    }

    /// Inserts or overrides a single key-value pair.
    ///
    /// # Arguments
    ///
    /// - `K` - Environment variable name.
    /// - `V` - Environment variable value.
    ///
    /// # Returns
    ///
    /// - `&mut Self` - Mutable reference for chaining.
    pub fn set<K, V>(&mut self, key: K, value: V) -> &mut Self
    where
        K: Into<String>,
        V: Into<String>,
    {
        let k: String = key.into();
        let v: String = value.into();
        self.insert_kv(&k, &v);
        self
    }

    /// Probes the heap open-addressing bucket table for `full_key`.
    ///
    /// # Arguments
    ///
    /// - `&[u32]` - Power-of-two heap bucket table.
    /// - `&[u8]` - Full key bytes (including any active prefix).
    ///
    /// # Returns
    ///
    /// - `Option<&str>` - Borrowed value slice from `arena` if present.
    #[inline(always)]
    fn probe_heap_table(&self, table: &[u32], full_key: &[u8]) -> Option<&str> {
        let Self { arena, entries, .. } = self;
        let slice: &[EnvEntry] = entries.as_slice();
        let arena_bytes: &[u8] = arena.as_bytes();
        let hash: u64 = hash_key_bytes(full_key);
        let mask: usize = table.len() - 1;
        let mut slot: usize = (hash as usize) & mask;
        loop {
            let raw: u32 = unsafe { *table.get_unchecked(slot) };
            if raw == 0 {
                return None;
            }
            let entry: &EnvEntry = unsafe { slice.get_unchecked((raw - 1) as usize) };
            if unsafe {
                arena_bytes.get_unchecked(entry.key_start as usize..entry.key_end as usize)
            } == full_key
            {
                return Some(unsafe {
                    arena.get_unchecked(entry.val_start as usize..entry.val_end as usize)
                });
            }
            slot = (slot + 1) & mask;
        }
    }

    /// Resolves a key with any configured prefix and returns its borrowed value.
    ///
    /// # Arguments
    ///
    /// - `&str` - Unprefixed key name.
    ///
    /// # Returns
    ///
    /// - `Option<&str>` - Borrowed value if present.
    #[inline]
    pub fn get(&self, key: &str) -> Option<&str> {
        let Self {
            arena,
            entries,
            buckets,
            prefix,
        } = self;
        let slice: &[EnvEntry] = entries.as_slice();
        if slice.is_empty() {
            return None;
        }
        let prefix_bytes: &[u8] = prefix.as_bytes();
        let key_bytes: &[u8] = key.as_bytes();
        match buckets {
            BucketTable::InlineTags(tags) => {
                let arena_bytes: &[u8] = arena.as_bytes();
                let idx: usize = if prefix_bytes.is_empty() {
                    let tag: u8 = tag_single(key_bytes);
                    Self::find_in_tags_single(tags, slice, arena_bytes, key_bytes, tag)?
                } else {
                    let tag: u8 = tag_prefixed(prefix_bytes, key_bytes);
                    Self::find_in_tags_prefixed(
                        tags,
                        slice,
                        arena_bytes,
                        prefix_bytes,
                        key_bytes,
                        tag,
                    )?
                };
                let entry: &EnvEntry = unsafe { slice.get_unchecked(idx) };
                Some(unsafe {
                    arena.get_unchecked(entry.val_start as usize..entry.val_end as usize)
                })
            }
            BucketTable::Heap(table) => {
                if prefix_bytes.is_empty() {
                    return self.probe_heap_table(table, key_bytes);
                }
                let full_len: usize = prefix_bytes.len() + key_bytes.len();
                if full_len <= STACK_KEY_BUF_CAP {
                    let mut stack_buf: [u8; STACK_KEY_BUF_CAP] = [0u8; STACK_KEY_BUF_CAP];
                    unsafe {
                        copy_nonoverlapping(
                            prefix_bytes.as_ptr(),
                            stack_buf.as_mut_ptr(),
                            prefix_bytes.len(),
                        );
                        copy_nonoverlapping(
                            key_bytes.as_ptr(),
                            stack_buf.as_mut_ptr().add(prefix_bytes.len()),
                            key_bytes.len(),
                        );
                    }
                    return self
                        .probe_heap_table(table, unsafe { stack_buf.get_unchecked(..full_len) });
                }
                let mut heap_key: Vec<u8> = Vec::with_capacity(full_len);
                heap_key.extend_from_slice(prefix_bytes);
                heap_key.extend_from_slice(key_bytes);
                self.probe_heap_table(table, &heap_key)
            }
        }
    }

    /// Trims leading and trailing ASCII whitespace in a single byte scan.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input string slice.
    ///
    /// # Returns
    ///
    /// - `&str` - Trimmed slice.
    #[inline(always)]
    fn trim_fast(s: &str) -> &str {
        let bytes: &[u8] = s.as_bytes();
        let mut start: usize = 0;
        let mut end: usize = bytes.len();
        while start < end && unsafe { *bytes.get_unchecked(start) }.is_ascii_whitespace() {
            start += 1;
        }
        while end > start && unsafe { *bytes.get_unchecked(end - 1) }.is_ascii_whitespace() {
            end -= 1;
        }
        unsafe { s.get_unchecked(start..end) }
    }

    /// Parses an unsigned ASCII decimal integer directly from bytes without generic `FromStr` overhead.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Trimmed ASCII digit slice.
    ///
    /// # Returns
    ///
    /// - `Option<u64>` - Parsed integer or `None` on empty, non-digit, or overflow.
    #[inline(always)]
    fn parse_u64_ascii(bytes: &[u8]) -> Option<u64> {
        if bytes.is_empty() {
            return None;
        }
        let mut val: u64 = 0;
        for &b in bytes {
            let d: u8 = b.wrapping_sub(LOADER_BYTE_ZERO);
            if d > 9 {
                return None;
            }
            val = val.checked_mul(10)?.checked_add(u64::from(d))?;
        }
        Some(val)
    }

    /// Returns a required non-empty string value or [`EnvError::MissingKey`].
    ///
    /// # Arguments
    ///
    /// - `&str` - Key name.
    ///
    /// # Returns
    ///
    /// - `Result<String, EnvError>` - Owned value or missing-key error.
    pub fn require(&self, key: &str) -> Result<String, EnvError> {
        match self.get(key) {
            Some(v) if !v.is_empty() => Ok(v.to_owned()),
            _ => Err(EnvError::MissingKey(key.to_owned())),
        }
    }

    /// Returns a wrapped [`SecretString`] for a required secret key.
    ///
    /// # Arguments
    ///
    /// - `&str` - Secret key name.
    ///
    /// # Returns
    ///
    /// - `Result<SecretString, EnvError>` - Secret wrapper or missing-key error.
    pub fn require_secret(&self, key: &str) -> Result<SecretString, EnvError> {
        Ok(SecretString::new(self.require(key)?))
    }

    /// Returns a string value or `default` when absent or empty.
    ///
    /// # Arguments
    ///
    /// - `&str` - Key name.
    /// - `&str` - Fallback string.
    ///
    /// # Returns
    ///
    /// - `String` - Resolved value or fallback.
    pub fn get_or(&self, key: &str, default: &str) -> String {
        match self.get(key) {
            Some(v) if !v.is_empty() => v.to_owned(),
            _ => default.to_owned(),
        }
    }

    /// Parses a key into any [`FromStr`] type, returning `default` when absent.
    ///
    /// # Arguments
    ///
    /// - `&str` - Key name.
    /// - `T` - Fallback value when key is absent.
    ///
    /// # Returns
    ///
    /// - `Result<T, EnvError>` - Parsed value, fallback, or parse error.
    #[inline]
    pub fn parse_or<T>(&self, key: &str, default: T) -> Result<T, EnvError>
    where
        T: FromStr,
        T::Err: fmt::Display,
    {
        let Some(raw) = self.get(key) else {
            return Ok(default);
        };
        if raw.is_empty() {
            return Ok(default);
        }
        raw.parse::<T>().map_err(|e: T::Err| EnvError::ParseError {
            key: key.to_owned(),
            detail: e.to_string(),
        })
    }

    /// Parses a boolean value (`true/false/1/0/yes/no/on/off`, case-insensitive).
    ///
    /// # Arguments
    ///
    /// - `&str` - Key name.
    /// - `bool` - Fallback value when key is absent.
    ///
    /// # Returns
    ///
    /// - `Result<bool, EnvError>` - Parsed boolean or parse error.
    #[inline]
    pub fn get_bool_or(&self, key: &str, default: bool) -> Result<bool, EnvError> {
        let Some(raw) = self.get(key) else {
            return Ok(default);
        };
        let b: &[u8] = Self::trim_fast(raw).as_bytes();
        let parsed: Option<bool> = match b.len() {
            0 => return Ok(default),
            1 if b[0] == LOADER_BYTE_ONE => Some(true),
            1 if b[0] == LOADER_BYTE_ZERO => Some(false),
            2 => match u16::from_le_bytes([b[0], b[1]]) | 0x2020 {
                BOOL_ON_U16 => Some(true),
                BOOL_NO_U16 => Some(false),
                _ => None,
            },
            3 => match u32::from_le_bytes([b[0], b[1], b[2], 0]) | 0x0020_2020 {
                BOOL_YES_U32 => Some(true),
                BOOL_OFF_U32 => Some(false),
                _ => None,
            },
            4 if (u32::from_le_bytes([b[0], b[1], b[2], b[3]]) | 0x2020_2020) == BOOL_TRUE_U32 => {
                Some(true)
            }
            5 if (u32::from_le_bytes([b[0], b[1], b[2], b[3]]) | 0x2020_2020) == BOOL_FALS_U32
                && (b[4] | 0x20) == LOADER_BYTE_E =>
            {
                Some(false)
            }
            _ => None,
        };
        parsed.ok_or_else(|| EnvError::ParseError {
            key: key.to_owned(),
            detail: ERR_INVALID_BOOL.to_owned(),
        })
    }

    /// Parses a human duration (`250ms`, `5s`, `2m`, `1h`, or bare milliseconds integer).
    ///
    /// # Arguments
    ///
    /// - `&str` - Key name.
    /// - `Duration` - Fallback duration when absent.
    ///
    /// # Returns
    ///
    /// - `Result<Duration, EnvError>` - Parsed duration or parse error.
    #[inline]
    pub fn get_duration_or(&self, key: &str, default: Duration) -> Result<Duration, EnvError> {
        let Some(raw) = self.get(key) else {
            return Ok(default);
        };
        let trimmed: &str = Self::trim_fast(raw);
        let bytes: &[u8] = trimmed.as_bytes();
        let len: usize = bytes.len();
        if len == 0 {
            return Ok(default);
        }
        let last: u8 = unsafe { *bytes.get_unchecked(len - 1) };
        let parsed: Option<Duration> = if last == LOADER_BYTE_S {
            if len >= 2 && unsafe { *bytes.get_unchecked(len - 2) } == LOADER_BYTE_M {
                let num: &str = Self::trim_fast(unsafe { trimmed.get_unchecked(..len - 2) });
                Self::parse_u64_ascii(num.as_bytes()).map(Duration::from_millis)
            } else {
                let num: &str = Self::trim_fast(unsafe { trimmed.get_unchecked(..len - 1) });
                Self::parse_u64_ascii(num.as_bytes()).map(Duration::from_secs)
            }
        } else if last == LOADER_BYTE_M {
            let num: &str = Self::trim_fast(unsafe { trimmed.get_unchecked(..len - 1) });
            Self::parse_u64_ascii(num.as_bytes())
                .map(|v: u64| Duration::from_secs(v.saturating_mul(60)))
        } else if last == LOADER_BYTE_H {
            let num: &str = Self::trim_fast(unsafe { trimmed.get_unchecked(..len - 1) });
            Self::parse_u64_ascii(num.as_bytes())
                .map(|v: u64| Duration::from_secs(v.saturating_mul(3600)))
        } else {
            Self::parse_u64_ascii(bytes).map(Duration::from_millis)
        };
        parsed.ok_or_else(|| EnvError::ParseError {
            key: key.to_owned(),
            detail: ERR_INVALID_DURATION.to_owned(),
        })
    }

    /// Splits a comma-separated environment value into trimmed non-empty strings.
    ///
    /// # Arguments
    ///
    /// - `&str` - Key name.
    ///
    /// # Returns
    ///
    /// - `Vec<String>` - List of trimmed entries (empty if key is absent).
    #[inline]
    pub fn get_list(&self, key: &str) -> Vec<String> {
        let Some(raw) = self.get(key) else {
            return Vec::new();
        };
        let bytes: &[u8] = raw.as_bytes();
        let len: usize = bytes.len();
        let mut commas: usize = 0;
        let mut idx: usize = 0;
        while idx < len {
            if unsafe { *bytes.get_unchecked(idx) } == LOADER_BYTE_COMMA {
                commas += 1;
            }
            idx += 1;
        }
        let mut out: Vec<String> = Vec::with_capacity(commas + 1);
        let mut part_start: usize = 0;
        let mut p: usize = 0;
        while p <= len {
            if p == len || unsafe { *bytes.get_unchecked(p) } == LOADER_BYTE_COMMA {
                let mut s: usize = part_start;
                let mut e: usize = p;
                while s < e && unsafe { *bytes.get_unchecked(s) }.is_ascii_whitespace() {
                    s += 1;
                }
                while e > s && unsafe { *bytes.get_unchecked(e - 1) }.is_ascii_whitespace() {
                    e -= 1;
                }
                if s < e {
                    out.push(unsafe { raw.get_unchecked(s..e) }.to_owned());
                }
                part_start = p + 1;
            }
            p += 1;
        }
        out
    }

    /// Returns the total number of stored entries.
    ///
    /// # Returns
    ///
    /// - `usize` - Entry count.
    #[inline(always)]
    pub fn len(&self) -> usize {
        let Self { entries, .. } = self;
        entries.len()
    }

    /// Returns whether zero entries are stored.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when empty.
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns borrowed slices of all stored keys in insertion order.
    ///
    /// # Returns
    ///
    /// - `Vec<&str>` - Stored key names.
    #[inline]
    pub fn keys(&self) -> Vec<&str> {
        let Self { arena, entries, .. } = self;
        let slice: &[EnvEntry] = entries.as_slice();
        let mut out: Vec<&str> = Vec::with_capacity(slice.len());
        for entry in slice {
            out.push(unsafe {
                arena.get_unchecked(entry.key_start as usize..entry.key_end as usize)
            });
        }
        out
    }
}
