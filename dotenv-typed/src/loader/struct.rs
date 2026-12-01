use super::*;

/// Layered environment configuration source combining `.env` files, explicit overrides, and OS env vars.
#[derive(Clone, Debug, Default)]
pub struct EnvConfig {
    /// Layered key-value pairs where later layers override earlier ones.
    pub(crate) values: BTreeMap<String, String>,
    /// Optional key prefix automatically prepended to lookups (e.g. `APP_`).
    pub(crate) prefix: String,
}
