use egui::text::LayoutJob;

use graphemy_syntax::{cond_expr::parse_cond_expr, Token, TokenType};

use super::HighlightingStyle;

/// Dummy struct to allow easy implementation of traits required for egui layout caching
#[derive(Debug, Default)]
struct CondExprHighlighter {}

impl CondExprHighlighter {
    /// Generates a layout job for the given expression and style
    pub fn highlight(&self, theme: &HighlightingStyle, spec: &str) -> LayoutJob {
        let (rest, mut tokens) = parse_cond_expr(spec)
            .unwrap_or_else(|_| ("", vec![Token::new(spec, TokenType::Default)]));
        tokens.push(Token::new(rest, TokenType::Comment));
        theme.make_highlight(tokens)
    }
}

impl egui::util::cache::ComputerMut<(&HighlightingStyle, &str), LayoutJob> for CondExprHighlighter {
    fn compute(&mut self, (theme, code): (&HighlightingStyle, &str)) -> LayoutJob {
        self.highlight(theme, code)
    }
}

/// Wrapper function around [CondExprHighlighter::highlight] accessing the egui cache for the given layout job
pub fn highlight(ctx: &egui::Context, theme: &HighlightingStyle, code: &str) -> LayoutJob {
    type HighlightCache<'a> = egui::util::cache::FrameCache<LayoutJob, CondExprHighlighter>;

    ctx.memory_mut(|memory| {
        let highlight_cache = memory.caches.cache::<HighlightCache<'_>>();
        highlight_cache.get((theme, code))
    })
}
