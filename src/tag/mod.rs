use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    error::Error,
    fs::File,
    io::Read,
    mem::transmute,
    path::{Path, PathBuf},
};
use tagkey::TagKey;
use tagtype::TagType;
use tagvalue::{CompactTime, LabelPayload, TagValue};

pub mod database;
pub mod filetags;
pub mod tagkey;
pub mod tagtype;
pub mod tagvalue;

/// File Graph: sequence of tags, from label, to edge, to other tags. Label and edge have important meta information for the matching algorithm.
/// We order the tags inside of one enitity! The entities themselves are ordered by their label. We can make use of the u32 Tagkey. Smaller is first.
/// Then we only need to match (keeping track when the last tagkey increment was) all nodes entities to each other. We can abort when one entity does not fit (smaller than all other labels).

//TODO: implement the tag database for the new tagId and EnumString payload.
//TODO: Then implement the file database which must sort the tags in one entitiy and the entities themselves.
//TODO: Afterwards we need new syntax/commands to add new tags to the images.
//TODO: Idea: tags can be sort of in a default entitiy and we can but them inside a custom entity?
//TODO: Idea: Even better: we have a "custom" entity and a "danbooru", "gelbooru", etc. entity. In there we can all collect the tags we wanted.
//TODO: Idea: Then, with some automatisation rule, we can probably create correct entities which make sense.

//TODO: Still it would make sense to be able to add an entity or to add a property to an entity -> we can return the id for each entity in the terminal show
//TODO: we can add properties to the entity by using its id

#[derive(Debug, Copy, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Tag {
    key: TagKey,
    value: u32,
}

impl Tag {
    pub fn new(key: TagKey, value: TagValue) -> Option<Self> {
        if key.tagtype() != value.tagtype() {
            return None;
        }
        Some(Tag {
            key,
            value: value.to_raw(),
        })
    }

    pub fn tagtype(&self) -> TagType {
        self.key.tagtype()
    }

    pub fn get_value(&self) -> TagValue {
        unsafe { TagValue::from_raw(self.value, self.key.tagtype()) }
    }

    pub fn set_value(&mut self, val: TagValue) -> Result<(), Box<dyn Error>> {
        // Check if we have the correct type
        if self.key.tagtype() != val.tagtype() {
            return Err("Incorrect type!".into());
        }
        // let before = self.get_value();
        // if std::mem::discriminant(&before) != std::mem::discriminant(&val) {
        //     return Err("Incorrect type!".into());
        // }
        self.value = val.to_raw();
        Ok(())
    }
}

//TODO: test correctnes!
