use rusqlite::types::{FromSql, ToSqlOutput, ValueRef};

use super::SqlColumnInformation;
use super::parser::ParseError;

mod create;
mod param;
mod set;
pub use create::CreateSet;
pub use param::{ParamIterator, ParamSet};
pub use set::{ColumnIterator, ColumnSet};

// impl TryFrom<u8> for PayloadType {
//     type Error = ();

//     fn try_from(value: u8) -> Result<Self, Self::Error> {
//         match value {
//             x if x == PayloadType::None as u8 => Ok(PayloadType::None),
//             x if x == PayloadType::Score as u8 => Ok(PayloadType::Score),
//             x if x == PayloadType::Date as u8 => Ok(PayloadType::Date),
//             x if x == PayloadType::Time as u8 => Ok(PayloadType::Time),
//             x if x == PayloadType::DateTime as u8 => Ok(PayloadType::DateTime),
//             _ => Err(()),
//         }
//     }
// }

/**
 * Trait for an enum representing the different SqlColumns.
 *
 * Should be derived, so we can make sure that all enum variants are bitmasks of u8! -> see enumset
 */
pub trait SqlColumn {
    /// Column amount. Only up to 8 columns are possible.
    const SIZE: usize;
    // The column we look at currently. Must return a bitset with one bit set.
    fn into_u8(self) -> u8;
    // only one bit is set (guaranteed) as we use transmute! The representation MUST be u8 (or empty)!
    fn from_u8(val: u8) -> Self;

    fn name(&self) -> &'static str;
    fn info(&self) -> SqlColumnInformation;
}

// unsafe fn enum_from_u32(val: u32) -> Self {
//     // We put these in const fields so the branches they guard aren't generated even
//     // on -O0
//     #(const #const_field: bool =
//         #core::mem::size_of::<#name>() == #core::mem::size_of::<#int_type>();)*
//     match val {
//         // Every valid variant value has an explicit branch. If they get optimized out,
//         // great. If the representation has changed somehow, and they don't, oh well,
//         // there's still no UB.
//         #(#variant_value => #name::#variant_name,)*
//         // Helps hint to the LLVM that this is a transmute. Note that this branch is
//         // still unreachable.
//         #(x if #const_field => {
//             let x = x as #int_type;
//             *(&x as *const _ as *const #name)
//         })*
//         // Default case. Sometimes causes LLVM to generate a table instead of a simple
//         // transmute, but, oh well.
//         _ => #core::hint::unreachable_unchecked(),
//     }

// maybe use an enum dependent on the columns and such -> that is, column type etc it set in the enum.
// the mask would be an enum-set https://docs.rs/enumset/latest/enumset/
// param would want a specific enum for the set
pub trait ToSqlInsertionParam
where
    Self: Sized,
{
    const TABLE: &'static str;
    /**
     * SQL usually filters out all rows where comparisons are returning NULL.
     * However with this flag set, we allow NULL values in comparisons!
     */
    const PERMISSIVE_COMPARISON: bool = false;
    type Datapoint: SqlColumn;

    /**
     * Return the value of the specific datapoint.
     */
    fn param(&self, datapoint: Self::Datapoint) -> ToSqlOutput;

    /**
     * Parse a string to Self, returning a mask of all datapoints found/interpreted.
     */
    fn parse_default(text: &str) -> Option<(Self, ColumnSet<Self::Datapoint>)>;
    fn parse_with_mask(text: &str, mask: &ColumnSet<Self::Datapoint>) -> Option<Self>;

    /**
     * takes an iterator over ValueRef, same order as columns() generates.
     * However at some point, when associated const generics are allowed, disregard the iterator
     * and use fn create(data: [ValueRef<'_>; Self::Datapoint::SIZE])
     */
    fn create(data: CreateSet<'_, Self::Datapoint>) -> Option<Self>;

    fn columns() -> ColumnSet<Self::Datapoint> {
        ColumnSet::<Self::Datapoint>::all()
    }
}

#[cfg(test)]
mod tests {
    use crate::database::tag::{
        date::{Date, DateData},
        none::NoPayload,
    };

    use super::*;

    #[test]
    fn column_iterator() {
        assert_eq!(NoPayload::columns().iter().len(), 0);
        assert_eq!(NoPayload::columns().iter().next(), None);

        assert_eq!(Date::columns().size(), 3);
        let mut iter = Date::columns().iter();
        assert_eq!(iter.next(), Some(DateData::Year));
        assert_eq!(iter.next(), Some(DateData::Month));
        assert_eq!(iter.next(), Some(DateData::Day));
        assert_eq!(iter.next(), None);
    }
}
