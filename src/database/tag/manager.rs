use super::{PayloadType, TagId};

pub trait TagManager {
    fn get(&self, name: &str) -> Option<(TagId, PayloadType)>;
}
