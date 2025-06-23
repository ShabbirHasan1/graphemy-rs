use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::{
    syntax::{Highlighter, HighlightingStyle},
    windows::char_editor::theme::CharEditTheme,
};

use super::SaveToToml;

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
