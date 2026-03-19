use crate::{
    bind::{Bind, Binder},
    database::{
        column::{SimpleEnum, SqlColumnAffinity, SqlColumnInformation, ToSqlInsertionParam},
        statement::SqlStatement,
    },
    row::{FromRow, Row},
};

use super::{FromRaw, ToRaw};
use bytemuck::{AnyBitPattern, NoUninit};
use skillratings::glicko2::Glicko2Rating;
use std::{fmt::Display, num::ParseFloatError, str::FromStr};

#[derive(
    NoUninit,
    AnyBitPattern,
    Clone,
    Copy,
    Debug,
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
    explotag_macros::Bind,
)]
#[repr(C)]
pub struct Score {
    rating: f64,
    deviation: f64,
    volatility: f64,
}

impl Score {
    const INFO: [SqlColumnInformation; 3] = [
        SqlColumnInformation {
            name: "rating",
            affinity: SqlColumnAffinity::Real,
            nullable: false,
        },
        SqlColumnInformation {
            name: "deviation",
            affinity: SqlColumnAffinity::Real,
            nullable: true,
        },
        SqlColumnInformation {
            name: "volatility",
            affinity: SqlColumnAffinity::Real,
            nullable: true,
        },
    ];
}

impl Display for Score {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.rating)
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[repr(u8)]
pub enum ScoreData {
    Rating,
    Deviation,
    Volatility,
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
            rating,
            deviation,
            volatility,
        }
    }

    pub fn as_glicko_rating(self) -> Glicko2Rating {
        Glicko2Rating {
            rating: self.rating,
            deviation: self.deviation,
            volatility: self.volatility,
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

impl SimpleEnum for ScoreData {
    const SIZE: usize = 3;
    fn into_u8(self) -> u8 {
        self as u8
    }

    fn from_u8(val: u8) -> Self {
        unsafe { ::std::mem::transmute(val) }
    }
}

impl ToSqlInsertionParam for Score {
    const TABLE: &'static str = "scoretag";

    fn infos() -> &'static [SqlColumnInformation] {
        &Self::INFO
    }
    // type Column = ScoreData;

    // fn param(&self, column: Self::Column) -> rusqlite::types::ToSqlOutput {
    //     ToSqlOutput::Owned(rusqlite::types::Value::Real(match column {
    //         ScoreData::Rating => f64::from_be_bytes(self.rating),
    //         ScoreData::Deviation => f64::from_be_bytes(self.deviation),
    //         ScoreData::Volatility => f64::from_be_bytes(self.volatility),
    //     }))
    // }
}

impl<'a> Bind<SqlStatement<'a>> for &'a Score {
    fn bind(self, binder: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        self.rating.bind(binder);
        self.deviation.bind(binder);
        self.volatility.bind(binder);
    }
}

impl<R> FromRow<R> for Score
where
    R: Row<f64>,
{
    fn from_row(row: &R) -> Self {
        Self::construct(
            row.get(Self::INFO[0].name),
            row.get(Self::INFO[1].name),
            row.get(Self::INFO[2].name),
        )
    }
}

#[cfg(test)]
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
