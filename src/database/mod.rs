mod file;
mod query;
mod tag;

// Because creating own database is a lot of work, we use surrealDB for now!

use std::{
    error::Error,
    path::{Path, PathBuf},
};

use file::{FileHash, FileId};
use tag::{Payload, PayloadType, TagId};
// use log::kv::ToValue;
use rusqlite::{Connection, OptionalExtension};

#[derive(Debug)]
pub struct Database {
    conn: Connection,
    folder: PathBuf,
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

    pub fn create_tag(&self, name: String, payload_type: PayloadType) -> TagId {
        self.conn
            .prepare("INSERT INTO tag (name, type) VALUES (?1, ?2)")
            .unwrap()
            .insert((name, payload_type))
            .expect("Error in create_tag")
            .into()
    }

    pub fn add_tag(&self, file: FileId, tag: TagId, payload: Payload) {
        self.conn
            .prepare("INSERT INTO filetag (fileid, tagid, payload) VALUES (?1, ?2, ?3)")
            .unwrap()
            .insert((file, tag, payload))
            .expect("Error in add_tag");
    }

    /**
     * Simple Dummy Query for now
     */
    pub fn query(&self, tags: Vec<TagId>) -> Vec<FileId> {
        // dynamically prepared statement
        let vars = Self::repeat_vars(tags.len());
        let sql = format!("SELECT fileid FROM filetag WHERE tagid IN ({}) GROUP BY fileid HAVING COUNT(DISTINCT tagid) = {} AND COUNT(*) = {}", vars, tags.len(), tags.len());
        self.conn
            .prepare(&sql)
            .unwrap()
            .query_map(rusqlite::params_from_iter(tags), |row| {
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
    use crate::database::tag::score::NoPayload;

    use super::*;
    use std::{fs::File, io::Write};

    #[test]
    fn database_create_tags() {
        let db = Database::dummy().expect("Error while creating DB");
        let fileid = db.insert_fileid(FileHash::from_raw(0u128));
        let tagid = db.create_tag("Tag1".to_owned(), PayloadType::None);
        db.add_tag(fileid, tagid, Payload::None(NoPayload::new()));
        //TODO: query all filed with tag of tagid
        assert_eq!(db.query(vec![tagid]), vec![fileid]);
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
}
