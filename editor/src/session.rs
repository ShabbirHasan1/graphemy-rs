use std::collections::HashSet;
use std::io::Read;
use std::{io::Write, path::PathBuf};

use serde::{Deserialize, Serialize};

/// Application state that is stored across sessions
#[derive(Debug, Serialize, Deserialize)]
pub struct SessionState {
    recent_path: PathBuf,
    recent_files: Vec<PathBuf>,
}

impl Default for SessionState {
    fn default() -> Self {
        if let Some(dir) = dirs::document_dir() {
            Self {
                recent_path: dir,
                recent_files: Vec::new(),
            }
        } else {
            Self {
                recent_path: ".".into(),
                recent_files: Vec::new(),
            }
        }
    }
}

fn remove_duplicates<T: Eq + Clone + std::hash::Hash>(value: &mut Vec<T>) {
    let mut seen = HashSet::new();
    value.retain(|v| seen.insert(v.clone()));
}

impl SessionState {
    /// Called when a file is opened or saved. Stores the directory in `recent_path` and adds the file to `recent_files`, truncating
    /// the queue if it is longer than 10 items
    pub fn access_file(&mut self, filename: &PathBuf) {
        if let Some(dir) = filename.parent() {
            self.recent_path = dir.to_path_buf();
        }
        self.recent_files.insert(0, filename.clone());
        remove_duplicates(&mut self.recent_files);
        if self.recent_files.len() > 10 {
            self.recent_files.pop();
        }
        self.store();
    }

    /// Returns the list of recently accessed files
    pub fn recent_files(&self) -> Vec<&str> {
        self.recent_files
            .iter()
            .filter_map(|s| s.to_str())
            .collect()
    }

    /// Returns the most recently used directory
    pub fn recent_path(&self) -> &str {
        self.recent_path.to_str().unwrap_or_default()
    }

    /// Stores the state on disk
    pub fn store(&self) {
        let mut state_dir = if let Some(dir) = dirs::state_dir() {
            dir
        } else if let Some(dir) = dirs::config_local_dir() {
            dir
        } else if let Some(dir) = dirs::home_dir() {
            dir
        } else {
            std::env::current_dir().unwrap_or_default()
        };
        state_dir.push("graphemy");
        if !state_dir.exists() {
            let _ = std::fs::create_dir_all(&state_dir);
        }
        state_dir.push("session.toml");
        if let Ok(s) = toml::to_string_pretty(self) {
            if let Ok(mut f) = std::fs::File::create(state_dir) {
                let _ = f.write_all(s.as_bytes());
            }
        }
    }

    /// Loads the state from disk, returning a default state if none could be found
    pub fn load() -> Self {
        let mut state_dir = if let Some(dir) = dirs::state_dir() {
            dir
        } else if let Some(dir) = dirs::config_local_dir() {
            dir
        } else if let Some(dir) = dirs::home_dir() {
            dir
        } else {
            std::env::current_dir().unwrap_or_default()
        };
        state_dir.push("graphemy/session.toml");
        if let Ok(mut f) = std::fs::File::open(state_dir) {
            let mut stringbuf = String::new();
            let _ = f.read_to_string(&mut stringbuf);
            if let Ok(state) = toml::from_str(&stringbuf) {
                return state;
            }
        }
        Self::default()
    }
}
