mod strategy;

use chunkify::*;

use std::{
    env::temp_dir,
    fs::{read, remove_dir_all},
    io,
    path::PathBuf,
    process,
};
