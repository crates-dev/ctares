use super::*;

/// Inherent implementation of [`Currency`].
impl Currency {
    /// Return the ISO 4217 alphabetic code Stripe expects.
    ///
    /// # Returns
    ///
    /// - `&'static str` - the three-letter uppercase currency code.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub const fn code(&self) -> &'static str {
        match self {
            Currency::Usd => "USD",
            Currency::Eur => "EUR",
            Currency::Gbp => "GBP",
            Currency::Jpy => "JPY",
            Currency::Chf => "CHF",
        }
    }

    /// Returns the 4-byte space-prefixed ISO 4217 suffix (`" USD"`, etc.) for fast display formatting.
    ///
    /// # Returns
    ///
    /// - `&'static [u8; 4]` - Four-byte ASCII display suffix.
    #[inline(always)]
    pub(crate) const fn spaced_code(&self) -> &'static [u8; 4] {
        match self {
            Currency::Usd => SPACED_CODE_USD,
            Currency::Eur => SPACED_CODE_EUR,
            Currency::Gbp => SPACED_CODE_GBP,
            Currency::Jpy => SPACED_CODE_JPY,
            Currency::Chf => SPACED_CODE_CHF,
        }
    }

    /// Return the number of decimal places this currency stores.
    ///
    /// Stripe's zero-decimal currencies such as JPY report amounts in
    /// the major denomination rather than in minor units, so the
    /// exponent is the single source of truth for the conversion.
    ///
    /// # Returns
    ///
    /// - `u32` - the exponent Stripe uses when serializing amounts.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub const fn exponent(&self) -> u32 {
        match self {
            Currency::Usd | Currency::Eur | Currency::Gbp | Currency::Chf => {
                DEFAULT_CURRENCY_EXPONENT
            }
            Currency::Jpy => ZERO_DECIMAL_EXPONENT,
        }
    }

    /// Return the divisor converting a major amount to minor units.
    ///
    /// # Returns
    ///
    /// - `u32` - `100` for two-decimal currencies and `1` for JPY.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub const fn minor_units_divisor(&self) -> u32 {
        match self {
            Currency::Usd | Currency::Eur | Currency::Gbp | Currency::Chf => MINOR_UNITS_DIVISOR,
            Currency::Jpy => 1,
        }
    }
}

/// Formatting / debug-printing for [`Currency`].
impl Display for Currency {
    /// Render the ISO 4217 code.
    ///
    /// # Arguments
    ///
    /// - `&mut Formatter<'_>` - the formatter to write the value into.
    ///
    /// # Returns
    ///
    /// A `Formatter` writing the uppercase currency code.
    #[cfg_attr(not(debug_assertions), inline(always))]
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.code())
    }
}

/// Implements [`FromStr`] for [`Currency`].
impl FromStr for Currency {
    type Err = StripeParseError;

    /// Parse an ISO 4217 code, case-insensitively.
    ///
    /// # Arguments
    ///
    /// - `&str` - the currency code to parse.
    ///
    /// # Returns
    ///
    /// - `Result<Self, Self::Err>` - the parsed currency, or the
    ///   reason the code was not recognised.
    #[cfg_attr(not(debug_assertions), inline(always))]
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let bytes: &[u8] = text.as_bytes();
        if bytes.len() == 3 {
            let packed: u32 = ((bytes[0] & ASCII_UPPER_MASK) as u32)
                | (((bytes[1] & ASCII_UPPER_MASK) as u32) << 8)
                | (((bytes[2] & ASCII_UPPER_MASK) as u32) << 16);
            match packed {
                CURRENCY_USD_U32 => return Ok(Currency::Usd),
                CURRENCY_EUR_U32 => return Ok(Currency::Eur),
                CURRENCY_GBP_U32 => return Ok(Currency::Gbp),
                CURRENCY_JPY_U32 => return Ok(Currency::Jpy),
                CURRENCY_CHF_U32 => return Ok(Currency::Chf),
                _ => {}
            }
        }
        Err(StripeParseError::UnknownCurrency(text.to_ascii_uppercase()))
    }
}

/// Inherent implementation of [`Money`].
impl Money {
    /// Build a zero amount in the given currency.
    ///
    /// # Arguments
    ///
    /// - `Currency` - the currency of the zero amount.
    ///
    /// # Returns
    ///
    /// - `Self` - a zero-valued amount.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub const fn zero(currency: Currency) -> Self {
        Self {
            amount: 0,
            currency,
        }
    }

    /// Build an amount directly from a minor-unit value.
    ///
    /// This is the constructor that matches the wire format: Stripe
    /// sends and accepts `amount` in the smallest denomination.
    ///
    /// # Arguments
    ///
    /// - `i64` - the amount in the currency's smallest denomination.
    /// - `Currency` - the currency the amount is denominated in.
    ///
    /// # Returns
    ///
    /// - `Self` - the amount, unchanged.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub const fn from_minor(amount: i64, currency: Currency) -> Self {
        Self { amount, currency }
    }

    /// Build an amount from a major-unit value.
    ///
    /// `1_099` USD becomes `109_900` minor units; `1_099` JPY stays
    /// `1_099` because JPY has no minor unit.
    ///
    /// # Arguments
    ///
    /// - `i64` - the amount in major units.
    /// - `Currency` - the currency the amount is denominated in.
    ///
    /// # Returns
    ///
    /// - `Self` - the amount converted into minor units.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub const fn from_major(amount: i64, currency: Currency) -> Self {
        let scale: i64 = currency.minor_units_divisor() as i64;
        Self {
            amount: amount * scale,
            currency,
        }
    }

    /// Return the ISO 4217 code Stripe expects for this amount.
    ///
    /// # Returns
    ///
    /// - `&'static str` - the three-letter uppercase currency code.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn currency_code(&self) -> &'static str {
        self.get_currency().code()
    }

    /// Return the amount converted back to major units.
    ///
    /// # Returns
    ///
    /// - `Decimal` - the minor-unit count rescaled by the currency's
    ///   exponent, so `200` USD reads back as `2.00`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn to_major(&self) -> Decimal {
        Decimal::new(self.get_amount(), self.get_currency().exponent())
    }

    /// Return the same minor-unit count labelled with another currency.
    ///
    /// Stripe never converts between currencies; this only rewrites the
    /// label and exists for presentation code, not for sending a charge.
    ///
    /// # Arguments
    ///
    /// - `Currency` - the currency to relabel the amount with.
    ///
    /// # Returns
    ///
    /// - `Self` - the same minor-unit count under a new currency.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn with_currency(&self, currency: Currency) -> Self {
        Self {
            amount: self.get_amount(),
            currency,
        }
    }

    /// Return whether the amount is negative, which Stripe rejects.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the amount is below zero.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn is_negative(&self) -> bool {
        self.get_amount() < 0
    }

    /// Return the amount with any leading minus sign removed.
    ///
    /// # Returns
    ///
    /// - `Self` - the absolute value of the amount.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn abs(&self) -> Self {
        Self {
            amount: self.get_amount().abs(),
            currency: self.get_currency(),
        }
    }

    /// Return this amount plus another of the same currency.
    ///
    /// # Arguments
    ///
    /// - `Self` - the amount to add.
    ///
    /// # Returns
    ///
    /// - `Result<Self, StripeParseError>` - the sum, or an error when
    ///   the currencies differ or the addition overflows `i64`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub fn checked_add(&self, other: Self) -> Result<Self, StripeParseError> {
        if self.get_currency() != other.get_currency() {
            return Err(StripeParseError::CurrencyMismatch {
                left: self.get_currency(),
                right: other.get_currency(),
            });
        }
        let sum: i64 = self
            .get_amount()
            .checked_add(other.get_amount())
            .ok_or(StripeParseError::AmountOverflow)?;
        Ok(Self {
            amount: sum,
            currency: self.get_currency(),
        })
    }
}

/// Formatting / debug-printing for [`Money`].
impl Display for Money {
    /// Render the amount as a decimal in major units.
    ///
    /// # Arguments
    ///
    /// - `&mut Formatter<'_>` - the formatter to write the value into.
    ///
    /// # Returns
    ///
    /// A `Formatter` writing the decimal amount and its currency code.
    #[cfg_attr(not(debug_assertions), inline(always))]
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let amount: i64 = self.get_amount();
        let currency: Currency = self.get_currency();
        let mut buf: [MaybeUninit<u8>; 32] = [MaybeUninit::uninit(); 32];
        let base: *mut u8 = buf.as_mut_ptr().cast::<u8>();
        let mut pos: usize = 28;
        // SAFETY: All writes stay strictly within `0..32`, and `pos..32` is valid ASCII.
        let text: &str = unsafe {
            copy_nonoverlapping(currency.spaced_code().as_ptr(), base.add(pos), 4);
            let negative: bool = amount < 0;
            let abs: u64 = amount.unsigned_abs();
            let mut major: u64 = if currency.exponent() == DEFAULT_CURRENCY_EXPONENT {
                let minor: usize = (abs % 100) as usize * 2;
                pos -= 3;
                *base.add(pos) = UNRESERVED_DOT;
                copy_nonoverlapping(DIGIT_PAIRS.as_ptr().add(minor), base.add(pos + 1), 2);
                abs / 100
            } else {
                abs
            };
            if major < 10_000 {
                let mut m32: u32 = major as u32;
                if m32 >= 100 {
                    let rem: usize = (m32 % 100) as usize * 2;
                    m32 /= 100;
                    pos -= 2;
                    copy_nonoverlapping(DIGIT_PAIRS.as_ptr().add(rem), base.add(pos), 2);
                }
                if m32 >= 10 {
                    let rem: usize = (m32 as usize) * 2;
                    pos -= 2;
                    copy_nonoverlapping(DIGIT_PAIRS.as_ptr().add(rem), base.add(pos), 2);
                } else {
                    pos -= 1;
                    *base.add(pos) = ASCII_ZERO_BYTE + m32 as u8;
                }
            } else {
                while major >= 100 {
                    let rem: usize = (major % 100) as usize * 2;
                    major /= 100;
                    pos -= 2;
                    copy_nonoverlapping(DIGIT_PAIRS.as_ptr().add(rem), base.add(pos), 2);
                }
                if major >= 10 {
                    let rem: usize = (major as usize) * 2;
                    pos -= 2;
                    copy_nonoverlapping(DIGIT_PAIRS.as_ptr().add(rem), base.add(pos), 2);
                } else {
                    pos -= 1;
                    *base.add(pos) = ASCII_ZERO_BYTE + major as u8;
                }
            }
            if negative {
                pos -= 1;
                *base.add(pos) = ASCII_MINUS_BYTE;
            }
            str::from_utf8_unchecked(slice::from_raw_parts(base.add(pos), 32 - pos))
        };
        formatter.write_str(text)
    }
}
