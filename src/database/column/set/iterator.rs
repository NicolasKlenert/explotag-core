use std::marker::PhantomData;

use crate::database::column::SqlColumn;

use super::ColumnSet;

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
