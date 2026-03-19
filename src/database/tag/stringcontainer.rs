use crate::{
    bind::Bind,
    bind::Binder,
    database::{
        column::{SimpleEnum, SqlColumnAffinity, SqlColumnInformation, ToSqlInsertionParam},
        statement::SqlStatement,
    },
    row::{FromRow, Row},
};

use std::{fmt::Display, num::ParseIntError, str::FromStr};

/**
 * Unsigned integer values. Mostly used for external ids or a simple score system.
 */
#[derive(
    Clone,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    serde::Serialize,
    serde::Deserialize,
    explotag_macros::Bind,
)]
#[repr(C)]
pub struct StringContainer {
    value: String,
}

impl StringContainer {
    const INFO: [SqlColumnInformation; 1] = [SqlColumnInformation {
        name: "value",
        affinity: SqlColumnAffinity::Text,
        nullable: false,
    }];

    pub fn new(value: String) -> Self {
        Self { value }
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct StringData {}

impl FromStr for StringContainer {
    type Err = ParseIntError;

    /**
     * Copy String
     */
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(StringContainer {
            value: s.to_string(),
        })
    }
}

impl Display for StringContainer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.value)
    }
}

impl SimpleEnum for StringData {
    const SIZE: usize = 1;

    fn into_u8(self) -> u8 {
        todo!()
    }

    fn from_u8(_: u8) -> Self {
        todo!()
    }
}

// Each data point needs column-names, a mask for that, tablename, params...
impl ToSqlInsertionParam for StringContainer {
    const TABLE: &'static str = "stringtag";

    fn infos() -> &'static [SqlColumnInformation] {
        &Self::INFO
    }
    // type Column = StringData;

    // fn param(&self, _: Self::Column) -> ToSqlOutput {
    //     // conversions can not fail
    //     self.value.to_sql().unwrap()
    // }
}

impl<'a> Bind<SqlStatement<'a>> for &'a StringContainer {
    fn bind(self, binder: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        // self.value.as_str() is nicer in this case, but in general we may want to do it like that...
        (&self.value).bind(binder);
    }
}

impl<R> FromRow<R> for StringContainer
where
    R: Row<String>,
{
    fn from_row(row: &R) -> Self {
        Self::new(row.get(Self::INFO[0].name))
    }
}
