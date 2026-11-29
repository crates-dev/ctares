use super::*;

/// Boxed trait object for request operations.
pub type BoxRequestTrait =
    Box<dyn RequestTrait<RequestResult = Result<BoxResponseTrait, RequestError>>>;
