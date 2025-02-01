use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    error::Error,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};
use tag::{database::TagDatabase, filetags::FileTags, tagkey::TagKey};
// use tag::{TagDatabase, TagId};
use xxhash_rust::xxh3::Xxh3;

pub mod database;
mod list;
mod parser;
mod query;
mod tag;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {}

#[derive(Clone, Serialize, Deserialize)]
pub struct FileDatabase {
    // PERF: instead of saving FileData in the mapping, we could save them in a vec and only save their index
    files: HashMap<u128, FileData>,
    #[serde(skip)]
    hasher: Xxh3,
    #[serde(skip, default = "default_buffer")]
    buffer: [u8; 1024 * 16],
}

fn default_buffer() -> [u8; 1024 * 16] {
    [0u8; 1024 * 16]
}

fn hash(
    file: &mut File,
    hasher: &mut Xxh3,
    buffer: &mut [u8], // 1024 * 16
) -> Result<u128, Box<dyn Error>> {
    let mut n = 1;
    hasher.reset();
    while n > 0 {
        n = file.read(buffer)?;
        hasher.update(&buffer[..n]);
    }
    Ok(hasher.digest128())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileData {
    hash: u128,
    // PERF: HashSet might be overkill, as we usually have only a handful paths MAX. Most likely only 1.
    paths: HashSet<PathBuf>,
    // UX: we might want to also have an order of important tags to display
    // TODO: Instead of file tags, we have entities (they have a label and a vec of key:value -> tags). Labels must not be tags.
    tags: FileTags,
}

impl Default for FileDatabase {
    fn default() -> Self {
        Self::new()
    }
}

impl FileDatabase {
    pub fn new() -> Self {
        FileDatabase {
            files: HashMap::new(),
            hasher: Xxh3::new(),
            buffer: default_buffer(),
        }
    }

    pub fn from_path(folder: &Path) -> Result<Self, Box<dyn Error>> {
        let file = folder.join("files.db");
        Ok(serde_json::from_reader(File::open(file)?)?)
    }

    pub fn to_path(&self, folder: &Path) -> Result<(), Box<dyn Error>> {
        Ok(serde_json::to_writer(
            File::create(folder.join("files.db"))?,
            &self,
        )?)
    }

    pub fn data_from(&mut self, file: &Path) -> Result<&mut FileData, Box<dyn Error>> {
        // we need to hash the file, afterwards we add path if necessary
        let hash = hash(&mut File::open(file)?, &mut self.hasher, &mut self.buffer)?;
        Ok(self
            .files
            .entry(hash)
            .and_modify(|data| {
                // PERF: allow insertion of path and only convert to PathBuf when necessary (it does not yet exist)
                data.paths.insert(file.to_owned());
            })
            .or_insert_with(|| FileData::with_hash(hash, file)))
    }
}

impl FileData {
    pub fn with_hash(hash: u128, path: &Path) -> Self {
        let mut set = HashSet::new();
        set.insert(path.to_owned());
        Self {
            hash,
            paths: set,
            tags: FileTags::new(),
        }
    }
}

pub struct Database {
    tags: TagDatabase,
    files: FileDatabase,
    folder: PathBuf,
}

impl Database {
    pub fn new(path: &Path) -> Result<Self, Box<dyn Error>> {
        let folder = path.join(".explotag");
        std::fs::create_dir(folder.as_path())?;
        Ok(Database {
            tags: TagDatabase::new(),
            files: FileDatabase::new(),
            folder,
        })
    }

    pub fn load(path: &Path) -> Result<Self, Box<dyn Error>> {
        let Some(folder) = Self::find_explotag(path) else {
            return Err("No Explotag database".into());
        };

        Ok(Database {
            tags: TagDatabase::from_path(folder.as_path())?,
            files: FileDatabase::from_path(folder.as_path())?,
            folder,
        })
    }

    pub fn save(&self) -> Result<(), Box<dyn Error>> {
        self.tags.to_path(self.folder.as_path())?;
        self.files.to_path(self.folder.as_path())?;
        Ok(())
    }

    pub fn get_tags(&self) -> &TagDatabase {
        &self.tags
    }

    pub fn get_mut_tags(&mut self) -> &mut TagDatabase {
        &mut self.tags
    }

    pub fn get_file_tags(&mut self, file: &Path) -> Result<Vec<&String>, Box<dyn Error>> {
        // // PERF: Vec might be not as fast as iterator
        // let mut res = Vec::new();
        // for tag_id in self.files.data_from(file)?.tags.iter() {
        //     res.push(self.tags.name_of_key(tag_id).ok_or(Box::<dyn Error>::from(
        //         "Database error: tag id does not exist!",
        //     ))?);
        // }
        // Ok(res)

        todo!()
    }

    pub fn set_file_tags<P: AsRef<Path>, S: AsRef<str>, I: IntoIterator<Item = P>>(
        &mut self,
        files: I,
        tags: S,
    ) -> Result<(), Box<dyn Error>> {
        // put the whole tags string through the parser and set the filetags! -> we add new tags to each entitiy, and add new entities if necessary

        // // first convert tag from string to id
        // let tags = tags
        //     .into_iter()
        //     .flat_map(|name| self.tags.key_by_string(name.as_ref()))
        // .collect::<Vec<_>>();

        // for file in files {
        //     for &tag in tags.iter() {
        //         self.files.data_from(file.as_ref())?.tags.push_back(tag);
        //     }
        // }

        // Ok(())

        todo!()
    }

    fn find_explotag(path: &Path) -> Option<PathBuf> {
        path.ancestors()
            .map(|p| p.join(".explotag"))
            .find(|p| p.is_dir())
    }
}
