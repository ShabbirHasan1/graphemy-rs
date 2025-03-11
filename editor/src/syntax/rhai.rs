use egui::text::LayoutJob;

use nom::{
    branch::alt,
    bytes::complete::tag,
    character::complete::{none_of, one_of},
    combinator::{map, not, opt, peek, recognize},
    multi::{many0, many1, many_m_n},
    number::complete::recognize_float,
};
use nom::{IResult, Parser};
use nom_unicode::complete::{alphanumeric1, space0, space1};

use super::{HighlightingStyle, Token, TokenType};

/// Dummy struct to allow easy implementation of egui traits for layout job caching
#[derive(Debug, Default)]
struct RhaiHighlighter {}

impl RhaiHighlighter {
    /// Generates a layout job for the given script and style
    pub fn highlight(&self, theme: &HighlightingStyle, spec: &str) -> LayoutJob {
        let (rest, mut tokens) =
            parse_rhai(spec).unwrap_or_else(|_| ("", vec![Token::new(spec, TokenType::Default)]));
        tokens.push(Token::new(rest, TokenType::Comment));
        theme.make_highlight(tokens)
    }
}

impl egui::util::cache::ComputerMut<(&HighlightingStyle, &str), LayoutJob> for RhaiHighlighter {
    fn compute(&mut self, (theme, code): (&HighlightingStyle, &str)) -> LayoutJob {
        self.highlight(theme, code)
    }
}

/// Wrapper function around [RhaiHighlighter::highlight] accessing the egui cache for the given layout job
pub fn highlight(ctx: &egui::Context, theme: &HighlightingStyle, code: &str) -> LayoutJob {
    type HighlightCache<'a> = egui::util::cache::FrameCache<LayoutJob, RhaiHighlighter>;

    ctx.memory_mut(|memory| {
        let highlight_cache = memory.caches.cache::<HighlightCache<'_>>();
        highlight_cache.get((theme, code))
    })
}

/// Parses a rhai script for syntax highlighting
fn parse_rhai(input: &str) -> IResult<&str, Vec<Token>> {
    map(many1(rhai_content(0)), |v| {
        v.into_iter().flatten().collect()
    })
    .parse(input)
}

/// Parses any token at the given level of scope hierarchy
fn rhai_content(level: u32) -> impl FnMut(&str) -> IResult<&str, Vec<Token>> {
    move |input| {
        alt((
            map(immediate, |t| vec![t]),
            map(keyword, |t| vec![t]),
            comment,
            map(operator, |t| vec![t]),
            map(function, |t| vec![t]),
            map(variable, |t| vec![t]),
            string_literal,
            scope(level, "(", ")"),
            scope(level, "{", "}"),
            scope(level, "[", "]"),
            map(space1, |s| vec![Token::new(s, TokenType::Default)]),
        ))
        .parse(input)
    }
}

/// Parses a function name
fn function(input: &str) -> IResult<&str, Token> {
    map(
        (
            recognize(many1(alt((alphanumeric1, tag("_"))))),
            peek((space0, opt(tag("!")), space0, tag("("))),
        ),
        |(name, _)| Token::new(name, TokenType::Function),
    )
    .parse(input)
}

/// Parses a variable name
fn variable(input: &str) -> IResult<&str, Token> {
    map(recognize(many1(alt((alphanumeric1, tag("_"))))), |s| {
        Token::new(s, TokenType::Variable)
    })
    .parse(input)
}

/// Parses a keyword from the list of current rhai keywords and custom additions
fn keyword(input: &str) -> IResult<&str, Token> {
    map(
        recognize((
            alt((
                alt((
                    tag("true"),
                    tag("false"),
                    tag("let"),
                    tag("const"),
                    tag("if"),
                    tag("else"),
                    tag("switch"),
                    tag("do"),
                    tag("while"),
                    tag("until"),
                    tag("loop"),
                    tag("for"),
                    tag("in"),
                    tag("continue"),
                    tag("break"),
                    tag("return"),
                    tag("throw"),
                    tag("try"),
                    tag("catch"),
                    tag("import"),
                    tag("export"),
                )),
                alt((
                    tag("as"),
                    tag("global"),
                    tag("private"),
                    tag("fn"),
                    tag("Fn"),
                    tag("call"),
                    tag("curry"),
                    tag("is_shared"),
                    tag("is_def_fn"),
                    tag("is_def_var"),
                    tag("this"),
                    tag("type_of"),
                    tag("print"),
                    tag("debug"),
                    tag("eval"),
                )),
                alt((
                    tag("parser"),
                    tag("match"),
                    tag("lookahead"),
                    tag("charclass"),
                    tag("rewind"),
                    tag("checkpoint"),
                    tag("restore"),
                )),
            )),
            peek(not(alt((alphanumeric1, tag("_"))))),
        )),
        |s| Token::new(s, TokenType::Keyword),
    )
    .parse(input)
}

/// Parses an operator, including punctuation
fn operator(input: &str) -> IResult<&str, Token> {
    map(
        alt((
            tag("<<"),
            tag("<<="),
            tag(">>"),
            tag(">>="),
            tag("**"),
            tag("**="),
            tag("&&"),
            tag("||"),
            recognize((one_of("+-*/%&|=!"), opt(tag("=")))),
            tag(";"),
            tag(","),
            tag("."),
            tag("::"),
        )),
        |s| Token::new(s, TokenType::Operator),
    )
    .parse(input)
}

/// Parses a numeric immediate
fn immediate(input: &str) -> IResult<&str, Token> {
    map(recognize_float, |s| Token::new(s, TokenType::Immediate)).parse(input)
}

/// Parses a scope at the given level of hierarchy with the given opening and closing delimiters
fn scope(
    level: u32,
    open: &'static str,
    close: &'static str,
) -> impl FnMut(&str) -> IResult<&str, Vec<Token>> {
    move |input| {
        map(
            (
                tag(open),
                space0,
                many0(rhai_content(level + 1)),
                space0,
                opt(tag(close)),
            ),
            |(opn, spc1, content, spc2, cls_opt)| {
                let open_tk = if cls_opt.is_some() {
                    Token::new(opn, TokenType::Scope(level))
                } else {
                    Token::new(opn, TokenType::Error)
                };
                let mut res = vec![
                    open_tk,
                    Token::new(spc1, TokenType::Default),
                ];
                res.append(&mut content.into_iter().flatten().collect());
                res.push(Token::new(spc2, TokenType::Default));
                if let Some(cls) = cls_opt {
                    res.push(Token::new(cls, TokenType::Scope(level)))
                }
                res
            },
        )
        .parse(input)
    }
}

/// Parses a string literal
fn string_literal(input: &str) -> IResult<&str, Vec<Token>> {
    map(
        (
            tag("\""),
            many1(alt((
                escaped,
                map(recognize(many1(none_of("\"\\"))), |s| {
                    Token::new(s, TokenType::String)
                }),
            ))),
            tag("\""),
        ),
        |(opn, mut content, cls)| {
            let mut res = vec![Token::new(opn, TokenType::String)];
            res.append(&mut content);
            res.push(Token::new(cls, TokenType::String));
            res
        },
    )
    .parse(input)
}

/// Parses escape characters in strings
fn escaped(input: &str) -> IResult<&str, Token> {
    map(
        alt((
            tag("\\\\"),
            tag("\\\""),
            tag("\\'"),
            tag("\\n"),
            tag("\\t"),
            tag("\\r"),
            recognize((tag("\\x"), many_m_n(2, 2, one_of("0123456789abcdefABCDEF")))),
            recognize((tag("\\u"), many_m_n(4, 4, one_of("0123456789abcdefABCDEF")))),
            recognize((tag("\\U"), many_m_n(8, 8, one_of("0123456789abcdefABCDEF")))),
        )),
        |s| Token::new(s, TokenType::Immediate),
    )
    .parse(input)
}

/// Parses a rhai comment
fn comment(input: &str) -> IResult<&str, Vec<Token>> {
    map(
        (tag("//"), recognize(many1(none_of("\n"))), tag("\n")),
        |(start, comment, newline)| {
            vec![
                Token::new(start, TokenType::Comment),
                Token::new(comment, TokenType::Comment),
                Token::new(newline, TokenType::Comment),
            ]
        },
    )
    .parse(input)
}
