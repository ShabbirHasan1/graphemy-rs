use serde::{Deserialize, Serialize};

use crate::{
    preferences::SaveToToml,
    windows::tab::{DockSurface, StoredDockState},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NamedDockState {
    name: String,
    surfaces: Vec<DockSurface>,
    focused: (usize, usize),
}

impl From<NamedDockState> for StoredDockState {
    fn from(value: NamedDockState) -> Self {
        Self {
            surfaces: value.surfaces,
            focused: value.focused,
        }
    }
}

impl StoredDockState {
    pub fn named(self, name: String) -> NamedDockState {
        NamedDockState {
            name,
            surfaces: self.surfaces,
            focused: self.focused,
        }
    }
}

impl SaveToToml for NamedDockState {
    fn dir_path(path: &mut std::path::PathBuf) {
        path.push("layouts")
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn name_mut(&mut self) -> &mut String {
        &mut self.name
    }
}
