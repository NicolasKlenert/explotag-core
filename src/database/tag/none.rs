use super::{FromRaw, ToRaw};
use bytemuck::{AnyBitPattern, NoUninit};
use std::{fmt::Display, str::FromStr};

#[derive(NoUninit, AnyBitPattern, Clone, Copy, Default, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct NoPayload {}

impl NoPayload {
    pub fn new() -> Self {
        Self::default()
    }
}
impl FromRaw for NoPayload {
    fn validate(&self) -> bool {
        true
    }
}
impl ToRaw for NoPayload {}
