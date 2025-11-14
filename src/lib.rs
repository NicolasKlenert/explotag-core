use database::Database;
use serde::{Deserialize, Serialize};
pub mod database;
mod list;
pub mod multivec;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {}

macro_rules! test_file {
    ($fname:expr) => {
        &PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/test/",
            $fname
        ))
    };
}
pub(crate) use test_file;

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
