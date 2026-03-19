use crate::{
    bind::{Bind, Binder},
    database::{
        column::{SimpleEnum, SqlColumnAffinity, SqlColumnInformation, ToSqlInsertionParam},
        statement::SqlStatement,
    },
    row::{FromRow, Row},
};

use bytemuck::{AnyBitPattern, NoUninit};
use std::{fmt::Display, num::ParseIntError, str::FromStr};

/**
 * Unsigned integer values. Mostly used for external ids or a simple score system.
 */
#[derive(
    NoUninit,
    AnyBitPattern,
    Clone,
    Copy,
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
pub struct Integer {
    value: u64,
}

impl Integer {
    const INFO: [SqlColumnInformation; 1] = [SqlColumnInformation {
        name: "value",
        affinity: SqlColumnAffinity::Integer,
        nullable: false,
    }];

    pub fn new(value: u64) -> Self {
        Self { value }
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct IntegerData {}

impl SimpleEnum for IntegerData {
    const SIZE: usize = 1;

    fn into_u8(self) -> u8 {
        1
    }

    fn from_u8(_: u8) -> Self {
        IntegerData {}
    }
}

impl FromStr for Integer {
    type Err = ParseIntError;

    /**
     * Parse the string and assume the mask to be full (all datapoints must exist (optional none is "?"))
     */
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Integer { value: s.parse()? })
    }
}

impl Display for Integer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.value)
    }
}

// Each data point needs column-names, a mask for that, tablename, params...
impl ToSqlInsertionParam for Integer {
    const TABLE: &'static str = "integertag";

    fn infos() -> &'static [SqlColumnInformation] {
        &Self::INFO
    }
    // type Column = IntegerData;

    // fn param(&self, _: Self::Column) -> ToSqlOutput {
    //     // conversions can not fail
    //     self.value.to_sql().unwrap()
    // }

    // fn create(data: CreateSet<'_, Self::Datapoint>) -> Option<Self> {
    //     let value = data.get(IntegerData {})?;
    //     Some(Integer { value })
    // }
}

impl<'a> Bind<SqlStatement<'a>> for &'a Integer {
    fn bind(self, binder: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        self.value.bind(binder);
    }
}

impl<R> FromRow<R> for Integer
where
    R: Row<u64>,
{
    fn from_row(row: &R) -> Self {
        Self::new(row.get(Self::INFO[0].name))
    }
}
