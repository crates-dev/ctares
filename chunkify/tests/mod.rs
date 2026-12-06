mod strategy;

use chunkify::*;

use std::{
    env::temp_dir,
    fs::{Permissions, create_dir_all, read, remove_dir_all, remove_file, set_permissions},
    io,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process,
};
