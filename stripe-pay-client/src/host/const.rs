/// Name of the JavaScript global Stripe publishes.
pub const STRIPE_GLOBAL: &str = "Stripe";

/// Publish call the payment element mount returns.
pub const ELEMENTS_CREATE: &str = "elements";

/// Diagnostic when a configuration carries no client secret.
pub const MESSAGE_MISSING_CLIENT_SECRET: &str = "payment element needs a client secret";

/// Diagnostic when Stripe.js is not loaded on the page.
pub const MESSAGE_STRIPE_JS_UNAVAILABLE: &str = "Stripe.js is not available on this page";

/// Diagnostic when the page has no element to mount into.
pub const MESSAGE_MISSING_MOUNT_TARGET: &str = "payment element has no mount target";

/// Locale the element uses when the host page does not pick one.
pub const DEFAULT_LOCALE: &str = "en";

/// Static prefix before `clientSecret` value in Stripe.js options JSON.
pub(crate) const OPTIONS_PREFIX: &[u8] = b"{clientSecret:\"";

/// Static separator between `clientSecret` and `locale` values in Stripe.js options JSON.
pub(crate) const OPTIONS_MID: &[u8] = b"\",locale:\"\"";

/// Static suffix closing Stripe.js options JSON.
pub(crate) const OPTIONS_SUFFIX: &[u8] = b"\"\"}";

/// Fused separator, default `"en"` locale, and suffix for Stripe.js options JSON.
pub(crate) const OPTIONS_DEFAULT_TAIL: &[u8] = b"\",locale:\"\"en\"\"}";

/// Combined byte length of the static prefix, separator, and suffix in Stripe.js options JSON.
pub(crate) const OPTIONS_FIXED_LEN: usize =
    OPTIONS_PREFIX.len() + OPTIONS_MID.len() + OPTIONS_SUFFIX.len();

/// Static prefix before `clientSecret` value in strict RFC 8259 options JSON.
pub(crate) const JSON_OPTIONS_PREFIX: &[u8] = b"{\"clientSecret\":\"";

/// Static separator between `clientSecret` and `locale` values in strict RFC 8259 options JSON.
pub(crate) const JSON_OPTIONS_MID: &[u8] = b"\",\"locale\":\"";

/// Static suffix closing strict RFC 8259 options JSON.
pub(crate) const JSON_OPTIONS_SUFFIX: &[u8] = b"\"}";

/// Fused separator, default `"en"` locale, and suffix for strict RFC 8259 options JSON.
pub(crate) const JSON_OPTIONS_DEFAULT_TAIL: &[u8] = b"\",\"locale\":\"en\"}";

/// Combined byte length of the static prefix, separator, and suffix in strict RFC 8259 options JSON.
pub(crate) const JSON_OPTIONS_FIXED_LEN: usize =
    JSON_OPTIONS_PREFIX.len() + JSON_OPTIONS_MID.len() + JSON_OPTIONS_SUFFIX.len();

/// Lowercase hexadecimal digits used for JSON `\u00XX` control-character escapes.
pub(crate) const HEX_DIGITS: &[u8; 16] = b"0123456789abcdef";

/// ASCII printable non-whitespace lower bound for fast mountability checks.
pub(crate) const ASCII_PRINTABLE_MIN: u8 = b' ';

/// ASCII upper bound below non-ASCII UTF-8 bytes.
pub(crate) const ASCII_MAX_BYTE: u8 = 0x80;
