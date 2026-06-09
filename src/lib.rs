use serde::{Deserialize, Serialize};
pub mod bind;
pub mod config;
pub mod database;
pub mod datacatpure;
pub mod datamanager;
pub mod error;
pub mod extensions;
pub mod filemanager;
mod list;
pub mod mounts;
pub mod row;
pub mod vid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {}

macro_rules! test_file {
    ($fname:expr) => {
        &std::path::PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/test/",
            $fname
        ))
    };
}
pub(crate) use test_file;

pub mod constants {
    /// Max bytes used in tagname as well as any enum-like string payload (e.g. creator)
    pub const MAX_BYTES_TEMPLATE: usize = 255;
    pub const MAX_INSERTIONS_PER_RULE: usize = 8;
    pub const MAX_FALLBACKS_PER_INSERTION: usize = 1;
    pub const MAX_COLUMNS_PER_PAYLOAD: usize = 8;
}

// // open the database
// thread_local! {
//     pub static DB: Database = {
//         // get config/correct path
//         let project_dirs = directories::ProjectDirs::from("", "", "Explotag").expect("No home folder exists!");
//         Database::open(project_dirs.data_local_dir()).expect("Failed to open database")
//     };
// }

//TODO: implementations of trait on enums can be done by enum_dispatch crate!
// https://docs.rs/enum_dispatch/latest/enum_dispatch/
