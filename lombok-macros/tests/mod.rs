mod derive;

use lombok_macros::*;

use std::{
    fmt::{self, Debug, Formatter},
    fs::read_to_string,
    ops::Deref,
    path::{Path, PathBuf},
    rc::Rc,
    result,
    sync::Arc,
};
