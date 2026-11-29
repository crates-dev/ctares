/// Constant for the "get" function type.
pub(crate) const GET: &str = "get";

/// Constant for the "get_mut" function type.
pub(crate) const GET_MUT: &str = "get_mut";

/// Constant for the "set" function type.
pub(crate) const SET: &str = "set";

/// Constant for the "debug" attribute.
pub(crate) const DEBUG: &str = "debug";

/// Constant for the "new" function type.
pub(crate) const NEW: &str = "new";

/// Constant for the "skip" attribute.
pub(crate) const SKIP: &str = "skip";

/// Constant for the "pub" visibility modifier.
pub(crate) const PUB: &str = "pub";

/// Constant for private visibility.
pub(crate) const PRIVATE: &str = "private";

/// Constant for the "crate" visibility modifier.
pub(crate) const CRATE: &str = "crate";

/// Constant for the "pub(crate)" visibility modifier.
pub(crate) const PUB_CRATE: &str = "pub(crate)";

/// Constant for the "super" visibility modifier.
pub(crate) const SUPER: &str = "super";

/// Constant for the "pub(super)" visibility modifier.
pub(crate) const PUB_SUPER: &str = "pub(super)";

/// Constant for return clone type.
pub(crate) const CLONE: &str = "clone";

/// Constant for return copy type.
pub(crate) const COPY: &str = "copy";

/// Constant for return deref type.
pub(crate) const DEREF: &str = "deref";

/// Constant for type specification.
pub(crate) const CUSTOM_TYPE: &str = "type";

/// Identifier name for `AsRef` trait bounds.
pub(crate) const AS_REF_IDENT: &str = "AsRef";

/// Identifier name for `Into` trait bounds.
pub(crate) const INTO_IDENT: &str = "Into";

/// Identifier name for `AsMut` trait bounds.
pub(crate) const AS_MUT_IDENT: &str = "AsMut";

/// Identifier name for `Deref` trait bounds.
pub(crate) const DEREF_IDENT: &str = "Deref";

/// Identifier name for the `impl` keyword.
pub(crate) const IMPL_IDENT: &str = "impl";

/// Constant for opening angle bracket character.
pub(crate) const OPEN_BRACKET: char = '<';

/// Constant for closing angle bracket character.
pub(crate) const CLOSE_BRACKET: char = '>';

/// Parse error message emitted when a derive target is not a struct, enum, or union.
pub(crate) const EXPECTED_ITEM_KIND: &str = "expected `struct`, `enum`, or `union`";
