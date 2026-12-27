use super::*;

thread_local! {
    /// Reusable per-thread flat JSON AST arena eliminating 2 KiB stack zeroing on every fast-path call.
    pub(crate) static FAST_JSON_ARENA: RefCell<FastJsonArena> = const {
        RefCell::new(FastJsonArena {
            nodes: [FastJsonNode::Scalar(0, 0, false); JSON_FAST_MAX_NODES],
            node_len: 0,
            entries: [(0, 0, 0); JSON_FAST_MAX_ENTRIES],
            entry_len: 0,
            items: [(0, 0, 0); JSON_FAST_MAX_ITEMS],
            item_len: 0,
            scratch_entries: [(0, 0, 0); JSON_FAST_MAX_ENTRIES],
            scratch_entry_len: 0,
            scratch_items: [(0, 0, 0); JSON_FAST_MAX_ITEMS],
            scratch_item_len: 0,
        })
    };
}
