use rusqlite::{
    ToSql,
    types::{FromSql, ToSqlOutput, Value, ValueRef},
};

use crate::{bind::Bind, bind::Binder, database::statement::SqlStatement};

// TODO: As all Ids behave the same we may want to use a macro for their implementation
#[derive(
    Debug, Copy, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, explotag_macros::Bind,
)]
pub struct TagId {
    id: i64,
}

impl TagId {
    pub fn new(value: i64) -> Self {
        Self { id: value }
    }

    pub fn value(&self) -> i64 {
        self.id
    }

    pub fn as_hex(&self) -> String {
        format!("{:x}", self.id)
    }
}

impl From<i64> for TagId {
    fn from(value: i64) -> Self {
        TagId { id: value }
    }
}

impl From<TagId> for i64 {
    fn from(value: TagId) -> Self {
        value.id
    }
}

impl<'a> Bind<SqlStatement<'a>> for &'a TagId {
    fn bind(self, binder: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        self.id.bind(binder)
    }
}

impl FromSql for TagId {
    fn column_result(value: rusqlite::types::ValueRef<'_>) -> rusqlite::types::FromSqlResult<Self> {
        let id = i64::column_result(value)?;
        Ok(TagId { id })
    }
}

impl From<ValueRef<'_>> for TagId {
    fn from(value: ValueRef<'_>) -> Self {
        FromSql::column_result(value).expect("Always works")
    }
}

// impl From<TagId> for Value {
//     fn from(value: TagId) -> Self {
//         Self::Integer(value.id)
//     }
// }

// impl From<&TagId> for Value {
//     fn from(value: &TagId) -> Self {
//         Self::Integer(value.id)
//     }
// }

// impl From<TagId> for ToSqlOutput<'_> {
//     fn from(value: TagId) -> Self {
//         ToSqlOutput::Owned(value.into())
//     }
// }

// impl From<&TagId> for ToSqlOutput<'_> {
//     fn from(value: &TagId) -> Self {
//         ToSqlOutput::Owned(value.into())
//     }
// }

impl ToSql for TagId {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(ToSqlOutput::Owned(Value::Integer(self.id)))
        // Ok(ToSqlOutput::from(self))
    }
}

impl From<&TagId> for rusqlite::types::ValueRef<'_> {
    fn from(value: &TagId) -> Self {
        Self::Integer(value.id)
    }
}

#[derive(Debug, Copy, Clone)]
pub enum InsertOutcome<T> {
    Inserted(T),
    Duplicate(T),
}

impl<T> InsertOutcome<T> {
    pub fn as_value(self) -> T {
        match self {
            InsertOutcome::Inserted(val) => val,
            InsertOutcome::Duplicate(val) => val,
        }
    }

    pub fn value(&self) -> &T {
        match self {
            InsertOutcome::Inserted(val) => val,
            InsertOutcome::Duplicate(val) => val,
        }
    }
}

#[derive(
    Debug, Copy, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, explotag_macros::Bind,
)]
pub struct FileId {
    id: i64,
}

impl FileId {
    pub fn new(value: i64) -> Self {
        Self { id: value }
    }

    pub fn value(&self) -> i64 {
        self.id
    }

    pub fn as_hex(&self) -> String {
        format!("{:x}", self.id)
    }
}

impl From<i64> for FileId {
    fn from(value: i64) -> Self {
        FileId { id: value }
    }
}

impl From<FileId> for i64 {
    fn from(value: FileId) -> Self {
        value.id
    }
}

impl<'a> Bind<SqlStatement<'a>> for &'a FileId {
    fn bind(self, binder: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        self.id.bind(binder)
    }
}

impl FromSql for FileId {
    fn column_result(value: rusqlite::types::ValueRef<'_>) -> rusqlite::types::FromSqlResult<Self> {
        let id = i64::column_result(value)?;
        Ok(FileId { id })
    }
}

impl From<ValueRef<'_>> for FileId {
    fn from(value: ValueRef<'_>) -> Self {
        FromSql::column_result(value).expect("Always works")
    }
}

impl ToSql for FileId {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(ToSqlOutput::Owned(Value::Integer(self.id)))
    }
}

impl From<&FileId> for rusqlite::types::ValueRef<'_> {
    fn from(value: &FileId) -> Self {
        Self::Integer(value.id)
    }
}

#[derive(
    Debug, Copy, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, explotag_macros::Bind,
)]
pub struct FolderId {
    id: i64,
}

impl FolderId {
    pub fn new(value: i64) -> Self {
        Self { id: value }
    }

    pub fn value(&self) -> i64 {
        self.id
    }

    pub fn as_hex(&self) -> String {
        format!("{:x}", self.id)
    }
}

impl From<i64> for FolderId {
    fn from(value: i64) -> Self {
        FolderId { id: value }
    }
}

impl From<FolderId> for i64 {
    fn from(value: FolderId) -> Self {
        value.id
    }
}

impl<'a> Bind<SqlStatement<'a>> for &'a FolderId {
    fn bind(self, binder: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        self.id.bind(binder)
    }
}

impl FromSql for FolderId {
    fn column_result(value: rusqlite::types::ValueRef<'_>) -> rusqlite::types::FromSqlResult<Self> {
        let id = i64::column_result(value)?;
        Ok(FolderId { id })
    }
}

impl From<ValueRef<'_>> for FolderId {
    fn from(value: ValueRef<'_>) -> Self {
        FromSql::column_result(value).expect("Always works")
    }
}

impl ToSql for FolderId {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(ToSqlOutput::Owned(Value::Integer(self.id)))
    }
}

impl From<&FolderId> for rusqlite::types::ValueRef<'_> {
    fn from(value: &FolderId) -> Self {
        Self::Integer(value.id)
    }
}
