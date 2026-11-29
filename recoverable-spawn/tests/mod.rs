mod r#async;
mod sync;

use {recoverable_spawn::*, tokio::task::JoinError};

use std::{any::Any, sync::Arc};
