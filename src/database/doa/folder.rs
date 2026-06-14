use camino::Utf8Path;

use crate::{
    database::{DbInterface, Transaction, file::FileModified, ids::FileId},
    error::DataError,
    extensions::utf8_path_ext::Utf8PathExt,
};

impl<'conn> DbInterface<'conn> {
    /**
     * Create all folders in path. Path must be a directory.
     */
    pub fn insert_folders(&mut self, path: &Utf8Path) -> Result<(), DataError> {
        let tx = self.transaction()?;
        tx.insert_folders(path)?;
        tx.commit()?;
        Ok(())
    }

    pub fn has_folder(&self, path: &Utf8Path) -> Result<bool, DataError> {
        let (parent, name) = path.split_parent();
        self.conn
            .prepare("SELECT 1 FROM folder WHERE name = ?1 AND parent is ?2")
            .unwrap()
            .exists((name, parent.map(|path| path.as_str())))
            .map_err(|err| DataError::DBError(err.into()))
    }
}

impl<'conn> Transaction<'conn> {
    /// Upsert filepath entry
    pub fn insert_file_path(
        &self,
        id: FileId,
        path: impl AsRef<str>,
        modified: FileModified,
    ) -> Result<(), DataError> {
        let (folder, filename) = Utf8Path::new(path.as_ref()).split_parent();
        // ON CONFLICT(path) DO UPDATE SET fileid = excluded.fileid, modified = ?4
        self.tx
            .prepare("INSERT INTO filepath (fileid, name, parent, added, modified) VALUES (?1,?2,?3,unixepoch(CURRENT_TIMESTAMP),?4)")
            .unwrap()
            .insert((id, filename, folder.map(|utf| utf.as_str()), modified))
            .map(|_| ())
            .map_err(|err| DataError::DBError(err.into()))
    }

    pub fn insert_folders(&self, path: &Utf8Path) -> Result<(), DataError> {
        for dir in path.trim_root().ancestors() {
            if !dir.is_empty() {
                self.insert_folder(dir)?;
            }
        }
        Ok(())
    }

    fn insert_folder(&self, path: &Utf8Path) -> Result<(), DataError> {
        let (parent, filename) = path.split_parent();
        self.tx
            .prepare("INSERT INTO folder (name, parent) VALUES (?1, ?2) ON CONFLICT DO NOTHING")
            .unwrap()
            .execute((filename, parent.map(|path| path.as_str())))
            .map_err(|err: rusqlite::Error| DataError::DBError(err.into()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use camino::Utf8Path;

    use crate::database::DatabaseConnection;

    #[test]
    fn test_database_insert_folders() {
        let mut db = DatabaseConnection::dummy().unwrap();
        let mut db = db.interface();
        let path = Utf8Path::new(r"C:\folder1\folder2\");
        db.insert_folders(path).expect("test");

        // prefix are ignored
        assert!(
            db.has_folder(Utf8Path::new(r"folder1\folder2"))
                .expect("test")
        );
        assert!(db.has_folder(Utf8Path::new(r"folder1")).expect("test"));
    }
}
