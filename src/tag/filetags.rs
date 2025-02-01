use serde::{Deserialize, Serialize};

use super::{
    database::TagDatabase,
    tagkey::TagKey,
    tagvalue::{LabelPayload, TagValue},
    Tag,
};

// Sorted after label for each entity, afterwards sorted after value of each tag
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileTags {
    // PERF: for now each label tag is at the start of each label, but we can take them out to form the first few tags (better cache locality)
    // PERF: This performance improvement should be made together with the flattening of filetags for each file in general!
    tags: Vec<Tag>,
}

impl FileTags {
    pub fn new() -> Self {
        FileTags { tags: Vec::new() }
    }

    pub fn merge(&mut self, other: &FileTags) {
        // we add the other fileTags to this one. Old values are getting overwritten!
        todo!()
    }

    /// Add new node entitiy and return its index
    pub fn add_node(&mut self, db: &mut TagDatabase, label: String) -> Option<u8> {
        self.add_edge(db, label, 255u8, 255u8)
    }

    /// Add new edge entitiy and returns its index
    /// Returns None if label name is already taken by another key or we are at max entity count
    pub fn add_edge(
        &mut self,
        db: &mut TagDatabase,
        label: String,
        from: u8,
        to: u8,
    ) -> Option<u8> {
        // find label key
        let key = db.get_or_add_key(label, super::tagtype::TagType::Label)?;
        // set label key in the correct spot (linear search for now)
        let mut index = 0;
        while self.tags[index].key < key {
            index += 1;
        }
        if index >= 255 {
            return None;
        }
        self.tags.insert(
            index,
            //PERF: we do not have to check for correct type, as we did it earlier in get_or_add_key -> new_unchecked possible
            Tag::new(key, TagValue::Label(LabelPayload::new(from, to)))?,
        );
        Some(index as u8)
    }

    /// Set field
    pub fn set(&mut self, db: &TagDatabase, entity: u8, key: TagKey, val: TagValue) {}

    // Set an entity as edge
    // pub fn connect(&mut self, entity: u8, from: u8, to: u8) {}

    /// Count how many entities exist
    fn count(&self) -> u8 {
        // let mut counter = 0u8;
        // let mut index = 0;
        // while self.tags.len() > index {
        //     let TagValue::Label(payload) = self.tags[index].get_value()
        //     index += self.tags[index].get_value()
        // }
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filetags_insert() {
        let mut db = TagDatabase::new();
        let mut tags = FileTags::new();
        assert_eq!(tags.add_node(&mut db, "node1".to_owned()), Some(0u8));
        assert_eq!(tags.add_node(&mut db, "node2".to_owned()), Some(1u8));
        assert_eq!(
            tags.add_edge(&mut db, "edge1".to_owned(), 0u8, 1u8),
            Some(2u8)
        );
    }
}
