mod bin;
mod bump;
mod config;
mod coverage;
mod fmt;
mod publish;
mod sync;
mod version;

use crate_cli::*;

use log::{Level, LevelFilter, Record};
#[cfg(unix)]
use std::os::unix::fs::{PermissionsExt, symlink};
use std::{
    collections::{HashMap, HashSet},
    env::{current_exe, temp_dir, var, var_os},
    error,
    ffi::OsString,
    fs::{Permissions, canonicalize, set_permissions},
    hint::black_box,
    io::{self, Error},
    path::{Path, PathBuf},
    process::{self, Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::Instant,
};

use tokio::fs::{self, create_dir_all, read_to_string, remove_dir_all, write};
