use std::marker::PhantomData,

/// Simple Iterator counting upwards.
pub struct ColumnIterator<T> {
    current: u8,
    max: u8,
    phantom: PhantomData<T>,
}

impl<T> Iterator for ColumnIterator<T> 
where T: SqlColumn
{
    type Item = T::Datapoint;
    fn next(&mut self) -> Option<Self::Item>{
        if self.current >= self.max {
            return None;
        }
        let index = self.current;
        self.current += 1;
        Some(T::column(index))
    }
}