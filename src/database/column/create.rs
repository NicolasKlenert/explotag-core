use rusqlite::types::FromSql;

use crate::database::parser::ParseError;

use super::{ColumnSet, SqlColumn};

pub struct CreateSet<'r, T>
where
    T: SqlColumn,
{
    set: ColumnSet<T>,
    row: &'r rusqlite::Row<'r>,
}

impl<'r, T> CreateSet<'r, T>
where
    T: SqlColumn,
{
    pub fn new(set: ColumnSet<T>, row: &'r rusqlite::Row) -> Self {
        Self { set, row }
    }

    pub fn get<S: FromSql>(&self, column: T) -> Result<Option<S>, ParseError> {
        let res = match self.row.get_ref(column.name()).ok() {
            Some(val) => val,
            None => return Ok(None),
        };
        Ok(Some(
            S::column_result(res).map_err(|_| ParseError::InvalidPayload)?,
        ))
    }

    pub fn columns(&self) -> &ColumnSet<T> {
        &self.set
    }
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
