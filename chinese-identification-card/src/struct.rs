/// Represents a Chinese ID card number and provides validation functionality.
///
/// This structure encapsulates the logic for validating Chinese ID card numbers
/// according to the official standards.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct ChineseIdCard;

/// Parsed demographic metadata extracted from a valid 18-digit Chinese ID card number.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ChineseIdInfo {
    /// Six-digit administrative division code (digits `0..6`).
    pub(crate) region_code: u32,
    /// Four-digit birth year (digits `6..10`).
    pub(crate) birth_year: u16,
    /// Two-digit birth month (`1..=12`, digits `10..12`).
    pub(crate) birth_month: u8,
    /// Two-digit birth day (`1..=31`, digits `12..14`).
    pub(crate) birth_day: u8,
    /// Whether the 17th sequence digit is odd (male).
    pub(crate) is_male: bool,
}
