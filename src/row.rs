pub trait Row<T> {
    fn get(&self, name: &'static str) -> T;
}

pub trait FromRow<R> {
    /// We assume the function to be infallible IF the row contains the correct data.
    /// If the row contains not enough or invalid data, this function should panic.
    fn from_row(row: &R) -> Self;
}

impl<T> Row<T> for rusqlite::Row<'_>
where
    T: rusqlite::types::FromSql,
{
    fn get(&self, name: &'static str) -> T {
        self.get(name).unwrap()
    }
}
