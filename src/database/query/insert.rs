use crate::database::tag::{Payload, TagId};

pub struct TagInsert {
    tag: TagId,
    payload: Payload,
}
