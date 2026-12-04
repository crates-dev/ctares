use super::*;

thread_local! {
    /// Reusable per-thread ANSI formatting buffer avoiding heap churn during terminal output.
    pub(crate) static OUTPUT_SCRATCH: RefCell<String> = RefCell::new(String::with_capacity(256));
}
