/// Compact stack-allocated AST node for the Prettier-compatible standard JSON fast path.
#[derive(Clone, Copy)]
pub(crate) enum FastJsonNode {
    /// Primitive scalar byte slice `(start, end, is_number)` in the source buffer.
    Scalar(u32, u32, bool),
    /// General array child-node slice `(first_item, count, flat_len, flags)` in the item pool (`bit 0 = force_break`, `bit 1 = all_numbers`).
    Array(u16, u16, u32, u8),
    /// Object entry slice `(first_entry, count, flat_len, force_break)` in the entry pool.
    Object(u16, u16, u32, bool),
}
