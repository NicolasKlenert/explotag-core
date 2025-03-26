use super::{FromRaw, SqlColumn, ToRaw, ToSqlInsertionParam};
use bytemuck::{AnyBitPattern, NoUninit};
use enumset::EnumSetType;
use rusqlite::types::Type as SqlType;
use std::{fmt::Display, str::FromStr};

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

    fn param(&self, datapoint: Self::Datapoint) -> rusqlite::types::ToSqlOutput {
        todo!()
    }

    fn parse_default(text: &str) -> Option<(Self, enumset::EnumSet<Self::Datapoint>)> {
        todo!()
    }

    fn parse_with_mask(text: &str, mask: &enumset::EnumSet<Self::Datapoint>) -> Option<Self> {
        todo!()
    }
    // const COLUMNS: [&'static str; 0] = [];
    // const COLUMN_TYPES: [SqlType; 0] = [];
    // type ParamTypes = ();
    // fn params(&self) -> Self::ParamTypes {}
}
