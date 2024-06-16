mod explicit_charspec;
mod regex_preprocess;
use regex_preprocess::{CompiledRegex, RegexPreprocessError};

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;

/// A component with in a parsed character
#[derive(Debug, Clone)]
pub enum ParsedCharacterSlot {
    /// A single sub-character, used for references and containers
    Single(ParsedCharacter),
    /// Multiple sub-characters, used for containers
    Container { contents: Vec<ParsedCharacter> },
    /// An empth reference or container
    Empty,
}

/// An abstract parsed character
#[derive(Debug, Clone)]
pub struct ParsedCharacter {
    /// The name of the character
    pub name: String,
    /// Contents of any components of the character
    pub content: HashMap<String, ParsedCharacterSlot>,
}

impl ToString for ParsedCharacter {
    /// Generates a string representation of the parsed character. The generated output is in the same format parsed by [explicit_charspec].
    fn to_string(&self) -> String {
        let content_str = self
            .content
            .iter()
            .filter_map(|(tag, sub)| match sub {
                ParsedCharacterSlot::Empty => None,
                ParsedCharacterSlot::Single(pc) => Some(format!("{}: {}", tag, pc.to_string())),
                ParsedCharacterSlot::Container { contents: pcs } => Some(format!(
                    "{}: [{}]",
                    tag,
                    pcs.iter()
                        .map(|pc| pc.to_string())
                        .collect::<Vec<_>>()
                        .join(", ")
                )),
            })
            .collect::<Vec<_>>()
            .join(", ");

        if content_str.len() == 0 {
            self.name.clone()
        } else {
            format!("{}({})", self.name, content_str)
        }
    }
}

/// A parser rule definition, stored as the original string and a type to interpret it as. The actual processing is handled by
/// [ParserRuleInst], which this type is converted to when parsing text.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParserRule {
    pub spec: String,
    pub rule_type: ParseRuleType,
}

impl ParserRule {
    /// Creates a new empty rule
    pub fn new(rule_type: ParseRuleType) -> Self {
        ParserRule {
            spec: "".to_string(),
            rule_type,
        }
    }
}

/// Parsing rule types
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum ParseRuleType {
    /// Substring rule
    SubString,
    /// Regular expression rule
    RegEx,
}

/// A parser rule
enum ParserRuleInst {
    /// A substring rule which checks for any prefixes of the input string matching one of its entries and replaces it with the
    /// appropriate character
    SubString(Vec<(String, ParsedCharacter)>),
    /// A regular expression rule which parses the text with a regular expression and maps its named groups to subcharacters.
    RegEx(CompiledRegex),
}

impl TryFrom<&ParserRule> for ParserRuleInst {
    type Error = ParseError;
    fn try_from(value: &ParserRule) -> Result<Self, Self::Error> {
        match value.rule_type {
            ParseRuleType::SubString => {
                let (_, parsed) = explicit_charspec::parse_spec(&value.spec)?;
                println!("{:?}", parsed);
                Ok(ParserRuleInst::SubString(parsed))
            }
            ParseRuleType::RegEx => {
                let preproc = CompiledRegex::try_from(value.spec.as_str())?;
                Ok(ParserRuleInst::RegEx(preproc))
            }
        }
    }
}

impl ParserRuleInst {
    /// Attempts to parse the given input string with the parser rule.
    fn parse(
        &self,
        input: &str,
        parser: &ParserInst,
        name: &str,
    ) -> Option<(ParsedCharacter, usize)> {
        match self {
            Self::SubString(options) => {
                for (substr, spec) in options {
                    if input.starts_with(substr) {
                        return Some((spec.clone(), substr.len()));
                    }
                }
                None
            }
            Self::RegEx(compiled) => {
                if let Some(cap) = compiled.main.captures(input) {
                    let len = cap.get(0).unwrap().as_str().len();
                    let content = compiled
                        .sub
                        .iter()
                        .filter_map(|(tag, sub_regex)| {
                            if let Some(sub) = cap.name(&tag) {
                                let mut matches = sub_regex
                                    .find_iter(sub.as_str())
                                    .map(|m| m.as_str().to_string())
                                    .collect::<Vec<_>>();
                                let sub_chars = matches
                                    .iter_mut()
                                    .map(|s| parser.parse(s, name))
                                    .collect::<Result<Vec<_>, _>>()
                                    .unwrap_or_default()
                                    .into_iter()
                                    .flatten()
                                    .collect::<Vec<_>>();
                                Some((
                                    tag.clone(),
                                    match sub_chars.len() {
                                        0 => ParsedCharacterSlot::Empty,
                                        1 => ParsedCharacterSlot::Single(sub_chars[0].clone()),
                                        _ => ParsedCharacterSlot::Container {
                                            contents: sub_chars,
                                        },
                                    },
                                ))
                            } else {
                                None
                            }
                        })
                        .collect();
                    Some((
                        ParsedCharacter {
                            name: compiled.name.clone(),
                            content,
                        },
                        len,
                    ))
                } else {
                    None
                }
            }
        }
    }
}

/// The character parser definition is a list of parser rules
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharParser {
    pub rules: Vec<(String, ParserRule)>,
}

impl CharParser {
    /// Parses the given input with this parser. The parser is first compiled into a [ParserInst].
    pub fn parse(&self, input: &str) -> Result<Vec<ParsedCharacter>, ParseError> {
        let instance = ParserInst::try_from(self)?;
        let mut input_int = input.to_string().clone();
        instance.parse(&mut input_int, "")
    }
}

impl Default for CharParser {
    fn default() -> Self {
        CharParser { rules: Vec::new() }
    }
}

/// A compiled parser instance which can parse text
struct ParserInst {
    rules: Vec<(String, ParserRuleInst)>,
}

impl TryFrom<&CharParser> for ParserInst {
    type Error = ParseError;
    fn try_from(value: &CharParser) -> Result<Self, Self::Error> {
        Ok(ParserInst {
            rules: value
                .rules
                .iter()
                .map(|(name, rule)| {
                    Ok::<_, ParseError>((name.clone(), ParserRuleInst::try_from(rule)?))
                })
                .collect::<Result<Vec<_>, _>>()?,
        })
    }
}

impl ParserInst {
    /// Parses the given input string by repeatedly applying [ParserInst::parse_one].
    pub fn parse(&self, input: &mut str, parent: &str) -> Result<Vec<ParsedCharacter>, ParseError> {
        let mut res = Vec::new();
        let mut input_int = input;
        while input_int.len() > 0 {
            let (ch, num_parsed) = self
                .parse_one(input_int, parent)
                .ok_or(ParseError::Input(input_int.to_string()))?;
            res.push(ch);
            input_int = &mut input_int[num_parsed..];
        }
        Ok(res)
    }

    /// Parses one character from the given input string if possible
    fn parse_one(&self, input: &str, parent: &str) -> Option<(ParsedCharacter, usize)> {
        for (name, rule) in &self.rules {
            if parent != name {
                if let Some((pchar, len)) = rule.parse(input, self, name) {
                    return Some((pchar, len));
                }
            }
        }
        None
    }
}

/// Errors in parsing
#[derive(Debug, Clone, Error)]
pub enum ParseError {
    /// Asserted when the input could not be parsed by any of the parser's rules
    #[error("invalid input: {0}")]
    Input(String),
    /// Asserted when a regex rule could not be preprocessed by [regex_preprocess].
    #[error("could not process regex parser specification: {0}")]
    Regex(#[from] RegexPreprocessError),
    /// Asserted when a substring rule could not be parsed by [explicit_charspec].
    #[error("could not parse explicit character structure specification: {0}")]
    CharSpec(String),
}

impl From<nom::Err<nom::error::Error<&str>>> for ParseError {
    fn from(value: nom::Err<nom::error::Error<&str>>) -> Self {
        Self::CharSpec(match value {
            nom::Err::Incomplete(_) => "incomplete".to_string(),
            nom::Err::Error(e) => e.input.to_string(),
            nom::Err::Failure(e) => e.input.to_string(),
        })
    }
}
