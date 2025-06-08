//! This is data only required for the editor GUI, but since it should be stored in the file the definitions live here

use glam::Vec2;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditorSettings {
    pub guides: Vec<EditorGuide>,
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

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EditorGuide {
    pub origin: Vec2,
    pub angle: f32,
}
