use super::BuildSQL;

/**
 * Simple struct implementing BuildSql by calling it for all its items.
 */
pub struct Plain<I> {
    iter: I,
}

impl<'a, I> BuildSQL<'a> for Plain<I>
where
    I: IntoIterator,
    I::Item: BuildSQL<'a>,
{
    fn build_sql(self, inserter: &mut super::SqlStatement<'a>) {
        for item in self.iter {
            item.build_sql(inserter);
        }
    }
}

pub trait PlainExt
where
    Self: Sized + IntoIterator,
{
    fn plain(self) -> Plain<Self::IntoIter>;
}

impl<'a, T> PlainExt for T
where
    T: IntoIterator,
    T::Item: BuildSQL<'a>,
{
    fn plain(self) -> Plain<Self::IntoIter> {
        Plain {
            iter: self.into_iter(),
        }
    }
}
