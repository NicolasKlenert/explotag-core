use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

use super::{tagkey::TagKeyManager, TagKey, TagType};

#[derive(Debug, Clone, Hash, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonogramDescription {
    name: String,
    key: TagKey,
}

//TODO: the database should be able to add a new key and a new value to its database
//TODO: Basically we want to go from a string to a tag with the correct values.
//TODO: if the key does not yet exist, we create new key (we try to figure out the type of the string/tag)
//TODO: if the value does not exist and we have type enumString -> add it to the database

//TODO: database should have the option going from String:String to key:value (and from key:value to String:String?). Add key or value if necessary.
//TODO: we also want to be able to go from String to key IFF the key already exists. This allows to have an "any value" check in the query.

/**
 * Each TagKey is specialized/dependent on the entity it belongs. Such a Tagkey for "name" in "author" is different than the one for "name" in "character".
 */
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TagDatabase {
    // PERF: as we have dictionaries, insteaf of allocations for each string, we could make use of an arena allocator.
    // PERF: The handle for strings would be the pointer to the arena.
    // PERF: A String would be equal given the inderection of the pointer.
    // PERF: The hash of the pointer would be the hash of the string behind it.
    // PERF: Together with an implementation of the HashMap itself (so it accepts Strings but saves on an allocator arena) would be most usable.
    // PERF: Another step would be the use of German Strings to improve equality test performance.
    // PERF: as we need both directions, another data structure could be better
    // Keys are dependent on the entitiy itself. The TagKey for "name" in "author" is different than the one for "name" in "character".
    // For now we implement it by concatinating the strings: "name" in "author" is in reality "author_name" etc.
    keys: HashMap<String, TagKey>,
    keys_inverse: HashMap<TagKey, String>,
    // Monograms are dependent on the key, such we take the key as further input.
    monograms: HashMap<MonogramDescription, u32>,
    monograms_inverse: HashMap<u32, MonogramDescription>,
    manager: TagKeyManager,
    counter: u32,
}

impl Default for TagDatabase {
    fn default() -> Self {
        Self::new()
    }
}

impl TagDatabase {
    pub fn new() -> Self {
        TagDatabase {
            keys: HashMap::new(),
            keys_inverse: HashMap::new(),
            monograms: HashMap::new(),
            monograms_inverse: HashMap::new(),
            manager: TagKeyManager::new(),
            counter: 0u32,
        }
    }

    pub fn from_path(folder: &Path) -> Result<Self, Box<dyn Error>> {
        let file = folder.join("tags.db");
        Ok(serde_json::from_reader(File::open(file)?)?)
    }

    pub fn to_path(&self, folder: &Path) -> Result<(), Box<dyn Error>> {
        Ok(serde_json::to_writer(
            File::create(folder.join("tags.db"))?,
            &self,
        )?)
    }

    pub fn add_key(&mut self, key_name: String, tagtype: TagType) -> Option<TagKey> {
        //check if tag exists already
        if self.keys.contains_key(&key_name) {
            return None;
        }
        // create new tagId
        let key: TagKey = self.manager.new_tagkey(tagtype);
        self.keys.insert(key_name.clone(), key);
        self.keys_inverse.insert(key, key_name);
        Some(key)
    }

    /// Returns None if the key exists but has not the correct tagtype!
    pub fn get_or_add_key(&mut self, key_name: String, tagtype: TagType) -> Option<TagKey> {
        if let Some(key) = self.id_of_key(&key_name) {
            if TagType::Label == key.tagtype() {
                Some(key)
            } else {
                None
            }
        } else {
            self.add_key(key_name, tagtype)
        }
    }

    pub fn alias_key(&mut self, key_name: String, alias: String) {
        //TODO: if the alias also already exists, we want to merge the keys -> we would need to go through the database and change the keys
        if let Some(key) = self.id_of_key(key_name) {
            self.keys.insert(alias, key);
        }
    }

    pub fn add_string(&mut self, tag: TagKey, name: String) -> Option<u32> {
        //check if string exists already
        let key = MonogramDescription { name, key: tag };
        if self.monograms.contains_key(&key) {
            return None;
        }
        // create new string (dependent on entitiy and property)
        let id = self.counter;
        self.counter += 1;
        self.monograms.insert(key.clone(), id);
        self.monograms_inverse.insert(id, key);
        Some(id)
    }

    // pub fn add(&mut self, tag: String) -> Option<TagId> {
    //     //check if tag exists already
    //     if self.tags.contains_key(&tag) {
    //         return None;
    //     }
    //     // create new tagId (for now just convert counter)
    //     let id = TagId(self.counter);
    //     self.tags.insert(tag.clone(), id);
    //     self.map.insert(id, tag);
    //     self.counter += 1;
    //     Some(id)
    // }
    // pub fn add_with_aliases(&mut self, tag: Vec<String>) {
    //     if tag.is_empty() {
    //         return;
    //     }
    //     let id = self.add(tag[0].clone());
    //     if id.is_none() {
    //         return;
    //     }
    //     let id = id.unwrap();
    //     for t in tag.into_iter().skip(1) {
    //         self.tags.insert(t, id);
    //     }
    // }
    // pub fn alias(&mut self, tag: &str, aliases: Vec<String>) -> Option<TagId> {
    //     let id = *self.tags.get(tag)?;
    //     for alias in aliases {
    //         self.tags.insert(alias, id);
    //     }
    //     Some(id)
    // }

    pub fn name_of_key(&self, key: &TagKey) -> Option<&String> {
        self.keys_inverse.get(key)
    }

    pub fn id_of_key<S: AsRef<str>>(&self, name: S) -> Option<TagKey> {
        self.keys.get(name.as_ref()).copied()
    }

    pub fn descrption_of_monogram(&self, id: u32) -> Option<&MonogramDescription> {
        self.monograms_inverse.get(&id)
    }

    pub fn id_of_monogram<S: AsRef<str>>(&self, tag: TagKey, name: String) -> Option<u32> {
        let key = MonogramDescription { name, key: tag };
        self.monograms.get(&key).copied()
    }
}
