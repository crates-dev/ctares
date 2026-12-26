/// Stripe API version this crate is written against.
///
/// The value is sent as the `Stripe-Version` request header and is
/// echoed back in every webhook payload.
pub const STRIPE_API_VERSION: &str = "2026-08-26.dahlia";

/// Base URL of the Stripe REST API.
pub const STRIPE_API_BASE_URL: &str = "https://api.stripe.com";

/// Stripe's `type` discriminator for a successful charge.
pub const CHARGE_TYPE_CHARGE: &str = "charge";

/// Literal prefix shared by Stripe's legacy object identifiers.
pub const ID_PREFIX: &str = "id_";

/// Stripe's `object` discriminator shared by every Stripe object.
pub const OBJECT_DISCRIMINATOR: &str = "object";

/// Default tolerance, in seconds, when validating a webhook timestamp.
pub const DEFAULT_WEBHOOK_TOLERANCE_SECONDS: i64 = 300;

/// Stripe error code for a declined card, which is a settled answer.
pub const STRIPE_ERROR_CARD_DECLINED: &str = "card_declined";

/// Form parameter carrying a non-sensitive card's last four digits.
pub const FORM_CARD_LAST4: &str = "card[last4]";

/// Form parameter carrying a non-sensitive card's expiry month.
pub const FORM_CARD_EXP_MONTH: &str = "card[exp_month]";

/// Form parameter carrying a non-sensitive card's expiry year.
pub const FORM_CARD_EXP_YEAR: &str = "card[exp_year]";

/// Divisor converting a major-unit amount into minor units.
///
/// Two-decimal currencies such as USD use 100 minor units per major
/// unit; zero-decimal currencies such as JPY use 1.
pub(crate) const MINOR_UNITS_DIVISOR: u32 = 100;

/// Number of decimal places a two-decimal currency stores.
pub(crate) const DEFAULT_CURRENCY_EXPONENT: u32 = 2;

/// Number of decimal places a zero-decimal currency stores.
pub(crate) const ZERO_DECIMAL_EXPONENT: u32 = 0;

/// Stripe error code for a request rejected by the rate limiter.
pub(crate) const STRIPE_ERROR_RATE_LIMIT: &str = "rate_limit";

/// Stripe error code for a request that never reached the API.
pub(crate) const STRIPE_ERROR_API_CONNECTION: &str = "api_connection_error";

/// Stripe error code for a lock the account is still holding.
pub(crate) const STRIPE_ERROR_LOCK_TIMEOUT: &str = "lock_timeout";

/// Byte separating two `key=value` pairs in an encoded form body.
pub(crate) const FORM_PAIR_BYTE: u8 = b'&';

/// Byte separating a form key and its value.
pub(crate) const FORM_KEY_VALUE_BYTE: u8 = b'=';

/// Prefix of the bracketed key carrying Stripe metadata entries.
pub(crate) const METADATA_PREFIX: &str = "metadata";

/// Prefix of the bracketed key carrying Stripe `expand` entries.
pub(crate) const EXPAND_PREFIX: &str = "expand";

/// Open bracket used in Stripe's bracketed parameter names.
pub(crate) const FORM_OPEN_BRACKET: char = '[';

/// Close bracket used in Stripe's bracketed parameter names.
pub(crate) const FORM_CLOSE_BRACKET: char = ']';

/// Form parameter carrying a PaymentIntent or Refund amount.
pub(crate) const FORM_AMOUNT: &str = "amount";

/// Form parameter carrying an ISO 4217 currency code.
pub(crate) const FORM_CURRENCY: &str = "currency";

/// Form parameter carrying a Stripe customer identifier.
pub(crate) const FORM_CUSTOMER: &str = "customer";

/// Form parameter carrying a Stripe charge identifier.
pub(crate) const FORM_CHARGE: &str = "charge";

/// Form parameter carrying a refund's reason.
pub(crate) const FORM_REASON: &str = "reason";

/// Form parameter naming the PaymentIntent being confirmed.
pub(crate) const FORM_PAYMENT_INTENT: &str = "payment_intent";

/// Form parameter naming the payment method used to confirm.
pub(crate) const FORM_PAYMENT_METHOD: &str = "payment_method";

/// Form parameter requesting immediate confirmation.
pub(crate) const FORM_CONFIRM: &str = "confirm";

/// Form parameter carrying the browser return URL after 3-D Secure.
pub(crate) const FORM_RETURN_URL: &str = "return_url";

/// Form parameter carrying a customer's email address.
pub(crate) const FORM_EMAIL: &str = "email";

/// Form parameter carrying a customer's internal description.
pub(crate) const FORM_DESCRIPTION: &str = "description";

/// Wire value Stripe reads as boolean true in a form body.
pub(crate) const TRUE_LITERAL: &str = "true";

/// Longest metadata key Stripe accepts.
pub(crate) const METADATA_KEY_MAX_CHARS: usize = 40;

/// Longest metadata value Stripe accepts.
pub(crate) const METADATA_VALUE_MAX_CHARS: usize = 500;

/// Diagnostic for a metadata key outside Stripe's documented limit.
pub(crate) const METADATA_KEY_LIMIT_MESSAGE: &str = "metadata key must be 1 to 40 characters";

/// Diagnostic for a metadata value outside Stripe's documented limit.
pub(crate) const METADATA_VALUE_LIMIT_MESSAGE: &str =
    "metadata value must be at most 500 characters";

/// Byte of the hyphen form encoding passes through unescaped.
pub(crate) const UNRESERVED_DASH: u8 = b'-';

/// Byte of the underscore form encoding passes through unescaped.
pub(crate) const UNRESERVED_UNDERSCORE: u8 = b'_';

/// Byte of the dot form encoding passes through unescaped.
pub(crate) const UNRESERVED_DOT: u8 = b'.';

/// Byte of the tilde form encoding passes through unescaped.
pub(crate) const UNRESERVED_TILDE: u8 = b'~';

/// The byte a space encodes to in a form body.
pub(crate) const SPACE: u8 = b' ';

/// Byte of the plus sign a space becomes in a form body.
pub(crate) const PLUS_BYTE: u8 = b'+';

/// ASCII byte introducing a percent-encoded hex escape.
pub(crate) const PERCENT_BYTE: u8 = b'%';

/// ASCII minus sign byte for negative integer formatting.
pub(crate) const ASCII_MINUS_BYTE: u8 = b'-';

/// ASCII zero digit byte for integer formatting.
pub(crate) const ASCII_ZERO_BYTE: u8 = b'0';

/// Uppercase hexadecimal alphabet for RFC 3986 percent-encoding.
pub(crate) const HEX_UPPER: [u8; 16] = *b"0123456789ABCDEF";

/// Precomputed two-byte uppercase hexadecimal pairs for all 256 byte values.
pub(crate) const HEX_UPPER_PAIRS: [[u8; 2]; 256] = {
    let mut table: [[u8; 2]; 256] = [[0u8; 2]; 256];
    let mut b: usize = 0;
    while b < 256 {
        table[b] = [HEX_UPPER[b >> 4], HEX_UPPER[b & 0x0F]];
        b += 1;
    }
    table
};

/// Inline field capacity of [`FormParams`] before spilling to heap storage.
pub(crate) const FORM_INLINE_CAP: usize = 8;

/// Maximum input byte length percent-encoded in a single pass on the stack (`170 * 3 <= 512`).
pub(crate) const STACK_PERCENT_ENCODE_LIMIT: usize = 170;

/// Stack scratch buffer size for single-pass `FormField::percent_encode`.
pub(crate) const STACK_PERCENT_ENCODE_BUF: usize = 512;

/// Stack scratch buffer size for single-pass `FormParams::encode`.
pub(crate) const STACK_FORM_ENCODE_BUF: usize = 512;

/// Maximum field count sorted on the stack inside `FormParams::encode`.
pub(crate) const STACK_SORT_LIMIT: usize = 16;

/// Fast 256-entry lookup table marking RFC 3986 unreserved bytes.
pub(crate) const UNRESERVED_LUT: [bool; 256] = {
    let mut table: [bool; 256] = [false; 256];
    let mut b: usize = 0;
    while b < 256 {
        let byte: u8 = b as u8;
        table[b] = byte.is_ascii_alphanumeric()
            || byte == UNRESERVED_DASH
            || byte == UNRESERVED_UNDERSCORE
            || byte == UNRESERVED_DOT
            || byte == UNRESERVED_TILDE;
        b += 1;
    }
    table
};

/// High-nibble bitmask table for SIMD form-unreserved + space classification (`hi = byte >> 4`).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const FORM_NIBBLE_HI: [u8; 16] = [
    0x00, 0x00, 0x01, 0x02, 0x04, 0x08, 0x04, 0x10, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

/// Low-nibble bitmask table paired with [`FORM_NIBBLE_HI`] (`lo = byte & 0x0F`).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const FORM_NIBBLE_LO: [u8; 16] = [
    0x1B, 0x1E, 0x1E, 0x1E, 0x1E, 0x1E, 0x1E, 0x1E, 0x1E, 0x1E, 0x1C, 0x04, 0x04, 0x05, 0x15, 0x0C,
];

/// Single-lookup form-encoding table: unreserved -> self, `' '` -> `'+'`, escaped -> `0`.
pub(crate) const FORM_ENCODE_LUT: [u8; 256] = {
    let mut table: [u8; 256] = [0u8; 256];
    let mut b: usize = 0;
    while b < 256 {
        if UNRESERVED_LUT[b] {
            table[b] = b as u8;
        } else if b as u8 == SPACE {
            table[b] = PLUS_BYTE;
        }
        b += 1;
    }
    table
};

/// Space-prefixed ISO 4217 display suffix for USD.
pub(crate) const SPACED_CODE_USD: &[u8; 4] = b" USD";

/// Space-prefixed ISO 4217 display suffix for EUR.
pub(crate) const SPACED_CODE_EUR: &[u8; 4] = b" EUR";

/// Space-prefixed ISO 4217 display suffix for GBP.
pub(crate) const SPACED_CODE_GBP: &[u8; 4] = b" GBP";

/// Space-prefixed ISO 4217 display suffix for JPY.
pub(crate) const SPACED_CODE_JPY: &[u8; 4] = b" JPY";

/// Space-prefixed ISO 4217 display suffix for CHF.
pub(crate) const SPACED_CODE_CHF: &[u8; 4] = b" CHF";

/// Uppercase ASCII mask clearing bit `0x20` for letter normalization.
pub(crate) const ASCII_UPPER_MASK: u8 = !0x20;

/// Packed 3-byte little-endian currency code for USD.
pub(crate) const CURRENCY_USD_U32: u32 =
    (b'U' as u32) | ((b'S' as u32) << 8) | ((b'D' as u32) << 16);

/// Packed 3-byte little-endian currency code for EUR.
pub(crate) const CURRENCY_EUR_U32: u32 =
    (b'E' as u32) | ((b'U' as u32) << 8) | ((b'R' as u32) << 16);

/// Packed 3-byte little-endian currency code for GBP.
pub(crate) const CURRENCY_GBP_U32: u32 =
    (b'G' as u32) | ((b'B' as u32) << 8) | ((b'P' as u32) << 16);

/// Packed 3-byte little-endian currency code for JPY.
pub(crate) const CURRENCY_JPY_U32: u32 =
    (b'J' as u32) | ((b'P' as u32) << 8) | ((b'Y' as u32) << 16);

/// Packed 3-byte little-endian currency code for CHF.
pub(crate) const CURRENCY_CHF_U32: u32 =
    (b'C' as u32) | ((b'H' as u32) << 8) | ((b'F' as u32) << 16);

/// Precomputed two-digit ASCII lookup table for `00..=99`.
pub(crate) const DIGIT_PAIRS: &[u8; 200] = b"\
0001020304050607080910111213141516171819\
2021222324252627282930313233343536373839\
4041424344454647484950515253545556575859\
6061626364656667686970717273747576777879\
8081828384858687888990919293949596979899";

/// High-bit mask used to detect non-ASCII UTF-8 bytes.
pub(crate) const ASCII_HIGH_BIT: u8 = 0x80;

/// Underscore byte separating Stripe ID prefixes from bodies.
pub(crate) const UNDERSCORE_BYTE: u8 = b'_';
