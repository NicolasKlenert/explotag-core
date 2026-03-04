use crate::database::column::{SimpleEnum, ToSqlInsertionParam};

use super::{FromRaw, ToRaw};
use bytemuck::{AnyBitPattern, NoUninit};
use std::{fmt::Display};

#[derive(
    NoUninit, AnyBitPattern, Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize,
)]
#[repr(C)]
pub struct DateTime {}
// impl FromStr for DateTime {
//     type Err = ();

//     fn from_str(s: &str) -> Result<Self, Self::Err> {
//         todo!()
//     }
// }

impl Display for DateTime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

impl FromRaw for DateTime {
    fn validate(&self) -> bool {
        todo!()
    }
}

impl ToRaw for DateTime {}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
// #[repr(u8)]
pub enum DateTimeData {}

impl SimpleEnum for DateTimeData {
    const SIZE: u8 = 2;

    fn into_u8(self) -> u8 {
        todo!()
    }

    fn from_u8(_: u8) -> Self {
        todo!()
    }
}

impl ToSqlInsertionParam for DateTime {
    const TABLE: &'static str = "datetimetag";
    const PERMISSIVE_COMPARISON: bool = true;
    type Column = DateTimeData;

    fn param(&self, column: Self::Column) -> rusqlite::types::ToSqlOutput {
        todo!()
    }
    
    fn info(column: Self::Column) -> crate::database::column::SqlColumnInformation {
        todo!()
    }
}
