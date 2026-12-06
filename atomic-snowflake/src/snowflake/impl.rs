use super::*;

/// Accessors and codecs for [`SnowflakeId`].
impl SnowflakeId {
    /// Wraps a raw 64-bit integer as a [`SnowflakeId`].
    ///
    /// # Arguments
    ///
    /// - `u64` - The raw 64-bit Snowflake integer.
    ///
    /// # Returns
    ///
    /// - `Self` - The typed Snowflake ID wrapper.
    #[inline(always)]
    pub const fn from_u64(raw: u64) -> Self {
        Self { raw }
    }

    /// Extracts the raw 64-bit integer value.
    ///
    /// # Returns
    ///
    /// - `u64` - The underlying 64-bit value.
    #[inline(always)]
    pub const fn as_u64(self) -> u64 {
        let Self { raw } = self;
        raw
    }

    /// Composes a [`SnowflakeId`] directly from its fields.
    ///
    /// # Arguments
    ///
    /// - `u64` - Milliseconds elapsed since the generator's custom epoch (masked to 41 bits).
    /// - `u16` - 10-bit node identifier (`0..=1023`).
    /// - `u16` - 12-bit sequence counter (`0..=4095`).
    ///
    /// # Returns
    ///
    /// - `Self` - The composed Snowflake identifier.
    #[inline(always)]
    pub const fn from_parts(relative_ms: u64, node_id: u16, sequence: u16) -> Self {
        let raw: u64 = ((relative_ms & TIMESTAMP_MASK) << TIMESTAMP_SHIFT)
            | ((node_id as u64 & NODE_MASK) << SEQUENCE_BITS)
            | (sequence as u64 & SEQUENCE_MASK);
        Self { raw }
    }

    /// Returns the 41-bit timestamp offset in milliseconds relative to the custom epoch.
    ///
    /// # Returns
    ///
    /// - `u64` - Elapsed milliseconds since custom epoch.
    #[inline(always)]
    pub const fn timestamp_offset_ms(self) -> u64 {
        (self.as_u64() >> TIMESTAMP_SHIFT) & TIMESTAMP_MASK
    }

    /// Returns the Unix timestamp in milliseconds given the custom epoch.
    ///
    /// # Arguments
    ///
    /// - `u64` - The custom epoch in Unix milliseconds.
    ///
    /// # Returns
    ///
    /// - `u64` - The absolute Unix timestamp in milliseconds.
    #[inline(always)]
    pub const fn timestamp_ms(self, epoch_ms: u64) -> u64 {
        epoch_ms.saturating_add(self.timestamp_offset_ms())
    }

    /// Returns the 10-bit node identifier embedded in the Snowflake ID.
    ///
    /// # Returns
    ///
    /// - `u16` - Node identifier in `0..=1023`.
    #[inline(always)]
    pub const fn node_id(self) -> u16 {
        ((self.as_u64() >> SEQUENCE_BITS) & NODE_MASK) as u16
    }

    /// Returns the 12-bit sequence counter embedded in the Snowflake ID.
    ///
    /// # Returns
    ///
    /// - `u16` - Sequence number in `0..=4095`.
    #[inline(always)]
    pub const fn sequence(self) -> u16 {
        (self.as_u64() & SEQUENCE_MASK) as u16
    }

    /// Encodes the Snowflake ID into a compact Base62 string using 2-digit pair lookup.
    ///
    /// # Returns
    ///
    /// - `String` - Base62 textual encoding (1 to 11 ASCII characters).
    #[inline]
    pub fn to_base62(self) -> String {
        let mut value: u64 = self.as_u64();
        if value == 0 {
            return String::from(ZERO_STR);
        }
        let mut buf: [u8; 12] = [0u8; 12];
        let mut idx: usize = 12;
        while value >= BASE62_RADIX_SQ {
            let rem: usize = (value % BASE62_RADIX_SQ) as usize;
            value /= BASE62_RADIX_SQ;
            idx -= 2;
            let pair: [u8; 2] = BASE62_PAIRS[rem];
            buf[idx] = pair[0];
            buf[idx + 1] = pair[1];
        }
        if value >= 62 {
            idx -= 2;
            let pair: [u8; 2] = BASE62_PAIRS[value as usize];
            buf[idx] = pair[0];
            buf[idx + 1] = pair[1];
        } else {
            idx -= 1;
            buf[idx] = BASE62_ALPHABET[value as usize];
        }
        let len: usize = 12 - idx;
        let mut out: Vec<u8> = Vec::with_capacity(len);
        unsafe {
            copy_nonoverlapping(buf.as_ptr().add(idx), out.as_mut_ptr(), len);
            out.set_len(len);
            String::from_utf8_unchecked(out)
        }
    }

    /// Decodes a Base62 string back into a [`SnowflakeId`].
    ///
    /// # Arguments
    ///
    /// - `&str` - The Base62 encoded string.
    ///
    /// # Returns
    ///
    /// - `Result<Self, IdError>` - The decoded Snowflake ID or parse error.
    #[inline]
    pub fn from_base62(input: &str) -> Result<Self, IdError> {
        let bytes: &[u8] = input.as_bytes();
        let len: usize = bytes.len();
        if len == 0 || len > BASE62_STACK_CAP {
            return Err(IdError::InvalidSnowflakeString);
        }
        if len <= 10 {
            let mut acc: u64 = 0;
            let mut bad: u8 = 0;
            let mut i: usize = 0;
            while i < len {
                let d: u8 = BASE62_DECODE[bytes[i] as usize];
                bad |= d;
                acc = acc.wrapping_mul(62).wrapping_add(u64::from(d));
                i += 1;
            }
            if (bad & 0x80) != 0 {
                return Err(IdError::InvalidSnowflakeString);
            }
            return Ok(Self::from_u64(acc));
        }
        let mut acc128: u128 = 0;
        let mut bad: u8 = 0;
        let mut i: usize = 0;
        while i < len {
            let d: u8 = BASE62_DECODE[bytes[i] as usize];
            bad |= d;
            acc128 = acc128 * 62 + u128::from(d);
            i += 1;
        }
        if (bad & 0x80) != 0 || acc128 > (u64::MAX as u128) {
            return Err(IdError::InvalidSnowflakeString);
        }
        Ok(Self::from_u64(acc128 as u64))
    }
}

/// Converts [`SnowflakeId`] into `u64`.
impl From<SnowflakeId> for u64 {
    /// Extracts the underlying 64-bit value.
    ///
    /// # Arguments
    ///
    /// - `SnowflakeId` - Source Snowflake identifier.
    ///
    /// # Returns
    ///
    /// - `u64` - Underlying 64-bit integer.
    #[inline(always)]
    fn from(id: SnowflakeId) -> Self {
        id.as_u64()
    }
}

/// Converts `u64` into [`SnowflakeId`].
impl From<u64> for SnowflakeId {
    /// Wraps a raw 64-bit integer.
    ///
    /// # Arguments
    ///
    /// - `u64` - Raw 64-bit integer.
    ///
    /// # Returns
    ///
    /// - `Self` - Typed Snowflake identifier.
    #[inline(always)]
    fn from(raw: u64) -> Self {
        Self::from_u64(raw)
    }
}

/// Formats [`SnowflakeId`] as a base-10 integer string.
impl fmt::Display for SnowflakeId {
    /// Writes the decimal representation of the Snowflake ID.
    ///
    /// # Arguments
    ///
    /// - `&mut fmt::Formatter<'_>` - Destination formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting outcome.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_u64())
    }
}

/// Parses a base-10 string into a [`SnowflakeId`].
impl FromStr for SnowflakeId {
    type Err = IdError;

    /// Parses a decimal string into a [`SnowflakeId`].
    ///
    /// # Arguments
    ///
    /// - `&str` - Decimal string representation.
    ///
    /// # Returns
    ///
    /// - `Result<Self, Self::Err>` - Parsed Snowflake ID or error.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let raw: u64 = s
            .parse::<u64>()
            .map_err(|_| IdError::InvalidSnowflakeString)?;
        Ok(Self::from_u64(raw))
    }
}

/// Lock-free ID generation methods for [`SnowflakeGenerator`].
impl SnowflakeGenerator {
    /// Creates a new generator with the default custom epoch (`2020-01-01T00:00:00Z`).
    ///
    /// # Arguments
    ///
    /// - `u16` - Unique node identifier in `0..=1023`.
    ///
    /// # Returns
    ///
    /// - `Result<Self, IdError>` - The ready generator or `IdError::NodeIdOutOfRange`.
    pub fn new(node_id: u16) -> Result<Self, IdError> {
        Self::with_epoch(node_id, DEFAULT_SNOWFLAKE_EPOCH_MS)
    }

    /// Creates a new generator with an explicit custom epoch in Unix milliseconds.
    ///
    /// # Arguments
    ///
    /// - `u16` - Unique node identifier in `0..=1023`.
    /// - `u64` - Custom epoch in Unix milliseconds.
    ///
    /// # Returns
    ///
    /// - `Result<Self, IdError>` - The ready generator or `IdError::NodeIdOutOfRange`.
    pub fn with_epoch(node_id: u16, epoch_ms: u64) -> Result<Self, IdError> {
        if node_id > MAX_NODE_ID {
            return Err(IdError::NodeIdOutOfRange);
        }
        let shifted_node: u64 = ((node_id as u64) & NODE_MASK) << SEQUENCE_BITS;
        Ok(Self {
            epoch_ms,
            node_id,
            shifted_node,
            ts_floor: AtomicU64::new(0),
            state: PaddedAtomicU64 {
                inner: AtomicU64::new(0),
            },
        })
    }

    /// Returns the configured custom epoch in Unix milliseconds.
    ///
    /// # Returns
    ///
    /// - `u64` - Custom epoch timestamp in milliseconds.
    #[inline(always)]
    pub fn get_epoch_ms(&self) -> u64 {
        let Self { epoch_ms, .. } = self;
        *epoch_ms
    }

    /// Returns the configured 10-bit node identifier.
    ///
    /// # Returns
    ///
    /// - `u16` - Node identifier (`0..=1023`).
    #[inline(always)]
    pub fn get_node_id(&self) -> u16 {
        let Self { node_id, .. } = self;
        *node_id
    }

    /// Generates the next strictly monotonic 64-bit Snowflake ID using wall-clock time.
    ///
    /// Uses a single lock-free `AtomicU64` compare-exchange loop; clock rollbacks or
    /// intra-millisecond sequence exhaustion advance the logical millisecond monotonically
    /// without blocking or panicking.
    ///
    /// # Returns
    ///
    /// - `SnowflakeId` - A unique, strictly increasing Snowflake identifier.
    #[inline(always)]
    pub fn next_id(&self) -> SnowflakeId {
        self.next_id_at(current_unix_ms())
    }

    /// Generates the next strictly monotonic 64-bit Snowflake ID at an explicit Unix timestamp.
    ///
    /// # Arguments
    ///
    /// - `u64` - Current Unix timestamp in milliseconds.
    ///
    /// # Returns
    ///
    /// - `SnowflakeId` - A unique, strictly increasing Snowflake identifier.
    #[inline(always)]
    pub fn next_id_at(&self, now_unix_ms: u64) -> SnowflakeId {
        let Self {
            epoch_ms,
            shifted_node,
            ts_floor,
            state,
            ..
        } = self;
        let rel_now: u64 = now_unix_ms.saturating_sub(*epoch_ms) & TIMESTAMP_MASK;
        let floor: u64 = ts_floor.load(Ordering::Acquire);
        if floor != 0 && rel_now <= floor {
            let next: u64 = state.inner.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
            let next_ts: u64 = (next >> SEQUENCE_BITS) & TIMESTAMP_MASK;
            let next_seq: u64 = next & SEQUENCE_MASK;
            return SnowflakeId::from_u64((next_ts << TIMESTAMP_SHIFT) | *shifted_node | next_seq);
        }
        self.next_id_at_slow(rel_now)
    }

    /// Cold CAS transition path when the millisecond timestamp advances past `ts_floor`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Masked relative timestamp in milliseconds.
    ///
    /// # Returns
    ///
    /// - `SnowflakeId` - Strictly increasing Snowflake identifier.
    #[cold]
    #[inline(never)]
    fn next_id_at_slow(&self, rel_now: u64) -> SnowflakeId {
        let Self {
            shifted_node,
            ts_floor,
            state,
            ..
        } = self;
        let atomic: &AtomicU64 = &state.inner;
        let mut observed: u64 = atomic.load(Ordering::Relaxed);
        loop {
            let last_ts: u64 = observed >> SEQUENCE_BITS;
            let last_seq: u64 = observed & SEQUENCE_MASK;
            let (next_ts, next_seq): (u64, u64) = if rel_now > last_ts {
                (rel_now, 0)
            } else if last_seq < SEQUENCE_MASK {
                (last_ts, last_seq + 1)
            } else {
                ((last_ts + 1) & TIMESTAMP_MASK, 0)
            };
            let packed: u64 = (next_ts << SEQUENCE_BITS) | next_seq;
            match atomic.compare_exchange_weak(
                observed,
                packed,
                Ordering::Release,
                Ordering::Relaxed,
            ) {
                Ok(_) => {
                    if next_ts > 0 && next_ts < TIMESTAMP_MASK - 65_536 {
                        let _: u64 = ts_floor.fetch_max(next_ts, Ordering::Release);
                    } else if next_ts >= TIMESTAMP_MASK - 65_536 {
                        ts_floor.store(0, Ordering::Release);
                    }
                    return SnowflakeId::from_u64(
                        (next_ts << TIMESTAMP_SHIFT) | *shifted_node | next_seq,
                    );
                }
                Err(actual) => observed = actual,
            }
        }
    }
}
