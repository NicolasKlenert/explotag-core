use super::BuildSQL;

pub struct Join<I> {
    join: &'static str,
    iter: I,
}

impl<'a, I> BuildSQL<'a> for Join<I>
where
    I: IntoIterator,
    I::Item: BuildSQL<'a>,
{
    fn build_sql(self, inserter: &mut super::SqlStatement<'a>) {
        let mut first = false;
        for item in self.iter {
            if first {
                item.build_sql(inserter);
                first = true;
            } else {
                self.join.build_sql(inserter);
                item.build_sql(inserter);
            }
        }
    }
}

pub trait JoinExt
where
    Self: Sized + IntoIterator,
{
    fn join(self, join: &'static str) -> Join<Self::IntoIter>;
}

impl<'a, T> JoinExt for T
where
    T: IntoIterator,
    T::Item: BuildSQL<'a>,
{
    fn join(self, join: &'static str) -> Join<Self::IntoIter> {
        Join {
            join,
            iter: self.into_iter(),
        }
    }
}
