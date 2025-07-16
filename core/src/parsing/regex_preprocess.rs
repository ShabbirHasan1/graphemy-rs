use super::*;

use nom::{
    branch::alt,
    bytes::complete::tag,
    character::complete::{anychar, char, none_of},
    combinator::map,
    multi::many1,
    sequence::{delimited, pair},
    IResult, Parser,
};

use regex;

/// Parses an escaped character, i.e. a backslash followed by any character
fn escaped(input: &str) -> IResult<&str, Vec<char>> {
    map(pair(char('\\'), anychar), |c| vec![c.0, c.1]).parse(input)
}

/// Parses regex text not including parentheses
fn regex_text(input: &str) -> IResult<&str, String> {
    map(many1(alt((many1(none_of("()\\")), escaped))), |s| {
        s.into_iter().flatten().collect()
    })
    .parse(input)
}

/// Parses a group name, allowing any text except parentheses and angle brackets
fn group_name(input: &str) -> IResult<&str, String> {
    map(many1(alt((many1(none_of("()<>\\\n")), escaped))), |s| {
        s.into_iter().flatten().collect()
    })
    .parse(input)
}

/// Internal abstraction for parsing and modifying regular expressions
#[derive(Debug, Clone)]
enum RegexContent {
    /// Any regex content which is not a group
    Normal(String),
    /// A non-named group
    Group(Vec<RegexContent>),
    /// A named group, which may be repeatable
    NamedGroup {
        name: String,
        content: Vec<RegexContent>,
        repeat: Option<char>,
    },
}

impl RegexContent {
    /// Converts the structure back into a string representation for use in the main parsing regular expression
    fn to_string_main(&self) -> String {
        match self {
            Self::Normal(s) => s.clone(),
            Self::Group(content) => format!(
                "({})",
                content
                    .iter()
                    .map(|c| c.to_string_main())
                    .collect::<Vec<_>>()
                    .join("")
            ),
            Self::NamedGroup {
                name,
                content,
                repeat,
            } => match repeat {
                None => format!(
                    "(?P<{}>{})",
                    name,
                    content
                        .iter()
                        .map(|c| c.to_string_main())
                        .collect::<Vec<_>>()
                        .join("")
                ),
                Some(r) => format!(
                    "(?P<{}>({}){})",
                    name,
                    content
                        .iter()
                        .map(|c| c.to_string_main())
                        .collect::<Vec<_>>()
                        .join(""),
                    r
                ),
            },
        }
    }

    /// Converts the structure back into a string for parsing groups matched within the main regex
    fn to_string_sub(&self) -> String {
        match self {
            Self::Normal(s) => s.clone(),
            Self::Group(content) => format!(
                "({})",
                content
                    .iter()
                    .map(|c| c.to_string_sub())
                    .collect::<Vec<_>>()
                    .join("")
            ),
            Self::NamedGroup {
                name,
                content,
                repeat: _,
            } => format!(
                "(?P<{}>{})",
                name,
                content
                    .iter()
                    .map(|c| c.to_string_sub())
                    .collect::<Vec<_>>()
                    .join("")
            ),
        }
    }

    /// Returns true if the instance is a [RegexContent::NamedGroup]
    fn is_named_group(&self) -> bool {
        matches!(
            self,
            Self::NamedGroup {
                name: _,
                content: _,
                repeat: _
            }
        )
    }

    /// Returns true if any of the groups within the expression contain a [RegexContent::NamedGroup]
    fn has_named_subgroup(&self) -> bool {
        match self {
            Self::Normal(_) => false,
            Self::Group(content) => content
                .iter()
                .any(|c| c.is_named_group() || c.has_named_subgroup()),
            Self::NamedGroup {
                name: _,
                content,
                repeat: _,
            } => content
                .iter()
                .any(|c| c.is_named_group() || c.has_named_subgroup()),
        }
    }

    /// Gets all named subgroups of the expression
    fn get_named_subgroups(&self) -> Vec<&Self> {
        match self {
            Self::Normal(_) => Vec::new(),
            Self::Group(content)
            | Self::NamedGroup {
                name: _,
                content,
                repeat: _,
            } => content
                .iter()
                .flat_map(|c| match c {
                    Self::Normal(_) => Vec::new(),
                    Self::Group(_) => c.get_named_subgroups(),
                    Self::NamedGroup {
                        name: _,
                        content: _,
                        repeat: _,
                    } => vec![c],
                })
                .collect(),
        }
    }
}

/// Parses a named group within a regular expression into a [RegexContent::NamedGroup]
fn named_group(input: &str) -> IResult<&str, RegexContent> {
    map(
        (
            tag("(?P<"),
            group_name,
            tag(">"),
            regex_content,
            alt((tag(")+"), tag(")*"), tag(")"))),
        ),
        |(_, n, _, c, end)| match end {
            ")" => RegexContent::NamedGroup {
                name: n,
                content: c,
                repeat: None,
            },
            ")+" => RegexContent::NamedGroup {
                name: n,
                content: c,
                repeat: Some('+'),
            },
            ")*" => RegexContent::NamedGroup {
                name: n,
                content: c,
                repeat: Some('*'),
            },
            _ => unreachable!(),
        },
    )
    .parse(input)
}

/// Parses an unnamed group within a regular expression into a [RegexContent::Group]
fn unnamed_group(input: &str) -> IResult<&str, RegexContent> {
    map(delimited(tag("("), regex_content, tag(")")), |c| {
        RegexContent::Group(c)
    })
    .parse(input)
}

/// Parses any non-group regular expression content into [RegexContent::Normal]
fn base_content(input: &str) -> IResult<&str, RegexContent> {
    map(regex_text, RegexContent::Normal).parse(input)
}

/// Parses regex content.
fn regex_content(input: &str) -> IResult<&str, Vec<RegexContent>> {
    many1(alt((named_group, unnamed_group, base_content))).parse(input)
}

/// A preprocessed regular expression
#[derive(Debug, Clone)]
struct PreprocessedRegex {
    /// The name of the main group in the original expression
    main_name: String,
    /// The preprocessed regular expression string
    regex_str: String,
    /// Preprocessed strings for all the groups within the regular expression string
    sub_regex: HashMap<String, String>,
}

/// Errors occurring in regular expression preprocessing
#[derive(Debug, Error, Clone)]
pub enum RegexPreprocessError {
    /// Asserted if there was no top level group
    #[error("no named group")]
    NoGroup,
    /// Asserted if there were multiple named groups at the top level of the expression
    #[error("multiple top level groups")]
    MultipleTopLevel,
    /// Asserted if there were multiple levels of named groups within the top level group
    #[error("hierarchy too deep")]
    TooDeep,
    /// Asserted if the regular expression could not be parsed by the preprocessor
    #[error("could not parse regex for preprocessing: {0}")]
    ParseError(String),
    /// Asserted if the regular expression could not be parsed by the regex compiler
    #[error("could not parse regex: {0}")]
    RegexError(#[from] regex::Error),
}

impl From<nom::Err<nom::error::Error<&str>>> for RegexPreprocessError {
    fn from(value: nom::Err<nom::error::Error<&str>>) -> Self {
        RegexPreprocessError::ParseError(value.to_string())
    }
}

impl TryFrom<&str> for PreprocessedRegex {
    type Error = RegexPreprocessError;
    fn try_from(input: &str) -> Result<Self, RegexPreprocessError> {
        let (_, content) = regex_content(input)?;
        let mut top_level_group = content.iter().filter(|c| c.is_named_group());
        let first_group = top_level_group
            .next()
            .ok_or(RegexPreprocessError::NoGroup)?;
        if top_level_group.next().is_some() {
            return Err(RegexPreprocessError::MultipleTopLevel);
        }
        let name = match first_group {
            RegexContent::NamedGroup {
                name,
                content: _,
                repeat: _,
            } => name.clone(),
            _ => unreachable!(),
        };
        let subgroups = first_group.get_named_subgroups();
        if subgroups.iter().any(|grp| grp.has_named_subgroup()) {
            return Err(RegexPreprocessError::TooDeep);
        }
        Ok(PreprocessedRegex {
            main_name: name,
            regex_str: std::iter::once(&RegexContent::Normal("^".to_string()))
                .chain(content.iter())
                .map(|c| c.to_string_main())
                .collect::<Vec<_>>()
                .join(""),
            sub_regex: subgroups
                .iter()
                .map(|grp| match grp {
                    RegexContent::NamedGroup {
                        name,
                        content: _,
                        repeat: _,
                    } => (name.clone(), grp.to_string_sub()),
                    _ => unreachable!(),
                })
                .collect(),
        })
    }
}

/// A compiled preprocessed regular expression
pub struct CompiledRegex {
    /// The name of the top level group
    pub name: String,
    /// The compiled main regex
    pub main: regex::Regex,
    /// The compiled regular expressions for each named group
    pub sub: HashMap<String, regex::Regex>,
}

impl CompiledRegex {
    /// Tries to parse a character from `input`.
    pub fn parse(
        &self,
        input: &str,
        parser: &ParserInst,
        name: &str,
    ) -> Option<(ParsedCharacter, usize)> {
        let cap = self.main.captures(input)?;
        let len = cap.get(0).unwrap().as_str().len();
        let content = self
            .sub
            .iter()
            .filter_map(|(tag, sub_regex)| {
                if let Some(sub) = cap.name(tag) {
                    let mut matches = sub_regex
                        .find_iter(sub.as_str())
                        .map(|m| m.as_str().to_string())
                        .collect::<Vec<_>>();
                    let sub_chars = matches
                        .iter_mut()
                        .map(|s| parser.parse(s, ParserRuleFilter::Exclude(vec![name.to_string()])))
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
                name: self.name.clone(),
                content,
            },
            len,
        ))
    }
}

impl TryFrom<PreprocessedRegex> for CompiledRegex {
    type Error = RegexPreprocessError;
    fn try_from(value: PreprocessedRegex) -> Result<Self, Self::Error> {
        let main_regex = regex::Regex::try_from(value.regex_str)?;
        let sub_regex = value
            .sub_regex
            .iter()
            .map(|(k, v)| match regex::Regex::try_from(v.as_str()) {
                Ok(re) => Ok((k.clone(), re)),
                Err(e) => Err(e),
            })
            .collect::<Result<HashMap<_, _>, _>>()?;
        Ok(Self {
            name: value.main_name,
            main: main_regex,
            sub: sub_regex,
        })
    }
}

impl TryFrom<&str> for CompiledRegex {
    type Error = RegexPreprocessError;
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        let preproc = PreprocessedRegex::try_from(value)?;
        Self::try_from(preproc)
    }
}
