use std::{
    error::Error,
    path::{Path, PathBuf},
};

use crate::{
    database::{
        Database,
        file::{FileHash, FileId, FileModified},
        tag::NamedTag,
    },
    datacatpure::{DataCaptureRuleError, DataCaptureRules},
    error::{DataError, FileManagerError},
    filemanager::{FileManager, utils},
};

/**
 * This small helper function helps the compiler and acts as a type hint.
 */
fn convert_fme(err: FileManagerError) -> DataError {
    err.into()
}

/**
 * This small helper function helps the compiler and acts as a type hint.
 */
fn convert<T: Into<DataError>>(err: T) -> DataError {
    err.into()
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FileCategory {
    Unknown,
    Audio,
    Image,
    Text,
    /// Data which defines a page layout. E.g. PDFs.
    Document,
}

impl FileCategory {
    pub fn from_path(path: &Path) -> FileCategory {
        let ext = path
            .extension()
            .map(|os| os.to_str().unwrap_or_default().to_ascii_lowercase())
            .unwrap_or_default();
        match ext.as_str() {
            // AVIF, BMP, DDS, EXR, FF, GIF, HDR, ICO, JPEG, PNG, PNM, QOI, TGA, TIFF, and WebP
            "png" | "jpg" | "jpeg" | "webp" | "avif" | "bmp" | "dds" | "exr" | "ff" | "gif"
            | "hdr" | "ico" | "pnm" | "qoi" | "tga" | "tiff" => FileCategory::Image,
            _ => FileCategory::Unknown,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileData {
    pub id: FileId,
    pub name: String,
    // the path to the image (inside the app)
    pub path: PathBuf,
    // catgeory of image (extracted from path)
    pub category: FileCategory,
    // tags of the file
    pub tags: Vec<NamedTag>,
    // available thumbnails
    pub thumbnails: Vec<PathBuf>,
}

#[derive(Debug, Copy, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TagExtractionDataStatus {
    Valid,
    NewlyCreated,
    Overwrite,
    InvalidPayloadType,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TagExtractionData {
    pub rule: usize,
    pub tag: NamedTag,
    pub status: TagExtractionDataStatus,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportData {
    // if the image was already found
    pub duplicate: bool,
    // extracted tags
    pub extracted_tags: Vec<TagExtractionData>,
}

impl FileData {
    pub fn new(id: FileId, name: String, path: PathBuf) -> FileData {
        let category = FileCategory::from_path(&path);
        FileData {
            id,
            name,
            path,
            category,
            tags: Vec::new(),
            thumbnails: Vec::new(),
        }
    }

    pub fn thumbnails(&mut self, v: Vec<PathBuf>) {
        self.thumbnails = v;
    }
}

impl ImportData {
    pub fn new(duplicate: bool) -> ImportData {
        ImportData {
            duplicate,
            extracted_tags: Vec::new(),
        }
    }

    pub fn extracted_tags(&mut self, tags: Vec<TagExtractionData>) {
        self.extracted_tags = tags;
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
    pub fn open(folder: &Path) -> Result<Self, Box<dyn Error>> {
        // create folder if necessary
        std::fs::create_dir_all(folder)?;
        let path = folder.join("explotag.db");
        Ok(DataManager {
            db: Database::open(&path)?,
            fm: FileManager::open(folder)?,
        })
    }

    pub fn close(self) {
        // we might want to retry closing db multiple times...
        self.db.close().expect("Error when closing DB");
    }

    // /**
    //  * DEPRECATED
    //  *
    //  * Add the file to the watch list, but do not move the file. This makes sense if we want to register the image prior.
    //  * This method might create issues if the registered file or the path to it changes.
    //  */
    // pub fn watch_file(&self, path: &Path) -> Result<FileId, DataError> {
    //     let hash = FileHash::from_path(path).map_err(|_| DataError::IOError)?;
    //     let modified = FileModified::from_path(path).map_err(|_| DataError::IOError)?;
    //     let path_str = path.to_str().ok_or(DataError::InvalidFilepath)?;
    //     if let Some(fileid) = self.db.get_fileid(hash) {
    //         let paths = self
    //             .db
    //             .get_filepaths(fileid)
    //             .map_err(|_| DataError::DBError)?;
    //         // check if files are the same (we check only with the first known occurence of the file)
    //         let (fails, other_path) = self.fm.check_file_hash(&paths, hash);
    //         // remove fails
    //         self.db.remove_filepaths(fileid, &fails);
    //         if let Some(other_path) = other_path
    //             && !self.fm.compare_external_files(path, other_path)
    //         {
    //             return Err(DataError::HashCollision);
    //         }
    //         // add file path
    //         self.db
    //             .add_filepath(fileid, path_str, modified)
    //             .map_err(|_| DataError::DBError)?;
    //         Ok(fileid)
    //     } else {
    //         // inserts file and path
    //         let fileid = self
    //             .db
    //             .insert_file(hash, path_str, modified)
    //             .map_err(|_| DataError::DBError)?;
    //         Ok(fileid)
    //     }
    // }

    /**
     * Add the file to the manager. This also includes all necessary things like thumbnails.
     */
    pub fn take_file_with_rules(
        &self,
        path: &Path,
        rules: &DataCaptureRules,
    ) -> Result<(FileData, ImportData), DataError> {
        // TODO: add the thumbnails and already exisiting tags to it! -> Should tags be unique? Would be easier that way!
        // WE DO NOT OVERWRITE EXISITING DATA! --> insead we have a special status for them in ImportData!
        let (file, mut import) = self.take_file(path)?;
        // add tags corresponding to file paths (also we CAN check for file signatures: https://en.wikipedia.org/wiki/List_of_file_signatures)
        let tags = self.add_extracted_tags(file.id, path, rules)?;
        import.extracted_tags(tags);
        Ok((file, import))
    }

    /**
     * File is imported into datamanager.
     *
     * TODO: no thumbnail data is yet returned. Must be done.
     */
    fn take_file(&self, path: &Path) -> Result<(FileData, ImportData), DataError> {
        let hash = FileHash::from_path(path).map_err(DataError::IOError)?;
        let modified = FileModified::from_path(path).map_err(DataError::IOError)?;
        let ext_str = path.to_str().ok_or(DataError::FilepathInvalid)?;
        if let Some(data) = self.db.get_file_data(hash) {
            // check if files are the same
            if !utils::compare_files(path, &data.path).map_err(DataError::IOError)? {
                return Err(DataError::HashCollision);
            }
            // add file path
            self.db
                .add_filepath(data.id, ext_str, modified)
                .map_err(|_| DataError::DBError)?;
            // delete file (as it is a duplicate)
            self.fm.delete_file(path);
            Ok((data, ImportData::new(true)))
        } else {
            // move file
            let db_path = self.fm.take_file(path, hash).map_err(convert)?;
            let filename: String = path
                .file_name()
                .map(|os| os.to_str().unwrap_or("unnamed"))
                .unwrap_or("unnamed")
                .into();
            // inserts file and path
            let fileid = self
                .db
                .insert_file(
                    &filename,
                    hash,
                    db_path.to_str().ok_or(DataError::FilepathInvalid)?,
                    ext_str,
                    modified,
                )
                .map_err(|_| DataError::DBError)
                // move file back
                .inspect_err(|_| {
                    utils::move_file(&db_path, path)
                        .expect("Database error and file could not be moved back!")
                })?;
            Ok((
                FileData::new(fileid, filename, db_path),
                ImportData::new(false),
            ))
        }
    }

    fn add_extracted_tags(
        &self,
        id: FileId,
        path: &Path,
        rules: &DataCaptureRules,
    ) -> Result<Vec<TagExtractionData>, DataError> {
        let mut extractions = Vec::new();
        for (index, rule) in rules.iter().enumerate() {
            if let Some(tag) = rule
                .extract(path.to_str().ok_or(DataError::FilepathInvalid)?)
                .map_err(|err| match err {
                    DataCaptureRuleError::Unknown
                    | DataCaptureRuleError::SyntaxError
                    | DataCaptureRuleError::TooSlow
                    | DataCaptureRuleError::MaxLengthExceeded
                    | DataCaptureRuleError::MaxInsertionsExceeded
                    | DataCaptureRuleError::CaptureNotFound
                    | DataCaptureRuleError::CaptureParseError => DataError::CaptureRuleInvalid,
                    DataCaptureRuleError::InvalidPayloadType
                    | DataCaptureRuleError::InvalidPayload => DataError::PayloadInvalid,
                })?
            {
                // TODO: DO NOT upsert (or at least only as an option), but return "error" if already set
                let status = todo!();
                let tagid = self
                    .db
                    .upsert_tag(&tag.tagname, tag.payload.discriminant())
                    .map_err(|_| DataError::DBError)?;
                let payload = self
                    .db
                    // PERF: cloning here might be costly. We instead could use a borrowed payload (but need a new upsert for that...)
                    .upsert_payload(tag.payload.clone())
                    .map_err(|_| DataError::DBError)?;
                self.db.add_tag(id, tagid, &payload).map_err(convert)?;
                extractions.push(TagExtractionData {
                    rule: index,
                    tag,
                    status,
                });
            }
        }
        Ok(extractions)
    }
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::io::Write;

    use tempfile::tempdir;

    use crate::datacatpure::DataCaptureRules;
    use crate::datamanager::DataManager;

    #[test]
    fn test_file_import() {
        let appdir = tempdir().expect("could not create temp dir");
        let filedir = tempdir().expect("could not create temp dir");
        let filepath = filedir.path().join("temp_note.txt");
        let mut file = File::create(&filepath).expect("could not create file in filedir");
        writeln!(file, "Some content for tmp file!").expect("could not write into file");
        let dm = DataManager::open(appdir.path()).expect("could not create data manager");
        let rules = DataCaptureRules::default();

        let (file, import) = dm
            .take_file_with_rules(&filepath, &rules)
            .expect("take_file should not create an error");

        assert!(!import.duplicate);
        assert!(file.path.exists());
        assert!(import.extracted_tags.is_empty());

        dm.close();
        filedir.close().expect("could not destroy temp directory!");
        appdir.close().expect("could not destroy temp directory!");
    }
}
