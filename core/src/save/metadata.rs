use serde::{Deserialize, Serialize};

/// Metadata stored in the save file
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SaveMetadata {
    /// The standard romanized name of the script
    pub name: String,
    /// The name of the script in the romanization expected by the graphemy project
    pub native_name: String,
    /// Credit for the original designer, intended for cases where the implementer is not the original designer
    pub designer: String,
    /// A short description of the script
    pub description: String,
    /// A license if the script is intended to be used by others
    pub license: String,
}
