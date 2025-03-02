use std::{collections::HashMap, hash::Hasher, sync::Arc};

use egui::{text::LayoutJob, Galley, Ui};
use graphemy::parsing::ParseRuleType;

pub mod ebnf;
pub mod pos_expr;
pub mod rhai;

pub fn get_layouter(rtype: &ParseRuleType) -> impl Fn(&Ui, &str, f32) -> Arc<Galley> {
    match rtype {
        ParseRuleType::Ebnf => |ui: &egui::Ui, string: &str, wrap_width: f32| {
            let mut layout_job = ebnf::highlight(ui.ctx(), &HighlightingStyle::default(), string);
            layout_job.wrap.max_width = wrap_width;
            ui.fonts(|f| f.layout_job(layout_job))
        },
        ParseRuleType::Script => |ui: &egui::Ui, string: &str, wrap_width: f32| {
            let mut layout_job = rhai::highlight(ui.ctx(), &HighlightingStyle::default(), string);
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

#[derive(Debug, Default, Hash, PartialEq, Eq)]
pub enum TokenType {
    #[default]
    Default,
    Variable,
    Immediate,
    String,
    Function,
    Operator,
    Keyword,
    Scope(u32),
    Comment,
    Error,
}

pub struct Token<'a> {
    text: &'a str,
    token_type: TokenType,
}

impl<'a> Token<'a> {
    fn new(text: &'a str, token_type: TokenType) -> Self {
        Self { text, token_type }
    }
}

#[derive(Debug)]
pub struct HighlightingStyle {
    name: String,
    styles: HashMap<TokenType, egui::TextFormat>,
}

impl std::hash::Hash for HighlightingStyle {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.name.hash(state);
    }
}

impl Default for HighlightingStyle {
    fn default() -> Self {
        let mut styles = HashMap::new();
        styles.insert(
            TokenType::Default,
            egui::TextFormat::simple(egui::FontId::monospace(12.0), egui::Color32::LIGHT_GRAY),
        );
        styles.insert(
            TokenType::Comment,
            egui::TextFormat::simple(egui::FontId::monospace(12.0), egui::Color32::DARK_GREEN),
        );
        styles.insert(TokenType::Keyword, {
            let mut style =
                egui::TextFormat::simple(egui::FontId::monospace(12.0), egui::Color32::LIGHT_BLUE);
            style.italics = true;
            style
        });
        styles.insert(
            TokenType::Function,
            egui::TextFormat::simple(egui::FontId::monospace(12.0), egui::Color32::LIGHT_BLUE),
        );
        styles.insert(
            TokenType::Variable,
            egui::TextFormat::simple(egui::FontId::monospace(12.0), egui::Color32::LIGHT_GREEN),
        );
        styles.insert(
            TokenType::Immediate,
            egui::TextFormat::simple(egui::FontId::monospace(12.0), egui::Color32::LIGHT_YELLOW),
        );
        styles.insert(
            TokenType::String,
            egui::TextFormat::simple(egui::FontId::monospace(12.0), egui::Color32::LIGHT_RED),
        );
        styles.insert(
            TokenType::Error,
            egui::TextFormat::simple(egui::FontId::monospace(12.0), egui::Color32::RED),
        );
        Self {
            name: "default".to_string(),
            styles,
        }
    }
}

impl HighlightingStyle {
    fn get(&self, token_type: TokenType) -> egui::TextFormat {
        self.styles.get(&token_type).cloned().unwrap_or_else(|| {
            egui::TextFormat::simple(egui::FontId::monospace(12.0), egui::Color32::LIGHT_GRAY)
        })
    }

    pub fn make_highlight(&self, input: Vec<Token>) -> LayoutJob {
        let mut job = LayoutJob::default();
        for token in input {
            job.append(token.text, 0.0, self.get(token.token_type));
        }
        job
    }
}
