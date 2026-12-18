/// Encoded byte value representing `true`.
pub(crate) const BOOL_TRUE: u8 = 1;

/// Encoded byte value representing `false`.
pub(crate) const BOOL_FALSE: u8 = 0;

/// Bit shift increment per LEB128 byte payload.
pub(crate) const SHIFT_STEP: u32 = 7;

/// Bitmask selecting the 7 data bits of a LEB128 byte.
pub(crate) const LOW_7_MASK: u8 = 0x7F;

/// Continuation flag bit on non-final LEB128 bytes.
pub(crate) const CONT_BIT: u8 = 0x80;

/// Maximum shift applied to the 10th byte of a `u64` LEB128 integer.
pub(crate) const MAX_SHIFT_U64: u32 = 63;

/// Maximum valid value for the 10th byte of a `u64` LEB128 integer.
pub(crate) const LAST_U64_BYTE: u8 = 1;

/// Shift width used for 16-bit zigzag sign propagation.
pub(crate) const ZIGZAG_SHIFT_16: u32 = 15;

/// Shift width used for 64-bit zigzag sign propagation.
pub(crate) const ZIGZAG_SHIFT_64: u32 = 63;

/// Byte length of a fixed little-endian `u16`.
pub(crate) const LEN_U16: usize = 2;

/// Byte length of a fixed little-endian `u32`.
pub(crate) const LEN_U32: usize = 4;

/// Byte length of a fixed little-endian `u64`.
pub(crate) const LEN_U64: usize = 8;

/// Maximum initial element capacity pre-allocated when decoding a varint-prefixed list or section.
pub(crate) const MAX_INITIAL_CAPACITY: usize = 4_096;

/// Error message when a decoded boolean byte is neither `0` nor `1`.
pub(crate) const ERR_BOOL: &str = "invalid boolean byte";

/// Error message when a decoded delta-varint `u16` sequence overflows.
pub(crate) const ERR_DELTA: &str = "delta-varint sequence overflow";

/// Error message when a decoded varint exceeds `u64` or target integer range.
pub(crate) const ERR_OVERFLOW: &str = "varint value overflows target type";

/// Error message when a decoded sequence or byte length exceeds its bound.
pub(crate) const ERR_LEN_LIMIT: &str = "encoded length exceeds allowed maximum";

/// Error message when a LEB128 varint carries redundant trailing zero bytes.
pub(crate) const ERR_NON_CANONICAL: &str = "non-canonical overlong varint";

/// Error message when a delta-varint `u16` value is not strictly less than `limit`.
pub(crate) const ERR_VALUE_RANGE: &str = "delta-varint value exceeds upper limit";

/// Error message when a `u32` delta-varint list is not strictly ascending.
pub(crate) const ERR_DELTA_ORDER: &str = "delta-varint list is not strictly ascending";
