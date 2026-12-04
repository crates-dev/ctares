use super::*;

/// Policy dispatch helpers for `RateLimitPolicy`.
impl RateLimitPolicy {
    /// Returns the configured burst or per-window limit of this policy.
    ///
    /// # Returns
    ///
    /// - `u64` - Configured burst or window limit.
    #[inline(always)]
    pub fn limit(&self) -> u64 {
        match self {
            Self::Gcra(cfg) => cfg.get_burst(),
            Self::FixedWindow(cfg) => cfg.get_limit(),
            Self::TokenBucket(cfg) => cfg.get_capacity(),
        }
    }

    /// Returns the initial raw `u64` atomic word for a brand-new key at `now_ns`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `u64` - Initial packed atomic state word.
    #[inline(always)]
    pub(crate) fn initial_state_at_ns(&self, now_ns: u64) -> u64 {
        match self {
            Self::Gcra(_) => 0,
            Self::FixedWindow(_) => 0,
            Self::TokenBucket(cfg) => {
                let step_low: u64 = cfg.div_step_ns(now_ns) & cfg.get_step_mask();
                (step_low << cfg.get_token_bits()) | cfg.get_capacity()
            }
        }
    }

    /// Checks whether a key entry's atomic state is currently idle at `now_ns`.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Per-key atomic state storage.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the key has zero active debt or usage.
    #[inline(always)]
    pub(crate) fn is_idle_atomic(&self, atomic: &AtomicU64, now_ns: u64) -> bool {
        match self {
            Self::Gcra(_) => GcraCell::is_idle_atomic(atomic, now_ns),
            Self::FixedWindow(cfg) => FixedWindowCell::is_idle_atomic(atomic, cfg, now_ns),
            Self::TokenBucket(cfg) => TokenBucketCell::is_idle_atomic(atomic, cfg, now_ns),
        }
    }

    /// Performs a non-mutating availability probe on an existing key's atomic state.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Per-key atomic state storage.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Availability snapshot.
    #[inline(always)]
    pub(crate) fn peek_atomic(&self, atomic: &AtomicU64, now_ns: u64) -> RateLimitDecision {
        match self {
            Self::Gcra(cfg) => GcraCell::peek_atomic(atomic, cfg, now_ns),
            Self::FixedWindow(cfg) => FixedWindowCell::peek_atomic(atomic, cfg, now_ns),
            Self::TokenBucket(cfg) => TokenBucketCell::peek_atomic(atomic, cfg, now_ns),
        }
    }

    /// Returns a fresh availability snapshot for an unseen key at `now_ns`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Full-quota decision snapshot.
    #[inline(always)]
    pub(crate) fn peek_absent_at_ns(&self, now_ns: u64) -> RateLimitDecision {
        match self {
            Self::Gcra(cfg) => RateLimitDecision::new(true, cfg.get_burst(), 0, 0, cfg.get_burst()),
            Self::FixedWindow(cfg) => {
                let reset_ns: u64 = FixedWindowCell::current_window_remaining_ns(cfg, now_ns);
                RateLimitDecision::new(true, cfg.get_limit(), reset_ns, 0, cfg.get_limit())
            }
            Self::TokenBucket(cfg) => {
                RateLimitDecision::new(true, cfg.get_capacity(), 0, 0, cfg.get_capacity())
            }
        }
    }

    /// Executes the lock-free atomic check-and-consume transition for `cost` units.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Per-key atomic state storage.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    /// - `u64` - Number of quota units to consume.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub(crate) fn check_n_atomic(
        &self,
        atomic: &AtomicU64,
        now_ns: u64,
        cost: u64,
    ) -> RateLimitDecision {
        match self {
            Self::Gcra(cfg) => GcraCell::check_n_atomic(atomic, cfg, now_ns, cost),
            Self::FixedWindow(cfg) => FixedWindowCell::check_n_atomic(atomic, cfg, now_ns, cost),
            Self::TokenBucket(cfg) => TokenBucketCell::check_n_atomic(atomic, cfg, now_ns, cost),
        }
    }
}

/// Converts a `GcraConfig` into `RateLimitPolicy::Gcra`.
impl From<GcraConfig> for RateLimitPolicy {
    /// Wraps a `GcraConfig` into `RateLimitPolicy`.
    ///
    /// # Arguments
    ///
    /// - `GcraConfig` - GCRA configuration.
    #[inline(always)]
    fn from(config: GcraConfig) -> Self {
        Self::Gcra(config)
    }
}

/// Converts a `FixedWindowConfig` into `RateLimitPolicy::FixedWindow`.
impl From<FixedWindowConfig> for RateLimitPolicy {
    /// Wraps a `FixedWindowConfig` into `RateLimitPolicy`.
    ///
    /// # Arguments
    ///
    /// - `FixedWindowConfig` - Fixed-window configuration.
    #[inline(always)]
    fn from(config: FixedWindowConfig) -> Self {
        Self::FixedWindow(config)
    }
}

/// Converts a `TokenBucketConfig` into `RateLimitPolicy::TokenBucket`.
impl From<TokenBucketConfig> for RateLimitPolicy {
    /// Wraps a `TokenBucketConfig` into `RateLimitPolicy`.
    ///
    /// # Arguments
    ///
    /// - `TokenBucketConfig` - Token-bucket configuration.
    #[inline(always)]
    fn from(config: TokenBucketConfig) -> Self {
        Self::TokenBucket(config)
    }
}

/// Accessors and timestamp helpers for `KeyEntry`.
impl KeyEntry {
    /// Creates a new `KeyEntry` initialized with raw atomic `state` and `now_ns`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Initial algorithm-specific atomic state word.
    /// - `u64` - Initial access timestamp in nanoseconds.
    #[inline(always)]
    pub(crate) fn new(state: u64, now_ns: u64) -> Self {
        Self {
            state: AtomicU64::new(state),
            last_seen_ns: AtomicU64::new(now_ns),
        }
    }

    /// Returns a reference to the algorithm-specific atomic state word.
    ///
    /// # Returns
    ///
    /// - `&AtomicU64` - Reference to the atomic state word.
    #[inline(always)]
    pub(crate) fn get_state(&self) -> &AtomicU64 {
        &self.state
    }

    /// Returns a reference to the atomic last-seen timestamp.
    ///
    /// # Returns
    ///
    /// - `&AtomicU64` - Reference to the last-seen atomic timestamp.
    #[inline(always)]
    pub(crate) fn get_last_seen_ns(&self) -> &AtomicU64 {
        &self.last_seen_ns
    }

    /// Records the latest access timestamp without memory-ordering fence overhead.
    ///
    /// # Arguments
    ///
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    #[inline(always)]
    pub(crate) fn touch(&self, now_ns: u64) {
        self.get_last_seen_ns().store(now_ns, Ordering::Relaxed);
    }

    /// Loads the recorded last-seen timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `u64` - Last-seen monotonic timestamp in nanoseconds.
    #[inline(always)]
    pub(crate) fn load_last_seen_ns(&self) -> u64 {
        self.get_last_seen_ns().load(Ordering::Relaxed)
    }
}

/// Accessors for `ShardSlot`.
impl<K> ShardSlot<K> {
    /// Creates a new occupied shard slot.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit hash of `key`.
    /// - `K` - Owned key value.
    /// - `KeyEntry` - Per-key atomic rate-limit state.
    ///
    /// # Returns
    ///
    /// - `Self` - Constructed slot record.
    #[inline(always)]
    pub(crate) fn new(hash: u64, key: K, entry: KeyEntry) -> Self {
        Self { hash, key, entry }
    }

    /// Returns the precomputed 64-bit hash of the stored key.
    ///
    /// # Returns
    ///
    /// - `u64` - Stored key hash.
    #[inline(always)]
    pub(crate) fn get_hash(&self) -> u64 {
        self.hash
    }

    /// Returns a reference to the stored key.
    ///
    /// # Returns
    ///
    /// - `&K` - Key reference.
    #[inline(always)]
    pub(crate) fn get_key(&self) -> &K {
        &self.key
    }

    /// Returns a reference to the stored atomic rate-limit entry.
    ///
    /// # Returns
    ///
    /// - `&KeyEntry` - Entry reference.
    #[inline(always)]
    pub(crate) fn get_entry(&self) -> &KeyEntry {
        &self.entry
    }
}

/// Single-hash open-addressing map operations for `ShardMap`.
impl<K> ShardMap<K> {
    /// Creates an empty `ShardMap` with zero heap allocation.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty map instance.
    #[inline(always)]
    pub(crate) const fn new() -> Self {
        Self {
            ctrl: Vec::new(),
            slots: Vec::new(),
            len: 0,
            tombstones: 0,
        }
    }

    /// Computes the 1-byte occupied H2 fingerprint tag from a 64-bit hash.
    ///
    /// # Arguments
    ///
    /// - `u64` - 64-bit key hash.
    ///
    /// # Returns
    ///
    /// - `u8` - Control byte with `SLOT_OCCUPIED_BIT` set.
    #[inline(always)]
    fn h2_tag(hash: u64) -> u8 {
        SLOT_OCCUPIED_BIT | ((hash >> SLOT_H2_SHIFT) as u8)
    }

    /// Returns the control metadata slice.
    ///
    /// # Returns
    ///
    /// - `&[u8]` - Control tag slice.
    #[inline(always)]
    fn get_ctrl(&self) -> &[u8] {
        &self.ctrl
    }

    /// Returns mutable access to the control metadata vector.
    ///
    /// # Returns
    ///
    /// - `&mut Vec<u8>` - Mutable control vector.
    #[inline(always)]
    fn get_mut_ctrl(&mut self) -> &mut Vec<u8> {
        &mut self.ctrl
    }

    /// Returns the slot storage slice.
    ///
    /// # Returns
    ///
    /// - `&[Option<ShardSlot<K>>]` - Slot slice.
    #[inline(always)]
    fn get_slots(&self) -> &[Option<ShardSlot<K>>] {
        &self.slots
    }

    /// Returns mutable access to the slot storage vector.
    ///
    /// # Returns
    ///
    /// - `&mut Vec<Option<ShardSlot<K>>>` - Mutable slot vector.
    #[inline(always)]
    fn get_mut_slots(&mut self) -> &mut Vec<Option<ShardSlot<K>>> {
        &mut self.slots
    }

    /// Returns the live entry count field.
    ///
    /// # Returns
    ///
    /// - `usize` - Live entry count.
    #[inline(always)]
    fn get_len(&self) -> usize {
        self.len
    }

    /// Returns the number of live entries stored in this shard map.
    ///
    /// # Returns
    ///
    /// - `usize` - Live entry count.
    #[inline(always)]
    pub(crate) fn len(&self) -> usize {
        self.get_len()
    }

    /// Sets the live entry count.
    ///
    /// # Arguments
    ///
    /// - `usize` - New live entry count.
    #[inline(always)]
    fn set_len(&mut self, len: usize) {
        self.len = len;
    }

    /// Returns the number of tombstones stored in `ctrl`.
    ///
    /// # Returns
    ///
    /// - `usize` - Tombstone count.
    #[inline(always)]
    fn get_tombstones(&self) -> usize {
        self.tombstones
    }

    /// Sets the tombstone count.
    ///
    /// # Arguments
    ///
    /// - `usize` - New tombstone count.
    #[inline(always)]
    fn set_tombstones(&mut self, tombstones: usize) {
        self.tombstones = tombstones;
    }

    /// Returns whether the shard map contains zero live entries.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when empty.
    #[inline(always)]
    pub(crate) fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Looks up `key` using its precomputed 64-bit `hash` without re-hashing.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit hash of `key`.
    /// - `&Q` - Borrowed key reference.
    ///
    /// # Returns
    ///
    /// - `Option<&KeyEntry>` - Matching entry reference if present.
    #[inline(always)]
    pub(crate) fn get_by_hash<Q>(&self, hash: u64, key: &Q) -> Option<&KeyEntry>
    where
        K: Borrow<Q>,
        Q: Eq + ?Sized,
    {
        let ctrl: &[u8] = self.get_ctrl();
        let cap: usize = ctrl.len();
        if cap == 0 {
            return None;
        }
        let mask: usize = cap - 1;
        let h2: u8 = Self::h2_tag(hash);
        let slots: &[Option<ShardSlot<K>>] = self.get_slots();
        let mut idx: usize = (hash as usize) & mask;
        loop {
            let tag: u8 = unsafe { *ctrl.get_unchecked(idx) };
            if tag == h2 {
                let slot: &ShardSlot<K> =
                    unsafe { slots.get_unchecked(idx).as_ref().unwrap_unchecked() };
                if slot.get_hash() == hash && slot.get_key().borrow() == key {
                    return Some(slot.get_entry());
                }
            } else if tag == SLOT_EMPTY {
                return None;
            }
            idx = (idx + 1) & mask;
        }
    }

    /// Rebuilds the open-addressing table at power-of-two capacity `new_cap`.
    ///
    /// # Arguments
    ///
    /// - `usize` - New power-of-two slot capacity (`>= SHARD_MAP_MIN_CAP`).
    fn rehash(&mut self, new_cap: usize) {
        let mut new_ctrl: Vec<u8> = vec![SLOT_EMPTY; new_cap];
        let mut new_slots: Vec<Option<ShardSlot<K>>> = Vec::with_capacity(new_cap);
        let mut init_idx: usize = 0;
        while init_idx < new_cap {
            new_slots.push(None);
            init_idx += 1;
        }
        let mask: usize = new_cap - 1;
        let old_slots: Vec<Option<ShardSlot<K>>> = mem::replace(self.get_mut_slots(), new_slots);
        for slot in old_slots.into_iter().flatten() {
            let hash: u64 = slot.get_hash();
            let h2: u8 = Self::h2_tag(hash);
            let mut idx: usize = (hash as usize) & mask;
            while new_ctrl[idx] != SLOT_EMPTY {
                idx = (idx + 1) & mask;
            }
            new_ctrl[idx] = h2;
            self.get_mut_slots()[idx] = Some(slot);
        }
        *self.get_mut_ctrl() = new_ctrl;
        self.set_tombstones(0);
    }

    /// Inserts `(hash, key, entry)`, growing or compacting the table when load exceeds 7/8.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit hash of `key`.
    /// - `K` - Owned key value.
    /// - `KeyEntry` - Per-key atomic rate-limit state.
    pub(crate) fn insert_with_hash(&mut self, hash: u64, key: K, entry: KeyEntry)
    where
        K: Eq,
    {
        let mut cap: usize = self.get_ctrl().len();
        if cap == 0 {
            self.rehash(SHARD_MAP_MIN_CAP);
            cap = SHARD_MAP_MIN_CAP;
        } else if (self.len() + self.get_tombstones() + 1) * 8 >= cap * 7 {
            let next_cap: usize = if (self.len() + 1) * 2 <= cap {
                cap
            } else {
                cap * 2
            };
            self.rehash(next_cap);
            cap = next_cap;
        }
        let mask: usize = cap - 1;
        let h2: u8 = Self::h2_tag(hash);
        let mut idx: usize = (hash as usize) & mask;
        let mut first_tombstone: Option<usize> = None;
        loop {
            let tag: u8 = self.get_ctrl()[idx];
            if tag == h2 {
                if let Some(slot) = &self.get_slots()[idx]
                    && slot.get_hash() == hash
                    && *slot.get_key() == key
                {
                    self.get_mut_slots()[idx] = Some(ShardSlot::new(hash, key, entry));
                    return;
                }
            } else if tag == SLOT_EMPTY {
                let target: usize = match first_tombstone {
                    Some(tomb_idx) => {
                        let next_tombs: usize = self.get_tombstones() - 1;
                        self.set_tombstones(next_tombs);
                        tomb_idx
                    }
                    None => idx,
                };
                self.get_mut_ctrl()[target] = h2;
                self.get_mut_slots()[target] = Some(ShardSlot::new(hash, key, entry));
                let next_len: usize = self.len() + 1;
                self.set_len(next_len);
                return;
            } else if tag == SLOT_TOMBSTONE && first_tombstone.is_none() {
                first_tombstone = Some(idx);
            }
            idx = (idx + 1) & mask;
        }
    }

    /// Removes `key` by precomputed 64-bit `hash`, returning `true` when found.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit hash of `key`.
    /// - `&Q` - Borrowed key reference.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the entry existed and was removed.
    pub(crate) fn remove_by_hash<Q>(&mut self, hash: u64, key: &Q) -> bool
    where
        K: Borrow<Q>,
        Q: Eq + ?Sized,
    {
        let cap: usize = self.get_ctrl().len();
        if cap == 0 {
            return false;
        }
        let mask: usize = cap - 1;
        let h2: u8 = Self::h2_tag(hash);
        let mut idx: usize = (hash as usize) & mask;
        loop {
            let tag: u8 = self.get_ctrl()[idx];
            if tag == h2 {
                if let Some(slot) = &self.get_slots()[idx]
                    && slot.get_hash() == hash
                    && slot.get_key().borrow() == key
                {
                    self.get_mut_ctrl()[idx] = SLOT_TOMBSTONE;
                    self.get_mut_slots()[idx] = None;
                    let next_len: usize = self.len() - 1;
                    self.set_len(next_len);
                    let next_tombs: usize = self.get_tombstones() + 1;
                    self.set_tombstones(next_tombs);
                    return true;
                }
            } else if tag == SLOT_EMPTY {
                return false;
            }
            idx = (idx + 1) & mask;
        }
    }

    /// Evicts all idle entries according to `policy` at `now_ns`, returning the evicted count.
    ///
    /// # Arguments
    ///
    /// - `&RateLimitPolicy` - Active rate-limiting policy.
    /// - `u64` - Current monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of idle entries removed.
    pub(crate) fn retain_active(&mut self, policy: &RateLimitPolicy, now_ns: u64) -> usize {
        let cap: usize = self.get_ctrl().len();
        if cap == 0 || self.is_empty() {
            return 0;
        }
        let mut removed: usize = 0;
        let mut idx: usize = 0;
        while idx < cap {
            if self.get_ctrl()[idx] >= SLOT_OCCUPIED_BIT {
                let is_idle: bool = match &self.get_slots()[idx] {
                    Some(slot) => policy.is_idle_atomic(slot.get_entry().get_state(), now_ns),
                    None => false,
                };
                if is_idle {
                    self.get_mut_ctrl()[idx] = SLOT_TOMBSTONE;
                    self.get_mut_slots()[idx] = None;
                    removed += 1;
                }
            }
            idx += 1;
        }
        if removed > 0 {
            let next_len: usize = self.len() - removed;
            self.set_len(next_len);
            if next_len == 0 {
                self.get_mut_ctrl().fill(SLOT_EMPTY);
                self.set_tombstones(0);
            } else {
                let next_tombs: usize = self.get_tombstones() + removed;
                self.set_tombstones(next_tombs);
            }
        }
        removed
    }

    /// Evicts the least-recently-used entry in place without cloning or re-hashing the key.
    pub(crate) fn evict_oldest(&mut self) {
        let cap: usize = self.get_ctrl().len();
        let mut oldest_idx: Option<usize> = None;
        let mut oldest_ts: u64 = u64::MAX;
        let mut idx: usize = 0;
        while idx < cap {
            if self.get_ctrl()[idx] >= SLOT_OCCUPIED_BIT
                && let Some(slot) = &self.get_slots()[idx]
            {
                let ts: u64 = slot.get_entry().load_last_seen_ns();
                if oldest_idx.is_none() || ts < oldest_ts {
                    oldest_ts = ts;
                    oldest_idx = Some(idx);
                }
            }
            idx += 1;
        }
        if let Some(evict_idx) = oldest_idx {
            self.get_mut_ctrl()[evict_idx] = SLOT_TOMBSTONE;
            self.get_mut_slots()[evict_idx] = None;
            let next_len: usize = self.len() - 1;
            self.set_len(next_len);
            let next_tombs: usize = self.get_tombstones() + 1;
            self.set_tombstones(next_tombs);
        }
    }

    /// Removes all entries while retaining allocated slot capacity.
    pub(crate) fn clear(&mut self) {
        if self.is_empty() && self.get_tombstones() == 0 {
            return;
        }
        self.get_mut_ctrl().fill(SLOT_EMPTY);
        for slot in self.get_mut_slots().iter_mut() {
            *slot = None;
        }
        self.set_len(0);
        self.set_tombstones(0);
    }
}

/// Accessors for `ReaderSlot`.
impl ReaderSlot {
    /// Creates a zeroed cache-line-isolated reader counter slot.
    ///
    /// # Returns
    ///
    /// - `Self` - Zeroed reader slot.
    #[inline(always)]
    pub(crate) const fn new() -> Self {
        Self {
            readers: AtomicU32::new(0),
        }
    }

    /// Returns a reference to the atomic reader counter.
    ///
    /// # Returns
    ///
    /// - `&AtomicU32` - Reader count reference.
    #[inline(always)]
    pub(crate) fn get_readers(&self) -> &AtomicU32 {
        &self.readers
    }
}

/// Asymmetric reader-zero-sharing RW lock operations for `ShardRwLock`.
impl<T> ShardRwLock<T> {
    /// Creates a new unlocked `ShardRwLock` wrapping `value`.
    ///
    /// # Arguments
    ///
    /// - `T` - Protected shard state.
    ///
    /// # Returns
    ///
    /// - `Self` - Unlocked RW lock.
    #[inline(always)]
    pub(crate) const fn new(value: T) -> Self {
        Self {
            writer_flag: AtomicU32::new(0),
            data: UnsafeCell::new(value),
        }
    }

    /// Returns a reference to the exclusive writer flag.
    ///
    /// # Returns
    ///
    /// - `&AtomicU32` - Writer flag reference.
    #[inline(always)]
    fn get_writer_flag(&self) -> &AtomicU32 {
        &self.writer_flag
    }

    /// Returns a reference to the protected `UnsafeCell`.
    ///
    /// # Returns
    ///
    /// - `&UnsafeCell<T>` - Cell reference.
    #[inline(always)]
    fn get_data(&self) -> &UnsafeCell<T> {
        &self.data
    }

    /// Acquires a shared read lock using the caller's thread-local `ReaderSlot`.
    ///
    /// Executes zero writes to any shard-shared cache line when no writer is active.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - The shard RW lock.
    /// - `&'a ReaderSlot` - Caller's thread-local cache-line-isolated reader slot.
    ///
    /// # Returns
    ///
    /// - `ShardReadGuard<'a, T>` - Panic-safe shared read guard.
    #[inline(always)]
    pub(crate) fn read_with_slot<'a>(&'a self, slot: &'a ReaderSlot) -> ShardReadGuard<'a, T> {
        slot.get_readers().fetch_add(1, Ordering::SeqCst);
        if self.get_writer_flag().load(Ordering::SeqCst) == 0 {
            return ShardReadGuard {
                slot,
                data: self.get_data().get() as *const T,
            };
        }
        self.read_slow(slot)
    }

    /// Cold contention path for `read_with_slot` when a writer holds or drains the shard.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - The shard RW lock.
    /// - `&'a ReaderSlot` - Caller's thread-local reader slot.
    ///
    /// # Returns
    ///
    /// - `ShardReadGuard<'a, T>` - Panic-safe shared read guard.
    #[cold]
    #[inline(never)]
    fn read_slow<'a>(&'a self, slot: &'a ReaderSlot) -> ShardReadGuard<'a, T> {
        let readers: &AtomicU32 = slot.get_readers();
        let writer_flag: &AtomicU32 = self.get_writer_flag();
        readers.fetch_sub(1, Ordering::Release);
        let mut spins: u32 = 0;
        loop {
            while writer_flag.load(Ordering::Acquire) != 0 {
                spins += 1;
                if spins < RW_SPIN_LIMIT {
                    spin_loop();
                } else {
                    yield_now();
                }
            }
            readers.fetch_add(1, Ordering::SeqCst);
            if writer_flag.load(Ordering::SeqCst) == 0 {
                return ShardReadGuard {
                    slot,
                    data: self.get_data().get() as *const T,
                };
            }
            readers.fetch_sub(1, Ordering::Release);
        }
    }

    /// Acquires an exclusive write lock and drains all active reader slots via Dekker ordering.
    ///
    /// # Arguments
    ///
    /// - `&[ReaderSlot]` - All per-thread reader slots belonging to the parent limiter.
    ///
    /// # Returns
    ///
    /// - `ShardWriteGuard<'_, T>` - Panic-safe exclusive write guard.
    #[inline]
    pub(crate) fn write_draining(&self, reader_slots: &[ReaderSlot]) -> ShardWriteGuard<'_, T> {
        let writer_flag: &AtomicU32 = self.get_writer_flag();
        let mut spins: u32 = 0;
        while writer_flag
            .compare_exchange_weak(0, 1, Ordering::SeqCst, Ordering::Relaxed)
            .is_err()
        {
            spins += 1;
            if spins < RW_SPIN_LIMIT {
                spin_loop();
            } else {
                yield_now();
            }
        }
        for slot in reader_slots {
            let mut drain_spins: u32 = 0;
            while slot.get_readers().load(Ordering::SeqCst) != 0 {
                drain_spins += 1;
                if drain_spins < RW_SPIN_LIMIT {
                    spin_loop();
                } else {
                    yield_now();
                }
            }
        }
        ShardWriteGuard { lock: self }
    }
}

unsafe impl<T: Send> Send for ShardRwLock<T> {}

unsafe impl<T: Send + Sync> Sync for ShardRwLock<T> {}

/// Debug formatting for `ShardRwLock`.
impl<T: fmt::Debug> fmt::Debug for ShardRwLock<T> {
    /// Formats lock status without acquiring reader slots.
    ///
    /// # Arguments
    ///
    /// - `&mut fmt::Formatter<'_>` - Target formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting outcome.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ShardRwLock")
            .field(
                "writer_active",
                &(self.get_writer_flag().load(Ordering::Relaxed) != 0),
            )
            .finish()
    }
}

/// Accessors for `ShardReadGuard`.
impl<'a, T> ShardReadGuard<'a, T> {
    /// Returns a reference to the thread-local reader slot held by this guard.
    ///
    /// # Returns
    ///
    /// - `&'a ReaderSlot` - Reader slot reference.
    #[inline(always)]
    fn get_slot(&self) -> &'a ReaderSlot {
        self.slot
    }

    /// Returns a raw pointer to the protected data.
    ///
    /// # Returns
    ///
    /// - `*const T` - Protected data pointer.
    #[inline(always)]
    fn get_data(&self) -> *const T {
        self.data
    }
}

/// Deref support for `ShardReadGuard`.
impl<T> Deref for ShardReadGuard<'_, T> {
    type Target = T;

    /// Returns a shared reference to the protected shard map.
    ///
    /// # Returns
    ///
    /// - `&Self::Target` - Protected reference.
    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        unsafe { &*self.get_data() }
    }
}

/// Release on drop for `ShardReadGuard`.
impl<T> Drop for ShardReadGuard<'_, T> {
    /// Releases one shared reader count on the thread-local slot with `Release` ordering.
    #[inline(always)]
    fn drop(&mut self) {
        self.get_slot()
            .get_readers()
            .fetch_sub(1, Ordering::Release);
    }
}

/// Accessors for `ShardWriteGuard`.
impl<'a, T> ShardWriteGuard<'a, T> {
    /// Returns a reference to the parent `ShardRwLock`.
    ///
    /// # Returns
    ///
    /// - `&'a ShardRwLock<T>` - Parent lock reference.
    #[inline(always)]
    fn get_lock(&self) -> &'a ShardRwLock<T> {
        self.lock
    }
}

/// Deref support for `ShardWriteGuard`.
impl<T> Deref for ShardWriteGuard<'_, T> {
    type Target = T;

    /// Returns a shared reference to the protected shard map.
    ///
    /// # Returns
    ///
    /// - `&Self::Target` - Protected reference.
    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        unsafe { &*self.get_lock().get_data().get() }
    }
}

/// DerefMut support for `ShardWriteGuard`.
impl<T> DerefMut for ShardWriteGuard<'_, T> {
    /// Returns an exclusive mutable reference to the protected shard map.
    ///
    /// # Returns
    ///
    /// - `&mut Self::Target` - Protected mutable reference.
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut Self::Target {
        unsafe { &mut *self.get_lock().get_data().get() }
    }
}

/// Release on drop for `ShardWriteGuard`.
impl<T> Drop for ShardWriteGuard<'_, T> {
    /// Releases the exclusive writer flag with `Release` ordering.
    #[inline(always)]
    fn drop(&mut self) {
        self.get_lock()
            .get_writer_flag()
            .store(0, Ordering::Release);
    }
}

/// Partition accessors for `KeyedShard`.
impl<K> KeyedShard<K> {
    /// Creates an empty cache-line-aligned shard.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty shard instance.
    #[inline(always)]
    pub(crate) const fn new() -> Self {
        Self {
            count: AtomicUsize::new(0),
            map: ShardRwLock::new(ShardMap::new()),
        }
    }

    /// Returns a reference to the atomic per-shard entry counter.
    ///
    /// # Returns
    ///
    /// - `&AtomicUsize` - Reference to per-shard entry count.
    #[inline(always)]
    pub(crate) fn get_count(&self) -> &AtomicUsize {
        &self.count
    }

    /// Returns a reference to the shard `ShardRwLock`.
    ///
    /// # Returns
    ///
    /// - `&ShardRwLock<ShardMap<K>>` - Reference to the shard lock.
    #[inline(always)]
    pub(crate) fn get_map(&self) -> &ShardRwLock<ShardMap<K>> {
        &self.map
    }

    /// Acquires a shared read guard on the shard map using `slot`.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - The shard instance.
    /// - `&'a ReaderSlot` - Caller's thread-local reader slot.
    ///
    /// # Returns
    ///
    /// - `ShardReadGuard<'a, ShardMap<K>>` - Shared read guard.
    #[inline(always)]
    pub(crate) fn read_map<'a>(&'a self, slot: &'a ReaderSlot) -> ShardReadGuard<'a, ShardMap<K>> {
        self.get_map().read_with_slot(slot)
    }

    /// Acquires an exclusive write guard on the shard map, draining all active readers.
    ///
    /// # Arguments
    ///
    /// - `&[ReaderSlot]` - All per-thread reader slots of the parent limiter.
    ///
    /// # Returns
    ///
    /// - `ShardWriteGuard<'_, ShardMap<K>>` - Exclusive write guard.
    #[inline(always)]
    pub(crate) fn write_map(
        &self,
        reader_slots: &[ReaderSlot],
    ) -> ShardWriteGuard<'_, ShardMap<K>> {
        self.get_map().write_draining(reader_slots)
    }
}

/// Core 64-way sharded bounded rate-limiting operations for `KeyedRateLimiter`.
impl<K> KeyedRateLimiter<K>
where
    K: Eq + Hash,
{
    /// Creates a 64-way sharded bounded `KeyedRateLimiter` for the given `policy` and `max_entries`.
    ///
    /// # Arguments
    ///
    /// - `RateLimitPolicy` - Rate-limiting policy applied per key.
    /// - `usize` - Target maximum key capacity (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `Result<Self, RateLimitError>` - Constructed limiter or `ZeroCapacity`.
    pub fn new(policy: RateLimitPolicy, max_entries: usize) -> Result<Self, RateLimitError> {
        Self::with_clock(policy, max_entries, MonotonicClock::new())
    }

    /// Creates a 64-way sharded bounded `KeyedRateLimiter` anchored at `clock`.
    ///
    /// # Arguments
    ///
    /// - `RateLimitPolicy` - Rate-limiting policy applied per key.
    /// - `usize` - Target maximum key capacity (`>= 1`).
    /// - `MonotonicClock` - Monotonic clock origin.
    ///
    /// # Returns
    ///
    /// - `Result<Self, RateLimitError>` - Constructed limiter or `ZeroCapacity`.
    pub fn with_clock(
        policy: RateLimitPolicy,
        max_entries: usize,
        clock: MonotonicClock,
    ) -> Result<Self, RateLimitError> {
        if max_entries == 0 {
            return Err(RateLimitError::ZeroCapacity);
        }
        let per_shard_capacity: usize = max_entries.div_ceil(KEYED_SHARD_COUNT).max(1);
        let addr_entropy: u64 = (&policy as *const RateLimitPolicy) as usize as u64;
        let time_entropy: u64 = clock.now_ns();
        let hasher: FastBuildHasher =
            FastBuildHasher::new(addr_entropy ^ time_entropy.wrapping_mul(SEED_MIX_SALT));
        let mut reader_vec: Vec<ReaderSlot> = Vec::with_capacity(READER_SLOT_COUNT);
        let mut slot_idx: usize = 0;
        while slot_idx < READER_SLOT_COUNT {
            reader_vec.push(ReaderSlot::new());
            slot_idx += 1;
        }
        let mut shard_vec: Vec<KeyedShard<K>> = Vec::with_capacity(KEYED_SHARD_COUNT);
        let mut idx: usize = 0;
        while idx < KEYED_SHARD_COUNT {
            shard_vec.push(KeyedShard::new());
            idx += 1;
        }
        Ok(Self {
            policy,
            clock,
            hasher,
            max_entries,
            per_shard_capacity,
            total_len: AtomicUsize::new(0),
            reader_slots: reader_vec.into_boxed_slice(),
            shards: shard_vec.into_boxed_slice(),
        })
    }

    /// Returns the configured rate-limiting policy.
    ///
    /// # Returns
    ///
    /// - `RateLimitPolicy` - Copy of the active policy.
    #[inline(always)]
    pub fn get_policy(&self) -> RateLimitPolicy {
        self.policy
    }

    /// Returns a borrowed reference to the configured rate-limiting policy.
    ///
    /// # Returns
    ///
    /// - `&RateLimitPolicy` - Borrowed policy reference.
    #[inline(always)]
    pub(crate) fn get_policy_ref(&self) -> &RateLimitPolicy {
        &self.policy
    }

    /// Returns the embedded monotonic clock.
    ///
    /// # Returns
    ///
    /// - `&MonotonicClock` - Reference to the clock.
    #[inline(always)]
    pub fn get_clock(&self) -> &MonotonicClock {
        &self.clock
    }

    /// Returns the seeded internal hasher.
    ///
    /// # Returns
    ///
    /// - `&FastBuildHasher` - Reference to the build hasher.
    #[inline(always)]
    pub(crate) fn get_hasher(&self) -> &FastBuildHasher {
        &self.hasher
    }

    /// Returns the caller-requested target entry capacity.
    ///
    /// # Returns
    ///
    /// - `usize` - Requested maximum entries.
    #[inline(always)]
    pub fn get_max_entries(&self) -> usize {
        self.max_entries
    }

    /// Returns the hard entry capacity enforced per shard.
    ///
    /// # Returns
    ///
    /// - `usize` - Maximum entries per shard.
    #[inline(always)]
    pub fn get_per_shard_capacity(&self) -> usize {
        self.per_shard_capacity
    }

    /// Returns the effective upper bound across all 64 shards (`64 * per_shard_capacity`).
    ///
    /// # Returns
    ///
    /// - `usize` - Total hard bound across all shards.
    #[inline(always)]
    pub fn effective_capacity(&self) -> usize {
        KEYED_SHARD_COUNT.saturating_mul(self.get_per_shard_capacity())
    }

    /// Returns a reference to the atomic total entry count across all shards.
    ///
    /// # Returns
    ///
    /// - `&AtomicUsize` - Reference to the total live entry counter.
    #[inline(always)]
    pub(crate) fn get_total_len(&self) -> &AtomicUsize {
        &self.total_len
    }

    /// Returns the slice of 32 cache-line-isolated per-thread reader slots.
    ///
    /// # Returns
    ///
    /// - `&[ReaderSlot]` - Reader slot slice.
    #[inline(always)]
    pub(crate) fn get_reader_slots(&self) -> &[ReaderSlot] {
        &self.reader_slots
    }

    /// Returns the current thread's dedicated cache-line-isolated `ReaderSlot`.
    ///
    /// # Returns
    ///
    /// - `&ReaderSlot` - Thread-local reader counter slot.
    #[inline(always)]
    pub(crate) fn current_reader_slot(&self) -> &ReaderSlot {
        let slot_idx: usize = THREAD_READER_SLOT.with(|cell: &Cell<usize>| {
            let cached: usize = cell.get();
            if cached != READER_SLOT_UNINIT {
                return cached;
            }
            let assigned: usize =
                NEXT_READER_SLOT.fetch_add(1, Ordering::Relaxed) & READER_SLOT_MASK;
            cell.set(assigned);
            assigned
        });
        unsafe { self.get_reader_slots().get_unchecked(slot_idx) }
    }

    /// Returns the slice of 64 shards.
    ///
    /// # Returns
    ///
    /// - `&[KeyedShard<K>]` - Shard slice.
    #[inline(always)]
    pub(crate) fn get_shards(&self) -> &[KeyedShard<K>] {
        &self.shards
    }

    /// Computes `(hash, shard_index)` once for `key`, avoiding double hashing across shard and map.
    ///
    /// # Arguments
    ///
    /// - `&Q` - Borrowed key reference.
    ///
    /// # Returns
    ///
    /// - `(u64, usize)` - Precomputed 64-bit hash and shard index in `0..64`.
    #[inline(always)]
    pub(crate) fn hash_and_shard<Q>(&self, key: &Q) -> (u64, usize)
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        let hash: u64 = self.get_hasher().hash_value(key);
        let shard_idx: usize = ((hash >> KEYED_SHARD_SHIFT) as usize) & KEYED_SHARD_MASK;
        (hash, shard_idx)
    }

    /// Checks and consumes 1 unit for `key` using the embedded monotonic clock.
    ///
    /// # Arguments
    ///
    /// - `&Q` - Borrowed key reference (zero allocation on existing keys).
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check<Q>(&self, key: &Q) -> RateLimitDecision
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ToOwned<Owned = K> + ?Sized,
    {
        self.check_n_at_ns(key, self.get_clock().now_ns(), 1)
    }

    /// Checks and consumes `cost` units for `key` using the embedded monotonic clock.
    ///
    /// # Arguments
    ///
    /// - `&Q` - Borrowed key reference (zero allocation on existing keys).
    /// - `u64` - Number of quota units to consume.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_n<Q>(&self, key: &Q, cost: u64) -> RateLimitDecision
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ToOwned<Owned = K> + ?Sized,
    {
        self.check_n_at_ns(key, self.get_clock().now_ns(), cost)
    }

    /// Checks and consumes 1 unit for `key` at an explicit monotonic timestamp.
    ///
    /// # Arguments
    ///
    /// - `&Q` - Borrowed key reference.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline(always)]
    pub fn check_at_ns<Q>(&self, key: &Q, now_ns: u64) -> RateLimitDecision
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ToOwned<Owned = K> + ?Sized,
    {
        self.check_n_at_ns(key, now_ns, 1)
    }

    /// Checks and consumes `cost` units for `key` at an explicit monotonic timestamp.
    ///
    /// # Arguments
    ///
    /// - `&Q` - Borrowed key reference (zero allocation on existing keys).
    /// - `u64` - Monotonic timestamp in nanoseconds.
    /// - `u64` - Number of quota units to consume.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[inline]
    pub fn check_n_at_ns<Q>(&self, key: &Q, now_ns: u64, cost: u64) -> RateLimitDecision
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ToOwned<Owned = K> + ?Sized,
    {
        let policy: &RateLimitPolicy = self.get_policy_ref();
        let (hash, shard_idx): (u64, usize) = self.hash_and_shard(key);
        let shard: &KeyedShard<K> = unsafe { self.get_shards().get_unchecked(shard_idx) };
        let reader_slot: &ReaderSlot = self.current_reader_slot();
        {
            let guard: ShardReadGuard<'_, ShardMap<K>> = shard.read_map(reader_slot);
            if let Some(entry) = guard.get_by_hash(hash, key) {
                entry.touch(now_ns);
                return policy.check_n_atomic(entry.get_state(), now_ns, cost);
            }
        }
        self.check_n_at_ns_insert(shard, hash, key, now_ns, cost)
    }

    /// Cold insertion and bounded-eviction path when `key` is absent from its shard.
    ///
    /// # Arguments
    ///
    /// - `&KeyedShard<K>` - Target shard partition.
    /// - `u64` - Precomputed 64-bit hash of `key`.
    /// - `&Q` - Borrowed key reference.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    /// - `u64` - Number of quota units to consume.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Admission decision and nanosecond timings.
    #[cold]
    #[inline(never)]
    fn check_n_at_ns_insert<Q>(
        &self,
        shard: &KeyedShard<K>,
        hash: u64,
        key: &Q,
        now_ns: u64,
        cost: u64,
    ) -> RateLimitDecision
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ToOwned<Owned = K> + ?Sized,
    {
        let policy: &RateLimitPolicy = self.get_policy_ref();
        let mut guard: ShardWriteGuard<'_, ShardMap<K>> = shard.write_map(self.get_reader_slots());
        if let Some(entry) = guard.get_by_hash(hash, key) {
            entry.touch(now_ns);
            return policy.check_n_atomic(entry.get_state(), now_ns, cost);
        }
        let prev_len: usize = guard.len();
        let cap: usize = self.get_per_shard_capacity();
        if prev_len >= cap {
            let _: usize = guard.retain_active(policy, now_ns);
            if guard.len() >= cap {
                guard.evict_oldest();
            }
        }
        let entry: KeyEntry = KeyEntry::new(policy.initial_state_at_ns(now_ns), now_ns);
        let decision: RateLimitDecision = policy.check_n_atomic(entry.get_state(), now_ns, cost);
        guard.insert_with_hash(hash, key.to_owned(), entry);
        let new_len: usize = guard.len();
        shard.get_count().store(new_len, Ordering::Relaxed);
        if new_len > prev_len {
            self.get_total_len()
                .fetch_add(new_len - prev_len, Ordering::Relaxed);
        } else if prev_len > new_len {
            self.get_total_len()
                .fetch_sub(prev_len - new_len, Ordering::Relaxed);
        }
        decision
    }

    /// Inspects availability for `key` using the embedded clock without mutating or inserting state.
    ///
    /// # Arguments
    ///
    /// - `&Q` - Borrowed key reference.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Non-mutating availability snapshot.
    #[inline(always)]
    pub fn peek<Q>(&self, key: &Q) -> RateLimitDecision
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        self.peek_at_ns(key, self.get_clock().now_ns())
    }

    /// Inspects availability for `key` at `now_ns` without mutating or inserting state.
    ///
    /// # Arguments
    ///
    /// - `&Q` - Borrowed key reference.
    /// - `u64` - Monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `RateLimitDecision` - Non-mutating availability snapshot.
    #[inline(always)]
    pub fn peek_at_ns<Q>(&self, key: &Q, now_ns: u64) -> RateLimitDecision
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        let policy: &RateLimitPolicy = self.get_policy_ref();
        let (hash, shard_idx): (u64, usize) = self.hash_and_shard(key);
        let shard: &KeyedShard<K> = unsafe { self.get_shards().get_unchecked(shard_idx) };
        let reader_slot: &ReaderSlot = self.current_reader_slot();
        let guard: ShardReadGuard<'_, ShardMap<K>> = shard.read_map(reader_slot);
        match guard.get_by_hash(hash, key) {
            Some(entry) => policy.peek_atomic(entry.get_state(), now_ns),
            None => policy.peek_absent_at_ns(now_ns),
        }
    }

    /// Removes `key` from its shard if present.
    ///
    /// # Arguments
    ///
    /// - `&Q` - Borrowed key reference.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if the key existed and was removed.
    pub fn remove<Q>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        let (hash, shard_idx): (u64, usize) = self.hash_and_shard(key);
        let shard: &KeyedShard<K> = unsafe { self.get_shards().get_unchecked(shard_idx) };
        let mut guard: ShardWriteGuard<'_, ShardMap<K>> = shard.write_map(self.get_reader_slots());
        let removed: bool = guard.remove_by_hash(hash, key);
        if removed {
            shard.get_count().store(guard.len(), Ordering::Relaxed);
            self.get_total_len().fetch_sub(1, Ordering::Relaxed);
        }
        removed
    }

    /// Evicts all currently idle entries across all 64 shards using the embedded monotonic clock.
    ///
    /// # Returns
    ///
    /// - `usize` - Total number of evicted keys.
    pub fn evict_idle(&self) -> usize {
        self.evict_idle_at_ns(self.get_clock().now_ns())
    }

    /// Evicts all idle entries across all 64 shards at an explicit monotonic timestamp.
    ///
    /// # Arguments
    ///
    /// - `u64` - Monotonic timestamp in nanoseconds.
    ///
    /// # Returns
    ///
    /// - `usize` - Total number of evicted keys.
    pub fn evict_idle_at_ns(&self, now_ns: u64) -> usize {
        if self.is_empty() {
            return 0;
        }
        let policy: &RateLimitPolicy = self.get_policy_ref();
        let reader_slots: &[ReaderSlot] = self.get_reader_slots();
        let mut removed: usize = 0;
        for shard in self.get_shards() {
            if shard.get_count().load(Ordering::Relaxed) == 0 {
                continue;
            }
            let mut guard: ShardWriteGuard<'_, ShardMap<K>> = shard.write_map(reader_slots);
            let evicted: usize = guard.retain_active(policy, now_ns);
            if evicted > 0 {
                shard.get_count().store(guard.len(), Ordering::Relaxed);
                self.get_total_len().fetch_sub(evicted, Ordering::Relaxed);
                removed += evicted;
            }
        }
        removed
    }

    /// Clears all tracked keys across all 64 shards.
    pub fn clear(&self) {
        if self.is_empty() {
            return;
        }
        let reader_slots: &[ReaderSlot] = self.get_reader_slots();
        for shard in self.get_shards() {
            if shard.get_count().load(Ordering::Relaxed) == 0 {
                continue;
            }
            let mut guard: ShardWriteGuard<'_, ShardMap<K>> = shard.write_map(reader_slots);
            let prev_len: usize = guard.len();
            guard.clear();
            shard.get_count().store(0, Ordering::Relaxed);
            if prev_len > 0 {
                self.get_total_len().fetch_sub(prev_len, Ordering::Relaxed);
            }
        }
    }

    /// Returns the total number of tracked keys currently stored across all 64 shards.
    ///
    /// # Returns
    ///
    /// - `usize` - Approximate total entry count across shards.
    #[inline(always)]
    pub fn len(&self) -> usize {
        self.get_total_len().load(Ordering::Relaxed)
    }

    /// Returns `true` if no keys are currently tracked across any shard.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when every shard is empty.
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
