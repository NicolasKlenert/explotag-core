use crate::{
    bind::{Bind, Binder},
    database::{
        column::{SimpleEnum, SqlColumnAffinity, SqlColumnInformation, ToSqlInsertionParam},
        statement::SqlStatement,
    },
    row::{FromRow, Row},
};

use super::{FromRaw, ToRaw, optionparse::OptionParseExt};
use bytemuck::{AnyBitPattern, NoUninit};
use std::{fmt::Display, num::NonZeroU8, str::FromStr};

/**
 * Date with some specific rules: a 0 for month or day means that the month or date is unknown and should not be searched.
 */
#[derive(
    NoUninit,
    AnyBitPattern,
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    serde::Serialize,
    serde::Deserialize,
    explotag_macros::Bind,
)]
#[repr(C)]
pub struct Date {
    year: u16,
    month: Option<NonZeroU8>,
    day: Option<NonZeroU8>,
}

impl Date {
    const INFO: [SqlColumnInformation; 3] = [
        SqlColumnInformation {
            name: "year",
            affinity: SqlColumnAffinity::Integer,
            nullable: false,
        },
        SqlColumnInformation {
            name: "month",
            affinity: SqlColumnAffinity::Integer,
            nullable: true,
        },
        SqlColumnInformation {
            name: "day",
            affinity: SqlColumnAffinity::Integer,
            nullable: true,
        },
    ];
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[repr(u8)]
pub enum DateData {
    Year,
    Month,
    Day,
}

pub const fn is_leap_year(year: u16) -> bool {
    let d = if year % 100 == 0 { 15 } else { 3 };
    year & d == 0
}

impl Date {
    /**
     * Create a new date. Checks if the date is valid. None is set when we got 0.
     */
    pub fn new(year: u16, month: u8, day: u8) -> Option<Self> {
        let unsafe_date = Date {
            year,
            month: Some(NonZeroU8::new(month)?),
            day: Some(NonZeroU8::new(day)?),
        };
        if !unsafe_date.validate() {
            return None;
        }
        Some(unsafe_date)
    }

    pub fn new_optional(
        year: u16,
        month: Option<NonZeroU8>,
        day: Option<NonZeroU8>,
    ) -> Option<Self> {
        let unsafe_date = Date { year, month, day };
        if !unsafe_date.validate() {
            return None;
        }
        Some(unsafe_date)
    }

    pub fn day(&self) -> Option<NonZeroU8> {
        self.day
    }

    pub fn month(&self) -> Option<NonZeroU8> {
        self.month
    }

    pub fn year(&self) -> u16 {
        self.year
    }

    pub fn add_month(self, months: u32) -> Option<Self> {
        let years = ((self.month?.get() - 1) as u32 + months) / 12;
        let months = ((self.month?.get() - 1) as u32 + months) % 12;
        Some(Self {
            year: years as u16,
            month: Some(NonZeroU8::new((months + 1) as u8).unwrap()),
            day: self.day,
        })
    }
}

impl FromStr for Date {
    type Err = ();

    /**
     * Parse the string and assume the mask to be full (all datapoints must exist (optional none is "?"))
     */
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut values = s.split("-");
        let year = values.next().ok_or(())?.parse().map_err(|_| ())?;
        let month = (Option::<_>::from_str(values.next().ok_or(())?)).map_err(|_| ())?;
        let day = (Option::<_>::from_str(values.next().ok_or(())?)).map_err(|_| ())?;
        if values.next().is_some() {
            return Err(());
        }
        Date::new_optional(year, month, day).ok_or(())
    }
}

impl Display for Date {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Some(month) = self.month else {
            return write!(f, "{:04}", self.year);
        };
        let Some(day) = self.day else {
            return write!(f, "{:04}-{:02}", self.year, month);
        };
        write!(f, "{:04}-{:02}-{:02}", self.year, month, day)
    }
}

impl FromRaw for Date {
    fn validate(&self) -> bool {
        const DAYS_PER_MONTH: [u8; 12] = [31, 28, 31, 30, 30, 30, 31, 31, 30, 31, 30, 31];
        // if self.month == 0 || self.day == 0 {
        //     return false;
        // }
        let Some(month) = self.month() else {
            return true;
        };
        if month.get() > 12 {
            return false;
        }
        let Some(day) = self.day() else {
            return true;
        };
        if day.get() > DAYS_PER_MONTH[(month.get() - 1) as usize]
            && !(day.get() == 29 && month.get() == 2 && is_leap_year(self.year))
        {
            return false;
        }
        true
    }
}

impl ToRaw for Date {}

impl SimpleEnum for DateData {
    const SIZE: usize = 3;

    fn into_u8(self) -> u8 {
        self as u8
    }

    fn from_u8(val: u8) -> Self {
        unsafe { ::std::mem::transmute(val) }
    }
}

// Each data point needs column-names, a mask for that, tablename, params...
impl ToSqlInsertionParam for Date {
    const TABLE: &'static str = "datetag";
    const PERMISSIVE_COMPARISON: bool = true;
    // type Column = DateData;

    fn infos() -> &'static [SqlColumnInformation] {
        &Self::INFO
    }

    // fn param(&self, column: Self::Column) -> ToSqlOutput {
    //     // Implementation would be nicer if ToSql trait were impemented on Option<T>
    //     match column {
    //         // conversions can not fail
    //         DateData::Year => self.year.to_sql().unwrap(),
    //         DateData::Month => self.month.to_sql().unwrap(),
    //         DateData::Day => self.day.to_sql().unwrap(),
    //     }
    // }

    // fn info(column: Self::Column) -> SqlColumnInformation {
    //     match column {
    //         DateData::Year => SqlColumnInformation {
    //             name: "year",
    //             affinity: SqlColumnAffinity::Integer,
    //             nullable: false,
    //         },
    //         DateData::Month => SqlColumnInformation {
    //             name: "month",
    //             affinity: SqlColumnAffinity::Integer,
    //             nullable: true,
    //         },
    //         DateData::Day => SqlColumnInformation {
    //             name: "day",
    //             affinity: SqlColumnAffinity::Integer,
    //             nullable: true,
    //         },
    //     }
    // }

    // fn create(data: CreateSet<'_, Self::Datapoint>) -> Option<Self> {
    //     let year = data.get(DateData::Year)?;
    //     let month = data.get(DateData::Month)?;
    //     let day = data.get(DateData::Day)?;
    //     Date::new_optional(year, month, day)
    // }

    // fn create(mut iter: super::CreateIterator<'_, Self::Datapoint>) -> Result<Self, ParseError> {
    //     let year: u16 = iter.next_convert()?;
    //     let month: Option<NonZeroU8> = iter.next_convert()?;
    //     let day: Option<NonZeroU8> = iter.next_convert()?;
    //     Self::new_optional(year, month, day).ok_or(ParseError::InvalidPayload)
    // }
}

// TODO: derive BindRef has the same effect?
impl<B: Binder> Bind<B> for &Date
where
    u16: Bind<B>,
    Option<NonZeroU8>: Bind<B>,
{
    fn bind(self, binder: &mut B)
    where
        Self: Sized,
    {
        binder.bind(self.year);
        binder.bind(self.month);
        binder.bind(self.day);
    }
}

impl<R> FromRow<R> for Date
where
    R: Row<u16> + Row<Option<NonZeroU8>>,
{
    fn from_row(row: &R) -> Self {
        Self::new_optional(
            row.get(Self::INFO[0].name),
            row.get(Self::INFO[1].name),
            row.get(Self::INFO[2].name),
        )
        .unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::Date;
    use std::num::NonZeroU8;

    #[test]
    fn display_date() {
        let date = Date::new(2024, 8, 5).unwrap();
        assert_eq!(date.to_string(), "2024-08-05");
    }

    #[test]
    fn parse() {
        let input = "2024-05-02";
        assert_eq!(
            input.parse::<Date>().unwrap(),
            Date::new(2024, 5, 2).unwrap()
        );

        let input = "2024-03-?";
        assert_eq!(
            input.parse::<Date>().unwrap(),
            Date::new_optional(2024, NonZeroU8::new(3), None).unwrap()
        );

        let input = "2024-03";
        assert!(input.parse::<Date>().is_err());

        let input = "2024-03-00";
        assert!(input.parse::<Date>().is_err());
    }
}
