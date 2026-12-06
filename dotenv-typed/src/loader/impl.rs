use super::*;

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

    /// Creates an empty [`EnvConfig`] with preallocated arena, entry, and hash-bucket capacities.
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
        let table_cap: usize = (entry_cap.max(4) * 2).next_power_of_two();
        Self {
            arena: String::with_capacity(arena_cap),
            entries: Vec::with_capacity(entry_cap),
            buckets: vec![0u32; table_cap],
            prefix: String::new(),
        }
    }

    /// Rehashes all entries into a larger power-of-two open-addressing bucket table.
    ///
    /// # Arguments
    ///
    /// - `usize` - New power-of-two bucket table length.
    #[cold]
    fn rehash(&mut self, new_cap: usize) {
        let Self {
            entries, buckets, ..
        } = self;
        let cap: usize = new_cap.max(8).next_power_of_two();
        let mask: usize = cap - 1;
        let mut next: Vec<u32> = vec![0u32; cap];
        let mut idx: usize = 0;
        let len: usize = entries.len();
        while idx < len {
            let mut slot: usize = (entries[idx].hash as usize) & mask;
            while next[slot] != 0 {
                slot = (slot + 1) & mask;
            }
            next[slot] = (idx as u32) + 1;
            idx += 1;
        }
        *buckets = next;
    }

    /// Resolves the byte range `(val_start, val_end)` in `arena` for a key with precomputed hash.
    ///
    /// # Arguments
    ///
    /// - `&str` - Exact key string to locate.
    /// - `u64` - Precomputed FNV-1a 64-bit hash of `key`.
    ///
    /// # Returns
    ///
    /// - `Option<(usize, usize)>` - Value byte slice range inside `arena` if present.
    #[inline(always)]
    pub(crate) fn lookup_value_range(&self, key: &str, hash: u64) -> Option<(usize, usize)> {
        let Self {
            arena,
            entries,
            buckets,
            ..
        } = self;
        let cap: usize = buckets.len();
        if cap == 0 {
            return None;
        }
        let mask: usize = cap - 1;
        let arena_bytes: &[u8] = arena.as_bytes();
        let key_bytes: &[u8] = key.as_bytes();
        let mut slot: usize = (hash as usize) & mask;
        loop {
            let raw: u32 = unsafe { *buckets.get_unchecked(slot) };
            if raw == 0 {
                return None;
            }
            let entry: &EnvEntry = unsafe { entries.get_unchecked((raw - 1) as usize) };
            if unsafe { arena_bytes.get_unchecked(entry.key_start..entry.key_end) } == key_bytes {
                return Some((entry.val_start, entry.val_end));
            }
            slot = (slot + 1) & mask;
        }
    }

    /// Inserts or updates an entry whose value has already been written into `arena[val_start..val_end]`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Key string slice.
    /// - `u64` - Precomputed FNV-1a 64-bit hash of `key`.
    /// - `usize` - Start offset of the value inside `arena`.
    /// - `usize` - End offset of the value inside `arena`.
    #[inline(always)]
    pub(crate) fn upsert_arena_value(
        &mut self,
        key: &str,
        key_hash: u64,
        val_start: usize,
        val_end: usize,
    ) {
        let needs_rehash: bool = {
            let Self {
                entries, buckets, ..
            } = self;
            buckets.is_empty() || (entries.len() + 1) * 2 > buckets.len()
        };
        if needs_rehash {
            let cur_cap: usize = {
                let Self { buckets, .. } = self;
                buckets.len()
            };
            self.rehash((cur_cap * 2).max(16));
        }
        let Self {
            arena,
            entries,
            buckets,
            ..
        } = self;
        let mask: usize = buckets.len() - 1;
        let key_bytes: &[u8] = key.as_bytes();
        let mut slot: usize = (key_hash as usize) & mask;
        loop {
            let raw: u32 = unsafe { *buckets.get_unchecked(slot) };
            if raw == 0 {
                let key_start: usize = arena.len();
                arena.push_str(key);
                let key_end: usize = arena.len();
                let entry_idx: usize = entries.len();
                entries.push(EnvEntry {
                    key_start,
                    key_end,
                    val_start,
                    val_end,
                    hash: key_hash,
                });
                unsafe {
                    *buckets.get_unchecked_mut(slot) = (entry_idx as u32) + 1;
                }
                return;
            }
            let entry: &mut EnvEntry = unsafe { entries.get_unchecked_mut((raw - 1) as usize) };
            if unsafe {
                arena
                    .as_bytes()
                    .get_unchecked(entry.key_start..entry.key_end)
            } == key_bytes
            {
                entry.val_start = val_start;
                entry.val_end = val_end;
                return;
            }
            slot = (slot + 1) & mask;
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
        let key_hash: u64 = hash_key_bytes(key.as_bytes());
        let (val_start, val_end): (usize, usize) = {
            let Self { arena, .. } = self;
            let start: usize = arena.len();
            arena.push_str(value);
            (start, arena.len())
        };
        self.upsert_arena_value(key, key_hash, val_start, val_end);
    }

    /// Materializes the arena entries into a newly allocated `BTreeMap<String, String>`.
    ///
    /// # Returns
    ///
    /// - `BTreeMap<String, String>` - Ordered map of all stored key-value pairs.
    pub(crate) fn to_btree_map(&self) -> BTreeMap<String, String> {
        let Self { arena, entries, .. } = self;
        let mut map: BTreeMap<String, String> = BTreeMap::new();
        for entry in entries {
            let k: String = arena[entry.key_start..entry.key_end].to_owned();
            let v: String = arena[entry.val_start..entry.val_end].to_owned();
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
        let mut cfg: Self = Self::with_capacity_hint(content.len(), est_entries);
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
    pub fn with_prefix<S>(self, prefix: S) -> Self
    where
        S: Into<String>,
    {
        Self {
            prefix: prefix.into(),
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
        let cap: usize = buckets.len();
        if cap == 0 {
            return None;
        }
        let mask: usize = cap - 1;
        let arena_bytes: &[u8] = arena.as_bytes();
        let key_bytes: &[u8] = key.as_bytes();
        if prefix.is_empty() {
            let hash: u64 = hash_key_bytes(key_bytes);
            let mut slot: usize = (hash as usize) & mask;
            loop {
                let raw: u32 = unsafe { *buckets.get_unchecked(slot) };
                if raw == 0 {
                    return None;
                }
                let entry: &EnvEntry = unsafe { entries.get_unchecked((raw - 1) as usize) };
                if unsafe { arena_bytes.get_unchecked(entry.key_start..entry.key_end) } == key_bytes
                {
                    return Some(unsafe { arena.get_unchecked(entry.val_start..entry.val_end) });
                }
                slot = (slot + 1) & mask;
            }
        }
        let prefix_bytes: &[u8] = prefix.as_bytes();
        let full_len: usize = prefix_bytes.len() + key_bytes.len();
        let hash: u64 = hash_key_bytes_cont(hash_key_bytes(prefix_bytes), key_bytes);
        let mut slot: usize = (hash as usize) & mask;
        loop {
            let raw: u32 = unsafe { *buckets.get_unchecked(slot) };
            if raw == 0 {
                return None;
            }
            let entry: &EnvEntry = unsafe { entries.get_unchecked((raw - 1) as usize) };
            let stored: &[u8] =
                unsafe { arena_bytes.get_unchecked(entry.key_start..entry.key_end) };
            if stored.len() == full_len
                && (
                    unsafe { stored.get_unchecked(..prefix_bytes.len()) },
                    unsafe { stored.get_unchecked(prefix_bytes.len()..) },
                ) == (prefix_bytes, key_bytes)
            {
                return Some(unsafe { arena.get_unchecked(entry.val_start..entry.val_end) });
            }
            slot = (slot + 1) & mask;
        }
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
        let trimmed: &str = raw.trim();
        if trimmed.is_empty() {
            return Ok(default);
        }
        if trimmed == "1"
            || trimmed.eq_ignore_ascii_case(TRUE_STR)
            || trimmed.eq_ignore_ascii_case("yes")
            || trimmed.eq_ignore_ascii_case("on")
        {
            return Ok(true);
        }
        if trimmed == "0"
            || trimmed.eq_ignore_ascii_case(FALSE_STR)
            || trimmed.eq_ignore_ascii_case("no")
            || trimmed.eq_ignore_ascii_case("off")
        {
            return Ok(false);
        }
        Err(EnvError::ParseError {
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
        let trimmed: &str = raw.trim();
        if trimmed.is_empty() {
            return Ok(default);
        }
        let parsed: Option<Duration> = if let Some(ms) = trimmed.strip_suffix("ms") {
            ms.trim().parse::<u64>().ok().map(Duration::from_millis)
        } else if let Some(s) = trimmed.strip_suffix('s') {
            s.trim().parse::<u64>().ok().map(Duration::from_secs)
        } else if let Some(m) = trimmed.strip_suffix('m') {
            m.trim()
                .parse::<u64>()
                .ok()
                .map(|v: u64| Duration::from_secs(v.saturating_mul(60)))
        } else if let Some(h) = trimmed.strip_suffix('h') {
            h.trim()
                .parse::<u64>()
                .ok()
                .map(|v: u64| Duration::from_secs(v.saturating_mul(3600)))
        } else {
            trimmed.parse::<u64>().ok().map(Duration::from_millis)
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
    pub fn get_list(&self, key: &str) -> Vec<String> {
        let Some(raw) = self.get(key) else {
            return Vec::new();
        };
        raw.split(',')
            .map(|part: &str| part.trim())
            .filter(|part: &&str| !part.is_empty())
            .map(str::to_owned)
            .collect()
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
}
