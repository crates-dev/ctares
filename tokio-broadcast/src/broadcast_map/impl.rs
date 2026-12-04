use super::*;

/// Constructs compact hasher state seeded with `HASH_SECRET_0`.
impl Default for BroadcastMapHasher {
    /// Initializes compact 64-bit hash state without allocating or zeroing a streaming buffer.
    ///
    /// # Returns
    ///
    /// - `BroadcastMapHasher` - A hasher seeded for `BroadcastMap` lookups.
    #[inline(always)]
    fn default() -> Self {
        Self(HASH_SECRET_0)
    }
}

/// Implements high-avalanche 64-bit hashing with a single-pass `write_str` fast path.
impl Hasher for BroadcastMapHasher {
    /// Appends bytes to the hash state.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Bytes included in the hash.
    #[inline(always)]
    fn write(&mut self, input: &[u8]) {
        self.0 = hash_bytes(self.0, input);
    }

    /// Mixes a single trailing byte (such as `str::hash`'s `0xff` delimiter) in O(1).
    ///
    /// # Arguments
    ///
    /// - `u8` - Single byte to incorporate into the hash state.
    #[inline(always)]
    fn write_u8(&mut self, i: u8) {
        self.0 = self.0.rotate_left(5) ^ (i as u64);
    }

    /// Returns the finalized 64-bit digest.
    ///
    /// # Returns
    ///
    /// - `u64` - The 64-bit hash value.
    #[inline(always)]
    fn finish(&self) -> u64 {
        self.0
    }
}

/// Implements the `BroadcastMapTrait` for any type that also implements `Clone` and `Debug`.
/// This blanket implementation allows any clonable and debuggable type to be used as a value in the broadcast map system.
impl<T: Clone + Debug> BroadcastMapTrait for T {}

/// Provides a default implementation for `BroadcastMap` instances.
///
/// The default broadcast map is initialized as an empty `DashMap`.
impl<T: BroadcastMapTrait> Default for BroadcastMap<T> {
    /// Creates a new, empty `BroadcastMap` instance.
    ///
    /// # Returns
    ///
    /// - `BroadcastMap<T>` - An empty broadcast map.
    #[inline(always)]
    fn default() -> Self {
        Self(DashMap::with_hasher(BuildHasherDefault::default()))
    }
}

/// Implements core functionalities for the `BroadcastMap` struct.
impl<T: BroadcastMapTrait> BroadcastMap<T> {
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
    /// This private helper method provides direct access to the internal map.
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
        if let Some(mut existing) = self.get().get_mut(key_ref) {
            return Some(mem::replace(existing.value_mut(), broadcast));
        }
        self.get().insert(key_ref.to_owned(), broadcast)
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
        self.get()
            .get(key.as_ref())
            .map(|receiver: Ref<'_, String, Broadcast<T>>| receiver.receiver_count())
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
        self.get()
            .get(key.as_ref())
            .map(|receiver: Ref<'_, String, Broadcast<T>>| receiver.subscribe())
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
        if let Some(sender) = self.get().get(key_ref) {
            return sender.subscribe();
        }
        self.get()
            .entry(key_ref.to_owned())
            .or_insert_with(|| Broadcast::new(capacity))
            .subscribe()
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
        match self.get().get(key.as_ref()) {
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
    /// This operation effectively cancels all subscriptions to the channel by removing it from the map.
    /// Any existing receivers will no longer receive new messages, and the channel will be dropped.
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
        self.get()
            .remove(key.as_ref())
            .map(|(_, broadcast): (String, Broadcast<T>)| broadcast)
    }
}
