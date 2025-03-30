use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SaveMetadata {
    pub name: String,
    pub native_name: String,
    pub designer: String,
    pub description: String,
    pub license: String,
}
