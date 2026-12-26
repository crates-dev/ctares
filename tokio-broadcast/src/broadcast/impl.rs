use super::*;

/// Implements the `BroadcastTrait` for any type that also implements `Clone` and `Debug`.
/// This blanket implementation allows any clonable and debuggable type to be used in the broadcast system.
impl<T: Clone + Debug> BroadcastTrait for T {}

unsafe impl<T> Send for BroadcastInner<T> where T: BroadcastTrait + Send {}

unsafe impl<T> Sync for BroadcastInner<T> where T: BroadcastTrait + Send {}

/// Releases the inline spinlock flag when [`RingLockGuard`] leaves scope.
impl Drop for RingLockGuard<'_> {
    /// Clears the guarded spinlock flag with `Release` ordering.
    #[inline(always)]
    fn drop(&mut self) {
        let Self { lock } = self;
        lock.store(false, Ordering::Release);
    }
}

/// Construction and cancellation-safe release for [`WaiterGuard`].
impl<'a> WaiterGuard<'a> {
    /// Increments `waiters` by `inc` with `SeqCst` ordering and returns a release guard.
    ///
    /// # Arguments
    ///
    /// - `&'a AtomicU64` - Packed waiter counter atomic.
    /// - `u64` - Waiter lane increment (`ASYNC_WAITER_INC` or `SYNC_WAITER_INC`).
    ///
    /// # Returns
    ///
    /// - `Self` - Active RAII waiter guard.
    #[inline(always)]
    pub(crate) fn enter(waiters: &'a AtomicU64, inc: u64) -> Self {
        let _: u64 = waiters.fetch_add(inc, Ordering::SeqCst);
        Self { waiters, inc }
    }
}

/// Decrements `BroadcastInner::waiters` when a waiting receiver completes or is cancelled.
impl Drop for WaiterGuard<'_> {
    /// Subtracts the registered waiter increment with `Relaxed` ordering.
    #[inline(always)]
    fn drop(&mut self) {
        let Self { waiters, inc } = self;
        let _: u64 = waiters.fetch_sub(*inc, Ordering::Relaxed);
    }
}

/// Shared ring buffer synchronization and waiter notification operations for [`BroadcastInner`].
impl<T: BroadcastTrait> BroadcastInner<T> {
    /// Allocates a new power-of-two ring buffer with capacity `>= 1`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Requested message capacity (rounded up to a power of two).
    ///
    /// # Returns
    ///
    /// - `Self` - Initialized shared ring state.
    pub(crate) fn new(capacity: usize) -> Self {
        ensure_membarrier_registered();
        let cap: usize = capacity.next_power_of_two();
        let mut slots: Vec<UnsafeCell<MaybeUninit<T>>> = Vec::with_capacity(cap);
        let mut idx: usize = 0;
        while idx < cap {
            slots.push(UnsafeCell::new(MaybeUninit::uninit()));
            idx += 1;
        }
        Self {
            rx_count: AtomicUsize::new(0),
            lock: AtomicBool::new(false),
            closed: AtomicBool::new(false),
            waiters: AtomicU64::new(0),
            tail: AtomicU64::new(0),
            cap,
            mask: cap - 1,
            slots: slots.into_boxed_slice(),
            tx_count: AtomicUsize::new(1),
            notify: Notify::new(),
            park_lock: AtomicBool::new(false),
            parked_threads: UnsafeCell::new(Vec::new()),
        }
    }

    /// Cold spin path acquiring an already-contended [`AtomicBool`] flag.
    ///
    /// # Arguments
    ///
    /// - `&AtomicBool` - Target spinlock flag.
    #[cold]
    #[inline(never)]
    fn acquire_flag_slow(flag: &AtomicBool) {
        while flag.swap(true, Ordering::Acquire) {
            spin_loop();
        }
    }

    /// Acquires `flag` inline with a single atomic compare-exchange on the uncontended path.
    ///
    /// # Arguments
    ///
    /// - `&AtomicBool` - Target spinlock flag.
    ///
    /// # Returns
    ///
    /// - `RingLockGuard<'_>` - Panic-safe RAII lock guard.
    #[inline(always)]
    fn lock_flag(flag: &AtomicBool) -> RingLockGuard<'_> {
        if flag
            .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            Self::acquire_flag_slow(flag);
        }
        RingLockGuard { lock: flag }
    }

    /// Acquires the channel ring lock.
    ///
    /// # Returns
    ///
    /// - `RingLockGuard<'_>` - Panic-safe RAII lock guard.
    #[inline(always)]
    pub(crate) fn lock(&self) -> RingLockGuard<'_> {
        let Self { lock, .. } = self;
        Self::lock_flag(lock)
    }

    /// Publishes the updated `tail` with platform-appropriate Dekker visibility.
    ///
    /// # Arguments
    ///
    /// - `u64` - Next monotonic tail sequence number.
    #[inline(always)]
    pub(crate) fn publish_tail(&self, next_tail: u64) {
        let Self { tail, .. } = self;
        #[cfg(target_os = "linux")]
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        tail.store(next_tail, Ordering::Release);
        #[cfg(target_os = "windows")]
        tail.store(next_tail, Ordering::Release);
        #[cfg(not(target_os = "windows"))]
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        #[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
        tail.store(next_tail, Ordering::SeqCst);
    }

    /// Checks whether any async or blocking receivers are registered as waiting.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when at least one receiver waiter must be notified.
    #[inline(always)]
    pub(crate) fn has_waiters(&self) -> bool {
        let Self { waiters, .. } = self;
        #[cfg(target_os = "linux")]
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        {
            compiler_fence(Ordering::SeqCst);
            waiters.load(Ordering::Relaxed) != 0
        }
        #[cfg(target_os = "windows")]
        {
            compiler_fence(Ordering::SeqCst);
            waiters.load(Ordering::Relaxed) != 0
        }
        #[cfg(not(target_os = "windows"))]
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        #[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
        {
            waiters.load(Ordering::SeqCst) != 0
        }
    }

    /// Issues the cold waiter-side Dekker barrier paired with [`Self::publish_tail`].
    #[inline(always)]
    pub(crate) fn issue_waiter_barrier() {
        #[cfg(target_os = "linux")]
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        issue_asymmetric_writer_barrier();
        #[cfg(target_os = "windows")]
        issue_asymmetric_writer_barrier();
        #[cfg(not(target_os = "windows"))]
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        #[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
        fence(Ordering::SeqCst);
    }

    /// Registers `thread` in the blocking waiter list.
    ///
    /// # Arguments
    ///
    /// - `Thread` - Calling OS thread handle to unpark on send or close.
    pub(crate) fn register_parked_thread(&self, thread: Thread) {
        let Self {
            park_lock,
            parked_threads,
            ..
        } = self;
        let _guard: RingLockGuard<'_> = Self::lock_flag(park_lock);
        unsafe {
            (*parked_threads.get()).push(thread);
        }
    }

    /// Removes any leftover entries for `thread_id` from the blocking waiter list.
    ///
    /// # Arguments
    ///
    /// - `ThreadId` - Calling OS thread identifier.
    pub(crate) fn unregister_parked_thread(&self, thread_id: ThreadId) {
        let Self {
            park_lock,
            parked_threads,
            ..
        } = self;
        let _guard: RingLockGuard<'_> = Self::lock_flag(park_lock);
        unsafe {
            (*parked_threads.get()).retain(|entry: &Thread| entry.id() != thread_id);
        }
    }

    /// Wakes all currently registered async and blocking waiters.
    #[cold]
    #[inline(never)]
    pub(crate) fn wake_waiters(&self) {
        let Self {
            waiters,
            notify,
            park_lock,
            parked_threads,
            ..
        } = self;
        let snapshot: u64 = waiters.load(Ordering::Acquire);
        if (snapshot & ASYNC_WAITER_MASK) != 0 {
            notify.notify_waiters();
        }
        if (snapshot >> SYNC_WAITER_SHIFT) != 0 {
            let to_wake: Vec<Thread> = {
                let _guard: RingLockGuard<'_> = Self::lock_flag(park_lock);
                mem::take(unsafe { &mut *parked_threads.get() })
            };
            for thread in to_wake {
                thread.unpark();
            }
        }
    }

    /// Marks the channel closed and wakes all pending async and blocking receivers.
    #[cold]
    #[inline(never)]
    pub(crate) fn close(&self) {
        let Self { closed, .. } = self;
        closed.store(true, Ordering::SeqCst);
        self.wake_waiters();
    }
}

/// Drops all initialized message slots inside [`BroadcastInner`] when the last handle drops.
impl<T: BroadcastTrait> Drop for BroadcastInner<T> {
    /// Drops `0..tail.min(cap)` initialized slots when `T` requires drop.
    fn drop(&mut self) {
        if !mem::needs_drop::<T>() {
            return;
        }
        let Self {
            tail, cap, slots, ..
        } = self;
        let count: usize = (tail.load(Ordering::Relaxed) as usize).min(*cap);
        let mut idx: usize = 0;
        while idx < count {
            unsafe {
                (*slots.get_unchecked(idx).get()).assume_init_drop();
            }
            idx += 1;
        }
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

/// Clones a [`Broadcast`] sender handle while incrementing the live sender count.
impl<T: BroadcastTrait> Clone for Broadcast<T> {
    /// Increments `tx_count` and clones the shared ring handle.
    ///
    /// # Returns
    ///
    /// - `Self` - Cloned sender handle referencing the same channel.
    #[inline(always)]
    fn clone(&self) -> Self {
        let inner: &Arc<BroadcastInner<T>> = self.get_inner();
        let _: usize = inner.tx_count.fetch_add(1, Ordering::Relaxed);
        Self {
            inner: Arc::clone(inner),
        }
    }
}

/// Closes the channel when the final [`Broadcast`] sender handle is dropped.
impl<T: BroadcastTrait> Drop for Broadcast<T> {
    /// Decrements `tx_count` and closes the channel on the last sender drop.
    #[inline(always)]
    fn drop(&mut self) {
        let inner: &Arc<BroadcastInner<T>> = self.get_inner();
        if inner.tx_count.fetch_sub(1, Ordering::AcqRel) == 1 {
            inner.close();
        }
    }
}

/// Debug formatting for [`Broadcast`].
impl<T: BroadcastTrait> fmt::Debug for Broadcast<T> {
    /// Formats channel capacity and active receiver count.
    ///
    /// # Arguments
    ///
    /// - `&mut fmt::Formatter<'_>` - Output formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting outcome.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct(DEBUG_BROADCAST_NAME)
            .field(DEBUG_FIELD_CAPACITY, &self.inner.cap)
            .field(DEBUG_FIELD_RECEIVER_COUNT, &self.receiver_count())
            .finish()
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
        Self {
            inner: Arc::new(BroadcastInner::new(capacity)),
        }
    }

    /// Returns a reference to the shared ring buffer state.
    ///
    /// # Returns
    ///
    /// - `&Arc<BroadcastInner<T>>` - Shared ring state handle.
    #[inline(always)]
    fn get_inner(&self) -> &Arc<BroadcastInner<T>> {
        &self.inner
    }

    /// Retrieves the current number of active receivers subscribed to this broadcast channel with zero mutex overhead.
    ///
    /// # Returns
    ///
    /// - `usize` - The total count of active receivers.
    #[inline(always)]
    pub fn receiver_count(&self) -> usize {
        self.get_inner().rx_count.load(Ordering::Acquire)
    }

    /// Subscribes a new tracked receiver to the broadcast channel.
    ///
    /// # Returns
    ///
    /// - `BroadcastReceiver<T>` - A new tracked receiver instance.
    #[inline(always)]
    pub fn subscribe(&self) -> BroadcastReceiver<T> {
        let inner: &Arc<BroadcastInner<T>> = self.get_inner();
        let next: u64 = {
            let _guard: RingLockGuard<'_> = inner.lock();
            let _: usize = inner.rx_count.fetch_add(1, Ordering::AcqRel);
            inner.tail.load(Ordering::Relaxed)
        };
        BroadcastReceiver {
            inner: Arc::clone(inner),
            next,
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
        let inner: &BroadcastInner<T> = self.get_inner();
        let rx: usize = inner.rx_count.load(Ordering::Relaxed);
        if rx == 0 {
            return Err(SendError(data));
        }
        let old: Option<T> = {
            let _guard: RingLockGuard<'_> = inner.lock();
            let pos: u64 = inner.tail.load(Ordering::Relaxed);
            let slot_ptr: *mut MaybeUninit<T> =
                unsafe { inner.slots.get_unchecked((pos as usize) & inner.mask).get() };
            let prev: Option<T> = if mem::needs_drop::<T>() && pos >= inner.cap as u64 {
                Some(unsafe { ptr::read(slot_ptr).assume_init() })
            } else {
                None
            };
            unsafe {
                (*slot_ptr).write(data);
            }
            inner.publish_tail(pos + 1);
            prev
        };
        if inner.has_waiters() {
            inner.wake_waiters();
        }
        drop(old);
        Ok(rx)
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
        if self.get_inner().rx_count.load(Ordering::Relaxed) == 0 {
            return 0;
        }
        let mut delivered: usize = 0;
        for item in items {
            if self.send(item).is_ok() {
                delivered += 1;
            }
        }
        delivered
    }
}

/// Debug formatting for [`BroadcastReceiver`].
impl<T: BroadcastTrait> fmt::Debug for BroadcastReceiver<T> {
    /// Formats receiver cursor position and channel capacity.
    ///
    /// # Arguments
    ///
    /// - `&mut fmt::Formatter<'_>` - Output formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting outcome.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct(DEBUG_RECEIVER_NAME)
            .field(DEBUG_FIELD_NEXT, &self.next)
            .field(DEBUG_FIELD_CAPACITY, &self.inner.cap)
            .finish()
    }
}

/// Core receive, resubscribe, and inspection operations for [`BroadcastReceiver`].
impl<T: BroadcastTrait> BroadcastReceiver<T> {
    /// Returns a reference to the shared ring buffer state.
    ///
    /// # Returns
    ///
    /// - `&Arc<BroadcastInner<T>>` - Shared ring state handle.
    #[inline(always)]
    fn get_inner(&self) -> &Arc<BroadcastInner<T>> {
        &self.inner
    }

    /// Maps a non-blocking receive attempt into `Some(Result)` when ready or `None` when empty.
    ///
    /// # Returns
    ///
    /// - `Option<Result<T, RecvError>>` - Resolved receive result or `None` if currently empty.
    #[inline(always)]
    fn try_recv_for_wait(&mut self) -> Option<Result<T, RecvError>> {
        match self.try_recv() {
            Ok(val) => Some(Ok(val)),
            Err(TryRecvError::Lagged(skipped)) => Some(Err(RecvError::Lagged(skipped))),
            Err(TryRecvError::Closed) => Some(Err(RecvError::Closed)),
            Err(TryRecvError::Empty) => None,
        }
    }

    /// Cold asynchronous wait loop entered only when no message is immediately available.
    ///
    /// # Returns
    ///
    /// - `Result<T, RecvError>` - Next broadcast message or receive error.
    #[cold]
    async fn recv_slow(&mut self) -> Result<T, RecvError> {
        loop {
            let inner: Arc<BroadcastInner<T>> = Arc::clone(self.get_inner());
            let mut notified: Pin<&mut Notified<'_>> = pin!(inner.notify.notified());
            notified.as_mut().enable();
            let _waiter: WaiterGuard<'_> = WaiterGuard::enter(&inner.waiters, ASYNC_WAITER_INC);
            BroadcastInner::<T>::issue_waiter_barrier();
            if let Some(res) = self.try_recv_for_wait() {
                return res;
            }
            notified.await;
        }
    }

    /// Cold blocking wait loop entered only when no message is immediately available.
    ///
    /// # Returns
    ///
    /// - `Result<T, RecvError>` - Next broadcast message or receive error.
    #[cold]
    #[inline(never)]
    fn blocking_recv_slow(&mut self) -> Result<T, RecvError> {
        let me: Thread = thread::current();
        let my_id: ThreadId = me.id();
        loop {
            let inner: Arc<BroadcastInner<T>> = Arc::clone(self.get_inner());
            inner.register_parked_thread(me.clone());
            let _waiter: WaiterGuard<'_> = WaiterGuard::enter(&inner.waiters, SYNC_WAITER_INC);
            BroadcastInner::<T>::issue_waiter_barrier();
            if let Some(res) = self.try_recv_for_wait() {
                inner.unregister_parked_thread(my_id);
                return res;
            }
            thread::park();
        }
    }

    /// Receives the next value for this receiver asynchronously.
    ///
    /// # Returns
    ///
    /// - `Result<T, RecvError>` - Next broadcast message or receive error.
    #[inline(always)]
    pub async fn recv(&mut self) -> Result<T, RecvError> {
        if let Some(res) = self.try_recv_for_wait() {
            return res;
        }
        self.recv_slow().await
    }

    /// Attempts to return a pending broadcast value without awaiting.
    ///
    /// # Returns
    ///
    /// - `Result<T, TryRecvError>` - Immediately available message or try-receive error.
    #[inline(always)]
    pub fn try_recv(&mut self) -> Result<T, TryRecvError> {
        let Self { inner, next } = self;
        if *next == inner.tail.load(Ordering::Acquire) {
            if inner.closed.load(Ordering::Acquire) {
                return Err(TryRecvError::Closed);
            }
            return Err(TryRecvError::Empty);
        }
        let _guard: RingLockGuard<'_> = inner.lock();
        let tail: u64 = inner.tail.load(Ordering::Relaxed);
        let earliest: u64 = tail.saturating_sub(inner.cap as u64);
        if *next < earliest {
            let skipped: u64 = earliest - *next;
            *next = earliest;
            return Err(TryRecvError::Lagged(skipped));
        }
        let pos: u64 = *next;
        *next = pos + 1;
        let slot_ptr: *const MaybeUninit<T> =
            unsafe { inner.slots.get_unchecked((pos as usize) & inner.mask).get() };
        Ok(unsafe { (*slot_ptr).assume_init_ref().clone() })
    }

    /// Receives the next value for this receiver, blocking the current thread until available.
    ///
    /// # Returns
    ///
    /// - `Result<T, RecvError>` - Next broadcast message or receive error.
    #[inline(always)]
    pub fn blocking_recv(&mut self) -> Result<T, RecvError> {
        if let Some(res) = self.try_recv_for_wait() {
            return res;
        }
        self.blocking_recv_slow()
    }

    /// Re-subscribes to the channel starting from the current tail, incrementing the tracked count.
    ///
    /// # Returns
    ///
    /// - `Self` - A newly subscribed tracked receiver on the same channel.
    #[inline(always)]
    pub fn resubscribe(&self) -> Self {
        let inner: &Arc<BroadcastInner<T>> = self.get_inner();
        let next: u64 = {
            let _guard: RingLockGuard<'_> = inner.lock();
            let _: usize = inner.rx_count.fetch_add(1, Ordering::AcqRel);
            inner.tail.load(Ordering::Relaxed)
        };
        Self {
            inner: Arc::clone(inner),
            next,
        }
    }

    /// Returns the number of queued messages not yet read by this receiver.
    ///
    /// # Returns
    ///
    /// - `usize` - Pending unread message count.
    #[inline(always)]
    pub fn len(&self) -> usize {
        let Self { inner, next } = self;
        inner.tail.load(Ordering::Acquire).saturating_sub(*next) as usize
    }

    /// Returns `true` when there are no unread messages queued for this receiver.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether the receiver queue is empty.
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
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
        Arc::ptr_eq(self.get_inner(), other.get_inner())
    }
}

/// Decrements the tracked atomic receiver counter when a [`BroadcastReceiver`] is dropped.
impl<T: BroadcastTrait> Drop for BroadcastReceiver<T> {
    /// Releases one active receiver count when the receiver drops.
    #[inline(always)]
    fn drop(&mut self) {
        let _: usize = self.get_inner().rx_count.fetch_sub(1, Ordering::AcqRel);
    }
}
