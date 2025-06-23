use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::{
    syntax::{Highlighter, HighlightingStyle},
    util::ColorSpec,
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
        let mut base = match self {
            Self::Dark => egui::Visuals::dark(),
            Self::Light => egui::Visuals::light(),
        };
        base.window_shadow = egui::epaint::Shadow {
            offset: [8, 8],
            color: egui::Color32::from_black_alpha(80),
            ..Default::default()
        };
        base.window_corner_radius = egui::CornerRadius::same(2);
        base.menu_corner_radius = egui::CornerRadius::ZERO;
        base.popup_shadow = egui::epaint::Shadow::NONE;
        base.collapsing_header_frame = true;
        base.widgets.noninteractive.corner_radius = egui::CornerRadius::ZERO;
        base.widgets.inactive.corner_radius = egui::CornerRadius::ZERO;
        base.widgets.hovered.corner_radius = egui::CornerRadius::ZERO;
        base.widgets.active.corner_radius = egui::CornerRadius::ZERO;
        base.widgets.open.corner_radius = egui::CornerRadius::ZERO;
        base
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

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WidgetTheme {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bg_fill: Option<ColorSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weak_bg_fill: Option<ColorSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bg_stroke: Option<ColorSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fg_stroke: Option<ColorSpec>,
}

impl WidgetTheme {
    fn apply(&self, to: &mut egui::style::WidgetVisuals) {
        if let Some(bg_fill) = self.bg_fill {
            to.bg_fill = bg_fill.into();
        }
        if let Some(weak_bg_fill) = self.weak_bg_fill {
            to.weak_bg_fill = weak_bg_fill.into();
        }
        if let Some(bg_stroke) = self.bg_stroke {
            to.bg_stroke.color = bg_stroke.into();
        }
        if let Some(fg_stroke) = self.fg_stroke {
            to.fg_stroke.color = fg_stroke.into();
        }
    }

    fn is_empty(&self) -> bool {
        self.bg_fill.is_none()
            && self.weak_bg_fill.is_none()
            && self.bg_stroke.is_none()
            && self.fg_stroke.is_none()
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UiOverrides {
    pub name: String,
    pub base: ColorTheme,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub faint_bg: Option<ColorSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extreme_bg: Option<ColorSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code_bg: Option<ColorSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sel_bg: Option<ColorSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sel_fg: Option<ColorSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warn_fg: Option<ColorSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_fg: Option<ColorSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<ColorSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_fill: Option<ColorSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_stroke: Option<ColorSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel_fill: Option<ColorSpec>,
    #[serde(default, skip_serializing_if = "WidgetTheme::is_empty")]
    pub widget_noninteractive: WidgetTheme,
    #[serde(default, skip_serializing_if = "WidgetTheme::is_empty")]
    pub widget_inactive: WidgetTheme,
    #[serde(default, skip_serializing_if = "WidgetTheme::is_empty")]
    pub widget_hovered: WidgetTheme,
    #[serde(default, skip_serializing_if = "WidgetTheme::is_empty")]
    pub widget_active: WidgetTheme,
    #[serde(default, skip_serializing_if = "WidgetTheme::is_empty")]
    pub widget_open: WidgetTheme,
}

impl UiOverrides {
    fn apply(&self, to: &mut egui::Visuals) {
        if let Some(faint_bg) = self.faint_bg {
            to.faint_bg_color = faint_bg.into();
        }
        if let Some(extreme_bg) = self.extreme_bg {
            to.extreme_bg_color = extreme_bg.into();
        }
        if let Some(code_bg) = self.code_bg {
            to.code_bg_color = code_bg.into();
        }
        if let Some(sel_bg) = self.sel_bg {
            to.selection.bg_fill = sel_bg.into();
        }
        if let Some(sel_fg) = self.sel_fg {
            to.selection.stroke.color = sel_fg.into();
        }
        if let Some(warn_fg) = self.warn_fg {
            to.warn_fg_color = warn_fg.into();
        }
        if let Some(error_fg) = self.error_fg {
            to.error_fg_color = error_fg.into();
        }
        if let Some(link) = self.link {
            to.hyperlink_color = link.into();
        }
        if let Some(window_fill) = self.window_fill {
            to.window_fill = window_fill.into();
        }
        if let Some(window_stroke) = self.window_stroke {
            to.window_stroke.color = window_stroke.into();
        }
        if let Some(panel_fill) = self.panel_fill {
            to.panel_fill = panel_fill.into();
        }
        self.widget_noninteractive
            .apply(&mut to.widgets.noninteractive);
        self.widget_inactive.apply(&mut to.widgets.inactive);
        self.widget_hovered.apply(&mut to.widgets.hovered);
        self.widget_active.apply(&mut to.widgets.active);
        self.widget_open.apply(&mut to.widgets.open);
    }

    fn new(base: ColorTheme) -> Self {
        Self {
            name: "default".to_string(),
            base,
            ..Default::default()
        }
    }
}

impl SaveToToml for UiOverrides {
    fn dir_path(path: &mut PathBuf) {
        path.push("themes");
        path.push("ui");
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn name_mut(&mut self) -> &mut String {
        &mut self.name
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum UiTheme {
    Base(ColorTheme),
    File(PathBuf),
    Custom(UiOverrides),
}

impl Default for UiTheme {
    fn default() -> Self {
        Self::Base(ColorTheme::Dark)
    }
}

impl UiTheme {
    pub fn build(&self) -> UiOverrides {
        match self {
            Self::Base(base) => UiOverrides::new(*base),
            Self::File(path) => {
                UiOverrides::load(path).unwrap_or_else(|| UiOverrides::new(ColorTheme::Dark))
            }
            Self::Custom(theme) => theme.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StylePrefs {
    pub theme: UiTheme,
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
    #[serde(default, skip_serializing, skip_deserializing)]
    pub overrides: Option<UiOverrides>,
}

fn default_code_font_size() -> f32 {
    12.0
}

impl Default for StylePrefs {
    fn default() -> Self {
        Self {
            theme: UiTheme::Base(ColorTheme::Dark),
            code_font_size: 12.0,
            syntax_theme: SyntaxTheme::Default,
            char_edit_theme: StructureTheme::Default,
            highlighter: None,
            char_edit_theme_built: None,
            overrides: None,
        }
    }
}

impl StylePrefs {
    pub fn theme_base(&self) -> ColorTheme {
        match &self.theme {
            UiTheme::Base(base) => *base,
            _ => {
                if let Some(overrides) = &self.overrides {
                    overrides.base
                } else {
                    ColorTheme::Dark
                }
            }
        }
    }

    pub fn make_egui(&self) -> egui::Visuals {
        match self.theme {
            UiTheme::Base(base) => base.make_egui(),
            _ => {
                let mut base = self.overrides.as_ref().unwrap().base.make_egui();
                self.overrides.as_ref().unwrap().apply(&mut base);
                base
            }
        }
    }

    pub fn get_editor_bg(&self) -> egui::Color32 {
        match &self.highlighter {
            Some(hl) => hl.editor_bg,
            None => match self.theme_base() {
                ColorTheme::Dark => egui::Color32::BLACK,
                ColorTheme::Light => egui::Color32::WHITE,
            },
        }
    }
}
