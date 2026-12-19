#[derive(Clone, Copy)]
pub(super) enum MockMode {
    Unsorted,
    FallbackNone,
    WrongLen,
    Custom,
}
