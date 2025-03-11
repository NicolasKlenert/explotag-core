use super::{FromRaw, ToRaw};
use bytemuck::{AnyBitPattern, NoUninit};
use std::str::FromStr;

#[derive(NoUninit, AnyBitPattern, Clone, Copy)]
#[repr(C)]
pub struct Score {
    #[cfg(target_endian = "little")]
    rating: f64,
    #[cfg(target_endian = "little")]
    deviation: f64,
    #[cfg(target_endian = "little")]
    volatility: f64,

    #[cfg(target_endian = "big")]
    volatility: f64,
    #[cfg(target_endian = "big")]
    deviation: f64,
    #[cfg(target_endian = "big")]
    rating: f64,
}

impl Default for Score {
    fn default() -> Self {
        Self {
            rating: 1500.0,
            deviation: 350.0,
            volatility: 0.06,
        }
    }
}

impl Score {
    pub fn new() -> Self {
        Score::default()
    }

    pub fn with_rating(rating: f64) -> Self {
        Self {
            rating,
            deviation: 350.0,
            volatility: 0.06,
        }
    }

    pub fn construct(rating: f64, deviation: f64, volatility: f64) -> Self {
        Self {
            rating,
            deviation,
            volatility,
        }
    }
}

impl FromStr for Score {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        todo!()
    }
}

impl FromRaw for Score {
    fn validate(&self) -> bool {
        true
    }
}

impl ToRaw for Score {}

mod tests {
    use super::*;

    #[test]
    fn display_date() {
        // let date = Date::new(2024, 8, 5).unwrap();
        // assert_eq!(date.to_string(), "2024-08-05");
        // let date = Date::new(1993, 1, 0).unwrap();
        // assert_eq!(date.to_string(), "1993-01");
        // let date = Date::new(85, 0, 0).unwrap();
        // assert_eq!(date.to_string(), "0085");
    }

    #[test]
    fn date_cmp() {
        struct Bytes<'a>(&'a [u8]);

        impl std::fmt::Binary for Bytes<'_> {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "[")?;
                for byte in self.0 {
                    std::fmt::Binary::fmt(byte, f)?;
                    write!(f, ",")?;
                }
                writeln!(f, "]")?;
                Ok(())
            }
        }

        let score_1500 = Score::new();
        let score_1550 = Score::with_rating(1550.0);
        let score_1500_340_007 = Score::construct(1500.0, 340.0, 0.07);

        println!("{:08b}", Bytes(bytemuck::bytes_of(&1.0f64)));
        println!("{:08b}", Bytes(bytemuck::bytes_of(&1500.0f64)));
        println!("{:08b}", Bytes(bytemuck::bytes_of(&1550.0f64)));

        println!("{:08b}", Bytes(score_1500.to_raw()));
        println!("{:08b}", Bytes(score_1550.to_raw()));
        assert!(score_1500.to_raw() < score_1550.to_raw());
        assert!(score_1500_340_007.to_raw() < score_1500.to_raw());
    }
}
