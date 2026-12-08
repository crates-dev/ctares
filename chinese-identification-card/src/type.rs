/// Erased `ToString::to_string` conversion function pointer.
pub(crate) type ToStringErasedFn = fn(*const ()) -> String;
