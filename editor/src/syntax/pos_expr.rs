use egui::text::LayoutJob;

use nom::{
    branch::alt,
    bytes::complete::tag,
    character::complete::{none_of, one_of},
    combinator::{map, opt, recognize},
    multi::many1,
    number::complete::recognize_float,
};
use nom::{IResult, Parser};
use nom_unicode::complete::{space0, space1};

use super::{HighlightingStyle, Token, TokenType};

/// Dummy struct to allow easy implementation of traits required for egui layout caching
#[derive(Debug, Default)]
struct PosExprHighlighter {}

impl PosExprHighlighter {
    /// Generates a layout job for the given expression and style
    pub fn highlight(&self, theme: &HighlightingStyle, spec: &str) -> LayoutJob {
        let (rest, mut tokens) = parse_pos_expr(spec)
            .unwrap_or_else(|_| ("", vec![Token::new(spec, TokenType::Default)]));
        tokens.push(Token::new(rest, TokenType::Comment));
        theme.make_highlight(tokens)
    }
}

impl egui::util::cache::ComputerMut<(&HighlightingStyle, &str), LayoutJob> for PosExprHighlighter {
    fn compute(&mut self, (theme, code): (&HighlightingStyle, &str)) -> LayoutJob {
        self.highlight(theme, code)
    }
}

/// Wrapper function around [PosExprHighlighter::highlight] accessing the egui cache for the given layout job
pub fn highlight(ctx: &egui::Context, theme: &HighlightingStyle, code: &str) -> LayoutJob {
    type HighlightCache<'a> = egui::util::cache::FrameCache<LayoutJob, PosExprHighlighter>;

    ctx.memory_mut(|memory| {
        let highlight_cache = memory.caches.cache::<HighlightCache<'_>>();
        highlight_cache.get((theme, code))
    })
}

/// Parses a position expression into tokens. This parser is more permissive than the one used to generate the AST.
fn parse_pos_expr(input: &str) -> IResult<&str, Vec<Token>> {
    map(
        many1(alt((
            scope,
            function,
            immediate,
            operator,
            variable,
            map(space1, |s| vec![Token::new(s, TokenType::Default)]),
        ))),
        |sub| sub.into_iter().flatten().collect(),
    )
    .parse(input)
}

/// Parses all accessors for positions, bounding boxes, and subcharacter counts
fn variable(input: &str) -> IResult<&str, Vec<Token>> {
    map(
        (
            opt((tag("$"), recognize(many1(none_of("."))), tag("."))),
            alt((tag("bb"), tag("size"), tag("pos"))),
            opt((tag("."), alt((tag("x"), tag("y"))), opt(immediate))),
        ),
        |(comp, selector, dir)| {
            let mut res = Vec::new();
            if let Some((dollar, name, dot)) = comp {
                res.push(Token::new(dollar, TokenType::Variable));
                res.push(Token::new(name, TokenType::Variable));
                res.push(Token::new(dot, TokenType::Default));
            }
            res.push(Token::new(selector, TokenType::Keyword));
            if let Some((dot, dir_sel, amt_opt)) = dir {
                res.push(Token::new(dot, TokenType::Default));
                res.push(Token::new(dir_sel, TokenType::Keyword));
                if let Some(mut amt) = amt_opt {
                    res.append(&mut amt);
                }
            }
            res
        },
    )
    .parse(input)
}

/// Parses all comparison and arithmetic operators
fn operator(input: &str) -> IResult<&str, Vec<Token>> {
    map(
        (
            space0,
            alt((
                recognize(one_of("+-*/%")),
                tag("=="),
                tag(">"),
                tag("<"),
                tag("!="),
                tag(">="),
                tag("<="),
            )),
            space0,
        ),
        |(sp1, op, sp2)| {
            vec![
                Token::new(sp1, TokenType::Default),
                Token::new(op, TokenType::Operator),
                Token::new(sp2, TokenType::Default),
            ]
        },
    )
    .parse(input)
}

/// Parses a parenthesized scope
fn scope(input: &str) -> IResult<&str, Vec<Token>> {
    map(
        (space0, tag("("), parse_pos_expr, opt(tag(")")), opt(space0)),
        |(spc1, opn, mut content, cls_opt, spc2)| {
            let open_tk = if cls_opt.is_some() {
                Token::new(opn, TokenType::Scope(0))
            } else {
                Token::new(opn, TokenType::Error)
            };
            let mut res = vec![
                Token::new(spc1, TokenType::Default),
                open_tk,
            ];
            res.append(&mut content);
            if let Some(cls) = cls_opt {
                res.push(Token::new(cls, TokenType::Scope(0)));
            }
            if let Some(spc) = spc2 {
                res.push(Token::new(spc, TokenType::Default));
            }
            res
        },
    )
    .parse(input)
}

/// Parses minimum and maximum functions
fn function(input: &str) -> IResult<&str, Vec<Token>> {
    map(
        (
            alt((tag("min"), tag("max"))),
            tag("("),
            many1(alt((
                parse_pos_expr,
                map(recognize((tag(","), space0)), |comma| {
                    vec![Token::new(comma, TokenType::Operator)]
                }),
            ))),
            opt(tag(")")),
        ),
        |(fname, opn, content, cls_opt)| {
            let open_tk = if cls_opt.is_some() {
                Token::new(opn, TokenType::Scope(0))
            } else {
                Token::new(opn, TokenType::Error)
            };
            let mut res = vec![
                Token::new(fname, TokenType::Function),
                open_tk,
            ];
            res.append(&mut content.into_iter().flatten().collect());
            if let Some(cls) = cls_opt {
                res.push(Token::new(cls, TokenType::Scope(0)));
            }
            res
        },
    )
    .parse(input)
}

/// Parses a floating point immediate
fn immediate(input: &str) -> IResult<&str, Vec<Token>> {
    map((space0, recognize_float, space0), |(sp1, num, sp2)| {
        vec![
            Token::new(sp1, TokenType::Default),
            Token::new(num, TokenType::Immediate),
            Token::new(sp2, TokenType::Default),
        ]
    })
    .parse(input)
}
