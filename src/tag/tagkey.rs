use serde::{Deserialize, Serialize};

use super::tagtype::TagType;

/// Instead of keys being u32, we want a bytestream instread. A config byte declares the type of the keys and such the corresponding payload.
/// A key can be seen as the binary data of the label and the key together (such the smallest possible key is u16). The enum values are also "just" u8.
/// Such we need a database from a dynamic range of bits to a dynamic range of bits. If an enum string is too big for an u8, we must use u16.
/// Such the type of the key of the enum changes? -> this as a hassle we do not want to make. Instead, we return a dynamic encoded variable.
///
/// We might want to encode all keys and enum strings with uleb128! Such we always have a key:value (inside entities).
/// We would need a way to decode a stop and config tags inside an entitiy. A special key would be 0111-1111.
/// This would mean the next byte is config byte. Such we would have more like uleb127.
/// The config type would tell us: next is a new entity label or next we have keys of type xy.
///
/// Other possibility: we have special keys of 0111-xxxx with xxxx being the key enum information.
/// 0111-0000 would be stop. We would have uleb111.
/// The key would consist of the enum value of the key (4 bits), the entity label (dynamic number of bits) and the key (dynamic number of bits).
/// Such the database would need to be able to save dynamic keys and dynamic values. Hashmap would have only some handles to some "tape data".
/// We such had another indirection. However since the indirections comes BEFORE the search, this does not matter.
/// However this is difficult to implement. For now, all files should just have an ordered list of entitites and tags. -> Use another indirection, we do not care yet!

#[derive(Debug, Copy, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TagKey(u32);

const STOP_KEY: u32 = 7 << 29;
const FILE_HEAD_KEY: u32 = STOP_KEY | 1;

impl TagKey {
    pub fn tagtype(&self) -> TagType {
        match self.0 {
            STOP_KEY => TagType::Stop,
            FILE_HEAD_KEY => TagType::Head,
            _ => TagType::from_index(self.0 >> 29),
        }
    }

    /// Create a new key with the tagtype. No singleton tagtypes allowed!
    fn new(key: u32, tagtype: TagType) -> Self {
        Self(key | ((tagtype.index() as u32) << 29))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TagKeyManager {
    counters: [u32; TagType::size()],
}

impl TagKeyManager {
    pub fn new() -> Self {
        let mut counters = [0u32; TagType::size()];
        counters[0] += 1;
        Self { counters }
    }

    pub fn new_tagkey(&mut self, tagtype: TagType) -> TagKey {
        let index = tagtype.index();
        let val = self.counters[index];
        self.counters[index] += 1;
        TagKey::new(val, tagtype)
    }
}
