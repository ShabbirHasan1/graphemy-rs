use std::collections::HashMap;

use nom::IResult;
use thiserror::Error;

use super::{ParsedCharacter, ParsedCharacterSlot};

mod parse;

#[derive(Debug, PartialEq)]
pub struct EbnfSpecification {
    classes: HashMap<String, Vec<String>>,
    rules: HashMap<String, EbnfElement>,
    rule_priority: Vec<String>,
}

impl EbnfSpecification {
    pub fn parse(&self, input: &str) -> Option<(ParsedCharacter, usize)> {
        let input_len = input.len();
        self.rule_priority
            .iter()
            .filter_map(|rule_name| {
                let rule = self.rules.get(rule_name).unwrap();
                let (rest, result) = rule.parse(input, self).ok()?;
                println!("{result:?}\n -> {:?}", result.clone().simplify());
                let chars_parsed = input_len - rest.len();
                Some((result.simplify().resolve(rule_name.clone()), chars_parsed))
            })
            .next()
    }

    pub fn check(&self) -> Result<(), EbnfParserError> {
        Ok(())
    }
}

#[derive(Debug, Error, Clone)]
pub enum EbnfParserError {
    #[error("could not parse EBNF rule specification: {0}")]
    RuleParse(String),
}

impl From<nom::Err<nom::error::Error<&str>>> for EbnfParserError {
    fn from(value: nom::Err<nom::error::Error<&str>>) -> Self {
        Self::RuleParse(value.to_string())
    }
}

impl TryFrom<&str> for EbnfSpecification {
    type Error = EbnfParserError;
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        let (_, parsed) = parse::ebnf_spec(value)?;
        let mut classes = HashMap::new();
        let mut rules = HashMap::new();
        let mut rule_priority = Vec::new();
        parsed.into_iter().for_each(|statement| match statement {
            EbnfStatement::CharacterClass { name, characters } => {
                let mut chars = characters;
                chars.sort_by(|a, b| b.len().cmp(&a.len()));
                classes.insert(name, chars);
            }
            EbnfStatement::Rule { name, rule } => {
                rule_priority.push(name.clone());
                rules.insert(name, rule);
            }
        });
        Ok(Self {
            classes,
            rules,
            rule_priority,
        })
    }
}

#[derive(Debug, PartialEq)]
enum EbnfStatement {
    CharacterClass {
        name: String,
        characters: Vec<String>,
    },
    Rule {
        name: String,
        rule: EbnfElement,
    },
}

#[derive(Debug, Clone)]
enum EbnfParseResult {
    Empty,
    Leaf(String),
    List(Vec<EbnfParseResult>),
    Named(Box<EbnfParseResult>, String),
    Mapping(Box<EbnfParseResult>, String),
}

impl EbnfParseResult {
    fn simplify(self) -> Self {
        match self {
            Self::Empty | Self::Leaf(_) | Self::Mapping(_, _) | Self::Named(_, _) => self,
            Self::List(v) => {
                let simplified = v.into_iter().map(|res| res.simplify());
                let mut flattened = Vec::new();
                let mut has_mapping = false;
                for res in simplified {
                    match res {
                        Self::Empty => {}
                        leaf @ Self::Leaf(_) => {
                            flattened.push(leaf);
                        }
                        named @ Self::Named(_, _) => {
                            flattened.push(named);
                        }
                        mapping @ Self::Mapping(_, _) => {
                            has_mapping = true;
                            flattened.push(mapping)
                        }
                        Self::List(mut v) => flattened.append(&mut v),
                    }
                }
                if has_mapping {
                    let final_vec = flattened
                        .into_iter()
                        .filter(|res| match res {
                            Self::Mapping(_, _) => true,
                            _ => false,
                        })
                        .collect();
                    Self::List(final_vec)
                } else {
                    Self::List(flattened)
                }
            }
        }
    }

    fn resolve(self, char_name: String) -> ParsedCharacter {
        match self {
            Self::Empty | Self::Leaf(_) | Self::Named(_, _) => char_name.into(),
            Self::List(v) => {
                let mut mappings: HashMap<String, Vec<ParsedCharacter>> = HashMap::new();
                for res in v {
                    match res {
                        Self::Mapping(slot_res, name) => {
                            let mut contents = slot_res.resolve_slot();
                            if let Some(existing) = mappings.get_mut(&name) {
                                existing.append(&mut contents)
                            } else {
                                mappings.insert(name, contents);
                            }
                        }
                        _ => {}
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
        }
    }

    fn resolve_slot(self) -> Vec<ParsedCharacter> {
        match self {
            Self::Empty => vec![],
            Self::Leaf(s) => vec![s.into()],
            Self::Mapping(_, _) => vec![],
            Self::List(v) => v.into_iter().flat_map(|s| s.resolve_slot()).collect(),
            Self::Named(res, name) => vec![res.resolve(name)],
        }
    }
}

#[derive(Debug, PartialEq)]
enum EbnfElement {
    Mapping(Box<EbnfElement>, String),
    Placeholder(String),
    Literal(String),
    Concat(Vec<EbnfElement>),
    Group(Box<EbnfElement>),
    Alternative(Vec<EbnfElement>),
    Repeat(Box<EbnfElement>, RepeatType),
    Lookahead(Box<EbnfElement>),
    Recognize(Box<EbnfElement>),
}

#[derive(Debug, PartialEq)]
enum RepeatType {
    Any,
    AtLeastOne,
    Between(usize, usize),
}

impl EbnfElement {
    fn parse<'a>(
        &'a self,
        input: &'a str,
        spec: &'a EbnfSpecification,
    ) -> IResult<&str, EbnfParseResult> {
        match self {
            Self::Placeholder(name) => {
                if let Some(chars) = spec.classes.get(name) {
                    chars
                        .iter()
                        .filter_map(|ch| {
                            match nom::combinator::map(
                                nom::bytes::complete::tag::<&str, &str, nom::error::Error<&str>>(
                                    ch.as_str(),
                                ),
                                |_| EbnfParseResult::Leaf(ch.clone()),
                            )(input)
                            {
                                Err(_) => None,
                                res => Some(res),
                            }
                        })
                        .next()
                        .unwrap_or_else(|| nom::combinator::fail(input))
                } else if let Some(rule) = spec.rules.get(name) {
                    nom::combinator::map(
                        |inp| rule.parse(inp, spec),
                        |res| EbnfParseResult::Named(Box::new(res), name.clone()),
                    )(input)
                } else {
                    nom::combinator::fail(input)
                }
            }
            Self::Literal(lit) => {
                nom::combinator::map(nom::bytes::complete::tag(lit.as_str()), |_| {
                    EbnfParseResult::Empty
                })(input)
            }
            Self::Repeat(inner, rep) => match rep {
                RepeatType::Any => {
                    nom::combinator::map(nom::multi::many0(|inp| inner.parse(inp, spec)), |a| {
                        EbnfParseResult::List(a)
                    })(input)
                }
                RepeatType::AtLeastOne => {
                    nom::combinator::map(nom::multi::many1(|inp| inner.parse(inp, spec)), |a| {
                        EbnfParseResult::List(a)
                    })(input)
                }
                RepeatType::Between(min, max) => nom::combinator::map(
                    nom::multi::many_m_n(*min, *max, |inp| inner.parse(inp, spec)),
                    |a| EbnfParseResult::List(a),
                )(input),
            },
            Self::Group(inner) => inner.parse(input, spec),
            Self::Alternative(inner) => inner
                .iter()
                .filter_map(|elem| {
                    let res = elem.parse(input, spec);
                    if res.is_ok() {
                        Some(res)
                    } else {
                        None
                    }
                })
                .next()
                .unwrap_or_else(|| nom::combinator::fail(input)),
            Self::Concat(inner) => {
                let mut internal = input;
                let mut results = Vec::new();
                for elem in inner {
                    let (int_new, res) = elem.parse(internal, spec)?;
                    internal = int_new;
                    results.push(res);
                }
                Ok((internal, EbnfParseResult::List(results)))
            }
            Self::Mapping(inner, name) => nom::combinator::map(
                |inp| inner.parse(inp, spec),
                |res| EbnfParseResult::Mapping(Box::new(res), name.clone()),
            )(input),
            Self::Lookahead(inner) => {
                nom::combinator::map(nom::combinator::peek(|inp| inner.parse(inp, spec)), |_| {
                    EbnfParseResult::Empty
                })(input)
            }
            Self::Recognize(inner) => nom::combinator::map(
                nom::combinator::recognize(|inp| inner.parse(inp, spec)),
                |s| EbnfParseResult::Leaf(s.to_string()),
            )(input),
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

    assert_eq!(
        spec.parse("pasta").unwrap().0,
        explicit_charspec::compound_char("syllable(onset: p, nucleus: a, coda: s)")
            .unwrap()
            .1
    )
}
