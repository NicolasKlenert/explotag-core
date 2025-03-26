use std::{fs::File, io::Read, path::Path};

use base64::{prelude::BASE64_URL_SAFE_NO_PAD, Engine};
use rusqlite::{
    types::{FromSql, ToSqlOutput},
    ToSql,
};
use xxhash_rust::xxh3::Xxh3;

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

    pub fn from_str(text: &str) -> Self {
        let mut hasher = Xxh3::new();
        hasher.update(text.as_bytes());
        FileHash {
            hash: hasher.digest128(),
        }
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
