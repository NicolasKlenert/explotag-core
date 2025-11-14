mod column;
mod file;
mod parser;
mod query;
mod statement;
mod tag;

// Because creating own database is a lot of work, we use surrealDB for now!

use core::panic;
use std::{
    error::Error,
    fs::File,
    io::BufRead,
    path::{Path, PathBuf},
    str::FromStr,
    time::SystemTime,
};

use column::{CreateSet, SqlColumn, ToSqlInsertionParam};
use file::{FileHash, FileId, FileModified};
use parser::{insert::InsertionParser, ParseError};
use query::{tag::TagQuery, Query};
use statement::{delcat, join::JoinExt, BuildSQL, SqlStatement};
use tag::{date::Date, manager::TagManager, none::NoPayload, Payload, PayloadType, Tag, TagId};
// use log::kv::ToValue;
pub use rusqlite::types::Type as SqlType;
use rusqlite::{fallible_iterator::FallibleIterator, Connection, OptionalExtension, ToSql};
use time::error::Parse;

/**
 * This is different to SqlType, as null can not be an affinity
 */
pub enum SqlColumnAffinity {
    Text,
    Integer,
    Real,
    Blob,
}

pub struct SqlColumnInformation {
    pub affinity: SqlColumnAffinity,
    pub nullable: bool,
}

impl SqlColumnInformation {
    pub fn to_sql(&self) -> &'static str {
        if self.nullable {
            match self.affinity {
                SqlColumnAffinity::Text => "TEXT",
                SqlColumnAffinity::Integer => "INTEGER",
                SqlColumnAffinity::Real => "REAL",
                SqlColumnAffinity::Blob => "BLOB",
            }
        } else {
            match self.affinity {
                SqlColumnAffinity::Text => "TEXT NOT NULL",
                SqlColumnAffinity::Integer => "INTEGER NOT NULL",
                SqlColumnAffinity::Real => "REAL NOT NULL",
                SqlColumnAffinity::Blob => "BLOB NOT NULL",
            }
        }
    }
}

#[derive(Debug)]
pub struct Database {
    conn: Connection,
}

impl Database {
    /**
     * Connect to or create a new database with the given path as root
     */
    pub fn open(folder: &Path) -> Result<Self, Box<dyn Error>> {
        // create folder if necessary
        std::fs::create_dir_all(folder)?;
        let path = folder.join("explotag.db");
        let conn = Connection::open(path)?;
        // create tables if necessary
        let db = Database { conn };
        db.initialize()?;
        Ok(db)
    }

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

    /**
     * Load data from csv file to the database. This is most useful for intergration tests
     */
    pub fn load_csv(&self, path: &Path) -> Result<Vec<FileId>, Box<dyn Error>> {
        // save all fileids created
        let mut created = Vec::new();
        // read file and assume filename, tagname and payload
        let lines = std::io::BufReader::new(File::open(path)?).lines();
        for line in lines.map_while(Result::ok) {
            let mut split = line.split(" ");
            let Some(filename) = split.next() else {
                return Ok(created);
            };
            let Some(tagname) = split.next() else {
                return Err("Line ends abruptly".into());
            };
            let payload = match split.next() {
                Some(payload_string) => {
                    Payload::from_str(payload_string).map_err(|_| "Payload could not be parsed")?
                }
                None => Payload::None(NoPayload::new()),
            };

            // check if filename exists, if not create
            let filehash = FileHash::from_str(filename);
            let fileid = self.get_fileid(filehash).unwrap_or_else(|| {
                let id = self.insert_fileid(filehash);
                created.push(id);
                id
            });
            // check if tag exists, if not create
            let (tagid, payload_type) = self.get_tag(tagname).unwrap_or_else(|| {
                (
                    self.create_tag(tagname, payload.discriminant()),
                    payload.discriminant(),
                )
            });
            // check if payload types are congruent
            if payload_type != payload.discriminant() {
                return Err("Detected Payload Type does not coincide with Tag Type".into());
            }
            // add tag
            self.add_tag(fileid, tagid, &payload);
        }
        Ok(created)
    }

    pub fn contains_csv(&self, path: &Path) -> Result<bool, Box<dyn Error>> {
        // check if all tags and payload exists like in the csv
        let lines = std::io::BufReader::new(File::open(path)?).lines();
        for line in lines.map_while(Result::ok) {
            let mut split = line.split(" ");
            let Some(filename) = split.next() else {
                return Ok(true);
            };
            let Some(tagname) = split.next() else {
                return Err("Line ends abruptly".into());
            };
            let payload = match split.next() {
                Some(payload_string) => {
                    Payload::from_str(payload_string).map_err(|_| "Payload could not be parsed")?
                }
                None => Payload::None(NoPayload::new()),
            };

            // check if filename exists, if not error
            let filehash = FileHash::from_str(filename);
            let fileid = self.get_fileid(filehash).ok_or("Filename does not exist")?;
            // check if tag exists, if not error
            let (tagid, payload_type) = self.get_tag(tagname).ok_or("Tagname does not exist")?;
            // check if payload types are congruent
            if payload_type != payload.discriminant() {
                return Err("Detected Payload Type does not coincide with Tag Type".into());
            }
            // check tag
            if !self.has_tag(fileid, tagid, &payload) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub fn add_filepath(&self, path: &Path) -> std::io::Result<FileId> {
        let filehash = FileHash::from_path(path)?;
        let modified = FileModified::from_path(path)?;
        let path_str = path.to_str().unwrap();
        // insert file if it does not exist yet
        let fileid = self
            .get_fileid(filehash)
            .unwrap_or_else(|| self.insert_fileid(filehash));
        // insert path if it does not exist yet
        self.insert_path(fileid, path_str, modified);
        Ok(fileid)
    }

    /**
     * Instead of moving the file to a specific directory (like add_file), we only watch it. This makes more sense in the beginning...
     * I still have to think about what mode I want or how to interact between them...
     */
    pub fn watch_file(&self, path: &Path) -> std::io::Result<FileId> {
        let filehash = FileHash::from_path(path)?;
        if let Some(fileid) = self.get_fileid(filehash) {
            // database already has some file with the filehash, check if we have the same file
            if !file::same_content(path, &self.path_from_id(fileid))? {
                Err(std::io::Error::new(
                    std::io::ErrorKind::AlreadyExists,
                    "Filehash exists for a different file!",
                ))
            } else {
                Ok(fileid)
            }
        } else {
            // create a new file
            let fileid = self.insert_fileid(filehash);
            self.insert_path(
                fileid,
                path.to_string_lossy(),
                FileModified::from_path(path)?,
            );
            Ok(fileid)
        }
    }

    /** Add a file to the database. Settings decide if we only move, move and softlink or copy the file.
     * For now: only move. If the file already exists, the hash is the same and we check if both files are the same.
     *
     * Returns the id of the file OR None if a different file with the same hash exists (should basically never happen).
     * It also returns None if if was not possible to add the file to the database or the hash could not be calculated.
     * We might want to return Results later on to better tell the user what went wrong!
     */
    pub fn add_file(&self, path: &Path) -> std::io::Result<FileId> {
        let filehash = FileHash::from_path(path)?;
        if let Some(fileid) = self.get_fileid(filehash) {
            // database already has some file with the filehash, check if we have the same file
            if !file::same_content(path, &self.path_from_id(fileid))? {
                Err(std::io::Error::new(
                    std::io::ErrorKind::AlreadyExists,
                    "Filehash exists for a different file!",
                ))
            } else {
                Ok(fileid)
            }
        } else {
            // move/copy the file if possible
            let fileid = self.insert_fileid(filehash);
            let filepath = self.path_from_id(fileid);
            // TODO: instead of using the same_filesystem test, we can just try to rename and catch the errors
            // TODO: we also do not make use of any settings
            std::fs::rename(path, &filepath)?;
            // same_filesystem does not work currently (as it must also function without the existence of a file)
            // match same_filesystem(path, &filepath)? {
            //     true => std::fs::rename(path, &filepath)?,
            //     false => {
            //         std::fs::copy(path, &filepath)?;
            //     }
            // };
            Ok(fileid)
        }
    }

    pub fn create_tag(&self, name: &str, payload_type: PayloadType) -> TagId {
        self.conn
            .prepare("INSERT INTO tag (name, type) VALUES (?1, ?2)")
            .unwrap()
            .insert((name, payload_type))
            .expect("Error in create_tag")
            .into()
    }

    pub fn get_tag(&self, name: &str) -> Option<(TagId, PayloadType)> {
        self.conn
            .prepare("SELECT id, type FROM tag WHERE name = ?1 LIMIT 1")
            .unwrap()
            .query_row((name,), |row| Ok((row.get("id")?, row.get("type")?)))
            .optional()
            .expect("Error in get_tag")
    }

    pub fn get_name(&self, id: TagId) -> String {
        // Box<str> might be smarter than String
        self.conn
            .prepare("SELECT name FROM tag WHERE id = ?1 LIMIT 1")
            .unwrap()
            .query_row((id,), |row| row.get("name"))
            .expect("Error in get_name")
    }

    /**
     * Adds the given tag. If the tag already exists, payload gets updated!
     */
    pub fn add_tag(&self, file: FileId, tag: TagId, payload: &Payload) {
        match payload {
            Payload::None(empty) => self.add_tag_generic(file, tag, empty),
            Payload::Score(score) => todo!(),
            Payload::Date(date) => self.add_tag_generic(file, tag, date),
            Payload::Time(time) => todo!(),
            Payload::DateTime(date_time) => todo!(),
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
     */
    fn add_tag_generic<T: ToSqlInsertionParam>(&self, file: FileId, tag: TagId, value: &T) {
        let vars = Self::repeat_vars(T::columns().len() + 2);
        //ON CONFLICT(path) DO UPDATE SET fileid = excluded.fileid
        let mut sql = format!(
            "INSERT INTO {} VALUES ({}) ON CONFLICT(fileid, tagid) DO ",
            T::TABLE,
            vars
        );
        if T::columns().is_empty() {
            sql.push_str(" NOTHING");
        } else {
            sql.push_str(" UPDATE SET");
            for column in T::columns().iter() {
                sql.push(' ');
                sql.push_str(column.name());
                sql.push_str(" = excluded.");
                sql.push_str(column.name());
                sql.push_str(", ");
            }
            sql.pop();
            sql.pop();
        }
        sql.push(';');
        let mut stmt = self.conn.prepare(&sql).unwrap();

        // Check parameter count
        if T::columns().len() + 2 != stmt.parameter_count() {
            // return Err(rusqlite::Error::InvalidParameterCount(
            //     self.params.len(),
            //     stmt.parameter_count(),
            // ));
            panic!("Wrong numbers of parameters!");
        }

        stmt.raw_bind_parameter(1, file)
            .expect("Binding Parameter failed");
        stmt.raw_bind_parameter(2, tag)
            .expect("Binding Parameter failed");
        let mut cnt = 3;
        for param in T::columns().param(value).iter() {
            stmt.raw_bind_parameter(cnt, param)
                .expect("Binding Parameter failed");
            cnt += 1;
        }
        stmt.raw_execute().expect("Error in add_tag");
    }

    /**
     * Return all files queried.
     */
    pub fn query(&self, query: &str) -> Result<Vec<FileId>, ParseError> {
        let query = Query::parse(self, query)?;
        Ok(self.query_raw(&query))
    }

    pub fn query_raw<'a, Q: BuildSQL<'a>>(&self, query: Q) -> Vec<FileId> {
        let mut creator = SqlStatement::new();
        query.build_sql(&mut creator);
        let mut stmt = creator
            .stmt(&self.conn)
            .expect("Query does not produce a valid SQL String");
        let mut rows = creator
            .rows(&mut stmt)
            .expect("Query can not be executed succesfully");
        let mut result = Vec::new();
        while let Some(row) = rows.next().expect("Error getting next row") {
            result.push(row.get("fileid").expect("invalid column name"));
        }
        result
    }

    /**
     * Give all files in the given directory all tags given by insert.
     */
    pub fn insert(&self, dir: &str, insert: &str) -> Result<(), ParseError> {
        //TODO: do now allow dir string and insert string. Instead parsing and resolving should be done outside!
        //TODO: -> we take FileId and InsertionTagId!
        //TODO: if we want to do bulk, we may want to allow Slices of these also (or iterators)
        let insert = InsertionParser::parse(insert.into()).resolve(self);
        // .tags()
        // .into_iter()
        // .map(|tagname| tagname.resolve(self))
        // .flat_map(Result::ok);

        // TODO: this might be a problem, as paths can change over time, the path might not map correctly to the filehash...
        // Instead we want a get_fileid_or_create_from_path function!
        let fileids = self.get_fileids_from_path(dir);
        for fileid in fileids {
            for tag in insert.tags() {
                if let Some(payload) = tag.payload() {
                    self.add_tag(fileid, tag.id(), payload);
                } else {
                    self.remove_tag(fileid, tag.id());
                }
            }
        }
        Ok(())
    }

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
        let sql = match T::columns().is_empty() {
            true => delcat!(
                "SELECT tagid from ",
                T::TABLE,
                " WHERE fileid=",
                file.to_sql().unwrap()
            ),
            false => delcat!(
                "SELECT tagid, ",
                T::columns().names().join(", "),
                " from ",
                T::TABLE,
                " WHERE fileid=",
                file.to_sql().unwrap()
            ),
        };
        println!("{:?}", sql);
        let mut stmt = sql.stmt(&self.conn).unwrap();
        let results = sql
            .rows(&mut stmt)
            .unwrap()
            .map(|row| {
                let object = T::create(CreateSet::new(row)).ok_or(rusqlite::Error::InvalidQuery)?;
                let tagid: TagId = row.get_ref_unwrap("tagid").into();
                Ok(Tag::new(tagid, object.into()))
            })
            .iterator()
            .flat_map(Result::ok);
        tags.extend(results);
    }

    fn repeat_vars(count: usize) -> String {
        assert_ne!(count, 0);
        let mut s = "?,".repeat(count);
        s.pop();
        s
    }

    fn get_fileid(&self, filehash: FileHash) -> Option<FileId> {
        self.conn
            .prepare("SELECT id FROM file WHERE hash=?1")
            .unwrap()
            .query_row((filehash,), |row| row.get("id"))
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
    fn insert_fileid(&self, filehash: FileHash) -> FileId {
        self.conn
            .prepare("INSERT INTO file (hash) VALUES (?1)")
            .unwrap()
            .insert((filehash,))
            .expect("Error in insert_fileid")
            .into()
    }

    /** Upsert fileid given unique path */
    fn insert_path<P: AsRef<str>>(&self, id: FileId, path: P, modified: FileModified) {
        self.conn
            .prepare("INSERT INTO filepath (fileid, path, modified) VALUES (?1,?2, ?3) ON CONFLICT(path) DO UPDATE SET fileid = excluded.fileid, modified = ?3")
            .unwrap()
            .insert((id, path.as_ref(), modified))
            .expect("Error in insert_path");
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
        // hash (because it is a blob) should always be at the end of the table for performance reasons
        self.conn.execute(
            "CREATE TABLE IF NOT EXISTS file (
                id    INTEGER PRIMARY KEY,
                hash  BLOB
            )",
            (), // empty list of parameters.
        )?;

        self.conn.execute(
            "CREATE TABLE IF NOT EXISTS tag (
                id          INTEGER PRIMARY KEY,
                name        TEXT UNIQUE,
                type        INTEGER NOT NULL
            )",
            (),
        )?;

        self.conn.execute(
            "CREATE TABLE IF NOT EXISTS tagalias (
                tagid       INTEGER NOT NULL,
                name        TEXT,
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

        // Create tables for each data type
        self.create_table::<NoPayload>()?;
        self.create_table::<Date>()?;

        Ok(())
    }

    fn create_table<T: ToSqlInsertionParam>(&self) -> Result<usize, rusqlite::Error> {
        let mut sql = format!(
            "CREATE TABLE IF NOT EXISTS {} (
            fileid      INTEGER NOT NULL,
            tagid       INTEGER NOT NULL,",
            T::TABLE,
        );
        for column in T::columns().iter() {
            sql.push_str(column.name());
            sql.push_str("          ");
            sql.push_str(column.info().to_sql());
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
    fn get(&self, name: &str) -> Option<(TagId, PayloadType)> {
        self.get_tag(name)
    }
    fn get_name(&self, id: TagId) -> String {
        self.get_name(id)
    }
    fn create(&self, name: &str, payload_type: PayloadType) -> TagId {
        self.create_tag(name, payload_type)
    }
    fn delete(&self, id: TagId) {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use crate::test_file;

    use super::*;

    #[test]
    fn database_create_tags() {
        let db = Database::dummy().expect("Error while creating DB");
        let tagid1 = db.create_tag("Tag1", PayloadType::None);
        let tagid2 = db.create_tag("Tag2", PayloadType::Score);
        assert_eq!(db.get_tag("Tag1"), Some((tagid1, PayloadType::None)));
        assert_eq!(db.get_tag("Tag2"), Some((tagid2, PayloadType::Score)));
        assert_eq!(db.get_tag("NoTagName"), None);
    }

    #[test]
    fn database_fileids() {
        let db = Database::dummy().expect("Error while creating DB");
        let fileid = db.insert_fileid(FileHash::from_raw(0u128));

        assert_eq!(db.get_fileid(FileHash::from_raw(0u128)), Some(fileid));
        assert_eq!(db.get_fileid(FileHash::from_raw(1u128)), None);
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
        let db = Database::dummy().unwrap();
        db.load_csv(test_file!("db.csv"))
            .expect("loading db.csv should work");
        assert!(db
            .contains_csv(test_file!("db.csv"))
            .expect("Checking CSV should work"));
    }

    #[test]
    fn database_add_tag() {
        let db = Database::dummy().unwrap();
        let file1 = db.insert_fileid(FileHash::from_str("file1"));
        let file2 = db.insert_fileid(FileHash::from_str("file2"));
        let tag1 = db.create_tag("tag1", PayloadType::None);
        let tag2 = db.create_tag("tag2", PayloadType::Date);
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
        let db = Database::dummy().unwrap();
        let file1 = db.insert_fileid(FileHash::from_str("file1"));
        let tag1 = db.create_tag("tag1", PayloadType::None);
        let tag2 = db.create_tag("tag2", PayloadType::Date);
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
        let db = Database::dummy().unwrap();
        let created = db
            .load_csv(test_file!("db.csv"))
            .expect("loading db.csv should work");
        let input = "nonetag1 nonetag2";
        let result = db.query(input).expect("No query error");
        assert_eq!(result.len(), 1);
        assert!(created.contains(&result[0]));
    }

    #[test]
    fn database_file_paths() {
        let db = Database::dummy().unwrap();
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
            db.insert_path(file, paths[index], FileModified::from_unix_seconds(1234567));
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
