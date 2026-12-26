mod log;

use color_log::*;

use std::{
    env::temp_dir,
    fs::{create_dir_all, read_dir, remove_dir_all, write},
    hint::black_box,
    io,
    path::PathBuf,
    process, thread,
    time::Instant,
};
