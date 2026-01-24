use std::{
    fmt::{Display, write},
    fs::File,
    io::Read,
    path::Path,
    str::{FromStr, from_utf8},
};

use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use rusqlite::{
    ToSql,
    types::{FromSql, ToSqlOutput},
};
use xxhash_rust::xxh3::Xxh3;

// pub enum FileKind {
//     Unknown,

// }

#[derive(Debug, Copy, Clone)]
pub struct FileModified {
    // seconds since unix_epoch
    duration: u64,
}

impl FileModified {
    pub fn from_metadata(data: &std::fs::Metadata) -> Self {
        let seconds = data
            .modified()
            .expect("no modified timestamp")
            .duration_since(std::time::UNIX_EPOCH)
            .expect("unix epoch is always in the past")
            .as_secs();
        Self { duration: seconds }
    }

    pub fn from_file(file: &File) -> Self {
        Self::from_metadata(&file.metadata().expect("no metadata present"))
    }

    pub fn from_path(path: &Path) -> std::io::Result<Self> {
        Ok(Self::from_metadata(&std::fs::metadata(path)?))
    }

    pub fn from_unix_seconds(seconds: u64) -> Self {
        Self { duration: seconds }
    }
}

impl ToSql for FileModified {
    fn to_sql(&self) -> rusqlite::Result<rusqlite::types::ToSqlOutput<'_>> {
        self.duration.to_sql()
    }
}

#[derive(Debug, Copy, Clone)]
pub struct FileHash {
    hash: [u8; 16],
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
            hash: hasher.digest128().to_be_bytes(),
        })
    }

    pub fn from_value(val: u128) -> Self {
        FileHash {
            hash: val.to_be_bytes(),
        }
    }

    pub fn from_raw(bytes: &[u8]) -> Self {
        let mut hasher = Xxh3::new();
        hasher.update(bytes);
        FileHash {
            hash: hasher.digest128().to_be_bytes(),
        }
    }
}

impl Display for FileHash {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // as we know that we have 16 real bytes, the encoding takes up 22 bytes
        let mut buffer = [0; 22];
        BASE64_URL_SAFE_NO_PAD.encode_slice(self.hash, &mut buffer);
        // unwrap is save as encoding is always valid utf8
        f.write_str(from_utf8(&buffer).unwrap())
    }
}

impl FromStr for FileHash {
    // Two errors possible (decode error and buffer too small), but we do not care
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut buffer = [0; 16];
        // we cap the encoding at 22 bytes, which are at most 17 real bytes.
        BASE64_URL_SAFE_NO_PAD
            .decode_slice(&s.as_bytes()[..22], &mut buffer)
            .map_err(|_| ())?;
        Ok(FileHash { hash: buffer })
    }
}

impl FromSql for FileHash {
    fn column_result(value: rusqlite::types::ValueRef<'_>) -> rusqlite::types::FromSqlResult<Self> {
        Ok(FileHash {
            hash: <[u8; 16]>::column_result(value)?,
        })
    }
}

impl ToSql for FileHash {
    fn to_sql(&self) -> rusqlite::Result<rusqlite::types::ToSqlOutput<'_>> {
        self.hash.to_sql()
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FileId {
    id: i64,
}

impl FileId {
    pub fn display(&self) -> String {
        BASE64_URL_SAFE_NO_PAD.encode(self.id.to_le_bytes())
    }
}

impl From<i64> for FileId {
    fn from(value: i64) -> Self {
        FileId { id: value }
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

pub fn same_content(a: &Path, b: &Path) -> std::io::Result<bool> {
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
