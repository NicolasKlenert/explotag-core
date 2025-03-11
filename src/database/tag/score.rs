use std::str::FromStr;

use super::FromRaw;
use super::ToRaw;

pub struct Score {
    score: u16,
}

impl FromStr for Score {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        todo!()
    }
}

impl FromRaw for Score {
    type Err = ();
    fn from_raw(blob: &[u8]) -> Result<Self, Self::Err> {
        if blob.len() != 2usize {
            Err(())
        } else {
            todo!()
        }
    }
}

impl ToRaw for Score {
    fn to_raw(&self) -> Vec<u8> {
        todo!()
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
impl ToRaw for Date {
    fn to_raw(&self) -> Vec<u8> {
        todo!()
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
impl ToRaw for Time {
    fn to_raw(&self) -> Vec<u8> {
        todo!()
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
impl ToRaw for DateTime {
    fn to_raw(&self) -> Vec<u8> {
        todo!()
    }
}
