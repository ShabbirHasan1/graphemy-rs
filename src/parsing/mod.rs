mod explicit_charspec;
mod regex_preprocess;
use regex_preprocess::{CompiledRegex, RegexPreprocessError};

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub enum ParsedCharacterSlot {
    Single(ParsedCharacter),
    Container { contents: Vec<ParsedCharacter> },
    Empty,
}

#[derive(Debug, Clone)]
pub struct ParsedCharacter {
    pub name: String,
    pub content: HashMap<String, ParsedCharacterSlot>,
}

impl ToString for ParsedCharacter {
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParserRule {
    pub spec: String,
    pub rule_type: ParseRuleType,
}

impl ParserRule {
    pub fn new(rule_type: ParseRuleType) -> Self {
        ParserRule {
            spec: "".to_string(),
            rule_type,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum ParseRuleType {
    SubString,
    RegEx,
}

enum ParserRuleInst {
    SubString(Vec<(String, ParsedCharacter)>),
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
    fn parse(&self, input: &str, parser: &ParserInst) -> Option<(ParsedCharacter, usize)> {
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
                    println!("{}", cap.get(0).unwrap().as_str());
                    let content = compiled
                        .sub
                        .iter()
                        .filter_map(|(tag, sub_regex)| {
                            if let Some(sub) = cap.name(&tag) {
                                println!("{}: {}", tag, sub.as_str());
                                let mut matches = sub_regex
                                    .find_iter(sub.as_str())
                                    .map(|m| m.as_str().to_string())
                                    .collect::<Vec<_>>();
                                let sub_chars = matches
                                    .iter_mut()
                                    .map(|s| parser.parse(s))
                                    .collect::<Result<Vec<_>, _>>()
                                    .unwrap_or_default()
                                    .into_iter()
                                    .flatten()
                                    .collect::<Vec<_>>();
                                println!("{:?}", sub_chars);
                                Some((tag.clone(), match sub_chars.len() {
                                    0 => ParsedCharacterSlot::Empty,
                                    1 => ParsedCharacterSlot::Single(sub_chars[0].clone()),
                                    _ => ParsedCharacterSlot::Container { contents: sub_chars }
                                }))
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharParser {
    pub rules: Vec<(String, ParserRule)>,
}

impl CharParser {
    pub fn parse(&self, input: &str) -> Result<Vec<ParsedCharacter>, ParseError> {
        let instance = ParserInst::try_from(self)?;
        let mut input_int = input.to_string().clone();
        instance.parse(&mut input_int)
    }
}

impl Default for CharParser {
    fn default() -> Self {
        CharParser { rules: Vec::new() }
    }
}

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
    pub fn parse(&self, input: &mut str) -> Result<Vec<ParsedCharacter>, ParseError> {
        let mut res = Vec::new();
        let mut input_int = input;
        while input_int.len() > 0 {
            let (ch, num_parsed) = self
                .parse_one(input_int)
                .ok_or(ParseError::Input(input_int.to_string()))?;
            res.push(ch);
            input_int = &mut input_int[num_parsed..];
        }
        Ok(res)
    }

    fn parse_one(&self, input: &str) -> Option<(ParsedCharacter, usize)> {
        for (_, rule) in &self.rules {
            if let Some((pchar, len)) = rule.parse(input, self) {
                return Some((pchar, len));
            }
        }
        None
    }
}

#[derive(Debug, Clone)]
pub enum ParseError {
    Input(String),
    Spec(String),
}

impl From<nom::Err<nom::error::Error<&str>>> for ParseError {
    fn from(value: nom::Err<nom::error::Error<&str>>) -> Self {
        Self::Spec(match value {
            nom::Err::Incomplete(_) => "incomplete".to_string(),
            nom::Err::Error(e) => e.input.to_string(),
            nom::Err::Failure(e) => e.input.to_string(),
        })
    }
}

impl From<RegexPreprocessError> for ParseError {
    fn from(value: RegexPreprocessError) -> Self {
        Self::Spec(match value {
            RegexPreprocessError::ParseError(e) => format!("preprocessing parse error: {}", e),
            RegexPreprocessError::RegexError(e) => format!("regex compile error: {}", e),
            RegexPreprocessError::NoGroup => "no named groups".to_string(),
            RegexPreprocessError::MultipleTopLevel => "multiple top-level named groups".to_string(),
            RegexPreprocessError::TooDeep => "hierarchy too deep".to_string(),
        })
    }
}
