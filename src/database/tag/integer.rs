use crate::database::{
    column::{SimpleEnum, SqlColumnAffinity, SqlColumnInformation, ToSqlInsertionParam},
};

use bytemuck::{AnyBitPattern, NoUninit};
use rusqlite::{ToSql, types::ToSqlOutput};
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
)]
#[repr(C)]
pub struct Integer {
    value: u64,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct IntegerData {}

impl SimpleEnum for IntegerData {
    const SIZE: u8 = 1;

    fn into_u8(self) -> u8 {
        1
    }

    fn from_u8(_: u8) -> Self {
        IntegerData {  }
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
    type Column = IntegerData;

    fn param(&self, _: Self::Column) -> ToSqlOutput {
        // conversions can not fail
        self.value.to_sql().unwrap()
    }

    fn info(_: Self::Column) -> SqlColumnInformation {
        SqlColumnInformation {
            name: "value",
            affinity: SqlColumnAffinity::Integer,
            nullable: false,
        }
    }



    // fn create(data: CreateSet<'_, Self::Datapoint>) -> Option<Self> {
    //     let value = data.get(IntegerData {})?;
    //     Some(Integer { value })
    // }
}
