use crate::database::file::{FileId, FileModified};

use super::{PayloadType, TagId};

pub trait TagManager {
    fn get(&self, name: &str) -> Option<(TagId, PayloadType)>;
    fn get_name(&self, id: TagId) -> String;
    fn create(&self, name: &str, payload_type: PayloadType) -> TagId;
    fn delete(&self, id: TagId);

    /**
     * Returns None if the tag already exists but with a different payload
     */
    fn get_or_create(&self, name: &str, payload_type: PayloadType) -> Option<TagId> {
        if let Some((tagid, payload_type_db)) = self.get(name) {
            if payload_type_db == payload_type {
                Some(tagid)
            } else {
                None
            }
        } else {
            Some(self.create(name, payload_type))
        }
    }
}

// pub trait FileManager {
//     fn get(&self, path: &str) -> Option<FileId>;
//     fn get_glob(&self, path: &str) -> Vec<Option<FileId>>;
//     fn get_or_create(&self, path: &str) ->
// }
