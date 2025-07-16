use std::collections::HashMap;

use nom::{IResult, Parser};
use thiserror::Error;

use crate::parsing::{ParserInst, ParserRuleFilter};

use super::{ParsedCharacter, ParsedCharacterSlot};

mod parse;

/// An EBNF parser rule specification
#[derive(Debug, PartialEq)]
pub struct EbnfSpecification {
    /// The character classes within this specification
    classes: HashMap<String, Vec<(String, Option<String>)>>,
    /// The matching rules within this specification
    rules: HashMap<String, (EbnfElement, Option<String>)>,
    /// Since hashmaps aren't ordered, the specification order of the rules is listed here to use as rule priority
    rule_priority: Vec<String>,
}

impl EbnfSpecification {
    /// Parses a character from the given `input` if possible
    pub fn parse(&self, input: &str, parser: &ParserInst) -> Option<(ParsedCharacter, usize)> {
        let input_len = input.len();
        self.rule_priority
            .iter()
            .filter_map(|rule_name| {
                let (rule, name_override) = self.rules.get(rule_name).unwrap();
                let (rest, result) = match name_override {
                    Some(name) => rule.parse_override(input, self, parser, name).ok()?,
                    None => rule.parse(input, self, parser).ok()?,
                };
                let chars_parsed = input_len - rest.len();
                let simplified = result.simplify();
                let resolved = simplified.resolve(rule_name.clone());
                Some((resolved, chars_parsed))
            })
            .next()
    }

    /// Checks the validity of the rules in the specification
    pub fn check(&self) -> Result<(), EbnfParserError> {
        for (name, (rule, _)) in &self.rules {
            rule.check(self)
                .map_err(|e| EbnfParserError::InvalidRule(name.clone(), e))?;
        }
        Ok(())
    }
}

/// Errors in the EBNF parser
#[derive(Debug, Error, Clone)]
pub enum EbnfParserError {
    /// Errors while parsing rules
    #[error("could not parse rule \'{0}\'")]
    RuleParse(String),
    /// Rules failing [EbnfElement::check]
    #[error("rule \'{0}\' is invalid: {1}")]
    InvalidRule(String, EbnfRuleError),
    /// Errors while parsing input
    #[error("fatal parser error: {0}")]
    ParserError(String),
}

impl From<nom::Err<nom::error::Error<&str>>> for EbnfParserError {
    fn from(value: nom::Err<nom::error::Error<&str>>) -> Self {
        Self::RuleParse(value.to_string())
    }
}

impl TryFrom<&str> for EbnfSpecification {
    type Error = EbnfParserError;
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        let parsed = match parse::ebnf_spec(value) {
            Ok((remaining, parsed)) => {
                if !remaining.is_empty() {
                    return Err(EbnfParserError::RuleParse(
                        remaining
                            .split_whitespace()
                            .next()
                            .unwrap_or("")
                            .to_string(),
                    ));
                }
                parsed
            }
            Err(e) => match e {
                nom::Err::Error(e) => {
                    return Err(EbnfParserError::RuleParse(
                        e.input.split_whitespace().next().unwrap_or("").to_string(),
                    ));
                }
                nom::Err::Failure(e) => {
                    return Err(EbnfParserError::ParserError(e.to_string()));
                }
                nom::Err::Incomplete(_) => {
                    return Err(EbnfParserError::ParserError("incomplete".to_string()));
                }
            },
        };
        let mut classes = HashMap::new();
        let mut rules = HashMap::new();
        let mut rule_priority = Vec::new();
        parsed.into_iter().for_each(|statement| match statement {
            EbnfStatement::CharacterClass { name, characters } => {
                let mut chars = characters;
                chars.sort_by_key(|a| std::cmp::Reverse(a.0.len()));
                classes.insert(name, chars);
            }
            EbnfStatement::Rule {
                name,
                char_name,
                rule,
            } => {
                rule_priority.push(name.clone());
                rules.insert(name, (rule, char_name));
            }
            EbnfStatement::Comment => {}
        });
        let res = Self {
            classes,
            rules,
            rule_priority,
        };
        res.check()?;
        Ok(res)
    }
}

/// EBNF statements may be either character class declarations or a rule declaration
#[derive(Debug, PartialEq)]
enum EbnfStatement {
    /// A character class
    CharacterClass {
        name: String,
        characters: Vec<(String, Option<String>)>,
    },
    /// A matching rule
    Rule {
        name: String,
        char_name: Option<String>,
        rule: EbnfElement,
    },
    /// A comment, ignored after parsing the rule description
    Comment,
}

/// Internal representation of EBNF parsing results. To use the results, they should be [EbnfParseResult::simplify]ed before calling [EbnfParseResult::resolve].
#[derive(Debug, Clone)]
enum EbnfParseResult {
    /// An empty node, indicating a literal match or lookahead match, or after simplification an empty list
    Empty,
    /// A leaf node, indicating a character class match or a raw string match
    Leaf(String),
    /// A list node, the result of a repetition or a concatenation
    List(Vec<EbnfParseResult>),
    /// A named node, indicating the result of matching a rule placeholder
    Named(Box<EbnfParseResult>, String),
    /// The result of a mapping match
    Mapping(Box<EbnfParseResult>, String),
    /// A name determiner match, a `List` containing this should get converted to a `Named(List(...))`
    Name(Box<EbnfParseResult>),
    /// A result from calling another parser rule
    Completed(ParsedCharacter),
}

impl EbnfParseResult {
    /// Simplifies the parse result tree, flattening [EbnfParseResult::List] elements, removing [EbnfParseResult::Empty] elements.
    /// If a list contains both regular elements and [EbnfParseResult::Mapping]s, all non-mapping elements are removed.
    ///
    /// If the flattened list contains at least one [EbnfParseResult::Name] element, it is wrapped in a [EbnfParseResult::Named] with
    /// the name specified in the first `Name` element.
    ///
    /// Elements other than lists are passed along without modification, simplifying any inner [EbnfParseResult]s.
    fn simplify(self) -> Self {
        match self {
            Self::Empty | Self::Leaf(_) | Self::Completed(_) => self,
            Self::Mapping(content, name) => Self::Mapping(Box::new(content.simplify()), name),
            Self::Named(content, name) => Self::Named(Box::new(content.simplify()), name),
            Self::Name(content) => Self::Name(Box::new(content.simplify())),
            Self::List(v) => {
                let simplified = v.into_iter().map(|res| res.simplify());
                let mut flattened = Vec::new();
                let mut has_mapping = false;
                for res in simplified {
                    match res {
                        Self::Empty => {}
                        simple @ (Self::Leaf(_)
                        | Self::Named(_, _)
                        | Self::Name(_)
                        | Self::Completed(_)) => {
                            flattened.push(simple);
                        }
                        mapping @ Self::Mapping(_, _) => {
                            has_mapping = true;
                            flattened.push(mapping)
                        }
                        Self::List(mut v) => flattened.append(&mut v),
                    }
                }
                let name = flattened
                    .iter()
                    .filter_map(|elem| match elem {
                        Self::Name(inner) => Some(inner.to_string()),
                        _ => None,
                    })
                    .next();
                let final_data = if has_mapping {
                    flattened
                        .into_iter()
                        .filter(|res| matches!(res, Self::Mapping(_, _)))
                        .collect()
                } else {
                    flattened
                };
                let final_inner = if final_data.is_empty() {
                    Self::Empty
                } else {
                    Self::List(final_data)
                };
                if let Some(n) = name {
                    Self::Named(Box::new(final_inner), n)
                } else {
                    final_inner
                }
            }
        }
    }

    /// Resolves the parse result to a [ParsedCharacter]. For reasonable results, the parse result should be simplified first.
    fn resolve(self, char_name: String) -> ParsedCharacter {
        match self {
            Self::Empty | Self::Leaf(_) => char_name.into(),
            Self::Named(elem, name) => elem.resolve(name),
            Self::List(v) => {
                let mut mappings: HashMap<String, Vec<ParsedCharacter>> = HashMap::new();
                for res in v {
                    if let Self::Mapping(slot_res, name) = res {
                        let mut contents = slot_res.resolve_slot();
                        if let Some(existing) = mappings.get_mut(&name) {
                            existing.append(&mut contents)
                        } else {
                            mappings.insert(name, contents);
                        }
                    }
                }
                let slots = mappings
                    .into_iter()
                    .map(|(name, slot)| (name, slot.into()))
                    .collect();
                (char_name, slots).into()
            }
            Self::Mapping(slot_res, name) => (
                char_name,
                HashMap::from([(name, ParsedCharacterSlot::from(slot_res.resolve_slot()))]),
            )
                .into(),
            Self::Name(s) => s.to_string().into(),
            Self::Completed(ch) => ch,
        }
    }

    /// Resolves a single element to a sub-character slot.
    fn resolve_slot(self) -> Vec<ParsedCharacter> {
        match self {
            Self::Empty => vec![],
            Self::Leaf(s) => vec![s.into()],
            Self::Mapping(_, _) => vec![],
            Self::List(v) => v.into_iter().flat_map(|s| s.resolve_slot()).collect(),
            Self::Named(res, name) => vec![res.resolve(name)],
            Self::Name(name) => vec![name.to_string().into()],
            Self::Completed(ch) => vec![ch],
        }
    }
}

impl ToString for EbnfParseResult {
    fn to_string(&self) -> String {
        match self {
            Self::Empty => "".to_string(),
            Self::Leaf(s) => s.clone(),
            Self::List(inner) => inner
                .iter()
                .map(|elem| elem.to_string())
                .collect::<Vec<_>>()
                .join(""),
            Self::Mapping(_, _) => "".to_string(),
            Self::Named(_, _) => "".to_string(),
            Self::Name(inner) => inner.to_string(),
            Self::Completed(ch) => ch.to_string(),
        }
    }
}

/// Internal representation of EBNF parsing rules
#[derive(Debug, PartialEq)]
enum EbnfElement {
    /// A mapping, specified as `element -> mapping_name`. Results in an assignment to a sub-character slot.
    Mapping(Box<EbnfElement>, String),
    /// A placeholder, matching either to another rule or a character class
    Placeholder(String),
    /// A string literal match, specified as `"literal"`
    Literal(String),
    /// A concatenation of multiple matching elements, specified as `elem1 elem2 elem 3`
    Concat(Vec<EbnfElement>),
    /// A grouping of rules, specified as `(elements)`
    Group(Box<EbnfElement>),
    /// A match of one of a list of elements, specified as `elem1 | elem2 | elem3`
    Alternative(Vec<EbnfElement>),
    /// A repetition, specified as `elem*`, `elem+`, `elem?`, or `elem{m,n}` depending on the desired [RepeatType]
    Repeat(Box<EbnfElement>, RepeatType),
    /// A lookahead, matching if its contents are found in the string but not consuming any characters
    Lookahead(Box<EbnfElement>),
    /// A raw string match, returning the string matched by its contents
    Recognize(Box<EbnfElement>),
    /// An element determining the name of the parsed character
    Name(Box<EbnfElement>),
    /// Matches the end of the input string
    Eof,
    /// Matches an element and replaces the output by a static string
    Replace(Box<EbnfElement>, String),
    /// Calls another parser rule
    Call(String),
}

/// Types of [EbnfElement::Repeat] elements
#[derive(Debug, PartialEq)]
enum RepeatType {
    /// 0 or more repetitions (`*`)
    Any,
    /// 1 or more repetitions (`+`)
    AtLeastOne,
    /// Repetitions in the given (inclusive) range. (`{m,n}`, `?` shorthand for `{0,1}`)
    Between(usize, usize),
}

/// Errors in EBNF specifications
#[derive(Debug, Clone, Error)]
pub enum EbnfRuleError {
    /// The given rule either contains itself as a direct or indirect sub-rule
    #[error("may cause recursion")]
    CanRecurse,
    /// The rule can loop indefinitely by matching an empty string within a repetition
    #[error("may loop infinitely")]
    CanLoop,
    /// The rule can match an empty string, causing an infinite loop in the parser
    #[error("may match an empty string")]
    CanMatchEmpty,
}

impl EbnfElement {
    /// Tries to parse one match of the element on `input`, resolving placeholders using `spec`.
    fn parse<'a>(
        &'a self,
        input: &'a str,
        spec: &'a EbnfSpecification,
        parser: &ParserInst,
    ) -> IResult<&'a str, EbnfParseResult> {
        match self {
            Self::Placeholder(name) => {
                if let Some(chars) = spec.classes.get(name) {
                    chars
                        .iter()
                        .filter_map(|ch| {
                            match nom::combinator::map(
                                nom::bytes::complete::tag::<&str, &str, nom::error::Error<&str>>(
                                    ch.0.as_str(),
                                ),
                                |_| {
                                    EbnfParseResult::Leaf(if let Some(replace) = &ch.1 {
                                        replace.clone()
                                    } else {
                                        ch.0.clone()
                                    })
                                },
                            )
                            .parse(input)
                            {
                                Err(_) => None,
                                res => Some(res),
                            }
                        })
                        .next()
                        .unwrap_or_else(|| nom::combinator::fail().parse(input))
                } else if let Some((rule, name_override)) = spec.rules.get(name) {
                    nom::combinator::map(
                        |inp| match name_override {
                            Some(name) => rule.parse_override(inp, spec, parser, name),
                            None => rule.parse(input, spec, parser),
                        },
                        |res| EbnfParseResult::Named(Box::new(res), name.clone()),
                    )
                    .parse(input)
                } else {
                    nom::combinator::fail().parse(input)
                }
            }
            Self::Literal(lit) => {
                nom::combinator::map(nom::bytes::complete::tag(lit.as_str()), |_| {
                    EbnfParseResult::Empty
                })
                .parse(input)
            }
            Self::Repeat(inner, rep) => match rep {
                RepeatType::Any => nom::combinator::map(
                    nom::multi::many0(|inp| inner.parse(inp, spec, parser)),
                    |a| EbnfParseResult::List(a),
                )
                .parse(input),
                RepeatType::AtLeastOne => nom::combinator::map(
                    nom::multi::many1(|inp| inner.parse(inp, spec, parser)),
                    |a| EbnfParseResult::List(a),
                )
                .parse(input),
                RepeatType::Between(min, max) => nom::combinator::map(
                    nom::multi::many_m_n(*min, *max, |inp| inner.parse(inp, spec, parser)),
                    EbnfParseResult::List,
                )
                .parse(input),
            },
            Self::Group(inner) => inner.parse(input, spec, parser),
            Self::Alternative(inner) => inner
                .iter()
                .filter_map(|elem| {
                    let res = elem.parse(input, spec, parser);
                    if res.is_ok() {
                        Some(res)
                    } else {
                        None
                    }
                })
                .next()
                .unwrap_or_else(|| nom::combinator::fail().parse(input)),
            Self::Concat(inner) => {
                let mut internal = input;
                let mut results = Vec::new();
                for elem in inner {
                    let (int_new, res) = elem.parse(internal, spec, parser)?;
                    internal = int_new;
                    results.push(res);
                }
                Ok((internal, EbnfParseResult::List(results)))
            }
            Self::Mapping(inner, name) => nom::combinator::map(
                |inp| inner.parse(inp, spec, parser),
                |res| EbnfParseResult::Mapping(Box::new(res), name.clone()),
            )
            .parse(input),
            Self::Lookahead(inner) => nom::combinator::map(
                nom::combinator::peek(|inp| inner.parse(inp, spec, parser)),
                |_| EbnfParseResult::Empty,
            )
            .parse(input),
            Self::Recognize(inner) => nom::combinator::map(
                nom::combinator::recognize(|inp| inner.parse(inp, spec, parser)),
                |s| EbnfParseResult::Leaf(s.to_string()),
            )
            .parse(input),
            Self::Name(inner) => nom::combinator::map(
                |inp| inner.parse(inp, spec, parser),
                |elem| EbnfParseResult::Name(Box::new(elem)),
            )
            .parse(input),
            Self::Eof => {
                nom::combinator::map(nom::combinator::eof, |_| EbnfParseResult::Empty).parse(input)
            }
            Self::Replace(inner, replace) => nom::combinator::map(
                |inp| inner.parse(inp, spec, parser),
                |_| EbnfParseResult::Leaf(replace.clone()),
            )
            .parse(input),
            Self::Call(name) => match parser
                .parse_one(input, &ParserRuleFilter::Include(vec![name.clone()]))
            {
                Some((res, used)) => nom::combinator::map(nom::bytes::complete::take(used), |_| {
                    EbnfParseResult::Completed(res.clone())
                })
                .parse(input),
                // should probably switch around how errors work here but placeholder
                None => Err(nom::Err::Error(nom::error::make_error(
                    input,
                    nom::error::ErrorKind::MapRes,
                ))),
            },
        }
    }

    /// Parses a character in the input with the resulting name overridden
    fn parse_override<'a>(
        &'a self,
        input: &'a str,
        spec: &'a EbnfSpecification,
        parser: &ParserInst,
        name_override: &str,
    ) -> IResult<&'a str, EbnfParseResult> {
        nom::combinator::map(
            |inp| self.parse(inp, spec, parser),
            |elem| EbnfParseResult::Named(Box::new(elem), name_override.to_string()),
        )
        .parse(input)
    }

    /// Checks whether the rule is valid within the specification by running [Self::can_recurse], [Self::can_match_empty], and [Self::can_loop].
    fn check(&self, spec: &EbnfSpecification) -> Result<(), EbnfRuleError> {
        if self.can_recurse(spec, Vec::new()) {
            Err(EbnfRuleError::CanRecurse)
        } else if self.can_match_empty(spec, Vec::new()) {
            Err(EbnfRuleError::CanMatchEmpty)
        } else if self.can_loop(spec, Vec::new()) {
            Err(EbnfRuleError::CanLoop)
        } else {
            Ok(())
        }
    }

    /// Checks whether the rule could potentially cause infinite recursion. `visited` is used to keep track of rules
    /// which have already been visited when recursing within this function.
    fn can_recurse(&self, spec: &EbnfSpecification, mut visited: Vec<String>) -> bool {
        match self {
            Self::Alternative(items) => items.iter().any(|i| i.can_recurse(spec, visited.clone())),
            Self::Concat(items) => items.iter().any(|i| i.can_recurse(spec, visited.clone())),
            Self::Group(item)
            | Self::Lookahead(item)
            | Self::Mapping(item, _)
            | Self::Recognize(item)
            | Self::Repeat(item, _) => item.can_recurse(spec, visited),
            Self::Placeholder(name) => {
                if visited.contains(name) {
                    true
                } else {
                    spec.rules
                        .get(name)
                        .map(|(i, _)| {
                            visited.push(name.clone());
                            i.can_recurse(spec, visited)
                        })
                        .unwrap_or(false)
                }
            }
            _ => false,
        }
    }

    /// Checks whether the rule can potentially cause an infinite loop by matching an empty string. Infinite recursion is prevented
    /// using `visited`, however this should not normally be used since this runs after [Self::can_recurse].
    fn can_match_empty(&self, spec: &EbnfSpecification, mut visited: Vec<String>) -> bool {
        match self {
            Self::Alternative(items) => items
                .iter()
                .any(|i| i.can_match_empty(spec, visited.clone())),
            Self::Concat(items) => items
                .iter()
                .all(|i| i.can_match_empty(spec, visited.clone())),
            Self::Group(item)
            | Self::Lookahead(item)
            | Self::Mapping(item, _)
            | Self::Recognize(item)
            | Self::Repeat(item, RepeatType::AtLeastOne) => item.can_match_empty(spec, visited),
            Self::Repeat(item, RepeatType::Between(n, _)) => {
                (*n == 0) || item.can_match_empty(spec, visited)
            }
            Self::Repeat(_, RepeatType::Any) => true,
            Self::Placeholder(name) => {
                if visited.contains(name) {
                    true
                } else {
                    if let Some(rule) = spec.rules.get(name) {
                        visited.push(name.clone());
                        rule.0.can_match_empty(spec, visited)
                    } else if let Some(class) = spec.classes.get(name) {
                        class.iter().any(|(ch, _)| ch == "")
                    } else {
                        false
                    }
                }
            }
            Self::Literal(s) => s == "",
            _ => false,
        }
    }

    /// Checks whether the rule can loop infinitely by itself by matching an empty string in a repetition construct.
    fn can_loop(&self, spec: &EbnfSpecification, mut visited: Vec<String>) -> bool {
        match self {
            Self::Alternative(items) => items.iter().any(|i| i.can_loop(spec, visited.clone())),
            Self::Concat(items) => items.iter().any(|i| i.can_loop(spec, visited.clone())),
            Self::Repeat(item, RepeatType::Any) => item.can_match_empty(spec, Vec::new()),
            Self::Group(item)
            | Self::Lookahead(item)
            | Self::Mapping(item, _)
            | Self::Recognize(item)
            | Self::Repeat(item, _) => item.can_loop(spec, visited),
            Self::Placeholder(name) => spec
                .rules
                .get(name)
                .map(|(i, _)| {
                    visited.push(name.to_string());
                    i.can_loop(spec, visited)
                })
                .unwrap_or(false),
            _ => false,
        }
    }
}

#[test]
fn test_parse_charclass() {
    use crate::parsing::explicit_charspec;
    let spec = EbnfSpecification::try_from(
        "
        c :: p s t ;
        v :: a i ;
        syllable = c? -> onset #(v{1,2}) -> nucleus (c -> coda >>(c | \" \"))?;
    ",
    )
    .unwrap();

    let parser_dummy = ParserInst {
        rules: Vec::new(),
        normalization: crate::parsing::NormalizationMode::Disable,
    };

    assert_eq!(
        spec.parse("pasta", &parser_dummy).unwrap().0,
        explicit_charspec::compound_char("syllable(onset: p, nucleus: a, coda: s)")
            .unwrap()
            .1
    )
}
