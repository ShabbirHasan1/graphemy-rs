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

fn comp_slot(input: &str) -> IResult<&str, ParsedCharacterSlot> {
    alt((
        map(
            delimited(
                tag("["),
                separated_list1(pair(tag(","), space0), char),
                tag("]"),
            ),
            |r| ParsedCharacterSlot::Container {
                contents: Vec::from(r),
            },
        ),
        map(char, |r| ParsedCharacterSlot::Single(r)),
    ))(input)
}

fn slot_assign(input: &str) -> IResult<&str, (String, ParsedCharacterSlot)> {
    alt((
        map(identifier.and(tag(":_")), |(k, _)| {
            (k, ParsedCharacterSlot::Empty)
        }),
        map(
            identifier.and(preceded(pair(tag(":"), space0), comp_slot)),
            |(k, v)| (k, v),
        ),
    ))(input)
}

fn compound_char(input: &str) -> IResult<&str, ParsedCharacter> {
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
            content: HashMap::from_iter(c.into_iter()),
        },
    )(input)
}

fn simple_char(input: &str) -> IResult<&str, ParsedCharacter> {
    map(identifier, |r| ParsedCharacter {
        name: r,
        content: HashMap::new(),
    })(input)
}

fn char(input: &str) -> IResult<&str, ParsedCharacter> {
    alt((compound_char, simple_char))(input)
}

fn char_assign(input: &str) -> IResult<&str, (String, ParsedCharacter)> {
    alt((
        map(
            identifier.and(preceded(pair(tag(":"), space0), char)),
            |(k, v)| (k, v),
        ),
        map(simple_char, |r| (r.name.clone(), r)),
    ))(input)
}

fn escaped(input: &str) -> IResult<&str, char> {
    preceded(tag("\\"), anychar)(input)
}

fn identifier(input: &str) -> IResult<&str, String> {
    map(many1(alt((none_of("()[], \\\n:"), escaped))), |s| {
        s.into_iter().collect()
    })(input)
}

pub fn parse_spec(input: &str) -> IResult<&str, Vec<(String, ParsedCharacter)>> {
    alt((
        separated_list1(space1, char_assign),
        map(preceded(space1, eof), |_| Vec::new()),
    ))(input)
}
