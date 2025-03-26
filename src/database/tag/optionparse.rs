use std::str::FromStr;

pub trait OptionParseExt: Sized {
    type Err;
    fn from_str(s: &str) -> Result<Self, Self::Err>;
}

impl<T> OptionParseExt for Option<T>
where
    T: FromStr,
{
    type Err = T::Err;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s == "?" {
            Ok(Self::None)
        } else {
            T::from_str(s).map(|val| Some(val))
        }
    }
}
