/// Maximum number of expanded brace alternation branches permitted per pattern.
pub const MAX_BRACE_BRANCHES: usize = 256;

pub(crate) const PATH_SEP: char = '/';
pub(crate) const PATH_SEP_BYTE: u8 = b'/';
pub(crate) const BYTE_BACKSLASH: u8 = b'\\';
pub(crate) const BYTE_OPEN_BRACKET: u8 = b'[';
pub(crate) const BYTE_CLOSE_BRACKET: u8 = b']';
pub(crate) const BYTE_OPEN_BRACE: u8 = b'{';
pub(crate) const BYTE_CLOSE_BRACE: u8 = b'}';
pub(crate) const BYTE_COMMA: u8 = b',';
pub(crate) const BYTE_STAR: u8 = b'*';
pub(crate) const BYTE_BANG: u8 = b'!';
pub(crate) const BYTE_CARET: u8 = b'^';
pub(crate) const BYTE_DASH: u8 = b'-';
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const NEON_NIBBLE_LO: u64 = 0x1111_1111_1111_1111;
#[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
#[cfg(not(all(target_arch = "x86_64", target_feature = "sse2")))]
pub(crate) const SWAR_LO: u64 = 0x0101_0101_0101_0101;
#[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
#[cfg(not(all(target_arch = "x86_64", target_feature = "sse2")))]
pub(crate) const SWAR_HI: u64 = 0x8080_8080_8080_8080;
pub(crate) const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
