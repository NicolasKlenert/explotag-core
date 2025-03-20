use super::{FromRaw, ToRaw};
use bytemuck::{AnyBitPattern, NoUninit};
use std::{fmt::Display, str::FromStr};

#[derive(NoUninit, AnyBitPattern, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct DateTime {}
// impl FromStr for DateTime {
//     type Err = ();

//     fn from_str(s: &str) -> Result<Self, Self::Err> {
//         todo!()
//     }
// }
impl FromRaw for DateTime {
    fn validate(&self) -> bool {
        todo!()
    }
}
impl ToRaw for DateTime {}
