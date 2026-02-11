use crate::error::TagManagerError;

use super::{PayloadType, TagId};
use std::{cell::RefCell, collections::HashMap};

/**
 * TODO: TagManager is not as easy anymore. We have components and a simple get query returns A LIST of tag ids and payloads
 * (the current get method assumes the FULL path).
 * So a query contains a TagQuery with a PayloadQuery.
 * Instead of one TagId for which we try to find a file having the tag and payload, we have an ANY on top of that
 * (WHERE tagid = id becomes WHERE tagid in (ids))
 */
pub trait TagManager {
    /**
     * Query for some tag(s). Rules (and parsing) are described in TagComponentList (component.rs)
     */
    fn query(&self, name: &str) -> Result<Vec<(TagId, PayloadType)>, TagManagerError>;
    /**
     * Method only accepts a fully specified component list. Use query otherwise. Default implementation uses query.
     */
    fn get(&self, name: &str) -> Result<(TagId, PayloadType), TagManagerError> {
        let terminated = format!("none:{name}:none");
        let result = self.query(&terminated)?;
        match result.len() {
            0 => Err(TagManagerError::TagnameInvalid),
            1 => Ok(result.into_iter().next().unwrap()),
            _ => Err(TagManagerError::TagnameNotFullySpecified),
        }
    }
    fn get_name(&self, id: TagId) -> Result<String, TagManagerError>;
    fn create(&self, name: &str, payload_type: PayloadType) -> Result<TagId, TagManagerError>;
    fn delete(&self, id: TagId) -> Result<(), TagManagerError>;
    fn alias(&self, id: TagId, name: &str) -> Result<(), TagManagerError>;
    // TODO: remove alias

    /**
     * Returns None if the tag already exists but with a different payload. Given name must be the fully specified path of the tag.
     */
    fn get_or_create(
        &self,
        name: &str,
        payload_type: PayloadType,
    ) -> Result<TagId, TagManagerError> {
        if let Ok((tagid, payload_type_db)) = self.get(name) {
            if payload_type_db == payload_type {
                Ok(tagid)
            } else {
                Err(TagManagerError::IncongruentPayloadKind {
                    given: payload_type,
                    expected: payload_type_db,
                })
            }
        } else {
            self.create(name, payload_type)
        }
    }
}

struct TagStore {
    // Hashmap from string to id
    names: HashMap<String, usize>,
    // Vec with display and payloadtype
    map: Vec<(String, PayloadType)>,
}

impl TagStore {
    pub fn new() -> Self {
        Self {
            names: HashMap::new(),
            map: Vec::new(),
        }
    }

    pub fn get(&self, name: &str) -> Result<(TagId, PayloadType), TagManagerError> {
        let id = self
            .names
            .get(name)
            .ok_or(TagManagerError::TagnameInvalid)
            .copied()?;
        let t = self.map[id].1;
        Ok((TagId { id: id as i64 }, t))
    }

    pub fn get_name(&self, id: TagId) -> Result<String, TagManagerError> {
        Ok(self
            .map
            .get(id.id as usize)
            .ok_or(TagManagerError::TagIdInvalid)?
            .0
            .clone())
    }

    pub fn create(
        &mut self,
        name: &str,
        payload_type: PayloadType,
    ) -> Result<TagId, TagManagerError> {
        if self.names.contains_key(name) {
            return Err(TagManagerError::TagnameAlreadyExists);
        }
        let id = self.map.len();
        self.map.push((name.to_string(), payload_type));
        self.names.insert(name.to_owned(), id);
        Ok(TagId { id: id as i64 })
    }

    pub fn delete(&mut self, id: TagId) -> Result<(), TagManagerError> {
        todo!()
    }
}
pub struct TagManagerDummy {
    store: RefCell<TagStore>,
}

impl Default for TagManagerDummy {
    fn default() -> Self {
        Self::new()
    }
}

impl TagManagerDummy {
    pub fn new() -> Self {
        Self {
            store: RefCell::new(TagStore::new()),
        }
    }
}

impl TagManager for TagManagerDummy {
    fn query(&self, name: &str) -> Result<Vec<(TagId, PayloadType)>, TagManagerError> {
        todo!()
    }
    fn get(&self, name: &str) -> Result<(TagId, PayloadType), TagManagerError> {
        self.store.borrow().get(name)
    }

    fn get_name(&self, id: TagId) -> Result<String, TagManagerError> {
        self.store.borrow().get_name(id)
    }

    fn create(&self, name: &str, payload_type: PayloadType) -> Result<TagId, TagManagerError> {
        self.store.borrow_mut().create(name, payload_type)
    }

    fn delete(&self, id: TagId) -> Result<(), TagManagerError> {
        self.store.borrow_mut().delete(id)
    }

    fn alias(&self, id: TagId, name: &str) -> Result<(), TagManagerError> {
        todo!()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use crate::database::tag::{
        PayloadType, TagId,
        manager::{TagManager, TagManagerDummy, TagManagerError},
    };

    pub fn test_tag_manager<T: TagManager>(mng: &T) {
        let id1 = mng.create("tag1", PayloadType::None).unwrap();
        let id2 = mng.create("tag2", PayloadType::Score).unwrap();
        let id3 = mng.create("tag3", PayloadType::DateTime).unwrap();
        let id4 = mng.create("tag4", PayloadType::Creator).unwrap();
        // check uniqueness of tag names
        assert!(mng.create("tag1", PayloadType::Date).is_err());
        assert!(mng.create("tag2", PayloadType::Score).is_err());
        // check retrieval
        assert_eq!(mng.get("tag1"), Ok((id1, PayloadType::None)));
        assert_eq!(mng.get("tag2"), Ok((id2, PayloadType::Score)));
        assert_eq!(mng.get("tag3"), Ok((id3, PayloadType::DateTime)));
        assert_eq!(mng.get("tag4"), Ok((id4, PayloadType::Creator)));
        assert_eq!(mng.get("tag_unknown"), Err(TagManagerError::TagnameInvalid));
        // check name retrieval
        assert_eq!(mng.get_name(id1).unwrap(), "tag1");
        assert_eq!(mng.get_name(id2).unwrap(), "tag2");
        assert_eq!(mng.get_name(id3).unwrap(), "tag3");
        assert_eq!(mng.get_name(id4).unwrap(), "tag4");
        assert_eq!(
            mng.get_name(TagId { id: -1 }),
            Err(TagManagerError::TagnameInvalid)
        );
        // check get_or_create
        assert_eq!(mng.get_or_create("tag1", PayloadType::None), Ok(id1));
        assert_eq!(
            mng.get_or_create("tag1", PayloadType::Score),
            Err(TagManagerError::IncongruentPayloadKind {
                given: PayloadType::Score,
                expected: PayloadType::None
            })
        );
        assert!(mng.get_or_create("tag_new", PayloadType::None).is_ok());
        // TODO: check alias
    }

    #[test]
    fn test_dummy_tag_manager() {
        let mng = TagManagerDummy::new();
        test_tag_manager(&mng);
    }
}

// pub trait FileManager {
//     fn get(&self, path: &str) -> Option<FileId>;
//     fn get_glob(&self, path: &str) -> Vec<Option<FileId>>;
//     fn get_or_create(&self, path: &str) ->
// }
