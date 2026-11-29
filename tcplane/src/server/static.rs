use super::*;

thread_local! {
    /// Per-thread scratch buffer used for synchronous non-awaiting initial TCP reads.
    pub(crate) static TCP_INITIAL_READ_BUF: RefCell<[u8; DEFAULT_BUFFER_SIZE]> =
        const { RefCell::new([0u8; DEFAULT_BUFFER_SIZE]) };
}
