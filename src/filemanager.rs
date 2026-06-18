use camino::{Utf8Path, Utf8PathBuf};
use image::ImageReader;

use crate::error::FileManagerError;
use crate::{database::file::FileHash, error::OptionalExtension};
use std::path::Path;

/**
 * FileManager acts on the real files on the PC.
 *
 * In test cases, one should use a temporary directory.
 */
#[derive(Debug, Clone)]
pub struct FileManager {
    file_folder: Utf8PathBuf,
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
    pub fn open(path: &Utf8Path) -> Result<Self, std::io::Error> {
        // create files folder if it does not exist yet
        let file_folder = path.join("files");
        std::fs::create_dir_all(&file_folder)?;
        Ok(Self { file_folder })
    }

    /**
     * Take the file into the database. Returns the path to the image in the database and potential thumbnails.
     */
    pub fn take_file(
        &self,
        from: &Utf8Path,
        to: &Utf8Path,
    ) -> Result<Option<Utf8PathBuf>, FileManagerError> {
        utils::move_file(from.as_std_path(), to.as_std_path())
            .map_err(FileManagerError::IOError)?;
        let thumbnail = Self::thumbnail(to)?;
        Ok(thumbnail)
    }

    pub fn get_thumbnails(&self, path: &Utf8Path) -> Option<Utf8PathBuf> {
        let thumbnail_path = Self::thumbnail_path(path, 256);
        if thumbnail_path.exists() {
            Some(thumbnail_path)
        } else {
            None
        }
    }

    /**
     * Returns true if a thumbnail was created.
     */
    fn thumbnail(path: &Utf8Path) -> Result<Option<Utf8PathBuf>, FileManagerError> {
        let result = ImageReader::open(path)
            .map_err(FileManagerError::IOError)?
            .decode()
            .map_err(convert)
            .optional()?;
        let Some(image) = result else {
            return Ok(None);
        };
        let size = 256;
        if image.height() <= size || image.width() <= size {
            return Ok(None);
        }
        let thumbnail = image.resize(256, 256, image::imageops::FilterType::Lanczos3);
        let thumbnail_path = Self::thumbnail_path(path, 256);
        thumbnail.save(&thumbnail_path).map_err(convert)?;
        Ok(Some(thumbnail_path))
    }

    /// Generates the path of the thumbnail
    fn thumbnail_path(path: &Utf8Path, size: usize) -> Utf8PathBuf {
        let mut filename = path
            .file_stem()
            .expect("thumnbail path given has no filename")
            .to_string();
        filename.push_str("_t");
        filename.push_str(size.to_string().as_str());
        let ext = path.extension().unwrap_or(".jpg");
        let mut res: Utf8PathBuf = path.into();
        res.set_file_name(filename);
        res.set_extension(ext);
        res
    }

    /**
     * Delete file from the specified location (as the file is a duplicate).
     */
    pub fn delete_file(&self, path: &Path) -> Result<(), FileManagerError> {
        utils::delete_file(path).map_err(FileManagerError::IOError)
    }
    // /**
    //  * Remove file from the database and do NOT restore it somewhere else.
    //  */
    // pub fn remove_file(&self) {
    //     todo!()
    // }
    // /**
    //  * Remove file fromt the database and restore its locations (which were saved).
    //  */
    // pub fn expell_file(&self) {
    //     todo!()
    // }

    // /**
    //  * Given paths and file hash, we check if the given files have the given hash. The first path which coincides with the hash is returned.
    //  * All previously tried Paths which do NOT work are also returned to be then removed from the database.
    //  */
    // pub fn check_file_hash<'b>(
    //     &self,
    //     paths: &'b [PathBuf],
    //     hash: FileHash,
    // ) -> (Vec<&'b Path>, Option<&'b Path>) {
    //     // let mut fails = Vec::new();
    //     todo!()
    // }

    pub fn db_path(&self, ext_path: &Utf8Path, hash: FileHash) -> Utf8PathBuf {
        let mut path = self.file_folder.to_path_buf();
        path.push(hash.to_string());
        let ext = ext_path.extension().unwrap_or_default();
        path.set_extension(ext);
        path
    }
}

pub struct ProgressInfo {
    current: u64,
    total: u64,
}

pub mod utils {
    use std::{
        fs::{self, File},
        io::{self, Read, Write},
        path::Path,
    };

    use crate::filemanager::ProgressInfo;

    // pub fn reference_file(from: &Path, to: &Path) {
    //     todo!()
    // }

    /**
     * Moves file, works for different mounting points by copying and deleting file.
     * No progress information can be created as fs::copy is used.
     */
    pub fn move_file(from: &Path, to: &Path) -> io::Result<()> {
        let result = fs::rename(from, to);
        let Err(err) = result else { return Ok(()) };
        if err.kind() == io::ErrorKind::CrossesDevices {
            // different mounting points, we need to copy and delete
            fs::copy(from, to)?;
            fs::remove_file(from)
        } else {
            Err(err)
        }
    }

    /**
     * Moves file; works for different mounting points by copying and deleting file.
     * Progress information is streamed.
     *
     * A function callback is used, but a "Sender" trait would also work!
     * The callback takes progress information and shall return a boolean.
     * If the boolean is true, the copying of the file is aborted and an error is returned.
     *
     * PERF: This version is noticable slower than move_file and might not be the correct choice.
     */
    pub fn move_file_with_progress(
        from: &Path,
        to: &Path,
        mut send: impl FnMut(ProgressInfo) -> bool,
    ) -> io::Result<()> {
        let result = fs::rename(from, to);
        let Err(err) = result else { return Ok(()) };
        if err.kind() == io::ErrorKind::CrossesDevices {
            // different mounting points, we need to copy and delete
            let mut from_file = File::open(from)?;
            let mut to_file = File::create_new(to)?;
            let total = from_file.metadata()?.len();
            let mut current = 0;
            let mut buf = [0; 1024 * 16];
            loop {
                let read_bytes = from_file.read(&mut buf)?;
                if read_bytes == 0 {
                    break;
                }
                let written_bytes = to_file.write(&buf[..read_bytes])?;
                if written_bytes != read_bytes {
                    return Err(io::ErrorKind::StorageFull.into());
                }
                current += written_bytes as u64;
                let abort = send(ProgressInfo { current, total });
                if abort {
                    return Err(io::ErrorKind::Interrupted.into());
                }
            }
            Ok(())
        } else {
            Err(err)
        }
    }

    pub fn delete_file(path: &Path) -> io::Result<()> {
        std::fs::remove_file(path)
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
    use std::io::Write;
    use std::{fs::File, path::PathBuf};

    use camino::Utf8PathBuf;
    use tempfile::{NamedTempFile, tempdir};

    use crate::{
        database::file::FileHash,
        filemanager::{FileManager, utils},
        mounts::mountinfos,
    };

    #[test]
    fn test_move_file() {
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
        let filepath: Utf8PathBuf = filedir.path().join("temp_note.txt").try_into().unwrap();
        let mut file = File::create(&filepath).expect("could not create file in filedir");
        writeln!(file, "Some content for tmp file!").expect("could not write into file");

        let fm = FileManager::open(appdir.path().try_into().unwrap()).expect("io error");
        let hash = FileHash::from_path(filepath.as_std_path()).expect("hashing error");
        let targetpath = fm.db_path(&filepath, hash);
        let thumbnail = fm
            .take_file(&filepath, &targetpath)
            .expect("take file error");
        assert!(targetpath.exists());
        assert!(thumbnail.is_none());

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

    fn get_two_mounts() -> Option<(PathBuf, PathBuf)> {
        let mounts = mountinfos().expect("test");
        let mut mount1 = None;
        let mut mount2 = None;
        for mount in mounts {
            if mount.readonly.is_none_or(|val| !val) {
                if mount1.is_none() {
                    mount1 = Some(mount.path.clone());
                } else if mount2.is_none() {
                    mount2 = Some(mount.path.clone());
                    break;
                }
            }
        }
        Some((mount1?, mount2?))
    }

    #[test]
    fn test_move_file_different_mounts() {
        let Some((mount1, mount2)) = get_two_mounts() else {
            return;
        };
        let mut from = NamedTempFile::new_in(mount1).expect("test");
        writeln!(from, "Some content for tmp file!").expect("could not write into file");
        let to = mount2.join(from.path().file_name().expect("test"));
        utils::move_file(from.path(), &to).expect("test");
        assert!(to.exists());
        // move file back so we clear it correctly
        utils::move_file(&to, from.path()).expect("test");
        from.close().expect("test");
    }
}
