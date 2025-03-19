use serde::{Deserialize, Serialize};
pub mod database;
mod list;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {}
