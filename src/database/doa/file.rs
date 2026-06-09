use explotag_macros::bind;
use rusqlite::{Connection, OptionalExtension, fallible_iterator::FallibleIterator};
use std::path::Path;

use crate::{
    database::{
        Binder,
        column::ToSqlInsertionParam,
        file::FileHash,
        ids::{FileId, TagId},
        statement::SqlStatement,
        tag::{
            Payload, Tag, date::Date, integer::Integer, none::NoPayload, score::Score,
            stringcontainer::StringContainer,
        },
    },
    row::FromRow,
};

#[derive(Debug)]
pub struct FileDOA<'a> {
    conn: &'a mut Connection,
}

impl<'conn> FileDOA<'conn> {
    pub fn new(conn: &'conn mut Connection) -> Self {
        FileDOA { conn }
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
        println!("{:?}", sql);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::Database;
    use crate::database::file::FileHash;
    use crate::database::tag::date::Date;
    use crate::database::tag::none::NoPayload;
    use crate::database::tag::{PayloadType, Tag};

    #[test]
    fn database_fileids() {
        let mut db = Database::dummy().expect("Error while creating DB");
        let fileid = db
            .insert_fileid("filename", FileHash::from_value(0u128), "dummy")
            .expect("should work");

        assert_eq!(
            db.files().get_fileid(FileHash::from_value(0u128)),
            Some(fileid)
        );
        assert_eq!(db.files().get_fileid(FileHash::from_value(1u128)), None);
    }

    #[test]
    fn database_get_tags() {
        let mut db = Database::dummy().unwrap();
        let file1 = db
            .insert_fileid("file1", FileHash::from_raw("file1".as_bytes()), "file1")
            .expect("test");
        let tag1 = db.tags().create_tag("tag1", PayloadType::None).unwrap();
        let tag2 = db.tags().create_tag("tag2", PayloadType::Date).unwrap();
        let payload1 = Payload::None(NoPayload::new());
        let payload2 = Payload::Date(Date::new(2024, 1, 1).unwrap());
        db.tags().add_tag(file1, tag1, &payload1).unwrap();
        db.tags().add_tag(file1, tag2, &payload2).unwrap();
        assert_eq!(
            db.files().get_all_tags(file1),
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
