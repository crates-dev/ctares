use super::*;

/// Cache-line-packed shared ring buffer state powering [`Broadcast`] and [`BroadcastReceiver`].
#[repr(C, align(128))]
pub(crate) struct BroadcastInner<T: BroadcastTrait> {
    /// Current number of live [`BroadcastReceiver`] instances subscribed to the channel.
    pub(crate) rx_count: AtomicUsize,
    /// Inline exclusive spinlock protecting ring writes, cloning reads, subscriptions, and waiter arming.
    pub(crate) lock: AtomicBool,
    /// Closure flag set once all [`Broadcast`] sender handles have been dropped.
    pub(crate) closed: AtomicBool,
    /// Packed `(tail << 1) | waiter_bit` fusing sequence publication and wakeup state.
    pub(crate) tail_waiter: AtomicU64,
    /// Power-of-two ring buffer slot capacity.
    pub(crate) cap: usize,
    /// Bitmask `cap - 1` for branchless ring indexing.
    pub(crate) mask: usize,
    /// Fixed power-of-two circular message storage.
    pub(crate) slots: Box<[UnsafeCell<MaybeUninit<T>>]>,
    /// Number of live [`Broadcast`] sender handles keeping the channel open.
    pub(crate) tx_count: AtomicUsize,
    /// Packed waiter counts (low 32 bits: async waiters, high 32 bits: blocking waiters).
    pub(crate) waiters: AtomicU64,
    /// Async wakeup coordinator for pending [`BroadcastReceiver::recv`] futures.
    pub(crate) notify: Notify,
    /// Inline spinlock protecting `parked_threads`.
    pub(crate) park_lock: AtomicBool,
    /// Registered thread handles awaiting [`BroadcastReceiver::blocking_recv`].
    pub(crate) parked_threads: UnsafeCell<Vec<Thread>>,
}

/// Panic-safe RAII guard releasing an acquired [`AtomicBool`] spinlock on drop.
pub(crate) struct RingLockGuard<'a> {
    /// Target spinlock flag cleared on drop.
    pub(crate) lock: &'a AtomicBool,
}

/// Panic-safe fixed-capacity stack buffer staging values outside the ring lock.
pub(crate) struct StackChunk<T> {
    /// Uninitialized stack storage for up to `SEND_BATCH_CHUNK` values.
    pub(crate) buf: [MaybeUninit<T>; SEND_BATCH_CHUNK],
    /// Number of initialized elements currently held at the start of `buf`.
    pub(crate) len: usize,
}

/// Panic-safe RAII guard decrementing `BroadcastInner::waiters` on completion or cancellation.
pub(crate) struct WaiterGuard<'a> {
    /// Target packed waiter counter atomic.
    pub(crate) waiters: &'a AtomicU64,
    /// Counter increment (`ASYNC_WAITER_INC` or `SYNC_WAITER_INC`) subtracted on drop.
    pub(crate) inc: u64,
}

/// Represents a broadcast mechanism for sending messages to multiple receivers.
///
/// This struct encapsulates the shared bounded sequence ring handle responsible
/// for dispatching messages to all subscribed receivers without OS mutex overhead.
pub struct Broadcast<T: BroadcastTrait> {
    /// Shared cache-line-packed ring buffer state.
    pub(super) inner: Arc<BroadcastInner<T>>,
}

/// Tracked broadcast channel receiver that keeps its channel's atomic receiver count synchronized on drop.
pub struct BroadcastReceiver<T: BroadcastTrait> {
    /// Shared cache-line-packed ring buffer state.
    pub(super) inner: Arc<BroadcastInner<T>>,
    /// Next monotonic sequence index expected by this receiver.
    pub(super) next: u64,
}
