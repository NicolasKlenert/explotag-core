use camino::Utf8Path;

use crate::{
    database::{
        DbInterface,
        file::{FileHash, FileModified},
        ids::InsertOutcome,
    },
    error::DataError,
    filemanager::{FileManager, utils},
    manager::data::{FileData, ImportData},
};

pub fn take_file(
    db: &mut DbInterface,
    fm: &mut FileManager,
    path: &Utf8Path,
    root: &Utf8Path,
) -> Result<(FileData, ImportData), DataError> {
    let hash = FileHash::from_path(path.as_std_path()).map_err(DataError::IOError)?;
    let modified = FileModified::from_path(path.as_std_path()).map_err(DataError::IOError)?;

    let db_path = fm.db_path(path, hash);
    let filename = path.file_name().unwrap_or("unnamed");

    let insertion = db.insert_file(
        filename, hash, &db_path, path, //path.strip_prefix(root).unwrap()
        modified,
    )?;

    // BUG: If the file is not movable, the database now has an entry without the corresponding file
    // BUG: However this can always happen and no information is lost. Thus this is fine.
    // BUG: We might want to check for moving privileges before to reducde the probability of this occuring
    let (id, duplicate, thumbnails) = match insertion {
        InsertOutcome::Inserted(id) => {
            // take file (move and create thumbnails)
            let thumbnails = fm.take_file(path, &db_path)?;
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
            fm.delete_file(path.as_std_path())?;
            let thumbnails = fm.get_thumbnails(&db_path);
            (id, true, thumbnails)
        }
    };
    // TODO: add path to thumbnail
    Ok((
        FileData::new(id, filename.to_owned(), db_path, thumbnails),
        ImportData::new(duplicate),
    ))
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::io::Write;

    use camino::Utf8PathBuf;
    use tempfile::tempdir;

    use crate::database::DatabaseConnection;
    use crate::filemanager::FileManager;

    #[test]
    fn test_take_file() {
        let appdir = tempdir().expect("could not create temp dir");
        let filedir = tempdir().expect("could not create temp dir");
        let mut conn = DatabaseConnection::dummy().unwrap();
        let mut db = conn.interface();
        let mut fm = FileManager::open(appdir.path().try_into().unwrap()).unwrap();
        let root = Utf8PathBuf::new();

        // file 1
        let filepath: Utf8PathBuf = filedir
            .path()
            .join("temp_note.txt")
            .try_into()
            .expect("test");
        let mut file = File::create(&filepath).expect("could not create file in filedir");
        writeln!(file, "Some content for tmp file!").expect("could not write into file");
        let (file, import) = super::take_file(&mut db, &mut fm, &filepath, &root)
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
        let (file2, import2) = super::take_file(&mut db, &mut fm, &filepath2, &root).unwrap();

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
        let (file3, import3) = super::take_file(&mut db, &mut fm, &filepath3, &root).unwrap();

        assert!(import3.duplicate);
        assert!(file3.path.exists());
        assert_eq!(file.path, file3.path);

        conn.close().expect("Could not close db");
        filedir.close().expect("could not destroy temp directory!");
        appdir.close().expect("could not destroy temp directory!");
    }
}
