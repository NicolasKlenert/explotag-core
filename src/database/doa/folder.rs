use camino::Utf8Path;
use rusqlite::{Connection, Transaction};

use crate::{error::DataError, extensions::utf8_path_ext::Utf8PathExt};

#[derive(Debug)]
pub struct FolderDAO<'a> {
    conn: &'a mut Connection,
}

impl<'conn> FolderDAO<'conn> {
    pub fn new(conn: &'conn mut Connection) -> Self {
        FolderDAO { conn }
    }

    /**
     * Create all folders in path. Path must be a directory.
     */
    pub fn insert_folders(&mut self, path: &Utf8Path) -> Result<(), DataError> {
        let mut tx = self.conn.transaction()?;
        for dir in path.trim_root().ancestors() {
            if !dir.is_empty() {
                Self::insert_folder(&mut tx, dir)?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    fn insert_folder(tx: &mut Transaction, path: &Utf8Path) -> Result<(), DataError> {
        let (parent, filename) = path.split_parent();
        tx.prepare("INSERT INTO folder (name, parent) VALUES (?1, ?2)")
            .unwrap()
            .execute((filename, parent.map(|path| path.as_str())))
            .map_err(|err: rusqlite::Error| DataError::DBError(err.into()))?;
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

#[cfg(test)]
mod tests {
    use camino::Utf8Path;

    use crate::database::Database;

    #[test]
    fn test_database_insert_folders() {
        let mut db = Database::dummy().unwrap();
        let path = Utf8Path::new(r"C:\folder1\folder2\");
        db.folders().insert_folders(path).expect("test");

        // prefix are ignored
        assert!(
            db.folders()
                .has_folder(Utf8Path::new(r"folder1\folder2"))
                .expect("test")
        );
        assert!(
            db.folders()
                .has_folder(Utf8Path::new(r"folder1"))
                .expect("test")
        );
    }
}
