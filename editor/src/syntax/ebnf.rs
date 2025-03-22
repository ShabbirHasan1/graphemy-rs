use egui::text::LayoutJob;

use graphemy_syntax::{
    Token, TokenType,
    ebnf::parse_ebnf
};

use super::HighlightingStyle;

/// Dummy struct to allow easy implementation of egui traits for layout job caching
#[derive(Debug, Default)]
struct EbnfHighlighter {}

impl EbnfHighlighter {
    /// Generates a layout job for the given specification and style
    pub fn highlight(&self, theme: &HighlightingStyle, spec: &str) -> LayoutJob {
        let (rest, mut tokens) =
            parse_ebnf(spec).unwrap_or_else(|_| ("", vec![Token::new(spec, TokenType::Default)]));
        tokens.push(Token::new(rest, TokenType::Comment));
        let rule_names = tokens
            .iter()
            .filter_map(|t| match t {
                Token {
                    text,
                    token_type: TokenType::Function,
                } => Some(text.to_string()),
                _ => None,
            })
            .collect::<Vec<_>>();
        tokens.iter_mut().for_each(|t| {
            if rule_names.iter().any(|name| t.text == name) {
                t.token_type = TokenType::Function
            }
        });
        theme.make_highlight(tokens)
    }
}

impl egui::util::cache::ComputerMut<(&HighlightingStyle, &str), LayoutJob> for EbnfHighlighter {
    fn compute(&mut self, (theme, code): (&HighlightingStyle, &str)) -> LayoutJob {
        self.highlight(theme, code)
    }
}

/// Wrapper around [EbnfHighlighter::highlight] for accessing the egui cache
pub fn highlight(ctx: &egui::Context, theme: &HighlightingStyle, code: &str) -> LayoutJob {
    type HighlightCache<'a> = egui::util::cache::FrameCache<LayoutJob, EbnfHighlighter>;

    ctx.memory_mut(|memory| {
        let highlight_cache = memory.caches.cache::<HighlightCache<'_>>();
        highlight_cache.get((theme, code))
    })
}
