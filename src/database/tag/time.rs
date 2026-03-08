use crate::{
    bind::Bind,
    bind::Binder,
    database::{
        column::{SimpleEnum, SqlColumnInformation, ToSqlInsertionParam},
        statement::SqlStatement,
    },
};

use super::{FromRaw, ToRaw};
use bytemuck::{AnyBitPattern, NoUninit};
use std::fmt::Display;

#[derive(
    NoUninit,
    AnyBitPattern,
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    explotag_macros::Bind,
)]
#[repr(C)]
pub struct Time {}
// impl FromStr for Time {
//     type Err = ();

//     fn from_str(s: &str) -> Result<Self, Self::Err> {
//         todo!()
//     }
// }

impl Time {
    const INFO: [SqlColumnInformation; 0] = [];
}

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

impl SimpleEnum for TimeData {
    const SIZE: usize = 1;

    fn into_u8(self) -> u8 {
        todo!()
    }

    fn from_u8(_: u8) -> Self {
        todo!()
    }
}

impl ToSqlInsertionParam for Time {
    const TABLE: &'static str = "timetag";
    const PERMISSIVE_COMPARISON: bool = true;

    fn infos() -> &'static [SqlColumnInformation] {
        &Self::INFO
    }
    // type Column = TimeData;
}

impl<'a> Bind<SqlStatement<'a>> for &'a Time {
    fn bind(self, binder: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        todo!()
    }
}
