use std::str::FromStr;

use super::FromRaw;

pub struct Score {}

impl FromStr for Score {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        todo!()
    }
}

impl FromRaw for Score {
    type Err = ();
    fn from_raw(blob: &[u8]) -> Result<Self, Self::Err> {
        if blob.len() != 4usize {
            Err(())
        } else {
            todo!()
        }
    }
}

// temporarily here
pub struct Date {}
impl FromStr for Date {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        todo!()
    }
}
impl FromRaw for Date {
    type Err = ();
    fn from_raw(blob: &[u8]) -> Result<Self, Self::Err> {
        if blob.len() != 4usize {
            Err(())
        } else {
            todo!()
        }
    }
}
pub struct Time {}
impl FromStr for Time {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        todo!()
    }
}
impl FromRaw for Time {
    type Err = ();
    fn from_raw(blob: &[u8]) -> Result<Self, Self::Err> {
        if blob.len() != 4usize {
            Err(())
        } else {
            todo!()
        }
    }
}
pub struct DateTime {}
impl FromStr for DateTime {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        todo!()
    }
}
impl FromRaw for DateTime {
    type Err = ();
    fn from_raw(blob: &[u8]) -> Result<Self, Self::Err> {
        if blob.len() != 4usize {
            Err(())
        } else {
            todo!()
        }
    }
}
