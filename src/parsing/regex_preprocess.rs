use super::*;

use nom::branch::alt;
use nom::bytes::complete::tag;
use nom::character::complete::{anychar, char, none_of};
use nom::combinator::map;
use nom::multi::many1;
use nom::sequence::{delimited, pair, tuple};
use nom::IResult;

use regex;

fn escaped(input: &str) -> IResult<&str, Vec<char>> {
    map(pair(char('\\'), anychar), |c| vec![c.0, c.1])(input)
}

fn regex_text(input: &str) -> IResult<&str, String> {
    map(many1(alt((many1(none_of("()\\")), escaped))), |s| {
        s.into_iter().flatten().collect()
    })(input)
}

fn group_name(input: &str) -> IResult<&str, String> {
    map(many1(alt((many1(none_of("()<>\\\n")), escaped))), |s| {
        s.into_iter().flatten().collect()
    })(input)
}

#[derive(Debug, Clone)]
enum RegexContent {
    Normal(String),
    Group(Vec<RegexContent>),
    NamedGroup {
        name: String,
        content: Vec<RegexContent>,
        repeat: Option<char>,
    },
}

impl RegexContent {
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

    fn is_named_group(&self) -> bool {
        match self {
            Self::NamedGroup {
                name: _,
                content: _,
                repeat: _,
            } => true,
            _ => false,
        }
    }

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

fn named_group(input: &str) -> IResult<&str, RegexContent> {
    map(
        tuple((
            tag("(?P<"),
            group_name,
            tag(">"),
            regex_content,
            alt((tag(")+"), tag(")*"), tag(")"))),
        )),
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
    )(input)
}

fn unnamed_group(input: &str) -> IResult<&str, RegexContent> {
    map(delimited(tag("("), regex_content, tag(")")), |c| {
        RegexContent::Group(c)
    })(input)
}

fn base_content(input: &str) -> IResult<&str, RegexContent> {
    map(regex_text, |c| RegexContent::Normal(c))(input)
}

fn regex_content(input: &str) -> IResult<&str, Vec<RegexContent>> {
    many1(alt((named_group, unnamed_group, base_content)))(input)
}

#[derive(Debug, Clone)]
struct PreprocessedRegex {
    main_name: String,
    regex_str: String,
    sub_regex: HashMap<String, String>,
}

#[derive(Debug, Error, Clone)]
pub enum RegexPreprocessError {
    #[error("no named group")]
    NoGroup,
    #[error("multiple top level groups")]
    MultipleTopLevel,
    #[error("hierarchy too deep")]
    TooDeep,
    #[error("could not parse regex for preprocessing: {0}")]
    ParseError(String),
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
        println!(
            "{:?}",
            content
                .iter()
                .map(|c| c.to_string_main())
                .collect::<Vec<_>>()
                .join("")
        );
        println!(
            "{:?}",
            subgroups
                .iter()
                .map(|g| g.to_string_sub())
                .collect::<Vec<_>>()
        );
        Ok(PreprocessedRegex {
            main_name: name,
            regex_str: content
                .iter()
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

pub struct CompiledRegex {
    pub name: String,
    pub main: regex::Regex,
    pub sub: HashMap<String, regex::Regex>,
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
        println!("{:?}", preproc);
        Self::try_from(preproc)
    }
}
