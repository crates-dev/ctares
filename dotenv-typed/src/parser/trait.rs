use super::*;

/// Internal sink receiving parsed `.env` key-value byte ranges and variable expansions.
pub(crate) trait DotenvSink {
    /// Returns whether this sink already maintains an active lookup index.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when entries must be eagerly upserted into the lookup table.
    fn is_indexed(&self) -> bool;

    /// Returns mutable access to raw unindexed entries for batched pointer emission.
    ///
    /// # Returns
    ///
    /// - `&mut Vec<EnvEntry>` - Underlying entry vector.
    fn entries_mut(&mut self) -> &mut Vec<EnvEntry>;

    /// Appends a raw parsed key-value byte range without hash-table probing during lazy parsing.
    ///
    /// # Arguments
    ///
    /// - `usize` - Start offset of key bytes.
    /// - `usize` - End offset of key bytes.
    /// - `usize` - Start offset of value bytes.
    /// - `usize` - End offset of value bytes.
    fn push_raw_entry(
        &mut self,
        key_start: usize,
        key_end: usize,
        val_start: usize,
        val_end: usize,
    );

    /// Records that the stack Bloom filter observed a potential duplicate key during lazy parsing.
    fn mark_possible_dups(&mut self);

    /// Returns the current end offset for newly appended expanded values.
    ///
    /// # Returns
    ///
    /// - `usize` - Virtual offset marking the start of the next expanded value.
    fn expanded_pos(&self) -> usize;

    /// Appends a literal string fragment into the expanded-value storage.
    ///
    /// # Arguments
    ///
    /// - `&str` - Literal UTF-8 fragment to append.
    fn push_expanded_str(&mut self, fragment: &str);

    /// Resolves `var_name` and appends its value directly into the expanded-value storage.
    ///
    /// # Arguments
    ///
    /// - `&str` - Referenced environment variable name.
    /// - `bool` - When `true`, treats empty values as unset (for `${VAR:-default}`).
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if a qualifying value was found and appended.
    fn append_var(&mut self, var_name: &str, non_empty_only: bool) -> bool;

    /// Inserts or updates a parsed key-value entry identified by virtual byte offsets.
    ///
    /// # Arguments
    ///
    /// - `usize` - Start offset of key bytes.
    /// - `usize` - End offset of key bytes.
    /// - `usize` - Start offset of value bytes.
    /// - `usize` - End offset of value bytes.
    fn upsert_entry(&mut self, key_start: usize, key_end: usize, val_start: usize, val_end: usize);
}
