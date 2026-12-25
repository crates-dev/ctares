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

#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) use std::arch::aarch64::{
    uint8x16_t, uint8x16x4_t, vceqq_u8, vcgeq_u8, vcltq_u8, vcltzq_s8, vdupq_n_u8, vget_lane_u64,
    vld1q_u8, vmaxvq_u8, vorrq_u8, vqtbl4q_u8, vreinterpret_u64_u8, vreinterpretq_s8_u8,
    vreinterpretq_u16_u8, vshrn_n_u16, vsubq_u8,
};
#[cfg(target_arch = "x86_64")]
pub(crate) use std::arch::x86_64::{
    __m128i, _mm_cmpeq_epi8, _mm_cmpgt_epi8, _mm_loadu_si128, _mm_movemask_epi8, _mm_or_si128,
    _mm_set1_epi8,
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
