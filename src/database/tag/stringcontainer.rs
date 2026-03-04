use crate::database::column::{SimpleEnum, SqlColumnAffinity, SqlColumnInformation, ToSqlInsertionParam};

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

impl SimpleEnum for StringData {
    const SIZE: u8 = 1;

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
    type Column = StringData;

    fn info(column: Self::Column) -> SqlColumnInformation {
        SqlColumnInformation {
            name: "value",
            affinity: SqlColumnAffinity::Text,
            nullable: false,
        }
    }

    fn param(&self, _: Self::Column) -> ToSqlOutput {
        // conversions can not fail
        self.value.to_sql().unwrap()
    }
}
