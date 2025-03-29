use crate::database::tag::{Payload, TagId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagInsert {
    pub tag: TagId,
    pub payload: Payload,
}
