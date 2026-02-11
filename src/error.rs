use subenum::subenum;

use crate::database::tag::PayloadType;

#[subenum(
    TagManagerError(derive(Copy, Clone, PartialEq, Eq)),
    CreatorManagerError(derive(Copy, Clone, PartialEq, Eq)),
    FileManagerError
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
    #[subenum(TagManagerError, CreatorManagerError)]
    DBError,
    #[error("Tagname already exists")]
    #[subenum(TagManagerError)]
    TagnameAlreadyExists,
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
    #[error("Creator name already exists")]
    #[subenum(CreatorManagerError)]
    CreatornameAlreadyExists,
    #[error("Creator name does not exist")]
    #[subenum(CreatorManagerError)]
    CreatornameInvalid,
    #[error("Creator name does not exist")]
    #[subenum(CreatorManagerError)]
    CreatorIdInvalid,
    #[error("Capture Rule invalid")]
    CaptureRuleInvalid,
    #[error("Fatal Error: Hash Collision detected. That should NEVER happen!")]
    #[subenum(TagManagerError)]
    HashCollision,
    #[error("Filepath must be UTF-8 valid")]
    FilepathInvalid,
    #[error("FileId does not exist")]
    FileIdInvalid,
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
