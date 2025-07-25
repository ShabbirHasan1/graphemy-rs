use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{LazyLock, RwLock},
};

use serde::{de::DeserializeOwned, Deserialize, Serialize};

use crate::{syntax::Highlighter, windows::char_editor::theme::CharEditTheme};

mod style;
pub use style::*;

/// A trait to unify config files which can be saved to toml and allow multiple profiles to be saved.
pub trait SaveToToml: Serialize + DeserializeOwned {
    /// Adds the type-specific directory to the path to which the file should be saved
    fn dir_path(path: &mut PathBuf);

    /// Returns a mutable reference to the name for editing
    fn name_mut(&mut self) -> &mut String;

    /// Returns a reference to the name for saving
    fn name(&self) -> &str;

    /// Saves the file to the path determined by `dir_path()` and `name()`.
    fn save(&self) {
        dirs::config_dir()
            .map(|mut path| {
                let out_string = toml::ser::to_string_pretty(self).ok()?;
                path.push("graphemy");
                Self::dir_path(&mut path);
                if !path.exists() {
                    std::fs::create_dir_all(&path).ok()?;
                }
                path.push(format!("{}.toml", self.name()));
                std::fs::File::create(path)
                    .ok()?
                    .write_all(out_string.as_bytes())
                    .ok()
            })
            .flatten();
    }

    /// Loads the data from a toml file
    fn load(path: &Path) -> Option<Self> {
        let mut stringbuf = String::new();
        std::fs::File::open(path)
            .ok()?
            .read_to_string(&mut stringbuf)
            .ok()?;
        toml::de::from_str(&stringbuf).ok()
    }

    /// Loads the data from a string
    fn load_str(data: &str) -> Option<Self> {
        toml::de::from_str(data).ok()
    }

    /// Finds all valid files in the directory defined by `dir_path()`
    fn find_files() -> Vec<(String, PathBuf)> {
        dirs::config_dir()
            .map(|mut path| {
                path.push("graphemy");
                Self::dir_path(&mut path);
                let themes = std::fs::read_dir(path)
                    .ok()?
                    .filter_map(|entry| {
                        let theme_path = entry.ok()?.path();
                        let theme = Self::load(&theme_path)?;
                        Some((theme.name().to_string(), theme_path))
                    })
                    .collect();
                Some(themes)
            })
            .flatten()
            .unwrap_or_default()
    }
}

/// Wrapper struct for all preferences
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Preferences {
    pub behavior: BehaviorPrefs,
    pub style: StylePrefs,
}

impl Default for Preferences {
    fn default() -> Self {
        let mut prefs = Self {
            behavior: BehaviorPrefs::default(),
            style: StylePrefs::default(),
        };
        prefs.style.highlighter = Some(Highlighter::build(
            prefs
                .style
                .syntax_theme
                .clone()
                .build(prefs.style.theme_base()),
            prefs.style.code_font_size,
        ));
        prefs
    }
}

impl Preferences {
    /// Loads preferences from toml using [dirs::config_dir]`/graphemy/preferences.toml`
    pub fn load() -> Self {
        let mut prefs: Preferences = dirs::config_dir()
            .map(|mut path| {
                path.push("graphemy");
                path.push("preferences.toml");
                let mut stringbuf = String::new();
                std::fs::File::open(path)
                    .ok()?
                    .read_to_string(&mut stringbuf)
                    .ok()?;
                toml::de::from_str(&stringbuf).ok()
            })
            .flatten()
            .unwrap_or_default();
        prefs.style.highlighter = Some(Highlighter::build(
            prefs
                .style
                .syntax_theme
                .clone()
                .build(prefs.style.theme_base()),
            prefs.style.code_font_size,
        ));
        prefs.style.char_edit_theme_built =
            Some(prefs.style.char_edit_theme.build(prefs.style.theme_base()));
        prefs.style.overrides = Some(prefs.style.theme.build());
        prefs
    }

    /// Saves the preferences
    pub fn save(&mut self) {
        self.style.highlighter = Some(Highlighter::build(
            self.style
                .syntax_theme
                .clone()
                .build(self.style.theme_base()),
            self.style.code_font_size,
        ));
        self.style.char_edit_theme_built =
            Some(self.style.char_edit_theme.build(self.style.theme_base()));
        self.style.overrides = Some(self.style.theme.build());
        dirs::config_dir().map(|mut path| {
            let out_string = toml::ser::to_string_pretty(self).ok()?;
            path.push("graphemy");
            if !path.exists() {
                std::fs::create_dir_all(&path).ok()?;
            }
            path.push("preferences.toml");
            std::fs::File::create(path)
                .ok()?
                .write_all(out_string.as_bytes())
                .ok()
        });
    }

    /// Returns the pregenerated syntax highlighting style
    pub fn get_highlighter(&self) -> &Highlighter {
        self.style.highlighter.as_ref().unwrap()
    }

    /// Returns the pregenerated character editor theme
    pub fn get_char_edit_theme(&self) -> &CharEditTheme {
        self.style.char_edit_theme_built.as_ref().unwrap()
    }
}

/// A global reference to the current preferences
pub static PREFERENCES: LazyLock<RwLock<Preferences>> =
    LazyLock::new(|| RwLock::new(Preferences::load()));

/// Behavior preferences
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BehaviorPrefs {
    pub open_in_window: TabTypes<bool>,
    pub always_save_to_file: bool,
    #[serde(default)]
    pub show_open_in_editor: bool,
}

impl Default for BehaviorPrefs {
    fn default() -> Self {
        Self {
            open_in_window: Default::default(),
            always_save_to_file: true,
            show_open_in_editor: false,
        }
    }
}

/// A parametrized type to define per tab type preferences.
/// Currently only used for open in window settings
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TabTypes<T: Default> {
    pub char_edit: T,
    pub parser_edit: T,
    pub typeset: T,
    pub chart: T,
    pub settings: T,
    #[serde(default)]
    pub composer: T,
}
