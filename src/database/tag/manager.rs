use crate::{
    database::tag::creator::CreatorId,
    error::{CreatorManagerError, TagManagerError},
};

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
        todo!();
        let id = self
            .names
            .get(name)
            .ok_or(TagManagerError::TagnameInvalid)
            .copied()?;
        let t = self.map[id].1;
        Ok((TagId { id: id as i64 }, t))
    }

    pub fn get_name(&self, id: TagId) -> Result<String, TagManagerError> {
        todo!();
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
        todo!();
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

pub trait CreatorManager {
    /**
     * Return for a default name the creator id. The default name must be unique!
     */
    fn get(&self, name: &str) -> Result<CreatorId, CreatorManagerError>;
    /**
     * Return for a name and domain the corresponding creator id.
     */
    fn get_with_domain(&self, name: &str, domain: &str) -> Result<CreatorId, CreatorManagerError>;
    /**
     * Given the creator id, it returns the default name
     */
    fn get_name(&self, id: CreatorId) -> Result<String, CreatorManagerError>;
    /**
     * Create a new creator with given default name. If the name is already occupied, nothing gets created.
     */
    fn create(&self, name: &str, domain: &str) -> Result<CreatorId, CreatorManagerError>;
    /**
     * Create a new alias for the specified creator with given name and domain.
     */
    fn alias(&self, id: CreatorId, name: &str, domain: &str) -> Result<(), CreatorManagerError>;
    // TODO: remove alias, delete creator

    fn get_or_create(&self, name: &str, domain: &str) -> Result<CreatorId, CreatorManagerError> {
        self.get(name).or_else(|_| self.create(name, domain))
    }
}

// for each tagid, we want to save the name and domain (or default)
struct CreatorStore {
    // from all strings to ids
    defaults: HashMap<String, CreatorId>,
    domains: HashMap<(String, String), CreatorId>,
    // aliases (first entry of Vec is always the default name)
    aliases: Vec<Vec<(String, String)>>,
}

impl CreatorStore {
    pub fn new() -> Self {
        Self {
            defaults: HashMap::new(),
            domains: HashMap::new(),
            aliases: Vec::new(),
        }
    }

    pub fn get(&self, name: &str) -> Result<CreatorId, CreatorManagerError> {
        self.defaults
            .get(name)
            .ok_or(CreatorManagerError::CreatornameInvalid)
            .copied()
    }

    pub fn get_with_domain(
        &self,
        name: &str,
        domain: &str,
    ) -> Result<CreatorId, CreatorManagerError> {
        // PERF: To Owned is NOT performant, but fast to code
        // See: https://users.rust-lang.org/t/hashmap-with-tuple-keys/12711
        self.domains
            .get(&(name.to_owned(), domain.to_owned()))
            .ok_or(CreatorManagerError::CreatornameInvalid)
            .copied()
    }

    pub fn get_name(&self, creator: CreatorId) -> Result<String, CreatorManagerError> {
        Ok(self
            .aliases
            .get(creator.id() as usize)
            .ok_or(CreatorManagerError::CreatorIdInvalid)?
            .first()
            .ok_or(CreatorManagerError::CreatorIdInvalid)?
            .0
            .to_owned())
    }

    pub fn create(&mut self, name: &str, domain: &str) -> Result<CreatorId, CreatorManagerError> {
        if self.defaults.contains_key(name) {
            Err(CreatorManagerError::CreatornameAlreadyExists)
        } else {
            let id = (self.aliases.len() as i64).into();
            self.aliases
                .push(vec![(name.to_owned(), domain.to_owned())]);
            self.defaults.insert(name.to_owned(), id);
            self.domains
                .insert((name.to_owned(), domain.to_owned()), id);
            Ok(id)
        }
    }

    pub fn alias(
        &mut self,
        creator: CreatorId,
        name: &str,
        domain: &str,
    ) -> Result<(), CreatorManagerError> {
        self.aliases
            .get_mut(creator.id() as usize)
            .ok_or(CreatorManagerError::CreatorIdInvalid)?
            .push((name.to_owned(), domain.to_owned()));
        self.domains
            .insert((name.to_owned(), domain.to_owned()), creator);
        Ok(())
    }
}

pub struct CreatorManagerDummy {
    store: RefCell<CreatorStore>,
}

impl CreatorManagerDummy {
    pub fn new() -> Self {
        Self {
            store: RefCell::new(CreatorStore::new()),
        }
    }
}

impl CreatorManager for CreatorManagerDummy {
    fn get(&self, name: &str) -> Result<CreatorId, CreatorManagerError> {
        self.store.borrow().get(name)
    }

    fn get_with_domain(&self, name: &str, domain: &str) -> Result<CreatorId, CreatorManagerError> {
        self.store.borrow().get_with_domain(name, domain)
    }

    fn get_name(&self, id: CreatorId) -> Result<String, CreatorManagerError> {
        self.store.borrow().get_name(id)
    }

    fn create(&self, name: &str, domain: &str) -> Result<CreatorId, CreatorManagerError> {
        self.store.borrow_mut().create(name, domain)
    }

    fn alias(&self, id: CreatorId, name: &str, domain: &str) -> Result<(), CreatorManagerError> {
        self.store.borrow_mut().alias(id, name, domain)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use crate::database::tag::{
        PayloadType, TagId,
        manager::{
            CreatorManager, CreatorManagerDummy, CreatorManagerError, TagManager, TagManagerDummy,
            TagManagerError,
        },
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

    pub fn test_creator_manager<T: CreatorManager>(mng: &T) {
        let id1 = mng.create("author1", "domain1").unwrap();
        let id2 = mng.create("author2", "domain2").unwrap();
        // check default name retrieval
        assert_eq!(mng.get("author1"), Ok(id1));
        assert_eq!(mng.get("author2"), Ok(id2));
        assert_eq!(mng.get_with_domain("author1", "domain1"), Ok(id1));
        assert_eq!(mng.get_with_domain("author2", "domain2"), Ok(id2));
        // check uniqueness of default names
        assert_eq!(
            mng.create("author1", "some_domain"),
            Err(CreatorManagerError::CreatornameAlreadyExists)
        );
        // check author unknown
        assert_eq!(
            mng.get("author_not_known"),
            Err(CreatorManagerError::CreatornameInvalid)
        );
        // check alias
        assert!(mng.alias(id1, "author_a", "domain2").is_ok());
        assert!(mng.alias(id2, "author_b", "domain1").is_ok());
        assert_eq!(mng.get_with_domain("author_a", "domain2"), Ok(id1));
        assert_eq!(mng.get_with_domain("author_b", "domain1"), Ok(id2));
        assert_eq!(mng.get_name(id1).unwrap(), "author1");
        assert_eq!(mng.get_name(id2).unwrap(), "author2");
    }

    #[test]
    fn test_dummy_tag_manager() {
        let mng = TagManagerDummy::new();
        test_tag_manager(&mng);
    }

    #[test]
    fn test_dummy_creator_manager() {
        let mng = CreatorManagerDummy::new();
        test_creator_manager(&mng);
    }
}

// pub trait FileManager {
//     fn get(&self, path: &str) -> Option<FileId>;
//     fn get_glob(&self, path: &str) -> Vec<Option<FileId>>;
//     fn get_or_create(&self, path: &str) ->
// }
