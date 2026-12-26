mod config;

use dotenv_typed::*;

use std::{
    collections::BTreeMap,
    env::temp_dir,
    fs::{remove_file, write},
    hint::black_box,
    io,
    path::PathBuf,
    process,
    time::{Duration, Instant},
};
