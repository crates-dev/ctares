/// Error message indicating that a field must have a name.
pub(crate) const FIELD_SHOULD_HAVE_A_NAME: &str = "Field should have a name";

/// Error message indicating that #[derive(Data)] is only supported for structs.
pub(crate) const UNSUPPORTED_DATA_DERIVE: &str = "#[derive(Data)] is only supported for structs.";

/// Error message indicating that #[derive(New)] is only supported for structs.
pub(crate) const UNSUPPORTED_NEW_DERIVE: &str = "#[derive(New)] is only supported for structs.";

/// The Option type identifier.
pub(crate) const OPTION_TYPE: &str = "Option";

/// The Result type identifier.
pub(crate) const RESULT_TYPE: &str = "Result";

/// The Box type identifier.
pub(crate) const BOX_TYPE: &str = "Box";

/// The Rc type identifier.
pub(crate) const RC_TYPE: &str = "Rc";

/// The Arc type identifier.
pub(crate) const ARC_TYPE: &str = "Arc";

/// Prefix for getter methods.
pub(crate) const GET_METHOD_PREFIX: &str = "get_";

/// Prefix for mutable getter methods.
pub(crate) const GET_MUT_METHOD_PREFIX: &str = "get_mut_";

/// Prefix for setter methods.
pub(crate) const SET_METHOD_PREFIX: &str = "set_";

/// The string prefix used for raw identifiers.
pub(crate) const RAW_IDENT_PREFIX: &str = "r#";

/// The try_get method prefix.
pub(crate) const TRY_GET_METHOD_PREFIX: &str = "try_";

/// The prefix used to name an anonymous tuple-struct field in generated bindings.
pub(crate) const FIELD_NAME_PREFIX: &str = "field_";

/// ASCII digit zero byte used for stack integer formatting.
pub(crate) const ASCII_ZERO: u8 = b'0';

/// Boolean true literal for fast CustomDebug formatting.
pub(crate) const BOOL_TRUE_LIT: &str = "true";

/// Boolean false literal for fast CustomDebug formatting.
pub(crate) const BOOL_FALSE_LIT: &str = "false";

/// Option::Some opening literal for fast CustomDebug formatting.
pub(crate) const SOME_OPEN_LIT: &str = "Some(";

/// Option::None literal for fast CustomDebug formatting.
pub(crate) const NONE_LIT: &str = "None";
