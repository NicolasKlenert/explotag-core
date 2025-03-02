mod file;

// Because creating own database is a lot of work, we use surrealDB for now!

use std::{
    error::Error,
    fs::File,
    io::{BufReader, Read},
    path::{Path, PathBuf},
};

use log::kv::ToValue;
use rusqlite::{
    types::{FromSql, ToSqlOutput},
    Connection, OptionalExtension, ToSql,
};
use serde::{Deserialize, Serialize};
use xxhash_rust::xxh3::Xxh3;
// use xxhash_rust::xxh3::Xxh3;

pub struct Database {
    conn: Connection,
    folder: PathBuf,
}

#[derive(Debug, Copy, Clone)]
pub struct FileHash {
    hash: u128,
}

impl FileHash {
    pub fn from_path(path: &Path) -> std::io::Result<Self> {
        // PERF: it might be stupid to put the buffer in here
        let mut hasher = Xxh3::new();
        let mut buffer = [0u8; 1024 * 16];
        let mut file = File::open(path)?;
        let mut n = 1;
        hasher.reset();
        while n > 0 {
            n = file.read(&mut buffer)?;
            hasher.update(&buffer[..n]);
        }
        Ok(FileHash {
            hash: hasher.digest128(),
        })
    }
}

impl FromSql for FileHash {
    fn column_result(value: rusqlite::types::ValueRef<'_>) -> rusqlite::types::FromSqlResult<Self> {
        let bytes = <[u8; 16]>::column_result(value)?;
        Ok(FileHash {
            hash: u128::from_be_bytes(bytes),
        })
    }
}

impl From<FileHash> for rusqlite::types::Value {
    fn from(value: FileHash) -> Self {
        Self::Blob(value.hash.to_be_bytes().to_vec())
    }
}

impl From<&FileHash> for rusqlite::types::Value {
    fn from(value: &FileHash) -> Self {
        Self::Blob(value.hash.to_be_bytes().to_vec())
    }
}

// impl From<&FileHash> for rusqlite::types::ValueRef<'_> {
//     fn from(value: &FileHash) -> Self {
//         Self::Blob(&value.hash.to_be_bytes().to_vec())
//     }
// }

impl From<FileHash> for ToSqlOutput<'_> {
    fn from(value: FileHash) -> Self {
        ToSqlOutput::Owned(value.into())
    }
}

impl From<&FileHash> for ToSqlOutput<'_> {
    fn from(value: &FileHash) -> Self {
        ToSqlOutput::Owned(value.into())
    }
}

impl ToSql for FileHash {
    fn to_sql(&self) -> rusqlite::Result<rusqlite::types::ToSqlOutput<'_>> {
        Ok(ToSqlOutput::from(self))
    }
}

fn same_content(a: &Path, b: &Path) -> std::io::Result<bool> {
    // TODO/PERF: check metadata and check if both files have the same size
    let file1 = File::open(a)?;
    let file2 = File::open(b)?;
    let mut reader1 = BufReader::new(file1);
    let mut reader2 = BufReader::new(file2);
    let mut buf1 = [0u8; 1024 * 16];
    let mut buf2 = [0u8; 1024 * 16];

    loop {
        let n1 = reader1.read(&mut buf1)?;
        let n2 = reader2.read(&mut buf2)?;
        if n1 != n2 {
            return Ok(false);
        }
        if buf1 != buf2 {
            return Ok(false);
        }
        if n1 == 0 {
            return Ok(true);
        }
    }
}

pub struct DBFile {
    id: i32,
    hash: FileHash,
}

pub struct DBFilePath {
    fileid: i32,
    path: PathBuf,
}

#[derive(Debug)]
struct Person {
    id: i32,
    name: String,
    data: Option<Vec<u8>>,
}

impl Database {
    fn new(folder: PathBuf) -> Result<Self, Box<dyn Error>> {
        log::info!("Create new database!");
        //TODO: we might want to use tokio::fs
        std::fs::create_dir(folder.as_path())?;
        let path = folder.join("explotag.db");
        let conn = Connection::open(path)?;

        conn.execute(
            "CREATE TABLE file (
                id    INTEGER PRIMARY KEY,
                hash  BLOB,
            )",
            (), // empty list of parameters.
        )?;

        conn.execute(
            "CREATE TABLE filepath (
                fileid      INTEGER NOT NULL,
                path        TEXT NOT NULL,
                FOREIGN KEY (fileid) REFERENCES file (id)
            )",
            (),
        )?;

        // we want to save key->value pairs (of different types) and delete everything else
        // each type of key->value pair gets its own table. For now we have: times, strings, scores
        // every key has a string representation and belongs to one specific type

        // basically the entity names
        conn.execute(
            "CREATE TABLE label (
                id          INTEGER PRIMARY KEY,
                name        TEXT,
            )",
            (),
        )?;

        conn.execute(
            "CREATE TABLE key (
                id          INTEGER PRIMARY KEY,
                name        TEXT,
            )",
            (),
        )?;

        // // represents the enum strings -> we might want to divide
        // // one is: labelid, keyid, name -> the enum string itself
        // // the other: name origin -> union structure for aliases
        // conn.execute(
        //     "CREATE TABLE catalog (
        //         id          INTEGER PRIMARY KEY,
        //         labelid     INTEGET NOT NULL,
        //         keyid       INTEGER NOT NULL,
        //         name        TEXT,
        //         origin      INTEGER,
        //         FOREIGN KEY (labelid) REFERENCES label (id)
        //         FOREIGN KEY (keyid) REFERENCES key (id)
        //         FOREIGN KEY (origin) REFERENCES catalog (id)
        //     )",
        //     (),
        // )?;

        conn.execute(
            "CREATE TABLE tag (
                id          INTEGER PRIMARY KEY,
                labelid     INTEGET NOT NULL,
                keyid       INTEGER NOT NULL,
                name        TEXT,
                FOREIGN KEY (labelid) REFERENCES label (id)
                FOREIGN KEY (keyid) REFERENCES key (id)
            )",
            (),
        )?;

        conn.execute(
            "CREATE TABLE tagalias (
                tagid       INTEGER NOT NULL,
                name        TEXT,
                FOREIGN KEY (tagid) REFERENCES tag (id)
            )",
            (),
        )?;

        // entities might have a from->to relationship to entities of the same fileid! (references to itself)
        conn.execute(
            "CREATE TABLE entity (
                id          INTEGER PRIMARY KEY,
                fileid      INTEGER NOT NULL,
                labelid     INTEGER NOT NULL,
                FOREIGN KEY (fileid) REFERENCES file (id)
                FOREIGN KEY (labelid) REFERENCES label (id)
            )",
            (),
        )?;

        // entitity->labelid == tag->labelid
        conn.execute(
            "CREATE TABLE entitytag (
                entityid    INTEGER NOT NULL,
                tagid       INTEGER NOT NULL,
                FOREIGN KEY (entityid) REFERENCES entity (id)
                FOREIGN KEY (tagid) REFERENCES tag (id)
                UNIQUE(entitiyid, tagid)
            )",
            (),
        )?;

        // let me = DBFile {
        //     id: 0,
        //     hash: FileHash { hash: 0b00010001 },
        // };
        // conn.execute("INSERT INTO file (hash) VALUES (?1)", (&me.hash,))?;

        // {
        //     // example of statement to execute
        //     let mut stmt = conn.prepare("SELECT id, name, data FROM person")?;
        //     let person_iter = stmt.query_map([], |row| {
        //         Ok(Person {
        //             id: row.get(0)?,
        //             name: row.get(1)?,
        //             data: row.get(2)?,
        //         })
        //     })?;

        //     for person in person_iter {
        //         log::info!("Found person {:?}", person.unwrap());
        //     }
        // }

        Ok(Database { conn, folder })
    }

    fn connect(folder: PathBuf) -> Result<Self, Box<dyn Error>> {
        log::info!("Connect to database!");
        let path = folder.join("explotag.db");
        let conn = Connection::open(path)?;
        Ok(Database { conn, folder })
    }

    /**
     * Connect to or create a new database with the given path as root
     */
    pub fn open(path: &Path) -> Result<Self, Box<dyn Error>> {
        let folder = path.join(".explotag");
        //TODO: we might want to use tokio::fs
        let existence = std::fs::exists(folder.as_path())?;
        match existence {
            true => Self::connect(folder),
            false => Self::new(folder),
        }
    }

    /** Given a file, we want to check if it already exists in the database or not */
    pub fn file(&mut self, path: &Path) -> Result<(), Box<dyn Error>> {
        let filehash = FileHash::from_path(path)?;
        if let Some(fileid) = self.get_fileid(filehash) {
            let mut first_path = None;
            // get paths and check if path already exists
            // also save first path
            {
                let mut stmt = self
                    .conn
                    .prepare("SELECT path FROM person WHERE hash=?1")
                    .unwrap();

                let mut rows = stmt
                    .query_map((filehash,), |row| row.get::<_, String>("path"))
                    .expect("Error in file method of database");

                // iterator through the rows, ignoring erros (for now)
                while let Some(Ok(row)) = rows.next() {
                    // save the first path, so we are able to check file content later on
                    if first_path.is_none() {
                        first_path = Some(row.clone());
                    }
                    if row.as_str() == path.as_os_str() {
                        // we return, as file already exists
                        return Ok(());
                    }
                }
            }
            // TODO: for now we assume the files to be the same if some error hapens. This can be seen as a bug!
            if first_path.is_some_and(|p| !same_content(Path::new(&p), path).unwrap_or(true)) {
                // ERROR: different file content but same hash!
                log::error!("DIFFERENT FILES BUT SAME HASH!");
                return Err("HASH CONFLICT".into());
            }
            self.insert_file_path(fileid, path);
        } else {
            self.insert_file(filehash, path);
        }
        Ok(())
    }

    fn insert_file_path(&mut self, fileid: i64, filepath: &Path) {
        // conn.execute("INSERT INTO file (hash) VALUES (?1)", (&me.hash,))?;
        self.conn
            .execute(
                "INSERT INTO filepath (fileid, path) VALUES (?1, ?2)",
                (fileid, filepath.to_str()),
            )
            .expect("error in insert_file_path");
    }

    fn insert_file(&mut self, filehash: FileHash, filepath: &Path) {
        let id = self
            .conn
            .prepare("INSERT INTO file (hash) VALUES (?1)")
            .unwrap()
            .insert((filehash,))
            .unwrap();
        self.insert_file_path(id, filepath);
    }

    fn get_fileid(&self, filehash: FileHash) -> Option<i64> {
        self.conn
            .prepare("SELECT EXISTS(SELECT 1 FROM file WHERE hash=?1)")
            .unwrap()
            .query_row((filehash,), |row| row.get("hash"))
            .optional()
            .expect("Error in get_fileid")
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
