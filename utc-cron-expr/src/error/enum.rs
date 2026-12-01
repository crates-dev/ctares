/// Error returned when parsing an invalid cron expression.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum CronError {
    /// Expression did not contain 5 or 6 fields (and was not a known macro alias).
    InvalidFieldCount,
    /// Field token could not be parsed as `*`, value, range, or step.
    InvalidFieldSyntax,
    /// Numeric value fell outside the field's valid bounds.
    ValueOutOfRange,
    /// Step divisor was zero or unparseable.
    InvalidStep,
}
