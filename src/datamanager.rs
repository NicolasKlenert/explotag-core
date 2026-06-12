use std::{
    error::Error,
    path::{Path, PathBuf},
};

use camino::{Utf8Path, Utf8PathBuf};

use crate::{
    database::{
        Database,
        file::{FileHash, FileModified},
        ids::{FileId, InsertOutcome},
        tag::NamedTag,
    },
    datacatpure::{DataCaptureRule, DataCaptureRuleError, DataCaptureRules},
    error::{DataError, FileManagerError, TagManagerError},
    filemanager::{FileManager, utils},
};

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
    pub fn from_path(path: &Utf8PathBuf) -> FileCategory {
        let ext = path
            .extension()
            .map(|s| s.to_ascii_lowercase())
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
    /// internal name (do we need such a thing?)
    pub name: String,
    // folder path the image belongs to --> this is not unique for a file, so don't do that
    // pub folder: Utf8PathBuf,
    /// the path to the image (inside the app)
    pub path: Utf8PathBuf,
    /// catgeory of image (extracted from path)
    pub category: FileCategory,
    /// available thumbnails
    pub thumbnails: Option<Utf8PathBuf>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtendedFileData {
    pub id: FileId,
    // tags of the file
    pub tags: Vec<NamedTag>,
}

#[derive(Debug, Copy, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TagExtractionDataStatus {
    // This should never happen
    UnknownError,
    // Valid extraction, tag exists for file
    Valid,
    // Valid extraction, tag had to be created
    // NewlyCreated,
    // Invalid extraction, tag already exists on file (overwrite?)
    Overwrite,
    // Invalid extraction, tag already exists with different payload type
    InvalidPayloadType,
    // Payload String could not be converted
    InvalidPayload,
    // Database Error
    DBError,
    // Invalid Extraction Rule (should not happen)
    InvalidExtractionRule,
}

impl From<TagManagerError> for TagExtractionDataStatus {
    fn from(value: TagManagerError) -> Self {
        match value {
            TagManagerError::TagAlreadyExists(_) => TagExtractionDataStatus::Overwrite,
            TagManagerError::PayloadInvalid => TagExtractionDataStatus::InvalidPayload,
            TagManagerError::IncongruentPayloadKind { given, expected } => {
                TagExtractionDataStatus::InvalidPayloadType
            }
            _ => TagExtractionDataStatus::UnknownError,
        }
    }
}

impl From<DataCaptureRuleError> for TagExtractionDataStatus {
    fn from(value: DataCaptureRuleError) -> Self {
        match value {
            DataCaptureRuleError::InvalidPayloadType => TagExtractionDataStatus::InvalidPayloadType,
            DataCaptureRuleError::InvalidPayload => TagExtractionDataStatus::InvalidPayload,
            _ => TagExtractionDataStatus::InvalidExtractionRule,
        }
    }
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
    pub fn new(
        id: FileId,
        name: String,
        path: Utf8PathBuf,
        thumbnails: Option<Utf8PathBuf>,
    ) -> FileData {
        let category = FileCategory::from_path(&path);
        FileData {
            id,
            name,
            path,
            category,
            thumbnails,
        }
    }

    pub fn thumbnails(&mut self, v: Utf8PathBuf) {
        self.thumbnails = Some(v);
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
    pub fn open(folder: &Utf8Path) -> Result<Self, Box<dyn Error>> {
        // create folder if necessary
        std::fs::create_dir_all(folder)?;
        let path = folder.join("explotag.db");
        Ok(DataManager {
            db: Database::open(path.as_std_path())?,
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
    #[deprecated]
    pub fn take_file_with_rules(
        &mut self,
        path: &Utf8Path,
        root: &Utf8Path,
        rules: &DataCaptureRules,
    ) -> Result<(FileData, ImportData), DataError> {
        // TODO: add the thumbnails and already exisiting tags to it!
        // WE DO NOT OVERWRITE EXISITING DATA! --> insead we have a special status for them in ImportData!
        let (file, mut import) = self.take_file(path, root)?;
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
    fn take_file(
        &mut self,
        path: &Utf8Path,
        root: &Utf8Path,
    ) -> Result<(FileData, ImportData), DataError> {
        let hash = FileHash::from_path(path.as_std_path()).map_err(DataError::IOError)?;
        let modified = FileModified::from_path(path.as_std_path()).map_err(DataError::IOError)?;

        let db_path = self.fm.db_path(path, hash);
        let filename = path.file_name().unwrap_or("unnamed");

        let insertion = self.db.insert_file(
            filename,
            hash,
            &db_path,
            path.strip_prefix(root).unwrap(),
            modified,
        )?;

        // BUG: If the file is not movable, the database now has an entry without the corresponding file
        // BUG: However this can always happen and no information is lost. Thus this is fine.
        // BUG: We might want to check for moving privileges before to reducde the probability of this occuring
        let (id, duplicate, thumbnails) = match insertion {
            InsertOutcome::Inserted(id) => {
                // take file (move and create thumbnails)
                let thumbnails = self.fm.take_file(path, &db_path)?;
                (id, false, thumbnails)
            }
            InsertOutcome::Duplicate(id) => {
                // check if files are the same
                if !utils::compare_files(path.as_std_path(), db_path.as_std_path())
                    .map_err(DataError::IOError)?
                {
                    return Err(DataError::HashCollision);
                }
                // delete file (as it is a duplicate)
                self.fm.delete_file(path.as_std_path())?;
                let thumbnails = self.fm.get_thumbnails(&db_path);
                (id, true, thumbnails)
            }
        };
        // TODO: add path to thumbnail
        Ok((
            FileData::new(id, filename.to_owned(), db_path, thumbnails),
            ImportData::new(duplicate),
        ))
    }

    fn add_extracted_tags(
        &mut self,
        id: FileId,
        path: &Utf8Path,
        rules: &DataCaptureRules,
    ) -> Result<Vec<TagExtractionData>, DataError> {
        let mut extractions = Vec::new();
        for (index, rule) in rules.iter().enumerate() {
            if let Some((tag, status)) = self.extract_to_db(id, path, rule) {
                extractions.push(TagExtractionData {
                    rule: index,
                    tag,
                    status,
                });
            }
        }
        Ok(extractions)
    }

    fn extract_to_db(
        &mut self,
        id: FileId,
        path: &Utf8Path,
        rule: &DataCaptureRule,
    ) -> Option<(NamedTag, TagExtractionDataStatus)> {
        // let Some(path) = path.to_str() else {
        //     return Some((NamedTag::empty(), TagExtractionDataStatus::UnknownError));
        // };
        let tag = match rule.extract(path) {
            Ok(Some(tag)) => tag,
            Ok(None) => return None,
            Err(err) => return Some((NamedTag::empty(), err.into())),
        };
        let tag_id = match self
            .db
            .resert_tagname(&tag.tagname, tag.payload.discriminant())
            .map_err(Into::<TagExtractionDataStatus>::into)
        {
            Ok(tag_id) => tag_id,
            Err(status) => return Some((tag, status)),
        };
        let status = self
            .db
            .add_tag(id, tag_id, &tag.payload)
            .map_err(Into::<TagExtractionDataStatus>::into)
            .err()
            .unwrap_or(TagExtractionDataStatus::Valid);
        Some((tag, status))
    }
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::io::Write;

    use camino::Utf8PathBuf;
    use tempfile::tempdir;

    use crate::datamanager::DataManager;

    #[test]
    fn test_take_file() {
        let appdir = tempdir().expect("could not create temp dir");
        let filedir = tempdir().expect("could not create temp dir");
        let mut dm = DataManager::open(appdir.path().try_into().unwrap())
            .expect("could not create data manager");
        let root = Utf8PathBuf::new();

        // file 1
        let filepath: Utf8PathBuf = filedir
            .path()
            .join("temp_note.txt")
            .try_into()
            .expect("test");
        let mut file = File::create(&filepath).expect("could not create file in filedir");
        writeln!(file, "Some content for tmp file!").expect("could not write into file");
        let (file, import) = dm
            .take_file(&filepath, &root)
            .expect("take_file should not create an error");

        assert!(!import.duplicate);
        assert!(file.path.exists());
        assert!(import.extracted_tags.is_empty());

        // file 2
        let filepath2: Utf8PathBuf = filedir
            .path()
            .join("temp_note2.txt")
            .try_into()
            .expect("test");
        let mut file2 = File::create(&filepath2).expect("could not create file");
        writeln!(file2, "Some content for tmp file 2!").expect("could not write into file");
        let (file2, import2) = dm.take_file(&filepath2, &root).unwrap();

        assert!(!import2.duplicate);
        assert!(file2.path.exists());

        // duplicate file
        let filepath3: Utf8PathBuf = filedir
            .path()
            .join("temp_note3.txt")
            .try_into()
            .expect("test");
        let mut file3 = File::create(&filepath3).expect("could not create file in filedir");
        writeln!(file3, "Some content for tmp file!").expect("could not write into file");
        let (file3, import3) = dm.take_file(&filepath3, &root).unwrap();

        assert!(import3.duplicate);
        assert!(file3.path.exists());
        assert_eq!(file.path, file3.path);

        dm.close();
        filedir.close().expect("could not destroy temp directory!");
        appdir.close().expect("could not destroy temp directory!");
    }
}
