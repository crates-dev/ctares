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
        let mut cur: u64 = tokens.load(Ordering::Relaxed);
        loop {
            if cur >= *max_tokens {
                return;
            }
            let next: u64 = cur.saturating_add(*deposit_permille).min(*max_tokens);
            match tokens.compare_exchange_weak(cur, next, Ordering::Relaxed, Ordering::Relaxed) {
                Ok(_) => return,
                Err(actual) => cur = actual,
            }
        }
    }

    /// Attempts to withdraw one retry credit (`1000` milli-retries).
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if retry is permitted within budget, `false` if shed to prevent storm.
    #[inline(always)]
    pub fn try_withdraw(&self) -> bool {
        let Self { tokens, .. } = self;
        let mut cur: u64 = tokens.load(Ordering::Relaxed);
        loop {
            if cur < 1000 {
                return false;
            }
            let next: u64 = cur - 1000;
            match tokens.compare_exchange_weak(cur, next, Ordering::Relaxed, Ordering::Relaxed) {
                Ok(_) => return true,
                Err(actual) => cur = actual,
            }
        }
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
