/// Compiled 5-field or 6-field cron expression backed by O(1) bitmasks.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct CronSchedule {
    /// Allowed seconds bitmask (`0..=59`; bit 0 only for 5-field expressions).
    pub(crate) seconds: u64,
    /// Allowed minutes bitmask (`0..=59`).
    pub(crate) minutes: u64,
    /// Allowed hours bitmask (`0..=23`).
    pub(crate) hours: u64,
    /// Allowed day-of-month bitmask (`1..=31`).
    pub(crate) days: u64,
    /// Allowed month bitmask (`1..=12`).
    pub(crate) months: u64,
    /// Allowed day-of-week bitmask (`0 = Sun ..= 6 = Sat`).
    pub(crate) weekdays: u64,
    /// Whether day-of-month was explicitly restricted (not `*`/`?`).
    pub(crate) day_restricted: bool,
    /// Whether day-of-week was explicitly restricted (not `*`/`?`).
    pub(crate) weekday_restricted: bool,
}
