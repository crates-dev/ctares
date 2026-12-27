/// Stripe `object` name for a Checkout Session.
pub(crate) const OBJECT_CHECKOUT_SESSION: &str = "checkout.session";

/// Stripe `object` name for a Charge.
pub(crate) const OBJECT_CHARGE: &str = "charge";

/// Stripe `object` name for a Customer.
pub(crate) const OBJECT_CUSTOMER: &str = "customer";

/// Stripe `object` name for a PaymentIntent.
pub(crate) const OBJECT_PAYMENT_INTENT: &str = "payment_intent";

/// Stripe `object` name for a PaymentMethod.
pub(crate) const OBJECT_PAYMENT_METHOD: &str = "payment_method";

/// Stripe `object` name for a Refund.
pub(crate) const OBJECT_REFUND: &str = "refund";

/// Stripe `object` name for a webhook Event.
pub(crate) const OBJECT_EVENT: &str = "event";

/// Packed 3-byte little-endian prefix for Checkout Session (`cs_`).
pub(crate) const PREFIX3_CHECKOUT_SESSION: u32 = u32::from_le_bytes(*b"cs_\0");

/// Packed 3-byte little-endian prefix for Charge (`ch_`).
pub(crate) const PREFIX3_CHARGE: u32 = u32::from_le_bytes(*b"ch_\0");

/// Packed 3-byte little-endian prefix for Customer (`cus`).
pub(crate) const PREFIX3_CUSTOMER: u32 = u32::from_le_bytes(*b"cus\0");

/// Packed 3-byte little-endian prefix for PaymentIntent (`pi_`).
pub(crate) const PREFIX3_PAYMENT_INTENT: u32 = u32::from_le_bytes(*b"pi_\0");

/// Packed 3-byte little-endian prefix for PaymentMethod (`pm_`).
pub(crate) const PREFIX3_PAYMENT_METHOD: u32 = u32::from_le_bytes(*b"pm_\0");

/// Packed 3-byte little-endian prefix for Refund (`re_`).
pub(crate) const PREFIX3_REFUND: u32 = u32::from_le_bytes(*b"re_\0");

/// Packed 3-byte little-endian prefix for webhook Event (`evt`).
pub(crate) const PREFIX3_EVENT: u32 = u32::from_le_bytes(*b"evt\0");

/// Packed 4-byte native-endian prefix for Customer (`cus_`).
pub(crate) const PREFIX4_CUSTOMER: u32 = u32::from_ne_bytes(*b"cus_");

/// Packed 4-byte native-endian prefix for webhook Event (`evt_`).
pub(crate) const PREFIX4_EVENT: u32 = u32::from_ne_bytes(*b"evt_");
