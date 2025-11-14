#[derive(Debug, Clone)]
pub struct MultiVec<S, T> {
    flat: Vec<T>,
    index: Vec<(S, usize)>,
}

impl<S, T> Default for MultiVec<S, T> {
    fn default() -> Self {
        Self {
            flat: Default::default(),
            index: Default::default(),
        }
    }
}

impl<S, T> MultiVec<S, T> {
    pub fn new() -> Self {
        Default::default()
    }
}
