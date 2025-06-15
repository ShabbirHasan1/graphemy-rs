//! This is data only required for the editor GUI, but since it should be stored in the file the definitions live here

use glam::Vec2;
use serde::{Deserialize, Serialize};

/// Per-file settings in the editor
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditorSettings {
    /// Custom guide lines to display in the character editor
    pub guides: Vec<EditorGuide>,
    /// Whether or not to display the default grid
    pub default_grid: bool,
}

impl Default for EditorSettings {
    fn default() -> Self {
        Self {
            guides: Vec::new(),
            default_grid: true,
        }
    }
}

/// A custom editor guide line
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EditorGuide {
    pub origin: Vec2,
    pub angle: f32,
}
