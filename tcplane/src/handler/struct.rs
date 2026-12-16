/// Namespace for TCP handler and server hook factory constructors.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HandlerFactory;

/// A default no-op hook implementation.
///
/// This struct can be used as a placeholder or base for custom hooks.
#[derive(Clone, Copy, Debug)]
pub struct DefaultHook;
