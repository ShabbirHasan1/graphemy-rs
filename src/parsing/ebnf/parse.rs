use super::*;

use nom::{
    branch::alt,
    bytes::complete::tag,
    character::complete::{digit1, none_of},
    combinator::{eof, map},
    multi::{many1, separated_list1},
    sequence::{delimited, pair, tuple},
    IResult,
};
use nom_unicode::complete::{space0, space1};

pub(super) fn ebnf_spec(input: &str) -> IResult<&str, Vec<EbnfStatement>> {
    delimited(
        space0,
        separated_list1(space0, ebnf_statement),
        pair(space0, eof),
    )(input)
}

fn ebnf_statement(input: &str) -> IResult<&str, EbnfStatement> {
    alt((char_class_def, ebnf_rule_def))(input)
}

fn char_class_def(input: &str) -> IResult<&str, EbnfStatement> {
    map(
        tuple((
            placeholder,
            space0,
            tag("::"),
            space0,
            separated_list1(space1, alt((literal, many1(none_of("\n\t ;"))))),
            space0,
            tag(";"),
        )),
        |(name, _, _, _, chars, _, _)| EbnfStatement::CharacterClass {
            name,
            characters: chars.into_iter().map(|c| c.into_iter().collect()).collect(),
        },
    )(input)
}

fn ebnf_rule_def(input: &str) -> IResult<&str, EbnfStatement> {
    map(
        tuple((
            placeholder,
            space0,
            tag("="),
            space0,
            ebnf_element,
            space0,
            tag(";"),
        )),
        |(name, _, _, _, rule, _, _)| EbnfStatement::Rule { name, rule },
    )(input)
}

fn ebnf_element(input: &str) -> IResult<&str, EbnfElement> {
    alt((
        ebnf_concat,
        ebnf_alternative,
        ebnf_mapping,
        ebnf_repeat,
        ebnf_lookahead,
        ebnf_recognize,
        ebnf_group,
        map(literal, |lit| {
            EbnfElement::Literal(lit.into_iter().collect())
        }),
        map(placeholder, |p| EbnfElement::Placeholder(p)),
    ))(input)
}

fn ebnf_element_low_precedence(input: &str) -> IResult<&str, EbnfElement> {
    alt((
        ebnf_mapping,
        ebnf_repeat,
        ebnf_lookahead,
        ebnf_recognize,
        ebnf_group,
        map(literal, |lit| {
            EbnfElement::Literal(lit.into_iter().collect())
        }),
        map(placeholder, |p| EbnfElement::Placeholder(p)),
    ))(input)
}

fn ebnf_element_mid_precedence(input: &str) -> IResult<&str, EbnfElement> {
    alt((
        ebnf_repeat,
        ebnf_lookahead,
        ebnf_recognize,
        ebnf_group,
        map(literal, |lit| {
            EbnfElement::Literal(lit.into_iter().collect())
        }),
        map(placeholder, |p| EbnfElement::Placeholder(p)),
    ))(input)
}

fn ebnf_element_high_precedence(input: &str) -> IResult<&str, EbnfElement> {
    alt((
        ebnf_group,
        map(literal, |lit| {
            EbnfElement::Literal(lit.into_iter().collect())
        }),
        map(placeholder, |p| EbnfElement::Placeholder(p)),
    ))(input)
}

fn ebnf_mapping(input: &str) -> IResult<&str, EbnfElement> {
    map(
        tuple((
            ebnf_element_mid_precedence,
            space0,
            tag("->"),
            space0,
            placeholder,
        )),
        |(elem, _, _, _, name)| EbnfElement::Mapping(Box::new(elem), name),
    )(input)
}

fn ebnf_concat(input: &str) -> IResult<&str, EbnfElement> {
    map(
        tuple((
            ebnf_element_low_precedence,
            space1,
            separated_list1(space1, ebnf_element_low_precedence),
        )),
        |(first, _, mut elems)| {
            elems.insert(0, first);
            EbnfElement::Concat(elems)
        },
    )(input)
}

fn ebnf_alternative(input: &str) -> IResult<&str, EbnfElement> {
    map(
        tuple((
            ebnf_element_low_precedence,
            tuple((space0, tag("|"), space0)),
            separated_list1(
                tuple((space0, tag("|"), space0)),
                ebnf_element_low_precedence,
            ),
        )),
        |(first, _, mut elems)| {
            elems.insert(0, first);
            EbnfElement::Alternative(elems)
        },
    )(input)
}

fn ebnf_repeat(input: &str) -> IResult<&str, EbnfElement> {
    map(
        tuple((ebnf_element_high_precedence, ebnf_repeat_spec)),
        |(elem, rep)| EbnfElement::Repeat(Box::new(elem), rep),
    )(input)
}

fn ebnf_repeat_spec(input: &str) -> IResult<&str, RepeatType> {
    alt((
        map(tag("*"), |_| RepeatType::Any),
        map(tag("+"), |_| RepeatType::AtLeastOne),
        map(tag("?"), |_| RepeatType::Between(0, 1)),
        map(
            tuple((
                tag("{"),
                digit1::<&str, _>,
                space0,
                tag(","),
                space0,
                digit1,
                space0,
                tag("}"),
            )),
            |(_, min, _, _, _, max, _, _)| {
                RepeatType::Between(
                    min.parse().unwrap_or_default(),
                    max.parse().unwrap_or_default(),
                )
            },
        ),
    ))(input)
}

fn ebnf_lookahead(input: &str) -> IResult<&str, EbnfElement> {
    map(
        tuple((tag(">>"), ebnf_element_high_precedence)),
        |(_, elem)| EbnfElement::Lookahead(Box::new(elem)),
    )(input)
}

fn ebnf_recognize(input: &str) -> IResult<&str, EbnfElement> {
    map(
        tuple((tag("#"), ebnf_element_high_precedence)),
        |(_, elem)| EbnfElement::Recognize(Box::new(elem)),
    )(input)
}

fn ebnf_group(input: &str) -> IResult<&str, EbnfElement> {
    map(
        delimited(pair(tag("("), space0), ebnf_element, pair(space0, tag(")"))),
        |inner| EbnfElement::Group(Box::new(inner)),
    )(input)
}

fn placeholder(input: &str) -> IResult<&str, String> {
    map(many1(none_of("\n\t\" :;-+*#|(){}=<>?")), |s| {
        s.into_iter().collect()
    })(input)
}

fn literal(input: &str) -> IResult<&str, Vec<char>> {
    delimited(tag("\""), many1(alt((escaped, none_of("\"")))), tag("\""))(input)
}

fn escaped(input: &str) -> IResult<&str, char> {
    alt((
        map(tag("\\\""), |_| '\"'),
        map(tag("\\n"), |_| '\n'),
        map(tag("\\t"), |_| '\t'),
    ))(input)
}

#[cfg(test)]
mod test {
    use crate::parsing::ebnf::{
        parse::{char_class_def, ebnf_element},
        EbnfElement, EbnfStatement, RepeatType,
    };

    #[test]
    fn parse_char_def() {
        assert_eq!(
            char_class_def("C :: a b ;"),
            Ok((
                "",
                EbnfStatement::CharacterClass {
                    name: "C".to_string(),
                    characters: vec!["a".to_string(), "b".to_string()]
                }
            ))
        );
        assert_eq!(
            char_class_def("C::\na \"\\n \";"),
            Ok((
                "",
                EbnfStatement::CharacterClass {
                    name: "C".to_string(),
                    characters: vec!["a".to_string(), "\n ".to_string()]
                }
            ))
        );
    }

    #[test]
    fn parse_element() {
        assert_eq!(
            ebnf_element("test"),
            Ok(("", EbnfElement::Placeholder("test".to_string())))
        );
        assert_eq!(
            ebnf_element("test1 test2"),
            Ok((
                "",
                EbnfElement::Concat(vec![
                    EbnfElement::Placeholder("test1".to_string()),
                    EbnfElement::Placeholder("test2".to_string())
                ])
            ))
        );
        assert_eq!(
            ebnf_element("test+ -> asdf"),
            Ok((
                "",
                EbnfElement::Mapping(
                    Box::new(EbnfElement::Repeat(
                        Box::new(EbnfElement::Placeholder("test".to_string())),
                        RepeatType::AtLeastOne
                    )),
                    "asdf".to_string()
                )
            ))
        )
    }
}
