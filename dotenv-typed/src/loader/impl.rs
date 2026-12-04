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

    /// Creates an [`EnvConfig`] by parsing `.env` text directly.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw `.env` content.
    ///
    /// # Returns
    ///
    /// - `Result<Self, EnvError>` - Populated config or syntax error.
    pub fn from_dotenv_str(content: &str) -> Result<Self, EnvError> {
        let parsed: BTreeMap<String, String> = parse_dotenv(content)?;
        Ok(Self {
            values: parsed,
            prefix: String::new(),
        })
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
        let parsed: BTreeMap<String, String> = parse_dotenv(&content)?;
        let Self { values, .. } = self;
        values.extend(parsed);
        Ok(self)
    }

    /// Merges current OS environment variables on top of loaded `.env` defaults.
    ///
    /// # Returns
    ///
    /// - `&mut Self` - Mutable reference for chaining.
    pub fn merge_process_env(&mut self) -> &mut Self {
        let Self { values, .. } = self;
        for (k, v) in env::vars() {
            values.insert(k, v);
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
        let Self { values, .. } = self;
        values.insert(key.into(), value.into());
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
        let Self { values, prefix } = self;
        if prefix.is_empty() {
            return values.get(key).map(String::as_str);
        }
        let prefix_len: usize = prefix.len();
        let total: usize = prefix_len + key.len();
        if total <= 128 {
            let mut stack_buf: [u8; 128] = [0u8; 128];
            stack_buf[..prefix_len].copy_from_slice(prefix.as_bytes());
            stack_buf[prefix_len..total].copy_from_slice(key.as_bytes());
            let full: &str = unsafe { str::from_utf8_unchecked(&stack_buf[..total]) };
            return values.get(full).map(String::as_str);
        }
        let mut full: String = String::with_capacity(total);
        full.push_str(prefix);
        full.push_str(key);
        values.get(&full).map(String::as_str)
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
        let Self { values, .. } = self;
        values.len()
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
