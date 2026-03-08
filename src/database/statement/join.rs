use std::fmt::Display;

use crate::{
    bind::{Bind, Binder},
    database::column::{Sequence, SimpleEnum},
};

pub struct Join<S> {
    seq: S,
}

impl<S> Display for Join<S>
where
    S: Sequence,
    S::Item: Display,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut first = true;
        for item in self.seq.iter() {
            if first {
                first = false;
                write!(f, "{}", item)?;
            } else {
                write!(f, ", ")?;
                write!(f, "{}", item)?;
            }
        }
        Ok(())
    }
}

// impl<B, S> Bind<B> for Join<S>
// where
//     B: Binder,
//     S: Sequence,
//     S::Item: Bind<B>,
// {
//     fn bind(self, binder: &mut B)
//     where
//         Self: Sized,
//     {
//         // binder.write_str("(");
//         let mut first = true;
//         for item in self.seq.iter() {
//             if first {
//                 first = false;
//                 binder.bind(item);
//             } else {
//                 binder.write_str(", ");
//                 binder.bind(item);
//             }
//         }
//         // binder.write_str(")");
//     }
// }

pub trait JoinExt
where
    Self: Sized,
{
    fn join(self) -> Join<Self>;
}

impl<'a, T> JoinExt for T {
    fn join(self) -> Join<T> {
        Join { seq: self }
    }
}
