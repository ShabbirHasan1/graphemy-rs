use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SaveMetadata {
    name: String,
    native_name: String,
    designer: String,
    description: String,
    examples: Vec<String>,
    license: String,
}