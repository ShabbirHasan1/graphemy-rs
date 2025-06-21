use std::{
    io::{Read, Write},
    path::PathBuf,
    sync::{LazyLock, Mutex},
};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Preferences {
    pub behavior: BehaviorPrefs,
    pub style: StylePrefs,
}

impl Preferences {
    pub fn load() -> Self {
        dirs::config_dir()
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
            .unwrap_or_default()
    }

    pub fn save(&self) {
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
}

pub static PREFERENCES: LazyLock<Mutex<Preferences>> =
    LazyLock::new(|| Mutex::new(Preferences::load()));

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BehaviorPrefs {
    pub open_in_window: TabTypes<bool>,
    pub always_save_to_file: bool,
}

impl Default for BehaviorPrefs {
    fn default() -> Self {
        Self {
            open_in_window: Default::default(),
            always_save_to_file: true,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TabTypes<T: Default> {
    pub char_edit: T,
    pub parser_edit: T,
    pub typeset: T,
    pub chart: T,
    pub settings: T,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub enum ColorTheme {
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub enum SyntaxTheme {
    #[default]
    Default,
    File(PathBuf),
    Custom(),
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StylePrefs {
    pub color_theme: ColorTheme,
    pub syntax_theme: SyntaxTheme,
}
