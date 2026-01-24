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
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[repr(C)]
pub struct StringContainer {
    value: String,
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

impl SqlColumn for StringData {
    const SIZE: usize = 1;

    fn name(&self) -> &'static str {
        "value"
    }

    fn info(&self) -> SqlColumnInformation {
        SqlColumnInformation {
            affinity: SqlColumnAffinity::Text,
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
impl ToSqlInsertionParam for StringContainer {
    const TABLE: &'static str = "stringtag";
    type Datapoint = StringData;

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
        let value = data.get(StringData {})?;
        Some(StringContainer { value })
    }
}
