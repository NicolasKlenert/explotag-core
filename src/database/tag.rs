use std::{
    fmt::{Display, Formatter},
    str::FromStr,
};

use bytemuck::PodCastError;
use date::Date;
use datetime::DateTime;
use none::NoPayload;
use rusqlite::{
    ToSql,
    types::{FromSql, FromSqlError, ToSqlOutput, ValueRef},
};
use score::Score;
use time::Time;

use crate::{
    bind::{Bind, Binder},
    database::{
        column::{Names, SqlColumnInformation},
        tag::{integer::Integer, stringcontainer::StringContainer},
    },
};

use super::statement::SqlStatement;
use super::{
    column::ToSqlInsertionParam,
    statement::{BuildSQL, join::JoinExt},
};

// pub mod component;
pub mod date;
pub mod daterange;
pub mod datetime;
pub mod integer;
pub mod manager;
pub mod none;
pub mod optionparse;
pub mod score;
pub mod stringcontainer;
pub mod time;

#[derive(Debug, Clone, PartialEq)]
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

    // pub fn name<T: TagManager>(self, tm: &T) -> NamedTag {
    //     NamedTag {
    //         tag: tm.get_name(self.tag),
    //         payload: self.payload,
    //     }
    // }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct NamedTag {
    //PERF: we might want to use SmartString
    pub tagname: String,
    pub payload: Payload,
}

impl NamedTag {
    pub fn new(tagname: String, payload: Payload) -> Self {
        Self { tagname, payload }
    }

    pub fn empty() -> Self {
        Self {
            tagname: String::new(),
            payload: Payload::None(NoPayload::new()),
        }
    }
}

impl Display for NamedTag {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        if self.payload.discriminant() == PayloadType::None {
            write!(f, "{}", self.tagname)
        } else {
            write!(f, "{} = {}", self.tagname, self.payload)
        }
    }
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

// PROBLEM: Payload might need some Strings instead of IDs. String must then be converted to IDs.
// PERFORMANCE: For ease of use, we should act on Strings the whole time UNTIL we need to parse it in DB.
// PERFORMANCE: This might be a tad slow but the ergonomics are so much better?! -> DB needs to act differently depending on payload...

/// Payload enum with all possible payloads of a tag.
///
/// Eq Trait is not implemented, as some payload may have f64.
/// As NaN == NaN is false, Equality does not hold true.
/// As NaN is usally not used as payload, we can use a wrapper disallowing NaN. See ordered_float crate.
#[derive(Debug, PartialEq, Clone, serde::Serialize, serde::Deserialize)]
pub enum Payload {
    None(NoPayload),
    Integer(Integer),
    Score(Score),
    String(StringContainer),
    Date(Date),
    Time(Time),
    DateTime(DateTime),
}

impl Display for Payload {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Payload::None(_) => Ok(()),
            Payload::Integer(val) => write!(f, "{}", val),
            Payload::Score(val) => write!(f, "{}", val),
            Payload::String(val) => write!(f, "{}", val),
            Payload::Date(val) => write!(f, "{}", val),
            Payload::Time(val) => write!(f, "{}", val),
            Payload::DateTime(val) => write!(f, "{}", val),
        }
    }
}

// DERIVE: could be implemented by strum::EnumDiscriminant (for example)
#[derive(Debug, PartialEq, Eq, Copy, Clone)]
pub enum PayloadType {
    None,
    Integer,
    Score,
    String,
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

impl FromStr for PayloadType {
    // Only one error exists: NoCorrectPayloadType
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "" | "none" => PayloadType::None,
            "integer" => PayloadType::Integer,
            "score" => PayloadType::Score,
            "string" => PayloadType::String,
            "date" => PayloadType::Date,
            "time" => PayloadType::Time,
            "datetime" => PayloadType::DateTime,
            _ => return Err(()),
        })
    }
}

impl Display for PayloadType {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            PayloadType::None => "none",
            PayloadType::Integer => "integer",
            PayloadType::Score => "score",
            PayloadType::String => "string",
            PayloadType::Date => "date",
            PayloadType::Time => "time",
            PayloadType::DateTime => "datetime",
        })
    }
}

impl PayloadType {
    pub fn as_str(&self) -> &'static str {
        match self {
            PayloadType::None => "none",
            PayloadType::Integer => "integer",
            PayloadType::Score => "score",
            PayloadType::String => "string",
            PayloadType::Date => "date",
            PayloadType::Time => "time",
            PayloadType::DateTime => "datetime",
        }
    }

    /**
     * Try to parse a string to the specified payload
     */
    pub fn parse(&self, text: &str) -> Result<Payload, ()> {
        match self {
            PayloadType::None => Ok(Payload::None(NoPayload::new())),
            PayloadType::Integer => Ok(Payload::Integer(text.parse().map_err(|_| ())?)),
            PayloadType::Score => Ok(Payload::Score(text.parse().map_err(|_| ())?)),
            PayloadType::String => Ok(Payload::String(text.parse().expect("no error possible"))),
            PayloadType::Date => Ok(Payload::Date(text.parse().map_err(|_| ())?)),
            // PayloadType::Time => Ok(Payload::Time(text.parse::<Time>()?)),
            // PayloadType::DateTime => Ok(Payload::DateTime(text.parse::<DateTime>()?)),
            //--> it would be nice if parsing would not only differentiate between types but would also have
            // data which tag we are looking at (tagid as parameter) --> if we want to allow generic string enums...
            _ => todo!(),
        }
    }

    pub fn tablename(&self) -> &'static str {
        match self {
            PayloadType::None => NoPayload::TABLE,
            PayloadType::Integer => Integer::TABLE,
            PayloadType::Score => Score::TABLE,
            PayloadType::String => StringContainer::TABLE,
            PayloadType::Date => Date::TABLE,
            _ => todo!(),
        }
    }

    pub fn permissive_comparison(&self) -> bool {
        match self {
            PayloadType::None => NoPayload::PERMISSIVE_COMPARISON,
            PayloadType::Integer => Integer::PERMISSIVE_COMPARISON,
            PayloadType::Score => Score::PERMISSIVE_COMPARISON,
            PayloadType::String => StringContainer::PERMISSIVE_COMPARISON,
            PayloadType::Date => Date::PERMISSIVE_COMPARISON,
            _ => todo!(),
        }
    }

    pub fn infos(&self) -> &[SqlColumnInformation] {
        match self {
            PayloadType::None => NoPayload::infos(),
            PayloadType::Integer => Integer::infos(),
            PayloadType::Score => Score::infos(),
            PayloadType::String => StringContainer::infos(),
            PayloadType::Date => Date::infos(),
            PayloadType::Time => Time::infos(),
            PayloadType::DateTime => DateTime::infos(),
        }
    }

    pub fn columns(&self) -> Names {
        match self {
            PayloadType::None => NoPayload::names(),
            PayloadType::Integer => Integer::names(),
            PayloadType::Score => Score::names(),
            PayloadType::String => StringContainer::names(),
            PayloadType::Date => Date::names(),
            PayloadType::Time => Time::names(),
            PayloadType::DateTime => DateTime::names(),
        }
    }

    // TODO: we might not need the extra question about blob.is_empty
    #[deprecated]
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
            _ => todo!(),
        }
    }
}

// pub struct PayloadTypeColumns(PayloadType);

// impl<'a> BuildSQL<'a> for PayloadTypeColumns {
//     fn build_sql(self, inserter: &mut SqlStatement<'a>) {
//         inserter.push_char('(');
//         match self.0 {
//             PayloadType::None => NoPayload::names().join(", ").build_sql(inserter),
//             PayloadType::Date => Date::names().join(", ").build_sql(inserter),
//             _ => todo!(),
//         }
//         inserter.push_char(')');
//     }
// }

impl Payload {
    // DERIVE: could be implemented by strum::EnumDiscriminant (for example)
    pub fn discriminant(&self) -> PayloadType {
        match self {
            Payload::None(_) => PayloadType::None,
            Payload::Integer(_) => PayloadType::Integer,
            Payload::Score(_) => PayloadType::Score,
            Payload::String(_) => PayloadType::String,
            Payload::Date(_) => PayloadType::Date,
            Payload::Time(_) => PayloadType::Time,
            Payload::DateTime(_) => PayloadType::DateTime,
        }
    }

    pub fn tablename(&self) -> &'static str {
        self.discriminant().tablename()
    }

    pub fn is_empty(&self) -> bool {
        self.discriminant() == PayloadType::None
    }

    pub fn columns(&self) -> Names {
        self.discriminant().columns()
    }

    fn permissive_comparison(&self) -> bool {
        self.discriminant().permissive_comparison()
    }

    // TODO: implement Bind<SqlStatement> for Payload!

    //     fn infos(&self) -> impl ExactSizeIterator<Item = SqlColumnInformation>;
    //     fn names(&self) -> impl Display;
    //     fn params(&self) -> impl ExactSizeIterator<Item = ToSqlOutput>;
    //     // fn create(??) -> Option<Self> (Convert from ValueRef or so (SQL Row) to this data type)

    #[deprecated]
    pub fn from_blob(payload_type: PayloadType, blob: &[u8]) -> Result<Self, TagError> {
        payload_type.with_raw(blob)
    }

    // pub fn build_sql<'a>(&'a self, inserter: &mut SqlStatement<'a>) {
    //     match self {
    //         Payload::None(nopayload) => NoPayload::columns().param(nopayload).sql(inserter),
    //         Payload::Date(date) => Date::columns().param(date).sql(inserter),
    //         _ => todo!(),
    //     }
    // }
}

impl<B: Binder> Bind<B> for Payload
where
    Integer: Bind<B>,
    Score: Bind<B>,
    StringContainer: Bind<B>,
    Date: Bind<B>,
    Time: Bind<B>,
    DateTime: Bind<B>,
{
    fn bind(self, binder: &mut B)
    where
        Self: Sized,
    {
        match self {
            Payload::None(_) => { /* no op */ }
            Payload::Integer(integer) => integer.bind(binder),
            Payload::Score(score) => score.bind(binder),
            Payload::String(string) => string.bind(binder),
            Payload::Date(date) => date.bind(binder),
            Payload::Time(time) => time.bind(binder),
            Payload::DateTime(date_time) => date_time.bind(binder),
        }
    }
}

impl<'a, B: Binder> Bind<B> for &'a Payload
where
    &'a Integer: Bind<B>,
    &'a Score: Bind<B>,
    &'a StringContainer: Bind<B>,
    &'a Date: Bind<B>,
    &'a Time: Bind<B>,
    &'a DateTime: Bind<B>,
{
    fn bind(self, binder: &mut B)
    where
        Self: Sized,
    {
        match self {
            Payload::None(_) => { /* no op */ }
            Payload::Integer(integer) => integer.bind(binder),
            Payload::Score(score) => score.bind(binder),
            Payload::String(string) => string.bind(binder),
            Payload::Date(date) => date.bind(binder),
            Payload::Time(time) => time.bind(binder),
            Payload::DateTime(date_time) => date_time.bind(binder),
        }
    }
}

impl<'a> BuildSQL<'a> for &'a Payload {
    // TODO: momentarily ALL columns are checked against the payload! --> only use the same columns the payload is using!
    // TODO: for that to work, there must be a parsing option from string to a specific payload
    // TODO: -> take the columnset of a successful parse and use it here!
    // TODO: maybe none is "well behaved" and we can always compare ALL columns!
    fn build_sql(self, inserter: &mut SqlStatement<'a>) {
        // inserter.push_char('(');
        // match self {
        //     Payload::None(nopayload) => NoPayload::params(nopayload).join(", ").build_sql(inserter),
        //     Payload::Date(date) => Date::params(date).join(", ").build_sql(inserter),
        //     _ => todo!(),
        // }
        // inserter.push_char(')');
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
            x if x == PayloadType::Integer as u8 => Ok(PayloadType::Integer),
            x if x == PayloadType::Score as u8 => Ok(PayloadType::Score),
            x if x == PayloadType::String as u8 => Ok(PayloadType::String),
            x if x == PayloadType::Date as u8 => Ok(PayloadType::Date),
            x if x == PayloadType::Time as u8 => Ok(PayloadType::Time),
            x if x == PayloadType::DateTime as u8 => Ok(PayloadType::DateTime),
            _ => Err(()),
        }
    }
}

// TODO: instead of FromSql we would prefer a custom trait (like Bind) to decode the value(?)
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

impl<'a> Bind<SqlStatement<'a>> for TagId {
    fn bind(self, binder: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        self.id.bind(binder)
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
