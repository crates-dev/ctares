use super::*;

thread_local! {
    /// Reusable per-thread ANSI formatting buffer avoiding heap churn during terminal output.
    pub(crate) static OUTPUT_SCRATCH: UnsafeCell<String> = const { UnsafeCell::new(String::new()) };
}
