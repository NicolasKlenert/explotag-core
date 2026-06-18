use std::fmt::Display;

use subenum::subenum;

use crate::database::tag::PayloadType;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DBError {
    // currently we just use the display method of the error
    text: String,
}

impl DBError {
    pub fn from_string(text: String) -> Self {
        Self { text }
    }
}

impl Display for DBError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

impl core::error::Error for DBError {}

impl From<rusqlite::Error> for DBError {
    fn from(value: rusqlite::Error) -> Self {
        DBError {
            text: format!("{}", value),
        }
    }
}

// TagManagerError(derive(Copy, Clone, PartialEq, Eq))
#[subenum(
    TagManagerError(derive(Clone, PartialEq, Eq)),
    FileManagerError,
    PoolError
)]
#[derive(Debug, thiserror::Error)]
pub enum DataError {
    #[error("IO error occured")]
    #[subenum(FileManagerError)]
    IOError(std::io::Error),
    #[error("File content is invalid")]
    #[subenum(FileManagerError)]
    FileContentError,
    #[error("Database error occured")]
    #[subenum(TagManagerError, PoolError)]
    DBError(DBError),
    #[error("Tag {0} already exists")]
    #[subenum(TagManagerError)]
    TagAlreadyExists(String),
    #[error("Tagname was not fully specified, multiple tags found")]
    #[subenum(TagManagerError)]
    TagnameNotFullySpecified,
    #[error("Tagname does not exist")]
    #[subenum(TagManagerError)]
    TagnameInvalid,
    #[error("TagId does not exist")]
    #[subenum(TagManagerError)]
    TagIdInvalid,
    #[error("Payload invalid for the given payload kind")]
    #[subenum(TagManagerError)]
    PayloadInvalid,
    #[error("Payload kind must be {expected} and not {given}")]
    #[subenum(TagManagerError)]
    IncongruentPayloadKind {
        given: PayloadType,
        expected: PayloadType,
    },
    #[error("Capture Rule invalid")]
    CaptureRuleInvalid,
    #[error("Fatal Error: Hash Collision detected. That should NEVER happen!")]
    #[subenum(TagManagerError)]
    HashCollision,
    #[error("Filepath must be UTF-8 valid")]
    FilepathInvalid,
    #[error("FileId does not exist")]
    FileIdInvalid,
    #[error("Pool Timeout")]
    #[subenum(PoolError)]
    PoolTimeout,
    #[error("Pool Closed")]
    #[subenum(PoolError)]
    PoolClosed,
    #[error("`post_create` hook failed: {0}")]
    #[subenum(PoolError)]
    PoolPostCreateHook(String),
    #[error("Database thread panicked")]
    #[subenum(PoolError)]
    DBThreadPanic,
}

impl From<DBError> for TagManagerError {
    fn from(value: DBError) -> Self {
        TagManagerError::DBError(value)
    }
}
impl From<DBError> for DataError {
    fn from(value: DBError) -> Self {
        DataError::DBError(value)
    }
}

impl From<rusqlite::Error> for TagManagerError {
    fn from(value: rusqlite::Error) -> Self {
        TagManagerError::DBError(value.into())
    }
}

impl From<rusqlite::Error> for DataError {
    fn from(value: rusqlite::Error) -> Self {
        DataError::DBError(value.into())
    }
}

/**
 * Some errors might be skippable or ignorable in most cases. This extension trait acts as a helper function to reduce boilerplate.
 */
pub trait OptionalExtension<T, E> {
    fn optional(self) -> Result<Option<T>, E>;
}

impl<T> OptionalExtension<T, FileManagerError> for Result<T, FileManagerError> {
    fn optional(self) -> Result<Option<T>, FileManagerError> {
        match self {
            Ok(value) => Ok(Some(value)),
            Err(FileManagerError::FileContentError) => Ok(None),
            Err(e) => Err(e),
        }
    }
}
