use crate::database::query::builder::QueryBuilderError;

use super::{FromRaw, RangedFromStr, ToRaw, ToSqlInsertionParam};
use bytemuck::{AnyBitPattern, NoUninit};
use rusqlite::types::Type as SqlType;
use std::{fmt::Display, ops::Div, str::FromStr};
use tuples::*;

/**
 * Date with some specific rules: a 0 for month or day means that the month or date is unknown and should not be searched.
 */
#[derive(NoUninit, AnyBitPattern, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(C)]
pub struct Date {
    year: u16,
    month: u8,
    day: u8,
}

pub const fn is_leap_year(year: u16) -> bool {
    let d = if year % 100 == 0 { 15 } else { 3 };
    year & d == 0
}

impl Date {
    /**
     * Create a new date. Checks if the date is valid.
     */
    pub fn new(year: u16, month: u8, day: u8) -> Option<Self> {
        let unsafe_date = Date { year, month, day };
        if !unsafe_date.validate() {
            return None;
        }
        Some(unsafe_date)
    }

    pub fn day(&self) -> u8 {
        self.day
    }

    pub fn month(&self) -> u8 {
        self.month
    }

    pub fn year(&self) -> u16 {
        self.year
    }

    pub fn add_month(self, months: u32) -> Self {
        let years = (self.month as u32 + months) / 12;
        let months = (self.month as u32 + months) % 12;
        Self {
            year: years as u16,
            month: months as u8,
            day: self.day,
        }
    }
}

impl FromStr for Date {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        todo!()
    }
}

impl Display for Date {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.month == 0 {
            write!(f, "{:04}", self.year)
        } else if self.day == 0 {
            write!(f, "{:04}-{:02}", self.year, self.month)
        } else {
            write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
        }
    }
}

impl FromRaw for Date {
    fn validate(&self) -> bool {
        const DAYS_PER_MONTH: [u8; 12] = [31, 28, 31, 30, 30, 30, 31, 31, 30, 31, 30, 31];
        // if self.month == 0 || self.day == 0 {
        //     return false;
        // }
        if self.month > 12 {
            return false;
        }
        if self.day > DAYS_PER_MONTH[self.month as usize]
            && !(self.day == 29 && self.month == 2 && is_leap_year(self.year))
        {
            return false;
        }
        true
    }
}

impl ToRaw for Date {}

impl ToSqlInsertionParam for Date {
    const ARITY: usize = 3;
    type ParamTypes = (u16, u8, u8);
    type ColumnNames = (&'static str, &'static str, &'static str); // tuple shorthand does not work here
    type ColumnTypes = tuple![SqlType; 3];

    fn params(&self) -> Self::ParamTypes {
        (self.year, self.month, self.day)
    }

    fn tablename() -> &'static str {
        "datetag"
    }

    fn column_names() -> Self::ColumnNames {
        ("year", "month", "day")
    }

    fn column_types() -> Self::ColumnTypes {
        (SqlType::Integer, SqlType::Integer, SqlType::Integer)
    }
}

mod tests {
    use super::*;

    #[test]
    fn display_date() {
        let date = Date::new(2024, 8, 5).unwrap();
        assert_eq!(date.to_string(), "2024-08-05");
    }
}
