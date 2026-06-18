pub mod data;
pub mod pool;
pub mod task;

use std::{error::Error, path::Path};

use camino::{Utf8Path, Utf8PathBuf};

use crate::{
    database::{DatabaseConnection, ids::FileId, tag::NamedTag},
    datacatpure::{DataCaptureRule, DataCaptureRules},
    error::DataError,
    filemanager::FileManager,
    manager::{
        data::{FileData, ImportData, TagExtractionData, TagExtractionDataStatus},
        pool::Pool,
    },
};

/**
 * This small helper function helps the compiler and acts as a type hint.
 */
fn convert<T: Into<DataError>>(err: T) -> DataError {
    err.into()
}

// TODO: datamanager should be upgraded. We not only have a filemanager access, but basically the datamanager IS the DbState.
// TODO: This means it is created in the startup phase of tauri (in main.rs) and it creates a writing connection as well as the
// TODO: connection pool. All commands reference the DataManager!
// TODO This means DateManager is inherently async and we should use the tokio crate here.

// TODO: As deadpool acts on sqlite and our db functions are just specialization, we can "convert" a connection do a database object without any cost.
// TODO: So even we only get a rusqlite::Connectin from deadpool_sqlite we can convert it to Database and use that.
// TODO: We can even add a trait extension to make it easier.
// TODO: Better: Use our own pool (which for now can use deadpool and convert to or database)

#[derive(Debug)]
pub struct DataManager {
    pool: Pool,
    // writer_tx: mpsc::Sender<WriteCommand>,
    // db: DbInterface,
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

        // create a seperate connection and initialize the database
        DatabaseConnection::open(&path)?;

        Ok(DataManager {
            pool: Pool::new(&path),
            // db: DbInterface::open(path.as_std_path())?,
            fm: FileManager::open(folder.try_into()?)?,
        })
    }

    pub fn close(self) {
        self.pool.close();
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
        todo!();
        // TODO: add the thumbnails and already exisiting tags to it!
        // WE DO NOT OVERWRITE EXISITING DATA! --> insead we have a special status for them in ImportData!
        // let (file, mut import) = self.take_file(path, root)?;
        // add tags corresponding to file paths (also we CAN check for file signatures: https://en.wikipedia.org/wiki/List_of_file_signatures)
        // let tags = self.add_extracted_tags(file.id, path, rules)?;
        // import.extracted_tags(tags);
        // Ok((file, import))
    }

    /**
     * File is imported into datamanager.
     *
     * TODO: no thumbnail data is yet returned. Must be done.
     */
    pub async fn take_file(
        &self,
        path: &Path,
        root: &Path,
    ) -> Result<(FileData, ImportData), DataError> {
        let mut fm = self.fm.clone();
        let path: Utf8PathBuf = path.to_str().ok_or(DataError::FilepathInvalid)?.into();
        let root: Utf8PathBuf = root.to_str().ok_or(DataError::FilepathInvalid)?.into();
        self.pool
            .get()
            .await?
            .interact(move |mut db| task::take_file(&mut db, &mut fm, &path, &root))
            .await?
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
        todo!()
        // // let Some(path) = path.to_str() else {
        // //     return Some((NamedTag::empty(), TagExtractionDataStatus::UnknownError));
        // // };
        // let tag = match rule.extract(path) {
        //     Ok(Some(tag)) => tag,
        //     Ok(None) => return None,
        //     Err(err) => return Some((NamedTag::empty(), err.into())),
        // };
        // let tag_id = match self
        //     .db
        //     .resert_tagname(&tag.tagname, tag.payload.discriminant())
        //     .map_err(Into::<TagExtractionDataStatus>::into)
        // {
        //     Ok(tag_id) => tag_id,
        //     Err(status) => return Some((tag, status)),
        // };
        // let status = self
        //     .db
        //     .add_tag(id, tag_id, &tag.payload)
        //     .map_err(Into::<TagExtractionDataStatus>::into)
        //     .err()
        //     .unwrap_or(TagExtractionDataStatus::Valid);
        // Some((tag, status))
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::{fs::File, path::Path};
    use tempfile::tempdir;

    use crate::manager::DataManager;

    #[tokio::test]
    async fn test_take_file() {
        let appdir = tempdir().expect("could not create temp dir");
        let filedir = tempdir().expect("could not create temp dir");
        let dm = DataManager::open(appdir.path()).expect("could not create datamanager");
        let root = Path::new("");

        // file 1
        let filepath = filedir.path().join("temp_note.txt");
        let mut file = File::create(&filepath).expect("could not create file in filedir");
        writeln!(file, "Some content for tmp file!").expect("could not write into file");

        dm.take_file(&filepath, root).await.unwrap();

        dm.close();
        filedir.close().expect("could not destroy temp directory!");
        appdir.close().expect("could not destroy temp directory!");
    }
}
