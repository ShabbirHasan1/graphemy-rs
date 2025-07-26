use nom::{
    branch::alt,
    bytes::complete::tag,
    character::complete::{none_of, one_of},
    combinator::{map, opt, recognize},
    multi::{many0, many1},
};
use nom::{IResult, Parser};
use nom_unicode::complete::{space0, space1};

use super::{Token, TokenType};

/// Parses a position expression into tokens. This parser is more permissive than the one used to generate the AST.
pub fn parse_cond_expr(input: &str) -> IResult<&str, Vec<Token>> {
    map(
        many0(alt((
            scope,
            function,
            indexed,
            child,
            immediate,
            string_literal,
            operator,
            variable,
            map(space1, |s| vec![Token::new(s, TokenType::Default)]),
        ))),
        |sub| sub.into_iter().flatten().collect::<Vec<_>>(),
    )
    .parse(input)
    .map(|(rem, tokens)| {
        (
            rem,
            tokens
                .into_iter()
                .filter(|tk| !tk.text.is_empty())
                .collect(),
        )
    })
}

/// Parses all comparison and arithmetic operators
fn operator(input: &str) -> IResult<&str, Vec<Token>> {
    map(
        (
            space0,
            alt((
                recognize(one_of("+-*%")),
                tag("||"),
                tag("&&"),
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
        (
            space0,
            tag("("),
            parse_cond_expr,
            opt(tag(")")),
            opt(space0),
        ),
        |(spc1, opn, mut content, cls_opt, spc2)| {
            let open_tk = if cls_opt.is_some() {
                Token::new(opn, TokenType::Scope(0))
            } else {
                Token::new(opn, TokenType::Error)
            };
            let mut res = vec![Token::new(spc1, TokenType::Default), open_tk];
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

/// Parses a string literal
fn string_literal(input: &str) -> IResult<&str, Vec<Token>> {
    map(
        (
            tag("\""),
            map(recognize(many1(none_of("\""))), |s| {
                Token::new(s, TokenType::String)
            }),
            tag("\""),
        ),
        |(opn, content, cls)| {
            let mut res = vec![Token::new(opn, TokenType::String)];
            res.push(content);
            res.push(Token::new(cls, TokenType::String));
            res
        },
    )
    .parse(input)
}

fn immediate(input: &str) -> IResult<&str, Vec<Token>> {
    map(
        alt((
            recognize(nom::character::complete::i32),
            tag("true"),
            tag("false"),
        )),
        |s| vec![Token::new(s, TokenType::Immediate)],
    )
    .parse(input)
}

fn variable(input: &str) -> IResult<&str, Vec<Token>> {
    map(
        alt((
            tag("name"),
            tag("container"),
            tag("size"),
            tag("pos"),
            tag("depth"),
            tag("line"),
            tag("line_pos"),
        )),
        |var| vec![Token::new(var, TokenType::Variable)],
    )
    .parse(input)
}

fn function(input: &str) -> IResult<&str, Vec<Token>> {
    map((tag("parent"), space0, scope), |(f, spc, mut arg)| {
        let mut res = vec![
            Token::new(f, TokenType::Function),
            Token::new(spc, TokenType::Default),
        ];
        res.append(&mut arg);
        res
    })
    .parse(input)
}

fn child(input: &str) -> IResult<&str, Vec<Token>> {
    map(
        (tag("$"), recognize(many1(none_of(" ("))), space0, scope),
        |(dolr, f, spc, mut arg)| {
            let mut res = vec![
                Token::new(dolr, TokenType::Operator),
                Token::new(f, TokenType::Function),
                Token::new(spc, TokenType::Default),
            ];
            res.append(&mut arg);
            res
        },
    )
    .parse(input)
}

fn indexed(input: &str) -> IResult<&str, Vec<Token>> {
    map(
        (
            tag("at"),
            space0,
            tag("["),
            space0,
            recognize(nom::character::complete::i32),
            space0,
            tag("]"),
            space0,
            scope,
        ),
        |(at, s0, opn, s1, idx, s2, cls, s3, mut arg)| {
            let mut res = vec![
                Token::new(at, TokenType::Function),
                Token::new(s0, TokenType::Default),
                Token::new(opn, TokenType::Scope(0)),
                Token::new(s1, TokenType::Default),
                Token::new(idx, TokenType::Immediate),
                Token::new(s2, TokenType::Default),
                Token::new(cls, TokenType::Scope(0)),
                Token::new(s3, TokenType::Default),
            ];
            res.append(&mut arg);
            res
        },
    )
    .parse(input)
}
