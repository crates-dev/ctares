use super::*;

/// Implements the `BroadcastMapTrait` for any type that also implements `Clone` and `Debug`.
/// This blanket implementation allows any clonable and debuggable type to be used in the broadcast system.
impl<T: Clone + Debug> BroadcastMapTrait for T {}

/// Open-addressing hash table operations for `BroadcastShardTable`.
impl<T: BroadcastTrait> BroadcastShardTable<T> {
    /// Creates an empty shard table with zero heap allocation.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty table.
    #[inline(always)]
    pub(super) const fn new() -> Self {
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
    /// - `u8` - Control tag with `SLOT_OCCUPIED_BIT` set.
    #[inline(always)]
    fn h2_tag(hash: u64) -> u8 {
        SLOT_OCCUPIED_BIT | ((hash >> SLOT_H2_SHIFT) as u8)
    }

    /// Looks up a channel by precomputed `hash` and string `key`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit hash of `key`.
    /// - `&str` - Key slice.
    ///
    /// # Returns
    ///
    /// - `Option<&Broadcast<T>>` - Matching channel reference if present.
    #[inline(always)]
    pub(super) fn get_by_hash(&self, hash: u64, key: &str) -> Option<&Broadcast<T>> {
        let Self { ctrl, slots, .. } = self;
        let cap: usize = ctrl.len();
        if cap == 0 {
            return None;
        }
        let mask: usize = cap - 1;
        let h2: u8 = Self::h2_tag(hash);
        let key_bytes: &[u8] = key.as_bytes();
        let mut idx: usize = (hash as usize) & mask;
        loop {
            let tag: u8 = unsafe { *ctrl.get_unchecked(idx) };
            if tag == h2 {
                let slot: &BroadcastSlot<T> =
                    unsafe { slots.get_unchecked(idx).as_ref().unwrap_unchecked() };
                if slot.hash == hash && fast_bytes_eq(slot.key.as_bytes(), key_bytes) {
                    return Some(&slot.value);
                }
            } else if tag == SLOT_EMPTY {
                return None;
            }
            idx = (idx + 1) & mask;
        }
    }

    /// Rebuilds the shard table at power-of-two capacity `new_cap`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Power-of-two capacity (`>= SHARD_TABLE_MIN_CAP`).
    fn rehash(&mut self, new_cap: usize) {
        let Self {
            ctrl,
            slots,
            tombstones,
            ..
        } = self;
        let mut new_ctrl: Vec<u8> = vec![SLOT_EMPTY; new_cap];
        let mut new_slots: Vec<Option<BroadcastSlot<T>>> = Vec::with_capacity(new_cap);
        let mut init_idx: usize = 0;
        while init_idx < new_cap {
            new_slots.push(None);
            init_idx += 1;
        }
        let mask: usize = new_cap - 1;
        let old_slots: Vec<Option<BroadcastSlot<T>>> = mem::replace(slots, new_slots);
        for slot in old_slots.into_iter().flatten() {
            let hash: u64 = slot.hash;
            let h2: u8 = Self::h2_tag(hash);
            let mut idx: usize = (hash as usize) & mask;
            while new_ctrl[idx] != SLOT_EMPTY {
                idx = (idx + 1) & mask;
            }
            new_ctrl[idx] = h2;
            slots[idx] = Some(slot);
        }
        *ctrl = new_ctrl;
        *tombstones = 0;
    }

    /// Ensures the table has free headroom before inserting a new key and returns its capacity.
    ///
    /// # Returns
    ///
    /// - `usize` - Non-zero power-of-two slot capacity.
    fn ensure_capacity(&mut self) -> usize {
        let (cap, live, tombs): (usize, usize, usize) = {
            let Self {
                ctrl,
                len,
                tombstones,
                ..
            } = self;
            (ctrl.len(), *len, *tombstones)
        };
        if cap == 0 {
            self.rehash(SHARD_TABLE_MIN_CAP);
            return SHARD_TABLE_MIN_CAP;
        }
        if (live + tombs + 1) * 8 >= cap * 7 {
            let next_cap: usize = if (live + 1) * 2 <= cap { cap } else { cap * 2 };
            self.rehash(next_cap);
            return next_cap;
        }
        cap
    }

    /// Inserts or replaces `(hash, key, value)`, returning the previous channel if one existed.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit hash of `key`.
    /// - `&str` - Key string slice.
    /// - `Broadcast<T>` - Channel value to store.
    ///
    /// # Returns
    ///
    /// - `Option<Broadcast<T>>` - Previous channel if replaced.
    pub(super) fn insert_with_hash(
        &mut self,
        hash: u64,
        key: &str,
        value: Broadcast<T>,
    ) -> Option<Broadcast<T>> {
        let cap: usize = self.ensure_capacity();
        let Self {
            ctrl,
            slots,
            len,
            tombstones,
        } = self;
        let mask: usize = cap - 1;
        let h2: u8 = Self::h2_tag(hash);
        let key_bytes: &[u8] = key.as_bytes();
        let mut idx: usize = (hash as usize) & mask;
        let mut first_tombstone: Option<usize> = None;
        loop {
            let tag: u8 = ctrl[idx];
            if tag == h2 {
                let slot: &mut BroadcastSlot<T> =
                    unsafe { slots.get_unchecked_mut(idx).as_mut().unwrap_unchecked() };
                if slot.hash == hash && fast_bytes_eq(slot.key.as_bytes(), key_bytes) {
                    return Some(mem::replace(&mut slot.value, value));
                }
            } else if tag == SLOT_EMPTY {
                let target: usize = match first_tombstone {
                    Some(tomb_idx) => {
                        *tombstones -= 1;
                        tomb_idx
                    }
                    None => idx,
                };
                ctrl[target] = h2;
                slots[target] = Some(BroadcastSlot {
                    hash,
                    key: key.to_owned(),
                    value,
                });
                *len += 1;
                return None;
            } else if tag == SLOT_TOMBSTONE && first_tombstone.is_none() {
                first_tombstone = Some(idx);
            }
            idx = (idx + 1) & mask;
        }
    }

    /// Removes and returns the channel matching `(hash, key)`, if present.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit hash of `key`.
    /// - `&str` - Key string slice.
    ///
    /// # Returns
    ///
    /// - `Option<Broadcast<T>>` - Removed channel if present.
    pub(super) fn remove_by_hash(&mut self, hash: u64, key: &str) -> Option<Broadcast<T>> {
        let Self {
            ctrl,
            slots,
            len,
            tombstones,
        } = self;
        let cap: usize = ctrl.len();
        if cap == 0 {
            return None;
        }
        let mask: usize = cap - 1;
        let h2: u8 = Self::h2_tag(hash);
        let key_bytes: &[u8] = key.as_bytes();
        let mut idx: usize = (hash as usize) & mask;
        loop {
            let tag: u8 = ctrl[idx];
            if tag == h2 {
                let slot: &BroadcastSlot<T> =
                    unsafe { slots.get_unchecked(idx).as_ref().unwrap_unchecked() };
                if slot.hash == hash && fast_bytes_eq(slot.key.as_bytes(), key_bytes) {
                    ctrl[idx] = SLOT_TOMBSTONE;
                    let removed: BroadcastSlot<T> =
                        unsafe { slots.get_unchecked_mut(idx).take().unwrap_unchecked() };
                    *len -= 1;
                    *tombstones += 1;
                    return Some(removed.value);
                }
            } else if tag == SLOT_EMPTY {
                return None;
            }
            idx = (idx + 1) & mask;
        }
    }
}

/// Inline Acquire/Release RW lock operations for `BroadcastShard`.
impl<T: BroadcastTrait> BroadcastShard<T> {
    /// Creates a new unlocked empty shard.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty shard instance.
    #[inline(always)]
    pub(super) const fn new() -> Self {
        Self {
            state: AtomicU32::new(0),
            table: UnsafeCell::new(BroadcastShardTable::new()),
        }
    }

    /// Creates a new unlocked shard wrapping a pre-populated `table`.
    ///
    /// # Arguments
    ///
    /// - `BroadcastShardTable<T>` - Initial shard table.
    ///
    /// # Returns
    ///
    /// - `Self` - Constructed shard.
    #[inline(always)]
    pub(super) const fn from_table(table: BroadcastShardTable<T>) -> Self {
        Self {
            state: AtomicU32::new(0),
            table: UnsafeCell::new(table),
        }
    }

    /// Acquires a shared read guard in a single `Acquire` atomic increment on the uncontended path.
    ///
    /// # Returns
    ///
    /// - `BroadcastReadGuard<'_, T>` - Panic-safe shared read guard.
    #[inline(always)]
    pub(super) fn read(&self) -> BroadcastReadGuard<'_, T> {
        let Self { state, table } = self;
        let prev: u32 = state.fetch_add(RW_READER_UNIT, Ordering::Acquire);
        if (prev & RW_WRITER_BIT) == 0 {
            return BroadcastReadGuard {
                shard: self,
                table: table.get() as *const BroadcastShardTable<T>,
            };
        }
        self.read_slow()
    }

    /// Cold contention path for `read` when a writer holds or drains the shard.
    ///
    /// # Returns
    ///
    /// - `BroadcastReadGuard<'_, T>` - Panic-safe shared read guard.
    #[cold]
    #[inline(never)]
    fn read_slow(&self) -> BroadcastReadGuard<'_, T> {
        let Self { state, table } = self;
        state.fetch_sub(RW_READER_UNIT, Ordering::Release);
        let mut spins: u32 = 0;
        loop {
            while (state.load(Ordering::Relaxed) & RW_WRITER_BIT) != 0 {
                spins += 1;
                if spins < RW_SPIN_LIMIT {
                    spin_loop();
                } else {
                    yield_now();
                }
            }
            let prev: u32 = state.fetch_add(RW_READER_UNIT, Ordering::Acquire);
            if (prev & RW_WRITER_BIT) == 0 {
                return BroadcastReadGuard {
                    shard: self,
                    table: table.get() as *const BroadcastShardTable<T>,
                };
            }
            state.fetch_sub(RW_READER_UNIT, Ordering::Release);
        }
    }

    /// Spins briefly before yielding the current thread during write-lock contention.
    ///
    /// # Arguments
    ///
    /// - `&mut u32` - Per-loop spin counter incremented on each retry.
    #[inline(always)]
    fn backoff_spin(spins: &mut u32) {
        *spins += 1;
        if *spins < RW_SPIN_LIMIT {
            spin_loop();
        } else {
            yield_now();
        }
    }

    /// Acquires an exclusive write guard, blocking new readers and draining active readers.
    ///
    /// # Returns
    ///
    /// - `BroadcastWriteGuard<'_, T>` - Panic-safe exclusive write guard.
    #[inline]
    pub(super) fn write(&self) -> BroadcastWriteGuard<'_, T> {
        let Self { state, .. } = self;
        let mut spins: u32 = 0;
        loop {
            let cur: u32 = state.load(Ordering::Relaxed);
            if (cur & RW_WRITER_BIT) == 0
                && state
                    .compare_exchange_weak(
                        cur,
                        cur | RW_WRITER_BIT,
                        Ordering::Acquire,
                        Ordering::Relaxed,
                    )
                    .is_ok()
            {
                break;
            }
            Self::backoff_spin(&mut spins);
        }
        let mut drain_spins: u32 = 0;
        while (state.load(Ordering::Acquire) & !RW_WRITER_BIT) != 0 {
            Self::backoff_spin(&mut drain_spins);
        }
        BroadcastWriteGuard { shard: self }
    }
}

unsafe impl<T: BroadcastTrait> Send for BroadcastShard<T> where Broadcast<T>: Send {}

unsafe impl<T: BroadcastTrait> Sync for BroadcastShard<T> where Broadcast<T>: Send + Sync {}

/// Deref support for `BroadcastReadGuard`.
impl<T: BroadcastTrait> Deref for BroadcastReadGuard<'_, T> {
    type Target = BroadcastShardTable<T>;

    /// Returns a shared reference to the protected shard table.
    ///
    /// # Returns
    ///
    /// - `&Self::Target` - Protected table reference.
    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        let Self { table, .. } = self;
        unsafe { &**table }
    }
}

/// Release on drop for `BroadcastReadGuard`.
impl<T: BroadcastTrait> Drop for BroadcastReadGuard<'_, T> {
    /// Releases one shared reader unit with `Release` ordering.
    #[inline(always)]
    fn drop(&mut self) {
        let Self { shard, .. } = self;
        shard.state.fetch_sub(RW_READER_UNIT, Ordering::Release);
    }
}

/// Deref support for `BroadcastWriteGuard`.
impl<T: BroadcastTrait> Deref for BroadcastWriteGuard<'_, T> {
    type Target = BroadcastShardTable<T>;

    /// Returns a shared reference to the protected shard table.
    ///
    /// # Returns
    ///
    /// - `&Self::Target` - Protected table reference.
    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        let Self { shard } = self;
        unsafe { &*shard.table.get() }
    }
}

/// DerefMut support for `BroadcastWriteGuard`.
impl<T: BroadcastTrait> DerefMut for BroadcastWriteGuard<'_, T> {
    /// Returns an exclusive mutable reference to the protected shard table.
    ///
    /// # Returns
    ///
    /// - `&mut Self::Target` - Protected mutable table reference.
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut Self::Target {
        let Self { shard } = self;
        unsafe { &mut *shard.table.get() }
    }
}

/// Release on drop for `BroadcastWriteGuard`.
impl<T: BroadcastTrait> Drop for BroadcastWriteGuard<'_, T> {
    /// Clears `RW_WRITER_BIT` with `Release` ordering.
    #[inline(always)]
    fn drop(&mut self) {
        let Self { shard } = self;
        shard.state.fetch_and(!RW_WRITER_BIT, Ordering::Release);
    }
}

/// Core 16-shard lookup and mutation helpers for `BroadcastShardedMap`.
impl<T: BroadcastTrait> BroadcastShardedMap<T> {
    /// Creates a new empty 16-shard storage container.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty sharded map.
    #[inline(always)]
    pub(super) fn new() -> Self {
        let mut shards: Vec<BroadcastShard<T>> = Vec::with_capacity(MAP_SHARD_COUNT);
        let mut idx: usize = 0;
        while idx < MAP_SHARD_COUNT {
            shards.push(BroadcastShard::new());
            idx += 1;
        }
        Self {
            shards: shards.into_boxed_slice(),
        }
    }

    /// Computes `(hash, shard_ref)` for `key` in one pass.
    ///
    /// # Arguments
    ///
    /// - `&str` - Key slice.
    ///
    /// # Returns
    ///
    /// - `(u64, &BroadcastShard<T>)` - Precomputed 64-bit hash and target shard reference.
    #[inline(always)]
    pub(super) fn hash_and_shard(&self, key: &str) -> (u64, &BroadcastShard<T>) {
        let Self { shards } = self;
        let hash: u64 = hash_bytes(HASH_SECRET_0, key.as_bytes());
        let shard_idx: usize = ((hash >> MAP_SHARD_SHIFT) as usize) & MAP_SHARD_MASK;
        let shard: &BroadcastShard<T> = unsafe { shards.get_unchecked(shard_idx) };
        (hash, shard)
    }
}

/// Isolated deep-table clone for `BroadcastShardedMap`.
impl<T: BroadcastTrait> Clone for BroadcastShardedMap<T> {
    /// Clones every shard table independently while sharing underlying `Broadcast<T>` senders.
    ///
    /// # Returns
    ///
    /// - `Self` - Independently mutable clone of the sharded map.
    fn clone(&self) -> Self {
        let Self { shards } = self;
        let mut cloned: Vec<BroadcastShard<T>> = Vec::with_capacity(MAP_SHARD_COUNT);
        for shard in shards.iter() {
            let guard: BroadcastReadGuard<'_, T> = shard.read();
            let table_copy: BroadcastShardTable<T> = (*guard).clone();
            drop(guard);
            cloned.push(BroadcastShard::from_table(table_copy));
        }
        Self {
            shards: cloned.into_boxed_slice(),
        }
    }
}

/// Debug formatting for `BroadcastShardedMap`.
impl<T: BroadcastTrait> fmt::Debug for BroadcastShardedMap<T> {
    /// Formats all live `(key, channel)` entries across all 16 shards.
    ///
    /// # Arguments
    ///
    /// - `&mut fmt::Formatter<'_>` - Destination formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting outcome.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { shards } = self;
        let mut map_dbg: fmt::DebugMap<'_, '_> = f.debug_map();
        for shard in shards.iter() {
            let guard: BroadcastReadGuard<'_, T> = shard.read();
            for slot in guard.slots.iter().flatten() {
                map_dbg.entry(&slot.key, &slot.value);
            }
        }
        map_dbg.finish()
    }
}

/// Provides a default implementation for `BroadcastMap` instances.
///
/// The default broadcast map is initialized with 16 cache-line-aligned shards.
impl<T: BroadcastTrait> Default for BroadcastMap<T> {
    /// Creates a new, empty `BroadcastMap` instance.
    ///
    /// # Returns
    ///
    /// - `BroadcastMap<T>` - An empty broadcast map.
    #[inline(always)]
    fn default() -> Self {
        Self(BroadcastShardedMap::new())
    }
}

/// Implements core functionalities for the `BroadcastMap` struct.
impl<T: BroadcastTrait> BroadcastMap<T> {
    /// Creates a new, empty `BroadcastMap` instance.
    ///
    /// This is a convenience constructor that simply calls `default()`.
    ///
    /// # Returns
    ///
    /// - `BroadcastMap<T>` - An empty broadcast map.
    #[inline(always)]
    pub fn new() -> Self {
        Self::default()
    }

    /// Retrieves an immutable reference to the private channel storage.
    ///
    /// # Returns
    ///
    /// - `&BroadcastMapStorage<T>` - Reference to the internal map.
    #[inline(always)]
    fn get(&self) -> &BroadcastMapStorage<T> {
        &self.0
    }

    /// Inserts a new broadcast channel into the map with a specified key and capacity.
    ///
    /// If a broadcast channel with the given key already exists, it will be replaced.
    ///
    /// # Arguments
    ///
    /// - `K` - Key convertible to `str`.
    /// - `usize` - Maximum number of buffered messages.
    ///
    /// # Returns
    ///
    /// - `Option<Broadcast<T>>` - Previous broadcast channel if replaced.
    #[inline(always)]
    pub fn insert<K>(&self, key: K, capacity: usize) -> Option<Broadcast<T>>
    where
        K: AsRef<str>,
    {
        let key_ref: &str = key.as_ref();
        let broadcast: Broadcast<T> = Broadcast::new(capacity);
        let (hash, shard): (u64, &BroadcastShard<T>) = self.get().hash_and_shard(key_ref);
        let mut guard: BroadcastWriteGuard<'_, T> = shard.write();
        guard.insert_with_hash(hash, key_ref, broadcast)
    }

    /// Retrieves the number of active receivers for the broadcast channel associated with the given key.
    ///
    /// # Arguments
    ///
    /// - `K` - Key convertible to `str`.
    ///
    /// # Returns
    ///
    /// - `Option<usize>` - Number of receivers if channel exists.
    #[inline(always)]
    pub fn receiver_count<K>(&self, key: K) -> Option<usize>
    where
        K: AsRef<str>,
    {
        let key_ref: &str = key.as_ref();
        let (hash, shard): (u64, &BroadcastShard<T>) = self.get().hash_and_shard(key_ref);
        let guard: BroadcastReadGuard<'_, T> = shard.read();
        guard
            .get_by_hash(hash, key_ref)
            .map(|receiver: &Broadcast<T>| receiver.receiver_count())
    }

    /// Subscribes a new receiver to the broadcast channel associated with the given key.
    ///
    /// # Arguments
    ///
    /// - `K` - Key convertible to `str`.
    ///
    /// # Returns
    ///
    /// - `Option<Receiver<T>>` - New receiver if channel exists.
    #[inline(always)]
    pub fn subscribe<K>(&self, key: K) -> Option<Receiver<T>>
    where
        K: AsRef<str>,
    {
        let key_ref: &str = key.as_ref();
        let (hash, shard): (u64, &BroadcastShard<T>) = self.get().hash_and_shard(key_ref);
        let guard: BroadcastReadGuard<'_, T> = shard.read();
        guard
            .get_by_hash(hash, key_ref)
            .map(|receiver: &Broadcast<T>| receiver.subscribe())
    }

    /// Subscribes a new receiver to the broadcast channel associated with the given key.
    /// If the channel does not exist, it will be created with the specified capacity before subscribing.
    ///
    /// # Arguments
    ///
    /// - `K` - Key convertible to `str`.
    /// - `usize` - Capacity for new channel if needed.
    ///
    /// # Returns
    ///
    /// - `Receiver<T>` - New receiver for the channel.
    #[inline(always)]
    pub fn subscribe_or_insert<K>(&self, key: K, capacity: usize) -> Receiver<T>
    where
        K: AsRef<str>,
    {
        let key_ref: &str = key.as_ref();
        let (hash, shard): (u64, &BroadcastShard<T>) = self.get().hash_and_shard(key_ref);
        {
            let guard: BroadcastReadGuard<'_, T> = shard.read();
            if let Some(sender) = guard.get_by_hash(hash, key_ref) {
                return sender.subscribe();
            }
        }
        Self::subscribe_or_insert_cold(shard, hash, key_ref, capacity)
    }

    /// Cold insertion path for `subscribe_or_insert` holding an exclusive shard write guard.
    ///
    /// # Arguments
    ///
    /// - `&BroadcastShard<T>` - Target shard partition.
    /// - `u64` - Precomputed 64-bit hash of `key_ref`.
    /// - `&str` - Key string slice.
    /// - `usize` - Buffer capacity if a new channel must be created.
    ///
    /// # Returns
    ///
    /// - `Receiver<T>` - New receiver for the existing or newly inserted channel.
    #[cold]
    #[inline(never)]
    fn subscribe_or_insert_cold(
        shard: &BroadcastShard<T>,
        hash: u64,
        key_ref: &str,
        capacity: usize,
    ) -> Receiver<T> {
        let mut guard: BroadcastWriteGuard<'_, T> = shard.write();
        if let Some(sender) = guard.get_by_hash(hash, key_ref) {
            return sender.subscribe();
        }
        let broadcast: Broadcast<T> = Broadcast::new(capacity);
        let rx: Receiver<T> = broadcast.subscribe();
        let _: Option<Broadcast<T>> = guard.insert_with_hash(hash, key_ref, broadcast);
        rx
    }

    /// Attempts to send a message to the broadcast channel associated with the given key.
    ///
    /// # Arguments
    ///
    /// - `K` - Key convertible to `str`.
    /// - `T` - Message to broadcast.
    ///
    /// # Returns
    ///
    /// - `Result<Option<usize>, SendError<T>>` - Send result with receiver count or error.
    #[inline(always)]
    pub fn try_send<K>(&self, key: K, data: T) -> Result<Option<usize>, SendError<T>>
    where
        K: AsRef<str>,
    {
        let key_ref: &str = key.as_ref();
        let (hash, shard): (u64, &BroadcastShard<T>) = self.get().hash_and_shard(key_ref);
        let guard: BroadcastReadGuard<'_, T> = shard.read();
        match guard.get_by_hash(hash, key_ref) {
            Some(sender) => sender.send(data).map(Some),
            None => Ok(None),
        }
    }

    /// Sends a message to the broadcast channel associated with the given key.
    ///
    /// # Arguments
    ///
    /// - `K` - Key convertible to `str`.
    /// - `T` - Message to broadcast.
    ///
    /// # Returns
    ///
    /// - `Option<usize>` - The receiver count if the channel exists.
    ///
    /// # Panics
    ///
    /// Panics if the send operation fails (e.g., if the channel is closed).
    #[inline(always)]
    pub fn send<K>(&self, key: K, data: T) -> Option<usize>
    where
        K: AsRef<str>,
    {
        self.try_send(key, data).unwrap()
    }

    /// Unsubscribes and removes the broadcast channel associated with the given key from the map.
    ///
    /// # Arguments
    ///
    /// - `K` - Key convertible to `str`.
    ///
    /// # Returns
    ///
    /// - `Option<Broadcast<T>>` - The removed broadcast channel if it existed, or `None` if no channel was associated with the key.
    #[inline(always)]
    pub fn unsubscribe<K>(&self, key: K) -> Option<Broadcast<T>>
    where
        K: AsRef<str>,
    {
        let key_ref: &str = key.as_ref();
        let (hash, shard): (u64, &BroadcastShard<T>) = self.get().hash_and_shard(key_ref);
        let mut guard: BroadcastWriteGuard<'_, T> = shard.write();
        guard.remove_by_hash(hash, key_ref)
    }
}
