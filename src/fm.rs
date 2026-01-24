use image::ImageReader;

use crate::database::file::FileHash;
use std::path::{Path, PathBuf};

pub enum FileManagerError {
    UnsupportedError,
    IOError(std::io::Error),
}

/**
 * FileManager acts on the real files on the PC.
 *
 * In test cases, we use a temporary directory, and we also not really move the files.
 */
#[derive(Debug)]
pub struct FileManager {
    project_folder: PathBuf,
}

impl FileManager {
    pub fn open(path: &Path) -> Self {
        Self {
            project_folder: path.to_path_buf(),
        }
    }

    pub fn mockup() -> Self {
        // TODO: we can create a temporary directory!
        Self {
            project_folder: todo!(),
        }
    }

    /**
     * Take the file into the database.
     */
    pub fn take_file(&self, path: &Path, hash: FileHash) -> Result<(), FileManagerError> {
        let mut target = self.path_from_hash(hash);
        target.set_extension(path.extension().ok_or(FileManagerError::UnsupportedError)?);
        utils::move_file(path, &target).map_err(|err| FileManagerError::IOError(err))?;
        // create thumbnail
        let thumbnail_path = self.thumbnail_from_hash(hash);
        //TODO: if we don't have a supported image, we do not create a thumbnail, but are still fine with it.
        //TODO: we might want to save the path or the fileype to the database!
        let image = ImageReader::open(path)
            .map_err(|err| FileManagerError::IOError(err))?
            .decode()
            .map_err(|_| FileManagerError::UnsupportedError)?;
        let thumbnail = image.resize(256, 256, image::imageops::FilterType::Lanczos3);
        thumbnail.save(thumbnail_path);
        Ok(())
    }
    /**
     * Delete file from the specified location (as the file is a duplicate).
     */
    pub fn delete_file(&self, path: &Path) {
        // for testing purposes, we can just NOT delete the file. All which were not moved are such the duplicates!
        // utils::delete_file(path);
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
     * Given paths and file hash, we check if the given files have the given hash. The first path which coincides with the hash is returned.
     * All previously tried Paths which do NOT work are also returned to be then removed from the database.
     */
    pub fn check_file_hash<'b>(
        &self,
        paths: &'b [PathBuf],
        hash: FileHash,
    ) -> (Vec<&'b Path>, Option<&'b Path>) {
        // let mut fails = Vec::new();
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

    // TODO: these functions are bad. Instead we save the path of a file into the database.
    // TODO: given the path, we can get the thumbnails easily, as we just add "_t256" to it (256 pixels)
    // TODO: and add png (and later on maybe some other file extension if thumbnails can be more than pngs)
    fn path_from_hash(&self, hash: FileHash) -> PathBuf {
        let mut path = self.project_folder.join("files");
        // this can be optimized (we don't need any allocations)
        path.push(hash.to_string());
        path
    }

    fn thumbnail_from_hash(&self, hash: FileHash) -> PathBuf {
        let mut path = self.project_folder.join("thumbnails");
        // this can be optimized (we don't need any allocations)
        path.push(hash.to_string());
        path.set_extension("png");
        path
    }
}

mod utils {
    use std::path::Path;

    pub fn reference_file(from: &Path, to: &Path) {
        todo!()
    }
    pub fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
        // for now we assume same mounting points
        std::fs::rename(from, to)
    }
    pub fn delete_file(path: &Path) {
        todo!()
    }
}
