use crate::database::{
    SqlColumnAffinity, SqlColumnInformation,
    column::{SqlColumn, ToSqlInsertionParam},
    parser::ParseError,
};

use super::{FromRaw, ToRaw};
use bytemuck::{AnyBitPattern, NoUninit};
use skillratings::glicko2::Glicko2Rating;
use std::{
    fmt::{Display, write},
    num::ParseFloatError,
    str::FromStr,
};

//TODO: this does not work, as the byte order of f64 is incorrect. Instead SQL Score is a wrapper around bytes ("in the correct order").
//TODO: we then decode the f64 when necessary. We also encode f64 when necessary.

#[derive(
    NoUninit, AnyBitPattern, Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize,
)]
#[repr(C)]
pub struct Score {
    rating: [u8; 8],
    deviation: [u8; 8],
    volatility: [u8; 8],
}

impl Display for Score {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", f64::from_be_bytes(self.rating))
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[repr(u8)]
pub enum ScoreData {
    Rating = 0b1,
    Deviation = 0b10,
    Volatility = 0b100,
}

impl Default for Score {
    fn default() -> Self {
        Self::construct(1500.0, 350.0, 0.06)
    }
}

impl Score {
    pub fn new() -> Self {
        Score::default()
    }

    pub fn with_rating(rating: f64) -> Self {
        Self::construct(rating, 350.0, 0.06)
    }

    pub fn construct(rating: f64, deviation: f64, volatility: f64) -> Self {
        Self {
            rating: rating.to_be_bytes(),
            deviation: deviation.to_be_bytes(),
            volatility: volatility.to_be_bytes(),
        }
    }

    pub fn as_glicko_rating(self) -> Glicko2Rating {
        Glicko2Rating {
            rating: f64::from_be_bytes(self.rating),
            deviation: f64::from_be_bytes(self.deviation),
            volatility: f64::from_be_bytes(self.volatility),
        }
    }
}

impl FromStr for Score {
    type Err = ParseFloatError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self::with_rating(s.parse()?))
        // Ok(Self::with_rating(
        //     s.parse::<f64>().map_err(|err| ParseError::InvalidPayload)?,
        // ))
    }
}

impl FromRaw for Score {
    fn validate(&self) -> bool {
        true
    }
}

impl ToRaw for Score {}

impl SqlColumn for ScoreData {
    const SIZE: usize = 3;

    fn name(&self) -> &'static str {
        match self {
            ScoreData::Rating => "rating",
            ScoreData::Deviation => "deviation",
            ScoreData::Volatility => "volatility",
        }
    }

    fn info(&self) -> SqlColumnInformation {
        match self {
            ScoreData::Rating => SqlColumnInformation {
                affinity: SqlColumnAffinity::Real,
                nullable: false,
            },
            ScoreData::Deviation => SqlColumnInformation {
                affinity: SqlColumnAffinity::Real,
                nullable: true,
            },
            ScoreData::Volatility => SqlColumnInformation {
                affinity: SqlColumnAffinity::Real,
                nullable: true,
            },
        }
    }

    fn into_u8(self) -> u8 {
        self as u8
    }

    fn from_u8(val: u8) -> Self {
        unsafe { ::std::mem::transmute(val) }
    }
}

impl ToSqlInsertionParam for Score {
    const TABLE: &'static str = "scoretag";
    type Datapoint = ScoreData;

    fn param(&self, datapoint: Self::Datapoint) -> rusqlite::types::ToSqlOutput {
        todo!()
    }

    fn parse_default(
        text: &str,
    ) -> Option<(Self, crate::database::column::ColumnSet<Self::Datapoint>)> {
        todo!()
    }

    fn parse_with_mask(
        text: &str,
        mask: &crate::database::column::ColumnSet<Self::Datapoint>,
    ) -> Option<Self> {
        todo!()
    }

    fn create(data: crate::database::column::CreateSet<'_, Self::Datapoint>) -> Option<Self> {
        todo!()
    }
}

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
        // struct Bytes<'a>(&'a [u8]);

        // impl std::fmt::Binary for Bytes<'_> {
        //     fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        //         write!(f, "[")?;
        //         for byte in self.0 {
        //             std::fmt::Binary::fmt(byte, f)?;
        //             write!(f, ",")?;
        //         }
        //         writeln!(f, "]")?;
        //         Ok(())
        //     }
        // }

        let score_1500 = Score::new();
        let score_1550 = Score::with_rating(1550.0);
        let score_1500_340_007 = Score::construct(1500.0, 340.0, 0.07);

        // println!("{:08b}", Bytes(bytemuck::bytes_of(&1u16)));
        // println!("{:08b}", Bytes(score_1500.to_raw()));
        // println!("{:08b}", Bytes(score_1550.to_raw()));
        assert!(score_1500.to_raw() < score_1550.to_raw());
        assert!(score_1500_340_007.to_raw() < score_1500.to_raw());
    }
}
