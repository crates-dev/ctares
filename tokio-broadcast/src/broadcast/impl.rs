use super::*;

/// Implements the `BroadcastTrait` for any type that also implements `Clone` and `Debug`.
/// This blanket implementation allows any clonable and debuggable type to be used in the broadcast system.
impl<T: Clone + Debug> BroadcastTrait for T {}

/// Operations on the cache-line-aligned `ReceiverCounter`.
impl ReceiverCounter {
    /// Creates a new zeroed `ReceiverCounter`.
    ///
    /// # Returns
    ///
    /// - `Self` - Counter initialized to `0`.
    #[inline(always)]
    pub(crate) const fn new() -> Self {
        Self {
            count: AtomicUsize::new(0),
        }
    }

    /// Returns a reference to the underlying atomic count.
    ///
    /// # Returns
    ///
    /// - `&AtomicUsize` - Atomic receiver counter reference.
    #[inline(always)]
    pub(crate) fn get_count(&self) -> &AtomicUsize {
        &self.count
    }
}

/// Provides a default implementation for `Broadcast` instances.
///
/// The default broadcast channel is initialized with a predefined sender capacity.
impl<T: BroadcastTrait> Default for Broadcast<T> {
    /// Creates a new `Broadcast` instance with default settings.
    ///
    /// # Returns
    ///
    /// - `Broadcast<T>` - A broadcast instance with default sender capacity.
    #[inline(always)]
    fn default() -> Self {
        Self::new(DEFAULT_BROADCAST_SENDER_CAPACITY)
    }
}

/// Implements core functionalities for the `Broadcast` struct.
impl<T: BroadcastTrait> Broadcast<T> {
    /// Creates a new `Broadcast` instance with a specified capacity.
    ///
    /// # Arguments
    ///
    /// - `usize` - The maximum number of messages that can be buffered.
    ///
    /// # Returns
    ///
    /// - `Broadcast<T>` - A new broadcast instance.
    #[inline(always)]
    pub fn new(capacity: usize) -> Self {
        let sender: Sender<T> = Sender::new(capacity);
        let receiver_count: Arc<ReceiverCounter> = Arc::new(ReceiverCounter::new());
        Self {
            sender,
            receiver_count,
        }
    }

    /// Returns a reference to the underlying Tokio `Sender`.
    ///
    /// # Returns
    ///
    /// - `&Sender<T>` - Borrowed Tokio sender reference.
    #[inline(always)]
    fn get_sender(&self) -> &Sender<T> {
        &self.sender
    }

    /// Returns a reference to the shared atomic `ReceiverCounter`.
    ///
    /// # Returns
    ///
    /// - `&Arc<ReceiverCounter>` - Borrowed counter handle.
    #[inline(always)]
    fn get_receiver_counter(&self) -> &Arc<ReceiverCounter> {
        &self.receiver_count
    }

    /// Retrieves the current number of active receivers subscribed to this broadcast channel with zero mutex overhead.
    ///
    /// # Returns
    ///
    /// - `usize` - The total count of active receivers.
    #[inline(always)]
    pub fn receiver_count(&self) -> usize {
        self.get_receiver_counter()
            .get_count()
            .load(Ordering::Acquire)
    }

    /// Subscribes a new tracked receiver to the broadcast channel.
    ///
    /// # Returns
    ///
    /// - `BroadcastReceiver<T>` - A new tracked receiver instance.
    #[inline(always)]
    pub fn subscribe(&self) -> BroadcastReceiver<T> {
        let receiver: Receiver<T> = self.get_sender().subscribe();
        let counter: Arc<ReceiverCounter> = Arc::clone(self.get_receiver_counter());
        let _: usize = counter.get_count().fetch_add(1, Ordering::AcqRel);
        BroadcastReceiver {
            receiver,
            receiver_count: counter,
        }
    }

    /// Sends a message to all active receivers subscribed to this broadcast channel.
    ///
    /// # Arguments
    ///
    /// - `T` - The message to be broadcasted.
    ///
    /// # Returns
    ///
    /// - `Result<usize, SendError<T>>` - Result indicating send status.
    #[inline(always)]
    pub fn send(&self, data: T) -> Result<usize, SendError<T>> {
        if self
            .get_receiver_counter()
            .get_count()
            .load(Ordering::Relaxed)
            == 0
        {
            return Err(SendError(data));
        }
        self.get_sender().send(data)
    }

    /// Broadcasts all items in `items` to active receivers, returning the number delivered.
    ///
    /// Performs a single lock-free `receiver_count()` pre-check before iterating to avoid
    /// redundant atomic loads when no subscribers are connected.
    ///
    /// # Arguments
    ///
    /// - `I` - Iterator yielding messages to broadcast.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of messages successfully sent to at least one active receiver.
    #[inline]
    pub fn send_batch<I>(&self, items: I) -> usize
    where
        I: IntoIterator<Item = T>,
    {
        if self
            .get_receiver_counter()
            .get_count()
            .load(Ordering::Relaxed)
            == 0
        {
            return 0;
        }
        let sender: &Sender<T> = self.get_sender();
        let mut delivered: usize = 0;
        for item in items {
            if sender.send(item).is_ok() {
                delivered += 1;
            }
        }
        delivered
    }
}

/// Core receive, resubscribe, and inspection operations for [`BroadcastReceiver`].
impl<T: BroadcastTrait> BroadcastReceiver<T> {
    /// Returns a reference to the inner Tokio receiver.
    ///
    /// # Returns
    ///
    /// - `&Receiver<T>` - Borrowed Tokio receiver.
    #[inline(always)]
    fn get_receiver(&self) -> &Receiver<T> {
        &self.receiver
    }

    /// Returns a mutable reference to the inner Tokio receiver.
    ///
    /// # Returns
    ///
    /// - `&mut Receiver<T>` - Mutable Tokio receiver.
    #[inline(always)]
    fn get_mut_receiver(&mut self) -> &mut Receiver<T> {
        &mut self.receiver
    }

    /// Returns a reference to the shared atomic receiver counter handle.
    ///
    /// # Returns
    ///
    /// - `&Arc<ReceiverCounter>` - Shared receiver counter handle.
    #[inline(always)]
    fn get_receiver_counter(&self) -> &Arc<ReceiverCounter> {
        &self.receiver_count
    }

    /// Receives the next value for this receiver asynchronously.
    ///
    /// # Returns
    ///
    /// - `Result<T, RecvError>` - Next broadcast message or receive error.
    #[inline(always)]
    pub async fn recv(&mut self) -> Result<T, RecvError> {
        self.get_mut_receiver().recv().await
    }

    /// Attempts to return a pending broadcast value without awaiting.
    ///
    /// # Returns
    ///
    /// - `Result<T, TryRecvError>` - Immediately available message or try-receive error.
    #[inline(always)]
    pub fn try_recv(&mut self) -> Result<T, TryRecvError> {
        self.get_mut_receiver().try_recv()
    }

    /// Receives the next value for this receiver, blocking the current thread until available.
    ///
    /// # Returns
    ///
    /// - `Result<T, RecvError>` - Next broadcast message or receive error.
    #[inline(always)]
    pub fn blocking_recv(&mut self) -> Result<T, RecvError> {
        self.get_mut_receiver().blocking_recv()
    }

    /// Re-subscribes to the channel starting from the current tail, incrementing the tracked count.
    ///
    /// # Returns
    ///
    /// - `Self` - A newly subscribed tracked receiver on the same channel.
    #[inline(always)]
    pub fn resubscribe(&self) -> Self {
        let receiver: Receiver<T> = self.get_receiver().resubscribe();
        let counter: Arc<ReceiverCounter> = Arc::clone(self.get_receiver_counter());
        let _: usize = counter.get_count().fetch_add(1, Ordering::AcqRel);
        Self {
            receiver,
            receiver_count: counter,
        }
    }

    /// Returns the number of queued messages not yet read by this receiver.
    ///
    /// # Returns
    ///
    /// - `usize` - Pending unread message count.
    #[inline(always)]
    pub fn len(&self) -> usize {
        self.get_receiver().len()
    }

    /// Returns `true` when there are no unread messages queued for this receiver.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether the receiver queue is empty.
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.get_receiver().is_empty()
    }

    /// Returns `true` if `self` and `other` receive from the same underlying broadcast channel.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Candidate peer receiver.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether both receivers share the same channel.
    #[inline(always)]
    pub fn same_channel(&self, other: &Self) -> bool {
        self.get_receiver().same_channel(other.get_receiver())
    }
}

/// Decrements the tracked atomic receiver counter when a [`BroadcastReceiver`] is dropped.
impl<T: BroadcastTrait> Drop for BroadcastReceiver<T> {
    /// Releases one active receiver count before dropping the inner Tokio receiver.
    #[inline(always)]
    fn drop(&mut self) {
        let _: usize = self
            .get_receiver_counter()
            .get_count()
            .fetch_sub(1, Ordering::AcqRel);
    }
}
