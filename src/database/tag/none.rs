use crate::database::{
    column::{ColumnSet, CreateSet, SqlColumn, ToSqlInsertionParam},
    parser::ParseError,
};

use super::{FromRaw, ToRaw};
use bytemuck::{AnyBitPattern, NoUninit};
use rusqlite::types::ToSqlOutput;
use std::str::FromStr;

#[derive(
    NoUninit,
    AnyBitPattern,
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
impl FromRaw for NoPayload {
    fn validate(&self) -> bool {
        true
    }
}
impl ToRaw for NoPayload {}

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

impl SqlColumn for NoPayloadData {
    const SIZE: usize = 0;

    fn name(&self) -> &'static str {
        unreachable!()
    }
    fn info(&self) -> crate::database::SqlColumnInformation {
        unreachable!()
    }

    fn into_u8(self) -> u8 {
        0
    }

    fn from_u8(val: u8) -> Self {
        unreachable!()
    }
}

impl ToSqlInsertionParam for NoPayload {
    const TABLE: &'static str = "nonetag";
    type Datapoint = NoPayloadData;

    fn param(&self, _: Self::Datapoint) -> ToSqlOutput {
        unreachable!()
    }

    fn parse_default(text: &str) -> Option<(Self, ColumnSet<Self::Datapoint>)> {
        todo!()
    }

    fn parse_with_mask(text: &str, _: &ColumnSet<Self::Datapoint>) -> Option<Self> {
        todo!()
    }

    fn create(data: CreateSet<'_, Self::Datapoint>) -> Option<Self> {
        if data.is_empty() {
            Some(Self::new())
        } else {
            None
        }
    }

    // fn create(_: super::CreateIterator<'_, Self::Datapoint>) -> Result<Self, ParseError> {
    //     Ok(NoPayload::new())
    // }

    // const COLUMNS: [&'static str; 0] = [];
    // const COLUMN_TYPES: [SqlType; 0] = [];
    // type ParamTypes = ();
    // fn params(&self) -> Self::ParamTypes {}
}
