use super::*;

/// Inherent implementation of [`StripeIdKind`].
impl StripeIdKind {
    /// Return the wire prefix Stripe uses for this resource family.
    ///
    /// # Returns
    ///
    /// - `&'static str` - the two-character prefix, such as `pi` for a
    ///   PaymentIntent.
    pub const fn prefix(&self) -> &'static str {
        match self {
            StripeIdKind::CheckoutSession => "cs",
            StripeIdKind::Charge => "ch",
            StripeIdKind::Customer => "cus",
            StripeIdKind::PaymentIntent => "pi",
            StripeIdKind::PaymentMethod => "pm",
            StripeIdKind::Refund => "re",
            StripeIdKind::Event => "evt",
        }
    }

    /// Return the Stripe `object` name for this resource family.
    ///
    /// # Returns
    ///
    /// - `&'static str` - the value Stripe puts in the `object` field
    ///   of a response body for this family.
    pub const fn object_name(&self) -> &'static str {
        match self {
            StripeIdKind::CheckoutSession => OBJECT_CHECKOUT_SESSION,
            StripeIdKind::Charge => OBJECT_CHARGE,
            StripeIdKind::Customer => OBJECT_CUSTOMER,
            StripeIdKind::PaymentIntent => OBJECT_PAYMENT_INTENT,
            StripeIdKind::PaymentMethod => OBJECT_PAYMENT_METHOD,
            StripeIdKind::Refund => OBJECT_REFUND,
            StripeIdKind::Event => OBJECT_EVENT,
        }
    }

    /// Return whether a wire value carries this family's prefix.
    ///
    /// A Stripe identifier always begins with its type prefix followed
    /// by an underscore, so this rejects a PaymentIntent identifier
    /// whose body happens to start with another family's letters.
    ///
    /// # Arguments
    ///
    /// - `&str` - the wire value to check.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the value starts with this family's
    ///   prefix followed by an underscore.
    #[inline(always)]
    pub fn matches_prefix(&self, value: &str) -> bool {
        let bytes: &[u8] = value.as_bytes();
        let len: usize = bytes.len();
        match self {
            StripeIdKind::PaymentIntent => {
                len >= 3
                    && u32::from_le_bytes([bytes[0], bytes[1], bytes[2], 0])
                        == PREFIX3_PAYMENT_INTENT
            }
            StripeIdKind::PaymentMethod => {
                len >= 3
                    && u32::from_le_bytes([bytes[0], bytes[1], bytes[2], 0])
                        == PREFIX3_PAYMENT_METHOD
            }
            StripeIdKind::Charge => {
                len >= 3 && u32::from_le_bytes([bytes[0], bytes[1], bytes[2], 0]) == PREFIX3_CHARGE
            }
            StripeIdKind::CheckoutSession => {
                len >= 3
                    && u32::from_le_bytes([bytes[0], bytes[1], bytes[2], 0])
                        == PREFIX3_CHECKOUT_SESSION
            }
            StripeIdKind::Refund => {
                len >= 3 && u32::from_le_bytes([bytes[0], bytes[1], bytes[2], 0]) == PREFIX3_REFUND
            }
            StripeIdKind::Customer => {
                len >= 4
                    && unsafe { read_unaligned(bytes.as_ptr().cast::<u32>()) } == PREFIX4_CUSTOMER
            }
            StripeIdKind::Event => {
                len >= 4 && unsafe { read_unaligned(bytes.as_ptr().cast::<u32>()) } == PREFIX4_EVENT
            }
        }
    }
}

/// Inherent implementation of [`StripeId`].
impl StripeId {
    /// Build an identifier from its resource family and wire value.
    ///
    /// This constructor trusts the caller. Use `parse` when the value
    /// comes from an untyped response body and the family must be
    /// derived from the prefix.
    ///
    /// # Arguments
    ///
    /// - `StripeIdKind` - the resource family the identifier addresses.
    /// - `String` - the full wire value, normally starting with the
    ///   family's prefix followed by an underscore.
    ///
    /// # Returns
    ///
    /// - `Self` - the typed identifier.
    #[inline]
    pub const fn new(kind: StripeIdKind, raw: String) -> Self {
        Self { kind, raw }
    }

    /// Derive the resource family from a wire value's prefix.
    ///
    /// Stripe's family prefixes are mutually exclusive, so the first
    /// family whose prefix matches wins. A value carrying no known
    /// prefix is rejected rather than silently defaulting to some
    /// resource, because guessing here would let a charge identifier
    /// be passed to the refund endpoint.
    ///
    /// # Arguments
    ///
    /// - `&str` - the wire value, for example `pi_3Abc...`.
    ///
    /// # Returns
    ///
    /// - `Result<Self, StripeParseError>` - the typed identifier, or an
    ///   error when the value carries no known family prefix.
    #[inline]
    pub fn parse(raw: &str) -> Result<Self, StripeParseError> {
        let bytes: &[u8] = raw.as_bytes();
        let kind: StripeIdKind = if bytes.len() >= 3 {
            let prefix3: u32 = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], 0]);
            match prefix3 {
                PREFIX3_PAYMENT_INTENT => StripeIdKind::PaymentIntent,
                PREFIX3_PAYMENT_METHOD => StripeIdKind::PaymentMethod,
                PREFIX3_CHARGE => StripeIdKind::Charge,
                PREFIX3_CHECKOUT_SESSION => StripeIdKind::CheckoutSession,
                PREFIX3_REFUND => StripeIdKind::Refund,
                PREFIX3_CUSTOMER if bytes.len() >= 4 && bytes[3] == UNDERSCORE_BYTE => {
                    StripeIdKind::Customer
                }
                PREFIX3_EVENT if bytes.len() >= 4 && bytes[3] == UNDERSCORE_BYTE => {
                    StripeIdKind::Event
                }
                _ => return Err(StripeParseError::UnrecognisedId(String::from(raw))),
            }
        } else {
            return Err(StripeParseError::UnrecognisedId(String::from(raw)));
        };
        Ok(Self {
            kind,
            raw: String::from(raw),
        })
    }

    /// Return whether the wire value carries this identifier's prefix.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the stored value still matches its family.
    #[inline]
    pub fn has_valid_prefix(&self) -> bool {
        self.get_kind().matches_prefix(self.get_raw())
    }
}

/// Formatting / debug-printing for [`StripeId`].
impl Display for StripeId {
    /// Render the full wire value.
    ///
    /// # Arguments
    ///
    /// - `&mut Formatter<'_>` - the formatter to write the value into.
    ///
    /// # Returns
    ///
    /// A `Formatter` writing the identifier's raw wire value.
    #[inline]
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.get_raw())
    }
}
