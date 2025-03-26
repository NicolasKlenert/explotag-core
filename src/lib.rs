use serde::{Deserialize, Serialize};
pub mod database;
mod list;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {}

#[macro_export]
macro_rules! test_file {
    ($fname:expr) => {
        &PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/test/",
            $fname
        ))
    };
}
