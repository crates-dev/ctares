use super::*;

/// Implements the `BroadcastTrait` for any type that also implements `Clone` and `Debug`.
/// This blanket implementation allows any clonable and debuggable type to be used in the broadcast system.
impl<T: Clone + Debug> BroadcastTrait for T {}

unsafe impl<T> Send for BroadcastInner<T> where T: BroadcastTrait + Send {}

unsafe impl<T> Sync for BroadcastInner<T> where T: BroadcastTrait + Send {}

/// Tail-lock flag inspection and release-value update helpers for [`TailLockGuard`].
impl TailLockGuard<'_> {
    /// Returns the unlocked `(revoked_bit | waiter_bit)` snapshot observed on lock acquisition.
    ///
    /// # Returns
    ///
    /// - `u32` - Unlocked `lock_flags` word with `LOCK_BIT` cleared.
    #[inline(always)]
    pub(crate) fn unlocked_flags(&self) -> u32 {
        let Self { unlocked_flags, .. } = self;
        *unlocked_flags
    }

    /// Updates the unlocked flags committed in the single release store when the guard drops.
    ///
    /// # Arguments
    ///
    /// - `u32` - New unlocked flags (`LOCK_BIT` must be `0`).
    #[inline(always)]
    pub(crate) fn set_unlocked_flags(&mut self, flags: u32) {
        let Self { unlocked_flags, .. } = self;
        *unlocked_flags = flags;
    }
}

/// Releases `LOCK_BIT` and publishes any updated waiter/revoked flags in one `Release` store.
impl Drop for TailLockGuard<'_> {
    /// Writes `unlocked_flags` (with `LOCK_BIT` cleared) using `Release` ordering.
    #[inline(always)]
    fn drop(&mut self) {
        let Self {
            lock_flags,
            unlocked_flags,
        } = self;
        lock_flags.store(*unlocked_flags, Ordering::Release);
    }
}

/// Releases biased single-producer ownership when [`BiasedOwnerGuard`] leaves scope.
impl<T: BroadcastTrait> Drop for BiasedOwnerGuard<'_, T> {
    /// Clears `owner_active` with release semantics.
    #[inline(always)]
    fn drop(&mut self) {
        let Self { inner } = self;
        inner.exit_biased_owner();
    }
}

/// Commits the updated ring tail and releases biased ownership when [`BiasedOwnerTailGuard`] leaves scope.
impl<T: BroadcastTrait> Drop for BiasedOwnerTailGuard<'_, T> {
    /// Stores `pos` into `inner.tail` and exits the biased owner Dekker section.
    #[inline(always)]
    fn drop(&mut self) {
        let Self { inner, pos } = self;
        inner.tail.store(*pos, Ordering::Relaxed);
        inner.exit_biased_owner();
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
    /// Allocates a new power-of-two ring buffer with capacity `>= 1` and `initial_rx` initial receivers.
    ///
    /// # Arguments
    ///
    /// - `usize` - Requested message capacity (rounded up to a power of two).
    /// - `usize` - Initial active receiver count (`0` standalone, `1` pre-subscribed).
    ///
    /// # Returns
    ///
    /// - `Self` - Initialized shared ring state.
    pub(crate) fn new_with_rx(capacity: usize, initial_rx: usize) -> Self {
        ensure_membarrier_registered();
        let cap: usize = capacity.next_power_of_two();
        let mut slots: Vec<UnsafeCell<MaybeUninit<T>>> = Vec::with_capacity(cap);
        unsafe {
            slots.set_len(cap);
        }
        Self {
            rx_count: AtomicUsize::new(initial_rx),
            closed: AtomicBool::new(false),
            owner_active: AtomicU32::new(0),
            lock_flags: AtomicU32::new(0),
            owner_tid: AtomicU64::new(OWNER_UNCLAIMED),
            tail: AtomicU64::new(0),
            cap,
            mask: cap - 1,
            slots: slots.into_boxed_slice(),
            tx_count: AtomicUsize::new(1),
            waiters: AtomicU64::new(0),
            notify: Notify::new(),
            parked_threads: UnsafeCell::new(Vec::new()),
        }
    }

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
        Self::new_with_rx(capacity, 0)
    }

    /// Issues the eight-channel biased-owner entry sequence and returns the OR-ed `lock_flags` words.
    ///
    /// # Arguments
    ///
    /// - `[&BroadcastInner<T>; 8]` - Eight channels biased to the calling thread.
    ///
    /// # Returns
    ///
    /// - `u32` - Bitwise OR of all eight `lock_flags` words observed after setting `owner_active = 1`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn enter_biased_owner_oct(inners: [&BroadcastInner<T>; 8]) -> u32 {
        let [i0, i1, i2, i3, i4, i5, i6, i7]: [&BroadcastInner<T>; 8] = inners;
        i0.owner_active.store(1, Ordering::Relaxed);
        i1.owner_active.store(1, Ordering::Relaxed);
        i2.owner_active.store(1, Ordering::Relaxed);
        i3.owner_active.store(1, Ordering::Relaxed);
        i4.owner_active.store(1, Ordering::Relaxed);
        i5.owner_active.store(1, Ordering::Relaxed);
        i6.owner_active.store(1, Ordering::Relaxed);
        i7.owner_active.store(1, Ordering::Relaxed);
        #[cfg(target_os = "linux")]
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        compiler_fence(Ordering::SeqCst);
        #[cfg(target_os = "windows")]
        compiler_fence(Ordering::SeqCst);
        #[cfg(not(target_os = "windows"))]
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        #[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
        fence(Ordering::SeqCst);
        let mut flags: u32 = i0.lock_flags.load(Ordering::Relaxed);
        flags |= i1.lock_flags.load(Ordering::Relaxed);
        flags |= i2.lock_flags.load(Ordering::Relaxed);
        flags |= i3.lock_flags.load(Ordering::Relaxed);
        flags |= i4.lock_flags.load(Ordering::Relaxed);
        flags |= i5.lock_flags.load(Ordering::Relaxed);
        flags |= i6.lock_flags.load(Ordering::Relaxed);
        flags |= i7.lock_flags.load(Ordering::Relaxed);
        flags
    }

    /// Exits eight biased single-producer Dekker sections using minimal platform release ordering.
    ///
    /// # Arguments
    ///
    /// - `[&BroadcastInner<T>; 8]` - Eight channels biased to the calling thread.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn exit_biased_owner_oct(inners: [&BroadcastInner<T>; 8]) {
        let [i0, i1, i2, i3, i4, i5, i6, i7]: [&BroadcastInner<T>; 8] = inners;
        #[cfg(target_os = "linux")]
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        {
            compiler_fence(Ordering::Release);
            i0.owner_active.store(0, Ordering::Relaxed);
            i1.owner_active.store(0, Ordering::Relaxed);
            i2.owner_active.store(0, Ordering::Relaxed);
            i3.owner_active.store(0, Ordering::Relaxed);
            i4.owner_active.store(0, Ordering::Relaxed);
            i5.owner_active.store(0, Ordering::Relaxed);
            i6.owner_active.store(0, Ordering::Relaxed);
            i7.owner_active.store(0, Ordering::Relaxed);
        }
        #[cfg(target_os = "windows")]
        {
            compiler_fence(Ordering::Release);
            i0.owner_active.store(0, Ordering::Relaxed);
            i1.owner_active.store(0, Ordering::Relaxed);
            i2.owner_active.store(0, Ordering::Relaxed);
            i3.owner_active.store(0, Ordering::Relaxed);
            i4.owner_active.store(0, Ordering::Relaxed);
            i5.owner_active.store(0, Ordering::Relaxed);
            i6.owner_active.store(0, Ordering::Relaxed);
            i7.owner_active.store(0, Ordering::Relaxed);
        }
        #[cfg(not(target_os = "windows"))]
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        #[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
        {
            i0.owner_active.store(0, Ordering::Release);
            i1.owner_active.store(0, Ordering::Release);
            i2.owner_active.store(0, Ordering::Release);
            i3.owner_active.store(0, Ordering::Release);
            i4.owner_active.store(0, Ordering::Release);
            i5.owner_active.store(0, Ordering::Release);
            i6.owner_active.store(0, Ordering::Release);
            i7.owner_active.store(0, Ordering::Release);
        }
    }

    /// Issues the four-channel biased-owner entry sequence and returns the OR-ed `lock_flags` words.
    ///
    /// # Arguments
    ///
    /// - `[&BroadcastInner<T>; 4]` - Four distinct channels biased to the calling thread.
    ///
    /// # Returns
    ///
    /// - `u32` - Bitwise OR of all four `lock_flags` words observed after setting `owner_active = 1`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn enter_biased_owner_quad(inners: [&BroadcastInner<T>; 4]) -> u32 {
        let [i0, i1, i2, i3]: [&BroadcastInner<T>; 4] = inners;
        #[cfg(target_os = "linux")]
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        {
            i0.owner_active.store(1, Ordering::Relaxed);
            i1.owner_active.store(1, Ordering::Relaxed);
            i2.owner_active.store(1, Ordering::Relaxed);
            i3.owner_active.store(1, Ordering::Relaxed);
            compiler_fence(Ordering::SeqCst);
            i0.lock_flags.load(Ordering::Relaxed)
                | i1.lock_flags.load(Ordering::Relaxed)
                | i2.lock_flags.load(Ordering::Relaxed)
                | i3.lock_flags.load(Ordering::Relaxed)
        }
        #[cfg(target_os = "windows")]
        {
            i0.owner_active.store(1, Ordering::Relaxed);
            i1.owner_active.store(1, Ordering::Relaxed);
            i2.owner_active.store(1, Ordering::Relaxed);
            i3.owner_active.store(1, Ordering::Relaxed);
            compiler_fence(Ordering::SeqCst);
            i0.lock_flags.load(Ordering::Relaxed)
                | i1.lock_flags.load(Ordering::Relaxed)
                | i2.lock_flags.load(Ordering::Relaxed)
                | i3.lock_flags.load(Ordering::Relaxed)
        }
        #[cfg(not(target_os = "windows"))]
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        #[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
        {
            i0.owner_active.store(1, Ordering::Relaxed);
            i1.owner_active.store(1, Ordering::Relaxed);
            i2.owner_active.store(1, Ordering::Relaxed);
            i3.owner_active.store(1, Ordering::Relaxed);
            fence(Ordering::SeqCst);
            i0.lock_flags.load(Ordering::Relaxed)
                | i1.lock_flags.load(Ordering::Relaxed)
                | i2.lock_flags.load(Ordering::Relaxed)
                | i3.lock_flags.load(Ordering::Relaxed)
        }
    }

    /// Exits four biased single-producer Dekker sections using minimal platform release ordering.
    ///
    /// # Arguments
    ///
    /// - `[&BroadcastInner<T>; 4]` - Four distinct channels biased to the calling thread.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn exit_biased_owner_quad(inners: [&BroadcastInner<T>; 4]) {
        let [i0, i1, i2, i3]: [&BroadcastInner<T>; 4] = inners;
        #[cfg(target_os = "linux")]
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        {
            compiler_fence(Ordering::Release);
            i0.owner_active.store(0, Ordering::Relaxed);
            i1.owner_active.store(0, Ordering::Relaxed);
            i2.owner_active.store(0, Ordering::Relaxed);
            i3.owner_active.store(0, Ordering::Relaxed);
        }
        #[cfg(target_os = "windows")]
        {
            compiler_fence(Ordering::Release);
            i0.owner_active.store(0, Ordering::Relaxed);
            i1.owner_active.store(0, Ordering::Relaxed);
            i2.owner_active.store(0, Ordering::Relaxed);
            i3.owner_active.store(0, Ordering::Relaxed);
        }
        #[cfg(not(target_os = "windows"))]
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        #[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
        {
            i0.owner_active.store(0, Ordering::Release);
            i1.owner_active.store(0, Ordering::Release);
            i2.owner_active.store(0, Ordering::Release);
            i3.owner_active.store(0, Ordering::Release);
        }
    }

    /// Issues the two-channel biased-owner entry sequence and returns the OR-ed `lock_flags` words.
    ///
    /// # Arguments
    ///
    /// - `&BroadcastInner<T>` - First channel inner state biased to the calling thread.
    /// - `&BroadcastInner<T>` - Second distinct channel inner state biased to the calling thread.
    ///
    /// # Returns
    ///
    /// - `u32` - Bitwise OR of both `lock_flags` words observed after setting `owner_active = 1`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn enter_biased_owner_pair(i0: &BroadcastInner<T>, i1: &BroadcastInner<T>) -> u32 {
        #[cfg(target_os = "linux")]
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        {
            i0.owner_active.store(1, Ordering::Relaxed);
            i1.owner_active.store(1, Ordering::Relaxed);
            compiler_fence(Ordering::SeqCst);
            i0.lock_flags.load(Ordering::Relaxed) | i1.lock_flags.load(Ordering::Relaxed)
        }
        #[cfg(target_os = "windows")]
        {
            i0.owner_active.store(1, Ordering::Relaxed);
            i1.owner_active.store(1, Ordering::Relaxed);
            compiler_fence(Ordering::SeqCst);
            i0.lock_flags.load(Ordering::Relaxed) | i1.lock_flags.load(Ordering::Relaxed)
        }
        #[cfg(not(target_os = "windows"))]
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        #[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
        {
            i0.owner_active.store(1, Ordering::Relaxed);
            i1.owner_active.store(1, Ordering::Relaxed);
            fence(Ordering::SeqCst);
            i0.lock_flags.load(Ordering::Relaxed) | i1.lock_flags.load(Ordering::Relaxed)
        }
    }

    /// Exits two biased single-producer Dekker sections using minimal platform release ordering.
    ///
    /// # Arguments
    ///
    /// - `&BroadcastInner<T>` - First channel biased to the calling thread.
    /// - `&BroadcastInner<T>` - Second distinct channel biased to the calling thread.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn exit_biased_owner_pair(i0: &BroadcastInner<T>, i1: &BroadcastInner<T>) {
        #[cfg(target_os = "linux")]
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        {
            compiler_fence(Ordering::Release);
            i0.owner_active.store(0, Ordering::Relaxed);
            i1.owner_active.store(0, Ordering::Relaxed);
        }
        #[cfg(target_os = "windows")]
        {
            compiler_fence(Ordering::Release);
            i0.owner_active.store(0, Ordering::Relaxed);
            i1.owner_active.store(0, Ordering::Relaxed);
        }
        #[cfg(not(target_os = "windows"))]
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        #[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
        {
            i0.owner_active.store(0, Ordering::Release);
            i1.owner_active.store(0, Ordering::Release);
        }
    }

    /// Enters the zero-RMW biased single-producer Dekker section and reads `lock_flags`.
    ///
    /// # Returns
    ///
    /// - `u32` - Observed `lock_flags` word ordered after setting `owner_active = 1`.
    #[inline(always)]
    pub(crate) fn enter_biased_owner(&self) -> u32 {
        let Self {
            owner_active,
            lock_flags,
            ..
        } = self;
        #[cfg(target_os = "linux")]
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        {
            owner_active.store(1, Ordering::Relaxed);
            compiler_fence(Ordering::SeqCst);
            lock_flags.load(Ordering::Relaxed)
        }
        #[cfg(target_os = "windows")]
        {
            owner_active.store(1, Ordering::Relaxed);
            compiler_fence(Ordering::SeqCst);
            lock_flags.load(Ordering::Relaxed)
        }
        #[cfg(not(target_os = "windows"))]
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        #[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
        {
            owner_active.store(1, Ordering::SeqCst);
            lock_flags.load(Ordering::SeqCst)
        }
    }

    /// Exits the zero-RMW biased single-producer Dekker section.
    #[inline(always)]
    pub(crate) fn exit_biased_owner(&self) {
        let Self { owner_active, .. } = self;
        #[cfg(target_os = "linux")]
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        {
            compiler_fence(Ordering::Release);
            owner_active.store(0, Ordering::Relaxed);
        }
        #[cfg(target_os = "windows")]
        {
            compiler_fence(Ordering::Release);
            owner_active.store(0, Ordering::Relaxed);
        }
        #[cfg(not(target_os = "windows"))]
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        #[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
        {
            owner_active.store(0, Ordering::Release);
        }
    }

    /// Waits for an in-flight biased single producer on another thread to exit before `lock_tail` proceeds.
    #[cold]
    #[inline(never)]
    fn drain_biased_owner(&self) {
        let Self { owner_active, .. } = self;
        #[cfg(target_os = "linux")]
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        {
            issue_asymmetric_writer_barrier();
            while owner_active.load(Ordering::Acquire) != 0 {
                spin_loop();
            }
        }
        #[cfg(target_os = "windows")]
        {
            issue_asymmetric_writer_barrier();
            while owner_active.load(Ordering::Acquire) != 0 {
                spin_loop();
            }
        }
        #[cfg(not(target_os = "windows"))]
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        #[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
        {
            while owner_active.load(Ordering::SeqCst) != 0 {
                spin_loop();
            }
        }
    }

    /// Lazily claims single-producer bias for `tid`, or permanently revokes bias on a second producer.
    ///
    /// # Arguments
    ///
    /// - `u64` - Previously observed `owner_tid` value (`!= tid` and `!= OWNER_REVOKED`).
    /// - `u64` - Calling producer thread token.
    #[cold]
    #[inline(never)]
    pub(crate) fn claim_or_revoke_owner(&self, owner: u64, tid: u64) {
        let Self { owner_tid, .. } = self;
        if owner == OWNER_UNCLAIMED {
            let _: Result<u64, u64> = owner_tid.compare_exchange(
                OWNER_UNCLAIMED,
                tid,
                Ordering::SeqCst,
                Ordering::Relaxed,
            );
            return;
        }
        let mut guard: TailLockGuard<'_> = self.lock_tail();
        let flags: u32 = guard.unlocked_flags();
        guard.set_unlocked_flags(flags | REVOKED_BIT);
        owner_tid.store(OWNER_REVOKED, Ordering::Release);
    }

    /// Cold spin path acquiring an already-contended `LOCK_BIT` inside `lock_flags`.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU32` - Target `lock_flags` atomic word.
    ///
    /// # Returns
    ///
    /// - `u32` - Previously unlocked `lock_flags` word observed upon acquiring `LOCK_BIT`.
    #[cold]
    #[inline(never)]
    fn acquire_tail_slow(lock_flags: &AtomicU32) -> u32 {
        loop {
            let prev: u32 = lock_flags.fetch_or(LOCK_BIT, Ordering::SeqCst);
            if (prev & LOCK_BIT) == 0 {
                return prev;
            }
            spin_loop();
        }
    }

    /// Acquires the ring spinlock bit in `lock_flags` with a single `fetch_or`.
    ///
    /// # Returns
    ///
    /// - `TailLockGuard<'_>` - Panic-safe RAII lock guard carrying the unlocked `lock_flags` word.
    #[inline(always)]
    pub(crate) fn lock_tail(&self) -> TailLockGuard<'_> {
        let Self {
            owner_tid,
            lock_flags,
            ..
        } = self;
        let prev: u32 = lock_flags.fetch_or(LOCK_BIT, Ordering::SeqCst);
        let flags: u32 = if (prev & LOCK_BIT) == 0 {
            prev
        } else {
            Self::acquire_tail_slow(lock_flags)
        };
        if (flags & REVOKED_BIT) == 0 {
            let owner: u64 = owner_tid.load(Ordering::SeqCst);
            if owner != OWNER_UNCLAIMED && owner != current_thread_token() {
                self.drain_biased_owner();
            }
        }
        TailLockGuard {
            lock_flags,
            unlocked_flags: flags,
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
            let flags: u32 = guard.unlocked_flags();
            guard.set_unlocked_flags(flags & !WAITER_BIT);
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

    /// Creates a new broadcast channel paired with its initial receiver without locking or extra atomic RMWs.
    ///
    /// # Arguments
    ///
    /// - `usize` - The maximum number of messages that can be buffered.
    ///
    /// # Returns
    ///
    /// - `(Self, BroadcastReceiver<T>)` - Newly created channel and initial receiver at cursor `0`.
    #[inline(always)]
    pub(crate) fn new_subscribed(capacity: usize) -> (Self, BroadcastReceiver<T>) {
        let inner: Arc<BroadcastInner<T>> = Arc::new(BroadcastInner::new_with_rx(capacity, 1));
        let rx: BroadcastReceiver<T> = BroadcastReceiver {
            inner: Arc::clone(&inner),
            next: 0,
        };
        (Self { inner }, rx)
    }

    /// Returns a reference to the shared ring buffer state.
    ///
    /// # Returns
    ///
    /// - `&Arc<BroadcastInner<T>>` - Shared ring state handle.
    #[inline(always)]
    pub(crate) fn get_inner(&self) -> &Arc<BroadcastInner<T>> {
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
        let tid: u64 = current_thread_token();
        if inner.owner_tid.load(Ordering::Relaxed) == tid {
            let flags: u32 = inner.enter_biased_owner();
            if (flags & FAST_BLOCK_MASK) == 0 {
                let _: usize = inner.rx_count.fetch_add(1, Ordering::AcqRel);
                let next: u64 = inner.tail.load(Ordering::Relaxed);
                inner.exit_biased_owner();
                return BroadcastReceiver {
                    inner: Arc::clone(inner),
                    next,
                };
            }
            inner.exit_biased_owner();
        }
        let next: u64 = {
            let _guard: TailLockGuard<'_> = inner.lock_tail();
            let _: usize = inner.rx_count.fetch_add(1, Ordering::AcqRel);
            inner.tail.load(Ordering::Relaxed)
        };
        BroadcastReceiver {
            inner: Arc::clone(inner),
            next,
        }
    }

    /// Slow or multi-producer send path acquiring `lock_tail` and waking pending receivers if armed.
    ///
    /// # Arguments
    ///
    /// - `&BroadcastInner<T>` - Shared ring state.
    /// - `T` - Message payload to publish.
    ///
    /// # Returns
    ///
    /// - `Option<T>` - Displaced slot value to drop outside the lock, if any.
    #[inline(never)]
    fn send_locked(inner: &BroadcastInner<T>, data: T) -> Option<T> {
        let (flags, prev): (u32, Option<T>) = {
            let mut guard: TailLockGuard<'_> = inner.lock_tail();
            let flags: u32 = guard.unlocked_flags();
            let pos: u64 = inner.tail.load(Ordering::Relaxed);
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
            inner.tail.store(pos + 1, Ordering::Relaxed);
            guard.set_unlocked_flags(flags & !WAITER_BIT);
            (flags, old)
        };
        if (flags & WAITER_BIT) != 0 {
            inner.wake_waiters();
        }
        prev
    }

    /// Writes one message directly into an already-entered biased owner ring slot and advances `tail`.
    ///
    /// # Arguments
    ///
    /// - `&BroadcastInner<T>` - Shared ring state whose biased owner section is currently active.
    /// - `T` - Message payload to publish.
    ///
    /// # Returns
    ///
    /// - `Option<T>` - Displaced slot value to drop outside the biased section, if any.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn write_biased_slot(inner: &BroadcastInner<T>, data: T) -> Option<T> {
        let pos: u64 = inner.tail.load(Ordering::Relaxed);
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
        inner.tail.store(pos + 1, Ordering::Relaxed);
        old
    }

    /// Sends eight messages across eight channels with overlapped 8-way Dekker biased-owner entry.
    ///
    /// # Arguments
    ///
    /// - `[&Broadcast<T>; 8]` - Eight target channel handles.
    /// - `[T; 8]` - Eight payload messages.
    /// - `u64` - Hoisted calling thread token from `current_thread_token()`.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of messages delivered to channels with at least one active receiver (`0..=8`).
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn send_oct_with_tid(channels: [&Broadcast<T>; 8], data: [T; 8], tid: u64) -> usize {
        let [c0, c1, c2, c3, c4, c5, c6, c7]: [&Broadcast<T>; 8] = channels;
        let [d0, d1, d2, d3, d4, d5, d6, d7]: [T; 8] = data;
        let i0: &BroadcastInner<T> = c0.get_inner();
        let i1: &BroadcastInner<T> = c1.get_inner();
        let i2: &BroadcastInner<T> = c2.get_inner();
        let i3: &BroadcastInner<T> = c3.get_inner();
        let i4: &BroadcastInner<T> = c4.get_inner();
        let i5: &BroadcastInner<T> = c5.get_inner();
        let i6: &BroadcastInner<T> = c6.get_inner();
        let i7: &BroadcastInner<T> = c7.get_inner();
        let mut owner_diff: u64 = i0.owner_tid.load(Ordering::Relaxed) ^ tid;
        owner_diff |= i1.owner_tid.load(Ordering::Relaxed) ^ tid;
        owner_diff |= i2.owner_tid.load(Ordering::Relaxed) ^ tid;
        owner_diff |= i3.owner_tid.load(Ordering::Relaxed) ^ tid;
        owner_diff |= i4.owner_tid.load(Ordering::Relaxed) ^ tid;
        owner_diff |= i5.owner_tid.load(Ordering::Relaxed) ^ tid;
        owner_diff |= i6.owner_tid.load(Ordering::Relaxed) ^ tid;
        owner_diff |= i7.owner_tid.load(Ordering::Relaxed) ^ tid;
        let mut all_rx: bool = i0.rx_count.load(Ordering::Relaxed) != 0;
        all_rx &= i1.rx_count.load(Ordering::Relaxed) != 0;
        all_rx &= i2.rx_count.load(Ordering::Relaxed) != 0;
        all_rx &= i3.rx_count.load(Ordering::Relaxed) != 0;
        all_rx &= i4.rx_count.load(Ordering::Relaxed) != 0;
        all_rx &= i5.rx_count.load(Ordering::Relaxed) != 0;
        all_rx &= i6.rx_count.load(Ordering::Relaxed) != 0;
        all_rx &= i7.rx_count.load(Ordering::Relaxed) != 0;
        if (owner_diff == 0) & all_rx {
            let inners: [&BroadcastInner<T>; 8] = [i0, i1, i2, i3, i4, i5, i6, i7];
            let flags: u32 = BroadcastInner::<T>::enter_biased_owner_oct(inners);
            if (flags & FAST_BLOCK_MASK) == 0 {
                let o0: Option<T> = Self::write_biased_slot(i0, d0);
                let o1: Option<T> = Self::write_biased_slot(i1, d1);
                let o2: Option<T> = Self::write_biased_slot(i2, d2);
                let o3: Option<T> = Self::write_biased_slot(i3, d3);
                let o4: Option<T> = Self::write_biased_slot(i4, d4);
                let o5: Option<T> = Self::write_biased_slot(i5, d5);
                let o6: Option<T> = Self::write_biased_slot(i6, d6);
                let o7: Option<T> = Self::write_biased_slot(i7, d7);
                BroadcastInner::<T>::exit_biased_owner_oct(inners);
                drop(o0);
                drop(o1);
                drop(o2);
                drop(o3);
                drop(o4);
                drop(o5);
                drop(o6);
                drop(o7);
                return 8;
            }
            BroadcastInner::<T>::exit_biased_owner_oct(inners);
        }
        Self::send_quad_with_tid((c0, c1, c2, c3), (d0, d1, d2, d3), tid)
            + Self::send_quad_with_tid((c4, c5, c6, c7), (d4, d5, d6, d7), tid)
    }

    /// Sends four messages across four channels with overlapped 4-way Dekker biased-owner entry.
    ///
    /// # Arguments
    ///
    /// - `(&Broadcast<T>, &Broadcast<T>, &Broadcast<T>, &Broadcast<T>)` - Four target channel handles.
    /// - `(T, T, T, T)` - Four payload messages.
    /// - `u64` - Hoisted calling thread token from `current_thread_token()`.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of messages delivered to channels with at least one active receiver (`0..=4`).
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn send_quad_with_tid(
        channels: (&Broadcast<T>, &Broadcast<T>, &Broadcast<T>, &Broadcast<T>),
        data: (T, T, T, T),
        tid: u64,
    ) -> usize {
        let (c0, c1, c2, c3): (&Broadcast<T>, &Broadcast<T>, &Broadcast<T>, &Broadcast<T>) =
            channels;
        let (d0, d1, d2, d3): (T, T, T, T) = data;
        let i0: &BroadcastInner<T> = c0.get_inner();
        let i1: &BroadcastInner<T> = c1.get_inner();
        let i2: &BroadcastInner<T> = c2.get_inner();
        let i3: &BroadcastInner<T> = c3.get_inner();
        let all_owned: bool = ((i0.owner_tid.load(Ordering::Relaxed) ^ tid)
            | (i1.owner_tid.load(Ordering::Relaxed) ^ tid)
            | (i2.owner_tid.load(Ordering::Relaxed) ^ tid)
            | (i3.owner_tid.load(Ordering::Relaxed) ^ tid))
            == 0;
        let all_rx: bool = (i0.rx_count.load(Ordering::Relaxed) != 0)
            & (i1.rx_count.load(Ordering::Relaxed) != 0)
            & (i2.rx_count.load(Ordering::Relaxed) != 0)
            & (i3.rx_count.load(Ordering::Relaxed) != 0);
        if all_owned & all_rx {
            let flags: u32 = BroadcastInner::<T>::enter_biased_owner_quad([i0, i1, i2, i3]);
            if (flags & FAST_BLOCK_MASK) == 0 {
                let o0: Option<T> = Self::write_biased_slot(i0, d0);
                let o1: Option<T> = Self::write_biased_slot(i1, d1);
                let o2: Option<T> = Self::write_biased_slot(i2, d2);
                let o3: Option<T> = Self::write_biased_slot(i3, d3);
                BroadcastInner::<T>::exit_biased_owner_quad([i0, i1, i2, i3]);
                drop(o0);
                drop(o1);
                drop(o2);
                drop(o3);
                return 4;
            }
            BroadcastInner::<T>::exit_biased_owner_quad([i0, i1, i2, i3]);
        }
        Self::send_pair_with_tid(c0, c1, d0, d1, tid)
            + Self::send_pair_with_tid(c2, c3, d2, d3, tid)
    }

    /// Sends two messages across two channels with zero register spilling and overlapped Dekker entry.
    ///
    /// # Arguments
    ///
    /// - `&Broadcast<T>` - First target channel handle.
    /// - `&Broadcast<T>` - Second target channel handle.
    /// - `T` - First payload message.
    /// - `T` - Second payload message.
    /// - `u64` - Hoisted calling thread token from `current_thread_token()`.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of messages delivered to channels with at least one active receiver (`0..=2`).
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn send_pair_with_tid(
        c0: &Broadcast<T>,
        c1: &Broadcast<T>,
        d0: T,
        d1: T,
        tid: u64,
    ) -> usize {
        let i0: &BroadcastInner<T> = c0.get_inner();
        let i1: &BroadcastInner<T> = c1.get_inner();
        let both_owned: bool = ((i0.owner_tid.load(Ordering::Relaxed) ^ tid)
            | (i1.owner_tid.load(Ordering::Relaxed) ^ tid))
            == 0;
        let both_rx: bool =
            (i0.rx_count.load(Ordering::Relaxed) != 0) & (i1.rx_count.load(Ordering::Relaxed) != 0);
        if both_owned & both_rx {
            let flags: u32 = BroadcastInner::<T>::enter_biased_owner_pair(i0, i1);
            if (flags & FAST_BLOCK_MASK) == 0 {
                let o0: Option<T> = Self::write_biased_slot(i0, d0);
                let o1: Option<T> = Self::write_biased_slot(i1, d1);
                BroadcastInner::<T>::exit_biased_owner_pair(i0, i1);
                drop(o0);
                drop(o1);
                return 2;
            }
            BroadcastInner::<T>::exit_biased_owner_pair(i0, i1);
        }
        usize::from(c0.send_with_tid(d0, tid).is_ok())
            + usize::from(c1.send_with_tid(d1, tid).is_ok())
    }

    /// Sends a message using a caller-hoisted thread token to eliminate repeated TLS/register reads in batch loops.
    ///
    /// # Arguments
    ///
    /// - `T` - Message payload to broadcast.
    /// - `u64` - Calling thread token from `current_thread_token()`.
    ///
    /// # Returns
    ///
    /// - `Result<usize, SendError<T>>` - Active receiver count on success or `SendError` if zero receivers.
    #[inline(always)]
    pub(crate) fn send_with_tid(&self, data: T, tid: u64) -> Result<usize, SendError<T>> {
        let inner: &BroadcastInner<T> = self.get_inner();
        let rx: usize = inner.rx_count.load(Ordering::Relaxed);
        if rx == 0 {
            return Err(SendError(data));
        }
        let owner: u64 = inner.owner_tid.load(Ordering::Relaxed);
        if owner == tid {
            let flags: u32 = inner.enter_biased_owner();
            if (flags & FAST_BLOCK_MASK) == 0 {
                let pos: u64 = inner.tail.load(Ordering::Relaxed);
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
                inner.tail.store(pos + 1, Ordering::Relaxed);
                inner.exit_biased_owner();
                drop(old);
                return Ok(rx);
            }
            inner.exit_biased_owner();
        } else if owner != OWNER_REVOKED {
            inner.claim_or_revoke_owner(owner, tid);
        }
        drop(Self::send_locked(inner, data));
        Ok(rx)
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
        self.send_with_tid(data, current_thread_token())
    }

    /// Returns a raw pointer to the underlying [`BroadcastInner`] for L1 prefetching.
    ///
    /// # Returns
    ///
    /// - `*const BroadcastInner<T>` - Raw pointer to shared channel state.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn inner_ptr(&self) -> *const BroadcastInner<T> {
        Arc::as_ptr(self.get_inner())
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

    /// Implements the `write_chunk_into_ring` operation on [`Self`].
    ///
    /// # Arguments
    ///
    /// - `&BroadcastInner<T>` - Shared reference to a `BroadcastInner<T>`.
    /// - `&mut StackChunk<T>` - Mutable reference to a `StackChunk<T>` (mutated in place).
    /// - `usize` - A non-negative integer (`usize`).
    /// - `u64` - A `u64` parameter.
    /// - `&mut StackChunk<T>` - Mutable reference to a `StackChunk<T>` (mutated in place).
    ///
    /// # Returns
    ///
    /// - `u64` - A `u64` value.
    #[inline(always)]
    fn write_chunk_into_ring(
        inner: &BroadcastInner<T>,
        chunk: &mut StackChunk<T>,
        count: usize,
        mut pos: u64,
        displaced: &mut StackChunk<T>,
    ) -> u64 {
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
        pos
    }

    /// Slow or multi-producer chunk commit path acquiring `lock_tail`.
    ///
    /// # Arguments
    ///
    /// - `&BroadcastInner<T>` - Shared ring state.
    /// - `&mut StackChunk<T>` - Non-empty staged message chunk (`len` already zeroed).
    /// - `usize` - Number of messages in `chunk`.
    /// - `&mut StackChunk<T>` - Output buffer collecting displaced values to drop outside the lock.
    #[cold]
    #[inline(never)]
    fn commit_send_chunk_locked(
        inner: &BroadcastInner<T>,
        chunk: &mut StackChunk<T>,
        count: usize,
        displaced: &mut StackChunk<T>,
    ) {
        let flags: u32 = {
            let mut guard: TailLockGuard<'_> = inner.lock_tail();
            let flags: u32 = guard.unlocked_flags();
            let pos: u64 = inner.tail.load(Ordering::Relaxed);
            let next_pos: u64 = Self::write_chunk_into_ring(inner, chunk, count, pos, displaced);
            inner.tail.store(next_pos, Ordering::Relaxed);
            guard.set_unlocked_flags(flags & !WAITER_BIT);
            flags
        };
        if (flags & WAITER_BIT) != 0 {
            inner.wake_waiters();
        }
    }

    /// Publishes a staged chunk of `1..=SEND_BATCH_CHUNK` messages using a caller-hoisted thread token.
    ///
    /// # Arguments
    ///
    /// - `&BroadcastInner<T>` - Shared ring state.
    /// - `&mut StackChunk<T>` - Non-empty staged message chunk drained into the ring.
    /// - `u64` - Calling thread token from `current_thread_token()`.
    #[inline(always)]
    fn commit_send_chunk_with_tid(inner: &BroadcastInner<T>, chunk: &mut StackChunk<T>, tid: u64) {
        let count: usize = chunk.len;
        chunk.len = 0;
        let owner: u64 = inner.owner_tid.load(Ordering::Relaxed);
        if owner == tid {
            let flags: u32 = inner.enter_biased_owner();
            if (flags & FAST_BLOCK_MASK) == 0 {
                let pos: u64 = inner.tail.load(Ordering::Relaxed);
                if !mem::needs_drop::<T>() && count <= inner.cap {
                    let cap: usize = inner.cap;
                    let start_idx: usize = (pos as usize) & inner.mask;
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
                    inner.tail.store(pos + count as u64, Ordering::Relaxed);
                    inner.exit_biased_owner();
                    return;
                }
                let mut displaced: StackChunk<T> = StackChunk::new();
                let next_pos: u64 =
                    Self::write_chunk_into_ring(inner, chunk, count, pos, &mut displaced);
                inner.tail.store(next_pos, Ordering::Relaxed);
                inner.exit_biased_owner();
                drop(displaced);
                return;
            }
            inner.exit_biased_owner();
        } else if owner != OWNER_REVOKED {
            inner.claim_or_revoke_owner(owner, tid);
        }
        let mut displaced: StackChunk<T> = StackChunk::new();
        Self::commit_send_chunk_locked(inner, chunk, count, &mut displaced);
        drop(displaced);
    }

    /// Publishes a staged chunk of `1..=SEND_BATCH_CHUNK` messages under a single ring lock.
    ///
    /// # Arguments
    ///
    /// - `&BroadcastInner<T>` - Shared ring state.
    /// - `&mut StackChunk<T>` - Non-empty staged message chunk drained into the ring.
    #[inline(always)]
    fn commit_send_chunk(inner: &BroadcastInner<T>, chunk: &mut StackChunk<T>) {
        Self::commit_send_chunk_with_tid(inner, chunk, current_thread_token());
    }

    /// Writes `items` directly into the ring slots using 4-way unrolled cloning when `!needs_drop::<T>()`.
    ///
    /// # Arguments
    ///
    /// - `&BroadcastInner<T>` - Biased-owner channel inner state.
    /// - `&[T]` - Non-empty source slice with `items.len() <= inner.cap`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn write_slice_direct_biased(inner: &BroadcastInner<T>, items: &[T]) {
        let len: usize = items.len();
        let pos: u64 = inner.tail.load(Ordering::Relaxed);
        let cap: usize = inner.cap;
        let start_idx: usize = (pos as usize) & inner.mask;
        let first: usize = len.min(cap - start_idx);
        let slots_ptr: *mut MaybeUninit<T> =
            inner.slots.as_ptr().cast::<MaybeUninit<T>>().cast_mut();
        let mut idx: usize = 0;
        let mut dst_idx: usize = start_idx;
        while idx + 3 < first {
            unsafe {
                slots_ptr
                    .add(dst_idx)
                    .write(MaybeUninit::new(items.get_unchecked(idx).clone()));
                slots_ptr
                    .add(dst_idx + 1)
                    .write(MaybeUninit::new(items.get_unchecked(idx + 1).clone()));
                slots_ptr
                    .add(dst_idx + 2)
                    .write(MaybeUninit::new(items.get_unchecked(idx + 2).clone()));
                slots_ptr
                    .add(dst_idx + 3)
                    .write(MaybeUninit::new(items.get_unchecked(idx + 3).clone()));
            }
            idx += 4;
            dst_idx += 4;
        }
        while idx < first {
            unsafe {
                slots_ptr
                    .add(dst_idx)
                    .write(MaybeUninit::new(items.get_unchecked(idx).clone()));
            }
            idx += 1;
            dst_idx += 1;
        }
        let mut wrap_dst: usize = 0;
        while idx < len {
            unsafe {
                slots_ptr
                    .add(wrap_dst)
                    .write(MaybeUninit::new(items.get_unchecked(idx).clone()));
            }
            idx += 1;
            wrap_dst += 1;
        }
        inner.tail.store(pos + len as u64, Ordering::Relaxed);
    }

    /// Broadcasts a burst run `(d0, d1, ...)` from `iter` directly into ring slots under one biased owner guard.
    ///
    /// # Arguments
    ///
    /// - `T` - First payload in the burst run.
    /// - `T` - Second payload in the burst run.
    /// - `&mut I` - Remaining iterator yielding `(K, T)` pairs.
    /// - `u64` - Hoisted calling thread token from `current_thread_token()`.
    /// - `F` - Predicate returning `true` while consecutive keys match the burst run key.
    ///
    /// # Returns
    ///
    /// - `DirectBurstResult<K, T>` - `Ok((sent, pending))` when handled directly under biased ownership, or `Err((d0, d1))` to fall back to chunk staging.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn try_send_burst_direct<K, I, F>(
        &self,
        d0: T,
        d1: T,
        iter: &mut I,
        tid: u64,
        mut matches_key: F,
    ) -> DirectBurstResult<K, T>
    where
        I: Iterator<Item = (K, T)>,
        F: FnMut(&K) -> bool,
    {
        if mem::needs_drop::<T>() {
            return Err((d0, d1));
        }
        let inner: &BroadcastInner<T> = self.get_inner();
        let mut owner: u64 = inner.owner_tid.load(Ordering::Relaxed);
        if owner == OWNER_UNCLAIMED {
            inner.claim_or_revoke_owner(owner, tid);
            owner = inner.owner_tid.load(Ordering::Relaxed);
        }
        if owner != tid {
            return Err((d0, d1));
        }
        let flags: u32 = inner.enter_biased_owner();
        if (flags & FAST_BLOCK_MASK) != 0 {
            inner.exit_biased_owner();
            return Err((d0, d1));
        }
        let mask: usize = inner.mask;
        let slots_ptr: *mut MaybeUninit<T> =
            inner.slots.as_ptr().cast::<MaybeUninit<T>>().cast_mut();
        let mut guard: BiasedOwnerTailGuard<'_, T> = BiasedOwnerTailGuard {
            inner,
            pos: inner.tail.load(Ordering::Relaxed),
        };
        unsafe {
            slots_ptr
                .add((guard.pos as usize) & mask)
                .write(MaybeUninit::new(d0));
            guard.pos += 1;
            slots_ptr
                .add((guard.pos as usize) & mask)
                .write(MaybeUninit::new(d1));
            guard.pos += 1;
        }
        let mut sent: usize = 2;
        let mut pending: Option<(K, T)> = None;
        for (rk, rd) in iter.by_ref() {
            if !matches_key(&rk) {
                pending = Some((rk, rd));
                break;
            }
            unsafe {
                slots_ptr
                    .add((guard.pos as usize) & mask)
                    .write(MaybeUninit::new(rd));
            }
            guard.pos += 1;
            sent += 1;
        }
        drop(guard);
        Ok((sent, pending))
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
        let tid: u64 = current_thread_token();
        if !mem::needs_drop::<T>() {
            let mut owner: u64 = inner.owner_tid.load(Ordering::Relaxed);
            if owner == OWNER_UNCLAIMED {
                inner.claim_or_revoke_owner(owner, tid);
                owner = inner.owner_tid.load(Ordering::Relaxed);
            }
            if owner == tid {
                let flags: u32 = inner.enter_biased_owner();
                if (flags & FAST_BLOCK_MASK) == 0 {
                    let mask: usize = inner.mask;
                    let slots_ptr: *mut MaybeUninit<T> =
                        inner.slots.as_ptr().cast::<MaybeUninit<T>>().cast_mut();
                    let mut guard: BiasedOwnerTailGuard<'_, T> = BiasedOwnerTailGuard {
                        inner,
                        pos: inner.tail.load(Ordering::Relaxed),
                    };
                    let mut delivered: usize = 0;
                    for item in items {
                        if inner.rx_count.load(Ordering::Relaxed) == 0 {
                            break;
                        }
                        unsafe {
                            slots_ptr
                                .add((guard.pos as usize) & mask)
                                .write(MaybeUninit::new(item));
                        }
                        guard.pos += 1;
                        delivered += 1;
                    }
                    drop(guard);
                    return delivered;
                }
                inner.exit_biased_owner();
            }
        }
        let mut delivered: usize = 0;
        let mut chunk: StackChunk<T> = StackChunk::new();
        if !mem::needs_drop::<T>() {
            let mut count: usize = 0;
            let buf_ptr: *mut MaybeUninit<T> = chunk.buf.as_mut_ptr();
            for item in items {
                if inner.rx_count.load(Ordering::Relaxed) == 0 {
                    break;
                }
                unsafe {
                    buf_ptr.add(count).write(MaybeUninit::new(item));
                }
                count += 1;
                delivered += 1;
                if count == SEND_BATCH_CHUNK {
                    chunk.len = count;
                    count = 0;
                    Self::commit_send_chunk_with_tid(inner, &mut chunk, tid);
                }
            }
            if count > 0 {
                chunk.len = count;
                Self::commit_send_chunk_with_tid(inner, &mut chunk, tid);
            }
            return delivered;
        }
        for item in items {
            if inner.rx_count.load(Ordering::Relaxed) == 0 {
                break;
            }
            unsafe {
                chunk.push_unchecked(item);
            }
            delivered += 1;
            if chunk.len == SEND_BATCH_CHUNK {
                Self::commit_send_chunk_with_tid(inner, &mut chunk, tid);
            }
        }
        if chunk.len > 0 {
            Self::commit_send_chunk_with_tid(inner, &mut chunk, tid);
        }
        delivered
    }

    /// Writes a mapped slice directly into ring slots using 4-way unrolled extraction when `!needs_drop::<T>()`.
    ///
    /// # Arguments
    ///
    /// - `&BroadcastInner<T>` - Biased-owner channel inner state.
    /// - `&[Item]` - Non-empty source slice with `items.len() <= inner.cap`.
    /// - `F` - Element extractor returning cloned `T` for each item.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn write_mapped_slice_direct_biased<Item, F>(
        inner: &BroadcastInner<T>,
        items: &[Item],
        extract: F,
    ) where
        F: Copy + Fn(&Item) -> T,
    {
        let len: usize = items.len();
        let pos: u64 = inner.tail.load(Ordering::Relaxed);
        let cap: usize = inner.cap;
        let start_idx: usize = (pos as usize) & inner.mask;
        let first: usize = len.min(cap - start_idx);
        let slots_ptr: *mut MaybeUninit<T> =
            inner.slots.as_ptr().cast::<MaybeUninit<T>>().cast_mut();
        let mut idx: usize = 0;
        let mut dst_idx: usize = start_idx;
        while idx + 3 < first {
            unsafe {
                slots_ptr
                    .add(dst_idx)
                    .write(MaybeUninit::new(extract(items.get_unchecked(idx))));
                slots_ptr
                    .add(dst_idx + 1)
                    .write(MaybeUninit::new(extract(items.get_unchecked(idx + 1))));
                slots_ptr
                    .add(dst_idx + 2)
                    .write(MaybeUninit::new(extract(items.get_unchecked(idx + 2))));
                slots_ptr
                    .add(dst_idx + 3)
                    .write(MaybeUninit::new(extract(items.get_unchecked(idx + 3))));
            }
            idx += 4;
            dst_idx += 4;
        }
        while idx < first {
            unsafe {
                slots_ptr
                    .add(dst_idx)
                    .write(MaybeUninit::new(extract(items.get_unchecked(idx))));
            }
            idx += 1;
            dst_idx += 1;
        }
        let mut wrap_dst: usize = 0;
        while idx < len {
            unsafe {
                slots_ptr
                    .add(wrap_dst)
                    .write(MaybeUninit::new(extract(items.get_unchecked(idx))));
            }
            idx += 1;
            wrap_dst += 1;
        }
        inner.tail.store(pos + len as u64, Ordering::Relaxed);
    }

    /// Broadcasts a slice of mapped items using a caller-hoisted thread token and zero-double-copy biased writes.
    ///
    /// # Arguments
    ///
    /// - `&[Item]` - Slice of source records whose payloads are cloned via `extract`.
    /// - `u64` - Hoisted calling thread token from `current_thread_token()`.
    /// - `F` - Element extractor returning cloned `T` for each item.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of messages delivered (`items.len()` if active receivers exist, else `0`).
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn send_mapped_slice_with_tid<Item, F>(
        &self,
        items: &[Item],
        tid: u64,
        extract: F,
    ) -> usize
    where
        F: Copy + Fn(&Item) -> T,
    {
        let inner: &BroadcastInner<T> = self.get_inner();
        let len: usize = items.len();
        if inner.rx_count.load(Ordering::Relaxed) == 0 {
            return 0;
        }
        if !mem::needs_drop::<T>() {
            let mut owner: u64 = inner.owner_tid.load(Ordering::Relaxed);
            if owner == OWNER_UNCLAIMED {
                inner.claim_or_revoke_owner(owner, tid);
                owner = inner.owner_tid.load(Ordering::Relaxed);
            }
            if owner == tid {
                let flags: u32 = inner.enter_biased_owner();
                let guard: BiasedOwnerGuard<'_, T> = BiasedOwnerGuard { inner };
                if (flags & FAST_BLOCK_MASK) == 0 {
                    let cap: usize = inner.cap;
                    if len <= cap {
                        Self::write_mapped_slice_direct_biased(inner, items, extract);
                    } else {
                        let mut off: usize = 0;
                        while off < len {
                            let take: usize = cap.min(len - off);
                            Self::write_mapped_slice_direct_biased(
                                inner,
                                unsafe { items.get_unchecked(off..off + take) },
                                extract,
                            );
                            off += take;
                        }
                    }
                    drop(guard);
                    return len;
                }
                drop(guard);
            }
        }
        let mut chunk: StackChunk<T> = StackChunk::new();
        let mut offset: usize = 0;
        while offset < len {
            let take: usize = SEND_BATCH_CHUNK.min(len - offset);
            let mut idx: usize = 0;
            while idx < take {
                unsafe {
                    chunk
                        .buf
                        .get_unchecked_mut(idx)
                        .write(extract(items.get_unchecked(offset + idx)));
                }
                idx += 1;
            }
            chunk.len = take;
            Self::commit_send_chunk_with_tid(inner, &mut chunk, tid);
            offset += take;
        }
        len
    }

    /// Broadcasts a slice of messages using a caller-hoisted thread token and zero-double-copy biased writes.
    ///
    /// # Arguments
    ///
    /// - `&[T]` - Slice of messages cloned into the channel ring buffer.
    /// - `u64` - Hoisted calling thread token from `current_thread_token()`.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of messages delivered (`items.len()` if active receivers exist, else `0`).
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn send_slice_with_tid(&self, items: &[T], tid: u64) -> usize {
        let inner: &BroadcastInner<T> = self.get_inner();
        let len: usize = items.len();
        if len == 0 || inner.rx_count.load(Ordering::Relaxed) == 0 {
            return 0;
        }
        if !mem::needs_drop::<T>() {
            let mut owner: u64 = inner.owner_tid.load(Ordering::Relaxed);
            if owner == OWNER_UNCLAIMED {
                inner.claim_or_revoke_owner(owner, tid);
                owner = inner.owner_tid.load(Ordering::Relaxed);
            }
            if owner == tid {
                let flags: u32 = inner.enter_biased_owner();
                let guard: BiasedOwnerGuard<'_, T> = BiasedOwnerGuard { inner };
                if (flags & FAST_BLOCK_MASK) == 0 {
                    let cap: usize = inner.cap;
                    if len <= cap {
                        Self::write_slice_direct_biased(inner, items);
                    } else {
                        let mut off: usize = 0;
                        while off < len {
                            let take: usize = cap.min(len - off);
                            Self::write_slice_direct_biased(inner, unsafe {
                                items.get_unchecked(off..off + take)
                            });
                            off += take;
                        }
                    }
                    drop(guard);
                    return len;
                }
                drop(guard);
            }
        }
        let mut chunk: StackChunk<T> = StackChunk::new();
        let mut offset: usize = 0;
        while offset < len {
            let take: usize = SEND_BATCH_CHUNK.min(len - offset);
            let mut idx: usize = 0;
            while idx < take {
                unsafe {
                    chunk
                        .buf
                        .get_unchecked_mut(idx)
                        .write(items.get_unchecked(offset + idx).clone());
                }
                idx += 1;
            }
            chunk.len = take;
            Self::commit_send_chunk_with_tid(inner, &mut chunk, tid);
            offset += take;
        }
        len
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
        self.send_slice_with_tid(items, current_thread_token())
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
    pub(crate) fn get_inner(&self) -> &Arc<BroadcastInner<T>> {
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
        let flags: u32 = guard.unlocked_flags();
        let tail: u64 = inner.tail.load(Ordering::Relaxed);
        if *next == tail {
            if inner.closed.load(Ordering::Acquire) {
                return Some(Err(RecvError::Closed));
            }
            guard.set_unlocked_flags(flags | WAITER_BIT);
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

    /// Reads one pending broadcast item while mutual exclusion over `tail` and `slots` is held.
    ///
    /// # Arguments
    ///
    /// - `&BroadcastInner<T>` - Shared ring state locked or biased-owned by the caller.
    /// - `&mut u64` - Receiver cursor advanced on read or lag.
    ///
    /// # Returns
    ///
    /// - `Result<T, TryRecvError>` - Cloned message or lag error.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn read_one_locked(inner: &BroadcastInner<T>, next: &mut u64) -> Result<T, TryRecvError> {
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

    /// Drains up to `max` pending messages into `out` while mutual exclusion over `tail` and `slots` is held.
    ///
    /// # Arguments
    ///
    /// - `&BroadcastInner<T>` - Shared ring state locked or biased-owned by the caller.
    /// - `&mut u64` - Receiver cursor advanced by the drained count or lag skip.
    /// - `&mut Vec<T>` - Pre-reserved destination buffer appended with cloned messages.
    /// - `usize` - Positive maximum number of messages to drain.
    ///
    /// # Returns
    ///
    /// - `Result<usize, TryRecvError>` - Number of messages appended or lag error.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn drain_batch_locked(
        inner: &BroadcastInner<T>,
        next: &mut u64,
        out: &mut Vec<T>,
        max: usize,
    ) -> Result<usize, TryRecvError> {
        let tail: u64 = inner.tail.load(Ordering::Relaxed);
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
        let tid: u64 = current_thread_token();
        if inner.owner_tid.load(Ordering::Relaxed) == tid {
            let flags: u32 = inner.enter_biased_owner();
            let guard: BiasedOwnerGuard<'_, T> = BiasedOwnerGuard { inner };
            if (flags & FAST_BLOCK_MASK) == 0 {
                return Self::read_one_locked(inner, next);
            }
            drop(guard);
        }
        let _guard: TailLockGuard<'_> = inner.lock_tail();
        Self::read_one_locked(inner, next)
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
        let tail_peek: u64 = inner.tail.load(Ordering::Acquire);
        if *next == tail_peek {
            if inner.closed.load(Ordering::Acquire) {
                return Err(TryRecvError::Closed);
            }
            return Err(TryRecvError::Empty);
        }
        let avail_est: usize = (tail_peek.saturating_sub(*next) as usize).min(max);
        out.reserve(avail_est);
        let _guard: TailLockGuard<'_> = inner.lock_tail();
        Self::drain_batch_locked(inner, next, out, max)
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
        let tid: u64 = current_thread_token();
        if inner.owner_tid.load(Ordering::Relaxed) == tid {
            let flags: u32 = inner.enter_biased_owner();
            if (flags & FAST_BLOCK_MASK) == 0 {
                let _: usize = inner.rx_count.fetch_add(1, Ordering::AcqRel);
                let next: u64 = inner.tail.load(Ordering::Relaxed);
                inner.exit_biased_owner();
                return Self {
                    inner: Arc::clone(inner),
                    next,
                };
            }
            inner.exit_biased_owner();
        }
        let next: u64 = {
            let _guard: TailLockGuard<'_> = inner.lock_tail();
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
