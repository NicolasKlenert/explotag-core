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
     * Method only accepts a fully specified component list. Use query otherwise. Default implementation uses query.
     */
    fn get(&self, name: &str) -> Result<(TagId, PayloadType), TagManagerError>;
    fn get_name(&mut self, id: TagId) -> Result<String, TagManagerError>;
    fn create(&mut self, name: &str, payload_type: PayloadType) -> Result<TagId, TagManagerError>;
    fn delete(&mut self, id: TagId) -> Result<(), TagManagerError>;
    fn alias(&mut self, id: TagId, name: &str) -> Result<(), TagManagerError>;
    // TODO: remove alias

    /**
     * Returns None if the tag already exists but with a different payload. Given name must be the fully specified path of the tag.
     */
    fn get_or_create(
        &mut self,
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
            return Err(TagManagerError::TagAlreadyExists(name.to_owned()));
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
    fn get(&self, name: &str) -> Result<(TagId, PayloadType), TagManagerError> {
        self.store.borrow().get(name)
    }

    fn get_name(&mut self, id: TagId) -> Result<String, TagManagerError> {
        self.store.borrow().get_name(id)
    }

    fn create(&mut self, name: &str, payload_type: PayloadType) -> Result<TagId, TagManagerError> {
        self.store.borrow_mut().create(name, payload_type)
    }

    fn delete(&mut self, id: TagId) -> Result<(), TagManagerError> {
        self.store.borrow_mut().delete(id)
    }

    fn alias(&mut self, id: TagId, name: &str) -> Result<(), TagManagerError> {
        todo!()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use crate::database::tag::{
        PayloadType, TagId,
        manager::{TagManager, TagManagerDummy, TagManagerError},
    };

    pub fn test_tag_manager_create<T: TagManager>(mng: &mut T) {
        mng.create("tag1", PayloadType::None).unwrap();
        mng.create("tag2", PayloadType::Score).unwrap();
        mng.create("tag3", PayloadType::DateTime).unwrap();
        // check uniqueness of tag names
        assert!(mng.create("tag1", PayloadType::Date).is_err());
        assert!(mng.create("tag2", PayloadType::Score).is_err());
    }

    pub fn test_tag_manager_get<T: TagManager>(mng: &mut T) {
        let id_none = mng.create("nonetag", PayloadType::None).unwrap();
        let id_integer = mng.create("integertag", PayloadType::Integer).unwrap();
        let id_score = mng.create("scoretag", PayloadType::Score).unwrap();
        let id_string = mng.create("stringtag", PayloadType::String).unwrap();
        let id_date = mng.create("datetag", PayloadType::Date).unwrap();
        let id_time = mng.create("timetag", PayloadType::Time).unwrap();
        let id_datetime = mng.create("datetimetag", PayloadType::DateTime).unwrap();

        // check retrieval
        assert_eq!(mng.get("nonetag"), Ok((id_none, PayloadType::None)));
        assert_eq!(
            mng.get("integertag"),
            Ok((id_integer, PayloadType::Integer))
        );
        assert_eq!(mng.get("scoretag"), Ok((id_score, PayloadType::Score)));
        assert_eq!(mng.get("stringtag"), Ok((id_string, PayloadType::String)));
        assert_eq!(mng.get("datetag"), Ok((id_date, PayloadType::Date)));
        assert_eq!(mng.get("timetag"), Ok((id_time, PayloadType::Time)));
        assert_eq!(
            mng.get("datetimetag"),
            Ok((id_datetime, PayloadType::DateTime))
        );
        assert_eq!(mng.get("tag_unknown"), Err(TagManagerError::TagnameInvalid));
    }

    pub fn test_tag_manager_get_or_create<T: TagManager>(mng: &mut T) {
        let id1 = mng.create("tag1", PayloadType::None).unwrap();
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
    }

    pub fn test_tag_manager_get_name<T: TagManager>(mng: &mut T) {
        let id1 = mng.create("tag1", PayloadType::None).unwrap();
        let id2 = mng.create("tag2", PayloadType::Score).unwrap();
        let id3 = mng.create("tag3", PayloadType::DateTime).unwrap();
        // check name retrieval
        assert_eq!(mng.get_name(id1).unwrap(), "tag1");
        assert_eq!(mng.get_name(id2).unwrap(), "tag2");
        assert_eq!(mng.get_name(id3).unwrap(), "tag3");
        assert_eq!(
            mng.get_name(TagId { id: -1 }),
            Err(TagManagerError::TagnameInvalid)
        );
    }

    #[test]
    fn test_dummy_create_tag() {
        let mut mng = TagManagerDummy::new();
        test_tag_manager_create(&mut mng);
    }

    #[test]
    fn test_dummy_get_tag() {
        let mut mng = TagManagerDummy::new();
        test_tag_manager_get(&mut mng);
    }

    #[test]
    fn test_dummy_get_or_create_tag() {
        let mut mng = TagManagerDummy::new();
        test_tag_manager_get_or_create(&mut mng);
    }

    #[test]
    fn test_dummy_get_name_tag() {
        let mut mng = TagManagerDummy::new();
        test_tag_manager_get_name(&mut mng);
    }
}

// pub trait FileManager {
//     fn get(&self, path: &str) -> Option<FileId>;
//     fn get_glob(&self, path: &str) -> Vec<Option<FileId>>;
//     fn get_or_create(&self, path: &str) ->
// }
