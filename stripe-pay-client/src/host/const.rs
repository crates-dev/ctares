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

/// Client secret key the element needs to render.
pub(crate) const CLIENT_SECRET_FIELD: &str = "clientSecret";

/// Locale the element renders its labels in.
pub(crate) const LOCALE_FIELD: &str = "locale";

/// Opening brace for the Stripe.js element options object.
pub(crate) const OPTIONS_OPEN_BRACE: char = '{';

/// Colon and opening quote following the client secret key.
pub(crate) const OPTIONS_COLON_QUOTE: &str = ":\"";

/// Closing quote and comma separating element options fields.
pub(crate) const OPTIONS_QUOTE_COMMA: &str = "\",";

/// Colon and double-quote prefix preceding the locale value.
pub(crate) const OPTIONS_COLON_DOUBLE_QUOTE: &str = ":\"\"";

/// Double-quote suffix and closing brace terminating element options.
pub(crate) const OPTIONS_DOUBLE_QUOTE_CLOSE: &str = "\"\"}";

/// ASCII printable non-whitespace lower bound for fast mountability checks.
pub(crate) const ASCII_PRINTABLE_MIN: u8 = b' ';

/// ASCII upper bound below non-ASCII UTF-8 bytes.
pub(crate) const ASCII_MAX_BYTE: u8 = 0x80;
