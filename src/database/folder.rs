// Currently not used and may be never used! -> Use crate::fm.rs FileManager instead

use std::path::{Path, PathBuf};

pub trait Folder {
    fn path(&self) -> &Path;
}

pub struct RealFolder {
    path: PathBuf,
}

impl RealFolder {
    pub fn new(path: &Path) -> Self {
        Self {
            path: path.to_path_buf(),
        }
    }
}
impl Folder for RealFolder {
    fn path(&self) -> &Path {
        &self.path
    }
}

#[cfg(test)]
use tempfile::TempDir;
#[cfg(test)]
pub struct TmpFolder {
    dir: TempDir,
}
#[cfg(test)]
impl TmpFolder {
    pub fn new(dir: TempDir) -> Self {
        Self { dir }
    }
}
#[cfg(test)]
impl Folder for TmpFolder {
    fn path(&self) -> &Path {
        self.dir.path()
    }
}
