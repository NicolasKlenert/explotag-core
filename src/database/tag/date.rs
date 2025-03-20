use crate::database::query::builder::QueryBuilderError;

use super::{FromRaw, RangedFromStr, ToRaw};
use bytemuck::{AnyBitPattern, NoUninit};
use std::{fmt::Display, str::FromStr};

#[derive(NoUninit, AnyBitPattern, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(C)]
pub struct Date {
    year: [u8; 2],
    month: u8,
    day: u8,
}

//TODO: alternative could be a SQLDate and a Date Struct (converting from and to, using big endian to allow memcmp)

pub const fn is_leap_year(year: u16) -> bool {
    let d = if year % 100 == 0 { 15 } else { 3 };
    year & d == 0
}

impl Date {
    /**
     * Create a new date. Checks if the date is valid. Value of 0 is interpreted as unknown.
     */
    pub fn new(year: u16, month: u8, day: u8) -> Result<Self, ()> {
        let unsafe_date = Date {
            year: year.to_be_bytes(),
            month,
            day,
        };
        if !unsafe_date.validate() {
            return Err(());
        }
        Ok(unsafe_date)
    }
}

impl RangedFromStr for Date {
    fn from_str_min(s: &str) -> Result<Self, QueryBuilderError> {
        todo!()
    }
    fn from_str_max(s: &str) -> Result<Self, QueryBuilderError> {
        todo!()
    }
}

// impl FromStr for Date {
//     type Err = ();

//     fn from_str(s: &str) -> Result<Self, Self::Err> {
//         todo!()
//     }
// }

impl Display for Date {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.year[1] != 0 {
            if self.month != 0 {
                if self.day != 0 {
                    write!(
                        f,
                        "{:04}-{:02}-{:02}",
                        u16::from_be_bytes(self.year),
                        self.month,
                        self.day
                    )
                } else {
                    write!(f, "{:04}-{:02}", u16::from_be_bytes(self.year), self.month)
                }
            } else {
                write!(f, "{:04}", u16::from_be_bytes(self.year))
            }
        } else {
            write!(f, "unknown date")
        }
    }
}

impl FromRaw for Date {
    fn validate(&self) -> bool {
        const DAYS_PER_MONTH: [u8; 12] = [31, 28, 31, 30, 30, 30, 31, 31, 30, 31, 30, 31];
        if self.month > 12 {
            return false;
        }
        if self.day > DAYS_PER_MONTH[self.month as usize]
            && !(self.day == 29 && self.month == 2 && is_leap_year(u16::from_be_bytes(self.year)))
        {
            return false;
        }
        true
    }
}

impl ToRaw for Date {}

mod tests {
    use super::*;

    #[test]
    fn display_date() {
        let date = Date::new(2024, 8, 5).unwrap();
        assert_eq!(date.to_string(), "2024-08-05");
        let date = Date::new(1993, 1, 0).unwrap();
        assert_eq!(date.to_string(), "1993-01");
        let date = Date::new(85, 0, 0).unwrap();
        assert_eq!(date.to_string(), "0085");
    }

    #[test]
    fn date_cmp() {
        let date1 = Date::new(2024, 0, 0).unwrap();
        let date2 = Date::new(2024, 1, 0).unwrap();
        let date3 = Date::new(2024, 1, 1).unwrap();
        let date4 = Date::new(2024, 1, 2).unwrap();
        let date5 = Date::new(2024, 2, 1).unwrap();
        let date6 = Date::new(2025, 1, 1).unwrap();

        let date7 = Date::new(255, 1, 1).unwrap();
        let date8 = Date::new(256, 1, 1).unwrap();

        assert!(date1.to_raw() < date2.to_raw());
        assert!(date2.to_raw() < date3.to_raw());
        assert!(date3.to_raw() < date4.to_raw());
        assert!(date4.to_raw() < date5.to_raw());
        assert!(date5.to_raw() < date6.to_raw());

        assert!(date7.to_raw() < date8.to_raw());
    }
}
