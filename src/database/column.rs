use std::{
    fmt::{Display, Formatter, Write},
    marker::PhantomData,
};

use rusqlite::types::{FromSql, ToSqlOutput, ValueRef};

use super::SqlColumnInformation;
use super::{parser::ParseError, statement::SqlStatement};

/**
 * Set of columns. We do not use const generics, as traits are not yet able to have them.
 */
#[derive(PartialEq, Eq)]
pub struct ColumnSet<T> {
    set: u8,
    phantom: PhantomData<T>,
}

impl<T> ColumnSet<T>
where
    T: SqlColumn,
{
    pub const fn empty() -> Self {
        Self {
            set: 0u8,
            phantom: PhantomData,
        }
    }

    const fn set_all_bits(size: usize) -> u8 {
        match size {
            0 => 0b0,
            1 => 0b1,
            2 => 0b11,
            3 => 0b111,
            4 => 0b1111,
            5 => 0b11111,
            6 => 0b111111,
            7 => 0b1111111,
            8 => 0b11111111,
            _ => unreachable!(),
        }
    }

    pub const fn all() -> Self {
        Self {
            set: Self::set_all_bits(T::SIZE),
            phantom: PhantomData,
        }
    }

    pub fn only(column: T) -> Self {
        Self {
            set: column.into_u8(),
            phantom: PhantomData,
        }
    }

    pub fn size(&self) -> usize {
        T::SIZE
    }

    pub fn len(&self) -> usize {
        self.set.count_ones() as usize
    }

    pub fn is_empty(&self) -> bool {
        self.set == 0
    }

    pub fn clear(&mut self) {
        self.set = 0;
    }

    pub fn contains(&self, column: T) -> bool {
        (self.set & column.into_u8()) != 0
    }

    pub fn iter(&self) -> ColumnIterator<T> {
        self.into_iter()
    }

    pub fn param<V>(self, value: &V) -> ParamSet<V>
    where
        V: ToSqlInsertionParam<Datapoint = T>,
    {
        ParamSet::new(self, value)
    }

    pub fn names(self) -> impl Iterator<Item = &'static str> {
        self.into_iter().map(|column| column.name())
    }
}

impl<T> Clone for ColumnSet<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for ColumnSet<T> {}

impl<T> IntoIterator for ColumnSet<T>
where
    T: SqlColumn,
{
    type Item = <ColumnIterator<T> as Iterator>::Item;
    type IntoIter = ColumnIterator<T>;

    fn into_iter(self) -> Self::IntoIter {
        ColumnIterator::new(self)
    }
}

impl<T> IntoIterator for &ColumnSet<T>
where
    T: SqlColumn,
{
    type Item = <ColumnIterator<T> as Iterator>::Item;
    type IntoIter = ColumnIterator<T>;

    fn into_iter(self) -> Self::IntoIter {
        ColumnIterator::new(*self)
    }
}

impl<T: SqlColumn> Default for ColumnSet<T> {
    fn default() -> Self {
        Self::empty()
    }
}

impl<T: SqlColumn> From<T> for ColumnSet<T> {
    fn from(t: T) -> Self {
        ColumnSet::only(t)
    }
}

impl<T: SqlColumn + std::fmt::Debug> std::fmt::Debug for ColumnSet<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        let mut is_first = true;
        // Note: We don't use `.debug_struct` to avoid splitting lines when using `{:x}`
        f.write_str("ColumnSet(")?;
        for v in self.iter() {
            if !is_first {
                f.write_str(" | ")?;
            }
            is_first = false;
            v.fmt(f)?;
        }

        f.write_str(")")?;
        Ok(())
    }
}

impl<T: SqlColumn + Display> Display for ColumnSet<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        let mut is_first = true;
        for v in self.iter() {
            if !is_first {
                f.write_str(" | ")?;
            }
            is_first = false;
            v.fmt(f)?;
        }
        Ok(())
    }
}

//TODO BitAnd, BitOr, BitXor, Not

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

// impl<T> ConcatString for ColumnSet<T>
// where
//     T: SqlColumn,
// {
//     fn concat_string(&self, text: &mut String) {
//         todo!()
//         // #[allow(clippy::comparison_chain)]
//         // if self.size() == 1 {
//         //     text.push_str(self.next().unwrap().name());
//         // } else if self.size() > 1 {
//         //     text.push('(');
//         //     text.push_str(self.next().unwrap().name());
//         //     for column in self {
//         //         text.push(',');
//         //         text.push_str(column.name());
//         //     }
//         //     text.push(')');
//         // }
//     }

//     fn concat_len(&self) -> usize {
//         self.size()
//     }
// }

pub struct ColumnIterator<T> {
    set: u8,
    counter: usize,
    phantom: PhantomData<T>,
}

impl<T: SqlColumn> ColumnIterator<T> {
    pub fn new(set: ColumnSet<T>) -> Self {
        Self {
            set: set.set,
            counter: 0,
            phantom: PhantomData,
        }
    }

    // pub fn param<V>(self, value: &V) -> ParamIterator<V>
    // where
    //     V: ToSqlInsertionParam<Datapoint = T>,
    // {
    //     ParamIterator::new(self, value)
    // }

    // pub fn append_string(mut self, text: &mut String) {
    //     #[allow(clippy::comparison_chain)]
    //     if self.iter.len() == 1 {
    //         text.push_str(self.next().unwrap().name());
    //     } else if self.iter.len() > 1 {
    //         text.push('(');
    //         text.push_str(self.next().unwrap().name());
    //         for column in self {
    //             text.push(',');
    //             text.push_str(column.name());
    //         }
    //         text.push(')');
    //     }
    // }

    // we consume self, to this can not be a Display implementation
    // #[allow(clippy::inherent_to_string)]
    // pub fn to_string(mut self) -> String {
    //     let mut text = String::new();
    //     self.append_string(&mut text);
    //     text
    // }

    // pub fn sql_upsert(self, text: &mut String) {
    //     if self.len() == 0 {
    //         text.push_str("NOTHING");
    //     } else {
    //         text.push_str("UPDATE SET");
    //         for column in self {
    //             text.push(' ');
    //             text.push_str(column.name());
    //             text.push_str(" = excluded.");
    //             text.push_str(column.name());
    //             text.push_str(", ");
    //         }
    //         text.pop();
    //         text.pop();
    //     }
    //     text.push(';');
    // }
}

impl<T: SqlColumn> Iterator for ColumnIterator<T> {
    type Item = T;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if self.counter == T::SIZE {
                return None;
            } else if (1 << self.counter) & self.set == 0 {
                self.counter += 1;
                continue;
            } else {
                let res = T::from_u8(1 << self.counter);
                self.counter += 1;
                return Some(res);
            }
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (T::SIZE - self.counter, Some(T::SIZE - self.counter))
    }
}

impl<T: SqlColumn> ExactSizeIterator for ColumnIterator<T> {}

pub struct ParamSet<'v, V>
where
    V: ToSqlInsertionParam,
{
    set: ColumnSet<V::Datapoint>,
    value: &'v V,
}

impl<'v, V: ToSqlInsertionParam> ParamSet<'v, V> {
    pub fn new(set: ColumnSet<V::Datapoint>, value: &'v V) -> Self {
        Self { set, value }
    }

    pub fn iter(&self) -> ParamIterator<'v, V> {
        ParamIterator {
            iter: self.set.iter(),
            value: self.value,
        }
    }

    pub fn sql(mut self, inserter: &mut SqlStatement<'v>) {
        // inserter.insert_char(' ');
        // #[allow(clippy::comparison_chain)]
        // if self.len() == 1 {
        //     inserter.insert_one("?", self.next().unwrap());
        // } else if self.len() > 1 {
        //     inserter.insert_char('(');
        //     inserter.insert_one("?", self.next().unwrap());
        //     for v in self {
        //         inserter.insert_one(",?", v);
        //     }
        //     inserter.insert_char(')');
        // }
        todo!()
    }
}

pub struct ParamIterator<'v, V>
where
    V: ToSqlInsertionParam,
{
    iter: ColumnIterator<V::Datapoint>,
    value: &'v V,
}

impl<'v, V: ToSqlInsertionParam> Iterator for ParamIterator<'v, V> {
    type Item = ToSqlOutput<'v>;

    fn next(&mut self) -> Option<Self::Item> {
        Some(self.value.param(self.iter.next()?))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.iter.size_hint()
    }
}

// impl<V: ToSqlInsertionParam> ExactSizeIterator for ParamSet<'_, V> {}

// pub struct CreateIterator<'r, T>
// where
//     T: SqlColumn,
// {
//     // iter: ColumnIterator<T>,
//     row: &'r rusqlite::Row<'r>,
// }

// impl<'r, T> CreateIterator<'r, T>
// where
//     T: SqlColumn,
// {
//     // pub fn new(iter: ColumnIterator<T>, row: &'r rusqlite::Row) -> Self {
//     //     Self { iter, row }
//     // }

//     pub fn next_convert<S: FromSql>(&mut self) -> Result<S, ParseError> {
//         S::column_result(self.next().ok_or(ParseError::InvalidPayload)?)
//             .map_err(|_| ParseError::InvalidPayload)
//     }
// }

// impl<'r, T> Iterator for CreateIterator<'r, T>
// where
//     T: SqlColumn,
// {
//     type Item = ValueRef<'r>;

//     fn next(&mut self) -> Option<Self::Item> {
//         // unwrap is fine as name of column MUST be correct
//         Some(self.row.get_ref_unwrap(self.iter.next()?.name()))
//     }

//     fn size_hint(&self) -> (usize, Option<usize>) {
//         self.iter.size_hint()
//     }
// }

// impl<T: SqlColumn> ExactSizeIterator for CreateIterator<'_, T> {}

/**
 * Trait for an enum representing the different SqlColumns.
 *
 * Should be derived, so we can make sure that all enum variants are bitmasks of u8! -> see enumset
 */
pub trait SqlColumn {
    const SIZE: usize;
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

    // takes an iterator over ValueRef, same order columns();
    // fn create(iter: CreateIterator<'_, Self::Datapoint>) -> Result<Self, ParseError>;

    fn columns() -> ColumnSet<Self::Datapoint> {
        ColumnSet::<Self::Datapoint>::all()
    }

    // /**
    //  * Returns an iterator containting the values of all datapoints in order.
    //  *
    //  *
    //  */
    // fn params(&self) -> impl ExactSizeIterator<Item = impl ToSql> {
    //     Self::columns().map(|datapoint| self.param(datapoint))
    // }

    // fn params_with_mask(
    //     &self,
    //     mask: EnumSet<Self::Datapoint>,
    // ) -> impl ExactSizeIterator<Item = impl ToSql> {
    //     Self::columns_with_mask(mask).map(|datapoint| self.param(datapoint))
    // }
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
