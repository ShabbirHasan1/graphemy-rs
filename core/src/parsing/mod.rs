mod parsed_char;
pub use parsed_char::*;
pub mod explicit_charspec;
mod regex_preprocess;
use regex_preprocess::{CompiledRegex, RegexPreprocessError};
mod ebnf;
use ebnf::{EbnfParserError, EbnfSpecification};
mod number;
use number::{NumberParser, NumberParserError};
mod script;
use script::{ScriptError, ScriptParser};

use serde::{Deserialize, Serialize};
use std::{cmp::Reverse, collections::HashMap};
use thiserror::Error;
use unicode_normalization::UnicodeNormalization;

use crate::character::{CharLibNode, CharLibrary};

/// A parser rule definition, stored as the original string and a type to interpret it as. For processing, rules are parsed
/// and internal representations constructed which are used for the actual parsing.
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
    /// EBNF rule
    Ebnf,
    /// Rhai script rule
    Script,
    /// Number parser rule
    Number,
    /// Category-based rule
    Category,
}

/// A parser rule
enum ParserRuleInst {
    /// A substring rule which checks for any prefixes of the input string matching one of its entries and replaces it with the
    /// appropriate character
    SubString(Vec<(String, ParsedCharacter)>),
    /// A regular expression rule which parses the text with a regular expression and maps its named groups to subcharacters.
    RegEx(CompiledRegex),
    /// An EBNF rule (see [ebnf])
    Ebnf(EbnfSpecification),
    /// A Rhai script rule (see [script])
    Script(ScriptParser),
    /// A number parsing rule (see [number])
    Number(NumberParser),
}

impl ParserRuleInst {
    fn compile(value: &ParserRule, library: &CharLibrary) -> Result<Self, ParseError> {
        match value.rule_type {
            // managed rules are just lists of character structures
            ParseRuleType::SubString => {
                let (_, parsed) = explicit_charspec::parse_spec(&value.spec)?;
                Ok(Self::SubString(parsed))
            }
            ParseRuleType::RegEx => {
                let preproc = CompiledRegex::try_from(value.spec.as_str())?;
                Ok(Self::RegEx(preproc))
            }
            ParseRuleType::Ebnf => {
                let preproc = EbnfSpecification::try_from(value.spec.as_str())?;
                preproc.check()?;
                Ok(Self::Ebnf(preproc))
            }
            ParseRuleType::Script => Ok(Self::Script(value.spec.as_str().try_into()?)),
            ParseRuleType::Number => Ok(Self::Number(value.spec.as_str().try_into()?)),
            ParseRuleType::Category => {
                let categories = value
                    .spec
                    .lines()
                    .map(|line| {
                        line.replace("\\/", "\0")
                            .split('/')
                            .map(|seg| seg.replace('\0', "\\/").replace("\\\\", "\\"))
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                let characters = categories
                    .iter()
                    .filter_map(|path| {
                        if let Some(CharLibNode::Category(_, content)) =
                            library.get_path(path.into())
                        {
                            Some(content.iter())
                        } else {
                            None
                        }
                    })
                    .flatten();
                let mut chars = characters
                    .filter_map(|node| match node {
                        CharLibNode::Character(ch) => {
                            Some((ch.to_string(), ParsedCharacter::from(ch.to_string())))
                        }
                        CharLibNode::Compound(name) => library
                            .get_compound(name)
                            .map(|pchar| (name.to_string(), pchar.clone())),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                chars.sort_by_key(|(name, _)| Reverse(name.len()));
                Ok(Self::SubString(chars))
            }
        }
    }
}

pub enum ParserRuleFilter {
    None,
    Exclude(Vec<String>),
    Include(Vec<String>),
}

impl ParserRuleFilter {
    pub fn check(&self, name: &str) -> bool {
        match self {
            Self::None => true,
            Self::Exclude(vals) => vals.iter().all(|exc| **exc != *name),
            Self::Include(vals) => vals.iter().any(|exc| **exc == *name),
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
            Self::RegEx(compiled) => compiled.parse(input, parser, name),
            Self::Ebnf(ebnf_spec) => ebnf_spec.parse(input, parser),
            Self::Script(script) => script.parse(input),
            Self::Number(np) => np.parse(input),
        }
    }
}

/// The character parser definition is a list of parser rules
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CharParser {
    pub rules: Vec<(String, ParserRule)>,
    #[serde(default)]
    pub normalization: NormalizationMode,
}

impl CharParser {
    /// Parses the given input with this parser. The parser is first compiled, which incurs some performance penalty.
    /// Should only be used if interaction with the parsed result is required, otherwise use [crate::Engine].
    pub fn parse(
        &self,
        input: &str,
        library: &CharLibrary,
    ) -> Result<Vec<ParsedCharacter>, ParseError> {
        let instance = ParserInst::compile(self, library)?;
        instance.parse(input, ParserRuleFilter::None)
    }
}

/// A compiled parser instance which can parse text
pub(crate) struct ParserInst {
    rules: Vec<(String, ParserRuleInst)>,
    pub normalization: NormalizationMode,
}

impl ParserInst {
    pub fn compile(value: &CharParser, library: &CharLibrary) -> Result<Self, ParseError> {
        Ok(ParserInst {
            rules: value
                .rules
                .iter()
                .map(|(name, rule)| {
                    Ok::<_, ParseError>((name.clone(), ParserRuleInst::compile(rule, library)?))
                })
                .collect::<Result<Vec<_>, _>>()?,
            normalization: value.normalization,
        })
    }
}

impl ParserInst {
    /// Parses the given input string by repeatedly applying [ParserInst::parse_one].
    pub fn parse(
        &self,
        input: &str,
        filter: ParserRuleFilter,
    ) -> Result<Vec<ParsedCharacter>, ParseError> {
        let mut res = Vec::new();
        let input_owned;
        let mut input_int = match self.normalization {
            NormalizationMode::Disable => input,
            NormalizationMode::Decompose => {
                input_owned = input.nfd().collect::<String>();
                input_owned.as_str()
            }
            NormalizationMode::Compose => {
                input_owned = input.nfc().collect::<String>();
                input_owned.as_str()
            }
        };
        while !input_int.is_empty() {
            let (ch, num_parsed) = self
                .parse_one(input_int, &filter)
                .ok_or(ParseError::Input(input_int.to_string()))?;
            res.push(ch);
            input_int = &input_int[num_parsed..];
        }
        Ok(res)
    }

    /// Parses one character from the given input string if possible
    fn parse_one(
        &self,
        input: &str,
        filter: &ParserRuleFilter,
    ) -> Option<(ParsedCharacter, usize)> {
        let initial_len = input.len();
        if let Ok((s, pch)) = explicit_charspec::delimited_char(input) {
            return Some((pch, initial_len - s.len()));
        }
        for (name, rule) in &self.rules {
            if filter.check(name) {
                if let Some((pchar, len)) = rule.parse(input, self, name) {
                    if len > 0 {
                        return Some((pchar, len));
                    }
                }
            }
        }
        // default fallbacks for newlines and spaces
        match input.chars().next() {
            Some('\n') => Some((ParsedCharacter::from("__newline"), 1)),
            Some(' ') | Some('\t') => Some((ParsedCharacter::from("__blank"), 1)),
            _ => None,
        }
    }
}

/// Errors in parsing
#[derive(Debug, Clone, Error)]
pub enum ParseError {
    /// Asserted when the input could not be parsed by any of the parser's rules
    #[error("invalid input: {0}")]
    Input(String),
    /// Asserted when a regex rule could not be preprocessed.
    #[error("could not process regex parser specification: {0}")]
    Regex(#[from] RegexPreprocessError),
    /// Asserted when a substring rule could not be parsed.
    #[error("could not parse explicit character structure specification: {0}")]
    CharSpec(String),
    /// Asserted when an EBNF rule specification could not be parsed.
    #[error("could not parse EBNF parser specification: {0}")]
    Ebnf(#[from] EbnfParserError),
    /// Asserted when a Rhai rule script could not be parsed.
    #[error("parsing script error: {0}")]
    Script(#[from] ScriptError),
    /// Asserted when a number parser specification could not be parsed.
    #[error("could not parse number parser specification: {0}")]
    Number(#[from] NumberParserError),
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

/// Options for normalizing unicode input
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub enum NormalizationMode {
    Disable,
    #[default]
    Decompose,
    Compose,
}

impl ToString for NormalizationMode {
    fn to_string(&self) -> String {
        match self {
            Self::Disable => "Disabled",
            Self::Decompose => "Decomposition",
            Self::Compose => "Composition",
        }
        .to_string()
    }
}

impl From<usize> for NormalizationMode {
    fn from(value: usize) -> Self {
        match value {
            0 => NormalizationMode::Disable,
            1 => NormalizationMode::Decompose,
            2 => NormalizationMode::Compose,
            _ => NormalizationMode::Disable,
        }
    }
}

impl From<NormalizationMode> for usize {
    fn from(value: NormalizationMode) -> usize {
        match value {
            NormalizationMode::Disable => 0,
            NormalizationMode::Decompose => 1,
            NormalizationMode::Compose => 2,
        }
    }
}
