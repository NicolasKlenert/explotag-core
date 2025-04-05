use std::marker::PhantomData;

use rusqlite::types::FromSql;

use super::SqlColumn;

pub struct CreateSet<'r, T>
where
    T: SqlColumn,
{
    row: &'r rusqlite::Row<'r>,
    phantom: PhantomData<T>,
}

impl<'r, T> CreateSet<'r, T>
where
    T: SqlColumn,
{
    pub fn new(row: &'r rusqlite::Row) -> Self {
        Self {
            row,
            phantom: PhantomData {},
        }
    }

    pub fn get<S: FromSql>(&self, column: T) -> Option<S> {
        let res = self.row.get_ref(column.name()).ok()?;
        S::column_result(res).ok()
    }

    pub fn size(&self) -> usize {
        T::SIZE
    }

    pub fn is_empty(&self) -> bool {
        T::SIZE == 0
    }

    // pub fn columns(&self) -> &ColumnSet<T> {
    //     &self.set
    // }
}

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
