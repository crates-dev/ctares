/// Logical key for the database port memory entry.
pub(crate) const KEY_DB_PORT: &str = "db.port";

/// Logical key for the deployment note memory entry.
pub(crate) const KEY_DEPLOY_NOTE: &str = "ops.deploy";

/// Category tag for infrastructure configuration entries.
pub(crate) const CAT_INFRA: &str = "infra";

/// Category tag for operational notes.
pub(crate) const CAT_OPS: &str = "ops";

/// Initial structured configuration entry observed into grounded memory.
pub(crate) const ENTRY_PORT_INITIAL: &str = "port = 5432";

/// Updated structured configuration entry replacing the prior keyed entry.
pub(crate) const ENTRY_PORT_UPDATED: &str = "port = 6432";

/// Free-text operational note stored under the `ops` category.
pub(crate) const ENTRY_DEPLOY_NOTE: &str = "deploy blue green cluster with zero downtime";

/// Explicit semantic fact subject.
pub(crate) const FACT_SUBJECT: &str = "france";

/// Explicit semantic fact relation.
pub(crate) const FACT_RELATION: &str = "has_capital";

/// Explicit semantic fact object.
pub(crate) const FACT_OBJECT: &str = "paris";

/// Grounded query checking the updated database port.
pub(crate) const QUERY_PORT: &str = "port is ?";

/// Grounded query checking the explicit semantic fact.
pub(crate) const QUERY_CAPITAL: &str = "france has_capital ?";

/// Recall cue matching the operational deployment note.
pub(crate) const RECALL_CUE_OPS: &str = "blue green cluster";
