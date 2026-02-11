use crate::database::column::{SqlColumn, ToSqlInsertionParam};

use super::{FromRaw, ToRaw};
use bytemuck::{AnyBitPattern, NoUninit};
use std::{fmt::Display, str::FromStr};

#[derive(
    NoUninit, AnyBitPattern, Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize,
)]
#[repr(C)]
pub struct Time {}
// impl FromStr for Time {
//     type Err = ();

//     fn from_str(s: &str) -> Result<Self, Self::Err> {
//         todo!()
//     }
// }

impl Display for Time {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

impl FromRaw for Time {
    fn validate(&self) -> bool {
        todo!()
    }
}
impl ToRaw for Time {}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
// #[repr(u8)]
pub enum TimeData {}

impl SqlColumn for TimeData {
    const SIZE: usize = 1;

    fn into_u8(self) -> u8 {
        todo!()
    }

    fn from_u8(val: u8) -> Self {
        todo!()
    }

    fn name(&self) -> &'static str {
        todo!()
    }

    fn info(&self) -> crate::database::SqlColumnInformation {
        todo!()
    }
}

impl ToSqlInsertionParam for Time {
    const TABLE: &'static str = "timetag";
    const PERMISSIVE_COMPARISON: bool = true;
    type Datapoint = TimeData;

    fn param(&self, datapoint: Self::Datapoint) -> rusqlite::types::ToSqlOutput {
        todo!()
    }

    fn parse_default(
        text: &str,
    ) -> Option<(Self, crate::database::column::ColumnSet<Self::Datapoint>)> {
        todo!()
    }

    fn parse_with_mask(
        text: &str,
        mask: &crate::database::column::ColumnSet<Self::Datapoint>,
    ) -> Option<Self> {
        todo!()
    }

    fn create(data: crate::database::column::CreateSet<'_, Self::Datapoint>) -> Option<Self> {
        todo!()
    }
}
