mod column;
pub mod doa;
pub mod file;
pub mod ids;
pub mod parser;
mod query;
mod statement;
pub mod tag;
pub mod traits;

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

use camino::Utf8Path;
use column::ToSqlInsertionParam;
use file::{FileHash, FileModified};
use parser::ParseError;
use query::Query;
use statement::SqlStatement;
use tag::{Payload, PayloadType, date::Date, none::NoPayload};
// use log::kv::ToValue;
pub use rusqlite::types::Type as SqlType;
use rusqlite::{
    Connection, OptionalExtension, fallible_streaming_iterator::FallibleStreamingIterator,
};

use crate::{
    bind::{Bind, Binder},
    database::{
        ids::{FileId, TagId},
        tag::{datetime::DateTime, score::Score, time::Time},
    },
    error::DBError,
    extensions::utf8_path_ext::Utf8PathExt,
};
use crate::{
    database::tag::{integer::Integer, stringcontainer::StringContainer},
    datamanager::FileData,
    error::DataError,
};
use csv::{self};

/**
 * This small helper function helps the compiler and acts as a type hint.
 */
fn convert<T: Into<DataError>>(err: T) -> DataError {
    err.into()
}

#[derive(Debug)]
#[repr(transparent)]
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

    pub fn inner(&'a self) -> &'a rusqlite::Transaction<'a> {
        &self.tx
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
        let mut reader = csv::ReaderBuilder::new();
        let mut reader = reader.flexible(true).from_path(path)?;
        for record in reader.records() {
            let record = record?;
            let Some(filepath) = record.get(0) else {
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
            let filehash = FileHash::from_raw(filepath.as_bytes());
            // TODO: this can probably be just .filename()
            let (_, filename) = Utf8Path::new(filepath).split_parent();
            // TODO: use upsert
            let fileid = self.get_fileid(filehash).unwrap_or_else(|| {
                let id = self
                    .insert_fileid(filename, filehash, filepath)
                    .expect("Database Error");
                created.push(id);
                // add path
                self.add_filepath(id, filepath, FileModified::from_unix_seconds(0u64))
                    .expect("load csv");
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
        let mut reader = csv::ReaderBuilder::new();
        let mut reader = reader.flexible(true).from_path(path)?;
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
     * Return all files queried.
     */
    pub fn query(&mut self, query: &str) -> Result<Vec<FileData>, ParseError> {
        let query = Query::parse(query).resolve(self).normalize().sqlable();
        // TODO: ParseError? Should we return them?!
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
                row.get::<&str, String>("parent").unwrap().into(),
                row.get::<&str, String>("path").unwrap().into(),
            ));
        }
        result
    }

    /// just for testing purpose!
    pub fn raw_sql_print(&self, sql: &str) {
        let mut stmt = self.conn.prepare(sql).expect("error in sql");
        let mut rows = stmt.query([]).expect("error when binding");
        let mut count = 0;
        while let Ok(Some(row)) = rows.next() {
            println!("{:?}", row);
            count += 1;
        }
        if count == 0 {
            println!("No row found for {sql}");
        }
    }

    pub fn count(
        &self,
        table: &str,
        conditions: &[(&str, rusqlite::types::ToSqlOutput)],
    ) -> Result<usize, DBError> {
        let where_clause = conditions
            .iter()
            .map(|(key, _)| format!("{key} is ?"))
            .collect::<Vec<_>>()
            .join(" AND ");
        let sql = format!(
            "SELECT *
             FROM {table}
             WHERE {where_clause}"
        );
        let mut stmt = self.conn.prepare(&sql).unwrap();
        let rows = stmt
            .query(rusqlite::params_from_iter(
                conditions.iter().map(|(_, val)| val),
            ))
            .unwrap();
        rows.count().map_err(|err| err.into())
    }

    pub fn has(
        &self,
        table: &str,
        conditions: &[(&str, rusqlite::types::ToSqlOutput)],
    ) -> Result<bool, DBError> {
        self.count(table, conditions).map(|count| count > 0)
    }

    pub fn single(
        &self,
        table: &str,
        conditions: &[(&str, rusqlite::types::ToSqlOutput)],
    ) -> Result<bool, DBError> {
        self.count(table, conditions).map(|count| count == 1)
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

    pub fn get_file_data(&self, filehash: FileHash) -> Option<FileData> {
        self.conn
            .prepare("SELECT id, name, path FROM file WHERE hash=?1")
            .unwrap()
            .query_row((filehash,), |row| {
                Ok(FileData::new(
                    row.get("id")?,
                    row.get("name")?,
                    row.get::<&str, String>("parent")?.into(),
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
        &mut self,
        filename: impl AsRef<str>,
        filehash: FileHash,
        db_path: impl AsRef<str>,
        ext_path: impl AsRef<str>,
        modified: FileModified,
    ) -> Result<FileId, DataError> {
        todo!("Transactions must be used");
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
        &mut self,
        filename: impl AsRef<str>,
        filehash: FileHash,
        db_path: impl AsRef<str>,
        ext_path: impl AsRef<str>,
        modified: FileModified,
    ) -> Result<FileId, DataError> {
        let id = self.insert_fileid(filename, filehash, db_path)?;
        self.add_filepath(id, ext_path, modified).unwrap();
        Ok(id)
    }

    /** Upsert fileid given unique path */
    pub fn add_filepath<P: AsRef<str>>(
        &mut self,
        id: FileId,
        path: P,
        modified: FileModified,
    ) -> Result<(), DataError> {
        let (folder, filename) = Utf8Path::new(path.as_ref()).split_parent();
        // add folders
        let mut tx = self.transaction()?;
        if let Some(folder) = folder {
            tx.insert_folders(folder).expect("load csv");
        }

        // ON CONFLICT(path) DO UPDATE SET fileid = excluded.fileid, modified = ?4
        tx.inner()
            .prepare("INSERT INTO filepath (fileid, name, parent, modified) VALUES (?1,?2,?3,?4)")
            .unwrap()
            .execute((id, filename, folder.map(|utf| utf.as_str()), modified))
            .map(|_| ())
            .map_err(|err| DataError::DBError(err.into()))?;

        tx.commit()?;
        Ok(())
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
        // path here is the real file path inside the database!
        // name is the filename (with extension!)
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

        // filepaths are basically only the location the file is in, not the name itself!
        // we do not care about the modified state
        self.conn.execute(
            "CREATE TABLE IF NOT EXISTS filepath (
                fileid      INTEGER NOT NULL,
                name        TEXT NOT NULL,
                parent      TEXT,
                modified    INTEGER NOT NULL,
                FOREIGN KEY (fileid) REFERENCES file (id)
            )",
            (),
        )?;

        // save the folder structure to show the necessary folders in folder mode
        self.conn.execute(
            "CREATE TABLE IF NOT EXISTS folder (
                id          INTEGER PRIMARY KEY,
                name        TEXT NOT NULL,
                parent      TEXT
            )",
            (),
        )?;
        // partial unique indixes
        self.conn.execute(
            "CREATE UNIQUE INDEX IF NOT EXISTS idx_folder_root
                ON folder(name)
                WHERE parent IS NULL;
            ",
            (),
        )?;
        self.conn.execute(
            "CREATE UNIQUE INDEX IF NOT EXISTS idx_folder_child
                ON folder(name, parent)
                WHERE parent IS NOT NULL;
            ",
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
    use crate::{sql_map, test_file};
    use rusqlite::ToSql;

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

        // assert file path name
        assert!(
            db.single("filepath", sql_map! {name = "file1", parent = "path/to"})
                .unwrap()
        );
        assert!(
            db.single("filepath", sql_map! {name = "file2", parent = "path2/to"})
                .unwrap()
        );
        assert!(
            db.single("filepath", sql_map! {name = "file3", parent = "root"})
                .unwrap()
        );
        assert!(
            db.single("filepath", sql_map! {name = "file4", parent = null})
                .unwrap()
        );
        assert!(
            !db.single("filepath", sql_map! {name = "root", parent = null})
                .unwrap()
        );

        // assert folders
        assert!(
            db.single("folder", sql_map! {name = "to", parent = "path"})
                .unwrap()
        );
        assert!(
            db.single("folder", sql_map! {name = "to", parent = "path2"})
                .unwrap()
        );
        assert_eq!(db.count("folder", sql_map! {name = "to"}).unwrap(), 2);
        assert!(
            db.single("folder", sql_map! {name = "root", parent = null})
                .unwrap()
        );
        assert!(
            db.single("folder", sql_map! {name = "path", parent = null})
                .unwrap()
        );
        assert!(
            !db.single("folder", sql_map! {name = "file4", parent = null})
                .unwrap()
        );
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
}
