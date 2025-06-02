use crate::character::CharContext;
use nom::{
    branch::alt,
    bytes::complete::tag,
    character::complete::none_of,
    combinator::{map, recognize},
    multi::{many0, many1},
    sequence::{delimited, preceded},
    IResult, Parser,
};
use nom_unicode::complete::space0;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Errors in condition expressions
#[derive(Debug, Error, Clone)]
pub enum CondExprError {
    #[error("type error")]
    Type,
    #[error("invalid parent access")]
    NoParent,
    #[error("invalid child access")]
    NoChild,
    #[error("invalid index access")]
    InvalidIndex,
    #[error("parser error at {0}")]
    Parse(String),
}

impl From<nom::Err<nom::error::Error<&str>>> for CondExprError {
    fn from(value: nom::Err<nom::error::Error<&str>>) -> Self {
        match value {
            nom::Err::Error(e) | nom::Err::Failure(e) => {
                Self::Parse(format!("{} ({:?})", e.input, e.code))
            }
            _ => Self::Parse("incomplete (this should not happen)".to_string()),
        }
    }
}

/// Types within condition expressions; used for type checks, actual values use [CondExprValue]
enum CondExprType {
    Num,
    Str,
    Bool,
}

impl CondExprType {
    fn is_str(&self) -> bool {
        matches!(self, Self::Str)
    }
}

/// Values within a condition expression
#[derive(Debug, Clone)]
pub enum CondExprValue {
    Num(i32),
    Str(String),
    Bool(bool),
}

impl CondExprValue {
    /// Converts to a boolean, if possible
    fn to_bool(self) -> Result<bool, CondExprError> {
        match self {
            Self::Bool(b) => Ok(b),
            Self::Num(n) => Ok(n != 0),
            Self::Str(_) => Err(CondExprError::Type),
        }
    }

    /// Converts to a number, if possible
    pub fn to_num(self) -> Result<i32, CondExprError> {
        match self {
            Self::Bool(b) => Ok(if b { 1 } else { 0 }),
            Self::Num(n) => Ok(n),
            Self::Str(_) => Err(CondExprError::Type),
        }
    }
}

/// The condition which can be evaluated. Parsed results are cached for efficiency and errors are
/// cached for GUI display
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpressionCondition {
    pub src: String,
    #[serde(default, skip_serializing, skip_deserializing)]
    pub compiled: Option<CondExpression>,
    #[serde(default, skip_serializing, skip_deserializing)]
    pub err: Option<CondExprError>,
}

impl ExpressionCondition {
    pub fn new() -> Self {
        Self {
            src: String::new(),
            compiled: None,
            err: None,
        }
    }

    /// Parses the expression if there is no cached result
    pub fn compile(&mut self) -> Result<(), CondExprError> {
        if self.is_compiled() {
            if let Some(e) = &self.err {
                return Err(e.clone());
            } else {
                return Ok(());
            }
        }
        match CondExpression::parse(&self.src) {
            Ok(expr) => {
                self.compiled = Some(expr);
                self.err = None;
                Ok(())
            }
            Err(e) => {
                self.compiled = None;
                self.err = Some(e.clone());
                Err(e)
            }
        }
    }

    /// Invalidates the parsed result, for use in the GUI
    pub fn invalidate(&mut self) {
        self.compiled = None;
        self.err = None;
    }

    /// Returns `true` if there is a cached parse result
    pub fn is_compiled(&self) -> bool {
        self.compiled.is_some() || self.err.is_some()
    }

    /// Evaluates the condition
    pub fn evaluate(&self, context: &CharContext) -> Result<bool, CondExprError> {
        match &self.compiled {
            Some(expr) => match expr.eval(context)? {
                CondExprValue::Bool(b) => Ok(b),
                CondExprValue::Num(n) => Ok(n != 0),
                _ => Err(CondExprError::Type),
            },
            None => match CondExpression::parse(&self.src)?.eval(context)? {
                CondExprValue::Bool(b) => Ok(b),
                CondExprValue::Num(n) => Ok(n != 0),
                _ => Err(CondExprError::Type),
            },
        }
    }
}

/// The internal representation of the expression AST
#[derive(Debug, Clone)]
pub enum CondExpression {
    ImmediateNum(i32),
    ImmediateBool(bool),
    ImmediateStr(String),
    CharName,
    ContainerName,
    ContainerPos,
    ContainerSize,
    HierarchyDepth,
    LineNumber,
    LinePos,
    Parent(Box<CondExpression>),
    Child(String, Box<CondExpression>),
    AtIdx(i32, Box<CondExpression>),
    Equal(Box<CondExpression>, Box<CondExpression>),
    Greater(Box<CondExpression>, Box<CondExpression>),
    Or(Vec<CondExpression>),
    And(Vec<CondExpression>),
    Not(Box<CondExpression>),
    Add(Vec<CondExpression>),
    Mul(Vec<CondExpression>),
    Mod(Box<CondExpression>, Box<CondExpression>),
}

impl CondExpression {
    /// Evaluates the expression
    pub fn eval(&self, context: &CharContext) -> Result<CondExprValue, CondExprError> {
        match self {
            Self::ImmediateNum(imm) => Ok(CondExprValue::Num(*imm)),
            Self::ImmediateBool(imm) => Ok(CondExprValue::Bool(*imm)),
            Self::ImmediateStr(imm) => Ok(CondExprValue::Str(imm.clone())),
            Self::CharName => Ok(CondExprValue::Str(
                context
                    .current()
                    .map(|ch| ch.name.clone())
                    .ok_or(CondExprError::InvalidIndex)?,
            )),
            Self::ContainerName => context
                .container_name()
                .map(|s| CondExprValue::Str(s.to_string()))
                .ok_or_else(|| CondExprError::NoParent),
            Self::ContainerPos => Ok(CondExprValue::Num(context.position() as i32)),
            Self::ContainerSize => Ok(CondExprValue::Num(context.container_size() as i32)),
            Self::HierarchyDepth => Ok(CondExprValue::Num(context.hierarchy_depth() as i32)),
            Self::LineNumber => Ok(CondExprValue::Num(context.line() as i32)),
            Self::LinePos => Ok(CondExprValue::Num(context.line_pos() as i32)),
            Self::Parent(expr) => expr.eval(context.parent().ok_or(CondExprError::NoParent)?),
            Self::Child(name, expr) => {
                expr.eval(&context.descend(name).ok_or(CondExprError::NoChild)?)
            }
            Self::AtIdx(idx, expr) => {
                let pos = context.position() as i32 + idx;
                if pos < 0 || pos >= context.container_size() as i32 {
                    Err(CondExprError::InvalidIndex)
                } else {
                    expr.eval(&context.at(pos as usize))
                }
            }
            Self::Equal(a, b) => match (a.eval(context)?, b.eval(context)?) {
                (CondExprValue::Bool(a), b) => Ok(CondExprValue::Bool(a == b.to_bool()?)),
                (CondExprValue::Num(a), b) => Ok(CondExprValue::Bool(a == b.to_num()?)),
                (CondExprValue::Str(a), CondExprValue::Str(b)) => Ok(CondExprValue::Bool(a == b)),
                _ => Err(CondExprError::Type),
            },
            Self::Greater(a, b) => Ok(CondExprValue::Bool(
                a.eval(context)?.to_num()? > b.eval(context)?.to_num()?,
            )),
            Self::Or(terms) => Ok(CondExprValue::Bool(
                terms
                    .iter()
                    .map(|expr| Ok(expr.eval(context)?.to_bool()?))
                    .collect::<Result<Vec<_>, CondExprError>>()?
                    .iter()
                    .any(|b| *b),
            )),
            Self::And(terms) => Ok(CondExprValue::Bool(
                terms
                    .iter()
                    .map(|expr| Ok(expr.eval(context)?.to_bool()?))
                    .collect::<Result<Vec<_>, CondExprError>>()?
                    .iter()
                    .all(|b| *b),
            )),
            Self::Not(expr) => Ok(CondExprValue::Bool(!expr.eval(context)?.to_bool()?)),
            Self::Add(terms) => Ok(CondExprValue::Num(
                terms
                    .iter()
                    .map(|expr| Ok(expr.eval(context)?.to_num()?))
                    .collect::<Result<Vec<_>, CondExprError>>()?
                    .iter()
                    .sum(),
            )),
            Self::Mul(terms) => Ok(CondExprValue::Num(
                terms
                    .iter()
                    .map(|expr| Ok(expr.eval(context)?.to_num()?))
                    .collect::<Result<Vec<_>, CondExprError>>()?
                    .iter()
                    .product(),
            )),
            Self::Mod(a, b) => Ok(CondExprValue::Num(
                a.eval(context)?.to_num()? % b.eval(context)?.to_num()?,
            )),
        }
    }

    /// Checks the validity of the expression, i.e. checks that all types are sensible and the final
    /// result is a boolean
    fn check(&self) -> Result<(), CondExprError> {
        self.type_check()?;
        if matches!(self.get_type(), CondExprType::Bool) {
            Ok(())
        } else {
            Err(CondExprError::Type)
        }
    }

    /// Checks that all operations have valid types
    fn type_check(&self) -> Result<(), CondExprError> {
        match self {
            Self::ImmediateNum(_) | Self::ImmediateBool(_) | Self::ImmediateStr(_) => Ok(()),
            Self::ContainerPos
            | Self::ContainerSize
            | Self::ContainerName
            | Self::CharName
            | Self::HierarchyDepth
            | Self::LineNumber
            | Self::LinePos => Ok(()),
            Self::Parent(expr) | Self::Child(_, expr) | Self::AtIdx(_, expr) => expr.type_check(),
            Self::Equal(a, b) => {
                if a.get_type().is_str() ^ b.get_type().is_str() {
                    Err(CondExprError::Type)
                } else {
                    Ok(())
                }
            }
            Self::Greater(a, b) => {
                if a.get_type().is_str() | b.get_type().is_str() {
                    Err(CondExprError::Type)
                } else {
                    Ok(())
                }
            }
            Self::And(exprs) | Self::Or(exprs) | Self::Add(exprs) | Self::Mul(exprs) => {
                if exprs.iter().any(|e| e.get_type().is_str()) {
                    Err(CondExprError::Type)
                } else {
                    Ok(())
                }
            }
            Self::Not(expr) => {
                if expr.get_type().is_str() {
                    Err(CondExprError::Type)
                } else {
                    Ok(())
                }
            }
            Self::Mod(a, b) => {
                if a.get_type().is_str() | b.get_type().is_str() {
                    Err(CondExprError::Type)
                } else {
                    Ok(())
                }
            }
        }
    }

    /// Returns the type of the expression
    fn get_type(&self) -> CondExprType {
        match self {
            Self::ImmediateNum(_) => CondExprType::Num,
            Self::ImmediateBool(_) => CondExprType::Bool,
            Self::ImmediateStr(_) => CondExprType::Str,
            Self::ContainerPos
            | Self::ContainerSize
            | Self::HierarchyDepth
            | Self::LineNumber
            | Self::LinePos => CondExprType::Num,
            Self::ContainerName | Self::CharName => CondExprType::Str,
            Self::Parent(expr) | Self::Child(_, expr) | Self::AtIdx(_, expr) => expr.get_type(),
            Self::Equal(_, _) | Self::Greater(_, _) | Self::Or(_) | Self::And(_) | Self::Not(_) => {
                CondExprType::Bool
            }
            Self::Add(_) | Self::Mul(_) | Self::Mod(_, _) => CondExprType::Num,
        }
    }

    /// Parses the expression from a string
    pub fn parse(input: &str) -> Result<Self, CondExprError> {
        let (rest, expr) = parse_expr(input)?;
        if rest.len() > 0 {
            Err(CondExprError::Parse(rest.to_string()))
        } else {
            expr.check()?;
            Ok(expr)
        }
    }
}

/// Parses any expression
fn parse_expr(input: &str) -> IResult<&str, CondExpression> {
    parse_or.parse(input)
}

/// Parses any expression with higher precedence than binary logical operators
fn parse_expr_mid_precedence(input: &str) -> IResult<&str, CondExpression> {
    alt((parse_comparison, parse_add)).parse(input)
}

/// Parses any expression with higher precedence than multiplication
fn parse_expr_mod(input: &str) -> IResult<&str, CondExpression> {
    alt((parse_mod, parse_expr_high_precedence)).parse(input)
}

/// Parses any expression with highest precedence
fn parse_expr_high_precedence(input: &str) -> IResult<&str, CondExpression> {
    alt((
        parse_group,
        parse_not,
        parse_negate,
        parse_indexed,
        parse_function,
        parse_child,
        parse_context_val,
        parse_immediate,
    ))
    .parse(input)
}

/// Parses a sequence of logical ORs or any higher precedence expression
fn parse_or(input: &str) -> IResult<&str, CondExpression> {
    map(
        (
            parse_and,
            many0(preceded((space0, tag("||"), space0), parse_and)),
        ),
        |(first, mut rest)| {
            if rest.is_empty() {
                first
            } else {
                rest.push(first);
                CondExpression::Or(rest)
            }
        },
    )
    .parse(input)
}

/// Parses a sequence of logical ANDs or any higher precedence expression
fn parse_and(input: &str) -> IResult<&str, CondExpression> {
    map(
        (
            parse_expr_mid_precedence,
            many0(preceded(
                (space0, tag("&&"), space0),
                parse_expr_mid_precedence,
            )),
        ),
        |(first, mut rest)| {
            if rest.is_empty() {
                first
            } else {
                rest.push(first);
                CondExpression::And(rest)
            }
        },
    )
    .parse(input)
}

/// Parses a logical NOT
fn parse_not(input: &str) -> IResult<&str, CondExpression> {
    map(
        preceded((tag("!"), space0), parse_expr_high_precedence),
        |expr| CondExpression::Not(Box::new(expr)),
    )
    .parse(input)
}

/// Parses a sequence of additions (or subtractions) or any higher precedence operation
fn parse_add(input: &str) -> IResult<&str, CondExpression> {
    map(
        (
            parse_mul,
            many0((space0, alt((tag("+"), tag("-"))), space0, parse_mul)),
        ),
        |(first, others)| {
            if others.is_empty() {
                first
            } else {
                CondExpression::Add(
                    others
                        .into_iter()
                        .map(|(_, op, _, term)| match op {
                            "+" => term,
                            "-" => {
                                CondExpression::Mul(vec![CondExpression::ImmediateNum(-1), term])
                            }
                            _ => unreachable!(),
                        })
                        .chain(std::iter::once(first))
                        .collect(),
                )
            }
        },
    )
    .parse(input)
}

/// Parses a sequence of multiplications or any higher precedence operation
fn parse_mul(input: &str) -> IResult<&str, CondExpression> {
    map(
        (
            parse_expr_mod,
            many0(preceded((space0, tag("*"), space0), parse_expr_mod)),
        ),
        |(first, mut others)| {
            if others.is_empty() {
                first
            } else {
                others.push(first);
                CondExpression::Mul(others)
            }
        },
    )
    .parse(input)
}

/// Parses a modulus operation
fn parse_mod(input: &str) -> IResult<&str, CondExpression> {
    map(
        (
            parse_expr_high_precedence,
            space0,
            tag("%"),
            space0,
            parse_expr_high_precedence,
        ),
        |(a, _, _, _, b)| CondExpression::Mod(Box::new(a), Box::new(b)),
    )
    .parse(input)
}

/// Parses a negation
fn parse_negate(input: &str) -> IResult<&str, CondExpression> {
    map(
        preceded((tag("-"), space0), parse_expr_high_precedence),
        |expr| CondExpression::Mul(vec![CondExpression::ImmediateNum(-1), expr]),
    )
    .parse(input)
}

/// Parses a comparison operation
fn parse_comparison(input: &str) -> IResult<&str, CondExpression> {
    map(
        (
            parse_add,
            space0,
            alt((
                tag("=="),
                tag("!="),
                tag(">"),
                tag(">="),
                tag("<"),
                tag("<="),
            )),
            space0,
            parse_add,
        ),
        |(a, _, op, _, b)| match op {
            "==" => CondExpression::Equal(Box::new(a), Box::new(b)),
            "!=" => CondExpression::Not(Box::new(CondExpression::Equal(Box::new(a), Box::new(b)))),
            ">" => CondExpression::Greater(Box::new(a), Box::new(b)),
            ">=" => {
                CondExpression::Not(Box::new(CondExpression::Greater(Box::new(b), Box::new(a))))
            }
            "<" => CondExpression::Not(Box::new(CondExpression::Greater(Box::new(a), Box::new(b)))),
            "<=" => CondExpression::Greater(Box::new(b), Box::new(a)),
            _ => unreachable!(),
        },
    )
    .parse(input)
}

/// Parses a parenthesized group
fn parse_group(input: &str) -> IResult<&str, CondExpression> {
    delimited((tag("("), space0), parse_expr, (space0, tag(")"))).parse(input)
}

/// Parses an index accessor
fn parse_indexed(input: &str) -> IResult<&str, CondExpression> {
    map(
        (
            tag("at"),
            space0,
            delimited(
                (tag("["), space0),
                nom::character::complete::i32,
                (space0, tag("]")),
            ),
            space0,
            delimited((tag("("), space0), parse_expr, (space0, tag(")"))),
        ),
        |(_, _, idx, _, expr)| CondExpression::AtIdx(idx, Box::new(expr)),
    )
    .parse(input)
}

/// Parses a parent accessor
fn parse_function(input: &str) -> IResult<&str, CondExpression> {
    map(
        (
            tag("parent"),
            space0,
            delimited((tag("("), space0), parse_expr, (space0, tag(")"))),
        ),
        |(_, _, expr)| CondExpression::Parent(Box::new(expr)),
    )
    .parse(input)
}

/// Parses a child accessor
fn parse_child(input: &str) -> IResult<&str, CondExpression> {
    map(
        (
            tag("$"),
            parse_identifier,
            space0,
            delimited((tag("("), space0), parse_expr, (space0, tag(")"))),
        ),
        |(_, name, _, expr)| CondExpression::Child(name.to_string(), Box::new(expr)),
    )
    .parse(input)
}

/// Parses any of the available context data values
fn parse_context_val(input: &str) -> IResult<&str, CondExpression> {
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
        |val| match val {
            "name" => CondExpression::CharName,
            "container" => CondExpression::ContainerName,
            "size" => CondExpression::ContainerSize,
            "pos" => CondExpression::ContainerPos,
            "depth" => CondExpression::HierarchyDepth,
            "line" => CondExpression::LineNumber,
            "line_pos" => CondExpression::LinePos,
            _ => unreachable!(),
        },
    )
    .parse(input)
}

/// Parses an immediate number, boolean, or string
fn parse_immediate(input: &str) -> IResult<&str, CondExpression> {
    alt((
        map(nom::character::complete::i32, |n| {
            CondExpression::ImmediateNum(n)
        }),
        map(tag("true"), |_| CondExpression::ImmediateBool(true)),
        map(tag("false"), |_| CondExpression::ImmediateBool(false)),
        map(
            delimited(tag("\""), recognize(many1(none_of("\""))), tag("\"")),
            |s: &str| CondExpression::ImmediateStr(s.to_string()),
        ),
    ))
    .parse(input)
}

/// Parses an identifier, used for child accessor names
fn parse_identifier(input: &str) -> IResult<&str, &str> {
    recognize(many1(none_of(" ()[]|&.$+-*%"))).parse(input)
}
