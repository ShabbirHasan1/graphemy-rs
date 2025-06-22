use std::{collections::HashMap, hash::Hasher, str::FromStr, sync::Arc};

use egui::{text::LayoutJob, Galley, Ui};
use graphemy::parsing::ParseRuleType;

use graphemy_syntax::{Token, TokenType};
use serde::{Deserialize, Serialize};

use crate::{preferences::PREFERENCES, util::ColorSpec};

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
    pub styles: HashMap<TokenType, TokenStyle>,
    pub default_style: TokenStyle,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenStyle {
    color: ColorSpec,
    bgcolor: Option<ColorSpec>,
    bold: bool,
    italic: bool,
    underlined: bool,
}

impl TokenStyle {
    pub fn build(&self, size: f32) -> egui::TextFormat {
        let font_id = if self.bold {
            egui::FontId::new(size, egui::FontFamily::Name("DejaVuSansMono-Bold".into()))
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

impl Default for HighlightingStyle {
    // Generates a basic default style currently using egui builtin colors for dev convenience
    fn default() -> Self {
        let mut styles = HashMap::new();
        styles.insert(
            TokenType::Default,
            ColorSpec::from_str("DCDCDC").unwrap().into(),
        );
        styles.insert(
            TokenType::Comment,
            ColorSpec::from_str("006400").unwrap().into(),
        );
        styles.insert(TokenType::Keyword, {
            let mut style: TokenStyle = ColorSpec::from_str("ADD8E6").unwrap().into();
            style.italic = true;
            style
        });
        styles.insert(
            TokenType::Function,
            ColorSpec::from_str("ADD8E6").unwrap().into(),
        );
        styles.insert(
            TokenType::Variable,
            ColorSpec::from_str("90EE90").unwrap().into(),
        );
        styles.insert(
            TokenType::Immediate,
            ColorSpec::from_str("FFFFE0").unwrap().into(),
        );
        styles.insert(
            TokenType::String,
            ColorSpec::from_str("FF8080").unwrap().into(),
        );
        styles.insert(
            TokenType::Error,
            ColorSpec::from_str("FF0000").unwrap().into(),
        );
        Self {
            name: "default".to_string(),
            styles,
            default_style: ColorSpec::from_str("DCDCDC").unwrap().into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Highlighter {
    name: String,
    styles: HashMap<TokenType, egui::TextFormat>,
    default_style: egui::TextFormat,
}

impl Highlighter {
    pub fn build(style: HighlightingStyle, size: f32) -> Self {
        Self {
            name: style.name,
            styles: style
                .styles
                .into_iter()
                .map(|(k, v)| (k, v.build(size)))
                .collect(),
            default_style: style.default_style.build(size),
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
    }
}
