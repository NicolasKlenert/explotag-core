use crate::database::query::builder::QueryBuilderError;

use super::date::Date;
use bytemuck::{AnyBitPattern, NoUninit};
use std::{fmt::Display, str::FromStr};

#[derive(NoUninit, AnyBitPattern, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(C)]
pub struct DateRange {
    start: Date,
    end: Date,
}

impl DateRange {
    /**
     * Create a new date range.
     */
    pub fn new(date_start: Date, date_end: Date) -> Self {
        Self {
            start: date_start,
            end: date_end,
        }
    }

    /**
     * Create a new date range from a specific year but unknown day and month.
     */
    pub fn new_year(year: u16) -> Self {
        Self::new(
            Date::new(year, 1, 1).unwrap(),
            Date::new(year + 1, 1, 1).unwrap(),
        )
    }

    pub fn new_month(year: u16, month: u8) -> Option<Self> {
        Some(Self::new(
            Date::new(year, month, 1)?,
            Date::new(year, month, 1)?.add_month(1)?,
        ))
    }
}

impl FromStr for DateRange {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        todo!()
    }
}

// impl Display for DateRange {
//     fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
//         if self.start == self.end {
//             write!(
//                 f,
//                 "{:04}-{:02}-{:02}",
//                 self.start.year(),
//                 self.start.month(),
//                 self.start.day(),
//             )
//         } else {
//             write!(
//                 f,
//                 "{:04}-{:02}-{:02} to {:04}-{:02}-{:02}",
//                 self.start.year(),
//                 self.start.month(),
//                 self.start.day(),
//                 self.end.year(),
//                 self.end.month(),
//                 self.end.day()
//             )
//         }
//     }
// }

mod tests {
    use super::*;
}
