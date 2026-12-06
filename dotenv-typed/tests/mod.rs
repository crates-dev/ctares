mod config;

use dotenv_typed::*;

use std::{
    collections::BTreeMap,
    env::temp_dir,
    fs::{remove_file, write},
    io,
    path::PathBuf,
    process,
    time::Duration,
};
