use image::ImageReader;

use crate::error::FileManagerError;
use crate::{database::file::FileHash, error::OptionalExtension};
use std::path::{Path, PathBuf};

/**
 * FileManager acts on the real files on the PC.
 *
 * In test cases, one should use a temporary directory.
 */
#[derive(Debug)]
pub struct FileManager {
    file_folder: PathBuf,
}

impl From<image::ImageError> for FileManagerError {
    fn from(err: image::ImageError) -> Self {
        match err {
            image::ImageError::Decoding(_)
            | image::ImageError::Encoding(_)
            | image::ImageError::Parameter(_)
            | image::ImageError::Limits(_)
            | image::ImageError::Unsupported(_) => FileManagerError::FileContentError,
            image::ImageError::IoError(err) => FileManagerError::IOError(err),
        }
    }
}

/**
 * This small helper function helps the compiler and acts as a type hint.
 */
fn convert(err: image::ImageError) -> FileManagerError {
    err.into()
}

impl FileManager {
    pub fn open(path: &Path) -> Result<Self, std::io::Error> {
        // create files folder if it does not exist yet
        let file_folder = path.join("files");
        std::fs::create_dir_all(&file_folder)?;
        Ok(Self { file_folder })
    }

    /**
     * Take the file into the database. Returns the path to the image in the database.
     */
    pub fn take_file(&self, path: &Path, hash: FileHash) -> Result<PathBuf, FileManagerError> {
        let target = self.db_path(path, hash);
        utils::move_file(path, &target).map_err(FileManagerError::IOError)?;
        Self::thumbnail(&target)?;
        Ok(target)
    }

    /**
     * Returns true if a thumbnail was created.
     */
    fn thumbnail(path: &Path) -> Result<bool, FileManagerError> {
        let result = ImageReader::open(path)
            .map_err(FileManagerError::IOError)?
            .decode()
            .map_err(convert)
            .optional()?;
        let Some(image) = result else {
            return Ok(false);
        };
        let thumbnail = image.resize(256, 256, image::imageops::FilterType::Lanczos3);
        let thumbnail_path = Self::thumbnail_path(path, 256);
        thumbnail.save(thumbnail_path).map_err(convert)?;
        Ok(true)
    }

    fn thumbnail_path(path: &Path, size: usize) -> PathBuf {
        let mut path = path.to_path_buf();
        path.set_extension("");
        let mut path = path.into_os_string();
        path.push("_t");
        path.push(size.to_string().as_str());
        path.push(".jpg");
        path.into()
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

    pub fn db_path(&self, ext_path: &Path, hash: FileHash) -> PathBuf {
        let mut path = self.file_folder.to_path_buf();
        path.push(hash.to_string());
        path.set_extension(ext_path.extension().unwrap_or("".as_ref()));
        path
    }
}

pub mod utils {
    use std::{fs::File, io::Read, path::Path};

    pub fn reference_file(from: &Path, to: &Path) {
        todo!()
    }
    pub fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
        // for now we assume same mounting points
        println!("from: {:?}", from);
        println!("to: {:?}", to);
        std::fs::rename(from, to)
    }
    pub fn delete_file(path: &Path) {
        todo!()
    }

    /**
     * Returns true if the files are the same
     */
    pub fn compare_files(a: &Path, b: &Path) -> std::io::Result<bool> {
        let mut file_a = File::open(a)?;
        let mut file_b = File::open(b)?;
        compare_readers(&mut file_a, &mut file_b)
    }

    pub fn compare_readers(a: &mut impl Read, b: &mut impl Read) -> std::io::Result<bool> {
        let mut buffer_a = [0u8; 1024 * 16];
        let mut buffer_b = [0u8; 1024 * 16];
        loop {
            let n = a.read(&mut buffer_a)?;
            if b.read(&mut buffer_b)? != n {
                return Ok(false);
            }
            if buffer_a != buffer_b {
                return Ok(false);
            }
            if n == 0 {
                return Ok(true);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::io::Write;

    use tempfile::tempdir;

    use crate::{
        database::file::FileHash,
        filemanager::{FileManager, utils},
    };

    #[test]
    fn test_move_file() {
        // TODO: test different mounting points
        let appdir = tempdir().expect("could not create temp dir");
        let filedir = tempdir().expect("could not create temp dir");
        let filepath = filedir.path().join("temp_note.txt");
        let mut file = File::create(&filepath).expect("could not create file in filedir");
        writeln!(file, "Some content for tmp file!").expect("could not write into file");
        assert!(appdir.path().exists());
        assert!(filepath.exists());

        let mut targetpath = appdir.path().join("files");
        std::fs::create_dir_all(&targetpath).expect("create folder error");
        assert!(targetpath.exists());
        targetpath.push("temp_note.txt");
        utils::move_file(&filepath, &targetpath).expect("moving file error");
        assert!(targetpath.exists());

        filedir.close().expect("could not destroy temp directory!");
        appdir.close().expect("could not destroy temp directory!");
    }

    #[test]
    fn test_take_file() {
        let appdir = tempdir().expect("could not create temp dir");
        let filedir = tempdir().expect("could not create temp dir");
        let filepath = filedir.path().join("temp_note.txt");
        let mut file = File::create(&filepath).expect("could not create file in filedir");
        writeln!(file, "Some content for tmp file!").expect("could not write into file");

        let fm = FileManager::open(appdir.path()).expect("io error");
        let hash = FileHash::from_path(&filepath).expect("hashing error");
        let targetpath = fm.take_file(&filepath, hash).expect("take file error");
        assert!(targetpath.exists());

        filedir.close().expect("could not destroy temp directory!");
        appdir.close().expect("could not destroy temp directory!");
    }

    #[test]
    fn test_compare_files() {
        let test_cases: Vec<(&[u8], &[u8], bool)> = vec![
            // identical arrays
            (b"hello", b"hello", true),
            // different content
            (b"hello", b"world", false),
            // same length, different bytes
            (b"\x01\x02\x03", b"\x01\x02\x04", false),
            // different lengths
            (b"\x01\x02", b"\x01\x02\x03", false),
            // one empty, one non-empty
            (b"", b"\x00", false),
            (b"\x00", b"", false),
            // both empty
            (b"", b"", true),
        ];

        for (mut left, mut right, equal) in test_cases {
            assert_eq!(
                utils::compare_readers(&mut left, &mut right).unwrap(),
                equal
            );
        }
    }
}
