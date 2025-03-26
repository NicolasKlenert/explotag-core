use std::str::FromStr;

use bytemuck::PodCastError;
use date::Date;
use datetime::DateTime;
use enumset::EnumSet;
use none::NoPayload;
use rusqlite::types::Type as SqlType;
use rusqlite::{
    types::{FromSql, FromSqlError, ToSqlOutput},
    ToSql,
};
use score::Score;
use strum::EnumDiscriminants;
use time::Time;

use super::query::builder::QueryBuilderError;
use super::query::StatementCreator;
use super::SqlColumnInformation;

pub mod date;
pub mod daterange;
pub mod datetime;
pub mod manager;
pub mod none;
pub mod optionparse;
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

pub trait SqlColumn {
    fn name(&self) -> &'static str;
    fn info(&self) -> SqlColumnInformation;
}
// maybe use an enum dependent on the columns and such -> that is, column type etc it set in the enum.
// the mask would be an enum-set https://docs.rs/enumset/latest/enumset/
// param would want a specific enum for the set
pub trait ToSqlInsertionParam
where
    Self: Sized,
{
    const TABLE: &'static str;
    type Datapoint: enumset::EnumSetType + SqlColumn;

    // Must be tuple of arity N.
    // type ParamTypes: tuples::Tuple + rusqlite::Params;
    // const COLUMNS: [&'static str; N]; --> done through the enum
    // const COLUMN_TYPES: [SqlType; N]; --> done through the enum
    // fn param_types(&self) -> Self::ParamTypes;

    /**
     * Return the value of the specific datapoint.
     */
    fn param(&self, datapoint: Self::Datapoint) -> impl ToSql;

    /**
     * Parse a string to Self, returning a mask of all datapoints found/interpreted.
     */
    fn parse_default(text: &str) -> Option<(Self, EnumSet<Self::Datapoint>)>;
    fn parse_with_mask(text: &str, mask: &EnumSet<Self::Datapoint>) -> Option<Self>;

    /**
     * Returns an iterator containting the values of all datapoints in order.
     */
    fn params(&self) -> impl ExactSizeIterator<Item = impl ToSql> {
        Self::columns().map(|datapoint| self.param(datapoint))
    }

    fn columns() -> impl ExactSizeIterator<Item = Self::Datapoint> {
        EnumSet::<Self::Datapoint>::all().iter()
    }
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
     */
    pub fn parse(&self, text: &str) -> Result<Payload, QueryBuilderError> {
        match self {
            PayloadType::None => Ok(Payload::None(NoPayload::new())),
            PayloadType::Score => Ok(Payload::Score(Score::from_str(text)?)),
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

    pub fn build_sql_columns<'a>(&self, inserter: &mut StatementCreator<'a>) {
        match self {
            PayloadType::None => self.build_sql_columns_with_iter(inserter, NoPayload::columns()),
            PayloadType::Date => self.build_sql_columns_with_iter(inserter, Date::columns()),
            _ => todo!(),
        }
    }

    // TODO: this logic should be inside the SQLInsertionParam trait (there we can specifically use EnumSet)
    fn build_sql_columns_with_iter<'a, I>(
        &self,
        inserter: &mut StatementCreator<'a>,
        mut columns: I,
    ) where
        I: ExactSizeIterator<Item: SqlColumn>,
    {
        if columns.len() == 1 {
            inserter.insert_text(columns.next().unwrap().name());
        } else if columns.len() > 1 {
            inserter.insert_char('(');
            inserter.insert_text(columns.next().unwrap().name());
            for column in columns {
                inserter.insert_char(',');
                inserter.insert_text(column.name());
            }
            inserter.insert_char(')');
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

    pub fn build_sql<'a>(&self, inserter: &mut StatementCreator<'a>) {
        todo!();
        // match self {
        //     PayloadType::None => self.build_sql_with_iter(inserter, NoPayload::columns()),
        //     PayloadType::Date => self.build_sql_with_iter(inserter, Date::columns()),
        //     _ => todo!(),
        // }
    }

    fn build_sql_with_iter<'a, I>(&self, inserter: &mut StatementCreator<'a>, mut columns: I)
    where
        I: ExactSizeIterator<Item: SqlColumn>,
    {
        todo!();
        // if columns.len() == 1 {
        //     inserter.insert_text(columns.next().unwrap().name());
        // } else if columns.len() > 1 {
        //     inserter.insert_char('(');
        //     inserter.insert_text(columns.next().unwrap().name());
        //     for column in columns {
        //         inserter.insert_char(',');
        //         inserter.insert_text(column.name());
        //     }
        //     inserter.insert_char(')');
        // }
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
