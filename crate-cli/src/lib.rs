//! crate-cli
//!
//! A command-line tool for managing Cargo package lifecycles:
//! version bump, workspace dependency sync,
//! members-ordered publish, unit test coverage gates and code formatting.

mod bump;
mod cli;
mod command;
mod config;
mod coverage;
mod fmt;
mod help;
mod logger;
mod manifest;
mod message;
mod publish;
mod runner;
mod sync;
mod tool;
mod version;

pub use {
    bump::*, command::*, config::*, coverage::*, fmt::*, help::*, logger::*, manifest::*,
    publish::*, runner::*, sync::*, version::*,
};

pub(crate) use {cli::*, message::*, tool::*};

pub(crate) use std::{
    borrow::Cow,
    cell::{RefCell, RefMut},
    cmp,
    collections::{HashMap, HashSet},
    env::{args, temp_dir},
    error,
    ffi::{OsStr, OsString},
    fmt::{Arguments, Display, Error, Formatter},
    fs::{self, DirEntry, File, FileType},
    io::{self, ErrorKind, Read},
    mem::MaybeUninit,
    num::NonZeroUsize,
    path::{Path, PathBuf},
    process::{self, ExitStatus, Output, Stdio},
    str::{Split, SplitWhitespace, from_utf8},
    sync::{
        LazyLock,
        atomic::{AtomicUsize, Ordering},
    },
    thread::{Scope, ScopedJoinHandle, available_parallelism, scope},
    time::{SystemTime, UNIX_EPOCH},
};

pub(crate) use {
    color_output::*,
    log::{self, SetLoggerError},
    lombok_macros::*,
    serde::{
        Deserialize, Serialize,
        de::{self, Deserializer, IgnoredAny, SeqAccess, Visitor},
    },
    tidy::{
        self, Eol, Language, Options, Shared, Whitespace, Wrap,
        css::Dialect,
        embed::{Kind, Request, Verbatim},
        js::TrailingComma,
        markdown::{Code, Heading},
    },
    tokio::{
        fs::{ReadDir, read_dir, read_to_string, write},
        process::Command,
        time::{Duration, sleep},
    },
    toml::{Value, from_str},
    toml_edit::{Array, DocumentMut, Item, TableLike, TomlError, value},
    which::which,
};
