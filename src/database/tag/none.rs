use super::{FromRaw, ToRaw, ToSqlInsertionParam};
use bytemuck::{AnyBitPattern, NoUninit};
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

impl ToSqlInsertionParam for NoPayload {
    const ARITY: usize = 0;
    type ParamTypes = ();
    type ColumnNames = ();
    type ColumnTypes = ();

    fn tablename() -> &'static str {
        "nonetag"
    }

    fn params(&self) -> Self::ParamTypes {}
    fn column_names() -> Self::ColumnNames {}
    fn column_types() -> Self::ColumnTypes {}
}
