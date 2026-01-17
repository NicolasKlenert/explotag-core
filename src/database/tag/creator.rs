use crate::database::{
    SqlColumnAffinity, SqlColumnInformation,
    column::{ColumnSet, CreateSet, SqlColumn, ToSqlInsertionParam},
    parser::ParseError,
};

use super::{FromRaw, ToRaw, optionparse::OptionParseExt};
use bytemuck::{AnyBitPattern, NoUninit};
use rusqlite::{
    ToSql,
    types::{FromSql, ToSqlOutput, ValueRef},
};
use std::{fmt::Display, num::NonZeroU8, str::FromStr};
use time::error::Parse;

/**
 * Creator ID. Information on the creator must be searched.
 */
#[derive(NoUninit, AnyBitPattern, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(C)]
pub struct CreatorId {
    creator: u32,
}

impl FromRaw for CreatorId {
    fn validate(&self) -> bool {
        // check which bit patterns are valid
        todo!()
    }
}

impl ToRaw for CreatorId {}

impl From<i64> for CreatorId {
    fn from(value: i64) -> Self {
        CreatorId::new(value as u32)
    }
}

impl From<u32> for CreatorId {
    fn from(value: u32) -> Self {
        CreatorId::new(value)
    }
}

impl FromSql for CreatorId {
    fn column_result(value: rusqlite::types::ValueRef<'_>) -> rusqlite::types::FromSqlResult<Self> {
        let id = i64::column_result(value)?;
        Ok(id.into())
    }
}

impl From<ValueRef<'_>> for CreatorId {
    fn from(value: ValueRef<'_>) -> Self {
        FromSql::column_result(value).expect("Always works")
    }
}

impl From<CreatorId> for rusqlite::types::Value {
    fn from(value: CreatorId) -> Self {
        Self::Integer(value.creator as i64)
    }
}

impl From<&CreatorId> for rusqlite::types::Value {
    fn from(value: &CreatorId) -> Self {
        Self::Integer(value.creator as i64)
    }
}

impl From<CreatorId> for ToSqlOutput<'_> {
    fn from(value: CreatorId) -> Self {
        ToSqlOutput::Owned(value.into())
    }
}

impl From<&CreatorId> for ToSqlOutput<'_> {
    fn from(value: &CreatorId) -> Self {
        ToSqlOutput::Owned(value.into())
    }
}

impl ToSql for CreatorId {
    fn to_sql(&self) -> rusqlite::Result<rusqlite::types::ToSqlOutput<'_>> {
        Ok(ToSqlOutput::from(self))
    }
}

impl Display for CreatorId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

impl CreatorId {
    /**
     * Create a new date. Checks if the date is valid. None is set when we got 0.
     */
    pub fn new(id: u32) -> Self {
        Self { creator: id }
    }

    pub fn id(&self) -> u32 {
        self.creator
    }
}

// For from string we need a manager -> we need the database to convert the string to an id.
// --> basically we need to ask the database mutliple times, the same as the conversion from tagname to tagid

// impl FromStr for Date {
//     type Err = ();

//     /**
//      * Parse the string and assume the mask to be full (all datapoints must exist (optional none is "?"))
//      */
//     fn from_str(s: &str) -> Result<Self, Self::Err> {
//         let mut values = s.split("-");
//         let year = values.next().ok_or(())?.parse().map_err(|_| ())?;
//         let month = (Option::<_>::from_str(values.next().ok_or(())?)).map_err(|_| ())?;
//         let day = (Option::<_>::from_str(values.next().ok_or(())?)).map_err(|_| ())?;
//         if values.next().is_some() {
//             return Err(());
//         }
//         Date::new_optional(year, month, day).ok_or(())
//     }
// }

// impl Display for Date {
//     fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
//         let Some(month) = self.month else {
//             return write!(f, "{:04}", self.year);
//         };
//         let Some(day) = self.day else {
//             return write!(f, "{:04}-{:02}", self.year, month);
//         };
//         write!(f, "{:04}-{:02}-{:02}", self.year, month, day)
//     }
// }

// impl SqlColumn for DateData {
//     const SIZE: usize = 3;

//     fn name(&self) -> &'static str {
//         match self {
//             DateData::Year => "year",
//             DateData::Month => "month",
//             DateData::Day => "day",
//         }
//     }

//     fn info(&self) -> SqlColumnInformation {
//         match self {
//             DateData::Year => SqlColumnInformation {
//                 affinity: SqlColumnAffinity::Integer,
//                 nullable: false,
//             },
//             DateData::Month => SqlColumnInformation {
//                 affinity: SqlColumnAffinity::Integer,
//                 nullable: true,
//             },
//             DateData::Day => SqlColumnInformation {
//                 affinity: SqlColumnAffinity::Integer,
//                 nullable: true,
//             },
//         }
//     }

//     fn into_u8(self) -> u8 {
//         self as u8
//     }

//     fn from_u8(val: u8) -> Self {
//         unsafe { ::std::mem::transmute(val) }
//     }
// }

#[derive(Debug, PartialEq, Eq, Copy, Clone)]
pub struct SinglePayloadData();

impl SqlColumn for SinglePayloadData {
    const SIZE: usize = 1;

    fn name(&self) -> &'static str {
        "creatorid"
    }

    fn info(&self) -> crate::database::SqlColumnInformation {
        SqlColumnInformation {
            nullable: false,
            affinity: SqlColumnAffinity::Integer,
        }
    }

    fn into_u8(self) -> u8 {
        0b1
    }

    fn from_u8(_: u8) -> Self {
        SinglePayloadData()
    }
}

// Each data point needs column-names, a mask for that, tablename, params...
impl ToSqlInsertionParam for CreatorId {
    const TABLE: &'static str = "creatortag";
    type Datapoint = SinglePayloadData;

    fn param(&self, _: Self::Datapoint) -> ToSqlOutput {
        // as datapoint is singular, we do not have to match anything
        self.creator.to_sql().unwrap()
    }

    fn parse_default(text: &str) -> Option<(Self, ColumnSet<Self::Datapoint>)> {
        todo!()
    }

    fn parse_with_mask(text: &str, mask: &ColumnSet<Self::Datapoint>) -> Option<Self> {
        todo!()
    }

    fn create(data: CreateSet<'_, Self::Datapoint>) -> Option<Self> {
        let elem = data.get(SinglePayloadData())?;
        Some(CreatorId::new(elem))
    }
}

// mod tests {
//     use super::*;

//     #[test]
//     fn display_date() {
//         let date = Date::new(2024, 8, 5).unwrap();
//         assert_eq!(date.to_string(), "2024-08-05");
//     }

//     #[test]
//     fn parse() {
//         let input = "2024-05-02";
//         assert_eq!(
//             input.parse::<Date>().unwrap(),
//             Date::new(2024, 5, 2).unwrap()
//         );

//         let input = "2024-03-?";
//         assert_eq!(
//             input.parse::<Date>().unwrap(),
//             Date::new_optional(2024, NonZeroU8::new(3), None).unwrap()
//         );

//         let input = "2024-03";
//         assert!(input.parse::<Date>().is_err());

//         let input = "2024-03-00";
//         assert!(input.parse::<Date>().is_err());
//     }
// }
