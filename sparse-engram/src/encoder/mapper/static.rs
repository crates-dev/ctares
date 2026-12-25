use super::*;

thread_local! {
    /// Per-thread reusable feature accumulator avoiding repeated heap allocations during single text encoding.
    pub(crate) static THREAD_TEXT_ACC: RefCell<TextFeatureAcc> = RefCell::new(TextFeatureAcc::default());
}
