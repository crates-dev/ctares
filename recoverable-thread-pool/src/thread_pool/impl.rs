use super::*;

unsafe impl Send for InlineTask {}

unsafe impl Send for DequeBuffer {}

unsafe impl Sync for DequeBuffer {}

unsafe impl Send for ChaseLevDeque {}

unsafe impl Sync for ChaseLevDeque {}

unsafe impl Send for PaddedInbox {}

unsafe impl Sync for PaddedInbox {}

unsafe impl Send for FastRing {}

unsafe impl Sync for FastRing {}

unsafe impl Send for WorkerSlot {}

unsafe impl Sync for WorkerSlot {}

unsafe impl Send for SingleProducerLane {}

unsafe impl Sync for SingleProducerLane {}

/// Writes back the register-resident resume index when leaving a `catch_unwind` frame.
impl Drop for ResumeIndexGuard<'_> {
    /// Persists the next resume index into the outer recovery cursor on normal exit or unwind.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn drop(&mut self) {
        let Self { out, cur } = self;
        **out = *cur;
    }
}

/// Inherent implementation of [`SingleProducerLane`].
impl SingleProducerLane {
    /// Creates an unclaimed single-producer dispatch lane.
    ///
    /// # Returns
    ///
    /// - `Self` - Unclaimed single-producer lane.
    #[inline(always)]
    pub(crate) fn new() -> Self {
        Self {
            owner_tid: CachePadded::new(AtomicUsize::new(SP_LANE_UNCLAIMED)),
            cursor: UnsafeCell::new(1),
            home: AtomicUsize::new(0),
        }
    }

    /// Reads the calling thread's unique odd token from hardware TLS registers or TLS fallback.
    ///
    /// # Returns
    ///
    /// - `usize` - Non-zero odd thread token (never `0` or `2`).
    #[inline(always)]
    pub(crate) fn current_tid() -> usize {
        let raw: usize;
        #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
        unsafe {
            asm!(
                "mrs {}, tpidrro_el0",
                out(reg) raw,
                options(pure, nomem, nostack, preserves_flags),
            );
        }
        #[cfg(all(target_arch = "aarch64", target_os = "linux"))]
        unsafe {
            asm!(
                "mrs {}, tpidr_el0",
                out(reg) raw,
                options(pure, nomem, nostack, preserves_flags),
            );
        }
        #[cfg(all(target_arch = "x86_64", target_os = "linux"))]
        unsafe {
            asm!(
                "mov {}, fs:0",
                out(reg) raw,
                options(pure, readonly, nostack, preserves_flags),
            );
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_os = "linux")))]
        #[cfg(not(all(target_arch = "x86_64", target_os = "linux")))]
        {
            raw = THREAD_DISPATCH
                .with(|cell: &Cell<(usize, usize, usize, usize)>| ptr::from_ref(cell) as usize);
        }
        (raw & !3) | 1
    }
}

/// Alignment wrapper constructors for [`CachePadded`].
impl<T> CachePadded<T> {
    /// Wraps `value` on its own 128-byte cache line.
    ///
    /// # Arguments
    ///
    /// - `T` - Value to isolate.
    ///
    /// # Returns
    ///
    /// - `Self` - Cache-line-isolated wrapper.
    #[inline(always)]
    pub(crate) fn new(value: T) -> Self {
        Self { value }
    }
}

/// Power-of-two circular buffer operations for [`DequeBuffer`].
impl DequeBuffer {
    /// Allocates a new uninitialized circular buffer with power-of-two capacity `cap`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Power-of-two slot count (`>= 2`).
    ///
    /// # Returns
    ///
    /// - `Self` - Allocated circular buffer.
    pub(crate) fn new(cap: usize) -> Self {
        let mut slots: Vec<UnsafeCell<MaybeUninit<InlineTask>>> = Vec::with_capacity(cap);
        unsafe {
            slots.set_len(cap);
        }
        Self {
            cap,
            mask: cap - 1,
            slots: slots.into_boxed_slice(),
        }
    }

    /// Writes `task` into the circular slot for monotonic index `idx`.
    ///
    /// # Arguments
    ///
    /// - `isize` - Monotonic deque index.
    /// - `InlineTask` - Task to store.
    #[inline(always)]
    pub(crate) unsafe fn put(&self, idx: isize, task: InlineTask) {
        let Self { mask, slots, .. } = self;
        let slot: &UnsafeCell<MaybeUninit<InlineTask>> =
            unsafe { slots.get_unchecked((idx as usize) & *mask) };
        unsafe {
            (*slot.get()).write(task);
        }
    }

    /// Reads raw task bytes from the circular slot for monotonic index `idx`.
    ///
    /// # Arguments
    ///
    /// - `isize` - Monotonic deque index.
    ///
    /// # Returns
    ///
    /// - `MaybeUninit<InlineTask>` - Raw copy valid only after ownership is secured.
    #[inline(always)]
    pub(crate) unsafe fn read_uninit(&self, idx: isize) -> MaybeUninit<InlineTask> {
        let Self { mask, slots, .. } = self;
        let slot: &UnsafeCell<MaybeUninit<InlineTask>> =
            unsafe { slots.get_unchecked((idx as usize) & *mask) };
        unsafe { ptr::read(slot.get()) }
    }

    /// Allocates a double-sized buffer and copies live entries `[top..bottom)` into it.
    ///
    /// # Arguments
    ///
    /// - `isize` - Exclusive bottom index.
    /// - `isize` - Inclusive top index.
    ///
    /// # Returns
    ///
    /// - `*mut Self` - Newly heap-allocated grown buffer.
    #[cold]
    #[inline(never)]
    pub(crate) unsafe fn grow(&self, bottom: isize, top: isize) -> *mut Self {
        let Self { cap, .. } = self;
        let next: Self = Self::new(*cap << 1);
        let mut idx: isize = top;
        while idx < bottom {
            let raw: MaybeUninit<InlineTask> = unsafe { self.read_uninit(idx) };
            unsafe {
                next.put(idx, raw.assume_init());
            }
            idx += 1;
        }
        Box::into_raw(Box::new(next))
    }
}

/// Lock-free Chase-Lev work-stealing deque operations for [`ChaseLevDeque`].
impl ChaseLevDeque {
    /// Creates a new [`ChaseLevDeque`] with default initial capacity.
    ///
    /// # Returns
    ///
    /// - `Self` - Initialized Chase-Lev deque.
    pub(crate) fn new() -> Self {
        Self::with_capacity(DEQUE_INITIAL_CAP)
    }

    /// Creates a new [`ChaseLevDeque`] with explicit power-of-two capacity `cap`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Initial power-of-two capacity.
    ///
    /// # Returns
    ///
    /// - `Self` - Initialized Chase-Lev deque.
    pub(crate) fn with_capacity(cap: usize) -> Self {
        let raw_buf: *mut DequeBuffer = Box::into_raw(Box::new(DequeBuffer::new(cap)));
        Self {
            top: CachePadded::new(AtomicIsize::new(0)),
            bottom: CachePadded::new(AtomicIsize::new(0)),
            cached_top: Cell::new(0),
            buffer: AtomicPtr::new(raw_buf),
            retired: UnsafeCell::new(Vec::new()),
        }
    }

    /// Pushes `task` onto the owner's bottom end (wait-free unless growing; caches `top` to avoid cross-core loads).
    ///
    /// # Arguments
    ///
    /// - `InlineTask` - Task to push onto the local deque.
    #[inline(always)]
    pub(crate) fn push_bottom(&self, task: InlineTask) {
        let Self {
            top,
            bottom,
            cached_top,
            buffer,
            retired,
        } = self;
        let b: isize = bottom.value.load(Ordering::Relaxed);
        let mut buf: *mut DequeBuffer = buffer.load(Ordering::Relaxed);
        let cap: isize = unsafe { (*buf).cap as isize };
        if b - cached_top.get() >= cap {
            let t: isize = top.value.load(Ordering::Acquire);
            cached_top.set(t);
            if b - t >= cap {
                let next: *mut DequeBuffer = unsafe { (*buf).grow(b, t) };
                unsafe {
                    (*retired.get()).push(buf);
                }
                buffer.store(next, Ordering::Release);
                buf = next;
            }
        }
        unsafe {
            (*buf).put(b, task);
        }
        bottom.value.store(b + 1, Ordering::Release);
    }

    /// Pops up to `max_batch` tasks from the owner's bottom end in a single `SeqCst` fence when safe from stealers.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<InlineTask>` - Destination local execution buffer.
    /// - `usize` - Maximum number of tasks to pop in one batch.
    /// - `usize` - Total worker count bounding maximum concurrent in-flight stealers.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when at least one task was appended to `dst`.
    #[inline(always)]
    pub(crate) fn pop_batch_into(
        &self,
        dst: &mut Vec<InlineTask>,
        max_batch: usize,
        worker_count: usize,
    ) -> bool {
        let Self {
            top,
            bottom,
            cached_top,
            buffer,
            ..
        } = self;
        let b: isize = bottom.value.load(Ordering::Relaxed);
        let t_fast: isize = top.value.load(Ordering::Relaxed);
        let avail: isize = b - t_fast;
        let guard_margin: isize = (worker_count.saturating_sub(1)) as isize;
        if avail > guard_margin + 1 {
            let take: isize = (avail - guard_margin).min(max_batch as isize);
            let new_b: isize = b - take;
            let buf: *mut DequeBuffer = buffer.load(Ordering::Relaxed);
            bottom.value.store(new_b, Ordering::SeqCst);
            let t_now: isize = top.value.load(Ordering::SeqCst);
            cached_top.set(t_now);
            if t_now + guard_margin <= new_b {
                let take_usize: usize = take as usize;
                let base_len: usize = dst.len();
                dst.reserve(take_usize);
                let out_ptr: *mut InlineTask = unsafe { dst.as_mut_ptr().add(base_len) };
                let cap: usize = unsafe { (*buf).cap };
                let mask: usize = unsafe { (*buf).mask };
                let slots_ptr: *const InlineTask =
                    unsafe { (*buf).slots.as_ptr().cast::<InlineTask>() };
                let start_idx: usize = (new_b as usize) & mask;
                let first_part: usize = take_usize.min(cap - start_idx);
                unsafe {
                    ptr::copy_nonoverlapping(slots_ptr.add(start_idx), out_ptr, first_part);
                    let second_part: usize = take_usize - first_part;
                    if second_part > 0 {
                        ptr::copy_nonoverlapping(slots_ptr, out_ptr.add(first_part), second_part);
                    }
                    dst.set_len(base_len + take_usize);
                }
                return true;
            }
            bottom.value.store(b, Ordering::Relaxed);
        }
        if let Some(task) = self.pop_bottom() {
            dst.push(task);
            return true;
        }
        false
    }

    /// Returns `true` when the owner's cached view indicates potential local work without touching `top`.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `bottom != cached_top`.
    #[inline(always)]
    pub(crate) fn may_have_local(&self) -> bool {
        let Self {
            bottom, cached_top, ..
        } = self;
        bottom.value.load(Ordering::Relaxed) != cached_top.get()
    }

    /// Pops the most recently pushed task from the owner's bottom end in LIFO order.
    ///
    /// # Returns
    ///
    /// - `Option<InlineTask>` - Popped local task, or `None` when empty.
    #[inline(always)]
    pub(crate) fn pop_bottom(&self) -> Option<InlineTask> {
        let Self {
            top,
            bottom,
            cached_top,
            buffer,
            ..
        } = self;
        let b: isize = bottom.value.load(Ordering::Relaxed);
        let t0: isize = top.value.load(Ordering::Relaxed);
        cached_top.set(t0);
        if b <= t0 {
            return None;
        }
        let new_b: isize = b - 1;
        let buf: *mut DequeBuffer = buffer.load(Ordering::Relaxed);
        bottom.value.store(new_b, Ordering::SeqCst);
        let t: isize = top.value.load(Ordering::SeqCst);
        cached_top.set(t);
        if t < new_b {
            let raw: MaybeUninit<InlineTask> = unsafe { (*buf).read_uninit(new_b) };
            return Some(unsafe { raw.assume_init() });
        }
        let won: bool = top
            .value
            .compare_exchange(new_b, new_b + 1, Ordering::SeqCst, Ordering::Relaxed)
            .is_ok();
        bottom.value.store(b, Ordering::Relaxed);
        cached_top.set(b);
        if won {
            let raw: MaybeUninit<InlineTask> = unsafe { (*buf).read_uninit(new_b) };
            Some(unsafe { raw.assume_init() })
        } else {
            None
        }
    }

    /// Steals the oldest task from the top end in FIFO order without blocking.
    ///
    /// # Returns
    ///
    /// - `Option<InlineTask>` - Stolen task, or `None` when empty.
    #[inline(always)]
    pub(crate) fn steal_top(&self) -> Option<InlineTask> {
        let Self {
            top,
            bottom,
            buffer,
            ..
        } = self;
        loop {
            let t_fast: isize = top.value.load(Ordering::Relaxed);
            let b_fast: isize = bottom.value.load(Ordering::Relaxed);
            if t_fast >= b_fast {
                return None;
            }
            let t: isize = top.value.load(Ordering::SeqCst);
            let b: isize = bottom.value.load(Ordering::SeqCst);
            if t >= b {
                return None;
            }
            let buf: *mut DequeBuffer = buffer.load(Ordering::Acquire);
            let raw: MaybeUninit<InlineTask> = unsafe { (*buf).read_uninit(t) };
            if top
                .value
                .compare_exchange(t, t + 1, Ordering::SeqCst, Ordering::Relaxed)
                .is_ok()
            {
                return Some(unsafe { raw.assume_init() });
            }
            spin_loop();
        }
    }

    /// Returns the approximate number of queued tasks in this deque.
    ///
    /// # Returns
    ///
    /// - `usize` - Approximate deque length.
    #[inline(always)]
    pub(crate) fn len_approx(&self) -> usize {
        let Self { top, bottom, .. } = self;
        let diff: isize = bottom.value.load(Ordering::Relaxed) - top.value.load(Ordering::Relaxed);
        if diff > 0 { diff as usize } else { 0 }
    }
}

/// Drops any remaining tasks and all allocated circular buffers owned by [`ChaseLevDeque`].
impl Drop for ChaseLevDeque {
    /// Drains remaining tasks and reclaims the active and retired [`DequeBuffer`] allocations.
    fn drop(&mut self) {
        while self.pop_bottom().is_some() {}
        let Self {
            buffer, retired, ..
        } = self;
        let current: *mut DequeBuffer = buffer.load(Ordering::Relaxed);
        unsafe {
            drop(Box::from_raw(current));
        }
        let old_list: &mut Vec<*mut DequeBuffer> = unsafe { &mut *retired.get() };
        for old_ptr in old_list.drain(..) {
            unsafe {
                drop(Box::from_raw(old_ptr));
            }
        }
    }
}

/// Thread-local worker registration guard for [`ActiveWorkerGuard`].
impl ActiveWorkerGuard {
    /// Registers the calling thread as worker `worker_idx` of `queue_ptr`.
    ///
    /// # Arguments
    ///
    /// - `*const SharedQueue` - Owning shared queue pointer.
    /// - `usize` - Worker slot index.
    ///
    /// # Returns
    ///
    /// - `Self` - Guard restoring prior state on drop.
    #[inline(always)]
    pub(crate) fn enter(queue_ptr: *const SharedQueue, worker_idx: usize) -> Self {
        let prev: (usize, usize) =
            THREAD_DISPATCH.with(|cell: &Cell<(usize, usize, usize, usize)>| {
                let (old_q, old_idx, tid, cursor): (usize, usize, usize, usize) = cell.get();
                cell.set((queue_ptr as usize, worker_idx, tid, cursor));
                (old_q, old_idx)
            });
        Self { prev }
    }
}

/// Restores the prior `THREAD_DISPATCH` worker binding when a worker thread exits.
impl Drop for ActiveWorkerGuard {
    /// Restores the saved thread-local worker identity.
    fn drop(&mut self) {
        let Self { prev } = self;
        let saved: (usize, usize) = *prev;
        THREAD_DISPATCH.with(|cell: &Cell<(usize, usize, usize, usize)>| {
            let (_, _, tid, cursor): (usize, usize, usize, usize) = cell.get();
            cell.set((saved.0, saved.1, tid, cursor));
        });
    }
}

/// Wait-free single-owner SPSC ring operations with lock-free consumer batch drain and peer stealing.
impl FastRing {
    /// Allocates an empty power-of-two [`FastRing`] with isolated producer and consumer cache lines.
    ///
    /// # Returns
    ///
    /// - `Self` - Initialized fast ring.
    pub(crate) fn new() -> Self {
        let mut slots: Vec<UnsafeCell<MaybeUninit<InlineTask>>> = Vec::with_capacity(FAST_RING_CAP);
        unsafe {
            slots.set_len(FAST_RING_CAP);
        }
        Self {
            owner_tid: AtomicUsize::new(0),
            producer: FastRingProducer {
                tail: AtomicUsize::new(0),
                local_tail: Cell::new(0),
                cached_head: Cell::new(0),
            },
            consumer: FastRingConsumer {
                consume_lock: AtomicBool::new(false),
                head: AtomicUsize::new(0),
                cached_tail: AtomicUsize::new(0),
            },
            slots: slots.into_boxed_slice(),
        }
    }

    /// Returns `true` when this ring is unclaimed or already owned by producer `tid`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Non-zero producer thread token.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `tid` can push wait-free into this ring.
    #[cfg(test)]
    #[inline(always)]
    pub(crate) fn is_available_for(&self, tid: usize) -> bool {
        let Self { owner_tid, .. } = self;
        let owner: usize = owner_tid.load(Ordering::Relaxed);
        owner == 0 || owner == tid
    }

    /// Attempts one-time producer ownership claim when `owner_tid` is still `0`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Non-zero calling producer thread token.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `tid` owns this ring after the claim attempt.
    #[cold]
    #[inline(never)]
    fn claim_owner(&self, tid: usize) -> bool {
        let Self { owner_tid, .. } = self;
        if owner_tid.load(Ordering::Relaxed) == 0 {
            let _: Result<usize, usize> =
                owner_tid.compare_exchange(0, tid, Ordering::Relaxed, Ordering::Relaxed);
        }
        owner_tid.load(Ordering::Relaxed) == tid
    }

    /// Extracts the monotonic tail index, masking off `TAIL_PARKED_BIT` on non-membarrier OSes.
    ///
    /// # Arguments
    ///
    /// - `usize` - Raw `producer.tail` atomic word.
    ///
    /// # Returns
    ///
    /// - `usize` - Monotonic producer tail index.
    #[inline(always)]
    fn decode_tail(raw_tail: usize) -> usize {
        #[cfg(not(target_os = "windows"))]
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        #[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
        {
            raw_tail & TAIL_INDEX_MASK
        }
        #[cfg(target_os = "windows")]
        {
            raw_tail
        }
        #[cfg(target_os = "linux")]
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        {
            raw_tail
        }
    }

    /// Computes modular ring occupancy `tail - head` respecting the index width.
    ///
    /// # Arguments
    ///
    /// - `usize` - Producer tail index.
    /// - `usize` - Consumer head index.
    ///
    /// # Returns
    ///
    /// - `usize` - Pending task count in the ring.
    #[inline(always)]
    fn ring_distance(tail: usize, head: usize) -> usize {
        #[cfg(not(target_os = "windows"))]
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        #[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
        {
            tail.wrapping_sub(head) & TAIL_INDEX_MASK
        }
        #[cfg(target_os = "windows")]
        {
            tail.wrapping_sub(head)
        }
        #[cfg(target_os = "linux")]
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        {
            tail.wrapping_sub(head)
        }
    }

    /// Arms `TAIL_PARKED_BIT` on `producer.tail` so any concurrent or future push observes the parked worker without `SeqCst`.
    #[inline(always)]
    pub(crate) fn arm_parked_tail(&self) {
        #[cfg(not(target_os = "windows"))]
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        #[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
        {
            let Self { producer, .. } = self;
            let _: usize = producer.tail.fetch_or(TAIL_PARKED_BIT, Ordering::AcqRel);
        }
        #[cfg(target_os = "windows")]
        {
            let _: &Self = self;
        }
        #[cfg(target_os = "linux")]
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        {
            let _: &Self = self;
        }
    }

    /// Clears `TAIL_PARKED_BIT` on `producer.tail` once the owning worker is unparked or closed.
    #[inline(always)]
    pub(crate) fn clear_parked_tail(&self) {
        #[cfg(not(target_os = "windows"))]
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        #[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
        {
            let Self { producer, .. } = self;
            let _: usize = producer.tail.fetch_and(TAIL_INDEX_MASK, Ordering::Relaxed);
        }
        #[cfg(target_os = "windows")]
        {
            let _: &Self = self;
        }
        #[cfg(target_os = "linux")]
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        {
            let _: &Self = self;
        }
    }

    /// Publishes `count` newly written slots using zero-RMW `Release` store on OSes with asymmetric park membarriers.
    ///
    /// # Arguments
    ///
    /// - `&FastRingProducer` - Producer state holding `tail` and `local_tail`.
    /// - `usize` - Previous monotonic tail index.
    /// - `usize` - Positive number of tasks written.
    ///
    /// # Returns
    ///
    /// - `bool` - Always `false` because wakeups are checked via `parked_count` after compiler fence.
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    #[cfg(any(target_os = "windows", target_arch = "x86_64", target_arch = "aarch64"))]
    #[inline(always)]
    fn publish_tail_membarrier(
        producer: &FastRingProducer,
        prev_tail: usize,
        count: usize,
    ) -> bool {
        let next_tail: usize = prev_tail.wrapping_add(count);
        producer.local_tail.set(next_tail);
        producer.tail.store(next_tail, Ordering::Release);
        compiler_fence(Ordering::SeqCst);
        false
    }

    /// Publishes `count` newly written slots, returning `true` when the owning worker's parked bit was armed.
    ///
    /// # Arguments
    ///
    /// - `&FastRingProducer` - Producer state holding `tail` and `local_tail`.
    /// - `usize` - Previous monotonic tail index.
    /// - `usize` - Positive number of tasks written.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the slot's parked bit was observed set on non-membarrier OSes.
    #[inline(always)]
    fn publish_tail_delta(producer: &FastRingProducer, prev_tail: usize, count: usize) -> bool {
        #[cfg(target_os = "windows")]
        {
            Self::publish_tail_membarrier(producer, prev_tail, count)
        }
        #[cfg(target_os = "linux")]
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        {
            Self::publish_tail_membarrier(producer, prev_tail, count)
        }
        #[cfg(not(target_os = "windows"))]
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        #[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
        {
            let next_tail: usize = prev_tail.wrapping_add(count) & TAIL_INDEX_MASK;
            producer.local_tail.set(next_tail);
            let prev_raw: usize = producer.tail.fetch_add(count, Ordering::Release);
            (prev_raw & TAIL_PARKED_BIT) != 0
        }
    }

    /// Reserves the next writable slot in this ring for producer `tid` without touching task payloads.
    ///
    /// # Arguments
    ///
    /// - `usize` - Non-zero producer thread token.
    ///
    /// # Returns
    ///
    /// - `Option<(*mut InlineTask, usize)>` - Writable slot pointer and monotonic tail index, or `None` on contention/full.
    #[inline(always)]
    fn reserve_slot(&self, tid: usize) -> Option<(*mut InlineTask, usize)> {
        let Self {
            owner_tid,
            producer,
            consumer,
            slots,
        } = self;
        let owner: usize = owner_tid.load(Ordering::Relaxed);
        if owner != tid && !self.claim_owner(tid) {
            return None;
        }
        let tail: usize = producer.local_tail.get();
        let mut head: usize = producer.cached_head.get();
        if Self::ring_distance(tail, head) >= FAST_RING_CAP {
            head = consumer.head.load(Ordering::Acquire);
            producer.cached_head.set(head);
            if Self::ring_distance(tail, head) >= FAST_RING_CAP {
                return None;
            }
        }
        let slot_ptr: *mut InlineTask = unsafe {
            slots
                .get_unchecked(tail & FAST_RING_MASK)
                .get()
                .cast::<InlineTask>()
        };
        Some((slot_ptr, tail))
    }

    /// Attempts a wait-free push of `payload` by producer `tid` using `write_slot` directly into the ring slot.
    ///
    /// # Arguments
    ///
    /// - `usize` - Non-zero producer thread token.
    /// - `P` - Task payload written directly into the reserved ring slot.
    /// - `W` - Zero-sized writer initializing the reserved `*mut InlineTask` slot.
    ///
    /// # Returns
    ///
    /// - `Result<bool, P>` - `Ok(owner_parked)` when published, or `Err(payload)` on fallback.
    #[inline(always)]
    pub(crate) fn try_push_with<P, W>(
        &self,
        tid: usize,
        payload: P,
        write_slot: W,
    ) -> Result<bool, P>
    where
        W: FnOnce(*mut InlineTask, P),
    {
        let Some((slot_ptr, tail)) = self.reserve_slot(tid) else {
            return Err(payload);
        };
        write_slot(slot_ptr, payload);
        let Self { producer, .. } = self;
        Ok(Self::publish_tail_delta(producer, tail, 1))
    }

    /// Attempts a wait-free push by producer `tid`, returning `Ok(owner_parked)` or `Err(task)` on fallback.
    ///
    /// # Arguments
    ///
    /// - `usize` - Non-zero producer thread token.
    /// - `InlineTask` - Task to enqueue.
    ///
    /// # Returns
    ///
    /// - `Result<bool, InlineTask>` - `Ok(owner_parked)` when published, or `Err(task)` on fallback.
    #[inline(always)]
    pub(crate) fn try_push(&self, tid: usize, task: InlineTask) -> Result<bool, InlineTask> {
        self.try_push_with(tid, task, SharedQueue::write_inline_slot)
    }

    /// Drains either up to `FAST_RING_DRAIN_MAX` tasks (owner) or half of available tasks (stealer) into `dst`.
    ///
    /// Stealers use a non-blocking `try_acquire_flag` so they immediately skip a busy peer ring
    /// instead of stalling the owning worker's drain path.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<InlineTask>` - Destination batch buffer.
    /// - `bool` - `true` to steal half of pending tasks, `false` to drain a full owner batch.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when at least one task was moved into `dst`.
    #[inline(always)]
    pub(crate) fn drain_into(&self, dst: &mut Vec<InlineTask>, steal_half: bool) -> bool {
        let Self {
            producer,
            consumer,
            slots,
            ..
        } = self;
        let head_peek: usize = consumer.head.load(Ordering::Relaxed);
        let cached_avail: usize =
            Self::ring_distance(consumer.cached_tail.load(Ordering::Relaxed), head_peek);
        if cached_avail.wrapping_sub(1) >= FAST_RING_CAP
            && Self::decode_tail(producer.tail.load(Ordering::Relaxed)) == head_peek
        {
            return false;
        }
        if steal_half {
            if !try_acquire_flag(&consumer.consume_lock) {
                return false;
            }
        } else {
            acquire_flag(&consumer.consume_lock);
        }
        let head: usize = consumer.head.load(Ordering::Relaxed);
        let mut avail: usize =
            Self::ring_distance(consumer.cached_tail.load(Ordering::Relaxed), head);
        if avail.wrapping_sub(1) >= FAST_RING_CAP {
            let tail: usize = Self::decode_tail(producer.tail.load(Ordering::Acquire));
            consumer.cached_tail.store(tail, Ordering::Relaxed);
            avail = Self::ring_distance(tail, head);
        }
        if avail == 0 {
            release_flag(&consumer.consume_lock);
            return false;
        }
        let limit: usize = if steal_half {
            avail.div_ceil(2).min(FAST_RING_DRAIN_MAX)
        } else {
            avail.min(FAST_RING_DRAIN_MAX)
        };
        let base_len: usize = dst.len();
        dst.reserve(limit);
        let dst_ptr: *mut InlineTask = unsafe { dst.as_mut_ptr().add(base_len) };
        let start_idx: usize = head & FAST_RING_MASK;
        let first_part: usize = limit.min(FAST_RING_CAP - start_idx);
        let slots_ptr: *const InlineTask = slots.as_ptr().cast::<InlineTask>();
        unsafe {
            ptr::copy_nonoverlapping(slots_ptr.add(start_idx), dst_ptr, first_part);
            let second_part: usize = limit - first_part;
            if second_part > 0 {
                ptr::copy_nonoverlapping(slots_ptr, dst_ptr.add(first_part), second_part);
            }
            dst.set_len(base_len + limit);
        }
        let next_head: usize = Self::decode_tail(head.wrapping_add(limit));
        consumer.head.store(next_head, Ordering::Release);
        release_flag(&consumer.consume_lock);
        true
    }

    /// Returns the approximate number of queued tasks in this fast ring.
    ///
    /// # Returns
    ///
    /// - `usize` - Approximate pending task count.
    #[inline(always)]
    pub(crate) fn len_approx(&self) -> usize {
        let Self {
            producer, consumer, ..
        } = self;
        Self::ring_distance(
            Self::decode_tail(producer.tail.load(Ordering::Relaxed)),
            consumer.head.load(Ordering::Relaxed),
        )
    }
}

/// Drops any unexecuted tasks remaining inside [`FastRing`] upon pool teardown.
impl Drop for FastRing {
    /// Drains and drops all remaining initialized task slots.
    fn drop(&mut self) {
        let Self {
            producer,
            consumer,
            slots,
            ..
        } = self;
        let mut head: usize = consumer.head.load(Ordering::Relaxed);
        let tail: usize = Self::decode_tail(producer.tail.load(Ordering::Relaxed));
        while head != tail {
            let slot: &UnsafeCell<MaybeUninit<InlineTask>> =
                unsafe { slots.get_unchecked(head & FAST_RING_MASK) };
            let task: InlineTask = unsafe { ptr::read(slot.get()).assume_init() };
            drop(task);
            head = Self::decode_tail(head.wrapping_add(1));
        }
    }
}

/// Constructors for cache-line-isolated [`PaddedInbox`].
impl PaddedInbox {
    /// Creates an empty cache-line-isolated inbox buffer allocated lazily on first overflow push.
    ///
    /// # Returns
    ///
    /// - `Self` - Initialized inbox.
    #[inline(always)]
    pub(crate) fn new() -> Self {
        Self {
            lock: AtomicBool::new(false),
            len: AtomicUsize::new(0),
            buf: UnsafeCell::new(Vec::new()),
        }
    }
}

/// Small-buffer-optimized task construction and execution helpers for [`InlineTask`].
impl InlineTask {
    /// Packs `job` inline when it fits in `INLINE_TASK_BYTES` and `INLINE_TASK_ALIGN`, or boxes it otherwise.
    ///
    /// # Arguments
    ///
    /// - `F` - Closure value to store.
    /// - `unsafe fn(*mut u8, bool)` - Monomorphized thunk for inline storage.
    /// - `unsafe fn(*mut u8, bool)` - Monomorphized thunk for boxed heap fallback.
    ///
    /// # Returns
    ///
    /// - `Self` - Constructed executable task.
    #[inline(always)]
    fn pack<F>(
        job: F,
        inline_thunk: unsafe fn(*mut u8, bool),
        boxed_thunk: unsafe fn(*mut u8, bool),
    ) -> Self
    where
        F: RecoverableFunction,
    {
        let mut storage: [MaybeUninit<usize>; INLINE_TASK_WORDS] =
            [MaybeUninit::uninit(); INLINE_TASK_WORDS];
        if size_of::<F>() <= INLINE_TASK_BYTES && align_of::<F>() <= INLINE_TASK_ALIGN {
            unsafe {
                ptr::write(storage.as_mut_ptr().cast::<F>(), job);
            }
            return Self {
                storage,
                thunk: inline_thunk,
            };
        }
        let raw: *mut F = Box::into_raw(Box::new(job));
        unsafe {
            ptr::write(storage.as_mut_ptr().cast::<*mut F>(), raw);
        }
        Self {
            storage,
            thunk: boxed_thunk,
        }
    }

    /// Creates an unguarded task whose worker execution catches unwinding panics.
    ///
    /// # Arguments
    ///
    /// - `F` - User closure implementing `RecoverableFunction`.
    ///
    /// # Returns
    ///
    /// - `Self` - Inline or boxed unguarded task.
    #[inline(always)]
    pub(crate) fn new_raw<F>(job: F) -> Self
    where
        F: RecoverableFunction,
    {
        Self::pack(job, invoke_inline_task::<F>, invoke_boxed_task::<F>)
    }

    /// Creates an already panic-guarded task executed directly by the worker.
    ///
    /// # Arguments
    ///
    /// - `F` - Guarded closure implementing `RecoverableFunction`.
    ///
    /// # Returns
    ///
    /// - `Self` - Inline or boxed guarded task.
    #[inline(always)]
    pub(crate) fn new_guarded<F>(job: F) -> Self
    where
        F: RecoverableFunction,
    {
        Self::pack(job, invoke_inline_task::<F>, invoke_boxed_task::<F>)
    }

    /// Packs a homogeneous `Vec<F>` chunk directly inline into `InlineTask::storage`.
    ///
    /// # Arguments
    ///
    /// - `Vec<F>` - Non-empty vector of homogeneous closures sharing one monomorphized thunk.
    ///
    /// # Returns
    ///
    /// - `Self` - Inline chunk task executing all closures under an amortized `catch_unwind`.
    #[inline(always)]
    pub(crate) fn new_chunk<F>(jobs: Vec<F>) -> Self
    where
        F: RecoverableFunction,
    {
        let mut storage: [MaybeUninit<usize>; INLINE_TASK_WORDS] =
            [MaybeUninit::uninit(); INLINE_TASK_WORDS];
        unsafe {
            ptr::write(storage.as_mut_ptr().cast::<Vec<F>>(), jobs);
        }
        Self {
            storage,
            thunk: invoke_chunk_raw::<F>,
        }
    }

    /// Writes an unguarded closure directly into uninitialized destination `dst`, avoiding a 32-byte intermediate copy.
    ///
    /// # Arguments
    ///
    /// - `*mut Self` - Uninitialized destination `InlineTask` slot pointer.
    /// - `F` - User closure implementing `RecoverableFunction`.
    #[inline(always)]
    pub(crate) unsafe fn write_raw_into<F>(dst: *mut Self, job: F)
    where
        F: RecoverableFunction,
    {
        if size_of::<F>() <= INLINE_TASK_BYTES && align_of::<F>() <= INLINE_TASK_ALIGN {
            unsafe {
                ptr::addr_of_mut!((*dst).storage).cast::<F>().write(job);
                ptr::addr_of_mut!((*dst).thunk).write(invoke_inline_task::<F>);
            }
            return;
        }
        let raw: *mut F = Box::into_raw(Box::new(job));
        unsafe {
            ptr::addr_of_mut!((*dst).storage)
                .cast::<*mut F>()
                .write(raw);
            ptr::addr_of_mut!((*dst).thunk).write(invoke_boxed_task::<F>);
        }
    }

    /// Consumes and executes the task stored at `slot_ptr` directly in place without copying 32 bytes to the stack.
    ///
    /// # Arguments
    ///
    /// - `*mut Self` - Pointer to an initialized `InlineTask` slot consumed by this call.
    #[inline(always)]
    pub(crate) unsafe fn run_in_place(slot_ptr: *mut Self) {
        unsafe {
            let thunk: unsafe fn(*mut u8, bool) = (*slot_ptr).thunk;
            thunk((*slot_ptr).storage.as_mut_ptr().cast::<u8>(), true);
        }
    }

    /// Consumes and executes the stored task closure without running its destructor thunk twice.
    #[inline(always)]
    pub(crate) fn run(self) {
        let mut task: ManuallyDrop<Self> = ManuallyDrop::new(self);
        let thunk: unsafe fn(*mut u8, bool) = task.thunk;
        unsafe {
            thunk(task.storage.as_mut_ptr().cast::<u8>(), true);
        }
    }
}

/// Drops any unexecuted inline or boxed closure owned by [`InlineTask`].
impl Drop for InlineTask {
    /// Invokes the monomorphized drop thunk without executing the stored closure.
    #[inline(always)]
    fn drop(&mut self) {
        let Self { storage, thunk } = self;
        unsafe {
            thunk(storage.as_mut_ptr().cast::<u8>(), false);
        }
    }
}

/// Lock-free Chase-Lev deque, cache-line-isolated O(1)-swapped inbox, and cold idle parking operations for [`WorkerSlot`].
impl WorkerSlot {
    /// Creates an empty worker slot with default Chase-Lev deque and cache-line-isolated inbox.
    ///
    /// # Returns
    ///
    /// - `Self` - Initialized worker slot.
    pub(crate) fn new() -> Self {
        Self {
            deque: ChaseLevDeque::new(),
            ring: FastRing::new(),
            inbox: PaddedInbox::new(),
            park_lock: AtomicBool::new(false),
            parked: AtomicBool::new(false),
            closed: AtomicBool::new(false),
            parker: UnsafeCell::new(None),
        }
    }

    /// Pushes `task` into the O(1)-swapped inbox, returning `true` on an empty-to-nonempty transition.
    ///
    /// # Arguments
    ///
    /// - `InlineTask` - Task to enqueue.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the inbox transitioned from empty to non-empty (`SeqCst` published).
    #[inline(always)]
    pub(crate) fn push_external(&self, task: InlineTask) -> bool {
        let Self { inbox, .. } = self;
        let PaddedInbox { lock, len, buf } = inbox;
        acquire_flag(lock);
        let vec: &mut Vec<InlineTask> = unsafe { &mut *buf.get() };
        let was_empty: bool = vec.is_empty();
        vec.push(task);
        let new_len: usize = vec.len();
        if was_empty {
            len.store(new_len, Ordering::SeqCst);
        } else {
            len.store(new_len, Ordering::Relaxed);
        }
        release_flag(lock);
        was_empty
    }

    /// Swaps the entire external inbox into `dst` in O(1) without per-task atomics.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<InlineTask>` - Empty local batch buffer to swap with `inbox`.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `dst` received at least one task.
    #[inline(always)]
    pub(crate) fn drain_inbox_swap(&self, dst: &mut Vec<InlineTask>) -> bool {
        let Self { ring, inbox, .. } = self;
        if ring.drain_into(dst, false) {
            return true;
        }
        let PaddedInbox { lock, len, buf } = inbox;
        if len.load(Ordering::Acquire) == 0 {
            return false;
        }
        acquire_flag(lock);
        let vec: &mut Vec<InlineTask> = unsafe { &mut *buf.get() };
        let got_work: bool = !vec.is_empty();
        if got_work {
            mem::swap(dst, vec);
            len.store(0, Ordering::Release);
        }
        release_flag(lock);
        got_work
    }

    /// Steals from this slot: lock-free Chase-Lev top first, then half of the fast ring or inbox.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<InlineTask>` - Destination batch buffer.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when at least one task was stolen.
    #[inline(always)]
    pub(crate) fn steal_peer_batch(&self, dst: &mut Vec<InlineTask>) -> bool {
        let Self {
            deque, ring, inbox, ..
        } = self;
        if let Some(task) = deque.steal_top() {
            dst.push(task);
            return true;
        }
        if ring.drain_into(dst, true) {
            return true;
        }
        let PaddedInbox { lock, len, buf } = inbox;
        if len.load(Ordering::Acquire) == 0 {
            return false;
        }
        acquire_flag(lock);
        let vec: &mut Vec<InlineTask> = unsafe { &mut *buf.get() };
        let got_work: bool = !vec.is_empty();
        if got_work {
            let take: usize = vec.len().div_ceil(2).min(FAST_RING_DRAIN_MAX);
            let split_at: usize = vec.len() - take;
            dst.extend(vec.drain(split_at..));
            len.store(vec.len(), Ordering::Release);
        }
        release_flag(lock);
        got_work
    }

    /// Returns the approximate number of queued tasks in this worker slot.
    ///
    /// # Returns
    ///
    /// - `usize` - Approximate pending tasks.
    #[inline(always)]
    pub(crate) fn pending_approx(&self) -> usize {
        let Self {
            deque, ring, inbox, ..
        } = self;
        deque.len_approx() + ring.len_approx() + inbox.len.load(Ordering::Relaxed)
    }

    /// Takes any registered park handle under `park_lock` and updates `parked_count`.
    ///
    /// # Arguments
    ///
    /// - `&AtomicUsize` - Shared parked worker counter.
    ///
    /// # Returns
    ///
    /// - `Option<Thread>` - The parked worker thread handle, if one was registered.
    #[inline(always)]
    fn take_parker_locked(&self, parked_count: &AtomicUsize) -> Option<Thread> {
        let Self {
            ring,
            parked,
            parker,
            ..
        } = self;
        let wake: Option<Thread> = unsafe { (*parker.get()).take() };
        if wake.is_some() {
            ring.clear_parked_tail();
            parked.store(false, Ordering::Release);
            parked_count.fetch_sub(1, Ordering::Release);
        }
        wake
    }

    /// Wakes this slot's worker if it is currently parked.
    ///
    /// # Arguments
    ///
    /// - `&AtomicUsize` - Shared parked worker counter.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when a parked worker was woken.
    #[inline(always)]
    pub(crate) fn wake_if_parked(&self, parked_count: &AtomicUsize) -> bool {
        let Self {
            park_lock, parked, ..
        } = self;
        if !parked.load(Ordering::Acquire) {
            return false;
        }
        acquire_flag(park_lock);
        let wake_thread: Option<Thread> = self.take_parker_locked(parked_count);
        release_flag(park_lock);
        wake_thread.map(|worker: Thread| worker.unpark()).is_some()
    }

    /// Registers `me` as parked unless the slot is already closed.
    ///
    /// # Arguments
    ///
    /// - `&Thread` - Cached thread handle of the owning worker.
    /// - `&AtomicUsize` - Shared parked worker counter.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when registered as parked, `false` when already closed.
    #[cold]
    #[inline(never)]
    pub(crate) fn register_park(&self, me: &Thread, parked_count: &AtomicUsize) -> bool {
        let Self {
            ring,
            park_lock,
            parked,
            closed,
            parker,
            ..
        } = self;
        acquire_flag(park_lock);
        if closed.load(Ordering::Acquire) {
            let _: Option<Thread> = self.take_parker_locked(parked_count);
            release_flag(park_lock);
            return false;
        }
        unsafe {
            *parker.get() = Some(me.clone());
        }
        parked.store(true, Ordering::Release);
        parked_count.fetch_add(1, Ordering::SeqCst);
        ring.arm_parked_tail();
        release_flag(park_lock);
        SharedQueue::issue_asymmetric_park_barrier();
        true
    }

    /// Clears any unconsumed park registration after waking or stealing before sleep.
    ///
    /// # Arguments
    ///
    /// - `&AtomicUsize` - Shared parked worker counter.
    #[cold]
    #[inline(never)]
    pub(crate) fn clear_park(&self, parked_count: &AtomicUsize) {
        let Self {
            park_lock, parked, ..
        } = self;
        if !parked.load(Ordering::Acquire) {
            return;
        }
        acquire_flag(park_lock);
        let _: Option<Thread> = self.take_parker_locked(parked_count);
        release_flag(park_lock);
    }

    /// Marks this slot closed and unparks its worker if parked.
    ///
    /// # Arguments
    ///
    /// - `&AtomicUsize` - Shared parked worker counter.
    pub(crate) fn close(&self, parked_count: &AtomicUsize) {
        let Self {
            park_lock, closed, ..
        } = self;
        acquire_flag(park_lock);
        closed.store(true, Ordering::SeqCst);
        let wake_thread: Option<Thread> = self.take_parker_locked(parked_count);
        release_flag(park_lock);
        if let Some(worker) = wake_thread {
            worker.unpark();
        }
    }
}

/// Debug formatting for [`SharedQueue`].
impl Debug for SharedQueue {
    /// Formats the shared queue state without inspecting opaque task closures.
    ///
    /// # Arguments
    ///
    /// - `&mut Formatter<'_>` - Output formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting result.
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(SHARED_QUEUE_DEBUG_NAME)
    }
}

/// Internal lock-free Chase-Lev + Vyukov work-stealing queue operations for [`SharedQueue`].
impl SharedQueue {
    /// Ensures one-time OS registration for expedited asymmetric process-wide memory barriers.
    #[inline(always)]
    pub(crate) fn ensure_asymmetric_barrier_ready() {
        #[cfg(target_os = "linux")]
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        if !LINUX_MEMBARRIER_REGISTERED.swap(true, Ordering::Relaxed) {
            unsafe extern "C" {
                /// Invokes the raw Linux `syscall` entry point for expedited membarrier registration.
                ///
                /// # Arguments
                ///
                /// - `isize` - Kernel syscall number.
                /// - `...` - Variadic syscall arguments.
                ///
                /// # Returns
                ///
                /// - `isize` - Kernel return code.
                fn syscall(num: isize, ...) -> isize;
            }
            let _: isize = unsafe {
                syscall(
                    SYS_MEMBARRIER,
                    MEMBARRIER_CMD_REGISTER_PRIVATE_EXPEDITED,
                    0i32,
                )
            };
        }
    }

    /// Issues an asymmetric process-wide memory barrier on the cold worker park path.
    #[inline(always)]
    pub(crate) fn issue_asymmetric_park_barrier() {
        #[cfg(target_os = "linux")]
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        {
            unsafe extern "C" {
                /// Invokes the raw Linux `syscall` entry point for expedited private membarrier.
                ///
                /// # Arguments
                ///
                /// - `isize` - Kernel syscall number.
                /// - `...` - Variadic syscall arguments.
                ///
                /// # Returns
                ///
                /// - `isize` - Kernel return code.
                fn syscall(num: isize, ...) -> isize;
            }
            let _: isize =
                unsafe { syscall(SYS_MEMBARRIER, MEMBARRIER_CMD_PRIVATE_EXPEDITED, 0i32) };
        }
        #[cfg(target_os = "windows")]
        {
            #[link(name = "kernel32")]
            unsafe extern "system" {
                /// Flushes write buffers across all processor cores in the current process.
                fn FlushProcessWriteBuffers();
            }
            unsafe {
                FlushProcessWriteBuffers();
            }
        }
    }

    /// Loads `parked_count` with `Relaxed` ordering after a fast-ring push (coherence on `tail` handles own-slot wakeups).
    ///
    /// # Arguments
    ///
    /// - `&AtomicUsize` - Shared parked worker counter.
    /// - `bool` - Whether the target ring's parked bit was observed set on non-membarrier OSes.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when at least one worker should be woken.
    #[inline(always)]
    fn has_parked_after_ring_push(parked_atomic: &AtomicUsize, owner_parked: bool) -> bool {
        #[cfg(target_os = "windows")]
        {
            let _: bool = owner_parked;
            parked_atomic.load(Ordering::Relaxed) > 0
        }
        #[cfg(target_os = "linux")]
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        {
            let _: bool = owner_parked;
            parked_atomic.load(Ordering::Relaxed) > 0
        }
        #[cfg(not(target_os = "windows"))]
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        #[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
        {
            owner_parked || parked_atomic.load(Ordering::Relaxed) > 0
        }
    }

    /// Creates a sharded queue with one cache-line-isolated slot per worker.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of worker slots to allocate (`0` yields an immediately closed queue).
    ///
    /// # Returns
    ///
    /// - `Self` - Initialized sharded queue.
    #[inline(always)]
    pub(crate) fn new(worker_count: usize) -> Self {
        Self::ensure_asymmetric_barrier_ready();
        let mut slots: Vec<WorkerSlot> = Vec::with_capacity(worker_count);
        let mut idx: usize = 0;
        while idx < worker_count {
            slots.push(WorkerSlot::new());
            idx += 1;
        }
        let slot_mask: usize = if worker_count.is_power_of_two() {
            worker_count - 1
        } else {
            usize::MAX
        };
        Self {
            slots: slots.into_boxed_slice(),
            slot_mask,
            sp_lane: SingleProducerLane::new(),
            multi_producer: AtomicBool::new(false),
            parked_count: CachePadded::new(AtomicUsize::new(0)),
        }
    }

    /// Returns `true` when the pool was created with zero workers.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether the pool has zero worker slots.
    #[inline(always)]
    pub(crate) fn is_zero_workers(&self) -> bool {
        let Self { slots, .. } = self;
        slots.is_empty()
    }

    /// Wakes one parked peer worker other than `skip_idx` so it can steal newly enqueued work.
    ///
    /// # Arguments
    ///
    /// - `usize` - Slot index whose owning worker was already busy.
    #[cold]
    #[inline(never)]
    pub(crate) fn wake_any_parked(&self, skip_idx: usize) {
        let Self {
            slots,
            parked_count,
            ..
        } = self;
        let len: usize = slots.len();
        for offset in 1..len {
            let peer_idx: usize = (skip_idx + offset) % len;
            let peer: &WorkerSlot = unsafe { slots.get_unchecked(peer_idx) };
            if peer.wake_if_parked(&parked_count.value) {
                return;
            }
        }
    }

    /// Wakes `slot_idx` if parked, otherwise wakes any parked peer when `parked_count > 0`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Primary slot index that received new work.
    #[cold]
    #[inline(never)]
    fn wake_for_slot(&self, slot_idx: usize) {
        let Self {
            slots,
            parked_count,
            ..
        } = self;
        let slot: &WorkerSlot = unsafe { slots.get_unchecked(slot_idx) };
        if !slot.wake_if_parked(&parked_count.value) {
            self.wake_any_parked(slot_idx);
        }
    }

    /// Attempts randomized 2-choice stealing across peer slots into `batch`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Calling worker index.
    /// - `&mut Vec<InlineTask>` - Destination batch buffer.
    /// - `&mut u64` - Per-worker xorshift64 PRNG state.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when at least one task was stolen.
    #[inline(always)]
    fn try_steal_two_choice_batch(
        &self,
        worker_idx: usize,
        batch: &mut Vec<InlineTask>,
        rng: &mut u64,
    ) -> bool {
        let Self { slots, .. } = self;
        let len: usize = slots.len();
        if len <= 1 {
            return false;
        }
        if len == 2 {
            let peer: &WorkerSlot = unsafe { slots.get_unchecked(worker_idx ^ 1) };
            return peer.steal_peer_batch(batch);
        }
        let others: usize = len - 1;
        let r1: usize = (((next_steal_rand(rng) as u128) * (others as u128)) >> 64) as usize;
        let p1: usize = if r1 >= worker_idx { r1 + 1 } else { r1 };
        let r2: usize = (((next_steal_rand(rng) as u128) * (others as u128)) >> 64) as usize;
        let p2: usize = if r2 >= worker_idx { r2 + 1 } else { r2 };
        let s1: &WorkerSlot = unsafe { slots.get_unchecked(p1) };
        let s2: &WorkerSlot = unsafe { slots.get_unchecked(p2) };
        let (first, second): (&WorkerSlot, &WorkerSlot) =
            if s1.pending_approx() >= s2.pending_approx() {
                (s1, s2)
            } else {
                (s2, s1)
            };
        if first.steal_peer_batch(batch) {
            return true;
        }
        if p1 != p2 {
            return second.steal_peer_batch(batch);
        }
        false
    }

    /// Linearly scans every peer slot other than `worker_idx` before parking to prevent missed work.
    ///
    /// # Arguments
    ///
    /// - `usize` - Calling worker index.
    /// - `&mut Vec<InlineTask>` - Destination batch buffer.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when at least one task was stolen.
    #[inline(always)]
    fn steal_sweep_all_batch(&self, worker_idx: usize, batch: &mut Vec<InlineTask>) -> bool {
        let Self { slots, .. } = self;
        let len: usize = slots.len();
        for offset in 1..len {
            let peer_idx: usize = (worker_idx + offset) % len;
            let peer: &WorkerSlot = unsafe { slots.get_unchecked(peer_idx) };
            if peer.steal_peer_batch(batch) {
                return true;
            }
        }
        false
    }

    /// Computes `cursor % len` using a single bitmask when `slot_mask != usize::MAX`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Monotonic slot cursor.
    /// - `usize` - Total worker slot count (`>= 1`).
    /// - `usize` - Precomputed `len - 1` bitmask or `usize::MAX` for non-power-of-two counts.
    ///
    /// # Returns
    ///
    /// - `usize` - Bounded slot index in `0..len`.
    #[inline(always)]
    fn wrap_slot(cursor: usize, len: usize, slot_mask: usize) -> usize {
        if slot_mask != usize::MAX {
            cursor & slot_mask
        } else {
            cursor % len
        }
    }

    /// Resolves external or worker dispatch routing for the calling thread.
    ///
    /// # Returns
    ///
    /// - `(bool, usize, usize, usize)` - Tuple `(is_worker, ring_tid, slot_idx, home_idx)`.
    #[inline(always)]
    fn select_dispatch_slot(&self) -> (bool, usize, usize, usize) {
        let Self {
            slots,
            slot_mask,
            sp_lane,
            multi_producer,
            ..
        } = self;
        let len: usize = slots.len();
        let mask: usize = *slot_mask;
        let fast_tid: usize = SingleProducerLane::current_tid();
        let sp_owner: usize = sp_lane.owner_tid.value.load(Ordering::Relaxed);
        if sp_owner == fast_tid {
            let cur: usize = unsafe { *sp_lane.cursor.get() };
            unsafe {
                *sp_lane.cursor.get() = cur.wrapping_add(1);
            }
            let home: usize = sp_lane.home.load(Ordering::Relaxed);
            let target: usize = if cur < SP_HOME_WARMUP_TASKS {
                home
            } else {
                Self::wrap_slot((cur >> DISPATCH_BATCH_SHIFT) + home, len, mask)
            };
            return (false, fast_tid, target, home);
        }
        let self_addr: usize = ptr::from_ref(self) as usize;
        let is_mp: bool = sp_owner == SP_LANE_DISABLED || multi_producer.load(Ordering::Relaxed);
        let (is_worker, mut slot_idx, home_idx): (bool, usize, usize) =
            THREAD_DISPATCH.with(|cell: &Cell<(usize, usize, usize, usize)>| {
                let (active_q, worker_idx, mut tid, mut cur): (usize, usize, usize, usize) =
                    cell.get();
                if active_q == self_addr {
                    return (true, worker_idx, worker_idx);
                }
                if tid == 0 {
                    tid = PRODUCER_SEED.fetch_add(1, Ordering::Relaxed) + 1;
                    cur = (tid - 1) << DISPATCH_BATCH_SHIFT;
                    cell.set((active_q, worker_idx, tid, cur));
                }
                if len == 1 {
                    return (false, 0, 0);
                }
                let home: usize = Self::wrap_slot(tid - 1, len, mask);
                if is_mp {
                    return (false, home, home);
                }
                cell.set((active_q, worker_idx, tid, cur.wrapping_add(1)));
                let target: usize = Self::wrap_slot(cur >> DISPATCH_BATCH_SHIFT, len, mask);
                (false, target, home)
            });
        if is_worker {
            return (true, 0, slot_idx, home_idx);
        }
        if !is_mp {
            if sp_owner == SP_LANE_UNCLAIMED {
                sp_lane.home.store(home_idx, Ordering::Relaxed);
                let _: Result<usize, usize> = sp_lane.owner_tid.value.compare_exchange(
                    SP_LANE_UNCLAIMED,
                    fast_tid,
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                );
            } else {
                sp_lane
                    .owner_tid
                    .value
                    .store(SP_LANE_DISABLED, Ordering::Relaxed);
                multi_producer.store(true, Ordering::Relaxed);
                slot_idx = home_idx;
            }
        }
        (false, fast_tid, slot_idx, home_idx)
    }

    /// Handles external ring fallback (home-ring retry or O(1)-swapped inbox) and worker wakeup.
    ///
    /// # Arguments
    ///
    /// - `InlineTask` - Task returned by primary ring push failure.
    /// - `usize` - Calling producer thread token.
    /// - `usize` - Primary target slot index that rejected the push.
    /// - `usize` - Producer home slot index.
    #[cold]
    #[inline(never)]
    fn enqueue_external_fallback(
        &self,
        task: InlineTask,
        ring_tid: usize,
        slot_idx: usize,
        home_idx: usize,
    ) {
        let Self {
            slots,
            parked_count,
            ..
        } = self;
        let parked_atomic: &AtomicUsize = &parked_count.value;
        let mut chosen_idx: usize = slot_idx;
        let push_res: Result<bool, InlineTask> = if chosen_idx != home_idx {
            chosen_idx = home_idx;
            unsafe { slots.get_unchecked(chosen_idx) }
                .ring
                .try_push(ring_tid, task)
        } else {
            Err(task)
        };
        let slot: &WorkerSlot = unsafe { slots.get_unchecked(chosen_idx) };
        let need_wake: bool = match push_res {
            Ok(owner_parked) => Self::has_parked_after_ring_push(parked_atomic, owner_parked),
            Err(overflow_task) => {
                if slot.push_external(overflow_task) {
                    parked_atomic.load(Ordering::SeqCst) > 0
                } else {
                    parked_atomic.load(Ordering::Relaxed) > 0
                }
            }
        };
        if need_wake {
            self.wake_for_slot(chosen_idx);
        }
    }

    /// Writes a pre-packed `InlineTask` directly into a reserved fast-ring slot.
    ///
    /// # Arguments
    ///
    /// - `*mut InlineTask` - Uninitialized destination ring slot pointer.
    /// - `InlineTask` - Pre-packed task payload.
    #[inline(always)]
    fn write_inline_slot(dst: *mut InlineTask, task: InlineTask) {
        unsafe {
            dst.write(task);
        }
    }

    /// Writes a raw closure directly into a reserved fast-ring slot without a 32-byte intermediate copy.
    ///
    /// # Arguments
    ///
    /// - `*mut InlineTask` - Uninitialized destination ring slot pointer.
    /// - `F` - Closure implementing `RecoverableFunction`.
    #[inline(always)]
    fn write_raw_slot<F>(dst: *mut InlineTask, job: F)
    where
        F: RecoverableFunction,
    {
        unsafe {
            InlineTask::write_raw_into(dst, job);
        }
    }

    /// Identity adapter converting an already-packed `InlineTask` into `InlineTask`.
    ///
    /// # Arguments
    ///
    /// - `InlineTask` - Pre-packed task payload.
    ///
    /// # Returns
    ///
    /// - `InlineTask` - Unchanged task value.
    #[inline(always)]
    fn identity_inline_task(task: InlineTask) -> InlineTask {
        task
    }

    /// Enqueues `payload` wait-free onto the calling worker's Chase-Lev deque or directly into a target fast ring.
    ///
    /// # Arguments
    ///
    /// - `P` - Task payload (`F` or `InlineTask`).
    /// - `W` - Zero-sized writer initializing a reserved fast-ring slot in place.
    /// - `B` - Zero-sized converter materializing `InlineTask` on worker-deque or overflow fallback paths.
    #[inline(always)]
    fn enqueue_with<P, W, B>(&self, payload: P, write_slot: W, into_task: B)
    where
        W: FnOnce(*mut InlineTask, P),
        B: FnOnce(P) -> InlineTask,
    {
        let Self {
            slots,
            parked_count,
            ..
        } = self;
        let parked_atomic: &AtomicUsize = &parked_count.value;
        let (is_worker, ring_tid, slot_idx, home_idx): (bool, usize, usize, usize) =
            self.select_dispatch_slot();
        if is_worker {
            let own: &WorkerSlot = unsafe { slots.get_unchecked(slot_idx) };
            own.deque.push_bottom(into_task(payload));
            if slots.len() > 1 && parked_atomic.load(Ordering::Relaxed) > 0 {
                fence(Ordering::SeqCst);
                self.wake_any_parked(slot_idx);
            }
            return;
        }
        match unsafe { slots.get_unchecked(slot_idx) }
            .ring
            .try_push_with(ring_tid, payload, write_slot)
        {
            Ok(owner_parked) => {
                if Self::has_parked_after_ring_push(parked_atomic, owner_parked) {
                    self.wake_for_slot(slot_idx);
                }
            }
            Err(returned) => {
                self.enqueue_external_fallback(into_task(returned), ring_tid, slot_idx, home_idx);
            }
        }
    }

    /// Enqueues a raw unguarded closure directly into the target worker's Chase-Lev deque or fast ring without intermediate copies.
    ///
    /// # Arguments
    ///
    /// - `F` - Closure implementing `RecoverableFunction`.
    #[inline(always)]
    pub(crate) fn enqueue_raw<F>(&self, job: F)
    where
        F: RecoverableFunction,
    {
        self.enqueue_with(job, Self::write_raw_slot::<F>, InlineTask::new_raw::<F>);
    }

    /// Enqueues `task` wait-free onto the calling worker's Chase-Lev deque or lock-free into a sharded Vyukov inbox.
    ///
    /// # Arguments
    ///
    /// - `InlineTask` - Task to enqueue.
    #[inline(always)]
    pub(crate) fn enqueue(&self, task: InlineTask) {
        self.enqueue_with(task, Self::write_inline_slot, Self::identity_inline_task);
    }

    /// Pushes one packed task into `slots[slot_idx]` (fast ring first, inbox fallback) and wakes if needed.
    ///
    /// # Arguments
    ///
    /// - `usize` - Non-zero calling producer thread token.
    /// - `usize` - Target worker slot index in `0..slots.len()`.
    /// - `InlineTask` - Single or chunked task to enqueue.
    #[inline(always)]
    fn push_batch_task(&self, tid: usize, slot_idx: usize, task: InlineTask) {
        let Self {
            slots,
            parked_count,
            ..
        } = self;
        let parked_atomic: &AtomicUsize = &parked_count.value;
        let slot: &WorkerSlot = unsafe { slots.get_unchecked(slot_idx) };
        let need_wake: bool = match slot.ring.try_push(tid, task) {
            Ok(owner_parked) => Self::has_parked_after_ring_push(parked_atomic, owner_parked),
            Err(overflow_task) => {
                let _: bool = slot.push_external(overflow_task);
                parked_atomic.load(Ordering::SeqCst) > 0
            }
        };
        if need_wake {
            self.wake_for_slot(slot_idx);
        }
    }

    /// Packs homogeneous job chunks from `jobs` interleaved across worker rings to amortize dispatch and eliminate striped cache-line contention.
    ///
    /// # Arguments
    ///
    /// - `I` - Iterator yielding synchronous jobs implementing `RecoverableFunction`.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of enqueued tasks.
    pub(crate) fn enqueue_batch_iter<I, F>(&self, jobs: I) -> usize
    where
        I: IntoIterator<Item = F>,
        F: RecoverableFunction,
    {
        let mut iter: I::IntoIter = jobs.into_iter();
        let Self { slots, .. } = self;
        let len: usize = slots.len();
        let (lower, upper): (usize, Option<usize>) = iter.size_hint();
        let chunk_size: usize = if lower == 0 {
            BATCH_STREAM_CHUNK
        } else {
            lower.div_ceil(len).clamp(1, BATCH_STREAM_CHUNK)
        };
        let tid: usize = SingleProducerLane::current_tid();
        let mut total: usize = 0;
        let is_small_exact: bool = upper.is_some_and(|hi: usize| hi < (len << 1));
        if chunk_size == 1 || is_small_exact {
            let mut slot_idx: usize = 0;
            for job in iter {
                total += 1;
                self.push_batch_task(tid, slot_idx, InlineTask::new_raw(job));
                slot_idx += 1;
                if slot_idx == len {
                    slot_idx = 0;
                }
            }
            return total;
        }
        if len == 4 {
            if (8..=256).contains(&lower) {
                return self.enqueue_batch_iter_4w_pipelined(tid, chunk_size, iter);
            }
            return self.enqueue_batch_iter_4w(tid, chunk_size, iter);
        }
        let wave_cap: usize = chunk_size * len;
        loop {
            let Some(first_job) = iter.next() else {
                break;
            };
            let Some(second_job) = iter.next() else {
                total += 1;
                self.push_batch_task(tid, 0, InlineTask::new_raw(first_job));
                break;
            };
            let mut buckets: Vec<Vec<F>> = Vec::with_capacity(len);
            let mut b: usize = 0;
            while b < len {
                buckets.push(Vec::with_capacity(chunk_size));
                b += 1;
            }
            buckets[0].push(first_job);
            let second_slot: usize = if len > 1 { 1 } else { 0 };
            buckets[second_slot].push(second_job);
            let mut slot_idx: usize = if len > 2 { 2 } else { 0 };
            let mut wave_count: usize = 2;
            let mut exhausted: bool = false;
            while wave_count < wave_cap {
                let Some(next_job) = iter.next() else {
                    exhausted = true;
                    break;
                };
                unsafe {
                    let bucket: &mut Vec<F> = buckets.get_unchecked_mut(slot_idx);
                    let b_len: usize = bucket.len();
                    bucket.as_mut_ptr().add(b_len).write(next_job);
                    bucket.set_len(b_len + 1);
                }
                wave_count += 1;
                slot_idx += 1;
                if slot_idx == len {
                    slot_idx = 0;
                }
            }
            total += wave_count;
            for (idx, mut bucket) in buckets.into_iter().enumerate() {
                let b_len: usize = bucket.len();
                if b_len == 1 {
                    let single: F = unsafe {
                        let item: F = ptr::read(bucket.as_ptr());
                        bucket.set_len(0);
                        item
                    };
                    self.push_batch_task(tid, idx, InlineTask::new_raw(single));
                } else if b_len > 1 {
                    self.push_batch_task(tid, idx, InlineTask::new_chunk(bucket));
                }
            }
            if exhausted {
                break;
            }
        }
        total
    }

    /// Pipelined contiguous 4-worker batch packer dispatching each worker chunk immediately as soon as filled.
    ///
    /// # Arguments
    ///
    /// - `usize` - Non-zero calling producer thread token.
    /// - `usize` - Maximum jobs per worker chunk (`>= 2`).
    /// - `I` - Remaining iterator with `size_hint().0 >= 8`.
    ///
    /// # Returns
    ///
    /// - `usize` - Total number of jobs enqueued.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn enqueue_batch_iter_4w_pipelined<I, F>(
        &self,
        tid: usize,
        chunk_size: usize,
        mut iter: I,
    ) -> usize
    where
        I: Iterator<Item = F>,
        F: RecoverableFunction,
    {
        let mut total: usize = 0;
        let mut worker: usize = 0;
        loop {
            let Some(first) = iter.next() else {
                break;
            };
            let Some(second) = iter.next() else {
                total += 1;
                self.push_batch_task(tid, worker, InlineTask::new_raw(first));
                break;
            };
            let mut buf: Vec<F> = Vec::with_capacity(chunk_size);
            let ptr: *mut F = buf.as_mut_ptr();
            unsafe {
                ptr.write(first);
                ptr.add(1).write(second);
            }
            let mut count: usize = 2;
            while count < chunk_size {
                let Some(next_job) = iter.next() else {
                    break;
                };
                unsafe {
                    ptr.add(count).write(next_job);
                }
                count += 1;
            }
            unsafe {
                buf.set_len(count);
            }
            total += count;
            self.push_batch_task(tid, worker, InlineTask::new_chunk(buf));
            if count < chunk_size {
                break;
            }
            worker = (worker + 1) & 3;
        }
        total
    }

    /// Zero-outer-alloc 4-worker unrolled raw-pointer batch packer writing 4 interleaved jobs per loop iteration.
    ///
    /// # Arguments
    ///
    /// - `usize` - Non-zero calling producer thread token.
    /// - `usize` - Maximum jobs per worker chunk (`>= 2`).
    /// - `I` - Remaining iterator of homogeneous jobs.
    ///
    /// # Returns
    ///
    /// - `usize` - Total number of jobs enqueued.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn enqueue_batch_iter_4w<I, F>(&self, tid: usize, chunk_size: usize, mut iter: I) -> usize
    where
        I: Iterator<Item = F>,
        F: RecoverableFunction,
    {
        let mut total: usize = 0;
        loop {
            let Some(j0) = iter.next() else {
                break;
            };
            let Some(j1) = iter.next() else {
                total += 1;
                self.push_batch_task(tid, 0, InlineTask::new_raw(j0));
                break;
            };
            let mut b0: Vec<F> = Vec::with_capacity(chunk_size);
            let mut b1: Vec<F> = Vec::with_capacity(chunk_size);
            let mut b2: Vec<F> = Vec::with_capacity(chunk_size);
            let mut b3: Vec<F> = Vec::with_capacity(chunk_size);
            let p0: *mut F = b0.as_mut_ptr();
            let p1: *mut F = b1.as_mut_ptr();
            let p2: *mut F = b2.as_mut_ptr();
            let p3: *mut F = b3.as_mut_ptr();
            unsafe {
                p0.write(j0);
                p1.write(j1);
            }
            let mut c0: usize = 1;
            let mut c1: usize = 1;
            let mut c2: usize = 0;
            let mut c3: usize = 0;
            let mut exhausted: bool = false;
            if let Some(j2) = iter.next() {
                unsafe {
                    p2.write(j2);
                }
                c2 = 1;
                if let Some(j3) = iter.next() {
                    unsafe {
                        p3.write(j3);
                    }
                    let mut row: usize = 1;
                    while row < chunk_size {
                        let Some(k0) = iter.next() else {
                            c0 = row;
                            c1 = row;
                            c2 = row;
                            c3 = row;
                            exhausted = true;
                            break;
                        };
                        unsafe {
                            p0.add(row).write(k0);
                        }
                        let Some(k1) = iter.next() else {
                            c0 = row + 1;
                            c1 = row;
                            c2 = row;
                            c3 = row;
                            exhausted = true;
                            break;
                        };
                        unsafe {
                            p1.add(row).write(k1);
                        }
                        let Some(k2) = iter.next() else {
                            c0 = row + 1;
                            c1 = row + 1;
                            c2 = row;
                            c3 = row;
                            exhausted = true;
                            break;
                        };
                        unsafe {
                            p2.add(row).write(k2);
                        }
                        let Some(k3) = iter.next() else {
                            c0 = row + 1;
                            c1 = row + 1;
                            c2 = row + 1;
                            c3 = row;
                            exhausted = true;
                            break;
                        };
                        unsafe {
                            p3.add(row).write(k3);
                        }
                        row += 1;
                    }
                    if !exhausted {
                        c0 = row;
                        c1 = row;
                        c2 = row;
                        c3 = row;
                    }
                } else {
                    exhausted = true;
                }
            } else {
                exhausted = true;
            }
            unsafe {
                b0.set_len(c0);
                b1.set_len(c1);
                b2.set_len(c2);
                b3.set_len(c3);
            }
            total += c0 + c1 + c2 + c3;
            if !exhausted {
                self.push_batch_task(tid, 0, InlineTask::new_chunk(b0));
                self.push_batch_task(tid, 1, InlineTask::new_chunk(b1));
                self.push_batch_task(tid, 2, InlineTask::new_chunk(b2));
                self.push_batch_task(tid, 3, InlineTask::new_chunk(b3));
                continue;
            }
            for (idx, mut bucket) in [b0, b1, b2, b3].into_iter().enumerate() {
                let b_len: usize = bucket.len();
                if b_len == 1 {
                    let single: F = unsafe {
                        let item: F = ptr::read(bucket.as_ptr());
                        bucket.set_len(0);
                        item
                    };
                    self.push_batch_task(tid, idx, InlineTask::new_raw(single));
                } else if b_len > 1 {
                    self.push_batch_task(tid, idx, InlineTask::new_chunk(bucket));
                }
            }
            break;
        }
        total
    }

    /// Zero-iterator 4-worker unrolled raw-pointer packer generating `count` jobs directly into worker chunks.
    ///
    /// # Arguments
    ///
    /// - `usize` - Non-zero calling producer thread token.
    /// - `usize` - Total number of jobs to generate and enqueue (`>= 4`).
    /// - `G` - Index-to-closure generator invoked sequentially for `0..count`.
    ///
    /// # Returns
    ///
    /// - `usize` - Total number of jobs enqueued (`count`).
    #[inline]
    fn enqueue_many_4w<F, G>(&self, tid: usize, count: usize, mut make_job: G) -> usize
    where
        F: RecoverableFunction,
        G: FnMut(usize) -> F,
    {
        let mut cursor: usize = 0;
        while cursor < count {
            let rem: usize = count - cursor;
            if rem < 8 {
                let mut idx: usize = 0;
                while idx < rem {
                    self.push_batch_task(tid, idx & 3, InlineTask::new_raw(make_job(cursor + idx)));
                    idx += 1;
                }
                break;
            }
            let wave: usize = rem.min(PRODUCER_BATCH_DEFAULT_CHUNK * 4);
            let base_chunk: usize = wave >> 2;
            let extra: usize = wave & 3;
            let mut worker: usize = 0;
            let mut off: usize = cursor;
            while worker < 4 {
                let cap: usize = base_chunk + usize::from(worker < extra);
                let mut buf: Vec<F> = Vec::with_capacity(cap);
                let ptr: *mut F = buf.as_mut_ptr();
                let mut idx: usize = 0;
                while idx + 3 < cap {
                    unsafe {
                        ptr.add(idx).write(make_job(off + idx));
                        ptr.add(idx + 1).write(make_job(off + idx + 1));
                        ptr.add(idx + 2).write(make_job(off + idx + 2));
                        ptr.add(idx + 3).write(make_job(off + idx + 3));
                    }
                    idx += 4;
                }
                while idx < cap {
                    unsafe {
                        ptr.add(idx).write(make_job(off + idx));
                    }
                    idx += 1;
                }
                unsafe {
                    buf.set_len(cap);
                }
                self.push_batch_task(tid, worker, InlineTask::new_chunk(buf));
                off += cap;
                worker += 1;
            }
            cursor += wave;
        }
        count
    }

    /// Executes strided indices `START, START + 4, ... < count` with compile-time stripe offset,
    /// register-hoisted 4-way unrolling, and exact panic recovery.
    ///
    /// # Arguments
    ///
    /// - `usize` - Exclusive upper bound.
    /// - `F` - Cloneable static indexed callback.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn run_strided_range_4<F, const START: usize>(count: usize, f: F)
    where
        F: Fn(usize),
    {
        let mut i: usize = START;
        loop {
            let res: Result<(), Box<dyn Any + Send>> = catch_unwind(AssertUnwindSafe(|| {
                let start_cur: usize = i;
                let mut guard: ResumeIndexGuard<'_> = ResumeIndexGuard {
                    out: &mut i,
                    cur: start_cur,
                };
                let mut cur: usize = start_cur;
                while cur + 12 < count {
                    guard.cur = cur + 4;
                    f(cur);
                    guard.cur = cur + 8;
                    f(cur + 4);
                    guard.cur = cur + 12;
                    f(cur + 8);
                    guard.cur = cur + 16;
                    f(cur + 12);
                    cur += 16;
                }
                while cur < count {
                    guard.cur = cur + 4;
                    f(cur);
                    cur += 4;
                }
            }));
            if res.is_ok() {
                break;
            }
        }
    }

    /// Executes strided indices `start, start + stride, ... < count` with register-hoisted index tracking
    /// and exact panic recovery.
    ///
    /// # Arguments
    ///
    /// - `usize` - Starting worker stripe index.
    /// - `usize` - Exclusive upper bound.
    /// - `usize` - Worker stripe stride.
    /// - `F` - Cloneable static indexed callback.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn run_strided_range<F>(start: usize, count: usize, stride: usize, f: F)
    where
        F: Fn(usize),
    {
        let stride2: usize = stride * 2;
        let stride3: usize = stride * 3;
        let stride4: usize = stride * 4;
        let mut i: usize = start;
        loop {
            let res: Result<(), Box<dyn Any + Send>> = catch_unwind(AssertUnwindSafe(|| {
                let start_cur: usize = i;
                let mut guard: ResumeIndexGuard<'_> = ResumeIndexGuard {
                    out: &mut i,
                    cur: start_cur,
                };
                let mut cur: usize = start_cur;
                while cur + stride3 < count {
                    guard.cur = cur + stride;
                    f(cur);
                    guard.cur = cur + stride2;
                    f(cur + stride);
                    guard.cur = cur + stride3;
                    f(cur + stride2);
                    guard.cur = cur + stride4;
                    f(cur + stride3);
                    cur += stride4;
                }
                while cur < count {
                    guard.cur = cur + stride;
                    f(cur);
                    cur += stride;
                }
            }));
            if res.is_ok() {
                break;
            }
        }
    }

    /// Distributes `0..count` across active workers as zero-allocation strided index tasks preserving stripe affinity.
    ///
    /// # Arguments
    ///
    /// - `usize` - Total number of indexed invocations to execute.
    /// - `F` - Cloneable static indexed callback executed for every index in `0..count`.
    ///
    /// # Returns
    ///
    /// - `usize` - Total number of indexed invocations accepted (`count`, or `0` if empty).
    #[inline]
    pub(crate) fn enqueue_many_static<F>(&self, count: usize, job: F) -> usize
    where
        F: Fn(usize) + Send + Sync + Clone + 'static,
    {
        let Self { slots, .. } = self;
        let len: usize = slots.len();
        if count == 0 {
            return 0;
        }
        let tid: usize = SingleProducerLane::current_tid();
        let active: usize = len.min(count);
        if active == 4 {
            let f0: F = job.clone();
            let f1: F = job.clone();
            let f2: F = job.clone();
            self.push_batch_task(
                tid,
                0,
                InlineTask::new_guarded(move || {
                    Self::run_strided_range_4::<F, 0>(count, f0);
                }),
            );
            self.push_batch_task(
                tid,
                1,
                InlineTask::new_guarded(move || {
                    Self::run_strided_range_4::<F, 1>(count, f1);
                }),
            );
            self.push_batch_task(
                tid,
                2,
                InlineTask::new_guarded(move || {
                    Self::run_strided_range_4::<F, 2>(count, f2);
                }),
            );
            self.push_batch_task(
                tid,
                3,
                InlineTask::new_guarded(move || {
                    Self::run_strided_range_4::<F, 3>(count, job);
                }),
            );
            return count;
        }
        let mut idx: usize = 0;
        while idx < active {
            let start: usize = idx;
            let stride: usize = active;
            let f: F = job.clone();
            self.push_batch_task(
                tid,
                idx,
                InlineTask::new_guarded(move || {
                    Self::run_strided_range(start, count, stride, f);
                }),
            );
            idx += 1;
        }
        count
    }

    /// Generates and enqueues `count` homogeneous jobs distributed across worker rings without iterator overhead.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of jobs to generate and enqueue.
    /// - `G` - Index-to-closure generator invoked for each index `0..count`.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of jobs accepted (`0` when `count == 0` or zero workers).
    #[inline]
    pub(crate) fn enqueue_many<F, G>(&self, count: usize, mut make_job: G) -> usize
    where
        F: RecoverableFunction,
        G: FnMut(usize) -> F,
    {
        let Self { slots, .. } = self;
        let len: usize = slots.len();
        if count == 0 {
            return 0;
        }
        let tid: usize = SingleProducerLane::current_tid();
        if count <= len {
            let mut idx: usize = 0;
            while idx < count {
                self.push_batch_task(tid, idx, InlineTask::new_raw(make_job(idx)));
                idx += 1;
            }
            return count;
        }
        if len == 4 {
            return self.enqueue_many_4w(tid, count, make_job);
        }
        let chunk_size: usize = count.div_ceil(len).min(PRODUCER_BATCH_DEFAULT_CHUNK);
        let wave_cap: usize = chunk_size * len;
        let mut cursor: usize = 0;
        while cursor < count {
            let wave: usize = (count - cursor).min(wave_cap);
            let base_rows: usize = wave / len;
            let rem_lanes: usize = wave - base_rows * len;
            let mut lane: usize = 0;
            let mut off: usize = cursor;
            while lane < len {
                let cap_b: usize = base_rows + usize::from(lane < rem_lanes);
                if cap_b == 1 {
                    self.push_batch_task(tid, lane, InlineTask::new_raw(make_job(off)));
                } else if cap_b > 1 {
                    let mut buf: Vec<F> = Vec::with_capacity(cap_b);
                    let ptr: *mut F = buf.as_mut_ptr();
                    let mut idx: usize = 0;
                    while idx + 3 < cap_b {
                        unsafe {
                            ptr.add(idx).write(make_job(off + idx));
                            ptr.add(idx + 1).write(make_job(off + idx + 1));
                            ptr.add(idx + 2).write(make_job(off + idx + 2));
                            ptr.add(idx + 3).write(make_job(off + idx + 3));
                        }
                        idx += 4;
                    }
                    while idx < cap_b {
                        unsafe {
                            ptr.add(idx).write(make_job(off + idx));
                        }
                        idx += 1;
                    }
                    unsafe {
                        buf.set_len(cap_b);
                    }
                    self.push_batch_task(tid, lane, InlineTask::new_chunk(buf));
                }
                off += cap_b;
                lane += 1;
            }
            cursor += wave;
        }
        count
    }

    /// Runs locally spawned Chase-Lev deque tasks immediately in L1-hot LIFO batches with amortized fencing.
    ///
    /// # Arguments
    ///
    /// - `&WorkerSlot` - Pre-fetched owning worker slot.
    /// - `usize` - Total worker count bounding concurrent stealers.
    /// - `&mut Vec<InlineTask>` - Reusable local child batch buffer.
    #[inline(always)]
    pub(crate) fn run_local_deque_slot(
        own: &WorkerSlot,
        worker_count: usize,
        child_batch: &mut Vec<InlineTask>,
    ) {
        if !own.deque.may_have_local() {
            return;
        }
        while own
            .deque
            .pop_batch_into(child_batch, DEQUE_POP_BATCH, worker_count)
        {
            let batch_len: usize = child_batch.len();
            let batch_ptr: *mut InlineTask = child_batch.as_mut_ptr();
            unsafe {
                child_batch.set_len(0);
            }
            let mut rem: usize = batch_len;
            loop {
                let res: Result<(), Box<dyn Any + Send>> = catch_unwind(AssertUnwindSafe(|| {
                    let start_rem: usize = rem;
                    let mut guard: ResumeIndexGuard<'_> = ResumeIndexGuard {
                        out: &mut rem,
                        cur: start_rem,
                    };
                    let mut cur: usize = start_rem;
                    while cur >= 4 {
                        guard.cur = cur - 1;
                        unsafe {
                            InlineTask::run_in_place(batch_ptr.add(cur - 1));
                        }
                        guard.cur = cur - 2;
                        unsafe {
                            InlineTask::run_in_place(batch_ptr.add(cur - 2));
                        }
                        guard.cur = cur - 3;
                        unsafe {
                            InlineTask::run_in_place(batch_ptr.add(cur - 3));
                        }
                        guard.cur = cur - 4;
                        unsafe {
                            InlineTask::run_in_place(batch_ptr.add(cur - 4));
                        }
                        cur -= 4;
                    }
                    while cur > 0 {
                        cur -= 1;
                        guard.cur = cur;
                        unsafe {
                            InlineTask::run_in_place(batch_ptr.add(cur));
                        }
                    }
                    if batch_len == 1 {
                        while let Some(tail_child) = own.deque.pop_bottom() {
                            tail_child.run();
                        }
                    }
                }));
                if res.is_ok() {
                    break;
                }
            }
        }
    }

    /// Drains the next task batch for worker `worker_idx` using batch Chase-Lev pop, O(1) inbox swap, 2-choice stealing, and idle parking.
    ///
    /// # Arguments
    ///
    /// - `usize` - Calling worker index in `0..slots.len()`.
    /// - `&mut Vec<InlineTask>` - Reusable empty batch buffer.
    /// - `&mut u64` - Per-worker xorshift64 PRNG state.
    /// - `&Thread` - Cached thread handle of the calling worker.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `batch` received at least one task, `false` when closed and empty.
    #[inline(always)]
    pub(crate) fn drain_next_for_worker(
        &self,
        worker_idx: usize,
        batch: &mut Vec<InlineTask>,
        rng: &mut u64,
        me: &Thread,
    ) -> bool {
        let Self { slots, .. } = self;
        let own: &WorkerSlot = unsafe { slots.get_unchecked(worker_idx) };
        if own.drain_inbox_swap(batch) {
            return true;
        }
        let mut spins: u32 = 0;
        let mut pause: u32 = WORKER_INIT_PAUSE;
        while spins < WORKER_SPIN_LIMIT {
            let mut k: u32 = 0;
            while k < pause {
                spin_loop();
                k += 1;
            }
            if own.drain_inbox_swap(batch) {
                return true;
            }
            pause = (pause << 1).min(WORKER_MAX_PAUSE);
            spins += 1;
        }
        if self.try_steal_two_choice_batch(worker_idx, batch, rng) {
            return true;
        }
        if self.steal_sweep_all_batch(worker_idx, batch) {
            return true;
        }
        self.park_and_wait_batch(worker_idx, batch, me)
    }

    /// Cold idle parking loop ensuring zero lost wakeups and full work drain before exit.
    ///
    /// # Arguments
    ///
    /// - `usize` - Calling worker index.
    /// - `&mut Vec<InlineTask>` - Reusable empty batch buffer.
    /// - `&Thread` - Cached thread handle of the calling worker.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `batch` received tasks, `false` when closed and empty.
    #[cold]
    #[inline(never)]
    pub(crate) fn park_and_wait_batch(
        &self,
        worker_idx: usize,
        batch: &mut Vec<InlineTask>,
        me: &Thread,
    ) -> bool {
        let Self {
            slots,
            parked_count,
            ..
        } = self;
        let own: &WorkerSlot = unsafe { slots.get_unchecked(worker_idx) };
        let parked_atomic: &AtomicUsize = &parked_count.value;
        loop {
            if !own.register_park(me, parked_atomic) {
                if own.drain_inbox_swap(batch) {
                    return true;
                }
                return self.steal_sweep_all_batch(worker_idx, batch);
            }
            if own.drain_inbox_swap(batch) {
                own.clear_park(parked_atomic);
                return true;
            }
            if self.steal_sweep_all_batch(worker_idx, batch) {
                own.clear_park(parked_atomic);
                return true;
            }
            thread::park();
            own.clear_park(parked_atomic);
            if own.drain_inbox_swap(batch) {
                return true;
            }
            if self.steal_sweep_all_batch(worker_idx, batch) {
                return true;
            }
        }
    }

    /// Returns the number of configured worker slots.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of worker slots.
    #[inline(always)]
    pub(crate) fn worker_count(&self) -> usize {
        let Self { slots, .. } = self;
        slots.len()
    }

    /// Returns the approximate total number of queued pending tasks across all worker slots.
    ///
    /// # Returns
    ///
    /// - `usize` - Approximate queued task count.
    #[inline(always)]
    pub(crate) fn pending_count(&self) -> usize {
        let Self { slots, .. } = self;
        let mut total: usize = 0;
        for slot in slots.iter() {
            total += slot.pending_approx();
        }
        total
    }

    /// Marks every worker slot closed and wakes all sleeping worker threads to drain and exit.
    #[inline(always)]
    pub(crate) fn close(&self) {
        let Self {
            slots,
            parked_count,
            ..
        } = self;
        for slot in slots.iter() {
            slot.close(&parked_count.value);
        }
    }
}

/// Batched task submission operations for [`ProducerBatch`].
impl<'a, F> ProducerBatch<'a, F>
where
    F: RecoverableFunction,
{
    /// Creates a new reusable batch submitter bound to `queue` with per-worker chunk capacity `chunk_size`.
    ///
    /// # Arguments
    ///
    /// - `&'a SharedQueue` - Target shared pool queue.
    /// - `usize` - Target jobs per worker chunk before automatic ring flush (clamped to `>= 1`).
    ///
    /// # Returns
    ///
    /// - `Self` - Initialized producer batch handle.
    #[inline]
    pub(crate) fn new(queue: &'a SharedQueue, chunk_size: usize) -> Self {
        let worker_count: usize = queue.worker_count();
        let eff_chunk: usize = chunk_size.max(1);
        Self {
            queue,
            tid: SingleProducerLane::current_tid(),
            worker_count,
            chunk_size: eff_chunk,
            fast_ptrs: [ptr::null_mut(); 4],
            fast_vecs: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
            next_slot: 0,
            fast_cursor: 0,
            fast_limit4: 0,
            submitted: 0,
            buckets: Vec::new(),
        }
    }

    /// Out-of-line 4-worker full-wave chunk flush keeping `push()` minimal and deferring buffer reallocation until needed.
    ///
    /// # Arguments
    ///
    /// - `&SharedQueue` - Target shared pool queue.
    /// - `usize` - Non-zero calling producer thread token.
    /// - `&mut [*mut F; 4]` - Inline raw write pointers cleared until lazily re-armed.
    /// - `&mut [Vec<F>; 4]` - Inline owned staging vectors flushed into worker rings.
    /// - `usize` - Number of closures written per worker chunk.
    #[cold]
    #[inline(never)]
    fn flush_fast_4w_full(
        queue: &SharedQueue,
        tid: usize,
        fast_ptrs: &mut [*mut F; 4],
        fast_vecs: &mut [Vec<F>; 4],
        count: usize,
    ) {
        let mut idx: usize = 0;
        while idx < 4 {
            let mut full: Vec<F> = mem::take(&mut fast_vecs[idx]);
            fast_ptrs[idx] = ptr::null_mut();
            unsafe {
                full.set_len(count);
            }
            if count == 1 {
                let single: F = unsafe {
                    let item: F = ptr::read(full.as_ptr());
                    full.set_len(0);
                    item
                };
                queue.push_batch_task(tid, idx, InlineTask::new_raw(single));
            } else {
                queue.push_batch_task(tid, idx, InlineTask::new_chunk(full));
            }
            idx += 1;
        }
    }

    /// Lazily re-arms the 4-worker inline staging buffers after an explicit `flush()`.
    #[cold]
    #[inline(never)]
    fn rearm_fast_4w(&mut self) {
        let Self {
            chunk_size,
            fast_ptrs,
            fast_vecs,
            fast_limit4,
            ..
        } = self;
        let cap: usize = *chunk_size;
        let mut idx: usize = 0;
        while idx < 4 {
            if fast_vecs[idx].capacity() < cap {
                fast_vecs[idx] = Vec::with_capacity(cap);
            }
            fast_ptrs[idx] = fast_vecs[idx].as_mut_ptr();
            idx += 1;
        }
        *fast_limit4 = cap * 4;
    }

    /// Out-of-line general fallback for `push()` on non-4-worker pools or disarmed 4-worker batches.
    ///
    /// # Arguments
    ///
    /// - `F` - Synchronous job implementing `RecoverableFunction`.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when accepted, or `false` if the owning pool has zero workers.
    #[cold]
    #[inline(never)]
    fn push_general(&mut self, job: F) -> bool {
        let workers: usize = {
            let Self { worker_count, .. } = self;
            *worker_count
        };
        if workers == 0 {
            return false;
        }
        if workers == 4 {
            self.rearm_fast_4w();
            return self.push(job);
        }
        let Self {
            queue,
            tid,
            chunk_size,
            next_slot,
            submitted,
            buckets,
            ..
        } = self;
        if buckets.is_empty() {
            buckets.reserve_exact(workers);
            let mut idx: usize = 0;
            while idx < workers {
                buckets.push(Vec::with_capacity(*chunk_size));
                idx += 1;
            }
        }
        let slot: usize = *next_slot;
        let bucket: &mut Vec<F> = unsafe { buckets.get_unchecked_mut(slot) };
        let b_len: usize = bucket.len();
        unsafe {
            bucket.as_mut_ptr().add(b_len).write(job);
            bucket.set_len(b_len + 1);
        }
        *submitted += 1;
        let next: usize = slot + 1;
        *next_slot = if next == workers { 0 } else { next };
        if b_len + 1 == *chunk_size {
            let mut full: Vec<F> = mem::replace(bucket, Vec::with_capacity(*chunk_size));
            let task: InlineTask = if full.len() == 1 {
                let single: F = unsafe {
                    let item: F = ptr::read(full.as_ptr());
                    full.set_len(0);
                    item
                };
                InlineTask::new_raw(single)
            } else {
                InlineTask::new_chunk(full)
            };
            queue.push_batch_task(*tid, slot, task);
        }
        true
    }

    /// Buffers `job` into the next round-robin worker chunk, flushing automatically when full.
    ///
    /// # Arguments
    ///
    /// - `F` - Synchronous job implementing `RecoverableFunction`.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when accepted, or `false` if the owning pool has zero workers.
    #[inline(always)]
    pub fn push(&mut self, job: F) -> bool {
        let Self {
            queue,
            tid,
            fast_ptrs,
            fast_vecs,
            fast_cursor,
            fast_limit4,
            submitted,
            ..
        } = self;
        let limit4: usize = *fast_limit4;
        if limit4 != 0 {
            let cur: usize = *fast_cursor;
            let slot: usize = cur & 3;
            let row: usize = cur >> 2;
            unsafe {
                (*fast_ptrs.get_unchecked(slot)).add(row).write(job);
            }
            let next_cur: usize = cur + 1;
            if next_cur == limit4 {
                *fast_cursor = 0;
                *fast_limit4 = 0;
                *submitted += limit4;
                Self::flush_fast_4w_full(queue, *tid, fast_ptrs, fast_vecs, limit4 >> 2);
            } else {
                *fast_cursor = next_cur;
            }
            return true;
        }
        self.push_general(job)
    }

    /// Buffers 4 jobs in a single unrolled wave across the 4 worker lanes without scalar dispatch overhead.
    ///
    /// # Arguments
    ///
    /// - `[F; 4]` - Four synchronous jobs implementing `RecoverableFunction`.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when all four jobs were accepted, or `false` on a zero-worker pool.
    #[inline(always)]
    pub fn push_quad(&mut self, jobs: [F; 4]) -> bool {
        let [j0, j1, j2, j3]: [F; 4] = jobs;
        let Self {
            queue,
            tid,
            fast_ptrs,
            fast_vecs,
            fast_cursor,
            fast_limit4,
            submitted,
            ..
        } = self;
        let limit4: usize = *fast_limit4;
        let cur: usize = *fast_cursor;
        if (limit4 != 0) & ((cur & 3) == 0) {
            let row: usize = cur >> 2;
            unsafe {
                (*fast_ptrs.get_unchecked(0)).add(row).write(j0);
                (*fast_ptrs.get_unchecked(1)).add(row).write(j1);
                (*fast_ptrs.get_unchecked(2)).add(row).write(j2);
                (*fast_ptrs.get_unchecked(3)).add(row).write(j3);
            }
            let next_cur: usize = cur + 4;
            if next_cur == limit4 {
                *fast_cursor = 0;
                *fast_limit4 = 0;
                *submitted += limit4;
                Self::flush_fast_4w_full(queue, *tid, fast_ptrs, fast_vecs, limit4 >> 2);
            } else {
                *fast_cursor = next_cur;
            }
            return true;
        }
        self.push_quad_fallback([j0, j1, j2, j3])
    }

    /// Cold fallback for `push_quad` on unaligned 4-worker cursors or non-4-worker pools.
    ///
    /// # Arguments
    ///
    /// - `[F; 4]` - Four synchronous jobs implementing `RecoverableFunction`.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when accepted, or `false` on a zero-worker pool.
    #[cold]
    #[inline(never)]
    fn push_quad_fallback(&mut self, jobs: [F; 4]) -> bool {
        let [j0, j1, j2, j3]: [F; 4] = jobs;
        if !self.push(j0) {
            return false;
        }
        let _: bool = self.push(j1);
        let _: bool = self.push(j2);
        self.push(j3)
    }

    /// Generates and buffers `count` jobs in register-hoisted 4-lane waves without per-job dispatch overhead.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of jobs to generate and buffer.
    /// - `G` - Factory closure invoked with `0..count` producing each job.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of jobs accepted (`0` on a zero-worker pool, otherwise `count`).
    #[inline]
    pub fn push_batch_fn<G>(&mut self, count: usize, mut make_job: G) -> usize
    where
        G: FnMut(usize) -> F,
    {
        if count == 0 {
            return 0;
        }
        let (mut limit4, workers): (usize, usize) = {
            let Self {
                fast_limit4,
                worker_count,
                ..
            } = self;
            (*fast_limit4, *worker_count)
        };
        if limit4 == 0 && workers == 4 {
            let (chunk_sz, tid_val): (usize, usize) = {
                let Self {
                    chunk_size, tid, ..
                } = self;
                (*chunk_size, *tid)
            };
            if count >= 4 && (count <= chunk_sz * 4 || chunk_sz == PRODUCER_BATCH_DEFAULT_CHUNK) {
                let Self {
                    queue, submitted, ..
                } = self;
                let pushed: usize = queue.enqueue_many_4w(tid_val, count, make_job);
                *submitted += pushed;
                return pushed;
            }
            self.rearm_fast_4w();
            limit4 = {
                let Self { fast_limit4, .. } = self;
                *fast_limit4
            };
        }
        if limit4 == 0 {
            if workers == 0 {
                return 0;
            }
            let mut idx: usize = 0;
            while idx < count {
                let _: bool = self.push(make_job(idx));
                idx += 1;
            }
            return count;
        }
        let mut idx: usize = 0;
        while idx < count
            && ({
                let Self { fast_cursor, .. } = self;
                (*fast_cursor & 3) != 0
            })
        {
            let _: bool = self.push(make_job(idx));
            idx += 1;
        }
        if count - idx >= 4
            && ({
                let Self { fast_limit4, .. } = self;
                *fast_limit4 == 0
            })
        {
            self.rearm_fast_4w();
        }
        let Self {
            queue,
            tid,
            fast_ptrs,
            fast_vecs,
            fast_cursor,
            fast_limit4,
            submitted,
            ..
        } = self;
        let chunk: usize = limit4 >> 2;
        let mut cur: usize = *fast_cursor;
        while count - idx >= 4 {
            let row: usize = cur >> 2;
            let rows_to_write: usize = ((count - idx) >> 2).min(chunk - row);
            let p0: *mut F = unsafe { (*fast_ptrs.get_unchecked(0)).add(row) };
            let p1: *mut F = unsafe { (*fast_ptrs.get_unchecked(1)).add(row) };
            let p2: *mut F = unsafe { (*fast_ptrs.get_unchecked(2)).add(row) };
            let p3: *mut F = unsafe { (*fast_ptrs.get_unchecked(3)).add(row) };
            let mut r: usize = 0;
            while r < rows_to_write {
                unsafe {
                    p0.add(r).write(make_job(idx));
                    p1.add(r).write(make_job(idx + 1));
                    p2.add(r).write(make_job(idx + 2));
                    p3.add(r).write(make_job(idx + 3));
                }
                idx += 4;
                r += 1;
            }
            cur += rows_to_write << 2;
            if cur == limit4 {
                cur = 0;
                *submitted += limit4;
                Self::flush_fast_4w_full(queue, *tid, fast_ptrs, fast_vecs, chunk);
                if count - idx >= 4 {
                    let mut r_idx: usize = 0;
                    while r_idx < 4 {
                        fast_vecs[r_idx] = Vec::with_capacity(chunk);
                        fast_ptrs[r_idx] = fast_vecs[r_idx].as_mut_ptr();
                        r_idx += 1;
                    }
                } else {
                    *fast_limit4 = 0;
                }
            }
        }
        *fast_cursor = cur;
        while idx < count {
            let _: bool = self.push(make_job(idx));
            idx += 1;
        }
        count
    }

    /// Publishes all remaining buffered per-worker chunks into their worker rings.
    ///
    /// # Returns
    ///
    /// - `usize` - Total number of jobs accepted by this batch handle.
    #[inline]
    pub fn flush(&mut self) -> usize {
        let Self {
            queue,
            tid,
            fast_ptrs,
            fast_vecs,
            fast_cursor,
            fast_limit4,
            submitted,
            buckets,
            ..
        } = self;
        if *fast_limit4 != 0 {
            let cur: usize = *fast_cursor;
            if cur > 0 {
                let row: usize = cur >> 2;
                let tail: usize = cur & 3;
                *fast_cursor = 0;
                *fast_limit4 = 0;
                *submitted += cur;
                let mut idx: usize = 0;
                while idx < 4 {
                    let count: usize = row + usize::from(idx < tail);
                    if count > 0 {
                        let mut active: Vec<F> = mem::take(&mut fast_vecs[idx]);
                        fast_ptrs[idx] = ptr::null_mut();
                        unsafe {
                            active.set_len(count);
                        }
                        if count == 1 {
                            let single: F = unsafe {
                                let item: F = ptr::read(active.as_ptr());
                                active.set_len(0);
                                item
                            };
                            queue.push_batch_task(*tid, idx, InlineTask::new_raw(single));
                        } else {
                            queue.push_batch_task(*tid, idx, InlineTask::new_chunk(active));
                        }
                    }
                    idx += 1;
                }
            }
            return *submitted;
        }
        for (idx, bucket) in buckets.iter_mut().enumerate() {
            let b_len: usize = bucket.len();
            if b_len == 1 {
                let single: F = unsafe {
                    let item: F = ptr::read(bucket.as_ptr());
                    bucket.set_len(0);
                    item
                };
                queue.push_batch_task(*tid, idx, InlineTask::new_raw(single));
            } else if b_len > 1 {
                let full: Vec<F> = mem::take(bucket);
                queue.push_batch_task(*tid, idx, InlineTask::new_chunk(full));
            }
        }
        *submitted
    }

    /// Returns the total number of jobs accepted through this batch handle so far.
    ///
    /// # Returns
    ///
    /// - `usize` - Total accepted job count.
    #[inline(always)]
    pub fn submitted(&self) -> usize {
        let Self {
            submitted,
            fast_limit4,
            fast_cursor,
            ..
        } = self;
        if *fast_limit4 != 0 {
            *submitted + *fast_cursor
        } else {
            *submitted
        }
    }
}

/// Automatically flushes any remaining buffered tasks when [`ProducerBatch`] is dropped.
impl<F> Drop for ProducerBatch<'_, F>
where
    F: RecoverableFunction,
{
    /// Publishes all remaining buffered tasks before releasing staging memory.
    #[inline]
    fn drop(&mut self) {
        let _: usize = self.flush();
    }
}

/// Closes the shared queue when [`ThreadPool`] is dropped so workers terminate cleanly.
impl Drop for ThreadPool {
    /// Signals all worker threads to drain pending work and exit.
    fn drop(&mut self) {
        self.get_queue().close();
    }
}

/// Sync implementation of thread pool operations.
impl ThreadPool {
    /// Creates a new thread pool with the specified number of workers.
    ///
    /// # Arguments
    ///
    /// - `usize` - The number of worker threads to create.
    ///
    /// # Returns
    ///
    /// - `ThreadPool` - The new thread pool instance.
    pub fn new(size: usize) -> ThreadPool {
        let queue: Arc<SharedQueue> = Arc::new(SharedQueue::new(size));
        let mut workers: Vec<Worker> = Vec::with_capacity(size);
        let mut id: usize = 0;
        while id < size {
            workers.push(Worker::spawn_pooled(id, Arc::clone(&queue)));
            id += 1;
        }
        ThreadPool { workers, queue }
    }

    /// Enqueues an already panic-guarded closure, returning `SendError` on zero-worker pools.
    ///
    /// # Arguments
    ///
    /// - `F` - Guarded closure implementing `RecoverableFunction`.
    ///
    /// # Returns
    ///
    /// - `Result<(), SendError<Box<dyn RecoverableFunction>>>` - Result of the job submission.
    #[inline(always)]
    fn submit_guarded<F>(&self, job: F) -> Result<(), SendError<Box<dyn RecoverableFunction>>>
    where
        F: RecoverableFunction,
    {
        let queue: &Arc<SharedQueue> = self.get_queue();
        if queue.is_zero_workers() {
            return Err(SendError(Box::new(job)));
        }
        queue.enqueue(InlineTask::new_guarded(job));
        Ok(())
    }

    /// Executes a synchronous job in the thread pool.
    ///
    /// # Arguments
    ///
    /// - `F` - The synchronous function to execute.
    ///
    /// # Returns
    ///
    /// - `Result<(), SendError<Box<dyn RecoverableFunction>>>` - Result of the job submission.
    #[inline(always)]
    pub fn execute<F>(&self, job: F) -> Result<(), SendError<Box<dyn RecoverableFunction>>>
    where
        F: RecoverableFunction,
    {
        let queue: &Arc<SharedQueue> = self.get_queue();
        if queue.is_zero_workers() {
            return Err(SendError(Box::new(job)));
        }
        queue.enqueue_raw(job);
        Ok(())
    }

    /// Returns the number of worker threads configured in this pool.
    ///
    /// # Returns
    ///
    /// - `usize` - Configured worker thread count.
    #[inline(always)]
    pub fn worker_count(&self) -> usize {
        self.get_queue().worker_count()
    }

    /// Returns the approximate number of queued pending tasks across all workers.
    ///
    /// # Returns
    ///
    /// - `usize` - Approximate pending task count.
    #[inline(always)]
    pub fn pending_count(&self) -> usize {
        self.get_queue().pending_count()
    }

    /// Enqueues an iterator of synchronous jobs distributed across worker slots and returns the count submitted.
    ///
    /// # Arguments
    ///
    /// - `I` - Iterator yielding synchronous jobs implementing `RecoverableFunction`.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of jobs accepted (`0` when the pool has zero workers).
    #[inline]
    pub fn execute_batch<I, F>(&self, jobs: I) -> usize
    where
        I: IntoIterator<Item = F>,
        F: RecoverableFunction,
    {
        let queue: &Arc<SharedQueue> = self.get_queue();
        if queue.is_zero_workers() {
            return 0;
        }
        queue.enqueue_batch_iter(jobs)
    }

    /// Creates a reusable [`ProducerBatch`] amortizing one ring publish per worker chunk.
    ///
    /// # Returns
    ///
    /// - `ProducerBatch<'_, F>` - Scoped batched submitter flushing automatically on drop.
    #[inline]
    pub fn producer_batch<F>(&self) -> ProducerBatch<'_, F>
    where
        F: RecoverableFunction,
    {
        ProducerBatch::new(self.get_queue(), PRODUCER_BATCH_DEFAULT_CHUNK)
    }

    /// Creates a reusable [`ProducerBatch`] with an explicit per-worker chunk size.
    ///
    /// # Arguments
    ///
    /// - `usize` - Maximum jobs buffered per worker before automatic ring flush (clamped to `>= 1`).
    ///
    /// # Returns
    ///
    /// - `ProducerBatch<'_, F>` - Scoped batched submitter flushing automatically on drop.
    #[inline]
    pub fn producer_batch_with_chunk_size<F>(&self, chunk_size: usize) -> ProducerBatch<'_, F>
    where
        F: RecoverableFunction,
    {
        ProducerBatch::new(self.get_queue(), chunk_size)
    }

    /// Generates and submits `count` homogeneous synchronous jobs directly into per-worker chunks
    /// without iterator allocation or per-job atomic synchronization.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of jobs to generate and submit.
    /// - `G` - Index-to-closure generator invoked sequentially for `0..count`.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of jobs accepted (`0` when `count == 0` or the pool has zero workers).
    #[inline]
    pub fn submit_many<F, G>(&self, count: usize, make_job: G) -> usize
    where
        F: RecoverableFunction,
        G: FnMut(usize) -> F,
    {
        let queue: &Arc<SharedQueue> = self.get_queue();
        if queue.is_zero_workers() {
            return 0;
        }
        queue.enqueue_many(count, make_job)
    }

    /// Executes `job(idx)` for every `idx` in `0..count` across worker threads with zero per-job allocation.
    ///
    /// Splits `0..count` into balanced contiguous index ranges packed inline into one task per active worker,
    /// isolating panics per index while eliminating chunk heap allocations entirely.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of indexed invocations (`0..count`).
    /// - `F` - Cloneable static callback executed for every index in `0..count`.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of indexed invocations accepted (`0` when `count == 0` or zero workers).
    #[inline]
    pub fn submit_many_static<F>(&self, count: usize, job: F) -> usize
    where
        F: Fn(usize) + Send + Sync + Clone + 'static,
    {
        let queue: &Arc<SharedQueue> = self.get_queue();
        if queue.is_zero_workers() {
            return 0;
        }
        queue.enqueue_many_static(count, job)
    }

    /// Executes a synchronous job with error handling in the thread pool.
    ///
    /// # Arguments
    ///
    /// - `F` - The synchronous function to execute.
    /// - `E` - The error handler function.
    ///
    /// # Returns
    ///
    /// - `Result<(), SendError<Box<dyn RecoverableFunction>>>` - Result of the job submission.
    #[inline(always)]
    pub fn execute_with_catch<F, E>(
        &self,
        job: F,
        handle_error: E,
    ) -> Result<(), SendError<Box<dyn RecoverableFunction>>>
    where
        F: RecoverableFunction,
        E: ErrorHandlerFunction,
    {
        self.submit_guarded(move || {
            let _: Result<(), Box<dyn Any + Send>> =
                RecoverableSpawn::recoverable_spawn_catch(job, handle_error);
        })
    }

    /// Executes a synchronous job with error handling and finalization in the thread pool.
    ///
    /// # Arguments
    ///
    /// - `F` - The synchronous function to execute.
    /// - `E` - The error handler function.
    /// - `L` - The finally handler function.
    ///
    /// # Returns
    ///
    /// - `Result<(), SendError<Box<dyn RecoverableFunction>>>` - Result of the job submission.
    #[inline(always)]
    pub fn execute_with_catch_finally<F, E, L>(
        &self,
        job: F,
        handle_error: E,
        finally: L,
    ) -> Result<(), SendError<Box<dyn RecoverableFunction>>>
    where
        F: RecoverableFunction,
        E: ErrorHandlerFunction,
        L: RecoverableFunction,
    {
        self.submit_guarded(move || {
            let _: Result<(), Box<dyn Any + Send>> =
                RecoverableSpawn::recoverable_spawn_catch_finally(job, handle_error, finally);
        })
    }

    /// Executes an async job in the thread pool.
    ///
    /// # Arguments
    ///
    /// - `F` - The async function to execute.
    ///
    /// # Returns
    ///
    /// - `Result<(), SendError<Box<dyn RecoverableFunction>>>` - Result of the job submission.
    #[inline(always)]
    pub fn async_execute<F>(&self, job: F) -> Result<(), SendError<Box<dyn RecoverableFunction>>>
    where
        F: AsyncRecoverableFunction,
    {
        self.submit_guarded(move || {
            block_on_worker_runtime(AsyncRecoverableSpawn::async_run_function(job));
        })
    }

    /// Executes an async job with error handling in the thread pool.
    ///
    /// # Arguments
    ///
    /// - `F` - The async function to execute.
    /// - `E` - The async error handler function.
    ///
    /// # Returns
    ///
    /// - `Result<(), SendError<Box<dyn RecoverableFunction>>>` - Result of the job submission.
    #[inline(always)]
    pub fn async_execute_with_catch<F, E>(
        &self,
        job: F,
        handle_error: E,
    ) -> Result<(), SendError<Box<dyn RecoverableFunction>>>
    where
        F: AsyncRecoverableFunction,
        E: AsyncErrorHandlerFunction,
    {
        self.submit_guarded(move || {
            block_on_worker_runtime(AsyncRecoverableSpawn::async_recoverable_spawn_catch(
                job,
                handle_error,
            ));
        })
    }

    /// Executes an async job with error handling and finalization in the thread pool.
    ///
    /// # Arguments
    ///
    /// - `F` - The async function to execute.
    /// - `E` - The async error handler function.
    /// - `L` - The async finally handler function.
    ///
    /// # Returns
    ///
    /// - `Result<(), SendError<Box<dyn RecoverableFunction>>>` - Result of the job submission.
    #[inline(always)]
    pub fn async_execute_with_catch_finally<F, E, L>(
        &self,
        job: F,
        handle_error: E,
        finally: L,
    ) -> Result<(), SendError<Box<dyn RecoverableFunction>>>
    where
        F: AsyncRecoverableFunction,
        E: AsyncErrorHandlerFunction,
        L: AsyncRecoverableFunction,
    {
        self.submit_guarded(move || {
            block_on_worker_runtime(
                AsyncRecoverableSpawn::async_recoverable_spawn_catch_finally(
                    job,
                    handle_error,
                    finally,
                ),
            );
        })
    }
}

#[cfg(test)]
#[path = "../../tests/worker_slot_close/mod.rs"]
mod tests;
