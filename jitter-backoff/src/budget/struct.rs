use super::*;

/// Lock-free token-ratio retry budget preventing retry storms during cascading outages.
///
/// Each normal request deposits `deposit_permille` credits (e.g. `200` = 20% retry ratio);
/// each retry consumes `1000` credits. A minimum reserve guarantees retries work at low QPS.
#[repr(align(64))]
#[derive(Debug)]
pub struct RetryBudget {
    /// Available retry credits in milli-retries (`1000` = 1 retry).
    pub(crate) tokens: AtomicU64,
    /// Maximum credit capacity (`min_reserve_retries * 1000` or higher).
    pub(crate) max_tokens: u64,
    /// Credits deposited per normal non-retry request (e.g. `200` for 20% ratio).
    pub(crate) deposit_permille: u64,
}
