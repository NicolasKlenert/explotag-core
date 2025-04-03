use rusqlite::types::ToSqlOutput;

use super::{ColumnIterator, ColumnSet, ToSqlInsertionParam};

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
