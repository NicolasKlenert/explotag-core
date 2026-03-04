use crate::database::column::{SimpleEnum, SqlColumnInformation, ToSqlInsertionParam};

use rusqlite::types::ToSqlOutput;
use std::str::FromStr;

#[derive(
    Clone,
    Copy,
    Default,
    Debug,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
)]
#[repr(C)]
pub struct NoPayload {}

impl NoPayload {
    pub fn new() -> Self {
        Self::default()
    }
}

impl FromStr for NoPayload {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.is_empty() {
            Ok(NoPayload::new())
        } else {
            Err(())
        }
    }
}

#[derive(Debug, PartialEq, Eq, Copy, Clone)]
pub enum NoPayloadData {}

impl SimpleEnum for NoPayloadData {
    const SIZE: u8 = 0;
    fn from_u8(val: u8) -> Self {
        unreachable!();
    }
    fn into_u8(self) -> u8 {
        unreachable!();
    }
}

impl ToSqlInsertionParam for NoPayload {
    const TABLE: &'static str = "nonetag";
    type Column = NoPayloadData;
    fn info(column: NoPayloadData) -> SqlColumnInformation {
        unreachable!();
    }
    fn param(&self, column: NoPayloadData) -> ToSqlOutput {
        unreachable!();
    }
}
