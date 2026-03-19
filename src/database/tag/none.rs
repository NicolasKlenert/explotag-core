use crate::{
    bind::Bind,
    database::{
        column::{SimpleEnum, SqlColumnInformation, ToSqlInsertionParam},
        statement::SqlStatement,
    },
    row::{FromRow, Row},
};

use std::str::FromStr;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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
    const SIZE: usize = 0;
    fn from_u8(val: u8) -> Self {
        unreachable!();
    }
    fn into_u8(self) -> u8 {
        unreachable!();
    }
}

impl ToSqlInsertionParam for NoPayload {
    const TABLE: &'static str = "nonetag";

    fn infos() -> &'static [SqlColumnInformation] {
        &[]
    }
    // type Column = NoPayloadData;
}

impl<'a> Bind<SqlStatement<'a>> for NoPayload {
    fn bind(self, _: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        //no op
    }
}

impl<'a> Bind<SqlStatement<'a>> for &'a NoPayload {
    fn bind(self, _: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        //no op
    }
}

impl<R> FromRow<R> for NoPayload
where
    R: Row<String>,
{
    fn from_row(_: &R) -> Self {
        Self::new()
    }
}
