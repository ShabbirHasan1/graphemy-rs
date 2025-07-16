use super::*;

use std::collections::HashMap;

use nom::branch::alt;
use nom::bytes::complete::tag;
use nom::character::complete::{anychar, none_of};
use nom::combinator::{eof, map};
use nom::multi::{many1, separated_list1};
use nom::sequence::{delimited, pair, preceded};
use nom::{IResult, Parser};
use nom_unicode::complete::{space0, space1};

/// Parses an explicit character specification delimited by `<[` and `]>`
pub fn delimited_char(input: &str) -> IResult<&str, ParsedCharacter> {
    delimited(tag("<["), char, tag("]>")).parse(input)
}

/// Parses the contents of a slot assignment.
///
/// This may be either a single [char()] or a comma-separated list of them, enclosed by square brackets.
fn comp_slot(input: &str) -> IResult<&str, ParsedCharacterSlot> {
    alt((
        map(
            delimited(
                tag("["),
                separated_list1(pair(tag(","), space0), char),
                tag("]"),
            ),
            |r| ParsedCharacterSlot::Container { contents: r },
        ),
        map(char, ParsedCharacterSlot::Single),
    ))
    .parse(input)
}

/// Parses a slot assignment within a compound character of the form `<slot>: <content>` where `<slot>` is an [identifier] and
/// `<content>` is a [comp_slot].
///
/// An empty slot may be specified with `<slot>:_`
fn slot_assign(input: &str) -> IResult<&str, (String, ParsedCharacterSlot)> {
    alt((
        map(identifier.and(tag(":_")), |(k, _)| {
            (k, ParsedCharacterSlot::Empty)
        }),
        map(
            identifier.and(preceded(pair(tag(":"), space0), comp_slot)),
            |(k, v)| (k, v),
        ),
    ))
    .parse(input)
}

/// Parses a compound character of the form `<name>(<slot>, ...)` where `<name>` is an [identifier] and `<slot>` is a [slot_assign]
pub fn compound_char(input: &str) -> IResult<&str, ParsedCharacter> {
    map(
        pair(
            identifier,
            delimited(
                tag("("),
                separated_list1(pair(tag(","), space0), slot_assign),
                tag(")"),
            ),
        ),
        |(n, c)| ParsedCharacter {
            name: n,
            content: HashMap::from_iter(c),
        },
    )
    .parse(input)
}

/// Parses a simple character taking the form of an [identifier]
fn simple_char(input: &str) -> IResult<&str, ParsedCharacter> {
    map(identifier, |r| ParsedCharacter {
        name: r,
        content: HashMap::new(),
    })
    .parse(input)
}

/// Parses a character spec using either [compound_char] or [simple_char]
pub fn char(input: &str) -> IResult<&str, ParsedCharacter> {
    alt((compound_char, simple_char)).parse(input)
}

/// Parses a character assignment of the form `<substring>: <character spec>` where `<substring>` is an [identifier] and
/// `<character spec>` is a [char()].
fn char_assign(input: &str) -> IResult<&str, (String, ParsedCharacter)> {
    alt((
        map(
            (identifier, preceded((tag(":"), space0), char)),
            |(k, v)| (k, v),
        ),
        map(simple_char, |r| (r.name.clone(), r)),
    ))
    .parse(input)
}

/// Parses an escaped character, i.e. any character prefixed by a backslash
fn escaped(input: &str) -> IResult<&str, char> {
    map(preceded(tag("\\"), anychar), |ch| match ch {
        'n' => '\n',
        '\n' => ' ',
        other => other,
    })
    .parse(input)
}

/// Parses an identifier, where all characters which have special meaning in the parser (`()[], :;\` and newlines) must be escaped
fn identifier(input: &str) -> IResult<&str, String> {
    map(many1(alt((none_of("()[], \\\n:;"), escaped))), |s| {
        s.into_iter().collect()
    })
    .parse(input)
}

/// Parses a list of substring to parsed character mappings
pub fn parse_spec(input: &str) -> IResult<&str, Vec<(String, ParsedCharacter)>> {
    alt((
        separated_list1(space1, char_assign),
        map(preceded(space0, eof), |_| Vec::new()),
    ))
    .parse(input)
}
