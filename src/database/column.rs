use rusqlite::types::{FromSql, ToSqlOutput, ValueRef};

use super::parser::ParseError;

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
where Self: Sized,
{
    const SIZE: u8;
    fn into_u8(self) -> u8;
    fn from_u8(_: u8) -> Self;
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
    // const COLUMNS: [SqlColumnInformation; SELF::SIZE];
    // workaround is a method column() and an enum:
    type Column: SimpleEnum;

    /**
     * Return the value linked to a specific column.
     */
    fn param(&self, datapoint: Self::Column) -> ToSqlOutput;
    
    /**
     * Returns the column information.
     */
    fn info(column: Self::Column) -> SqlColumnInformation;

    fn columns() -> impl ExactSizeIterator<Item = Self::Column>{
        (0..Self::Column::SIZE).map(|index| Self::Column::from_u8(index))
    }
    fn infos() -> impl ExactSizeIterator<Item = SqlColumnInformation>{
        Self::columns().map(|col| Self::info(col))
    }
    fn names() -> impl ExactSizeIterator<Item = &'static str>{
        Self::infos().map(|info| info.name)
    }
    fn params(&self) -> impl ExactSizeIterator<Item = ToSqlOutput>{
        Self::columns().map(|col| self.param(col))
    }
}

pub trait DynamicSqlParam
where Self: Sized,
{
    fn tablename(&self) -> &'static str;
    fn size(&self) -> usize;
    fn is_empty(&self) -> bool {
        self.size() == 0
    }
    fn permissive_comparison(&self) -> bool;

    fn infos(&self) -> impl ExactSizeIterator<Item = SqlColumnInformation>;
    fn names(&self) -> impl ExactSizeIterator<Item = &'static str>;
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

    fn names(&self) -> impl ExactSizeIterator<Item = &'static str> {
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
