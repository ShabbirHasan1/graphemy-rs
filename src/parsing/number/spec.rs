use crate::parsing::explicit_charspec;
use crate::parsing::ParsedCharacter;
use nom::branch::alt;
use nom::bytes::complete::tag;
use nom::character::complete::{self, none_of};
use nom::combinator::{map, opt};
use nom::multi::{many1, separated_list1};
use nom::sequence::{delimited, pair, preceded, tuple};
use nom::IResult;
use nom_unicode::complete::{space0, space1};

use super::{Digit, DigitMapper};

pub(super) enum NumberParserSpecElement {
    Radix(Vec<Digit>, Option<Vec<Digit>>),
    Mapper(String, DigitMapper),
    Override(String, Digit, ParsedCharacter),
    Prefix(String),
    Container(ParsedCharacter, String),
    Comment,
}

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
    )(input)
}

fn prefix_spec(input: &str) -> IResult<&str, NumberParserSpecElement> {
    map(
        delimited(
            tuple((tag("prefix"), space0, tag("="), space0)),
            identifier,
            pair(space0, tag(";")),
        ),
        |name| NumberParserSpecElement::Prefix(name),
    )(input)
}

fn container_spec(input: &str) -> IResult<&str, NumberParserSpecElement> {
    map(
        delimited(
            tuple((tag("container"), space0, tag("="), space0)),
            tuple((
                explicit_charspec::char,
                space0,
                tag(":"),
                space0,
                identifier,
            )),
            pair(space0, tag(";")),
        ),
        |(ch, _, _, _, container_name)| NumberParserSpecElement::Container(ch, container_name),
    )(input)
}

fn comment(input: &str) -> IResult<&str, NumberParserSpecElement> {
    map(tuple((tag("#"), many1(none_of("\n")))), |_| {
        NumberParserSpecElement::Comment
    })(input)
}

fn radix_spec(input: &str) -> IResult<&str, NumberParserSpecElement> {
    map(
        delimited(
            tuple((tag("radix"), space0, tag("="), space0)),
            pair(
                separated_list1(space0, alt((radix_group, radix))),
                opt(preceded(
                    tuple((space0, tag("."), space0)),
                    separated_list1(space0, alt((radix_group, radix))),
                )),
            ),
            pair(space0, tag(";")),
        ),
        |(int_part, frac_part)| NumberParserSpecElement::Radix(int_part, frac_part),
    )(input)
}

fn radix_group(input: &str) -> IResult<&str, Digit> {
    map(
        pair(
            delimited(
                pair(tag("("), space0),
                separated_list1(space0, alt((radix_group, radix))),
                pair(space0, tag(")")),
            ),
            opt(preceded(space0, mapper_ident)),
        ),
        |(elems, mapper)| Digit::new_group(elems, mapper),
    )(input)
}

fn radix(input: &str) -> IResult<&str, Digit> {
    map(
        tuple((complete::i32, opt(preceded(space0, mapper_ident)))),
        |(r, mapper)| Digit::new(r, mapper),
    )(input)
}

fn mapper_spec(input: &str) -> IResult<&str, NumberParserSpecElement> {
    alt((
        mapper_prefix,
        mapper_map,
        mapper_override,
        mapper_container,
        mapper_multiple,
    ))(input)
}

fn mapper_prefix(input: &str) -> IResult<&str, NumberParserSpecElement> {
    map(
        tuple((
            mapper_ident,
            space1,
            tag("prefix"),
            space1,
            identifier,
            space0,
            tag(";"),
        )),
        |(name, _, _, _, prefix, _, _)| {
            NumberParserSpecElement::Mapper(name, DigitMapper::Prefix(prefix))
        },
    )(input)
}

fn mapper_map(input: &str) -> IResult<&str, NumberParserSpecElement> {
    map(
        tuple((
            mapper_ident,
            space1,
            tag("map"),
            space1,
            separated_list1(
                space0,
                tuple((complete::i32, space0, tag("->"), space0, identifier)),
            ),
            space0,
            tag(";"),
        )),
        |(name, _, _, _, rules, _, _)| {
            let mappings = rules
                .into_iter()
                .map(|(digit, _, _, _, char_name)| (digit, char_name))
                .collect();
            NumberParserSpecElement::Mapper(name, DigitMapper::Map(mappings))
        },
    )(input)
}

fn mapper_container(input: &str) -> IResult<&str, NumberParserSpecElement> {
    map(
        tuple((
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
        )),
        |(name, _, pad, container_name, _, _, _, character, _, _)| {
            NumberParserSpecElement::Mapper(
                name,
                DigitMapper::Container {
                    char: character,
                    container_name,
                    pad: pad.is_some()
                },
            )
        },
    )(input)
}

fn mapper_multiple(input: &str) -> IResult<&str, NumberParserSpecElement> {
    map(
        tuple((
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
        )),
        |(name, _, pad, container_names, _, _, _, char_base, _, _)| {
            NumberParserSpecElement::Mapper(
                name,
                DigitMapper::Multiple {
                    char: char_base,
                    container_names,
                    pad: pad.is_some()
                },
            )
        },
    )(input)
}

fn mapper_override(input: &str) -> IResult<&str, NumberParserSpecElement> {
    map(
        tuple((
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
        )),
        |(name, _, _, _, value, _, _, _, character, _, _)| {
            NumberParserSpecElement::Override(name, value, character)
        },
    )(input)
}

fn mapper_ident(input: &str) -> IResult<&str, String> {
    preceded(tag("@"), identifier)(input)
}

fn identifier(input: &str) -> IResult<&str, String> {
    map(many1(none_of(" @;)\n\t")), |s| s.into_iter().collect())(input)
}
