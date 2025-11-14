use std::{
    fmt::{Display, Formatter, Write},
    marker::{PhantomData, PhantomPinned},
    ops::Index,
    str::FromStr,
};

use bytemuck::PodCastError;
use date::Date;
use datetime::DateTime;
use manager::TagManager;
use none::NoPayload;
use rusqlite::{
    types::{FromSql, FromSqlError, ToSqlOutput, ValueRef},
    ToSql,
};
use score::Score;
use serde_json::map::Iter;
use time::Time;

use super::{
    column::ToSqlInsertionParam,
    parser::insert,
    statement::{join::JoinExt, BuildSQL},
    SqlColumnInformation,
};
use super::{parser::ParseError, statement::SqlStatement};

pub mod date;
pub mod daterange;
pub mod datetime;
pub mod manager;
pub mod none;
pub mod optionparse;
pub mod score;
pub mod time;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    pub tag: TagId,
    pub payload: Payload,
}

impl Tag {
    pub fn new(tagid: TagId, payload: Payload) -> Self {
        Self {
            tag: tagid,
            payload,
        }
    }

    pub fn name<T: TagManager>(self, tm: &T) -> NamedTag {
        NamedTag {
            tag: tm.get_name(self.tag),
            payload: self.payload,
        }
    }
}

pub struct NamedTag {
    //PERF: we might want to use SmartString
    pub tag: String,
    pub payload: Payload,
}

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

// Not possible
// impl<T: RangedFromStr> FromStr for T {
//     type Err = T::Err;

//     fn from_str(s: &str) -> Result<Self, Self::Err> {
//         T::from_str_min(s)
//     }
// }

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Payload {
    None(NoPayload),
    Score(Score),
    Date(Date),
    Time(Time),
    DateTime(DateTime),
}

// DERIVE: could be implemented by strum::EnumDiscriminant (for example)
#[derive(Debug, PartialEq, Eq, Copy, Clone)]
pub enum PayloadType {
    None,
    Score,
    Date,
    Time,
    DateTime,
}

impl From<NoPayload> for Payload {
    fn from(value: NoPayload) -> Self {
        Payload::None(value)
    }
}
impl From<Score> for Payload {
    fn from(value: Score) -> Self {
        Payload::Score(value)
    }
}
impl From<Date> for Payload {
    fn from(value: Date) -> Self {
        Payload::Date(value)
    }
}

impl PayloadType {
    /**
     * Try to parse a string to the specified Payload.
     */
    pub fn parse(&self, text: &str) -> Result<Payload, ()> {
        match self {
            PayloadType::None => Ok(Payload::None(NoPayload::new())),
            PayloadType::Score => Ok(Payload::Score(Score::from_str(text).map_err(|_| ())?)),
            // PayloadType::Date => Ok(Payload::Date(Date::from_str_bound(text, bound)?)),
            // PayloadType::Time => Ok(Payload::Time(text.parse::<Time>()?)),
            // PayloadType::DateTime => Ok(Payload::DateTime(text.parse::<DateTime>()?)),
            _ => todo!(),
        }
    }

    pub fn tablename(&self) -> &'static str {
        match self {
            PayloadType::None => NoPayload::TABLE,
            PayloadType::Date => Date::TABLE,
            _ => todo!(),
        }
    }

    pub fn columns(&self) -> PayloadTypeColumns {
        PayloadTypeColumns(*self)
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

pub struct PayloadTypeColumns(PayloadType);

impl<'a> BuildSQL<'a> for PayloadTypeColumns {
    fn build_sql(self, inserter: &mut SqlStatement<'a>) {
        inserter.push_char('(');
        match self.0 {
            PayloadType::None => NoPayload::columns().names().join(", ").build_sql(inserter),
            PayloadType::Date => Date::columns().names().join(", ").build_sql(inserter),
            _ => todo!(),
        }
        inserter.push_char(')');
    }
}

impl Payload {
    // DERIVE: could be implemented by strum::EnumDiscriminant (for example)
    pub fn discriminant(&self) -> PayloadType {
        match self {
            Payload::None(_) => PayloadType::None,
            Payload::Score(_) => PayloadType::Score,
            Payload::Date(_) => PayloadType::Date,
            Payload::Time(_) => PayloadType::Time,
            Payload::DateTime(_) => PayloadType::DateTime,
        }
    }

    pub fn columns(&self) -> PayloadTypeColumns {
        self.discriminant().columns()
    }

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

    // pub fn build_sql<'a>(&'a self, inserter: &mut SqlStatement<'a>) {
    //     match self {
    //         Payload::None(nopayload) => NoPayload::columns().param(nopayload).sql(inserter),
    //         Payload::Date(date) => Date::columns().param(date).sql(inserter),
    //         _ => todo!(),
    //     }
    // }
}

impl<'a> BuildSQL<'a> for &'a Payload {
    fn build_sql(self, inserter: &mut SqlStatement<'a>) {
        inserter.push_char('(');
        match self {
            Payload::None(nopayload) => NoPayload::columns()
                .param(nopayload)
                .iter()
                .join(", ")
                .build_sql(inserter),
            Payload::Date(date) => Date::columns()
                .param(date)
                .iter()
                .join(", ")
                .build_sql(inserter),
            _ => todo!(),
        }
        inserter.push_char(')');
    }
}

impl FromStr for Payload {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if let Ok(payload) = NoPayload::from_str(s) {
            Ok(Payload::None(payload))
        } else if let Ok(payload) = Score::from_str(s) {
            Ok(Payload::Score(payload))
        } else if let Ok(payload) = Date::from_str(s) {
            Ok(Payload::Date(payload))
        } else {
            Err(())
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

impl From<ValueRef<'_>> for TagId {
    fn from(value: ValueRef<'_>) -> Self {
        FromSql::column_result(value).expect("Always works")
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
