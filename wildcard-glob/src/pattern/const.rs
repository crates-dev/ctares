/// Maximum number of expanded brace alternation branches permitted per pattern.
pub const MAX_BRACE_BRANCHES: usize = 256;

pub(crate) const PATH_SEP: char = '/';
pub(crate) const PATH_SEP_BYTE: u8 = b'/';
pub(crate) const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
