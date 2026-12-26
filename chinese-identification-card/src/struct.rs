use super::*;

/// Represents a Chinese ID card number and provides validation functionality.
///
/// This structure encapsulates the logic for validating Chinese ID card numbers
/// according to the official standards.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct ChineseIdCard;

/// Parsed demographic metadata extracted from a valid 18-digit Chinese ID card number.
///
/// Bit-packed into a [`NonZeroU64`] (`region_code: u32` in bits `0..32`, `birth_year: u16` in
/// bits `32..48`, `birth_month: u8` in bits `48..56`, `birth_day: u7` in bits `56..63`, and
/// `is_male: bool` in bit `63`) so `Option<ChineseIdInfo>` matches `u64` layout (`None == 0`)
/// and supports branchless 4-way SIMD stores.
#[repr(transparent)]
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub struct ChineseIdInfo {
    /// Non-zero packed bit representation of all demographic fields.
    pub(crate) packed: NonZeroU64,
}
