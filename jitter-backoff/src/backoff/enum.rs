/// Jitter strategy applied to exponential backoff intervals to prevent thundering herds.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum JitterMode {
    /// Deterministic exponential backoff with no randomization.
    None,
    /// Full jitter: uniformly chosen in `[0, cap_delay]`.
    #[default]
    Full,
    /// Equal jitter: `cap_delay / 2 + uniform(0, cap_delay / 2)`.
    Equal,
    /// Decorrelated jitter: `min(max_delay, uniform(base, prev_delay * 3))`.
    Decorrelated,
}
