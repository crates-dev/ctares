mod log;

use color_log::*;

use std::{
    env::temp_dir,
    fs::{read_dir, remove_dir_all},
    io,
    path::PathBuf,
    process,
};
