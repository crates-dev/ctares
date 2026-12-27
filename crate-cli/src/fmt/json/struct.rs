use super::*;

/// Stack-allocated flat arena holding parsed nodes, object entries, and array items for fast JSON formatting.
pub(crate) struct FastJsonArena {
    /// Flat AST node buffer.
    pub(crate) nodes: [FastJsonNode; JSON_FAST_MAX_NODES],
    /// Number of valid nodes in `nodes`.
    pub(crate) node_len: usize,
    /// Flat object entry buffer `(key_start, key_end, value_node_idx)`.
    pub(crate) entries: [(u32, u32, u16); JSON_FAST_MAX_ENTRIES],
    /// Number of valid entries in `entries`.
    pub(crate) entry_len: usize,
    /// Flat array child-node buffer `(node_idx, scalar_start, scalar_end)`.
    pub(crate) items: [(u16, u32, u32); JSON_FAST_MAX_ITEMS],
    /// Number of valid items in `items`.
    pub(crate) item_len: usize,
    /// LIFO recursion scratch stack for object entries avoiding per-frame stack arrays.
    pub(crate) scratch_entries: [(u32, u32, u16); JSON_FAST_MAX_ENTRIES],
    /// Active depth cursor into `scratch_entries`.
    pub(crate) scratch_entry_len: usize,
    /// LIFO recursion scratch stack for array items avoiding per-frame stack arrays.
    pub(crate) scratch_items: [(u16, u32, u32); JSON_FAST_MAX_ITEMS],
    /// Active depth cursor into `scratch_items`.
    pub(crate) scratch_item_len: usize,
}

/// Namespace for Prettier-aligned JSON and JSONC formatting.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct JsonFormatter;
