use std::str::FromStr;

use super::FromRaw;
use bytemuck::{AnyBitPattern, NoUninit};

#[derive(NoUninit, AnyBitPattern, Clone, Copy)]
#[repr(C)]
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
    fn validate(&self) -> bool {
        todo!()
    }
}

// temporarily here
#[derive(NoUninit, AnyBitPattern, Clone, Copy)]
#[repr(C)]
pub struct Time {}
impl FromStr for Time {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        todo!()
    }
}
impl FromRaw for Time {
    fn validate(&self) -> bool {
        todo!()
    }
}
#[derive(NoUninit, AnyBitPattern, Clone, Copy)]
#[repr(C)]
pub struct DateTime {}
impl FromStr for DateTime {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        todo!()
    }
}
impl FromRaw for DateTime {
    fn validate(&self) -> bool {
        todo!()
    }
}

#[derive(NoUninit, AnyBitPattern, Clone, Copy, Default)]
#[repr(C)]
pub struct NoPayload {}

impl NoPayload {
    pub fn new() -> Self {
        Self::default()
    }
}
