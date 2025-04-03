use std::{
    fmt::{Display, Formatter},
    marker::PhantomData,
};

mod iterator;
pub use iterator::ColumnIterator;

use super::{param::ParamSet, SqlColumn, ToSqlInsertionParam};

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
