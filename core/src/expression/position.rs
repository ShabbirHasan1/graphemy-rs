use std::collections::HashMap;

use nom::{
    branch::alt,
    bytes::complete::tag,
    character::complete::{none_of, one_of},
    combinator::{eof, map, not, opt},
    multi::{many1, many_till, separated_list1},
    number::complete::float,
    sequence::{delimited, terminated},
    IResult, Parser,
};
use nom_unicode::complete::space0;
use serde::{Deserialize, Serialize};

use crate::character::{PosResolveError, ResolverStateRef, SubCharacter};

use super::CoordDirection;

/// A trait to allow flexibility with providing subcharacter counts to expressions
pub trait SubCharCounts {
    /// Gets the number of subcharacters in the given container
    fn get(&self, key: &String) -> Option<usize>;
}

impl<'s> SubCharCounts for HashMap<String, SubCharacter<'s>> {
    fn get(&self, key: &String) -> Option<usize> {
        self.get(key).map(|sc| sc.num_contained())
    }
}

/// Data used for an expression-based position anchor
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpressionAnchor {
    pub x: String,
    pub y: String,
    #[serde(skip_serializing, skip_deserializing, default)]
    pub x_compiled: Option<PosExpression>,
    #[serde(skip_serializing, skip_deserializing, default)]
    pub y_compiled: Option<PosExpression>,
}

impl PartialEq for ExpressionAnchor {
    fn eq(&self, other: &Self) -> bool {
        self.x == other.x && self.y == other.y
    }
}

impl Default for ExpressionAnchor {
    fn default() -> Self {
        Self {
            x: "0.0".to_string(),
            y: "0.0".to_string(),
            x_compiled: Some(PosExpression::Immediate(0.0)),
            y_compiled: Some(PosExpression::Immediate(0.0)),
        }
    }
}

impl ExpressionAnchor {
    /// Parses and simplifies the expressions for x and y positions, or setting them to `None` if an error occurs
    pub fn compile(&mut self) {
        if let Ok((_, expr)) = PosExpression::parse(&self.x) {
            self.x_compiled = Some(expr.simplify());
        } else {
            self.x_compiled = None;
        }
        if let Ok((_, expr)) = PosExpression::parse(&self.y) {
            self.y_compiled = Some(expr.simplify());
        } else {
            self.y_compiled = None;
        }
    }
}

#[derive(Debug, Clone)]
/// A position expression syntax tree node
pub enum PosExpression {
    Immediate(f32),
    Add(Box<PosExpression>, Box<PosExpression>),
    Mult(Box<PosExpression>, Box<PosExpression>),
    Div(Box<PosExpression>, Box<PosExpression>),
    Mod(Box<PosExpression>, Box<PosExpression>),
    Min(Vec<PosExpression>),
    Max(Vec<PosExpression>),
    Equal(Box<PosExpression>, Box<PosExpression>),
    Greater(Box<PosExpression>, Box<PosExpression>),
    Less(Box<PosExpression>, Box<PosExpression>),
    NEqual(Box<PosExpression>, Box<PosExpression>),
    GEqual(Box<PosExpression>, Box<PosExpression>),
    LEqual(Box<PosExpression>, Box<PosExpression>),
    CompPos(String, CoordDirection),
    BbPos(String, CoordDirection, f32),
    ParentBbPos(CoordDirection, f32),
    SubCharCount(String),
}

impl Default for PosExpression {
    fn default() -> Self {
        PosExpression::Immediate(0.0)
    }
}

impl PosExpression {
    /// Evaluates the expression. `resolver_state` is used to access positions and bounding boxes,
    /// while `components` is used for container sizes.
    pub fn eval(
        &self,
        resolver_state: &ResolverStateRef,
        components: &impl SubCharCounts,
    ) -> Result<f32, PosResolveError> {
        match self {
            Self::Immediate(val) => Ok(*val),
            Self::Add(exp1, exp2) => {
                Ok(exp1.eval(resolver_state, components)?
                    + exp2.eval(resolver_state, components)?)
            }
            Self::Mult(exp1, exp2) => {
                Ok(exp1.eval(resolver_state, components)?
                    * exp2.eval(resolver_state, components)?)
            }
            Self::Div(exp1, exp2) => {
                Ok(exp1.eval(resolver_state, components)?
                    / exp2.eval(resolver_state, components)?)
            }
            Self::Mod(exp1, exp2) => {
                Ok(exp1.eval(resolver_state, components)?
                    % exp2.eval(resolver_state, components)?)
            }
            Self::Min(exps) => exps.iter().fold(Ok(f32::MAX), |a, b| {
                Ok(a?.min(b.eval(resolver_state, components)?))
            }),
            Self::Max(exps) => exps.iter().fold(Ok(f32::MIN), |a, b| {
                Ok(a?.max(b.eval(resolver_state, components)?))
            }),
            Self::Equal(exp1, exp2) => {
                let comp_val = exp1.eval(resolver_state, components)?
                    == exp2.eval(resolver_state, components)?;
                Ok(if comp_val { 1.0 } else { 0.0 })
            }
            Self::Greater(exp1, exp2) => {
                let comp_val = exp1.eval(resolver_state, components)?
                    > exp2.eval(resolver_state, components)?;
                Ok(if comp_val { 1.0 } else { 0.0 })
            }
            Self::Less(exp1, exp2) => {
                let comp_val = exp1.eval(resolver_state, components)?
                    < exp2.eval(resolver_state, components)?;
                Ok(if comp_val { 1.0 } else { 0.0 })
            }
            Self::NEqual(exp1, exp2) => {
                let comp_val = exp1.eval(resolver_state, components)?
                    != exp2.eval(resolver_state, components)?;
                Ok(if comp_val { 1.0 } else { 0.0 })
            }
            Self::GEqual(exp1, exp2) => {
                let comp_val = exp1.eval(resolver_state, components)?
                    >= exp2.eval(resolver_state, components)?;
                Ok(if comp_val { 1.0 } else { 0.0 })
            }
            Self::LEqual(exp1, exp2) => {
                let comp_val = exp1.eval(resolver_state, components)?
                    <= exp2.eval(resolver_state, components)?;
                Ok(if comp_val { 1.0 } else { 0.0 })
            }
            Self::CompPos(name, dir) => match resolver_state.components.get(name) {
                Some((pos, _)) => Ok(dir.of(pos.translation)),
                None => Err(PosResolveError::NeedsSibling(name.clone())),
            },
            Self::BbPos(name, dir, amt) => match resolver_state.components.get(name) {
                Some((pos, bb)) => match dir {
                    CoordDirection::X => {
                        Ok(pos.translation.x + bb.left + ((bb.right - bb.left) * amt))
                    }
                    CoordDirection::Y => {
                        Ok(pos.translation.y + bb.top + ((bb.bottom - bb.top) * amt))
                    }
                },
                None => Err(PosResolveError::NeedsSibling(name.clone())),
            },
            Self::ParentBbPos(dir, amt) => match &resolver_state.bb {
                Some(bb) => match dir {
                    CoordDirection::X => Ok(bb.left + ((bb.right - bb.left) * amt)),
                    CoordDirection::Y => Ok(bb.top + ((bb.bottom - bb.top) * amt)),
                },
                None => Err(PosResolveError::NeedsParent),
            },
            Self::SubCharCount(name) => match components.get(name) {
                Some(count) => Ok(count as f32),
                None => Err(PosResolveError::NeedsSibling(name.clone())),
            },
        }
    }

    /// Parses a position expression into a syntax tree
    pub fn parse(spec: &str) -> IResult<&str, Self> {
        terminated(alt((parse_comparison, parse_seq)), eof).parse(spec)
    }

    /// Recursively simplifies the expression by computing any operations with only immediates and removing operations which either
    /// have a constant result or an input which does not affect the result
    pub fn simplify(self) -> Self {
        match self {
            Self::Add(a, b) => match (a.simplify(), b.simplify()) {
                (Self::Immediate(a), Self::Immediate(b)) => Self::Immediate(a + b),
                (Self::Immediate(0.0), b) => b,
                (a, Self::Immediate(0.0)) => a,
                (a, b) => Self::Add(Box::new(a), Box::new(b)),
            },
            Self::Mult(a, b) => match (a.simplify(), b.simplify()) {
                (Self::Immediate(a), Self::Immediate(b)) => Self::Immediate(a * b),
                (Self::Immediate(0.0), _) => Self::Immediate(0.0),
                (_, Self::Immediate(0.0)) => Self::Immediate(0.0),
                (Self::Immediate(1.0), b) => b,
                (a, Self::Immediate(1.0)) => a,
                (a, b) => Self::Mult(Box::new(a), Box::new(b)),
            },
            Self::Div(a, b) => match (a.simplify(), b.simplify()) {
                (Self::Immediate(a), Self::Immediate(b)) => Self::Immediate(a / b),
                (Self::Immediate(0.0), _) => Self::Immediate(0.0),
                (_, Self::Immediate(0.0)) => Self::Immediate(f32::INFINITY),
                (Self::Immediate(1.0), b) => b,
                (a, Self::Immediate(1.0)) => a,
                (a, b) => Self::Div(Box::new(a), Box::new(b)),
            },
            Self::Mod(a, b) => match (a.simplify(), b.simplify()) {
                (Self::Immediate(a), Self::Immediate(b)) => Self::Immediate(a % b),
                (Self::Immediate(0.0), _) => Self::Immediate(0.0),
                (_, Self::Immediate(0.0)) => Self::Immediate(0.0),
                (Self::Immediate(1.0), b) => b,
                (a, Self::Immediate(1.0)) => a,
                (a, b) => Self::Div(Box::new(a), Box::new(b)),
            },
            Self::Equal(a, b) => match (a.simplify(), b.simplify()) {
                (Self::Immediate(a), Self::Immediate(b)) => {
                    Self::Immediate(if a == b { 1.0 } else { 0.0 })
                }
                (a, b) => Self::Equal(Box::new(a), Box::new(b)),
            },
            Self::Less(a, b) => match (a.simplify(), b.simplify()) {
                (Self::Immediate(a), Self::Immediate(b)) => {
                    Self::Immediate(if a < b { 1.0 } else { 0.0 })
                }
                (a, b) => Self::Less(Box::new(a), Box::new(b)),
            },
            Self::Greater(a, b) => match (a.simplify(), b.simplify()) {
                (Self::Immediate(a), Self::Immediate(b)) => {
                    Self::Immediate(if a > b { 1.0 } else { 0.0 })
                }
                (a, b) => Self::Greater(Box::new(a), Box::new(b)),
            },
            Self::NEqual(a, b) => match (a.simplify(), b.simplify()) {
                (Self::Immediate(a), Self::Immediate(b)) => {
                    Self::Immediate(if a != b { 1.0 } else { 0.0 })
                }
                (a, b) => Self::NEqual(Box::new(a), Box::new(b)),
            },
            Self::LEqual(a, b) => match (a.simplify(), b.simplify()) {
                (Self::Immediate(a), Self::Immediate(b)) => {
                    Self::Immediate(if a <= b { 1.0 } else { 0.0 })
                }
                (a, b) => Self::LEqual(Box::new(a), Box::new(b)),
            },
            Self::GEqual(a, b) => match (a.simplify(), b.simplify()) {
                (Self::Immediate(a), Self::Immediate(b)) => {
                    Self::Immediate(if a >= b { 1.0 } else { 0.0 })
                }
                (a, b) => Self::GEqual(Box::new(a), Box::new(b)),
            },
            Self::Max(items) => Self::Max(items.into_iter().map(|item| item.simplify()).collect()),
            Self::Min(items) => Self::Min(items.into_iter().map(|item| item.simplify()).collect()),
            unsimplifiable => unsimplifiable,
        }
    }
}

/// Parses a sequence of arithmetic operations, respecting operator precedence.
fn parse_seq(input: &str) -> IResult<&str, PosExpression> {
    map(
        many_till(
            (parse_any, one_of("+-*/%")),
            terminated(parse_any, not(one_of("+-*/%"))),
        ),
        |(terms, last)| {
            let (mut exprs, ops): (Vec<_>, Vec<_>) = terms.into_iter().unzip();
            exprs.push(last);
            let mut expr_iter = exprs.into_iter();
            let mut cur_term = expr_iter.next().unwrap();
            let mut add_terms = Vec::new();
            for op in ops {
                match op {
                    '+' => {
                        add_terms.push(cur_term);
                        cur_term = expr_iter.next().unwrap_or_default();
                    }
                    '-' => {
                        add_terms.push(cur_term);
                        cur_term = PosExpression::Mult(
                            Box::new(PosExpression::Immediate(-1.0)),
                            Box::new(expr_iter.next().unwrap_or_default()),
                        );
                    }
                    '*' => {
                        cur_term = PosExpression::Mult(
                            Box::new(cur_term),
                            Box::new(expr_iter.next().unwrap_or_default()),
                        )
                    }
                    '/' => {
                        cur_term = PosExpression::Div(
                            Box::new(cur_term),
                            Box::new(expr_iter.next().unwrap_or_default()),
                        )
                    }
                    '%' => {
                        cur_term = PosExpression::Mod(
                            Box::new(cur_term),
                            Box::new(expr_iter.next().unwrap_or_default()),
                        )
                    }
                    _ => unreachable!(),
                }
            }
            add_terms.push(cur_term);
            add_terms
                .into_iter()
                .fold(PosExpression::Immediate(0.0), |a, b| {
                    PosExpression::Add(Box::new(a), Box::new(b))
                })
        },
    )
    .parse(input)
}

/// Parses any one element of an expression
fn parse_any(input: &str) -> IResult<&str, PosExpression> {
    alt((
        parse_immediate,
        parse_minmax,
        parse_comp_pos,
        parse_bb_pos,
        parse_parent_bb,
        parse_sub_count,
        delimited(
            (space0, tag("(")),
            parse_comparison,
            (tag(")"), opt(space0)),
        ),
        delimited((space0, tag("(")), parse_seq, (tag(")"), opt(space0))),
    ))
    .parse(input)
}

/// Parses a floating point immediate
fn parse_immediate(input: &str) -> IResult<&str, PosExpression> {
    map((space0, float, space0), |(_, val, _)| {
        PosExpression::Immediate(val)
    })
    .parse(input)
}

/// Parses minimum and maximum functions
fn parse_minmax(input: &str) -> IResult<&str, PosExpression> {
    map(
        (
            space0,
            alt((tag("min"), tag("max"))),
            delimited(
                terminated(tag("("), space0),
                separated_list1((space0, tag(","), space0), parse_seq),
                delimited(space0, tag(")"), space0),
            ),
        ),
        |(_, optype, items)| match optype {
            "min" => PosExpression::Min(items),
            "max" => PosExpression::Max(items),
            _ => unreachable!(),
        },
    )
    .parse(input)
}

/// Parses a comparison operation. Note that while comparisons must be in parentheses unless at the top level,
/// this is implemented in `parse_any` and this function excepts the parentheses to be stripped.
fn parse_comparison(input: &str) -> IResult<&str, PosExpression> {
    map(
        (
            parse_seq,
            space0,
            alt((
                tag("=="),
                tag(">"),
                tag("<"),
                tag("!="),
                tag(">="),
                tag("<="),
            )),
            space0,
            parse_seq,
        ),
        |(first, _, op, _, second)| match op {
            "==" => PosExpression::Equal(Box::new(first), Box::new(second)),
            ">" => PosExpression::Greater(Box::new(first), Box::new(second)),
            "<" => PosExpression::Less(Box::new(first), Box::new(second)),
            "!=" => PosExpression::NEqual(Box::new(first), Box::new(second)),
            ">=" => PosExpression::GEqual(Box::new(first), Box::new(second)),
            "<=" => PosExpression::LEqual(Box::new(first), Box::new(second)),
            _ => unreachable!(),
        },
    )
    .parse(input)
}

/// Parses a component position accessor
fn parse_comp_pos(input: &str) -> IResult<&str, PosExpression> {
    map(
        (
            space0,
            tag("$"),
            many1(none_of(".")),
            tag(".pos."),
            one_of("xy"),
            space0,
        ),
        |(_, _, name, _, dir, _)| PosExpression::CompPos(name.iter().collect(), dir.into()),
    )
    .parse(input)
}

/// Parses a component bounding box accessor
fn parse_bb_pos(input: &str) -> IResult<&str, PosExpression> {
    map(
        (
            space0,
            tag("$"),
            many1(none_of(".")),
            tag(".bb."),
            one_of("xy"),
            tag("("),
            space0,
            float,
            space0,
            tag(")"),
            space0,
        ),
        |(_, _, name, _, dir, _, _, val, _, _, _)| {
            PosExpression::BbPos(name.iter().collect(), dir.into(), val)
        },
    )
    .parse(input)
}

/// Parses a parent bounding box accessor
fn parse_parent_bb(input: &str) -> IResult<&str, PosExpression> {
    map(
        (
            space0,
            tag("bb."),
            one_of("xy"),
            tag("("),
            space0,
            float,
            space0,
            tag(")"),
            space0,
        ),
        |(_, _, dir, _, _, val, _, _, _)| PosExpression::ParentBbPos(dir.into(), val),
    )
    .parse(input)
}

/// Parses a subcharacter count accessor
fn parse_sub_count(input: &str) -> IResult<&str, PosExpression> {
    map(
        (space0, tag("$"), many1(none_of(".")), tag(".size"), space0),
        |(_, _, name, _, _)| PosExpression::SubCharCount(name.iter().collect()),
    )
    .parse(input)
}
