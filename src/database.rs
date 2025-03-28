mod file;
mod query;
mod tag;

// Because creating own database is a lot of work, we use surrealDB for now!

use core::panic;
use std::{
    error::Error,
    fmt::format,
    fs::File,
    io::BufRead,
    path::{Path, PathBuf},
    str::FromStr,
};

use file::{FileHash, FileId};
use query::{relation::Relation, BuildSQL, StatementCreator, TagConditionQuery, TagQuery};
use strum::IntoDiscriminant;
use tag::{
    date::Date, manager::TagManager, none::NoPayload, Payload, PayloadType, SqlColumn, TagId,
    ToSqlInsertionParam,
};
// use log::kv::ToValue;
pub use rusqlite::types::Type as SqlType;
use rusqlite::{Connection, OptionalExtension, Statement, ToSql};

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
    folder: PathBuf,
}

impl Database {
    /**
     * Connect to or create a new database with the given path as root
     */
    pub fn open(path: &Path) -> Result<Self, Box<dyn Error>> {
        let folder = path.join(".explotag");
        // create folder if necessary
        std::fs::create_dir_all(&folder)?;
        let path = folder.join("explotag.db");
        let conn = Connection::open(path)?;
        // create tables if necessary
        Database::initialize(&conn)?;
        Ok(Database { conn, folder })
    }

    pub fn close(self) -> Result<(), (Self, Box<dyn Error>)> {
        self.conn.close().map_err(|(conn, error)| {
            (
                Database {
                    conn,
                    folder: self.folder,
                },
                error.into(),
            )
        })
    }

    pub fn dummy() -> Result<Self, Box<dyn Error>> {
        let conn = Connection::open_in_memory()?;
        // create tables if necessary
        Database::initialize(&conn)?;
        Ok(Database {
            conn,
            folder: PathBuf::from("MEMORY"),
        })
    }

    /**
     * Load data from csv file to the database. This is most useful for intergration tests
     */
    pub fn load_csv(&self, path: &Path) -> Result<(), Box<dyn Error>> {
        // read file and assume filename, tagname and payload
        let lines = std::io::BufReader::new(File::open(path)?).lines();
        for line in lines.map_while(Result::ok) {
            let mut split = line.split(" ");
            let Some(filename) = split.next() else {
                return Ok(());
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
            let fileid = self
                .get_fileid(filehash)
                .unwrap_or_else(|| self.insert_fileid(filehash));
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
            self.add_tag(fileid, tagid, payload);
        }
        Ok(())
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
            if !self.has_tag(fileid, tagid, payload) {
                return Ok(false);
            }
        }
        Ok(true)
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

    pub fn add_tag(&self, file: FileId, tag: TagId, payload: Payload) {
        match payload {
            Payload::None(empty) => {
                self.add_tag_with_iterator(NoPayload::TABLE, file, tag, empty.params())
            }
            Payload::Score(score) => todo!(),
            Payload::Date(date) => {
                self.add_tag_with_iterator(Date::TABLE, file, tag, date.params())
            }
            Payload::Time(time) => todo!(),
            Payload::DateTime(date_time) => todo!(),
        }
    }

    pub fn has_tag(&self, file: FileId, tag: TagId, payload: Payload) -> bool {
        let mut creator = StatementCreator::new();
        let query = TagQuery::equal(file, tag, payload);
        query.build_sql(&mut creator);
        let mut stmt = creator
            .stmt(&self.conn)
            .expect("Query does not produce a valid SQL String");
        creator
            .exists(&mut stmt)
            .expect("Could not bind params to Query")
        // create TagQuery und use that to create SQL
        // self.conn.prepare("SELECT 1 FROM ?1 WHERE fileid = ?2 AND tagid = ?3 AND payload = ?2")
    }

    fn add_tag_with_iterator(
        &self,
        tablename: &str,
        file: FileId,
        tag: TagId,
        iter: impl ExactSizeIterator<Item = impl ToSql>,
    ) {
        let vars = Self::repeat_vars(iter.len() + 2);
        let sql = format!("INSERT INTO {} VALUES ({})", tablename, vars);
        let mut stmt = self.conn.prepare(&sql).unwrap();

        // Check parameter count
        if iter.len() + 2 != stmt.parameter_count() {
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
        for param in iter {
            stmt.raw_bind_parameter(cnt, param)
                .expect("Binding Parameter failed");
            cnt += 1;
        }
        stmt.raw_execute().expect("Error in add_tag");
    }

    pub fn query<Q: BuildSQL>(&mut self, query: Q) -> Vec<FileId> {
        let mut creator = StatementCreator::new();
        query.build_sql(&mut creator);
        let mut stmt = creator
            .stmt(&mut self.conn)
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
     * Simple Dummy Query for now
     */
    pub fn query_dummy(&self, tags: Vec<TagId>) -> Vec<FileId> {
        // dynamically prepared statement
        let vars = Self::repeat_vars(tags.len());
        let sql = format!("SELECT filed FROM filetag WHERE tagid IN ({}) GROUP BY fileid HAVING COUNT(DISTINCT tagid) = {} AND COUNT(*) = {}", vars, tags.len(), tags.len());
        self.conn
            .prepare(&sql)
            .unwrap()
            .query_map(rusqlite::params_from_iter(tags.iter()), |row| {
                row.get::<_, FileId>("fileid")
            })
            .expect("Error in query")
            .map(|res| res.unwrap())
            .collect()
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

    /** Create a new file entry. */
    fn insert_fileid(&self, filehash: FileHash) -> FileId {
        self.conn
            .prepare("INSERT INTO file (hash) VALUES (?1)")
            .unwrap()
            .insert((filehash,))
            .expect("Error in insert_fileid")
            .into()
    }

    fn path_from_id(&self, fileid: FileId) -> PathBuf {
        //PERF: we might want to encode with constant size and not allocate a string every time
        self.folder.join(fileid.display())
    }

    fn initialize(conn: &Connection) -> Result<(), Box<dyn Error>> {
        conn.execute(
            "CREATE TABLE IF NOT EXISTS file (
                id    INTEGER PRIMARY KEY,
                hash  BLOB
            )",
            (), // empty list of parameters.
        )?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS tag (
                id          INTEGER PRIMARY KEY,
                name        TEXT,
                type        INTEGER NOT NULL
            )",
            (),
        )?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS tagalias (
                tagid       INTEGER NOT NULL,
                name        TEXT,
                FOREIGN KEY (tagid) REFERENCES tag (id)
            )",
            (),
        )?;

        // Create tables for each data type
        Self::create_table(conn, NoPayload::TABLE, NoPayload::columns())?;
        Self::create_table(conn, Date::TABLE, Date::columns())?;

        Ok(())
    }

    fn create_table(
        conn: &Connection,
        table: &str,
        columns: impl Iterator<Item = impl SqlColumn>,
    ) -> Result<usize, rusqlite::Error> {
        let mut sql = format!(
            "CREATE TABLE IF NOT EXISTS {} (
            fileid      INTEGER NOT NULL,
            tagid       INTEGER NOT NULL,",
            table
        );
        for column in columns {
            sql.push_str(column.name());
            sql.push_str("          ");
            sql.push_str(column.info().to_sql());
            sql.push_str(",");
        }
        sql.push_str(
            "FOREIGN KEY (fileid) REFERENCES file (id),
                    FOREIGN KEY (tagid) REFERENCES tag (id),
                    UNIQUE(fileid, tagid)
                    )",
        );
        conn.execute(&sql, ())
    }

    /**
     * Scan files in the root folder and update database accordingly (this function is not database dependent!)
     */
    pub fn scan(&mut self) {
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
        walkdir::WalkDir::new(&self.folder).follow_links(true);
    }
}

impl TagManager for Database {
    fn get(&self, name: &str) -> Option<(TagId, PayloadType)> {
        self.get_tag(name)
    }
}

#[cfg(test)]
mod tests {
    use crate::{database::tag::none::NoPayload, test_file};

    use super::{
        tag::{date::Date, score::Score},
        *,
    };
    use std::{fs::File, io::Write};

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
    fn database_query() {
        let db = Database::dummy().expect("Error while creating DB");

        let fileid_1 = db.insert_fileid(FileHash::from_raw(0u128));
        let fileid_2 = db.insert_fileid(FileHash::from_raw(1u128));

        let tag_none_1 = db.create_tag("Tag1", PayloadType::None);
        let tag_date_1 = db.create_tag("date1", PayloadType::Date);
        let tag_score_1 = db.create_tag("score1", PayloadType::Score);

        db.add_tag(fileid_1, tag_none_1, Payload::None(NoPayload::new()));
        db.add_tag(
            fileid_1,
            tag_date_1,
            Payload::Date(Date::new(2024, 1, 1).unwrap()),
        );
        db.add_tag(
            fileid_2,
            tag_date_1,
            Payload::Date(Date::new(2024, 1, 1).unwrap()),
        );
        db.add_tag(
            fileid_1,
            tag_score_1,
            Payload::Score(Score::with_rating(1000.0)),
        );
        db.add_tag(
            fileid_2,
            tag_score_1,
            Payload::Score(Score::with_rating(1300.0)),
        );

        // we try out the query by hand for now
        // SELECT DISTINCT t1.file_id
        // FROM your_table t1
        // WHERE
        // -- Condition Group 1: (tag_id_1, payload_1) OR (tag_id_2, payload_2)
        // (EXISTS (SELECT 1 FROM your_table t2 WHERE t2.file_id = t1.file_id AND t2.tag_id = tag_id_1 AND t2.payload = payload_1)
        // OR EXISTS (SELECT 1 FROM your_table t2 WHERE t2.file_id = t1.file_id AND t2.tag_id = tag_id_2 AND t2.payload = payload_2))

        // AND

        // -- Condition Group 2: (tag_id_3, payload_3) AND (tag_id_4, payload_4)
        // EXISTS (SELECT 1 FROM your_table t3 WHERE t3.file_id = t1.file_id AND t3.tag_id = tag_id_3 AND t3.payload = payload_3)
        // AND EXISTS (SELECT 1 FROM your_table t4 WHERE t4.file_id = t1.file_id AND t4.tag_id = tag_id_4 AND t4.payload = payload_4)

        // OR

        // -- Condition Group 3: (tag_id_5, payload_5)
        // EXISTS (SELECT 1 FROM your_table t5 WHERE t5.file_id = t1.file_id AND t5.tag_id = tag_id_5 AND t5.payload = payload_5);

        let sql = "SELECT DISTINCT id FROM file t1 WHERE EXISTS (SELECT 1 FROM filetag t2 WHERE t2.fileid = t1.id AND t2.tagid = ?1 AND t2.payload = ?2) AND EXISTS (SELECT 1 FROM filetag t2 WHERE t2.fileid = t1.id AND t2.tagid = ?3 and t2.payload = ?4)";
        let params = (
            tag_score_1,
            Payload::Score(Score::with_rating(1300.0)),
            tag_date_1,
            Payload::Date(Date::new(2024, 1, 1).unwrap()),
        );

        // TODO: ask query -> if only existence, we finish after t5.tag_id = tag_id_5. Otherwise add "AND t5.payload XXX payload_5 XXX payload6"

        let fileids: Vec<FileId> = db
            .conn
            .prepare(sql)
            .unwrap()
            .query(params)
            .unwrap()
            .mapped(|row| row.get("fileid"))
            .flat_map(|r| r.ok().map(|id: i64| id.into()))
            .collect();

        assert_eq!(fileids, vec![fileid_2]);
        //TODO: check if fileids are correct

        // assert_eq!(db.query(vec![tagid]), vec![fileid]);
    }

    #[test]
    fn database_fileids() {
        let db = Database::dummy().expect("Error while creating DB");
        let fileid = db.insert_fileid(FileHash::from_raw(0u128));

        assert_eq!(db.get_fileid(FileHash::from_raw(0u128)), Some(fileid));
        assert_eq!(db.get_fileid(FileHash::from_raw(1u128)), None);
    }

    #[test]
    fn database_creation() {
        //test file moving/loading with https://docs.rs/tempfile/latest/tempfile/
        //see also: https://www.reddit.com/r/rust/comments/yfharn/write_tests_around_the_file_system/
        let dir = tempfile::tempdir().expect("Temp Directory could not be created");
        let db = Database::open(dir.path()).expect("Error while creating DB");

        let file_path = dir.path().join("my-temporary-note.txt");
        // drop file handle afterwards, so we are able to drop directory
        {
            let mut file = File::create(&file_path).expect("Could not create temp file");
            writeln!(file, "First text file content").expect("Could not write into temp file");
        }

        let res = db.add_file(&file_path);
        println!("{:?}", res);
        assert!(res.is_ok());

        db.close().expect("Could not close database");
        dir.close().expect("Could not delete temp directory");
    }

    #[test]
    fn database_load_and_check_csv() {
        //TODO: check if this test works -> we need to implement payload.build_sql()
        let db = Database::dummy().unwrap();
        db.load_csv(test_file!("db.csv"))
            .expect("loading db.csv should work");
        assert!(db
            .contains_csv(test_file!("db.csv"))
            .expect("Checking CSV should work"));
    }
}
