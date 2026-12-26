use super::*;

/// Implements the `BroadcastTrait` for any type that also implements `Clone` and `Debug`.
/// This blanket implementation allows any clonable and debuggable type to be used in the broadcast system.
impl<T: Clone + Debug> BroadcastTrait for T {}

unsafe impl<T> Send for BroadcastInner<T> where T: BroadcastTrait + Send {}

unsafe impl<T> Sync for BroadcastInner<T> where T: BroadcastTrait + Send {}

/// Fused tail-lock inspection and release-value update helpers for [`TailLockGuard`].
impl TailLockGuard<'_> {
    /// Returns the unlocked `(tail << 2) | waiter_bit` snapshot observed on lock acquisition.
    ///
    /// # Returns
    ///
    /// - `u64` - Unlocked `tail_waiter` word with `LOCK_BIT` cleared.
    #[inline(always)]
    pub(crate) fn unlocked_word(&self) -> u64 {
        let Self { unlocked_word, .. } = self;
        *unlocked_word
    }

    /// Updates the unlocked word committed in the single release store when the guard drops.
    ///
    /// # Arguments
    ///
    /// - `u64` - New unlocked `(tail << 2) | waiter_bit` word (`LOCK_BIT` must be `0`).
    #[inline(always)]
    pub(crate) fn set_unlocked_word(&mut self, word: u64) {
        let Self { unlocked_word, .. } = self;
        *unlocked_word = word;
    }
}

/// Releases `LOCK_BIT` and publishes any updated tail/waiter state in one `Release` store.
impl Drop for TailLockGuard<'_> {
    /// Writes `unlocked_word` (with `LOCK_BIT` cleared) using `Release` ordering.
    #[inline(always)]
    fn drop(&mut self) {
        let Self {
            tail_waiter,
            unlocked_word,
        } = self;
        tail_waiter.store(*unlocked_word, Ordering::Release);
    }
}

/// Stack staging helpers for [`StackChunk`].
impl<T> StackChunk<T> {
    /// Creates an empty stack staging chunk with zero heap allocation.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty stack chunk.
    #[inline(always)]
    pub(crate) fn new() -> Self {
        Self {
            buf: [const { MaybeUninit::uninit() }; SEND_BATCH_CHUNK],
            len: 0,
        }
    }

    /// Appends `value` to the chunk without bounds checking (caller guarantees `len < SEND_BATCH_CHUNK`).
    ///
    /// # Arguments
    ///
    /// - `T` - Value to stage in the next slot.
    #[inline(always)]
    pub(crate) unsafe fn push_unchecked(&mut self, value: T) {
        let Self { buf, len } = self;
        let idx: usize = *len;
        unsafe {
            buf.get_unchecked_mut(idx).write(value);
        }
        *len = idx + 1;
    }
}

/// Drops any remaining staged values inside [`StackChunk`] when it leaves scope.
impl<T> Drop for StackChunk<T> {
    /// Drops `0..len` initialized slots when `T` requires drop.
    #[inline(always)]
    fn drop(&mut self) {
        if !mem::needs_drop::<T>() {
            return;
        }
        let Self { buf, len } = self;
        let count: usize = *len;
        let mut idx: usize = 0;
        while idx < count {
            unsafe {
                buf.get_unchecked_mut(idx).assume_init_drop();
            }
            idx += 1;
        }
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
        let cap: usize = capacity.next_power_of_two();
        let mut slots: Vec<UnsafeCell<MaybeUninit<T>>> = Vec::with_capacity(cap);
        let mut idx: usize = 0;
        while idx < cap {
            slots.push(UnsafeCell::new(MaybeUninit::uninit()));
            idx += 1;
        }
        Self {
            rx_count: AtomicUsize::new(0),
            closed: AtomicBool::new(false),
            tail_waiter: AtomicU64::new(0),
            cap,
            mask: cap - 1,
            slots: slots.into_boxed_slice(),
            tx_count: AtomicUsize::new(1),
            waiters: AtomicU64::new(0),
            notify: Notify::new(),
            parked_threads: UnsafeCell::new(Vec::new()),
        }
    }

    /// Cold spin path acquiring an already-contended `LOCK_BIT` inside `tail_waiter`.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Target fused `tail_waiter` atomic word.
    ///
    /// # Returns
    ///
    /// - `u64` - Previously unlocked `tail_waiter` word observed upon acquiring `LOCK_BIT`.
    #[cold]
    #[inline(never)]
    fn acquire_tail_slow(tail_waiter: &AtomicU64) -> u64 {
        loop {
            let prev: u64 = tail_waiter.fetch_or(LOCK_BIT, Ordering::Acquire);
            if (prev & LOCK_BIT) == 0 {
                return prev;
            }
            spin_loop();
        }
    }

    /// Acquires the fused ring spinlock bit in `tail_waiter` with a single `fetch_or`.
    ///
    /// # Returns
    ///
    /// - `TailLockGuard<'_>` - Panic-safe RAII lock guard carrying the unlocked `tail_waiter` word.
    #[inline(always)]
    pub(crate) fn lock_tail(&self) -> TailLockGuard<'_> {
        let Self { tail_waiter, .. } = self;
        let prev: u64 = tail_waiter.fetch_or(LOCK_BIT, Ordering::Acquire);
        let word: u64 = if (prev & LOCK_BIT) == 0 {
            prev
        } else {
            Self::acquire_tail_slow(tail_waiter)
        };
        TailLockGuard {
            tail_waiter,
            unlocked_word: word,
        }
    }

    /// Registers `thread` in the blocking waiter list.
    ///
    /// # Arguments
    ///
    /// - `Thread` - Calling OS thread handle to unpark on send or close.
    pub(crate) fn register_parked_thread(&self, thread: Thread) {
        let Self { parked_threads, .. } = self;
        let _guard: TailLockGuard<'_> = self.lock_tail();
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
        let Self { parked_threads, .. } = self;
        let _guard: TailLockGuard<'_> = self.lock_tail();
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
            parked_threads,
            ..
        } = self;
        let snapshot: u64 = waiters.load(Ordering::Acquire);
        if (snapshot & ASYNC_WAITER_MASK) != 0 {
            notify.notify_waiters();
        }
        if (snapshot >> SYNC_WAITER_SHIFT) != 0 {
            let to_wake: Vec<Thread> = {
                let _guard: TailLockGuard<'_> = self.lock_tail();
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
        {
            let mut guard: TailLockGuard<'_> = self.lock_tail();
            let Self { closed, .. } = self;
            closed.store(true, Ordering::Release);
            let tw: u64 = guard.unlocked_word();
            guard.set_unlocked_word(tw & !WAITER_BIT);
        }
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
            tail_waiter,
            cap,
            slots,
            ..
        } = self;
        let tail: u64 = tail_waiter.load(Ordering::Relaxed) >> TAIL_SHIFT;
        let count: usize = (tail as usize).min(*cap);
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
            let guard: TailLockGuard<'_> = inner.lock_tail();
            let _: usize = inner.rx_count.fetch_add(1, Ordering::AcqRel);
            guard.unlocked_word() >> TAIL_SHIFT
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
        let (tw, prev): (u64, Option<T>) = {
            let mut guard: TailLockGuard<'_> = inner.lock_tail();
            let tw: u64 = guard.unlocked_word();
            let pos: u64 = tw >> TAIL_SHIFT;
            let slot_ptr: *mut MaybeUninit<T> =
                unsafe { inner.slots.get_unchecked((pos as usize) & inner.mask).get() };
            let old: Option<T> = if mem::needs_drop::<T>() && pos >= inner.cap as u64 {
                Some(unsafe { ptr::read(slot_ptr).assume_init() })
            } else {
                None
            };
            unsafe {
                (*slot_ptr).write(data);
            }
            guard.set_unlocked_word((pos + 1) << TAIL_SHIFT);
            (tw, old)
        };
        if (tw & WAITER_BIT) != 0 {
            inner.wake_waiters();
        }
        drop(prev);
        Ok(rx)
    }

    /// Returns `true` when at least one receiver is currently subscribed to this channel.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether `rx_count > 0`.
    #[inline(always)]
    pub(crate) fn has_receivers(&self) -> bool {
        self.get_inner().rx_count.load(Ordering::Relaxed) > 0
    }

    /// Commits a non-empty staged stack chunk into this channel under a single ring lock.
    ///
    /// # Arguments
    ///
    /// - `&mut StackChunk<T>` - Non-empty staged chunk drained into the ring.
    #[inline(always)]
    pub(crate) fn commit_staged_chunk(&self, chunk: &mut StackChunk<T>) {
        Self::commit_send_chunk(self.get_inner(), chunk);
    }

    /// Publishes a staged chunk of `1..=SEND_BATCH_CHUNK` messages under a single ring lock.
    ///
    /// # Arguments
    ///
    /// - `&BroadcastInner<T>` - Shared ring state.
    /// - `&mut StackChunk<T>` - Non-empty staged message chunk drained into the ring.
    #[inline(always)]
    fn commit_send_chunk(inner: &BroadcastInner<T>, chunk: &mut StackChunk<T>) {
        let count: usize = chunk.len;
        chunk.len = 0;
        let mut displaced: StackChunk<T> = StackChunk::new();
        let tw: u64 = {
            let mut guard: TailLockGuard<'_> = inner.lock_tail();
            let tw: u64 = guard.unlocked_word();
            let mut pos: u64 = tw >> TAIL_SHIFT;
            let mask: usize = inner.mask;
            let cap: usize = inner.cap;
            if !mem::needs_drop::<T>() && count <= cap {
                let start_idx: usize = (pos as usize) & mask;
                let first: usize = count.min(cap - start_idx);
                let src_ptr: *const T = chunk.buf.as_ptr().cast::<T>();
                let slots_ptr: *mut T = inner.slots.as_ptr().cast::<T>().cast_mut();
                unsafe {
                    ptr::copy_nonoverlapping(src_ptr, slots_ptr.add(start_idx), first);
                    let second: usize = count - first;
                    if second > 0 {
                        ptr::copy_nonoverlapping(src_ptr.add(first), slots_ptr, second);
                    }
                }
                pos += count as u64;
            } else {
                let cap_u64: u64 = cap as u64;
                let mut idx: usize = 0;
                while idx < count {
                    let item: T = unsafe { chunk.buf.get_unchecked(idx).assume_init_read() };
                    let slot_ptr: *mut MaybeUninit<T> =
                        unsafe { inner.slots.get_unchecked((pos as usize) & mask).get() };
                    if mem::needs_drop::<T>() && pos >= cap_u64 {
                        unsafe {
                            displaced.push_unchecked(ptr::read(slot_ptr).assume_init());
                        }
                    }
                    unsafe {
                        (*slot_ptr).write(item);
                    }
                    pos += 1;
                    idx += 1;
                }
            }
            guard.set_unlocked_word(pos << TAIL_SHIFT);
            tw
        };
        if (tw & WAITER_BIT) != 0 {
            inner.wake_waiters();
        }
        drop(displaced);
    }

    /// Broadcasts all items in `items` to active receivers, amortizing ring locking across chunks.
    ///
    /// Stages items in a zero-allocation stack chunk outside the lock to preserve full panic and
    /// reentrancy safety, then commits up to 64 items per atomic lock acquisition.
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
        let inner: &BroadcastInner<T> = self.get_inner();
        if inner.rx_count.load(Ordering::Relaxed) == 0 {
            return 0;
        }
        let mut delivered: usize = 0;
        let mut chunk: StackChunk<T> = StackChunk::new();
        for item in items {
            if inner.rx_count.load(Ordering::Relaxed) == 0 {
                break;
            }
            unsafe {
                chunk.push_unchecked(item);
            }
            delivered += 1;
            if chunk.len == SEND_BATCH_CHUNK {
                Self::commit_send_chunk(inner, &mut chunk);
            }
        }
        if chunk.len > 0 {
            Self::commit_send_chunk(inner, &mut chunk);
        }
        delivered
    }

    /// Broadcasts a slice of messages to active receivers in 64-item single-lock ring commits.
    ///
    /// # Arguments
    ///
    /// - `&[T]` - Slice of messages cloned into the channel ring buffer.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of messages delivered (`items.len()` if active receivers exist, else `0`).
    #[inline]
    pub fn send_slice(&self, items: &[T]) -> usize {
        let inner: &BroadcastInner<T> = self.get_inner();
        let len: usize = items.len();
        if len == 0 || inner.rx_count.load(Ordering::Relaxed) == 0 {
            return 0;
        }
        let mut chunk: StackChunk<T> = StackChunk::new();
        for item in items {
            unsafe {
                chunk.push_unchecked(item.clone());
            }
            if chunk.len == SEND_BATCH_CHUNK {
                Self::commit_send_chunk(inner, &mut chunk);
            }
        }
        if chunk.len > 0 {
            Self::commit_send_chunk(inner, &mut chunk);
        }
        len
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

    /// Attempts to receive under `lock`, atomically arming `WAITER_BIT` if still empty.
    ///
    /// # Returns
    ///
    /// - `Option<Result<T, RecvError>>` - Resolved receive outcome, or `None` once armed to wait.
    #[inline(always)]
    fn try_recv_or_arm_waiter(&mut self) -> Option<Result<T, RecvError>> {
        let Self { inner, next } = self;
        let mut guard: TailLockGuard<'_> = inner.lock_tail();
        let tw: u64 = guard.unlocked_word();
        let tail: u64 = tw >> TAIL_SHIFT;
        if *next == tail {
            if inner.closed.load(Ordering::Acquire) {
                return Some(Err(RecvError::Closed));
            }
            guard.set_unlocked_word(tw | WAITER_BIT);
            return None;
        }
        let earliest: u64 = tail.saturating_sub(inner.cap as u64);
        if *next < earliest {
            let skipped: u64 = earliest - *next;
            *next = earliest;
            return Some(Err(RecvError::Lagged(skipped)));
        }
        let pos: u64 = *next;
        *next = pos + 1;
        let slot_ptr: *const MaybeUninit<T> =
            unsafe { inner.slots.get_unchecked((pos as usize) & inner.mask).get() };
        Some(Ok(unsafe { (*slot_ptr).assume_init_ref().clone() }))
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
            if let Some(res) = self.try_recv_or_arm_waiter() {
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
            if let Some(res) = self.try_recv_or_arm_waiter() {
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
        if *next == (inner.tail_waiter.load(Ordering::Acquire) >> TAIL_SHIFT) {
            if inner.closed.load(Ordering::Acquire) {
                return Err(TryRecvError::Closed);
            }
            return Err(TryRecvError::Empty);
        }
        let guard: TailLockGuard<'_> = inner.lock_tail();
        let tail: u64 = guard.unlocked_word() >> TAIL_SHIFT;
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

    /// Attempts to drain up to `max` pending messages into `out` under a single ring lock acquisition.
    ///
    /// Uses a wait-free atomic check when empty to avoid locking or writing when no messages are ready.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<T>` - Destination buffer appended with cloned messages.
    /// - `usize` - Maximum number of messages to receive in this batch.
    ///
    /// # Returns
    ///
    /// - `Result<usize, TryRecvError>` - Number of messages appended, or empty/lagged/closed error.
    #[inline]
    pub fn try_recv_batch_into(
        &mut self,
        out: &mut Vec<T>,
        max: usize,
    ) -> Result<usize, TryRecvError> {
        if max == 0 {
            return Ok(0);
        }
        let Self { inner, next } = self;
        let tail_peek: u64 = inner.tail_waiter.load(Ordering::Acquire) >> TAIL_SHIFT;
        if *next == tail_peek {
            if inner.closed.load(Ordering::Acquire) {
                return Err(TryRecvError::Closed);
            }
            return Err(TryRecvError::Empty);
        }
        let avail_est: usize = (tail_peek.saturating_sub(*next) as usize).min(max);
        out.reserve(avail_est);
        let guard: TailLockGuard<'_> = inner.lock_tail();
        let tail: u64 = guard.unlocked_word() >> TAIL_SHIFT;
        let earliest: u64 = tail.saturating_sub(inner.cap as u64);
        if *next < earliest {
            let skipped: u64 = earliest - *next;
            *next = earliest;
            return Err(TryRecvError::Lagged(skipped));
        }
        let take: usize = ((tail - *next) as usize).min(max);
        let cap: usize = inner.cap;
        let start_idx: usize = (*next as usize) & inner.mask;
        let first_len: usize = take.min(cap - start_idx);
        let second_len: usize = take - first_len;
        let base_ptr: *const T = inner.slots.as_ptr().cast::<T>();
        let first_slice: &[T] =
            unsafe { slice::from_raw_parts(base_ptr.add(start_idx), first_len) };
        out.extend_from_slice(first_slice);
        *next += first_len as u64;
        if second_len > 0 {
            let second_slice: &[T] = unsafe { slice::from_raw_parts(base_ptr, second_len) };
            out.extend_from_slice(second_slice);
            *next += second_len as u64;
        }
        Ok(take)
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
            let guard: TailLockGuard<'_> = inner.lock_tail();
            let _: usize = inner.rx_count.fetch_add(1, Ordering::AcqRel);
            guard.unlocked_word() >> TAIL_SHIFT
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
        (inner.tail_waiter.load(Ordering::Acquire) >> TAIL_SHIFT).saturating_sub(*next) as usize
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
