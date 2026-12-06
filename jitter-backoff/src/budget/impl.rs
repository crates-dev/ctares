use super::*;

/// Lock-free credit deposit and withdrawal methods for [`RetryBudget`].
impl RetryBudget {
    /// Creates a new retry budget allowing `retry_ratio_percent` retries per request plus a burst reserve.
    ///
    /// # Arguments
    ///
    /// - `u64` - Percentage of normal requests permitted as retries (e.g. `20` = 20%, clamped `1..=100`).
    /// - `u64` - Minimum burst reserve of retries always allowed (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `Self` - Initialized lock-free retry budget.
    pub fn new(retry_ratio_percent: u64, min_reserve_retries: u64) -> Self {
        let pct: u64 = retry_ratio_percent.clamp(1, 100);
        let reserve: u64 = min_reserve_retries.max(1);
        let max_tokens: u64 = reserve.saturating_mul(1000);
        Self {
            tokens: AtomicU64::new(max_tokens),
            max_tokens,
            deposit_permille: pct.saturating_mul(10),
        }
    }

    /// Deposits credit for one normal (non-retry) outgoing request.
    #[inline(always)]
    pub fn deposit(&self) {
        let Self {
            tokens,
            max_tokens,
            deposit_permille,
        } = self;
        let _: Result<u64, u64> =
            tokens.try_update(Ordering::Relaxed, Ordering::Relaxed, |cur: u64| {
                (cur < *max_tokens)
                    .then_some(cur.saturating_add(*deposit_permille).min(*max_tokens))
            });
    }

    /// Attempts to withdraw one retry credit (`1000` milli-retries).
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if retry is permitted within budget, `false` if shed to prevent storm.
    #[inline(always)]
    pub fn try_withdraw(&self) -> bool {
        let Self { tokens, .. } = self;
        tokens
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |cur: u64| {
                cur.checked_sub(1000)
            })
            .is_ok()
    }

    /// Returns the number of full retries currently available in the budget.
    ///
    /// # Returns
    ///
    /// - `u64` - Available full retry tokens.
    #[inline(always)]
    pub fn available_retries(&self) -> u64 {
        let Self { tokens, .. } = self;
        tokens.load(Ordering::Relaxed) / 1000
    }
}
