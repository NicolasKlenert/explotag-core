use std::{
    error::Error,
    path::{Path, PathBuf},
};

use crate::{
    database::{
        Database,
        file::{FileHash, FileId, FileModified},
        tag::{NamedTag, manager::ManagerError},
    },
    datacatpure::{DataCaptureRule, DataCaptureRuleError},
    fm::FileManager,
};

#[derive(Debug, thiserror::Error)]
pub enum DataError {
    IOError,
    DBError,
    InvalidFilepath,
    InvalidPayload,
    InvalidTagname,
    InvalidCaptureRule,
    HashCollision,
}

impl std::fmt::Display for DataError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct FileData {
    id: FileId,
    // the path to the image (inside the app)
    path: PathBuf,
    thumbnail: Option<PathBuf>,
    // if the image was already found
    duplicate: bool,
    // extracted tags
    tags: Vec<(usize, NamedTag)>,
}

#[derive(Debug)]
pub struct DataManager {
    db: Database,
    fm: FileManager,
}

impl DataManager {
    /**
     * Connect to or create a new database with the given path as root
     */
    #[cfg(not(test))]
    pub fn open(folder: &Path) -> Result<Self, Box<dyn Error>> {
        // create folder if necessary
        std::fs::create_dir_all(folder)?;
        let path = folder.join("explotag.db");
        Ok(DataManager {
            db: Database::open(&path)?,
            fm: FileManager::open(folder),
        })
    }

    pub fn close(self) {
        // we might want to retry closing db multiple times...
        self.db.close().expect("Error when closing DB");
    }

    #[cfg(test)]
    pub fn dummy() -> Result<Self, Box<dyn Error>> {
        Ok(DataManager {
            db: Database::dummy()?,
            fm: FileManager::mockup(),
        })
    }

    /**
     * DEPRECATED
     *
     * Add the file to the watch list, but do not move the file. This makes sense if we want to register the image prior.
     * This method might create issues if the registered file or the path to it changes.
     */
    pub fn watch_file(&self, path: &Path) -> Result<FileId, DataError> {
        let hash = FileHash::from_path(path).map_err(|_| DataError::IOError)?;
        let modified = FileModified::from_path(path).map_err(|_| DataError::IOError)?;
        let path_str = path.to_str().ok_or(DataError::InvalidFilepath)?;
        if let Some(fileid) = self.db.get_fileid(hash) {
            let paths = self
                .db
                .get_filepaths(fileid)
                .map_err(|_| DataError::DBError)?;
            // check if files are the same (we check only with the first known occurence of the file)
            let (fails, other_path) = self.fm.check_file_hash(&paths, hash);
            // remove fails
            self.db.remove_filepaths(fileid, &fails);
            if let Some(other_path) = other_path
                && !self.fm.compare_external_files(path, other_path)
            {
                return Err(DataError::HashCollision);
            }
            // add file path
            self.db
                .add_filepath(fileid, path_str, modified)
                .map_err(|_| DataError::DBError)?;
            Ok(fileid)
        } else {
            // inserts file and path
            let fileid = self
                .db
                .insert_file(hash, path_str, modified)
                .map_err(|_| DataError::DBError)?;
            Ok(fileid)
        }
    }

    /**
     * Add the file to the manager. This also includes all necessary things like thumbnails.
     */
    pub fn take_file_with_rules(
        &self,
        path: &Path,
        rules: &[DataCaptureRule],
    ) -> Result<FileData, DataError> {
        let hash = FileHash::from_path(path).map_err(|_| DataError::IOError)?;
        let modified = FileModified::from_path(path).map_err(|_| DataError::IOError)?;
        let path_str = path.to_str().ok_or(DataError::InvalidFilepath)?;
        let (fileid, duplicate) = if let Some(fileid) = self.db.get_fileid(hash) {
            // check if files are the same
            if !self.fm.compare_files(path, hash) {
                return Err(DataError::HashCollision);
            }
            // add file path
            self.db
                .add_filepath(fileid, path_str, modified)
                .map_err(|_| DataError::DBError)?;
            // delete file (as it is a duplicate)
            self.fm.delete_file(path);
            (fileid, true)
        } else {
            // inserts file and path
            let fileid = self
                .db
                .insert_file(hash, path_str, modified)
                .map_err(|_| DataError::DBError)?;
            // move file
            self.fm
                .take_file(path, hash)
                .map_err(|_| DataError::IOError)?;
            (fileid, false)
        };
        // add tags corresponding to file paths (also we CAN check for file signatures: https://en.wikipedia.org/wiki/List_of_file_signatures)
        let tags = self.add_extracted_tags(fileid, path, rules)?;
        Ok(FileData {
            id: fileid,
            path: (),
            thumbnail: (),
            duplicate,
            tags,
        })
    }

    fn add_extracted_tags(
        &self,
        id: FileId,
        path: &Path,
        rules: &[DataCaptureRule],
    ) -> Result<Vec<(usize, NamedTag)>, DataError> {
        let mut extractions = Vec::new();
        for (index, rule) in rules.iter().enumerate() {
            if let Some(tag) = rule
                .extract(path.to_str().ok_or(DataError::InvalidFilepath)?)
                .map_err(|err| match err {
                    DataCaptureRuleError::Unknown
                    | DataCaptureRuleError::SyntaxError
                    | DataCaptureRuleError::TooSlow
                    | DataCaptureRuleError::MaxLengthExceeded
                    | DataCaptureRuleError::MaxInsertionsExceeded
                    | DataCaptureRuleError::CaptureNotFound
                    | DataCaptureRuleError::CaptureParseError => DataError::InvalidCaptureRule,
                    DataCaptureRuleError::InvalidPayloadType
                    | DataCaptureRuleError::InvalidPayload => DataError::InvalidPayload,
                })?
            {
                let tagid = self
                    .db
                    .upsert_tag(&tag.tagname, tag.payload.discriminant())
                    .map_err(|_| DataError::DBError)?;
                let payload = self
                    .db
                    // PERF: cloning here might be costly. We instead could use a borrowed payload (but need a new upsert for that...)
                    .upsert_payload(tag.payload.clone())
                    .map_err(|_| DataError::DBError)?;
                self.db
                    .add_tag(id, tagid, &payload)
                    .map_err(|err| match err {
                        ManagerError::DatabaseError => DataError::DBError,
                        ManagerError::NoSuchName => DataError::InvalidTagname,
                        ManagerError::NameAlreadyExists => DataError::InvalidTagname,
                        ManagerError::InvalidID => unreachable!(),
                        ManagerError::IncongruentUpdate => DataError::InvalidPayload,
                        ManagerError::InvalidPayload => DataError::InvalidPayload,
                    })?;
                extractions.push((index, tag));
            }
        }
        Ok(extractions)
    }
}
