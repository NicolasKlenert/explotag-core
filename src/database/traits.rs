//! To be agnostic to any DB library, we describe our own traits,
//! which are then used to implement the necessary traits of the DB.
//!

use std::fmt::Display;

///  All of our types should be convertable from a "native" type of the DB.
///
/// This trait is for decoding a whole row in the DB.
pub trait DBDecode {}

pub trait DBDecodeTable {}

///  All of our types should be convertable to a "native" type of the DB.
///
/// a is lifetime of the buffer/query the value gets encoded into.
/// B is the type of the buffer
pub trait DBEncode<'a, B> {
    fn encode_by_ref(&self, buffer: &mut B);

    /** If it makes sense, implement this method also */
    fn encode(self, buffer: &mut B)
    where
        Self: Sized,
    {
        self.encode_by_ref(buffer);
    }
}

/// This trait is for encoding a whole row in the DB.
/// --> currently our columns in our payload! --> given a querybuilder, we create tuples (one for the names, one for the values)
// we even want to do more than that --> DBEncodeTable!
pub trait DBEndoceTable {}

/**
 * Contiguos simple enum from 0..n without any fields.
 *
 * Default implementations assumes empty enum representing exactly 1 column.
 */
pub trait SimpleEnum
where
    Self: Sized,
{
    const SIZE: u8;
    fn into_u8(self) -> u8;
    fn from_u8(_: u8) -> Self;
}

/**
 * This is different to SqlType, as null can not be an affinity
 */
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum SqlColumnAffinity {
    Text,
    Integer,
    Real,
    Blob,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlColumnInformation {
    pub name: &'static str,
    pub affinity: SqlColumnAffinity,
    pub nullable: bool,
}

impl SqlColumnInformation {
    pub fn to_sql(&self) -> &'static str {
        if self.nullable {
            match self.affinity {
                SqlColumnAffinity::Text => "TEXT",
                SqlColumnAffinity::Integer => "INTEGER",
                SqlColumnAffinity::Real => "REAL",
                SqlColumnAffinity::Blob => "BLOB",
            }
        } else {
            match self.affinity {
                SqlColumnAffinity::Text => "TEXT NOT NULL",
                SqlColumnAffinity::Integer => "INTEGER NOT NULL",
                SqlColumnAffinity::Real => "REAL NOT NULL",
                SqlColumnAffinity::Blob => "BLOB NOT NULL",
            }
        }
    }
}

/// Trait which represents query to be executed. Executions might differ depending on the need.
///
/// Lifetime 'a is the lifetime of the arguments of the Query.
pub trait DBQuery<'a> {}

pub trait DBQueryBuilder<'a> {
    type Buffer;

    fn new() -> Self;
    fn push_str(&mut self, text: &'a str);
    fn push_string(&mut self, text: String);
    fn push_char(&mut self, c: char);
    fn push_value<T>(&mut self, value: T)
    where
        T: 'a + DBEncode<'a, Self::Buffer>;
    fn clear(&mut self);

    // --> Query Trait is complicated for now...
    // fn build(&mut self) -> impl DBQuery<'a>;
    // possibility to push char, str and a value
    // the value MUST be valid, e.g. an encodable value
    // what an encodable value is is defined by DBEncode.
    // --> what our InsertiionParamBuilder currently is
}

pub trait DBTable
where
    Self: Sized,
{
    /// Table Name
    const TABLE: &'static str;

    /**
     * SQL usually filters out all rows where comparisons are returning NULL.
     * However with this flag set, we allow NULL values in comparisons!
     */
    const PERMISSIVE_COMPARISON: bool = false;

    fn infos() -> impl ExactSizeIterator<Item = SqlColumnInformation>;
    fn names() -> impl ExactSizeIterator<Item = &'static str> {
        Self::infos().map(|info| info.name)
    }
}

pub trait DBRow
where
    Self: Sized,
{
    type Table: DBTable;
    // Instead of row having to push all values, it would be nice to just have an interface where
    // we could say: a row has that values. And we promise these values are encodable and decodable.
    fn push_values<'a>(&'a self, builder: &'a mut impl DBQueryBuilder<'a>);
}

// SQLX (rust crate) has a query builder, so we can use this one. --> we need a trait
