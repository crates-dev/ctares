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
    #[cfg_attr(not(debug_assertions), inline(always))]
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
    fn from_str(text: &str) -> Result<Self, StripeParseError> {
        match text {
            CARD_BRAND_VISA => Ok(CardBrand::Visa),
            CARD_BRAND_MASTERCARD => Ok(CardBrand::Mastercard),
            CARD_BRAND_AMEX => Ok(CardBrand::Amex),
            CARD_BRAND_DISCOVER => Ok(CardBrand::Discover),
            CARD_BRAND_JCB => Ok(CardBrand::Jcb),
            CARD_BRAND_DINERS => Ok(CardBrand::Diners),
            CARD_BRAND_UNIONPAY => Ok(CardBrand::Unionpay),
            _ => Ok(CardBrand::Other),
        }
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
    #[cfg_attr(not(debug_assertions), inline(always))]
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
