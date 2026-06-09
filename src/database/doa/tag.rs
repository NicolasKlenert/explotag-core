use std::ops::Deref;

use explotag_macros::bind;
use rusqlite::{Connection, ErrorCode};

use crate::{
    bind::Bind,
    database::{
        Binder, Database, Transaction,
        column::ToSqlInsertionParam,
        ids::{FileId, TagId},
        statement::SqlStatement,
        tag::{Payload, PayloadType, manager::TagManager},
    },
    error::{DBError, TagManagerError},
};

// TODO: TagDAO should deref to Database. Instead of holding the database, we would love a direct translation (tags() -> basically as_TagDao())
// TODO: to facilate that, we want a no cost conversion of the types basically....
#[derive(Debug)]
#[repr(transparent)]
pub struct TagDAO<'a> {
    conn: &'a Connection,
}

pub struct TagTAO<'a> {
    tx: &'a mut rusqlite::Transaction<'a>,
}

impl<'conn> TagTAO<'conn> {
    pub fn new(tx: &'conn mut rusqlite::Transaction<'conn>) -> Self {
        TagTAO { tx }
    }

    pub fn as_ref(&self) -> &Transaction<'_> {
        unsafe { &*(self as *const TagTAO as *const Transaction) }
    }

    pub fn as_mut(&mut self) -> &mut Transaction<'_> {
        unsafe { &mut *(self as *mut TagTAO as *mut Transaction) }
    }

    pub fn create_tag(
        &mut self,
        name: &str,
        payload_type: PayloadType,
    ) -> Result<TagId, TagManagerError> {
        let tag_id = self
            .tx
            .prepare("INSERT INTO tag (type, display) VALUES (?1, NULL)")
            .unwrap()
            .insert((payload_type,))
            .map_err(|err| TagManagerError::DBError(err.into()))?;
        let alias_id = self
            .tx
            .prepare("INSERT INTO tagalias (tagid, name) VALUES (?1, ?2)")
            .unwrap()
            .insert((tag_id, name))
            .map_err(|err| match err {
                rusqlite::Error::SqliteFailure(
                    rusqlite::ffi::Error {
                        code: ErrorCode::ConstraintViolation,
                        extended_code: _,
                    },
                    _,
                ) => TagManagerError::TagAlreadyExists(name.to_owned()),
                err => TagManagerError::DBError(err.into()),
            })?;
        self.tx
            .prepare("UPDATE tag SET display = ?1 WHERE id = ?2")
            .unwrap()
            .execute((alias_id, tag_id))
            .map_err(|err| TagManagerError::DBError(err.into()))?;
        Ok(tag_id.into())
    }
}

impl<'conn> TagDAO<'conn> {
    pub fn new(conn: &'conn Connection) -> Self {
        TagDAO { conn }
    }

    pub fn as_ref(&self) -> &Database {
        unsafe { &*(self as *const TagDAO as *const Database) }
    }

    pub fn transaction<'a>(&'a mut self) -> Result<TagTAO<'a>, DBError> {
        Ok(TagTAO {
            tx: self.conn.transaction()?,
        })
    }

    pub fn create_tag(
        &mut self,
        name: &str,
        payload_type: PayloadType,
    ) -> Result<TagId, TagManagerError> {
        let mut tx = self.transaction()?;
        let id = tx.create_tag(name, payload_type)?;
        tx.as_base().commit();
        Ok(id)
    }

    pub fn get_name(&self, id: TagId) -> Result<String, TagManagerError> {
        // THIS DOES NOT WORK
        todo!("aliasing currently not implemented");
        // self.conn
        //     .prepare("SELECT ta.name FROM tagalias ta JOIN tag t ON ta.id = t.display WHERE t.id = ?1 LIMIT 1")
        //     .unwrap()
        //     .query_row((id,), |row| row.get("name"))
        //     .map_err(|err| {
        //         match err {
        //             rusqlite::Error::QueryReturnedNoRows => TagManagerError::TagnameInvalid,
        //             err => TagManagerError::DBError(err.into()),
        //         }
        //     })
    }

    pub fn resolve_tagname(&mut self, tag: &str) -> Result<(TagId, PayloadType), TagManagerError> {
        <Self as TagManager>::get(self, tag)
    }

    // resolve or insert
    pub fn resert_tagname(
        &mut self,
        tag: &str,
        kind: PayloadType,
    ) -> Result<TagId, TagManagerError> {
        <Self as TagManager>::get_or_create(self, tag, kind)
    }

    pub fn add_string_tag(
        &mut self,
        file: FileId,
        tag: &str,
        payload: &Payload,
    ) -> Result<(), TagManagerError> {
        let (tagid, payload_type) = <Self as TagManager>::get(self, tag)?;
        if payload_type != payload.discriminant() {
            return Err(TagManagerError::IncongruentPayloadKind {
                given: payload.discriminant(),
                expected: payload_type,
            });
        }
        // how to: payload_string to payload (for example in creator)
        // IDEA: Everything which must be converted from a STRING -> ID is its own type. Payloads have to versions.
        // The conversion is done by some manager. We could even save for each of them which kind of messenger we need.
        // Basically the STRING -> ID Idiom is its own type (well 2 types actually) [NamedT, IDT]
        // Instead of having tag and payload seperatly we have NamedTag and DataTag.
        // NamedTag consists of NamedPayload and DataTag of DataPayload.
        self.add_tag(file, tagid, payload)
    }

    // TODO: think about if we want to use NamedTag instead of &str and NamedPayload
    pub fn add_tag_named(
        &self,
        file: FileId,
        tag: &str,
        payload: &Payload,
    ) -> Result<(), TagManagerError> {
        todo!()
    }

    pub fn has_tag_named(&self, file: FileId, tag: &str, payload: &Payload) -> bool {
        todo!()
        // let mut creator = SqlStatement::new();
        // let query = TagQuery::equal(file, tag, payload.clone());
        // query.build_sql(&mut creator);
        // let mut stmt = creator
        //     .stmt(&self.conn)
        //     .expect("Query does not produce a valid SQL String");
        // creator
        //     .exists(&mut stmt)
        //     .expect("Could not bind params to Query")
    }

    /**
     * Adds the given tag. If the tag already exists, payload gets updated!
     */
    pub fn add_tag(
        &self,
        file: FileId,
        tag: TagId,
        payload: &Payload,
    ) -> Result<(), TagManagerError> {
        match payload {
            Payload::None(val) => self.add_tag_generic(file, tag, val),
            Payload::Integer(val) => self.add_tag_generic(file, tag, val),
            Payload::Score(val) => self.add_tag_generic(file, tag, val),
            Payload::String(val) => self.add_tag_generic(file, tag, val),
            Payload::Date(val) => self.add_tag_generic(file, tag, val),
            Payload::Time(val) => self.add_tag_generic(file, tag, val),
            Payload::DateTime(val) => self.add_tag_generic(file, tag, val),
        }
    }

    pub fn has_tag(&self, file: FileId, tag: TagId, payload: &Payload) -> bool {
        let mut binder = SqlStatement::new();
        bind!(
            &mut binder,
            "SELECT 1 FROM {#payload.discriminant().tablename()} WHERE fileid = {file} AND tagid = {tag}"
        );
        if !payload.is_empty() {
            bind!(
                &mut binder,
                " AND ({#payload.discriminant().columns()}) IS ({payload})"
            );
        }
        // let query = TagQuery::equal(file, tag, payload.clone());
        // query.build_sql(&mut binder);
        let mut stmt = binder
            .stmt(&self.conn)
            .expect("Query does not produce a valid SQL String");
        binder
            .exists(&mut stmt)
            .expect("Could not bind params to Query")
    }

    /**
     * Momentary method. We can probably improve this and for example use the colums.upsert() method
     *
     * ALSO: an error is never returned, we only panic
     */
    fn add_tag_generic<'a, T>(
        &self,
        file: FileId,
        tag: TagId,
        value: &'a T,
    ) -> Result<(), TagManagerError>
    where
        T: ToSqlInsertionParam,
        &'a T: Bind<SqlStatement<'a>>,
    {
        let mut sql = SqlStatement::new();
        if T::infos().is_empty() {
            bind!(
                &mut sql,
                "INSERT INTO {#T::TABLE} VALUES ({file}, {tag}) ON CONFLICT (fileid, tagid) DO NOTHING"
            );
        } else {
            bind!(
                &mut sql,
                "INSERT INTO {#T::TABLE} VALUES ({file}, {tag}, {value}) ON CONFLICT (fileid, tagid) DO UPDATE SET "
            );
        }

        let mut first = true;
        for info in T::infos() {
            if !first {
                sql.seperator();
            }
            first = false;
            bind!(&mut sql, "{#info.name} = excluded.{#info.name}");
        }
        bind!(&mut sql, ";");

        sql.execute(&self.conn)
            .map_err(|err| TagManagerError::DBError(err.into()))?;

        // let vars = Self::repeat_vars(value.size() + 2);
        // //ON CONFLICT(path) DO UPDATE SET fileid = excluded.fileid
        // let mut sql = format!(
        //     "INSERT INTO {} VALUES ({}) ON CONFLICT(fileid, tagid) DO ",
        //     value.tablename(),
        //     vars
        // );
        // if value.size() == 0 {
        //     sql.push_str(" NOTHING");
        // } else {
        //     sql.push_str(" UPDATE SET");
        //     for info in value.infos() {
        //         sql.push(' ');
        //         sql.push_str(info.name);
        //         sql.push_str(" = excluded.");
        //         sql.push_str(info.name);
        //         sql.push_str(", ");
        //     }
        //     sql.pop();
        //     sql.pop();
        // }
        // sql.push(';');
        // let mut stmt = self.conn.prepare(&sql).unwrap();

        // // Check parameter count
        // if value.size() + 2 != stmt.parameter_count() {
        //     // return Err(rusqlite::Error::InvalidParameterCount(
        //     //     self.params.len(),
        //     //     stmt.parameter_count(),
        //     // ));
        //     panic!("Wrong numbers of parameters!");
        // }

        // stmt.raw_bind_parameter(1, file)
        //     .expect("Binding Parameter failed");
        // stmt.raw_bind_parameter(2, tag)
        //     .expect("Binding Parameter failed");
        // let mut cnt = 3;
        // for param in value.params() {
        //     stmt.raw_bind_parameter(cnt, param)
        //         .expect("Binding Parameter failed");
        //     cnt += 1;
        // }
        // stmt.raw_execute().expect("Error in add_tag");
        Ok(())
    }
}

impl TagManager for TagDAO {
    fn get(&self, name: &str) -> Result<(TagId, PayloadType), TagManagerError> {
        self.conn
            .prepare("SELECT t.id, t.type FROM tagalias ta JOIN tag t ON t.id = ta.tagid WHERE ta.name = ?1 LIMIT 1")
            .unwrap()
            .query_row((name,), |row| Ok((row.get("id")?, row.get("type")?)))
            .map_err(|err|{
                match err {
                    rusqlite::Error::QueryReturnedNoRows => TagManagerError::TagnameInvalid,
                    err => TagManagerError::DBError(err.into()),
                }
            })
    }
    fn get_name(&mut self, id: TagId) -> Result<String, TagManagerError> {
        todo!("self.get_name makes no sense....")
        // self.get_name(id)
    }
    fn create(&mut self, name: &str, payload_type: PayloadType) -> Result<TagId, TagManagerError> {
        self.create_tag(name, payload_type)
    }
    fn delete(&mut self, id: TagId) -> Result<(), TagManagerError> {
        todo!()
    }
    fn alias(&mut self, id: TagId, name: &str) -> Result<(), TagManagerError> {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::Database;
    use crate::database::file::{FileHash, FileModified};
    use crate::database::tag::date::Date;
    use crate::database::tag::manager::tests::{
        test_tag_manager_create, test_tag_manager_get, test_tag_manager_get_name,
        test_tag_manager_get_or_create,
    };
    use crate::database::tag::none::NoPayload;
    use crate::test_file;

    #[test]
    fn database_add_tag() {
        let mut db = Database::dummy().unwrap();
        let file1 = db
            .insert_fileid("file1", FileHash::from_raw("file1".as_bytes()), "file1")
            .expect("test");
        let file2 = db
            .insert_fileid("file2", FileHash::from_raw("file2".as_bytes()), "file2")
            .expect("test");
        let tag1 = db.tags().create_tag("tag1", PayloadType::None).unwrap();
        let tag2 = db.tags().create_tag("tag2", PayloadType::Date).unwrap();
        let payload1 = Payload::None(NoPayload::new());
        let payload2 = Payload::Date(Date::new(2024, 1, 1).unwrap());
        db.tags().add_tag(file1, tag1, &payload1).unwrap();
        db.tags().add_tag(file2, tag2, &payload2).unwrap();
        assert!(db.tags().has_tag(file1, tag1, &payload1));
        assert!(db.tags().has_tag(file2, tag2, &payload2));
        assert!(!db.tags().has_tag(file1, tag2, &payload2));
        assert!(!db.tags().has_tag(file1, tag2, &payload1));
        assert!(!db.tags().has_tag(file1, tag1, &payload2));
    }

    #[test]
    fn database_file_paths() {
        //TODO: we should use only one function: given path and hash, we should update the database -> create new fileid or add the path to an old one
        // but what if hash is the same but the images aren't? -> we would need to check that and panic(?) accordingly
        // what to do api wise: given path, we check if the image is the same as the one already on the database
        // if not and hashes are different --> add it to the database
        // if not and hashes are the same --> error!
        // --> we want to differentiate between sql commands and the database of the app as a whole. Such, we want a SQLDatabase object (which implements tagmanager etc.)
        let mut db = Database::dummy().unwrap();
        let created = db
            .load_csv(test_file!("db.csv"))
            .expect("loading db.csv should work");
        // we have 5 paths
        let paths = [
            "tmp/test1.jpg",
            "tmp/test2.jpg",
            "tmp/tmp2/test3.jpg",
            "tnt/tmp2/test4.jpg",
            "Tmp/test5.jpg",
        ];
        for (index, &file) in created.iter().enumerate() {
            db.add_filepath(file, paths[index], FileModified::from_unix_seconds(1234567))
                .expect("no error");
        }
        let dir = "tmp";
        let expected = created
            .iter()
            .enumerate()
            .filter_map(|(index, &file)| {
                if paths[index].starts_with(dir) {
                    Some(file)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        assert_eq!(db.get_fileids_from_path(dir), expected);
    }

    #[test]
    fn test_database_create_tag() {
        let mut db = Database::dummy().unwrap();
        test_tag_manager_create(&mut db.tags());
    }

    #[test]
    fn test_database_get_tag() {
        let mut db = Database::dummy().unwrap();
        test_tag_manager_get(&mut db.tags());
    }

    #[test]
    fn test_database_get_or_create_tag() {
        let mut db = Database::dummy().unwrap();
        test_tag_manager_get_or_create(&mut db.tags());
    }

    #[test]
    fn test_database_get_name_tag() {
        let mut db = Database::dummy().unwrap();
        test_tag_manager_get_name(&mut db.tags());
    }
}
