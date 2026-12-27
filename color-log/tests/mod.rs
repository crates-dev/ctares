mod log;

use color_log::*;

use std::{
    env::temp_dir,
    fs::{create_dir_all, read_dir, read_to_string, remove_dir_all, write},
    hint::black_box,
    io,
    path::PathBuf,
    process,
    thread::{self, JoinHandle},
    time::Instant,
};
