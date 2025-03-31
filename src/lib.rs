use database::Database;
use serde::{Deserialize, Serialize};
pub mod database;
mod list;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {}

// TODO: ColumnIterator should not be the main class -> ColumnSet is better! Do not act on Iterators! Instead define a const usize!
// TODO: To do that we have to implement our own EnumSet called ColumnSet...
pub trait ConcatString {
    fn concat_string(&self, text: &mut String);
    fn concat_len(&self) -> usize;
}

impl ConcatString for String {
    fn concat_string(&self, text: &mut String) {
        text.push_str(self);
    }
    fn concat_len(&self) -> usize {
        self.len()
    }
}

impl ConcatString for str {
    fn concat_string(&self, text: &mut String) {
        text.push_str(self);
    }
    fn concat_len(&self) -> usize {
        self.len()
    }
}

/// Appends any number ConcatString trait object together.
///
/// ```rust
/// use explotag_core::delcat;
///
/// let domain = "domain.com";
/// let endpoint = "inventory/parts";
/// let id = "10512";
///
/// // Efficiently concatenate a new string
/// let mut url = delcat!(domain "/" endpoint "/" id);
/// assert_eq!(&*url, "domain.com/inventory/parts/10512");
///
/// let get = "get";
/// let status = "status";
///
/// // Concatenate to existing string.
/// let slice = delcat!(&mut url, "/" get "/" status);
/// assert_eq!(slice, "domain.com/inventory/parts/10512/get/status");
///
/// ```
///
/// # Implementation Notes
///
/// Every element (except the first optional one) MUST implement ConcatString trait.
#[macro_export]
macro_rules! delcat {
    ($input:expr, $($element:expr)*) => {{
        let out = $input;
        let mut required = 0;

        $(
            required += explotag_core::ConcatString::concat_len($element);
        )*

        let free = out.capacity() - out.len();
        if (free < required) {
            out.reserve(required - free);
        }

        $(
            explotag_core::ConcatString::concat_string($element, out);
        )*

        &*out
    }};

    ($($element:expr)+) => {{
        let mut required = 0;
        $(required += explotag_core::ConcatString::concat_len($element);)+
        let mut out = String::with_capacity(required);
        $(explotag_core::ConcatString::concat_string($element, &mut out);)+
        out
    }}
}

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

// open the database
thread_local! {
    pub static DB: Database = {
        // get config/correct path
        let project_dirs = directories::ProjectDirs::from("", "", "Explotag").expect("No home folder exists!");
        Database::open(project_dirs.data_local_dir()).expect("Failed to open database")
    };
}

//TODO: implementations of trait on enums can be done by enum_dispatch crate!
// https://docs.rs/enum_dispatch/latest/enum_dispatch/
