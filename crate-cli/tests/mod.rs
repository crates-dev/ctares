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
use std::{
    collections::{HashMap, HashSet},
    env::{current_exe, temp_dir, var, var_os},
    error,
    ffi::OsString,
    fs::canonicalize,
    hint::black_box,
    io::{self, Error},
    path::{Path, PathBuf},
    process::{self, Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::Instant,
};
#[cfg(unix)]
use std::{
    fs::{Permissions, set_permissions},
    io::Write,
    os::unix::fs::{PermissionsExt, symlink},
    process::{Child, ExitStatus, Stdio},
};

use tidy::{
    self, Eol, Shared, Whitespace, Wrap,
    json::{Dialect, ObjectWrap, Options, format},
};
use tokio::fs::{self, create_dir_all, read_to_string, remove_dir_all, write};
