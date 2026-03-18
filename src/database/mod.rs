mod column;
pub mod file;
pub mod parser;
mod query;
mod statement;
pub mod tag;
pub mod traits;

// Because creating own database is a lot of work, we use surrealDB for now!

// TODO: instead of creator being a payload, we use "component lists" as tagnames -> author:creator
// TODO: then searching for a tag x not only check equality but if :x: is contained within a tagname (: is allowed to be the start or end of name)
// TODO: such NamedPayload and Payload are the same, we do NOT need to further evaluate the payload, payload strings can always be converted without a database (given a datatype)
// TODO: to facilitate creatorname <-> domain pair list, we make use a "metadata" for each tag
// TODO: --> each tag can have metadata associated with it. This data is a key:value storage and we might be able to save the formatting of it somehow.
// TODO: --> for now it is just a bare key-value storage!

// TODO: so remove creator payload
// TODO: add tag searching by :x: idea
// TODO: have a rename which replaces " " -> "_" and ":" -> ";" (alternative are ∶ [U+2236 RATIO] or · [U+00B7 MIDDLE DOT])

// SELECT *
// FROM your_table
// WHERE
//     names = :token
//     OR names LIKE :token || ':%'
//     OR names LIKE '%:' || :token
//     OR names LIKE '%:' || :token || ':%';

use std::{
    error::Error,
    path::{Path, PathBuf},
    str::FromStr,
};

use column::ToSqlInsertionParam;
use explotag_macros::bind;
use file::{FileHash, FileId, FileModified};
use parser::ParseError;
use query::{Query, tag::TagQuery};
use statement::{BuildSQL, SqlStatement};
use tag::{Payload, PayloadType, Tag, TagId, date::Date, manager::TagManager, none::NoPayload};
// use log::kv::ToValue;
pub use rusqlite::types::Type as SqlType;
use rusqlite::{Connection, ErrorCode, OptionalExtension};

use crate::{
    bind::{Bind, Binder},
    database::tag::{datetime::DateTime, score::Score, time::Time},
    error::DBError,
};
use crate::{
    database::tag::{integer::Integer, stringcontainer::StringContainer},
    datamanager::FileData,
    error::{DataError, TagManagerError},
};
use csv::{self};

/**
 * This small helper function helps the compiler and acts as a type hint.
 */
fn convert<T: Into<DataError>>(err: T) -> DataError {
    err.into()
}

#[derive(Debug)]
pub struct Database {
    conn: Connection,
}

pub struct Transaction<'a> {
    tx: rusqlite::Transaction<'a>,
}

impl<'a> Transaction<'a> {
    pub fn commit(self) -> Result<(), DBError> {
        Ok(self.tx.commit()?)
    }

    fn create_tag(&self, name: &str, payload_type: PayloadType) -> Result<TagId, TagManagerError> {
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

impl Database {
    /**
     * Connect to or create a new database with the given path as root
     */
    pub fn open(path: &Path) -> Result<Self, Box<dyn Error>> {
        let conn = Connection::open(path)?;
        // create tables if necessary
        let db = Database { conn };
        db.initialize()?;
        Ok(db)
    }

    // TODO: can the result type be smaller?
    pub fn close(self) -> Result<(), (Self, Box<dyn Error>)> {
        self.conn
            .close()
            .map_err(|(conn, error)| (Database { conn }, error.into()))
    }

    pub fn dummy() -> Result<Self, Box<dyn Error>> {
        let conn = Connection::open_in_memory()?;
        // create tables if necessary
        let db = Database { conn };
        db.initialize()?;
        Ok(db)
    }

    pub fn transaction(&mut self) -> Result<Transaction<'_>, DBError> {
        Ok(Transaction {
            tx: self.conn.transaction()?,
        })
    }

    /**
     * Load data from csv file to the database. This is most useful for intergration tests
     */
    pub fn load_csv(&mut self, path: &Path) -> Result<Vec<FileId>, Box<dyn Error>> {
        // save all fileids created
        let mut created = Vec::new();
        // read csv
        let mut reader = csv::Reader::from_path(path)?;
        for record in reader.records() {
            let record = record?;
            let Some(filename) = record.get(0) else {
                return Err("No filename found".into());
            };
            let Some(tagname) = record.get(1) else {
                return Err("No tagname found".into());
            };
            let payload = match record.get(2) {
                Some(payload_string) => {
                    let Some(payload_kind) = record.get(3) else {
                        return Err("Payload given, but not the kind".into());
                    };
                    let kind = PayloadType::from_str(payload_kind)
                        .map_err(|_| <Box<dyn Error>>::from("Given Payload Type does not exist"))?;

                    // TODO: do not ignore time and datetime anymore?
                    if kind == PayloadType::Time || kind == PayloadType::DateTime {
                        continue;
                    }

                    kind.parse(payload_string)
                        .map_err(|_| "Payload could not be parsed")?
                }
                None => Payload::None(NoPayload::new()),
            };

            // check if filename exists, if not create
            let filehash = FileHash::from_raw(filename.as_bytes());
            // TODO: use upsert
            let fileid = self.get_fileid(filehash).unwrap_or_else(|| {
                let id = self
                    .insert_fileid(filename, filehash, filename)
                    .expect("Database Error");
                created.push(id);
                id
            });
            // check if tag exists, if not create
            let tagid = self.resert_tagname(tagname, payload.discriminant())?;
            // .map_err(|err| {
            //     // TODO: map error for real?
            //     <Box<dyn Error>>::from(err)
            // })?;
            self.add_tag(fileid, tagid, &payload)?;
        }

        // let lines = std::io::BufReader::new(File::open(path)?).lines();
        // for line in lines.map_while(Result::ok) {
        //     let mut split = line.split(" ");
        // }
        Ok(created)
    }

    pub fn contains_csv(&mut self, path: &Path) -> Result<bool, Box<dyn Error>> {
        // check if all tags and payload exists like in the csv
        let mut reader = csv::Reader::from_path(path)?;
        for record in reader.records() {
            let record = record?;
            let Some(filename) = record.get(0) else {
                return Err("No filename found".into());
            };
            let Some(tagname) = record.get(1) else {
                return Err("No tagname found".into());
            };
            let payload = match record.get(2) {
                Some(payload_string) => {
                    let Some(payload_kind) = record.get(3) else {
                        return Err("Payload given, but not the kind".into());
                    };
                    let kind = PayloadType::from_str(payload_kind)
                        .map_err(|_| <Box<dyn Error>>::from("Given Payload Type does not exist"))?;
                    kind.parse(payload_string)
                        .map_err(|_| "Payload could not be parsed")?
                }
                None => Payload::None(NoPayload::new()),
            };

            // check if filename exists, if not error
            let filehash = FileHash::from_raw(filename.as_bytes());
            let fileid = self.get_fileid(filehash).ok_or("Filename does not exist")?;
            // resolve tag
            let (tagid, kind) = self.resolve_tagname(tagname).map_err(convert)?;
            // check if payload types are congruent
            if kind != payload.discriminant() {
                return Err(Box::new(DataError::IncongruentPayloadKind {
                    given: payload.discriminant(),
                    expected: kind,
                }));
            }
            // check tag
            if !self.has_tag(fileid, tagid, &payload) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    // pub fn save_csv(&self, path: &Path) -> Result<(), Box<dyn Error>> {
    //     let mut writer = csv::Writer::from_path(path)?;
    //     // TODO: loading csv works with a shortcut, where the filename is just converted to a filehash.
    //     // We instead want to work with the whole database and such also save all tables
    //     // We however might not need this feature, so do some other stuff instead!
    //     Ok(())
    // }

    // /**
    //  * Instead of moving the file to a specific directory (like add_file), we only watch it. This makes more sense in the beginning...
    //  * I still have to think about what mode I want or how to interact between them...
    //  */
    // pub fn watch_file(&self, path: &Path) -> std::io::Result<FileId> {
    //     let filehash = FileHash::from_path(path)?;
    //     if let Some(fileid) = self.get_fileid(filehash) {
    //         // database already has some file with the filehash, check if we have the same file
    //         if !file::same_content(path, &self.path_from_id(fileid))? {
    //             Err(std::io::Error::new(
    //                 std::io::ErrorKind::AlreadyExists,
    //                 "Filehash exists for a different file!",
    //             ))
    //         } else {
    //             Ok(fileid)
    //         }
    //     } else {
    //         // create a new file
    //         let fileid = self.insert_fileid(filehash);
    //         self.add_path(
    //             fileid,
    //             path.to_string_lossy(),
    //             FileModified::from_path(path)?,
    //         );
    //         Ok(fileid)
    //     }
    // }

    // /** Add a file to the database. Settings decide if we only move, move and softlink or copy the file.
    //  * For now: only move. If the file already exists, the hash is the same and we check if both files are the same.
    //  *
    //  * Returns the id of the file OR None if a different file with the same hash exists (should basically never happen).
    //  * It also returns None if if was not possible to add the file to the database or the hash could not be calculated.
    //  * We might want to return Results later on to better tell the user what went wrong!
    //  */
    // pub fn add_file(&self, path: &Path) -> std::io::Result<FileId> {
    //     let filehash = FileHash::from_path(path)?;
    //     if let Some(fileid) = self.get_fileid(filehash) {
    //         // database already has some file with the filehash, check if we have the same file
    //         if !file::same_content(path, &self.path_from_id(fileid))? {
    //             Err(std::io::Error::new(
    //                 std::io::ErrorKind::AlreadyExists,
    //                 "Filehash exists for a different file!",
    //             ))
    //         } else {
    //             Ok(fileid)
    //         }
    //     } else {
    //         // move/copy the file if possible
    //         let fileid = self.insert_fileid(filehash);
    //         let filepath = self.path_from_id(fileid);
    //         // TODO: instead of using the same_filesystem test, we can just try to rename and catch the errors
    //         // TODO: we also do not make use of any settings
    //         std::fs::rename(path, &filepath)?;
    //         // same_filesystem does not work currently (as it must also function without the existence of a file)
    //         // match same_filesystem(path, &filepath)? {
    //         //     true => std::fs::rename(path, &filepath)?,
    //         //     false => {
    //         //         std::fs::copy(path, &filepath)?;
    //         //     }
    //         // };
    //         Ok(fileid)
    //     }
    // }

    pub fn create_tag(
        &mut self,
        name: &str,
        payload_type: PayloadType,
    ) -> Result<TagId, TagManagerError> {
        let tx = self.transaction()?;
        let id = tx.create_tag(name, payload_type)?;
        tx.commit()?;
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

    // pub fn add_string_tag_with_string_payload(
    //     &self,
    //     file: FileId,
    //     tag: &str,
    //     payload: &str,
    // ) -> Result<(), ManagerError> {
    //     let (tagid, payload_type) = <Self as TagManager>::get(self, tag)?;
    //     match payload_type {
    //         PayloadType::None => {
    //             if !payload.is_empty() {
    //                 return Err(ManagerError::IncongruentUpdate);
    //             } else {
    //                 self.add_tag_generic(file, tagid, &NoPayload::new());
    //             }
    //         }
    //         PayloadType::Score => self.add_tag_generic(
    //             file,
    //             tagid,
    //             &payload
    //                 .parse::<Score>()
    //                 .map_err(|_| ManagerError::InvalidPayload)?,
    //         ),
    //         PayloadType::Date => self.add_tag_generic(
    //             file,
    //             tagid,
    //             &payload
    //                 .parse::<Date>()
    //                 .map_err(|_| ManagerError::InvalidPayload)?,
    //         ),
    //         PayloadType::Time => todo!(),
    //         PayloadType::DateTime => todo!(),
    //         PayloadType::Creator => {
    //             let creatorid = <Self as CreatorManager>::get(self, payload)?;
    //             self.add_tag_generic(file, tagid, &CreatorTag::new(creatorid))
    //         }
    //     }
    //     Ok(())
    // }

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
        let mut creator = SqlStatement::new();
        let query = TagQuery::equal(file, tag, payload.clone());
        query.build_sql(&mut creator);
        let mut stmt = creator
            .stmt(&self.conn)
            .expect("Query does not produce a valid SQL String");
        creator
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

    /**
     * Return all files queried.
     */
    pub fn query(&self, query: &str) -> Result<Vec<FileData>, ParseError> {
        let query = Query::parse(query).resolve(self).normalize().sqlable();
        Ok(self.query_raw(&query))
    }

    pub fn query_raw<'a, Q: Bind<SqlStatement<'a>>>(&self, query: Q) -> Vec<FileData> {
        let mut creator = SqlStatement::new();
        creator.bind(query);
        let mut stmt = creator
            .stmt(&self.conn)
            .expect("Query does not produce a valid SQL String");
        let mut rows = creator
            .rows(&mut stmt)
            .expect("Query can not be executed succesfully");
        let mut result = Vec::new();
        while let Some(row) = rows.next().expect("Error getting next row") {
            result.push(FileData::new(
                row.get("id").unwrap(),
                row.get("name").unwrap(),
                row.get::<&str, String>("path").unwrap().into(),
            ));
        }
        result
    }

    /// just for testing purpose!
    pub fn raw_sql(&self, sql: &str) {
        let mut stmt = self.conn.prepare(sql).expect("error in sql");
        let mut rows = stmt.query([]).expect("error when binding");
        while let Ok(Some(row)) = rows.next() {
            println!("{:?}", row);
        }
    }

    // /**
    //  * Give all files in the given directory all tags given by insert. And give Schwori a kiss.
    //  */
    // pub fn insert(&self, dir: &str, insert: &str) -> Result<(), ParseError> {
    //     //TODO: do now allow dir string and insert string. Instead parsing and resolving should be done outside!
    //     //TODO: -> we take FileId and InsertionTagId!
    //     //TODO: if we want to do bulk, we may want to allow Slices of these also (or iterators)
    //     let insert = InsertionParser::parse(insert.into()).resolve(self);
    //     // .tags()
    //     // .into_iter()
    //     // .map(|tagname| tagname.resolve(self))
    //     // .flat_map(Result::ok);

    //     // TODO: this might be a problem, as paths can change over time, the path might not map correctly to the filehash...
    //     // Instead we want a get_fileid_or_create_from_path function!
    //     let fileids = self.get_fileids_from_path(dir);
    //     for fileid in fileids {
    //         for tag in insert.tags() {
    //             if let Some(payload) = tag.payload() {
    //                 self.add_tag(fileid, tag.id(), payload);
    //             } else {
    //                 self.remove_tag(fileid, tag.id());
    //             }
    //         }
    //     }
    //     Ok(())
    // }

    pub fn remove_tag(&self, fileid: FileId, tagid: TagId) {
        todo!()
    }

    pub fn get_tags_of_file(&self, file: &Path) -> Option<Vec<Tag>> {
        let Ok(filehash) = FileHash::from_path(file) else {
            return None;
        };
        Some(self.get_all_tags(self.get_fileid(filehash)?))
    }

    fn get_all_tags(&self, file: FileId) -> Vec<Tag> {
        let mut tags = Vec::new();
        // get all different kind of tags
        self.get_all_tags_generic::<NoPayload>(file, &mut tags);
        self.get_all_tags_generic::<Date>(file, &mut tags);
        tags
    }

    fn get_all_tags_generic<T>(&self, file: FileId, tags: &mut Vec<Tag>)
    where
        T: ToSqlInsertionParam + Into<Payload>,
    {
        let mut sql = SqlStatement::new();
        match T::infos().len() == 0 {
            true => bind!(
                &mut sql,
                "SELECT tagid from {#T::TABLE} WHERE fileid={&file}"
            ),
            // true => delcat!(
            //     "SELECT tagid from ",
            //     T::TABLE,
            //     " WHERE fileid=",
            //     file.to_sql().unwrap()
            // ),
            false => bind!(
                &mut sql,
                "SELECT tagid, {#T::names()} from {#T::TABLE} WHERE fileid={&file}"
            ),
            // false => delcat!(
            //     "SELECT tagid, ",
            //     T::names().join(", "),
            //     " from ",
            //     T::TABLE,
            //     " WHERE fileid=",
            //     file.to_sql().unwrap()
            // ),
        };
        println!("{:?}", sql);
        let mut stmt = sql.stmt(&self.conn).unwrap();
        todo!();
        // let results = sql
        //     .rows(&mut stmt)
        //     .unwrap()
        //     .map(|row| {
        //         let object = T::create(CreateSet::new(row)).ok_or(rusqlite::Error::InvalidQuery)?;
        //         let tagid: TagId = row.get_ref_unwrap("tagid").into();
        //         Ok(Tag::new(tagid, object.into()))
        //     })
        //     .iterator()
        //     .flat_map(Result::ok);
        // tags.extend(results);
    }

    pub fn get_fileid(&self, filehash: FileHash) -> Option<FileId> {
        self.conn
            .prepare("SELECT id FROM file WHERE hash=?1")
            .unwrap()
            .query_row((filehash,), |row| row.get("id"))
            .optional()
            .expect("Error in get_fileid")
    }

    pub fn get_file_data(&self, filehash: FileHash) -> Option<FileData> {
        self.conn
            .prepare("SELECT id, name, path FROM file WHERE hash=?1")
            .unwrap()
            .query_row((filehash,), |row| {
                Ok(FileData::new(
                    row.get("id")?,
                    row.get("name")?,
                    row.get::<_, String>("path")?.into(),
                ))
            })
            .optional()
            .expect("Error in get_fileid")
    }

    fn get_fileids_from_path(&self, path: &str) -> Vec<FileId> {
        self.conn
            .prepare("SELECT fileid FROM filepath WHERE path GLOB ?")
            .unwrap()
            .query_map((format!("{}*", path),), |row| row.get("fileid"))
            .unwrap()
            // .inspect(|val| println!("{:?}", val))
            .map_while(Result::ok)
            .collect()
    }

    /** Create a new file entry. */
    fn insert_fileid(
        &self,
        filename: impl AsRef<str>,
        filehash: FileHash,
        path: impl AsRef<str>,
    ) -> Result<FileId, DataError> {
        self.conn
            .prepare("INSERT INTO file (name, hash, path) VALUES (?1, ?2, ?3)")
            .unwrap()
            .insert((filename.as_ref(), filehash, path.as_ref()))
            .map(|val| val.into())
            .map_err(|err| DataError::DBError(err.into()))
    }

    pub fn insert_file(
        &self,
        filename: impl AsRef<str>,
        filehash: FileHash,
        db_path: impl AsRef<str>,
        ext_path: impl AsRef<str>,
        modified: FileModified,
    ) -> Result<FileId, DataError> {
        self.conn
            .execute("BEGIN", ())
            .map_err(|err| DataError::DBError(err.into()))?;
        let res = self
            .insert_file_unsafe(filename, filehash, db_path, ext_path, modified)
            .inspect_err(|_| {
                self.conn
                    .execute("ROLLBACK", ())
                    .expect("Error in ROLLBACK");
            })?;
        self.conn
            .execute("COMMIT", ())
            .map_err(|err| DataError::DBError(err.into()))?;
        Ok(res)
    }

    fn insert_file_unsafe(
        &self,
        filename: impl AsRef<str>,
        filehash: FileHash,
        db_path: impl AsRef<str>,
        ext_path: impl AsRef<str>,
        modified: FileModified,
    ) -> Result<FileId, DataError> {
        let id = self.insert_fileid(filename, filehash, db_path)?;
        self.add_filepath(id, ext_path, modified);
        Ok(id)
    }

    /** Upsert fileid given unique path */
    pub fn add_filepath<P: AsRef<str>>(
        &self,
        id: FileId,
        path: P,
        modified: FileModified,
    ) -> Result<(), DataError> {
        self.conn
            .prepare("INSERT INTO filepath (fileid, path, modified) VALUES (?1,?2, ?3) ON CONFLICT(path) DO UPDATE SET fileid = excluded.fileid, modified = ?3")
            .unwrap()
            .execute((id, path.as_ref(), modified))
            .map(|_| ())
            .map_err(|err| DataError::DBError(err.into()))
    }

    pub fn get_filehash(&self, id: FileId) -> Result<FileHash, DataError> {
        self.conn
            .prepare("SELECT hash FROM file WHERE id=?1")
            .unwrap()
            .query_row((id,), |row| row.get("hash"))
            .map_err(|err| match err {
                rusqlite::Error::QueryReturnedNoRows => DataError::FileIdInvalid,
                err => DataError::DBError(err.into()),
            })
    }

    pub fn get_filepaths(&self, id: FileId) -> Result<Vec<PathBuf>, DataError> {
        self.conn
            .prepare("SELECT path FROM filepath WHERE fileid=?1")
            .unwrap()
            .query_map((id,), |row| row.get::<_, String>(0))
            .map_err(|err| DataError::DBError(err.into()))?
            .map(|res| match res {
                // PathBuf from string is infallible
                Ok(s) => Ok(PathBuf::from_str(&s).unwrap()),
                Err(err) => Err(DataError::DBError(err.into())),
            })
            .collect()
    }

    pub fn remove_filepaths(&self, id: FileId, paths: &[&Path]) {
        todo!()
    }

    /**
     * Path defined by hash, not saved externally!
     */
    fn path_from_id(&self, fileid: FileId) -> PathBuf {
        // unclear if we even want this
        todo!()
        //PERF: we might want to encode with constant size and not allocate a string every time
        // self.folder.join(fileid.display())
    }

    fn initialize(&self) -> Result<(), Box<dyn Error>> {
        self.conn.execute(
            "CREATE TABLE IF NOT EXISTS file (
                id    INTEGER PRIMARY KEY,
                hash  BLOB NOT NULL UNIQUE,
                path  TEXT NOT NULL UNIQUE,
                name  TEXT NOT NULL,
                CHECK (length(hash) = 16)
            )",
            // PERF: CREATE UNIQUE INDEX idx_example_hash ON example(hash);
            (), // empty list of parameters.
        )?;

        self.conn.execute(
            "CREATE TABLE IF NOT EXISTS tag (
                id          INTEGER PRIMARY KEY,
                display     INTEGER UNIQUE,
                type        INTEGER NOT NULL
            )",
            (),
        )?;

        self.conn.execute(
            "CREATE TABLE IF NOT EXISTS tagalias (
                id          INTEGER PRIMARY KEY,
                tagid       INTEGER NOT NULL,
                name        TEXT UNIQUE,
                FOREIGN KEY (tagid) REFERENCES tag (id)
            )",
            (),
        )?;

        self.conn.execute(
            "CREATE TABLE IF NOT EXISTS filepath (
                fileid      INTEGER NOT NULL,
                path        TEXT UNIQUE,
                modified    INTEGER NOT NULL,
                FOREIGN KEY (fileid) REFERENCES file (id)
            )",
            (),
        )?;

        // Creators are specialized entities which tags can refer to!
        self.conn.execute(
            "CREATE TABLE IF NOT EXISTS creator (
                id          INTEGER PRIMARY KEY,
                display     INTEGER UNIQUE,
                FOREIGN KEY (display) REFERENCES creatoralias (id)
            )",
            (),
        )?;

        self.conn.execute(
            "CREATE TABLE IF NOT EXISTS creatoralias (
                id          INTEGER PRIMARY KEY,
                creatorid   INTEGER NOT NULL,
                name        TEXT,
                domain      TEXT,
                FOREIGN KEY (creatorid) REFERENCES creator (id)
            )",
            (),
        )?;

        // Create tables for each data type
        self.create_table::<NoPayload>()?;
        self.create_table::<Integer>()?;
        self.create_table::<Score>()?;
        self.create_table::<StringContainer>()?;
        self.create_table::<Date>()?;
        self.create_table::<Time>()?;
        self.create_table::<DateTime>()?;

        Ok(())
    }

    fn create_table<T: ToSqlInsertionParam>(&self) -> Result<usize, rusqlite::Error> {
        let mut sql = format!(
            "CREATE TABLE IF NOT EXISTS {} (
            fileid      INTEGER NOT NULL,
            tagid       INTEGER NOT NULL,",
            T::TABLE,
        );
        for column in T::infos() {
            sql.push_str(column.name);
            sql.push_str("          ");
            sql.push_str(column.to_sql());
            sql.push(',');
        }
        sql.push_str(
            "FOREIGN KEY (fileid) REFERENCES file (id),
                    FOREIGN KEY (tagid) REFERENCES tag (id),
                    UNIQUE(fileid, tagid)
                    )",
        );
        self.conn.execute(&sql, ())
    }

    /**
     * Scan files in the root folder and update database accordingly (this function is not database dependent!)
     */
    pub fn scan(&self) {
        // PERF: we might want to use rayon to make it faster
        //     use rayon::prelude::*;

        // walkdir::WalkDir::new(path)
        //     .into_iter()
        //     .par_bridge()
        //     //.filter(|entry| { /* filter if you like */ })
        //     .for_each(|entry| {
        //         // Process entry
        //     });
        //

        // TODO: we can read if some folder/files are hidden in windows
        // TODO: https://doc.rust-lang.org/nightly/std/os/windows/fs/trait.OpenOptionsExt.html#tymethod.attributes
        // TODO: but we can not create a directory which is hidden on windows without using the windows api ourselves.
        // TODO: thus for now, we do not care about hidden folders/files (on windows)

        //TODO: we want to add all files found with their hash etc. For this we need a buffer and the hash files. We might use a seperate struct for that! (FileHasher)
        // walkdir::WalkDir::new(&self.folder).follow_links(true);
    }
}

impl TagManager for Database {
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

// impl CreatorManager for Database {
//     fn get(&self, name: &str) -> Result<CreatorId, CreatorManagerError> {
//         self.conn
//             .prepare("SELECT c.id FROM creatoralias ca JOIN creator c ON c.id = ca.creatorid WHERE ca.name = ?1 LIMIT 1")
//             .unwrap()
//             .query_row((name,), |row| row.get("id"))
//             .map_err(|err|{
//                 match err {
//                     rusqlite::Error::QueryReturnedNoRows => CreatorManagerError::CreatornameInvalid,
//                     _ => CreatorManagerError::DBError,
//                 }
//             })
//     }

//     fn get_with_domain(&self, name: &str, domain: &str) -> Result<CreatorId, CreatorManagerError> {
//         self.conn
//             .prepare("SELECT c.id FROM creatoralias ca JOIN creator c ON c.id = ca.creatorid WHERE ca.name = ?1 AND ca.domain = ?2 LIMIT 1")
//             .unwrap()
//             .query_row((name, domain), |row| row.get("id"))
//             .map_err(|err|{
//                 match err {
//                     rusqlite::Error::QueryReturnedNoRows => CreatorManagerError::CreatornameInvalid,
//                     _ => CreatorManagerError::DBError,
//                 }
//             })
//     }

//     fn get_name(&self, id: CreatorId) -> Result<String, CreatorManagerError> {
//         self.conn
//             .prepare("SELECT ca.name FROM creatoralias ca JOIN creator c ON ca.id = c.display WHERE c.id = ?1 LIMIT 1")
//             .unwrap()
//             .query_row((id,), |row| row.get("name"))
//             .map_err(|err| {
//                 match err {
//                     rusqlite::Error::QueryReturnedNoRows => CreatorManagerError::CreatorIdInvalid,
//                     _ => CreatorManagerError::DBError,
//                 }
//             })
//     }

//     fn create(&self, name: &str, domain: &str) -> Result<CreatorId, CreatorManagerError> {
//         if self.conn
//             .prepare("SELECT 1 FROM creatoralias ca JOIN creator c ON ca.id = c.display WHERE ca.name = ?1 LIMIT 1")
//             .unwrap()
//             .exists((name,))
//             .map_err(|_| CreatorManagerError::DBError)? {
//                 return Err(CreatorManagerError::CreatornameAlreadyExists);
//             }
//         self.conn
//             .execute("BEGIN", ())
//             .map_err(|_| CreatorManagerError::DBError)?;
//         let creator_id = self
//             .conn
//             .prepare("INSERT INTO creator (display) VALUES (NULL)")
//             .unwrap()
//             .insert(())
//             .map_err(|_| CreatorManagerError::DBError)?;
//         let alias_id = self
//             .conn
//             .prepare("INSERT INTO creatoralias (creatorid, name, domain) VALUES (?1, ?2, ?3)")
//             .unwrap()
//             .insert((creator_id, name, domain))
//             .map_err(|err| match err {
//                 rusqlite::Error::SqliteFailure(
//                     rusqlite::ffi::Error {
//                         code: ErrorCode::ConstraintViolation,
//                         extended_code: _,
//                     },
//                     _,
//                 ) => CreatorManagerError::CreatornameAlreadyExists,
//                 _ => CreatorManagerError::DBError,
//             })
//             .inspect_err(|_| {
//                 self.conn
//                     .execute("ROLLBACK", ())
//                     .expect("Error in ROLLBACK");
//             })?;
//         self.conn
//             .prepare("UPDATE creator SET display = ?1 WHERE id = ?2")
//             .unwrap()
//             .execute((alias_id, creator_id))
//             .map_err(|_| CreatorManagerError::DBError)?;
//         self.conn
//             .execute("COMMIT", ())
//             .map_err(|_| CreatorManagerError::DBError)?;
//         Ok(creator_id.into())
//     }

//     fn alias(&self, id: CreatorId, name: &str, domain: &str) -> Result<(), CreatorManagerError> {
//         self.conn
//             .prepare("INSERT INTO creatoralias (creatorid, name, domain) VALUES (?1, ?2, ?3)")
//             .unwrap()
//             .insert((id, name, domain))
//             .map_err(|_| CreatorManagerError::DBError)?;
//         Ok(())
//     }
// }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::tag::manager::tests::{
        test_tag_manager_create, test_tag_manager_get, test_tag_manager_get_name,
        test_tag_manager_get_or_create,
    };
    use crate::test_file;

    #[test]
    fn database_fileids() {
        let db = Database::dummy().expect("Error while creating DB");
        let fileid = db
            .insert_fileid("filename", FileHash::from_value(0u128), "dummy")
            .expect("should work");

        assert_eq!(db.get_fileid(FileHash::from_value(0u128)), Some(fileid));
        assert_eq!(db.get_fileid(FileHash::from_value(1u128)), None);
    }

    // #[test]
    // fn database_creation() {
    //     //test file moving/loading with https://docs.rs/tempfile/latest/tempfile/
    //     //see also: https://www.reddit.com/r/rust/comments/yfharn/write_tests_around_the_file_system/
    //     let dir = tempfile::tempdir().expect("Temp Directory could not be created");
    //     let db = Database::open(dir.path()).expect("Error while creating DB");

    //     let file_path = dir.path().join("my-temporary-note.txt");
    //     // drop file handle afterwards, so we are able to drop directory
    //     {
    //         let mut file = File::create(&file_path).expect("Could not create temp file");
    //         writeln!(file, "First text file content").expect("Could not write into temp file");
    //     }

    //     let res = db.add_file(&file_path);
    //     assert!(res.is_ok());

    //     db.close().expect("Could not close database");
    //     dir.close().expect("Could not delete temp directory");
    // }

    #[test]
    fn database_load_and_check_csv() {
        let mut db = Database::dummy().unwrap();
        db.load_csv(test_file!("db.csv"))
            .expect("loading db.csv should work");
        assert!(
            db.contains_csv(test_file!("db.csv"))
                .expect("Checking CSV should work")
        );
    }

    #[test]
    fn database_add_tag() {
        let mut db = Database::dummy().unwrap();
        let file1 = db
            .insert_fileid("file1", FileHash::from_raw("file1".as_bytes()), "file1")
            .expect("test");
        let file2 = db
            .insert_fileid("file2", FileHash::from_raw("file2".as_bytes()), "file2")
            .expect("test");
        let tag1 = db.create_tag("tag1", PayloadType::None).unwrap();
        let tag2 = db.create_tag("tag2", PayloadType::Date).unwrap();
        let payload1 = Payload::None(NoPayload::new());
        let payload2 = Payload::Date(Date::new(2024, 1, 1).unwrap());
        db.add_tag(file1, tag1, &payload1);
        db.add_tag(file2, tag2, &payload2);
        assert!(db.has_tag(file1, tag1, &payload1));
        assert!(db.has_tag(file2, tag2, &payload2));
        assert!(!db.has_tag(file1, tag2, &payload2));
        assert!(!db.has_tag(file1, tag2, &payload1));
        assert!(!db.has_tag(file1, tag1, &payload2));
    }

    #[test]
    fn database_get_tags() {
        let mut db = Database::dummy().unwrap();
        let file1 = db
            .insert_fileid("file1", FileHash::from_raw("file1".as_bytes()), "file1")
            .expect("test");
        let tag1 = db.create_tag("tag1", PayloadType::None).unwrap();
        let tag2 = db.create_tag("tag2", PayloadType::Date).unwrap();
        let payload1 = Payload::None(NoPayload::new());
        let payload2 = Payload::Date(Date::new(2024, 1, 1).unwrap());
        db.add_tag(file1, tag1, &payload1);
        db.add_tag(file1, tag2, &payload2);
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

    #[test]
    fn database_simple_query() {
        let mut db = Database::dummy().unwrap();
        let created = db
            .load_csv(test_file!("db.csv"))
            .expect("loading db.csv should work");
        let input = "nonetag1 nonetag2";
        let result = db.query(input).expect("No query error");
        assert_eq!(result.len(), 1);
        assert!(created.contains(&result[0].id));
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
        test_tag_manager_create(&mut db);
    }

    #[test]
    fn test_database_get_tag() {
        let mut db = Database::dummy().unwrap();
        test_tag_manager_get(&mut db);
    }

    #[test]
    fn test_database_get_or_create_tag() {
        let mut db = Database::dummy().unwrap();
        test_tag_manager_get_or_create(&mut db);
    }

    #[test]
    fn test_database_get_name_tag() {
        let mut db = Database::dummy().unwrap();
        test_tag_manager_get_name(&mut db);
    }

    #[test]
    fn test_add_stringified_tag() {
        let db = Database::dummy().unwrap();
        //TODO: check if we can add the tags
    }
}
