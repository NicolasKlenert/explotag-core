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
pub struct DateTime {}
// impl FromStr for DateTime {
//     type Err = ();

//     fn from_str(s: &str) -> Result<Self, Self::Err> {
//         todo!()
//     }
// }

impl DateTime {
    const INFO: [SqlColumnInformation; 0] = [];
}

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
    const SIZE: usize = 2;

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

    fn infos() -> &'static [crate::database::column::SqlColumnInformation] {
        &Self::INFO
    }
    // type Column = DateTimeData;

    // fn param(&self, column: Self::Column) -> rusqlite::types::ToSqlOutput {
    //     todo!()
    // }
}

impl<'a> Bind<SqlStatement<'a>> for &'a DateTime {
    fn bind(self, binder: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        todo!()
    }
}
