use serde::{Deserialize, Serialize};
pub mod bind;
pub mod config;
pub mod database;
pub mod datacatpure;
pub mod error;
pub mod extensions;
pub mod filemanager;
pub mod filetree;
mod list;
pub mod manager;
pub mod mounts;
pub mod row;
pub mod vid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {}

#[cfg(test)]
macro_rules! test_file {
    ($fname:expr) => {
        &std::path::PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/test/",
            $fname
        ))
    };
}
#[cfg(test)]
pub(crate) use test_file;

/// Creates an array of tuples of key = value pairs. Also values as casted to rusqlite::ToSqlOutput. Thus rusqlite::ToSql must be imported.
///
/// Example:
/// sql_map!(name = "file1", parent = "path/to", optional = null)
/// is converted to:
/// &[
///     ("name", "file1".to_sql().unwrap()),
///     ("parent", "path/to".to_sql().unwrap()),
///     ("optional", ToSqlOutput::Owned(Value::Null)
/// ]
#[cfg(test)]
macro_rules! sql_map {
    (
        $($key:ident = $value:tt),* $(,)?
    ) => {
            &[
                $(
                    (
                        stringify!($key),
                        sql_map!(@value $value),
                    )
                ),*
            ]
    };

    (@value null) => {
        rusqlite::types::ToSqlOutput::Owned(rusqlite::types::Value::Null)
    };

    (@value $value:expr) => {
        $value.to_sql().unwrap()
    };
}
#[cfg(test)]
pub(crate) use sql_map;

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
