#[derive(Clone, Copy, Debug)]
pub(crate) struct GreetingHandler;
#[derive(Clone, Copy, Debug)]
pub(crate) struct EchoHandler;
#[derive(Clone, Copy, Debug)]
pub(crate) struct PanicHandler;
#[derive(Clone, Copy, Debug)]
pub(crate) struct ErrorHandler;
#[derive(Clone, Copy, Debug)]
pub(crate) struct InlineEchoHandler;
#[derive(Clone, Copy, Debug)]
pub(crate) struct PendingEchoHandler;
#[derive(Clone, Copy, Debug)]
pub(crate) struct PanickingHook;
#[derive(Clone, Copy, Debug)]
pub(crate) struct BlockingInlineHook;
#[derive(Clone, Copy, Debug)]
pub(crate) struct SelfShutdownHook;
#[derive(Clone, Copy, Debug)]
pub(crate) struct ForeverPendingHook;
#[derive(Clone, Copy, Debug)]
pub(crate) struct ReadErrCounterHook;
#[derive(Clone, Copy, Debug)]
pub(crate) struct PanicCounterHook;
#[derive(Clone, Copy, Debug)]
pub(crate) struct SecondHook;
#[repr(C)]
pub(crate) struct LingerOpt {
    pub(crate) l_onoff: i32,
    pub(crate) l_linger: i32,
}
