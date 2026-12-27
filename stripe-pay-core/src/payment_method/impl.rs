use super::*;

/// Inherent implementation of [`CardBrand`].
impl CardBrand {
    /// Return the wire string Stripe uses for this brand.
    ///
    /// # Returns
    ///
    /// - `&'static str` - the brand value in a Stripe response.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CardBrand::Visa => CARD_BRAND_VISA,
            CardBrand::Mastercard => CARD_BRAND_MASTERCARD,
            CardBrand::Amex => CARD_BRAND_AMEX,
            CardBrand::Discover => CARD_BRAND_DISCOVER,
            CardBrand::Jcb => CARD_BRAND_JCB,
            CardBrand::Diners => CARD_BRAND_DINERS,
            CardBrand::Unionpay => CARD_BRAND_UNIONPAY,
            CardBrand::Other => CARD_BRAND_OTHER,
        }
    }
}

/// Formatting / debug-printing for [`CardBrand`].
impl Display for CardBrand {
    /// Render the wire string.
    ///
    /// # Arguments
    ///
    /// - `&mut Formatter<'_>` - the formatter to write the value into.
    ///
    /// # Returns
    ///
    /// A `Formatter` writing the brand as Stripe spells it.
    #[inline]
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Implements [`FromStr`] for [`CardBrand`].
impl FromStr for CardBrand {
    /// The type returned when a brand cannot be parsed.
    type Err = StripeParseError;

    /// Parse a Stripe brand string.
    ///
    /// # Arguments
    ///
    /// - `&str` - the brand string from a Stripe response.
    ///
    /// # Returns
    ///
    /// - `Result<Self, StripeParseError>` - the matching brand, or
    ///   `Other` for a brand this crate does not enumerate.
    #[inline]
    fn from_str(text: &str) -> Result<Self, StripeParseError> {
        let bytes: &[u8] = text.as_bytes();
        let brand: CardBrand = match bytes.len() {
            3 if u32::from_le_bytes([bytes[0], bytes[1], bytes[2], 0]) == CARD_BRAND_JCB_U32 => {
                CardBrand::Jcb
            }
            4 => {
                let w: u32 = u32::from_le(unsafe { read_unaligned(bytes.as_ptr().cast::<u32>()) });
                if w == CARD_BRAND_VISA_U32 {
                    CardBrand::Visa
                } else if w == CARD_BRAND_AMEX_U32 {
                    CardBrand::Amex
                } else {
                    CardBrand::Other
                }
            }
            6 => {
                let ptr: *const u8 = bytes.as_ptr();
                let lo: u32 = u32::from_le(unsafe { read_unaligned(ptr.cast::<u32>()) });
                let hi: u16 = u16::from_le(unsafe { read_unaligned(ptr.add(4).cast::<u16>()) });
                if lo == CARD_BRAND_DINERS_LO_U32 && hi == CARD_BRAND_DINERS_HI_U16 {
                    CardBrand::Diners
                } else {
                    CardBrand::Other
                }
            }
            8 => {
                let w: u64 = u64::from_le(unsafe { read_unaligned(bytes.as_ptr().cast::<u64>()) });
                if w == CARD_BRAND_DISCOVER_U64 {
                    CardBrand::Discover
                } else if w == CARD_BRAND_UNIONPAY_U64 {
                    CardBrand::Unionpay
                } else {
                    CardBrand::Other
                }
            }
            10 => {
                let ptr: *const u8 = bytes.as_ptr();
                let lo: u64 = u64::from_le(unsafe { read_unaligned(ptr.cast::<u64>()) });
                let hi: u16 = u16::from_le(unsafe { read_unaligned(ptr.add(8).cast::<u16>()) });
                if lo == CARD_BRAND_MASTERCARD_LO_U64 && hi == CARD_BRAND_MASTERCARD_HI_U16 {
                    CardBrand::Mastercard
                } else {
                    CardBrand::Other
                }
            }
            _ => CardBrand::Other,
        };
        Ok(brand)
    }
}

/// Inherent implementation of [`CardDetails`].
impl CardDetails {
    /// Build card details from their displayable fields.
    ///
    /// # Arguments
    ///
    /// - `CardBrand` - the card network.
    /// - `String` - the last four digits.
    /// - `i64` - the expiry month.
    /// - `i64` - the expiry year.
    ///
    /// # Returns
    ///
    /// - `Self` - the assembled card details.
    pub const fn new(brand: CardBrand, last4: String, exp_month: i64, exp_year: i64) -> Self {
        Self {
            brand,
            last4,
            exp_month,
            exp_year,
        }
    }

    /// Return whether the last field holds exactly four digits.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the value is four characters long.
    #[inline]
    pub fn has_four_digit_tail(&self) -> bool {
        let tail: &str = self.get_last4();
        let bytes: &[u8] = tail.as_bytes();
        if bytes.len() == CARD_LAST4_CHARS {
            let pair_a: u8 = bytes[0] | bytes[1];
            let pair_b: u8 = bytes[2] | bytes[3];
            if (pair_a | pair_b) < ASCII_HIGH_BIT {
                return true;
            }
        }
        tail.chars().count() == CARD_LAST4_CHARS
    }
}
