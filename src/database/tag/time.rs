use super::{FromRaw, ToRaw};
use bytemuck::{AnyBitPattern, NoUninit};
use std::{fmt::Display, str::FromStr};

#[derive(NoUninit, AnyBitPattern, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Time {}
// impl FromStr for Time {
//     type Err = ();

//     fn from_str(s: &str) -> Result<Self, Self::Err> {
//         todo!()
//     }
// }
impl FromRaw for Time {
    fn validate(&self) -> bool {
        todo!()
    }
}
impl ToRaw for Time {}
