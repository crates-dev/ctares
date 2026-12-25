use super::*;

/// Cache-line-isolated atomic receiver counter eliminating mutex contention on `receiver_count` and empty `send`.
#[repr(align(128))]
#[derive(Debug)]
pub(crate) struct ReceiverCounter {
    /// Current number of live [`BroadcastReceiver`] instances subscribed to the channel.
    pub(crate) count: AtomicUsize,
}

/// Represents a broadcast mechanism for sending messages to multiple receivers.
///
/// This struct encapsulates the core components required for broadcasting,
/// including the capacity of the broadcast channel, the sender responsible
/// for dispatching messages, and a cache-line-aligned atomic receiver counter.
#[derive(Clone, Debug)]
pub struct Broadcast<T: BroadcastTrait> {
    /// Underlying Tokio broadcast sender.
    pub(super) sender: Sender<T>,
    /// Lock-free cache-line-aligned active receiver count.
    pub(super) receiver_count: Arc<ReceiverCounter>,
}

/// Tracked broadcast channel receiver that keeps its channel's atomic receiver count synchronized on drop.
#[derive(Debug)]
pub struct BroadcastReceiver<T: BroadcastTrait> {
    /// Underlying Tokio broadcast receiver.
    pub(super) receiver: Receiver<T>,
    /// Shared cache-line-aligned active receiver count decremented on drop.
    pub(super) receiver_count: Arc<ReceiverCounter>,
}
