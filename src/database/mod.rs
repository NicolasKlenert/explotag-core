mod file;
mod tag;

// Because creating own database is a lot of work, we use surrealDB for now!

use std::{
    error::Error,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

use base64::{prelude::BASE64_URL_SAFE_NO_PAD, Engine};
// use log::kv::ToValue;
use rusqlite::{
    types::{FromSql, ToSqlOutput},
    Connection, OptionalExtension, ToSql,
};
use xxhash_rust::xxh3::Xxh3;
// use xxhash_rust::xxh3::Xxh3;

#[derive(Debug)]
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
        let mut file = File::open(path)?;
        FileHash::from_reader(&mut file)
    }

    pub fn from_reader<R: std::io::Read>(reader: &mut R) -> std::io::Result<Self> {
        // PERF: it might be stupid to put the buffer in here
        let mut hasher = Xxh3::new();
        let mut buffer = [0u8; 1024 * 16];
        let mut n: usize = 1;
        hasher.reset();
        while n > 0 {
            n = reader.read(&mut buffer)?;
            hasher.update(&buffer[..n]);
        }
        Ok(FileHash {
            hash: hasher.digest128(),
        })
    }

    pub fn from_raw(val: u128) -> Self {
        FileHash { hash: val }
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

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct FileId {
    id: i64,
}

impl FileId {
    pub fn display(&self) -> String {
        BASE64_URL_SAFE_NO_PAD.encode(self.id.to_le_bytes())
    }
}

impl FromSql for FileId {
    fn column_result(value: rusqlite::types::ValueRef<'_>) -> rusqlite::types::FromSqlResult<Self> {
        let id = i64::column_result(value)?;
        Ok(FileId { id })
    }
}

impl From<FileId> for rusqlite::types::Value {
    fn from(value: FileId) -> Self {
        Self::Integer(value.id)
    }
}

impl From<&FileId> for rusqlite::types::Value {
    fn from(value: &FileId) -> Self {
        Self::Integer(value.id)
    }
}

// impl From<&FileId> for rusqlite::types::ValueRef<'_> {
//     fn from(value: &FileId) -> Self {
//         Self::Blob(&value.hash.to_be_bytes().to_vec())
//     }
// }

impl From<FileId> for ToSqlOutput<'_> {
    fn from(value: FileId) -> Self {
        ToSqlOutput::Owned(value.into())
    }
}

impl From<&FileId> for ToSqlOutput<'_> {
    fn from(value: &FileId) -> Self {
        ToSqlOutput::Owned(value.into())
    }
}

impl ToSql for FileId {
    fn to_sql(&self) -> rusqlite::Result<rusqlite::types::ToSqlOutput<'_>> {
        Ok(ToSqlOutput::from(self))
    }
}

fn same_content(a: &Path, b: &Path) -> std::io::Result<bool> {
    // TODO/PERF: check metadata and check if both files have the same size
    let mut file1 = File::open(a)?;
    let mut file2 = File::open(b)?;
    let mut buf1 = [0u8; 1024 * 16];
    let mut buf2 = [0u8; 1024 * 16];

    loop {
        let n1 = file1.read(&mut buf1)?;
        let n2 = file2.read(&mut buf2)?;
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

#[cfg(unix)]
pub fn device_num<P: AsRef<Path>>(path: P) -> std::io::Result<u64> {
    use std::os::unix::fs::MetadataExt;

    path.as_ref().metadata().map(|md| md.dev())
}

#[cfg(windows)]
pub fn device_num<P: AsRef<Path>>(path: P) -> std::io::Result<u64> {
    use winapi_util::{file, Handle};

    let h = Handle::from_path_any(path)?;
    file::information(h).map(|info| info.volume_serial_number())
}

// this only works for already existing files!
// use an option with paths!
fn same_filesystem<P: AsRef<Path>>(path1: P, path2: P) -> std::io::Result<bool> {
    let num1 = device_num(path1)?;
    let num2 = device_num(path2)?;
    Ok(num1 == num2)
}

pub struct DBFile {
    id: i32,
    hash: FileHash,
}

pub struct DBFilePath {
    fileid: i32,
    path: PathBuf,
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
            if !same_content(path, &self.path_from_id(fileid))? {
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

    pub fn create_tag(&self, name: String, payload_type: u8) {}

    fn get_fileid(&self, filehash: FileHash) -> Option<FileId> {
        // debug
        // println!(
        //     "{:?}",
        //     self.conn
        //         .prepare("SELECT EXISTS(SELECT 1 FROM file WHERE hash=?1)")
        //         .unwrap()
        //         .query_row((filehash,), |row| )
        // );

        self.conn
            .prepare("SELECT id FROM file WHERE hash=?1")
            .unwrap()
            .query_row((filehash,), |row| row.get("id"))
            .optional()
            .expect("Error in get_fileid")
    }

    /** Create a new file entry. */
    fn insert_fileid(&self, filehash: FileHash) -> FileId {
        FileId {
            id: self
                .conn
                .prepare("INSERT INTO file (hash) VALUES (?1)")
                .unwrap()
                .insert((filehash,))
                .expect("Error in insert_fileid"),
        }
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

        // the relationship between files and tags
        conn.execute(
            "CREATE TABLE IF NOT EXISTS filetag (
                fileid      INTEGER NOT NULL,
                tagid       INTEGER NOT NULL,
                payload     BLOB,
                FOREIGN KEY (fileid) REFERENCES file (id),
                FOREIGN KEY (tagid) REFERENCES tag (id),
                UNIQUE(fileid, tagid)
            )",
            (),
        )?;

        Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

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
}
