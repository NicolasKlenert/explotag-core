use crate::database::{
    SqlColumnAffinity, SqlColumnInformation,
    column::{ColumnSet, CreateSet, SqlColumn, ToSqlInsertionParam},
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

impl SqlColumn for IntegerData {
    const SIZE: usize = 1;

    fn name(&self) -> &'static str {
        "value"
    }

    fn info(&self) -> SqlColumnInformation {
        SqlColumnInformation {
            affinity: SqlColumnAffinity::Integer,
            nullable: false,
        }
    }

    fn into_u8(self) -> u8 {
        0b1
    }

    fn from_u8(_: u8) -> Self {
        Self {}
    }
}

// Each data point needs column-names, a mask for that, tablename, params...
impl ToSqlInsertionParam for Integer {
    const TABLE: &'static str = "integertag";
    type Datapoint = IntegerData;

    fn param(&self, _: Self::Datapoint) -> ToSqlOutput {
        // conversions can not fail
        self.value.to_sql().unwrap()
    }

    fn parse_default(text: &str) -> Option<(Self, ColumnSet<Self::Datapoint>)> {
        todo!()
    }

    fn parse_with_mask(text: &str, mask: &ColumnSet<Self::Datapoint>) -> Option<Self> {
        todo!()
    }

    fn create(data: CreateSet<'_, Self::Datapoint>) -> Option<Self> {
        let value = data.get(IntegerData {})?;
        Some(Integer { value })
    }
}
