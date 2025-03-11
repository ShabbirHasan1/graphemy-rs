use egui::text::LayoutJob;

use nom::{
    branch::alt,
    bytes::complete::tag,
    character::complete::{digit1, none_of, one_of},
    combinator::{map, opt, recognize},
    multi::{many0, many1, many_m_n},
};
use nom::{IResult, Parser};
use nom_unicode::complete::{space0, space1};

use super::{HighlightingStyle, Token, TokenType};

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

/// Parses an EBNF parser specification into tokens
fn parse_ebnf(input: &str) -> IResult<&str, Vec<Token>> {
    map(many1(alt((rule, category, comment))), |elems| {
        elems.into_iter().flatten().collect()
    })
    .parse(input)
}

/// Parses an EBNF rule
fn rule(input: &str) -> IResult<&str, Vec<Token>> {
    map(
        (
            space0,
            placeholder,
            space0,
            opt((
                tag("["),
                space0,
                recognize(many1(none_of("]"))),
                space0,
                tag("]"),
                space0,
            )),
            tag("="),
            rule_content(0),
            opt(tag(";")),
        ),
        |(spc1, name, spc2, rename_opt, eq, mut content, term_opt)| {
            let mut res = vec![
                Token::new(spc1, TokenType::Default),
                Token::new(name, TokenType::Function),
                Token::new(spc2, TokenType::Default),
            ];
            if let Some((opn, spc3, rename, spc4, cls, spc5)) = rename_opt {
                res.push(Token::new(opn, TokenType::Scope(0)));
                res.push(Token::new(spc3, TokenType::Default));
                res.push(Token::new(rename, TokenType::String));
                res.push(Token::new(spc4, TokenType::Default));
                res.push(Token::new(cls, TokenType::Scope(0)));
                res.push(Token::new(spc5, TokenType::Default));
            }
            res.push(Token::new(eq, TokenType::Operator));
            res.append(&mut content);
            if let Some(term) = term_opt {
                res.push(Token::new(term, TokenType::Operator));
            }
            res
        },
    )
    .parse(input)
}

/// Parses an EBNF character category
fn category(input: &str) -> IResult<&str, Vec<Token>> {
    map(
        (
            space0,
            placeholder,
            space0,
            tag("::"),
            many1(alt((
                string_literal,
                comment,
                map(recognize(many1(none_of(" \t\n;"))), |s| {
                    vec![Token::new(s, TokenType::String)]
                }),
                comment,
                map(space1, |s| vec![Token::new(s, TokenType::Default)]),
            ))),
            opt(tag(";")),
        ),
        |(spc1, name, spc2, delim, elements, term_opt)| {
            let mut res = vec![
                Token::new(spc1, TokenType::Default),
                Token::new(name, TokenType::Variable),
                Token::new(spc2, TokenType::Default),
                Token::new(delim, TokenType::Operator),
            ];
            res.append(&mut elements.into_iter().flatten().collect());
            if let Some(term) = term_opt {
                res.push(Token::new(term, TokenType::Operator));
            }
            res
        },
    )
    .parse(input)
}

/// Parses a commment
fn comment(input: &str) -> IResult<&str, Vec<Token>> {
    map(
        (
            space0,
            tag("//"),
            recognize(many1(none_of("\n"))),
            tag("\n"),
        ),
        |(spc, start, comment, newline)| {
            vec![
                Token::new(spc, TokenType::Default),
                Token::new(start, TokenType::Comment),
                Token::new(comment, TokenType::Comment),
                Token::new(newline, TokenType::Comment),
            ]
        },
    )
    .parse(input)
}

/// Parses the content of a rule at the given layer of scope hierarchy
fn rule_content(level: u32) -> impl FnMut(&str) -> IResult<&str, Vec<Token>> {
    move |input| {
        map(
            many1(alt((
                scope(level, "(", ")"),
                scope(level, "[", "]"),
                comment,
                string_literal,
                map(special_char, |t| vec![t]),
                assignment,
                map(operator, |t| vec![t]),
                modifier,
                map(placeholder, |s| vec![Token::new(s, TokenType::Variable)]),
                map(space1, |s| vec![Token::new(s, TokenType::Default)]),
            ))),
            |v| v.into_iter().flatten().collect(),
        )
        .parse(input)
    }
}

/// Parses a parenthesized scope at the given level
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
                rule_content(level + 1),
                space0,
                opt(tag(close)),
            ),
            |(opn, spc1, mut content, spc2, cls_opt)| {
                let open_tk = if cls_opt.is_some() {
                    Token::new(opn, TokenType::Scope(level))
                } else {
                    Token::new(opn, TokenType::Error)
                };
                let mut res = vec![
                    open_tk,
                    Token::new(spc1, TokenType::Default),
                ];
                res.append(&mut content);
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

/// Parses an EBNF operator
fn operator(input: &str) -> IResult<&str, Token> {
    map(
        alt((tag("|"), tag(">>"), tag("#"), tag("->"), tag(":"))),
        |op| Token::new(op, TokenType::Operator),
    )
    .parse(input)
}

/// Parses an EBNF occurrence count modifier
fn modifier(input: &str) -> IResult<&str, Vec<Token>> {
    alt((
        map(recognize(one_of("?+*")), |s| {
            vec![Token::new(s, TokenType::Operator)]
        }),
        map(
            (
                recognize((tag("{"), space0)),
                digit1,
                recognize((space0, tag(","), space0)),
                digit1,
                recognize((space0, tag("}"))),
            ),
            |(opn, fst, comma, snd, cls)| {
                vec![
                    Token::new(opn, TokenType::Operator),
                    Token::new(fst, TokenType::Immediate),
                    Token::new(comma, TokenType::Operator),
                    Token::new(snd, TokenType::Immediate),
                    Token::new(cls, TokenType::Operator),
                ]
            },
        ),
    ))
    .parse(input)
}

/// Parses an EBNF assignment operation
fn assignment(input: &str) -> IResult<&str, Vec<Token>> {
    map((tag("->"), space0, placeholder), |(op, spc, name)| {
        vec![
            Token::new(op, TokenType::Operator),
            Token::new(spc, TokenType::Default),
            Token::new(name, TokenType::String),
        ]
    })
    .parse(input)
}

/// Parses the special character `\Z` (subject to expansion)
fn special_char(input: &str) -> IResult<&str, Token> {
    map(alt((tag("\\Z"),)), |s| Token::new(s, TokenType::Immediate)).parse(input)
}

/// Parses a placeholder name
fn placeholder(input: &str) -> IResult<&str, &str> {
    recognize(many1(none_of("\n\t\" :;-+*#|[](){}=<>?"))).parse(input)
}

/// Parses a string literal
fn string_literal(input: &str) -> IResult<&str, Vec<Token>> {
    map(
        (
            tag("\""),
            many0(alt((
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

/// Parses escape characters in strings, currently supporting `\\`, `\"` `\n`, `\t`
fn escaped(input: &str) -> IResult<&str, Token> {
    map(
        alt((
            tag("\\\\"),
            tag("\\\""),
            tag("\\n"),
            tag("\\t"),
            recognize((tag("\\x"), many_m_n(2, 2, one_of("0123456789abcdefABCDEF")))),
            recognize((tag("\\u"), many_m_n(4, 4, one_of("0123456789abcdefABCDEF")))),
            recognize((tag("\\U"), many_m_n(8, 8, one_of("0123456789abcdefABCDEF")))),
        )),
        |s| Token::new(s, TokenType::Immediate),
    )
    .parse(input)
}
