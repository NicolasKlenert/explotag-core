use super::BuildSQL;

/**
 * Simple struct implementing BuildSql by calling it for all its items.
 */
pub struct Stack<I> {
    iter: I,
}

impl<'a, I> BuildSQL<'a> for Stack<I>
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

pub trait StackExt
where
    Self: Sized + IntoIterator,
{
    fn stack(self) -> Stack<Self::IntoIter>;
}

impl<'a, T> StackExt for T
where
    T: IntoIterator,
    T::Item: BuildSQL<'a>,
{
    fn stack(self) -> Stack<Self::IntoIter> {
        Stack {
            iter: self.into_iter(),
        }
    }
}
