use std::{
    collections::HashMap,
    hash::Hasher,
    io::{Read, Write},
    path::Path,
    str::FromStr,
    sync::Arc,
};

use egui::{text::LayoutJob, Galley, Ui};
use graphemy::parsing::ParseRuleType;

use graphemy_syntax::{Token, TokenType};
use serde::{Deserialize, Serialize};

use crate::{
    preferences::{ColorTheme, PREFERENCES},
    util::ColorSpec,
};

pub mod cond_expr;
pub mod ebnf;
pub mod pos_expr;
pub mod rhai;

/// Returns an appropriate layout function for use in the parser editor
pub fn get_layouter(rtype: &ParseRuleType) -> impl Fn(&Ui, &str, f32) -> Arc<Galley> {
    match rtype {
        ParseRuleType::Ebnf => |ui: &egui::Ui, string: &str, wrap_width: f32| {
            let mut layout_job = ebnf::highlight(
                ui.ctx(),
                PREFERENCES.lock().unwrap().get_highlighter(),
                string,
            );
            layout_job.wrap.max_width = wrap_width;
            ui.fonts(|f| f.layout_job(layout_job))
        },
        ParseRuleType::Script => |ui: &egui::Ui, string: &str, wrap_width: f32| {
            let mut layout_job = rhai::highlight(
                ui.ctx(),
                PREFERENCES.lock().unwrap().get_highlighter(),
                string,
            );
            layout_job.wrap.max_width = wrap_width;
            ui.fonts(|f| f.layout_job(layout_job))
        },
        _ => |ui: &egui::Ui, string: &str, wrap_width: f32| {
            let mut layout_job = egui::text::LayoutJob::default();
            layout_job.append(
                string,
                0.0,
                egui::TextFormat::simple(egui::FontId::monospace(12.0), egui::Color32::WHITE),
            );
            layout_job.wrap.max_width = wrap_width;
            ui.fonts(|f| f.layout_job(layout_job))
        },
    }
}

/// A highlighting color/style theme
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HighlightingStyle {
    pub name: String,
    pub styles: Vec<(TokenType, TokenStyle)>,
    pub default_style: TokenStyle,
    pub editor_bg: ColorSpec,
}

impl HighlightingStyle {
    pub fn save(&self) {
        dirs::config_dir()
            .map(|mut path| {
                let out_string = toml::ser::to_string_pretty(self).ok()?;
                path.push("graphemy");
                path.push("themes");
                path.push("syntax");
                if !path.exists() {
                    std::fs::create_dir_all(&path).ok()?;
                }
                path.push(format!("{}.toml", self.name));
                std::fs::File::create(path)
                    .ok()?
                    .write_all(out_string.as_bytes())
                    .ok()
            })
            .flatten();
    }

    pub fn load(path: &Path) -> Option<Self> {
        let mut stringbuf = String::new();
        std::fs::File::open(path)
            .ok()?
            .read_to_string(&mut stringbuf)
            .ok()?;
        toml::de::from_str(&stringbuf).ok()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenStyle {
    pub color: ColorSpec,
    pub bgcolor: Option<ColorSpec>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bold: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub italic: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub underlined: bool,
}

impl TokenStyle {
    pub fn build(&self, size: f32) -> egui::TextFormat {
        let font_id = if self.bold {
            egui::FontId::new(size, egui::FontFamily::Name("dejavumono_bold".into()))
        } else {
            egui::FontId::monospace(size)
        };
        let mut fmt = egui::TextFormat::simple(font_id, (&self.color).into());
        fmt.italics = self.italic;
        if self.underlined {
            fmt.underline = egui::Stroke::new(1.0, &self.color)
        }
        if let Some(ref bgcol) = self.bgcolor {
            fmt.background = bgcol.into()
        }
        fmt
    }
}

impl From<ColorSpec> for TokenStyle {
    fn from(value: ColorSpec) -> Self {
        Self {
            color: value,
            bgcolor: None,
            bold: false,
            italic: false,
            underlined: false,
        }
    }
}

impl std::hash::Hash for HighlightingStyle {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.name.hash(state);
    }
}

impl HighlightingStyle {
    // Generates a basic default style currently using egui builtin colors for dev convenience
    pub fn default(base: ColorTheme) -> Self {
        let mut styles = Vec::new();
        match base {
            ColorTheme::Dark => {
                styles.push((
                    TokenType::Default,
                    ColorSpec::from_str("DCDCDC").unwrap().into(),
                ));
                styles.push((
                    TokenType::Comment,
                    ColorSpec::from_str("006400").unwrap().into(),
                ));
                styles.push((TokenType::Keyword, {
                    let mut style: TokenStyle = ColorSpec::from_str("ADD8E6").unwrap().into();
                    style.bold = true;
                    style
                }));
                styles.push((
                    TokenType::Function,
                    ColorSpec::from_str("ADD8E6").unwrap().into(),
                ));
                styles.push((
                    TokenType::Variable,
                    ColorSpec::from_str("90EE90").unwrap().into(),
                ));
                styles.push((
                    TokenType::Immediate,
                    ColorSpec::from_str("FFFFE0").unwrap().into(),
                ));
                styles.push((
                    TokenType::String,
                    ColorSpec::from_str("FF8080").unwrap().into(),
                ));
                styles.push((
                    TokenType::Error,
                    ColorSpec::from_str("FF0000").unwrap().into(),
                ));
            }
            ColorTheme::Light => {
                styles.push((
                    TokenType::Default,
                    ColorSpec::from_str("101010").unwrap().into(),
                ));
                styles.push((
                    TokenType::Comment,
                    ColorSpec::from_str("CDCDCD").unwrap().into(),
                ));
                styles.push((TokenType::Keyword, {
                    let mut style: TokenStyle = ColorSpec::from_str("0080FF").unwrap().into();
                    style.bold = true;
                    style
                }));
                styles.push((
                    TokenType::Function,
                    ColorSpec::from_str("0080FF").unwrap().into(),
                ));
                styles.push((
                    TokenType::Variable,
                    ColorSpec::from_str("008000").unwrap().into(),
                ));
                styles.push((
                    TokenType::Immediate,
                    ColorSpec::from_str("2121ff").unwrap().into(),
                ));
                styles.push((
                    TokenType::String,
                    ColorSpec::from_str("bb2214").unwrap().into(),
                ));
                styles.push((
                    TokenType::Error,
                    ColorSpec::from_str("FF0000").unwrap().into(),
                ));
            }
        }
        let default_style = styles[0].1.clone();
        Self {
            name: "default".to_string(),
            styles,
            default_style,
            editor_bg: match base {
                ColorTheme::Dark => ColorSpec {
                    r: 16,
                    g: 16,
                    b: 16,
                },
                ColorTheme::Light => ColorSpec::white(),
            },
        }
    }
}

#[derive(Debug, Clone)]
pub struct Highlighter {
    name: String,
    refreshed: std::time::Instant,
    styles: HashMap<TokenType, egui::TextFormat>,
    default_style: egui::TextFormat,
    pub editor_bg: egui::Color32,
}

impl Highlighter {
    pub fn build(style: HighlightingStyle, size: f32) -> Self {
        Self {
            name: style.name,
            refreshed: std::time::Instant::now(),
            styles: style
                .styles
                .into_iter()
                .map(|(k, v)| (k, v.build(size)))
                .collect(),
            default_style: style.default_style.build(size),
            editor_bg: style.editor_bg.into(),
        }
    }

    /// Gets the syling to apply to the given token type
    fn get(&self, token_type: TokenType) -> egui::TextFormat {
        self.styles
            .get(&token_type)
            .cloned()
            .unwrap_or(self.default_style.clone())
    }

    /// Converts tokens into a layout job with the styles defined in this `HighlightingStyle` applied
    pub fn make_highlight(&self, input: Vec<Token>) -> LayoutJob {
        let mut job = LayoutJob::default();
        for token in input {
            job.append(token.text, 0.0, self.get(token.token_type));
        }
        job
    }
}

impl std::hash::Hash for Highlighter {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.name.hash(state);
        self.refreshed.hash(state);
    }
}
