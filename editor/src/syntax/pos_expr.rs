use egui::text::LayoutJob;

use graphemy_syntax::{pos_expr::parse_pos_expr, Token, TokenType};

use crate::syntax::Highlighter;

/// Dummy struct to allow easy implementation of traits required for egui layout caching
#[derive(Debug, Default)]
struct PosExprHighlighter {}

impl PosExprHighlighter {
    /// Generates a layout job for the given expression and style
    pub fn highlight(&self, theme: &Highlighter, spec: &str) -> LayoutJob {
        let (rest, mut tokens) = parse_pos_expr(spec)
            .unwrap_or_else(|_| ("", vec![Token::new(spec, TokenType::Default)]));
        tokens.push(Token::new(rest, TokenType::Comment));
        theme.make_highlight(tokens)
    }
}

impl egui::util::cache::ComputerMut<(&Highlighter, &str), LayoutJob> for PosExprHighlighter {
    fn compute(&mut self, (theme, code): (&Highlighter, &str)) -> LayoutJob {
        self.highlight(theme, code)
    }
}

/// Wrapper function around [PosExprHighlighter::highlight] accessing the egui cache for the given layout job
pub fn highlight(ctx: &egui::Context, theme: &Highlighter, code: &str) -> LayoutJob {
    type HighlightCache<'a> = egui::util::cache::FrameCache<LayoutJob, PosExprHighlighter>;

    ctx.memory_mut(|memory| {
        let highlight_cache = memory.caches.cache::<HighlightCache<'_>>();
        highlight_cache.get((theme, code))
    })
}
