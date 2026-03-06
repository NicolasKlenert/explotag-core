use std::{default, fmt::Display, marker::PhantomData};

use rusqlite::types::ToSqlOutput;

// mod create;
// mod param;
// mod set;
// pub use create::CreateSet;
// pub use param::{ParamIterator, ParamSet};
// pub use set::{ColumnIterator, ColumnSet};

/**
 * This is different to SqlType, as null can not be an affinity
 */
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum SqlColumnAffinity {
    Text,
    Integer,
    Real,
    Blob,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlColumnInformation {
    pub name: &'static str,
    pub affinity: SqlColumnAffinity,
    pub nullable: bool,
}

impl SqlColumnInformation {
    pub fn to_sql(&self) -> &'static str {
        if self.nullable {
            match self.affinity {
                SqlColumnAffinity::Text => "TEXT",
                SqlColumnAffinity::Integer => "INTEGER",
                SqlColumnAffinity::Real => "REAL",
                SqlColumnAffinity::Blob => "BLOB",
            }
        } else {
            match self.affinity {
                SqlColumnAffinity::Text => "TEXT NOT NULL",
                SqlColumnAffinity::Integer => "INTEGER NOT NULL",
                SqlColumnAffinity::Real => "REAL NOT NULL",
                SqlColumnAffinity::Blob => "BLOB NOT NULL",
            }
        }
    }
}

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
#[deprecated]
pub trait BitMaskEnum {
    // The column we look at currently. Must return a bitset with one bit set.
    fn into_u8(self) -> u8;
    // only one bit is set (guaranteed) as we use transmute! The representation MUST be u8 (or empty)!
    fn from_u8(val: u8) -> Self;
}

/**
 * Trait for an enum representing the different SqlColumns.
 */
#[deprecated]
pub trait SqlColumn {
    fn name(&self) -> &'static str;
    fn info(&self) -> SqlColumnInformation;
}

/**
 * Contiguos simple enum from 0..n without any fields.
 *
 * Default implementations assumes empty enum representing exactly 1 column.
 */
pub trait SimpleEnum
where
    Self: Sized,
{
    const SIZE: usize;
    fn into_u8(self) -> u8;
    fn from_u8(_: u8) -> Self;

    fn iter() -> impl ExactSizeIterator<Item = Self> {
        (0..Self::SIZE as u8).map(Self::from_u8)
    }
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

/// Sequence can be seen as a RandomAccessIterator where the Items are not consumed.
pub trait Sequence {
    type Item: ?Sized;
    type Index: SimpleEnum;
    fn get(&self, index: Self::Index) -> &Self::Item;

    fn len(&self) -> usize {
        Self::Index::SIZE as usize
    }
    fn iter(&self) -> impl ExactSizeIterator<Item = &Self::Item> {
        Self::Index::iter().map(|index| self.get(index))
    }
}

/// Wrapper to make an array to a Sequence given some SimpleEnum
///
/// Limitatin: N can not (yet) be implied by Enum::SIZE.
pub struct SequenceArray<E, T, const N: usize>
where
    E: SimpleEnum,
{
    arr: [T; N],
    phantom: PhantomData<E>,
}

impl<E, T, const N: usize> From<[T; N]> for SequenceArray<E, T, N>
where
    E: SimpleEnum,
{
    fn from(value: [T; N]) -> Self {
        SequenceArray::new(value)
    }
}

impl<E, T, const N: usize> SequenceArray<E, T, N>
where
    E: SimpleEnum,
{
    pub const fn new(arr: [T; N]) -> Self {
        Self {
            arr,
            phantom: PhantomData {},
        }
    }
}

impl<E, T, const N: usize> IntoIterator for SequenceArray<E, T, N>
where
    E: SimpleEnum,
{
    type Item = T;
    type IntoIter = <[T; N] as IntoIterator>::IntoIter;

    fn into_iter(self) -> Self::IntoIter {
        self.arr.into_iter()
    }
}

impl<E, T, const N: usize> Sequence for SequenceArray<E, T, N>
where
    E: SimpleEnum,
{
    type Item = T;
    type Index = E;

    fn get(&self, index: Self::Index) -> &Self::Item {
        &self.arr[index.into_u8() as usize]
    }
}

/// Names is a sequence of str. It implements the Display method.
#[derive(Debug)]
pub struct Names<P: ?Sized> {
    phantom: PhantomData<P>,
}

impl<P> Default for Names<P> {
    fn default() -> Self {
        Self {
            phantom: Default::default(),
        }
    }
}

impl<P> Sequence for Names<P>
where
    P: ToSqlInsertionParam,
{
    type Item = &'static str;
    type Index = P::Column;

    fn get(&self, index: Self::Index) -> &Self::Item {
        todo!()
        // P::info(index).name
    }
}

impl<P> Display for Names<P>
where
    P: ToSqlInsertionParam,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for i in 0..P::Column::SIZE as u8 {
            let column = P::Column::from_u8(i);
            if i != 0u8 {
                write!(f, ", ")?;
            }
            write!(f, "{}", P::info(column).name)?;
        }
        Ok(())
    }
}

/**
 * Instead of having an enum, we save column informatin inside this one, so we need no SqlColumn datapoint...
 */
pub trait ToSqlInsertionParam
where
    Self: Sized,
{
    /// Table Name
    const TABLE: &'static str;

    /**
     * SQL usually filters out all rows where comparisons are returning NULL.
     * However with this flag set, we allow NULL values in comparisons!
     */
    const PERMISSIVE_COMPARISON: bool = false;

    // const generics in traits are currently not possible. Otherwise we would like:
    // const SIZE: usize;
    // const COLUMNS: [SqlColumnInformation; Self::SIZE];

    // workaround is a method column() and an enum:
    type Column: SimpleEnum;

    // TODO: Theses structures do not implement Display trait. However it is necessary for our use case.
    // TODO: instead of the display trait, a "consuming" Display trait would be fine as well,
    // TODO: however the whole ecosystem does only work on the Display trait.
    // TODO: Thus, names should return a "Signal" (generating Collection) and "Join" should be an extension to Signals (or we implement Display on Signal itself...)
    fn columns() -> impl ExactSizeIterator<Item = Self::Column> {
        Self::Column::iter()
    }

    /// Return the column information
    fn infos() -> &'static impl Sequence<Item = SqlColumnInformation, Index = Self::Column>;

    // fn names() -> &'static impl Sequence<Item: Display, Index = Self::Column> {
    //     Self::infos()
    // }

    // Return the value linked to the columns
    fn params(&self) -> impl ExactSizeIterator<Item = ToSqlOutput> {
        Self::columns().map(|col| self.param(col))
    }
}

pub trait DynamicSqlParam
where
    Self: Sized,
{
    fn tablename(&self) -> &'static str;
    fn size(&self) -> usize;
    fn is_empty(&self) -> bool {
        self.size() == 0
    }
    fn permissive_comparison(&self) -> bool;

    fn infos(&self) -> impl ExactSizeIterator<Item = SqlColumnInformation>;
    fn names(&self) -> impl Display;
    fn params(&self) -> impl ExactSizeIterator<Item = ToSqlOutput>;
    // fn create(??) -> Option<Self> (Convert from ValueRef or so (SQL Row) to this data type)
}

// GOAL: FromSql and BuildSQL should be automatically implemented for SqlParam (maybe even DynamicSqlParam?)
impl<T: ToSqlInsertionParam> DynamicSqlParam for T {
    fn tablename(&self) -> &'static str {
        Self::TABLE
    }

    fn size(&self) -> usize {
        T::Column::SIZE as usize
    }

    fn is_empty(&self) -> bool {
        T::Column::SIZE == 0
    }

    fn permissive_comparison(&self) -> bool {
        Self::PERMISSIVE_COMPARISON
    }

    fn infos(&self) -> impl ExactSizeIterator<Item = SqlColumnInformation> {
        T::infos()
    }

    fn names(&self) -> impl Display {
        T::names()
    }

    fn params(&self) -> impl ExactSizeIterator<Item = ToSqlOutput> {
        T::params(&self)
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
        // assert_eq!(NoPayload::new().columns().len(), 0);
        assert_eq!(NoPayload::columns().next(), None);

        // assert_eq!(Date::new(2024,1,1).unwrap().columns().size(), 3);
        let mut iter = Date::columns();
        assert_eq!(iter.next(), Some(DateData::Year));
        assert_eq!(iter.next(), Some(DateData::Month));
        assert_eq!(iter.next(), Some(DateData::Day));
        assert_eq!(iter.next(), None);
    }
}
