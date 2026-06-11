use camino::Utf8Path;
use explotag_macros::bind;
use rusqlite::{OptionalExtension, fallible_iterator::FallibleIterator};
use std::path::Path;

use crate::{
    database::{
        Binder, Database, Transaction,
        column::ToSqlInsertionParam,
        file::{FileHash, FileModified},
        ids::{FileId, InsertOutcome, TagId},
        statement::SqlStatement,
        tag::{
            Payload, Tag, date::Date, integer::Integer, none::NoPayload, score::Score,
            stringcontainer::StringContainer,
        },
    },
    error::DataError,
    row::FromRow,
};

impl Database {
    #[deprecated]
    pub fn insert_file(
        &mut self,
        filename: impl AsRef<str>,
        filehash: FileHash,
        db_path: impl AsRef<str>,
        ext_path: impl AsRef<str>,
        modified: FileModified,
    ) -> Result<InsertOutcome<FileId>, DataError> {
        let ext_path = Utf8Path::new(&ext_path);
        let tx = self.transaction()?;
        let id = tx.insert_fileid(filename, filehash, db_path)?;
        if let Some(folder) = ext_path.parent() {
            tx.insert_folders(folder)?;
        }
        tx.insert_file_path(*id.value(), ext_path, modified)?;
        tx.commit()?;
        Ok(id)
    }

    /// PERF: should not be used as the hash must be calculated from the file
    pub fn get_tags_of_file(&self, file: &Path) -> Option<Vec<Tag>> {
        let Ok(filehash) = FileHash::from_path(file) else {
            return None;
        };
        Some(self.get_all_tags(self.get_fileid(filehash)?))
    }

    fn get_all_tags(&self, file: FileId) -> Vec<Tag> {
        let mut tags = Vec::new();
        // get all different kind of tags --> do it manually for now...
        self.get_all_tags_generic::<NoPayload>(file, &mut tags);
        self.get_all_tags_generic::<Integer>(file, &mut tags);
        self.get_all_tags_generic::<Score>(file, &mut tags);
        self.get_all_tags_generic::<StringContainer>(file, &mut tags);
        self.get_all_tags_generic::<Date>(file, &mut tags);
        tags
    }

    fn get_all_tags_generic<T>(&self, file: FileId, tags: &mut Vec<Tag>)
    where
        for<'a> T: ToSqlInsertionParam + Into<Payload> + FromRow<rusqlite::Row<'a>>,
    {
        let mut sql = SqlStatement::new();
        match T::infos().is_empty() {
            true => bind!(
                &mut sql,
                "SELECT tagid from {#T::TABLE} WHERE fileid={&file}"
            ),
            false => bind!(
                &mut sql,
                "SELECT tagid, {#T::names()} from {#T::TABLE} WHERE fileid={&file}"
            ),
        };
        // println!("{:?}", sql);
        let mut stmt = sql.stmt(&self.conn).unwrap();

        let results = sql
            .rows(&mut stmt)
            .unwrap()
            .map(|row| {
                // we could allow from_row to be fallible --> .ok_or(rusqlite::Error::InvalidQuery)?;
                let object = T::from_row(row);
                let tagid: TagId = row.get_ref_unwrap("tagid").into();
                Ok(Tag::new(tagid, object.into()))
            })
            .iterator()
            .flat_map(Result::ok);
        tags.extend(results);
    }

    pub fn get_fileid(&self, filehash: FileHash) -> Option<FileId> {
        self.conn
            .prepare("SELECT id FROM file WHERE hash=?1")
            .unwrap()
            .query_row((filehash,), |row| row.get("id"))
            .optional()
            .expect("Error in get_fileid")
    }
}

impl<'conn> Transaction<'conn> {
    pub fn insert_file(
        &self,
        filename: impl AsRef<str>,
        filehash: FileHash,
        db_path: impl AsRef<str>,
        ext_path: impl AsRef<str>,
        modified: FileModified,
    ) -> Result<InsertOutcome<FileId>, DataError> {
        let ext_path = Utf8Path::new(&ext_path);
        let id = self.insert_fileid(filename, filehash, db_path)?;
        if let Some(folder) = ext_path.parent() {
            self.insert_folders(folder)?;
        }
        self.insert_file_path(*id.value(), ext_path, modified)?;
        Ok(id)
    }

    /// Create a new file entry or return the id of the already existing one
    pub fn insert_fileid(
        &self,
        filename: impl AsRef<str>,
        filehash: FileHash,
        path: impl AsRef<str>,
    ) -> Result<InsertOutcome<FileId>, DataError> {
        // It is not possible with only one upsert operation, as to differentiate between inserted and duplicate, one needs to set last_row_id.
        // This API is not accessible through rusqlite.
        let res = self
            .tx
            .prepare(
                "INSERT INTO file (name, hash, path) VALUES (?1, ?2, ?3) ON CONFLICT DO NOTHING",
            )
            .unwrap()
            .insert((filename.as_ref(), filehash, path.as_ref()));

        Ok(match res {
            Ok(id) => InsertOutcome::Inserted(id.into()),
            Err(rusqlite::Error::StatementChangedRows(0)) => {
                let id: i64 = self.tx.query_row(
                    "SELECT id FROM file WHERE hash = ?1",
                    [filehash],
                    |row| row.get(0),
                )?;
                InsertOutcome::Duplicate(id.into())
            }
            Err(e) => return Err(e.into()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::Database;
    use crate::database::file::FileHash;
    use crate::database::tag::date::Date;
    use crate::database::tag::none::NoPayload;
    use crate::database::tag::{PayloadType, Tag};

    #[test]
    fn test_database_insert_fileid() {
        let mut db = Database::dummy().expect("Error while creating DB");
        let tx = db.transaction().unwrap();
        let file1 = tx
            .insert_fileid("filename", FileHash::from_value(0u128), "dummy")
            .expect("should work");
        let file2 = tx
            .insert_fileid("filename2", FileHash::from_value(0u128), "dummy")
            .unwrap();
        tx.commit().unwrap();

        assert!(matches!(file1, InsertOutcome::Inserted(_)));
        assert!(matches!(file2, InsertOutcome::Duplicate(_)));
        assert_eq!(file1.value(), file2.value());
    }

    #[test]
    fn test_database_insert_file() {
        todo!("Check behaviour when inserting two files and their paths");
    }

    #[test]
    fn database_get_fileids() {
        let mut db = Database::dummy().expect("Error while creating DB");
        let tx = db.transaction().unwrap();
        let fileid = tx
            .insert_fileid("filename", FileHash::from_value(0u128), "dummy")
            .expect("should work")
            .as_value();
        tx.commit().unwrap();

        assert_eq!(db.get_fileid(FileHash::from_value(0u128)), Some(fileid));
        assert_eq!(db.get_fileid(FileHash::from_value(1u128)), None);
    }

    #[test]
    fn database_get_tags() {
        let mut db = Database::dummy().unwrap();
        let tx = db.transaction().unwrap();
        let file1 = tx
            .insert_fileid("file1", FileHash::from_raw("file1".as_bytes()), "file1")
            .expect("test")
            .as_value();
        tx.commit().unwrap();

        let tag1 = db.create_tag("tag1", PayloadType::None).unwrap();
        let tag2 = db.create_tag("tag2", PayloadType::Date).unwrap();
        let payload1 = Payload::None(NoPayload::new());
        let payload2 = Payload::Date(Date::new(2024, 1, 1).unwrap());
        db.add_tag(file1, tag1, &payload1).unwrap();
        db.add_tag(file1, tag2, &payload2).unwrap();

        assert_eq!(
            db.get_all_tags(file1),
            vec![
                Tag {
                    tag: tag1,
                    payload: payload1,
                },
                Tag {
                    tag: tag2,
                    payload: payload2
                }
            ]
        );
    }
}
