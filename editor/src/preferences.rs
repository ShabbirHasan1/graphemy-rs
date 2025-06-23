use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{LazyLock, RwLock},
};

use serde::{de::DeserializeOwned, Deserialize, Serialize};

use crate::{
    syntax::{Highlighter, HighlightingStyle},
    windows::char_editor::theme::CharEditTheme,
};

pub trait SaveToToml: Serialize + DeserializeOwned {
    fn dir_path(&self, path: &mut PathBuf);

    fn name(&self) -> &str;

    fn save(&self) {
        dirs::config_dir()
            .map(|mut path| {
                let out_string = toml::ser::to_string_pretty(self).ok()?;
                path.push("graphemy");
                self.dir_path(&mut path);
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

    fn load(path: &Path) -> Option<Self> {
        let mut stringbuf = String::new();
        std::fs::File::open(path)
            .ok()?
            .read_to_string(&mut stringbuf)
            .ok()?;
        toml::de::from_str(&stringbuf).ok()
    }

    fn find_files() -> Vec<(String, PathBuf)> {
        dirs::config_dir()
            .map(|mut path| {
                path.push("graphemy");
                path.push("themes");
                path.push("syntax");
                let themes = std::fs::read_dir(path)
                    .ok()?
                    .filter_map(|entry| {
                        let theme_path = entry.ok()?.path();
                        let theme = HighlightingStyle::load(&theme_path)?;
                        Some((theme.name.clone(), theme_path))
                    })
                    .collect();
                Some(themes)
            })
            .flatten()
            .unwrap_or_default()
    }
}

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
                .build(prefs.style.color_theme),
            prefs.style.code_font_size,
        ));
        prefs
    }
}

impl Preferences {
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
                .build(prefs.style.color_theme),
            prefs.style.code_font_size,
        ));
        prefs.style.char_edit_theme_built =
            Some(prefs.style.char_edit_theme.build(prefs.style.color_theme));
        prefs
    }

    pub fn save(&mut self) {
        self.style.highlighter = Some(Highlighter::build(
            self.style
                .syntax_theme
                .clone()
                .build(self.style.color_theme),
            self.style.code_font_size,
        ));
        self.style.char_edit_theme_built =
            Some(self.style.char_edit_theme.build(self.style.color_theme));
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

    pub fn get_highlighter(&self) -> &Highlighter {
        self.style.highlighter.as_ref().unwrap()
    }

    pub fn get_char_edit_theme(&self) -> &CharEditTheme {
        self.style.char_edit_theme_built.as_ref().unwrap()
    }
}

pub static PREFERENCES: LazyLock<RwLock<Preferences>> =
    LazyLock::new(|| RwLock::new(Preferences::load()));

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

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub enum ColorTheme {
    #[default]
    Dark,
    Light,
}

impl ColorTheme {
    pub fn make_egui(&self) -> egui::Visuals {
        let base = match self {
            Self::Dark => egui::Visuals::dark(),
            Self::Light => egui::Visuals::light(),
        };
        egui::Visuals {
            window_shadow: egui::epaint::Shadow {
                offset: [8, 8],
                color: egui::Color32::from_black_alpha(80),
                ..Default::default()
            },
            window_corner_radius: egui::CornerRadius::same(2),
            menu_corner_radius: egui::CornerRadius::ZERO,
            popup_shadow: egui::epaint::Shadow::NONE,
            collapsing_header_frame: true,
            ..base
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub enum SyntaxTheme {
    #[default]
    Default,
    File(PathBuf),
    Custom(HighlightingStyle),
}

impl SyntaxTheme {
    pub fn is_default(&self) -> bool {
        matches!(self, Self::Default)
    }
}

impl SyntaxTheme {
    pub fn build(&self, base: ColorTheme) -> HighlightingStyle {
        match self {
            SyntaxTheme::Default => HighlightingStyle::default(base),
            SyntaxTheme::File(path) => {
                HighlightingStyle::load(path).unwrap_or_else(|| HighlightingStyle::default(base))
            }
            SyntaxTheme::Custom(theme) => theme.clone(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub enum StructureTheme {
    #[default]
    Default,
    File(PathBuf),
    Custom(CharEditTheme),
}

impl StructureTheme {
    fn is_default(&self) -> bool {
        matches!(self, Self::Default)
    }

    pub fn build(&self, base: ColorTheme) -> CharEditTheme {
        match self {
            Self::Default => CharEditTheme::new(base),
            Self::File(path) => {
                CharEditTheme::load(path).unwrap_or_else(|| CharEditTheme::new(base))
            }
            Self::Custom(theme) => theme.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StylePrefs {
    pub color_theme: ColorTheme,
    #[serde(default = "default_code_font_size")]
    pub code_font_size: f32,
    #[serde(default, skip_serializing_if = "SyntaxTheme::is_default")]
    pub syntax_theme: SyntaxTheme,
    #[serde(default, skip_serializing_if = "StructureTheme::is_default")]
    pub char_edit_theme: StructureTheme,
    #[serde(default, skip_serializing, skip_deserializing)]
    pub highlighter: Option<Highlighter>,
    #[serde(default, skip_serializing, skip_deserializing)]
    pub char_edit_theme_built: Option<CharEditTheme>,
}

fn default_code_font_size() -> f32 {
    12.0
}

impl Default for StylePrefs {
    fn default() -> Self {
        Self {
            color_theme: ColorTheme::Dark,
            code_font_size: 12.0,
            syntax_theme: SyntaxTheme::Default,
            char_edit_theme: StructureTheme::Default,
            highlighter: None,
            char_edit_theme_built: None,
        }
    }
}

impl StylePrefs {
    pub fn get_editor_bg(&self) -> egui::Color32 {
        match &self.highlighter {
            Some(hl) => hl.editor_bg,
            None => match self.color_theme {
                ColorTheme::Dark => egui::Color32::BLACK,
                ColorTheme::Light => egui::Color32::WHITE,
            },
        }
    }
}
