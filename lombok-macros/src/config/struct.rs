use super::*;

/// Compact bitmask set of [`FuncType`] flags stored without heap allocation.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct FuncTypeFlags(
    /// Underlying bitmask storing one bit per [`FuncType`] variant.
    pub(crate) u8,
);

/// Represents the configuration for function types, visibility, return type, and skipping behavior.
///
/// This struct holds the configuration for function types (`FuncType`),
/// a bitmask of skipped function types, the visibility of the function (`Visibility`),
/// the return type behavior (`ReturnType`), and optional custom parameter type specification.
#[derive(Clone, Debug, Default)]
pub(crate) struct Config {
    /// A `FuncType` that specifies the function type.
    pub(crate) func_type: FuncType,
    /// A `Visibility` that defines the visibility of the function.
    pub(crate) visibility: Visibility,
    /// A `ReturnType` that specifies the return type behavior for getters.
    pub(crate) return_type: ReturnType,
    /// Optional custom parameter type to use instead of deriving from field type.
    pub(crate) param_type_override: Option<proc_macro2::TokenStream>,
    /// Bitmask of `FuncType` variants that should be skipped.
    pub(crate) skip_flags: FuncTypeFlags,
}

/// Aggregated per-field accessor configurations parsed from field attributes.
#[derive(Default)]
pub(crate) struct FieldAccessorConfigs {
    /// Bitmask of skipped accessor function types.
    pub(crate) skip_flags: FuncTypeFlags,
    /// First non-skipped getter configuration, if explicitly specified.
    pub(crate) get_cfg: Option<(Visibility, ReturnType)>,
    /// First non-skipped mutable getter visibility, if explicitly specified.
    pub(crate) get_mut_cfg: Option<Visibility>,
    /// First non-skipped setter configuration, if explicitly specified.
    pub(crate) set_cfg: Option<(Visibility, Option<proc_macro2::TokenStream>)>,
}
