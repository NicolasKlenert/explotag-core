use std::{error::Error, path::Path};

use crate::{
    database::{
        Database,
        file::{FileHash, FileId, FileModified},
        tag::manager::ManagerError,
    },
    datacatpure::DataCaptureRule,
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
     * Add the file to the watch list, but do not move the file. This makes sense if we want to register the image prior.
     * This method might create issues if the registered file or the path to it changes.
     */
    pub fn add_file(&self, path: &Path) -> Result<FileId, DataError> {
        let hash = FileHash::from_path(path).map_err(|_| DataError::IOError)?;
        let modified = FileModified::from_path(path).map_err(|_| DataError::IOError)?;
        let path_str = path.to_str().ok_or(DataError::InvalidFilepath)?;
        if let Some(fileid) = self.db.get_fileid(hash) {
            let paths = self
                .db
                .get_filepaths(fileid)
                .map_err(|_| DataError::DBError)?;
            // check if files are the same (we check only with the first known occurence of the file)
            let other_path = paths
                .into_iter()
                .find_map(|path| {
                    if FileHash::from_path(&path).is_ok() {
                        Some(path)
                    } else {
                        None
                    }
                })
                .ok_or(DataError::HashCollision)?;
            if !self.fm.compare_external_files(path, &other_path) {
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
     * Add the file to the manager
     *
     * TODO: CaptureRules are kinda okay but collections are not that rigid.
     * TODO: Instead, we want to register images and add tags WITHOUT moving them!
     * TODO: For that, we just assume that hashes are unique! (we do not compare files)
     */
    pub fn take_file_with_rules(
        &self,
        path: &Path,
        rules: &[DataCaptureRule],
    ) -> Result<(), DataError> {
        let hash = FileHash::from_path(path).map_err(|_| DataError::IOError)?;
        let modified = FileModified::from_path(path).map_err(|_| DataError::IOError)?;
        let path_str = path.to_str().ok_or(DataError::InvalidFilepath)?;
        if let Some(fileid) = self.db.get_fileid(hash) {
            // check if files are the same
            if !self.fm.compare_files(path, hash) {
                return Err(DataError::HashCollision);
            }
            // add file path
            self.db
                .add_filepath(fileid, path_str, modified)
                .map_err(|_| DataError::DBError)?;
            // add tags corresponding to file paths
            self.add_extracted_tags(fileid, path, rules)?;
            // delete file (as it is a duplicate)
            self.fm.delete_file(path);
        } else {
            // inserts file and path
            let fileid = self
                .db
                .insert_file(hash, path_str, modified)
                .map_err(|_| DataError::DBError)?;
            // add tags corresponding to file paths
            self.add_extracted_tags(fileid, path, rules)?;
            // move file
            self.fm.take_file(path, hash);
        }
        Ok(())
    }

    fn add_extracted_tags(
        &self,
        id: FileId,
        path: &Path,
        rules: &[DataCaptureRule],
    ) -> Result<(), DataError> {
        for rule in rules {
            if let Some((tagname, payload, kind)) = rule
                .extract(path.to_str().ok_or(DataError::InvalidFilepath)?)
                .map_err(|_| DataError::InvalidCaptureRule)?
            {
                self.db
                    .add_string_tag(id, &tagname, &payload, kind)
                    .map_err(|err| match err {
                        ManagerError::DatabaseError => DataError::DBError,
                        ManagerError::NoSuchName => DataError::InvalidTagname,
                        ManagerError::NameAlreadyExists => DataError::InvalidTagname,
                        ManagerError::InvalidID => unreachable!(),
                        ManagerError::IncongruentUpdate => DataError::InvalidPayload,
                        ManagerError::InvalidPayload => DataError::InvalidPayload,
                    })?;
            }
        }
        Ok(())
    }
}
