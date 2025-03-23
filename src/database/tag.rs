use std::str::FromStr;

use bytemuck::PodCastError;
use date::Date;
use datetime::DateTime;
use none::NoPayload;
use rusqlite::{
    types::{FromSql, FromSqlError, ToSqlOutput},
    ToSql,
};
use score::Score;
use strum::EnumDiscriminants;
use time::Time;

use super::query::{
    builder::QueryBuilderError,
    condition::{PayloadCondition, PayloadConditionType, QueryContextBound},
    lexer::Token,
};

pub mod date;
pub mod daterange;
pub mod datetime;
pub mod manager;
pub mod none;
pub mod score;
pub mod time;

pub enum TagError {
    SizeMismatch,
    InvalidBitPattern,
    UnknownError,
}

pub trait FromRaw: Sized + bytemuck::AnyBitPattern {
    fn validate(&self) -> bool;
    fn from_raw(blob: &[u8]) -> Result<Self, TagError> {
        let o = *bytemuck::try_from_bytes::<Self>(blob).map_err(|err| match err {
            PodCastError::SizeMismatch => TagError::SizeMismatch,
            _ => TagError::UnknownError,
        })?;
        if o.validate() {
            Ok(o)
        } else {
            Err(TagError::InvalidBitPattern)
        }
    }
}

pub trait ToRaw: Sized + bytemuck::NoUninit {
    fn to_raw(&self) -> &[u8] {
        bytemuck::bytes_of(self)
    }
}

pub trait RangedFromStr: Sized {
    fn from_str_min(s: &str) -> Result<Self, QueryBuilderError>;
    fn from_str_max(s: &str) -> Result<Self, QueryBuilderError>;

    fn from_str_bound(s: &str, bound: QueryContextBound) -> Result<Self, QueryBuilderError> {
        match bound {
            QueryContextBound::Min => Self::from_str_min(s),
            QueryContextBound::Max => Self::from_str_max(s),
            _ => unreachable!(),
        }
    }
}

pub trait ToSqlInsertionParam {
    const ARITY: usize;
    // Must be tuples of arity Self::ARITY.
    type ParamTypes: tuples::Tuple + rusqlite::Params;
    type ColumnNames: tuples::TupleSame<&'static str>;
    type ColumnTypes: tuples::TupleSame<rusqlite::types::Type>;

    fn params(&self) -> Self::ParamTypes;
    fn tablename() -> &'static str;
    fn column_names() -> Self::ColumnNames;
    fn column_types() -> Self::ColumnTypes;
}

// Not possible
// impl<T: RangedFromStr> FromStr for T {
//     type Err = T::Err;

//     fn from_str(s: &str) -> Result<Self, Self::Err> {
//         T::from_str_min(s)
//     }
// }

#[derive(Debug, EnumDiscriminants, PartialEq, Eq)]
#[strum_discriminants(name(PayloadType))]
pub enum Payload {
    None(NoPayload),
    Score(Score),
    Date(Date),
    Time(Time),
    DateTime(DateTime),
}

impl PayloadType {
    /**
     * Try to parse a string to the specified Payload.
     *
     * TODO: Replace the empty error with an error type which makes sense
     *
     * ALSO: instead of only parsing, we also get some QueryContext
     */
    pub fn parse(
        &self,
        text: &str,
        bound: QueryContextBound,
    ) -> Result<Payload, QueryBuilderError> {
        match self {
            PayloadType::None => Ok(Payload::None(NoPayload::new())),
            PayloadType::Score => Ok(Payload::Score(Score::from_str(text)?)),
            // PayloadType::Date => Ok(Payload::Date(Date::from_str_bound(text, bound)?)),
            // PayloadType::Time => Ok(Payload::Time(text.parse::<Time>()?)),
            // PayloadType::DateTime => Ok(Payload::DateTime(text.parse::<DateTime>()?)),
            _ => todo!(),
        }
    }

    pub fn parse_token(
        &self,
        token: Token,
        bound: QueryContextBound,
    ) -> Result<Payload, QueryBuilderError> {
        todo!()
        // match self {
        //     PayloadType::None => Err(QueryBuilderError::InvalidPayload),
        //     PayloadType::Score => {
        //         if let Token::Float(number) = token {
        //             Ok(Payload::Score(Score::with_rating(number)))
        //         } else {
        //             Err(QueryBuilderError::InvalidPayload)
        //         }
        //     }
        //     PayloadType::Date => {
        //         if let Token::Date(s) = token {
        //             Ok(Payload::Date(Date::from_str_bound(s, bound)?))
        //         } else {
        //             Err(QueryBuilderError::InvalidPayload)
        //         }
        //     }
        //     PayloadType::Time => todo!(),
        //     PayloadType::DateTime => todo!(),
        // }
    }

    /**
     * Does it act range-like like date? Yes if we need a from_str_bound method, No if a from_str is enough.
     */
    pub fn range_like(&self) -> bool {
        match self {
            PayloadType::Score => true,
            _ => false,
        }
    }

    // TODO: we might not need the extra question about blob.is_empty
    pub fn with_raw(&self, blob: &[u8]) -> Result<Payload, TagError> {
        match self {
            PayloadType::None => {
                if blob.is_empty() {
                    Ok(Payload::None(NoPayload::new()))
                } else {
                    Err(TagError::SizeMismatch)
                }
            }
            PayloadType::Score => Ok(Payload::Score(Score::from_raw(blob)?)),
            PayloadType::Date => Ok(Payload::Date(Date::from_raw(blob)?)),
            PayloadType::Time => Ok(Payload::Time(Time::from_raw(blob)?)),
            PayloadType::DateTime => Ok(Payload::DateTime(DateTime::from_raw(blob)?)),
        }
    }
}

impl Payload {
    pub fn from_blob(payload_type: PayloadType, blob: &[u8]) -> Result<Self, TagError> {
        payload_type.with_raw(blob)
    }

    pub fn to_blob(&self) -> &[u8] {
        match self {
            Payload::None(none) => none.to_raw(),
            Payload::Score(score) => score.to_raw(),
            Payload::Date(date) => date.to_raw(),
            Payload::Time(time) => time.to_raw(),
            Payload::DateTime(datetime) => datetime.to_raw(),
        }
    }
}

impl ToSql for Payload {
    fn to_sql(&self) -> rusqlite::Result<rusqlite::types::ToSqlOutput<'_>> {
        Ok(ToSqlOutput::from(self))
    }
}

impl From<Payload> for rusqlite::types::Value {
    fn from(value: Payload) -> Self {
        Self::Blob(value.to_blob().to_vec())
    }
}

impl<'a> From<&'a Payload> for rusqlite::types::ValueRef<'a> {
    fn from(value: &'a Payload) -> Self {
        Self::Blob(value.to_blob())
    }
}

// impl From<Payload> for ToSqlOutput<'_> {
//     fn from(value: Payload) -> Self {
//         ToSqlOutput::Owned(value.into())
//     }
// }

// impl<'a> From<&'a Payload> for ToSqlOutput<'a> {
//     fn from(value: &'a Payload) -> Self {
//         ToSqlOutput::Borrowed(value.into())
//     }
// }

impl TryFrom<u8> for PayloadType {
    type Error = ();

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            x if x == PayloadType::None as u8 => Ok(PayloadType::None),
            x if x == PayloadType::Score as u8 => Ok(PayloadType::Score),
            x if x == PayloadType::Date as u8 => Ok(PayloadType::Date),
            x if x == PayloadType::Time as u8 => Ok(PayloadType::Time),
            x if x == PayloadType::DateTime as u8 => Ok(PayloadType::DateTime),
            _ => Err(()),
        }
    }
}

impl FromSql for PayloadType {
    fn column_result(value: rusqlite::types::ValueRef<'_>) -> rusqlite::types::FromSqlResult<Self> {
        let value = u8::column_result(value)?;
        PayloadType::try_from(value).map_err(|_| FromSqlError::OutOfRange(value as i64))
    }
}

impl From<PayloadType> for rusqlite::types::Value {
    fn from(value: PayloadType) -> Self {
        Self::Integer(value as i64)
    }
}

impl From<&PayloadType> for rusqlite::types::Value {
    fn from(value: &PayloadType) -> Self {
        Self::Integer(*value as i64)
    }
}

impl From<PayloadType> for ToSqlOutput<'_> {
    fn from(value: PayloadType) -> Self {
        ToSqlOutput::Owned(value.into())
    }
}

impl From<&PayloadType> for ToSqlOutput<'_> {
    fn from(value: &PayloadType) -> Self {
        ToSqlOutput::Owned(value.into())
    }
}

impl ToSql for PayloadType {
    fn to_sql(&self) -> rusqlite::Result<rusqlite::types::ToSqlOutput<'_>> {
        Ok(ToSqlOutput::from(self))
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct TagId {
    id: i64,
}

impl From<i64> for TagId {
    fn from(value: i64) -> Self {
        TagId { id: value }
    }
}

impl FromSql for TagId {
    fn column_result(value: rusqlite::types::ValueRef<'_>) -> rusqlite::types::FromSqlResult<Self> {
        let id = i64::column_result(value)?;
        Ok(TagId { id })
    }
}

impl From<TagId> for rusqlite::types::Value {
    fn from(value: TagId) -> Self {
        Self::Integer(value.id)
    }
}

impl From<&TagId> for rusqlite::types::Value {
    fn from(value: &TagId) -> Self {
        Self::Integer(value.id)
    }
}

impl From<TagId> for ToSqlOutput<'_> {
    fn from(value: TagId) -> Self {
        ToSqlOutput::Owned(value.into())
    }
}

impl From<&TagId> for ToSqlOutput<'_> {
    fn from(value: &TagId) -> Self {
        ToSqlOutput::Owned(value.into())
    }
}

impl ToSql for TagId {
    fn to_sql(&self) -> rusqlite::Result<rusqlite::types::ToSqlOutput<'_>> {
        Ok(ToSqlOutput::from(self))
    }
}
