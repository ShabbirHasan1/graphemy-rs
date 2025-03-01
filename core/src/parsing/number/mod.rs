use std::collections::HashMap;

use super::ParsedCharacter;

mod spec;
use bigdecimal::{BigDecimal, Num, ToPrimitive};
use spec::NumberParserSpecElement;
use thiserror::Error;

use nom::branch::alt;
use nom::bytes::complete::tag;
use nom::character::complete::{digit1, one_of};
use nom::combinator::{map, opt};
use nom::multi::many1;
use nom::sequence::{pair, preceded};
use nom::Parser;

/// Characters the digit parser will accept as digit characters (up to base 36)
const DIGIT_CHARS: &str = "0123456789aAbBcCdDeEfFgGhHiIjJkKlLmMnNoOpPqQrRsStTuUvVwWxXyYzZ";

/// Errors encountered within the digit parser
#[derive(Debug, Clone, Error)]
pub enum NumberParserError {
    /// Internal parser error
    #[error("syntax error: {0}")]
    Parser(String),
    /// Asserted when a rule could not be parsed
    #[error("invalid rule: {0}")]
    Rule(String),
}

impl From<nom::Err<nom::error::Error<&str>>> for NumberParserError {
    fn from(value: nom::Err<nom::error::Error<&str>>) -> Self {
        match value {
            nom::Err::Error(e) | nom::Err::Failure(e) => {
                Self::Parser(format!("{} ({:?})", e.input, e.code))
            }
            _ => Self::Parser("incomplete (this should not happen)".to_string()),
        }
    }
}

/// The number parser definition data
#[derive(Debug)]
pub(super) struct NumberParser {
    prefix: String,
    character: ParsedCharacter,
    container: String,
    int_digits: Vec<Digit>,
    frac_digits: Vec<Digit>,
    mappers: HashMap<String, DigitMapper>,
    overrides: HashMap<(String, Digit), ParsedCharacter>,
}

impl Default for NumberParser {
    fn default() -> Self {
        Self {
            prefix: "".to_string(),
            character: "number".into(),
            container: "contents".into(),
            int_digits: vec![Digit::new(10, None)],
            frac_digits: vec![Digit::new(10, None)],
            mappers: HashMap::new(),
            overrides: HashMap::new(),
        }
    }
}

impl TryFrom<&str> for NumberParser {
    type Error = NumberParserError;
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        let (remaining, specs) = spec::number_parser(value)?;
        if !remaining.is_empty() {
            return Err(NumberParserError::Rule(
                remaining
                    .split_whitespace()
                    .next()
                    .unwrap_or_default()
                    .to_string(),
            ));
        }
        let mut spec = Self::default();
        for elem in specs {
            match elem {
                NumberParserSpecElement::Radix(int_part, frac_part) => {
                    let mut int_part_rev: Vec<Digit> =
                        int_part.iter().map(|d| d.clone().reverse()).collect();
                    int_part_rev.reverse();
                    spec.int_digits = int_part_rev;
                    if let Some(frac) = frac_part {
                        spec.frac_digits = frac;
                    } else {
                        let lsd = spec.int_digits.last().unwrap();
                        spec.frac_digits = vec![lsd.clone()]
                    }
                }
                NumberParserSpecElement::Prefix(pfx) => {
                    spec.prefix = pfx;
                }
                NumberParserSpecElement::Mapper(name, mapper) => {
                    spec.mappers.insert(name, mapper);
                }
                NumberParserSpecElement::Container(pchar, cname) => {
                    spec.character = pchar;
                    spec.container = cname;
                }
                NumberParserSpecElement::Override(name, value, character) => {
                    spec.overrides.insert((name, value), character);
                }
                NumberParserSpecElement::Comment => {}
            }
        }
        Ok(spec)
    }
}

impl NumberParser {
    /// Attempts to parse a number from the input string
    pub fn parse(&self, input: &str) -> Option<(ParsedCharacter, usize)> {
        let previous = input.len();
        // parse number specification
        let (remaining, (integer_part, _frac_part, in_radix, _frac_precision)) = (
            preceded(
                tag::<&str, &str, nom::error::Error<&str>>(self.prefix.as_str()),
                map(many1(one_of(DIGIT_CHARS)), |cs| {
                    cs.into_iter().collect::<String>()
                }),
            ),
            opt(preceded(tag("."), many1(one_of(DIGIT_CHARS)))),
            opt(preceded(tag(":"), alt((tag("n"), tag("d"), digit1)))),
            opt(preceded(pair(opt(tag(":")), tag(".")), digit1)),
        )
            .parse(input)
            .ok()?;
        let chars_used = previous - remaining.len();

        // parse integer part value
        let mut integer_value = match in_radix {
            Some("d") | None => BigDecimal::from_str_radix(integer_part.as_str(), 10).ok(),
            Some("n") => todo!(),
            _ => None,
        }?;
        let mut digits = Vec::new();
        let mut digit_iter = self.int_digits.iter();
        let mut next_digit = digit_iter.next().unwrap();
        while integer_value > 0.into() {
            digits.push(next_digit.convert(&mut integer_value));
            if let Some(new_digit) = digit_iter.next() {
                next_digit = new_digit;
            }
        }
        digits.reverse();
        // fill in zero if no digits
        if digits.is_empty() {
            digits.push(next_digit.convert(&mut integer_value));
        }

        let mut done = false;
        digits
            .first_mut()
            .map(|d| d.remove_leading_zeroes(&mut done, &self.mappers));

        let digits_conv: Vec<_> = digits
            .iter()
            .flat_map(|d| d.resolve(&self.mappers, &self.overrides))
            .collect();

        let mut base = self.character.clone();
        base.content
            .insert(self.container.clone(), digits_conv.into());
        Some((base, chars_used))
    }
}

/// Representation of a digit, used in both definitions and internally during the conversion process
#[derive(Debug, Clone, Hash, PartialEq, Eq)]
enum Digit {
    Single(i32, Option<String>),
    Group(Vec<Digit>, Option<String>),
}

impl Digit {
    /// Creates a new single digit
    fn new(radix: i32, mapper: Option<String>) -> Self {
        Self::Single(radix, mapper)
    }

    /// Creates a new digit group
    fn new_group(elements: Vec<Digit>, mapper: Option<String>) -> Self {
        Self::Group(elements, mapper)
    }

    /// Reverses the contents of the digit if it is a group
    fn reverse(self) -> Self {
        match self {
            Self::Single(_, _) => self,
            Self::Group(sub, name) => {
                let mut sub_reversed: Vec<Digit> = sub.into_iter().map(|d| d.reverse()).collect();
                sub_reversed.reverse();
                Self::Group(sub_reversed, name)
            }
        }
    }

    /// Removes mapper information to compare it against overrides
    fn without_mapper(self) -> Self {
        match self {
            Self::Single(value, _) => Self::Single(value, None),
            Self::Group(values, _) => Self::Group(
                values.into_iter().map(|v| v.without_mapper()).collect(),
                None,
            ),
        }
    }

    /// Extracts a digit or group from the given number using `self` as the specification
    fn convert(&self, number: &mut BigDecimal) -> Digit {
        match self {
            Self::Single(radix, mapper) => {
                let value = number.clone() % BigDecimal::from(radix);
                *number = (number.clone() - value.clone()) / *radix;
                Digit::Single(value.to_i32().unwrap_or(0), mapper.clone())
            }
            Self::Group(radices, mapper) => {
                let mut results: Vec<_> = radices.iter().map(|r| r.convert(number)).collect();
                results.reverse();
                Digit::Group(results, mapper.clone())
            }
        }
    }

    /// Resolves converted digits into characters
    fn resolve(
        &self,
        mappers: &HashMap<String, DigitMapper>,
        overrides: &HashMap<(String, Digit), ParsedCharacter>,
    ) -> Vec<ParsedCharacter> {
        match self {
            Self::Single(value, mapper) => match get_mapper_single(mapper, mappers) {
                Some(DigitMapper::Prefix(pfx)) => {
                    vec![ParsedCharacter::from(format!("{pfx}{value}"))]
                }
                Some(DigitMapper::Map(mapping)) => {
                    if let Some(name) = mapping.get(value) {
                        vec![ParsedCharacter::from(name.as_str())]
                    } else {
                        vec![ParsedCharacter::from(value.to_string())]
                    }
                }
                _ => vec![ParsedCharacter::from(value.to_string())],
            },
            Self::Group(values, mapper) => {
                let without_mapper = self.clone().without_mapper();
                if let Some(mp) = mapper.as_ref() {
                    if let Some(ovrd) = overrides.get(&(mp.clone(), without_mapper)) {
                        return vec![ovrd.clone()];
                    }
                }
                let sub_mapped: Vec<_> = values
                    .iter()
                    .flat_map(|v| v.resolve(mappers, overrides))
                    .collect();
                match get_mapper_group(mapper, mappers) {
                    Some(DigitMapper::Container {
                        char,
                        container_name,
                        pad: _,
                    }) => {
                        let mut base = char.clone();
                        base.content
                            .insert(container_name.clone(), sub_mapped.into());
                        vec![base]
                    }
                    Some(DigitMapper::Multiple {
                        char,
                        container_names,
                        pad: _,
                    }) => {
                        let mut base = char.clone();
                        for (container, character) in
                            container_names.iter().zip(sub_mapped.into_iter())
                        {
                            base.content.insert(container.clone(), character.into());
                        }
                        vec![base]
                    }
                    _ => sub_mapped,
                }
            }
        }
    }

    /// Removes leading zeroes if possible, returning `true` if it can be removed.
    fn remove_leading_zeroes(
        &mut self,
        done: &mut bool,
        mappers: &HashMap<String, DigitMapper>,
    ) -> bool {
        match self {
            Self::Single(value, _) => {
                print!("{value} {done}");
                if !*done && *value == 0 {
                    true
                } else {
                    *done = true;
                    false
                }
            }
            Self::Group(contents, mapper) => {
                let pad = get_mapper_group(mapper, mappers)
                    .map(|m| m.pad())
                    .unwrap_or(false);
                if pad {
                    return false;
                }
                contents.retain_mut(|d| !d.remove_leading_zeroes(done, mappers));
                !*done && contents.is_empty()
            }
        }
    }
}

/// Gets a mapper from the given hashmap if it is of a type suitable for single digits
fn get_mapper_single<'a>(
    name: &Option<String>,
    mappers: &'a HashMap<String, DigitMapper>,
) -> Option<&'a DigitMapper> {
    let name = name.as_ref()?;
    match mappers.get(name)? {
        mp @ DigitMapper::Prefix(_) => Some(mp),
        mp @ DigitMapper::Map(_) => Some(mp),
        _ => None,
    }
}

/// Gets a mapper from the given hashmap if it is of a type suitable for digit groups
fn get_mapper_group<'a>(
    name: &Option<String>,
    mappers: &'a HashMap<String, DigitMapper>,
) -> Option<&'a DigitMapper> {
    let name = name.as_ref()?;
    match mappers.get(name)? {
        mp @ DigitMapper::Container {
            char: _,
            container_name: _,
            pad: _,
        } => Some(mp),
        mp @ DigitMapper::Multiple {
            char: _,
            container_names: _,
            pad: _,
        } => Some(mp),
        _ => None,
    }
}

/// A digit mapper definition
#[derive(Debug)]
enum DigitMapper {
    Prefix(String),
    Map(HashMap<i32, String>),
    Container {
        char: ParsedCharacter,
        container_name: String,
        pad: bool,
    },
    Multiple {
        char: ParsedCharacter,
        container_names: Vec<String>,
        pad: bool,
    },
}

impl DigitMapper {
    /// Gets the zero-padding setting for groups, `false` for single character mappers
    fn pad(&self) -> bool {
        match self {
            Self::Container {
                char: _,
                container_name: _,
                pad,
            } => *pad,
            Self::Multiple {
                char: _,
                container_names: _,
                pad,
            } => *pad,
            _ => false,
        }
    }
}
