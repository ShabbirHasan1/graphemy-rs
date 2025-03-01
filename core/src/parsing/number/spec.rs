use crate::parsing::explicit_charspec;
use crate::parsing::ParsedCharacter;
use nom::{
    branch::alt,
    bytes::complete::tag,
    character::complete::{self, none_of},
    combinator::{map, opt},
    multi::{many1, separated_list1},
    sequence::{delimited, pair, preceded},
};
use nom::{IResult, Parser};
use nom_unicode::complete::{space0, space1};

use super::{Digit, DigitMapper};

/// Elements in the number parser specification produced by the parser
pub(super) enum NumberParserSpecElement {
    Radix(Vec<Digit>, Option<Vec<Digit>>),
    Mapper(String, DigitMapper),
    Override(String, Digit, ParsedCharacter),
    Prefix(String),
    Container(ParsedCharacter, String),
    Comment,
}

/// Parses a number parser specification
pub(super) fn number_parser(input: &str) -> IResult<&str, Vec<NumberParserSpecElement>> {
    delimited(
        space0,
        separated_list1(
            space0,
            alt((
                prefix_spec,
                mapper_spec,
                radix_spec,
                container_spec,
                comment,
            )),
        ),
        opt(space0),
    )
    .parse(input)
}

/// Parses a prefix specification
fn prefix_spec(input: &str) -> IResult<&str, NumberParserSpecElement> {
    map(
        delimited(
            (tag("prefix"), space0, tag("="), space0),
            identifier,
            pair(space0, tag(";")),
        ),
        NumberParserSpecElement::Prefix,
    )
    .parse(input)
}

/// Parses a container specification
fn container_spec(input: &str) -> IResult<&str, NumberParserSpecElement> {
    map(
        delimited(
            (tag("container"), space0, tag("="), space0),
            (
                explicit_charspec::char,
                space0,
                tag(":"),
                space0,
                identifier,
            ),
            pair(space0, tag(";")),
        ),
        |(ch, _, _, _, container_name)| NumberParserSpecElement::Container(ch, container_name),
    )
    .parse(input)
}

/// Parses a comment beginning with `#` and ending at a newline
fn comment(input: &str) -> IResult<&str, NumberParserSpecElement> {
    map((tag("#"), many1(none_of("\n"))), |_| {
        NumberParserSpecElement::Comment
    })
    .parse(input)
}

/// Parses a top level radix specification
fn radix_spec(input: &str) -> IResult<&str, NumberParserSpecElement> {
    map(
        delimited(
            (tag("radix"), space0, tag("="), space0),
            pair(
                separated_list1(space1, alt((radix_group, radix))),
                opt(preceded(
                    (space0, tag("."), space0),
                    separated_list1(space1, alt((radix_group, radix))),
                )),
            ),
            pair(opt(space0), tag(";")),
        ),
        |(int_part, frac_part)| NumberParserSpecElement::Radix(int_part, frac_part),
    )
    .parse(input)
}

/// Parses a radix group specification delimited by parentheses with an optional mapper specification
fn radix_group(input: &str) -> IResult<&str, Digit> {
    map(
        pair(
            delimited(
                pair(tag("("), space0),
                separated_list1(space1, alt((radix_group, radix))),
                pair(opt(space0), tag(")")),
            ),
            opt(preceded(space0, mapper_ident)),
        ),
        |(elems, mapper)| Digit::new_group(elems, mapper),
    )
    .parse(input)
}

/// Parses a single digit of a radix specification with an optional mapper specification
fn radix(input: &str) -> IResult<&str, Digit> {
    map(
        (complete::i32, opt(preceded(space0, mapper_ident))),
        |(r, mapper)| Digit::new(r, mapper),
    )
    .parse(input)
}

/// Parses a mapper definition. Wrapper around [mapper_prefix], [mapper_map], [mapper_override], [mapper_container] and [mapper_multiple].
fn mapper_spec(input: &str) -> IResult<&str, NumberParserSpecElement> {
    alt((
        mapper_prefix,
        mapper_map,
        mapper_override,
        mapper_container,
        mapper_multiple,
    ))
    .parse(input)
}

/// Parses a prefix mapper definition
fn mapper_prefix(input: &str) -> IResult<&str, NumberParserSpecElement> {
    map(
        (
            mapper_ident,
            space1,
            tag("prefix"),
            space1,
            identifier,
            space0,
            tag(";"),
        ),
        |(name, _, _, _, prefix, _, _)| {
            NumberParserSpecElement::Mapper(name, DigitMapper::Prefix(prefix))
        },
    )
    .parse(input)
}

/// Parses a mapping mapper definition
fn mapper_map(input: &str) -> IResult<&str, NumberParserSpecElement> {
    map(
        (
            mapper_ident,
            space1,
            tag("map"),
            space1,
            separated_list1(
                space0,
                (complete::i32, space0, tag("->"), space0, identifier),
            ),
            space0,
            tag(";"),
        ),
        |(name, _, _, _, rules, _, _)| {
            let mappings = rules
                .into_iter()
                .map(|(digit, _, _, _, char_name)| (digit, char_name))
                .collect();
            NumberParserSpecElement::Mapper(name, DigitMapper::Map(mappings))
        },
    )
    .parse(input)
}

/// Parses a container mapper definition
fn mapper_container(input: &str) -> IResult<&str, NumberParserSpecElement> {
    map(
        (
            mapper_ident,
            space1,
            opt(pair(tag("pad"), space1)),
            identifier,
            space1,
            tag("in"),
            space1,
            explicit_charspec::char,
            space0,
            tag(";"),
        ),
        |(name, _, pad, container_name, _, _, _, character, _, _)| {
            NumberParserSpecElement::Mapper(
                name,
                DigitMapper::Container {
                    char: character,
                    container_name,
                    pad: pad.is_some(),
                },
            )
        },
    )
    .parse(input)
}

/// Parses a multiple subcharacter mapper definition
fn mapper_multiple(input: &str) -> IResult<&str, NumberParserSpecElement> {
    map(
        (
            mapper_ident,
            space1,
            opt(pair(tag("pad"), space1)),
            delimited(
                pair(tag("("), space0),
                separated_list1(space0, identifier),
                pair(space0, tag(")")),
            ),
            space1,
            tag("in"),
            space1,
            explicit_charspec::char,
            space0,
            tag(";"),
        ),
        |(name, _, pad, container_names, _, _, _, char_base, _, _)| {
            NumberParserSpecElement::Mapper(
                name,
                DigitMapper::Multiple {
                    char: char_base,
                    container_names,
                    pad: pad.is_some(),
                },
            )
        },
    )
    .parse(input)
}

/// Parses a digit group override
fn mapper_override(input: &str) -> IResult<&str, NumberParserSpecElement> {
    map(
        (
            mapper_ident,
            space1,
            tag("case"),
            space1,
            radix_group,
            opt(space0),
            tag(":"),
            space0,
            explicit_charspec::char,
            space0,
            tag(";"),
        ),
        |(name, _, _, _, value, _, _, _, character, _, _)| {
            NumberParserSpecElement::Override(name, value, character)
        },
    )
    .parse(input)
}

/// Parses a mapper identifier, i.e. an [identifier] prefixed with `@`
fn mapper_ident(input: &str) -> IResult<&str, String> {
    preceded(tag("@"), identifier).parse(input)
}

/// Parses an identifier for number parsers
fn identifier(input: &str) -> IResult<&str, String> {
    map(many1(none_of(" @;()\n\t")), |s| s.into_iter().collect()).parse(input)
}
