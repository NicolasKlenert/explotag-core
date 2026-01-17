use crate::database::file::FileHash;
use std::path::{Path, PathBuf};

/**
 * FileManager acts on the real files on the PC.
 *
 * In test cases, we use a temporary directory, and we also not really move the files.
 */
#[cfg(not(test))]
#[derive(Debug)]
pub struct FileManager {
    project_folder: PathBuf,
}

#[cfg(test)]
#[derive(Debug)]
pub struct FileManager {
    // project_folder: PathBuf,
}

impl FileManager {
    #[cfg(not(test))]
    pub fn open(path: &Path) -> Self {
        Self {
            project_folder: path.to_path_buf(),
        }
    }

    #[cfg(test)]
    pub fn mockup() -> Self {
        Self {}
    }

    /**
     * Take the file into the database.
     */
    #[cfg(not(test))]
    pub fn take_file(&self, path: &Path, hash: FileHash) {
        utils::move_file(path, &self.path_from_hash(hash));
    }
    /**
     * Take the file into the database.
     */
    #[cfg(test)]
    pub fn take_file(&self, path: &Path, hash: FileHash) {
        utils::reference_file(path, &self.path_from_hash(hash));
    }
    /**
     * Delete file from the specified location (as the file is a duplicate).
     */
    #[cfg(not(test))]
    pub fn delete_file(&self, path: &Path) {
        utils::delete_file(path);
    }
    /**
     * Delete file from the specified location (as the file is a duplicate).
     */
    #[cfg(test)]
    pub fn delete_file(&self, _: &Path) {
        /* noop */
    }
    /**
     * Remove file from the database and do NOT restore it somewhere else.
     */
    pub fn remove_file(&self) {
        todo!()
    }
    /**
     * Remove file fromt the database and restore its locations (which were saved).
     */
    pub fn expell_file(&self) {
        todo!()
    }

    /**
     * Returns true if the files are the same
     */
    pub fn compare_files(&self, ext: &Path, inner: FileHash) -> bool {
        let inner_path = self.path_from_hash(inner);
        todo!()
    }

    pub fn compare_external_files(&self, a: &Path, b: &Path) -> bool {
        todo!()
    }

    fn path_from_hash(&self, hash: FileHash) -> PathBuf {
        todo!()
    }
}

mod utils {
    use std::path::Path;

    pub fn reference_file(from: &Path, to: &Path) {
        todo!()
    }
    pub fn move_file(from: &Path, to: &Path) {
        todo!()
    }
    pub fn delete_file(path: &Path) {
        todo!()
    }
}
