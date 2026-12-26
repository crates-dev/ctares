/// Wire string for `PaymentIntentStatus::RequiresPaymentMethod`.
pub(crate) const STATUS_REQUIRES_PAYMENT_METHOD: &str = "requires_payment_method";

/// Wire string for `PaymentIntentStatus::RequiresAction`.
pub(crate) const STATUS_REQUIRES_ACTION: &str = "requires_action";

/// Wire string for `PaymentIntentStatus::RequiresConfirmation`.
pub(crate) const STATUS_REQUIRES_CONFIRMATION: &str = "requires_confirmation";

/// Wire string for `PaymentIntentStatus::Processing`.
pub(crate) const STATUS_PROCESSING: &str = "processing";

/// Wire string for `PaymentIntentStatus::RequiresCapture`.
pub(crate) const STATUS_REQUIRES_CAPTURE: &str = "requires_capture";

/// Wire string for `PaymentIntentStatus::Succeeded`.
pub(crate) const STATUS_SUCCEEDED: &str = "succeeded";

/// Wire string for `PaymentIntentStatus::Canceled`.
pub(crate) const STATUS_CANCELED: &str = "canceled";

/// Bitmask transition table indexed by `PaymentIntentStatus` discriminant.
pub(crate) const PAYMENT_INTENT_TRANSITION_MASKS: [u8; 7] = [
    (1 << 1) | (1 << 2) | (1 << 3) | (1 << 4) | (1 << 5) | (1 << 6),
    (1 << 3) | (1 << 4) | (1 << 5) | (1 << 6),
    (1 << 0) | (1 << 1) | (1 << 3) | (1 << 4) | (1 << 5) | (1 << 6),
    (1 << 0) | (1 << 4) | (1 << 5) | (1 << 6),
    (1 << 5) | (1 << 6),
    0,
    0,
];

/// Bit weights for packing four 16-byte NEON comparison masks into a 64-bit bitmask.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const JSON_NEON_BIT_MASK: [u8; 16] =
    [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];
