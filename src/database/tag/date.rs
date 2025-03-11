use std::{fmt::Display, str::FromStr};

use bytemuck::{AnyBitPattern, NoUninit};

use super::FromRaw;

#[derive(NoUninit, AnyBitPattern, Clone, Copy)]
#[repr(C)]
pub struct Date {
    #[cfg(target_endian = "little")]
    year: u16,
    #[cfg(target_endian = "little")]
    month: u8,
    #[cfg(target_endian = "little")]
    day: u8,

    #[cfg(target_endian = "big")]
    day: u8,
    #[cfg(target_endian = "big")]
    month: u8,
    #[cfg(target_endian = "big")]
    year: u16,
}

pub const fn is_leap_year(year: u16) -> bool {
    let d = if year % 100 == 0 { 15 } else { 3 };
    year & d == 0
}

impl Date {
    /**
     * Create a new date. Checks if the date is valid. Value of 0 is interpreted as unknown.
     */
    pub fn new(year: u16, month: u8, day: u8) -> Result<Self, ()> {
        const DAYS_PER_MONTH: [u8; 12] = [31, 28, 31, 30, 30, 30, 31, 31, 30, 31, 30, 31];
        if month > 12 {
            return Err(());
        }
        if day > DAYS_PER_MONTH[month as usize] && !(day == 29 && month == 2 && is_leap_year(year))
        {
            return Err(());
        }

        Ok(Date { year, month, day })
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
        if self.year != 0 {
            if self.month != 0 {
                if self.day != 0 {
                    write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
                } else {
                    write!(f, "{:04}-{:02}", self.year, self.month)
                }
            } else {
                write!(f, "{:04}", self.year)
            }
        } else {
            write!(f, "unknown date")
        }
    }
}

impl FromRaw for Date {
    fn validate(&self) -> bool {
        todo!()
    }
}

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

        assert!(bytemuck::bytes_of(&date1) < bytemuck::bytes_of(&date2));
        assert!(bytemuck::bytes_of(&date2) < bytemuck::bytes_of(&date3));
        assert!(bytemuck::bytes_of(&date3) < bytemuck::bytes_of(&date4));
        assert!(bytemuck::bytes_of(&date4) < bytemuck::bytes_of(&date5));
        assert!(bytemuck::bytes_of(&date5) < bytemuck::bytes_of(&date6));
    }
}
