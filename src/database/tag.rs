use rusqlite::{
    types::{FromSql, FromSqlError, ToSqlOutput},
    ToSql,
};
use score::{Date, DateTime, Score, Time};

mod score;

pub trait FromRaw: Sized {
    type Err;
    fn from_raw(blob: &[u8]) -> Result<Self, Self::Err>;
}

pub trait ToRaw: Sized {
    fn to_raw(&self) -> Vec<u8>;
}

#[derive(Debug, Copy, Clone)]
pub enum PayloadType {
    None,
    Score,
    Date,
    Time,
    DateTime,
}

pub enum Payload {
    None,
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
     */
    pub fn parse(&self, text: Option<String>) -> Result<Payload, ()> {
        // check if text is none and payload none, otherwise return error
        if let Some(text) = text {
            match self {
                PayloadType::None => Err(()),
                PayloadType::Score => Ok(Payload::Score(text.parse::<Score>()?)),
                PayloadType::Date => Ok(Payload::Date(text.parse::<Date>()?)),
                PayloadType::Time => Ok(Payload::Time(text.parse::<Time>()?)),
                PayloadType::DateTime => Ok(Payload::DateTime(text.parse::<DateTime>()?)),
            }
        } else {
            match self {
                PayloadType::None => Ok(Payload::None),
                _ => Err(()),
            }
        }
    }

    pub fn with_raw(&self, blob: &[u8]) -> Result<Payload, ()> {
        match self {
            PayloadType::None => {
                if blob.is_empty() {
                    Ok(Payload::None)
                } else {
                    Err(())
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
    /**
     * Try to parse a string to the specified Payload.
     */
    pub fn from_str(payload_type: PayloadType, text: Option<String>) -> Result<Self, ()> {
        payload_type.parse(text)
    }

    pub fn from_blob(payload_type: PayloadType, blob: &[u8]) -> Result<Self, ()> {
        payload_type.with_raw(blob)
    }

    pub fn to_blob(&self) -> Vec<u8>{
        match self {
            Payload::None => Vec::new(),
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
        Self::Blob(value.to_blob())
    }
}

impl From<&Payload> for rusqlite::types::Value {
    fn from(value: &Payload) -> Self {
        Self::Blob(value.to_blob())
    }
}

impl From<Payload> for ToSqlOutput<'_> {
    fn from(value: Payload) -> Self {
        ToSqlOutput::Owned(value.into())
    }
}

impl From<&Payload> for ToSqlOutput<'_> {
    fn from(value: &Payload) -> Self {
        ToSqlOutput::Owned(value.into())
    }
}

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
