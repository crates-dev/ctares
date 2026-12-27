use super::*;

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

    /// Returns the lazily materialized lookup index for `self`.
    ///
    /// # Returns
    ///
    /// - `&LazyIndex` - Active lookup index and optional deduplicated entry list.
    #[inline(always)]
    fn get_or_init_index(&self) -> &LazyIndex {
        let Self {
            arena,
            entries,
            index,
            possible_dups,
            ..
        } = self;
        index.get_or_init(|| {
            Box::new(build_lazy_index(
                arena.as_bytes(),
                entries.as_slice(),
                *possible_dups,
            ))
        })
    }

    /// Materializes `self.index` and collapses any duplicate entries into `self.entries` in place.
    #[inline(always)]
    pub(crate) fn ensure_indexed_mut(&mut self) {
        let Self {
            arena,
            entries,
            index,
            possible_dups,
            ..
        } = self;
        if let Some(lazy) = index.get_mut() {
            if let Some(dedup) = lazy.dedup_entries.take() {
                *entries = dedup;
            }
            *possible_dups = false;
            return;
        }
        let mut built: LazyIndex = build_lazy_index(arena.as_bytes(), entries.as_slice(), true);
        if let Some(dedup) = built.dedup_entries.take() {
            *entries = dedup;
        }
        *possible_dups = false;
        let _: Result<(), Box<LazyIndex>> = index.set(Box::new(built));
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
    pub(crate) unsafe fn match_tags_16(tags_ptr: *const u8, needle: u8) -> u64 {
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
    pub(crate) fn find_in_tags_single(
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
        let Self { arena, entries, .. } = self;
        let idx: &LazyIndex = self.get_or_init_index();
        lookup_buckets_exact(
            arena.as_bytes(),
            entries.as_slice(),
            &idx.buckets,
            key.as_bytes(),
        )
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
        self.ensure_indexed_mut();
        let Self {
            arena,
            entries,
            index,
            ..
        } = self;
        let lazy: &mut LazyIndex = unsafe { index.get_mut().unwrap_unchecked() };
        upsert_buckets_exact(
            arena.as_bytes(),
            entries,
            &mut lazy.buckets,
            key_start,
            key_end,
            val_start,
            val_end,
        );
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
        let est_entries: usize = if content.is_empty() {
            0
        } else {
            (content.len() / 36).clamp(8, 256)
        };
        let mut cfg: Self = Self {
            arena: content.to_owned(),
            entries: Vec::with_capacity(est_entries),
            index: OnceLock::new(),
            possible_dups: false,
            prefix: KeyPrefix::default(),
        };
        parse_dotenv_into_sink(content, 0, &mut cfg)?;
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
        if !self.is_empty() {
            self.ensure_indexed_mut();
        }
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
    /// - `&[EnvEntry]` - Active deduplicated entry slice.
    /// - `&[u32]` - Power-of-two heap bucket table.
    /// - `&[u8]` - Full key bytes (including any active prefix).
    ///
    /// # Returns
    ///
    /// - `Option<&str>` - Borrowed value slice from `arena` if present.
    #[inline(always)]
    fn probe_heap_table(&self, slice: &[EnvEntry], table: &[u32], full_key: &[u8]) -> Option<&str> {
        let Self { arena, .. } = self;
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
            prefix,
            ..
        } = self;
        if entries.is_empty() {
            return None;
        }
        let idx: &LazyIndex = self.get_or_init_index();
        let slice: &[EnvEntry] = match &idx.dedup_entries {
            Some(dedup) => dedup.as_slice(),
            None => entries.as_slice(),
        };
        let prefix_bytes: &[u8] = prefix.as_bytes();
        let key_bytes: &[u8] = key.as_bytes();
        match &idx.buckets {
            BucketTable::InlineTags(tags) => {
                let arena_bytes: &[u8] = arena.as_bytes();
                let entry_idx: usize = if prefix_bytes.is_empty() {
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
                let entry: &EnvEntry = unsafe { slice.get_unchecked(entry_idx) };
                Some(unsafe {
                    arena.get_unchecked(entry.val_start as usize..entry.val_end as usize)
                })
            }
            BucketTable::Heap(table) => {
                if prefix_bytes.is_empty() {
                    return self.probe_heap_table(slice, table, key_bytes);
                }
                let full_len: usize = prefix_bytes.len() + key_bytes.len();
                if full_len <= STACK_KEY_BUF_CAP {
                    let mut stack_buf: [MaybeUninit<u8>; STACK_KEY_BUF_CAP] =
                        [MaybeUninit::uninit(); STACK_KEY_BUF_CAP];
                    let buf_ptr: *mut u8 = stack_buf.as_mut_ptr().cast::<u8>();
                    unsafe {
                        copy_nonoverlapping(prefix_bytes.as_ptr(), buf_ptr, prefix_bytes.len());
                        copy_nonoverlapping(
                            key_bytes.as_ptr(),
                            buf_ptr.add(prefix_bytes.len()),
                            key_bytes.len(),
                        );
                        return self.probe_heap_table(
                            slice,
                            table,
                            from_raw_parts(buf_ptr.cast_const(), full_len),
                        );
                    }
                }
                let mut heap_key: Vec<u8> = Vec::with_capacity(full_len);
                heap_key.extend_from_slice(prefix_bytes);
                heap_key.extend_from_slice(key_bytes);
                self.probe_heap_table(slice, table, &heap_key)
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

    /// Trims trailing ASCII whitespace only from an already left-trimmed byte slice.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Left-trimmed input byte slice.
    ///
    /// # Returns
    ///
    /// - `&[u8]` - Right-trimmed byte slice.
    #[inline(always)]
    fn trim_end_bytes(bytes: &[u8]) -> &[u8] {
        let mut end: usize = bytes.len();
        while end > 0 && unsafe { *bytes.get_unchecked(end - 1) }.is_ascii_whitespace() {
            end -= 1;
        }
        unsafe { bytes.get_unchecked(..end) }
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
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn parse_u64_ascii(bytes: &[u8]) -> Option<u64> {
        let len: usize = bytes.len();
        if len == 0 {
            return None;
        }
        let ptr: *const u8 = bytes.as_ptr();
        if len <= 4 {
            let d0: u8 = unsafe { *ptr }.wrapping_sub(LOADER_BYTE_ZERO);
            if d0 > 9 {
                return None;
            }
            if len == 1 {
                return Some(u64::from(d0));
            }
            let d1: u8 = unsafe { *ptr.add(1) }.wrapping_sub(LOADER_BYTE_ZERO);
            if d1 > 9 {
                return None;
            }
            let v2: u64 = u64::from(d0) * 10 + u64::from(d1);
            if len == 2 {
                return Some(v2);
            }
            let d2: u8 = unsafe { *ptr.add(2) }.wrapping_sub(LOADER_BYTE_ZERO);
            if d2 > 9 {
                return None;
            }
            let v3: u64 = v2 * 10 + u64::from(d2);
            if len == 3 {
                return Some(v3);
            }
            let d3: u8 = unsafe { *ptr.add(3) }.wrapping_sub(LOADER_BYTE_ZERO);
            if d3 > 9 {
                return None;
            }
            return Some(v3 * 10 + u64::from(d3));
        }
        if len <= 19 {
            let mut val: u64 = 0;
            let mut i: usize = 0;
            while i + 8 <= len {
                let w: u64 = u64::from_le(unsafe { read_unaligned(ptr.add(i).cast::<u64>()) });
                let bad8: u64 = (w.wrapping_sub(0x3030_3030_3030_3030)
                    | w.wrapping_add(0x4646_4646_4646_4646))
                    & 0x8080_8080_8080_8080;
                if bad8 != 0 {
                    return None;
                }
                let mut v: u64 = w.wrapping_sub(0x3030_3030_3030_3030);
                v = (v & 0x00FF_00FF_00FF_00FF)
                    .wrapping_mul(10)
                    .wrapping_add((v >> 8) & 0x00FF_00FF_00FF_00FF);
                v = (v & 0x0000_FFFF_0000_FFFF)
                    .wrapping_mul(100)
                    .wrapping_add((v >> 16) & 0x0000_FFFF_0000_FFFF);
                v = (v & 0x0000_0000_FFFF_FFFF)
                    .wrapping_mul(10_000)
                    .wrapping_add(v >> 32);
                val = val * 100_000_000 + v;
                i += 8;
            }
            if i + 4 <= len {
                let d0: u8 = unsafe { *ptr.add(i) }.wrapping_sub(LOADER_BYTE_ZERO);
                let d1: u8 = unsafe { *ptr.add(i + 1) }.wrapping_sub(LOADER_BYTE_ZERO);
                let d2: u8 = unsafe { *ptr.add(i + 2) }.wrapping_sub(LOADER_BYTE_ZERO);
                let d3: u8 = unsafe { *ptr.add(i + 3) }.wrapping_sub(LOADER_BYTE_ZERO);
                if ((d0 > 9) | (d1 > 9)) | ((d2 > 9) | (d3 > 9)) {
                    return None;
                }
                val = val * 10_000
                    + u64::from(d0) * 1_000
                    + u64::from(d1) * 100
                    + u64::from(d2) * 10
                    + u64::from(d3);
                i += 4;
            }
            while i < len {
                let d: u8 = unsafe { *ptr.add(i) }.wrapping_sub(LOADER_BYTE_ZERO);
                if d > 9 {
                    return None;
                }
                val = val * 10 + u64::from(d);
                i += 1;
            }
            return Some(val);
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
                let num: &[u8] = Self::trim_end_bytes(unsafe { bytes.get_unchecked(..len - 2) });
                Self::parse_u64_ascii(num).map(Duration::from_millis)
            } else {
                let num: &[u8] = Self::trim_end_bytes(unsafe { bytes.get_unchecked(..len - 1) });
                Self::parse_u64_ascii(num).map(Duration::from_secs)
            }
        } else if last == LOADER_BYTE_M {
            let num: &[u8] = Self::trim_end_bytes(unsafe { bytes.get_unchecked(..len - 1) });
            Self::parse_u64_ascii(num).map(|v: u64| Duration::from_secs(v.saturating_mul(60)))
        } else if last == LOADER_BYTE_H {
            let num: &[u8] = Self::trim_end_bytes(unsafe { bytes.get_unchecked(..len - 1) });
            Self::parse_u64_ascii(num).map(|v: u64| Duration::from_secs(v.saturating_mul(3600)))
        } else {
            Self::parse_u64_ascii(bytes).map(Duration::from_millis)
        };
        parsed.ok_or_else(|| EnvError::ParseError {
            key: key.to_owned(),
            detail: ERR_INVALID_DURATION.to_owned(),
        })
    }

    /// Trims ASCII whitespace from `raw[start..end]` and appends non-empty slices into `out`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Full raw string slice.
    /// - `&[u8]` - Byte view of `raw`.
    /// - `usize` - Inclusive start byte offset.
    /// - `usize` - Exclusive end byte offset.
    /// - `&mut Vec<String>` - Output vector receiving non-empty trimmed items.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn push_trimmed_item(raw: &str, bytes: &[u8], start: usize, end: usize, out: &mut Vec<String>) {
        let mut s: usize = start;
        let mut e: usize = end;
        while s < e && unsafe { *bytes.get_unchecked(s) }.is_ascii_whitespace() {
            s += 1;
        }
        while e > s && unsafe { *bytes.get_unchecked(e - 1) }.is_ascii_whitespace() {
            e -= 1;
        }
        if s < e {
            out.push(unsafe { raw.get_unchecked(s..e) }.to_owned());
        }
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
        let mut out: Vec<String> = Vec::with_capacity((len >> 3).clamp(4, 32));
        let mut part_start: usize = 0;
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        #[cfg(target_endian = "little")]
        let mut off: usize = 0;
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        #[cfg(target_endian = "little")]
        while off + 64 <= len {
            let mut mask: u64 =
                unsafe { match_byte_64_simd(bytes.as_ptr().add(off), LOADER_BYTE_COMMA) };
            while mask != 0 {
                let comma: usize = off + (mask.trailing_zeros() as usize);
                mask &= mask - 1;
                Self::push_trimmed_item(raw, bytes, part_start, comma, &mut out);
                part_start = comma + 1;
            }
            off += 64;
        }
        let swar_comma: u64 = 0x0101_0101_0101_0101u64 * u64::from(LOADER_BYTE_COMMA);
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        #[cfg(target_endian = "little")]
        let mut scan_from: usize = off.max(part_start);
        #[cfg(not(all(
            any(target_arch = "x86_64", target_arch = "aarch64"),
            target_endian = "little"
        )))]
        let mut scan_from: usize = part_start;
        loop {
            let comma: usize = find_byte_simd(bytes, scan_from, LOADER_BYTE_COMMA, swar_comma);
            Self::push_trimmed_item(raw, bytes, part_start, comma, &mut out);
            if comma == len {
                break;
            }
            part_start = comma + 1;
            scan_from = part_start;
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

    /// Returns whether zero entries are stored.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when empty.
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        let Self { entries, .. } = self;
        entries.len() == 0
    }

    /// Returns borrowed slices of all stored keys in insertion order.
    ///
    /// # Returns
    ///
    /// - `Vec<&str>` - Stored key names.
    #[inline]
    pub fn keys(&self) -> Vec<&str> {
        let Self {
            arena,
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
        let mut out: Vec<&str> = Vec::with_capacity(count);
        let dst: *mut &str = out.as_mut_ptr();
        let mut i: usize = 0;
        while i < count {
            let entry: &EnvEntry = unsafe { slice.get_unchecked(i) };
            unsafe {
                dst.add(i)
                    .write(arena.get_unchecked(entry.key_start as usize..entry.key_end as usize));
            }
            i += 1;
        }
        unsafe {
            out.set_len(count);
        }
        out
    }
}
