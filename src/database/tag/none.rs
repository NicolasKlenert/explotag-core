use crate::database::parser::ParseError;

use super::{FromRaw, SqlColumn, ToRaw, ToSqlInsertionParam};
use bytemuck::{AnyBitPattern, NoUninit};
use enumset::EnumSetType;
use rusqlite::types::ToSqlOutput;
use std::str::FromStr;

#[derive(NoUninit, AnyBitPattern, Clone, Copy, Default, Debug, PartialEq, Eq)]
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

#[derive(EnumSetType, Debug)]
pub enum NoPayloadData {}

impl SqlColumn for NoPayloadData {
    fn name(&self) -> &'static str {
        unreachable!()
    }
    fn info(&self) -> crate::database::SqlColumnInformation {
        unreachable!()
    }
}

impl ToSqlInsertionParam for NoPayload {
    const TABLE: &'static str = "nonetag";
    type Datapoint = NoPayloadData;

    fn param(&self, _: Self::Datapoint) -> ToSqlOutput {
        unreachable!()
    }

    fn parse_default(text: &str) -> Option<(Self, enumset::EnumSet<Self::Datapoint>)> {
        todo!()
    }

    fn parse_with_mask(text: &str, _: &enumset::EnumSet<Self::Datapoint>) -> Option<Self> {
        todo!()
    }

    fn create(_: super::CreateIterator<'_, Self::Datapoint>) -> Result<Self, ParseError> {
        Ok(NoPayload::new())
    }
    // const COLUMNS: [&'static str; 0] = [];
    // const COLUMN_TYPES: [SqlType; 0] = [];
    // type ParamTypes = ();
    // fn params(&self) -> Self::ParamTypes {}
}
