use super::*;

/// A type alias for a boxed `RequestTrait` object.
pub type BoxRequestTrait =
    Box<dyn RequestTrait<RequestResult = Result<BoxResponseTrait, RequestError>>>;
