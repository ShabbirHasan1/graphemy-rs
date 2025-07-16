use super::*;

use nom::{
    branch::alt,
    bytes::complete::tag,
    character::{
        complete::{digit1, none_of},
        one_of,
    },
    combinator::{map, opt, recognize},
    multi::{many0, many1, many_m_n, separated_list1},
    sequence::{delimited, pair},
    IResult,
};
use nom_unicode::complete::{space0, space1};

/// Parses an EBNF specification consisting of a list of [EbnfStatement]s.
pub(super) fn ebnf_spec(input: &str) -> IResult<&str, Vec<EbnfStatement>> {
    delimited(space0, separated_list1(space0, ebnf_statement), space0).parse(input)
}

/// Parses a single [EbnfStatement]
fn ebnf_statement(input: &str) -> IResult<&str, EbnfStatement> {
    alt((char_class_def, ebnf_rule_def, ebnf_comment)).parse(input)
}

/// Parses a character class definition
fn char_class_def(input: &str) -> IResult<&str, EbnfStatement> {
    map(
        (
            placeholder,
            space0,
            tag("::"),
            space0,
            separated_list1(
                space1,
                alt((
                    map(ebnf_comment, |_| None),
                    map((literal, tag(":"), literal), |(s, _, r)| Some((s, Some(r)))),
                    map(literal, |s| Some((s, None))),
                    map(many1(none_of("\n\t ;")), |s| Some((s, None))),
                )),
            ),
            space0,
            tag(";"),
        ),
        |(name, _, _, _, chars, _, _)| EbnfStatement::CharacterClass {
            name,
            characters: chars
                .into_iter()
                .filter_map(|o| o)
                .map(|(c, r)| (c.into_iter().collect(), r.map(|r| r.into_iter().collect())))
                .collect(),
        },
    )
    .parse(input)
}

/// Parses a rule definition
fn ebnf_rule_def(input: &str) -> IResult<&str, EbnfStatement> {
    map(
        (
            placeholder,
            space0,
            opt(delimited(
                pair(tag("["), space0),
                placeholder,
                pair(space0, tag("]")),
            )),
            space0,
            tag("="),
            space0,
            ebnf_element,
            space0,
            tag(";"),
        ),
        |(name, _, char_name, _, _, _, rule, _, _)| EbnfStatement::Rule {
            name,
            char_name,
            rule,
        },
    )
    .parse(input)
}

fn ebnf_comment(input: &str) -> IResult<&str, EbnfStatement> {
    map((tag("//"), many1(none_of("\n"))), |(_, _)| {
        EbnfStatement::Comment
    })
    .parse(input)
}

/// Parses an element.
///
/// Operator precedence is implemented by a hierarchy of element parsing functions, which parse different levels of the
/// precedence order.
///
/// The order of precedence is as follows:
///
/// 1. Groups, literals, placeholders ([ebnf_element_high_precedence])
/// 2. Repeats, lookaheads, raw string matches ([ebnf_element_mid_precedence])
/// 3. Mappings ([ebnf_element_low_precedence])
/// 4. Alternatives, Concatenations (this function)
///
/// Each of these functions parses the elements in the level it is listed as and any in higher levels, with priority in reverse
/// order of this list.
fn ebnf_element(input: &str) -> IResult<&str, EbnfElement> {
    alt((ebnf_concat, ebnf_alternative, ebnf_element_low_precedence)).parse(input)
}

/// Parses an element. See [ebnf_element]
fn ebnf_element_low_precedence(input: &str) -> IResult<&str, EbnfElement> {
    alt((ebnf_mapping, ebnf_element_mid_precedence)).parse(input)
}

/// Parses an element. See [ebnf_element]
fn ebnf_element_mid_precedence(input: &str) -> IResult<&str, EbnfElement> {
    alt((
        map(ebnf_comment, |_| EbnfElement::Literal("".to_string())),
        ebnf_repeat,
        ebnf_lookahead,
        ebnf_recognize,
        ebnf_replace,
        ebnf_element_high_precedence,
    ))
    .parse(input)
}

/// Parses an element. See [ebnf_element]
fn ebnf_element_high_precedence(input: &str) -> IResult<&str, EbnfElement> {
    alt((
        ebnf_group,
        ebnf_name,
        ebnf_call,
        ebnf_eof,
        map(literal, |lit| {
            EbnfElement::Literal(lit.into_iter().collect())
        }),
        map(placeholder, EbnfElement::Placeholder),
    ))
    .parse(input)
}

/// Parses a mapping of the format `element -> mapping_name`
fn ebnf_mapping(input: &str) -> IResult<&str, EbnfElement> {
    map(
        (
            ebnf_element_mid_precedence,
            space0,
            tag("->"),
            space0,
            placeholder,
        ),
        |(elem, _, _, _, name)| EbnfElement::Mapping(Box::new(elem), name),
    )
    .parse(input)
}

/// Parses a concatenation consisting of a whitespace-separated list of elements
fn ebnf_concat(input: &str) -> IResult<&str, EbnfElement> {
    map(
        (
            ebnf_element_low_precedence,
            space1,
            separated_list1(space1, ebnf_element_low_precedence),
        ),
        |(first, _, mut elems)| {
            elems.insert(0, first);
            EbnfElement::Concat(elems)
        },
    )
    .parse(input)
}

/// Parses a `|`- separated list of alternatives
fn ebnf_alternative(input: &str) -> IResult<&str, EbnfElement> {
    map(
        (
            ebnf_element_low_precedence,
            ((space0, tag("|"), space0)),
            separated_list1((space0, tag("|"), space0), ebnf_element_low_precedence),
        ),
        |(first, _, mut elems)| {
            elems.insert(0, first);
            EbnfElement::Alternative(elems)
        },
    )
    .parse(input)
}

/// Parses a repetition specified as an element followed by [ebnf_repeat_spec]
fn ebnf_repeat(input: &str) -> IResult<&str, EbnfElement> {
    map(
        (ebnf_element_high_precedence, ebnf_repeat_spec),
        |(elem, rep)| EbnfElement::Repeat(Box::new(elem), rep),
    )
    .parse(input)
}

/// Parses a repetition specification, `*`, `+`, `?`, or `{m,n}`
fn ebnf_repeat_spec(input: &str) -> IResult<&str, RepeatType> {
    alt((
        map(tag("*"), |_| RepeatType::Any),
        map(tag("+"), |_| RepeatType::AtLeastOne),
        map(tag("?"), |_| RepeatType::Between(0, 1)),
        map(
            (
                tag("{"),
                digit1::<&str, _>,
                space0,
                tag(","),
                space0,
                digit1,
                space0,
                tag("}"),
            ),
            |(_, min, _, _, _, max, _, _)| {
                RepeatType::Between(
                    min.parse().unwrap_or_default(),
                    max.parse().unwrap_or_default(),
                )
            },
        ),
    ))
    .parse(input)
}

/// Parses a lookahead, specified as `>>element`
fn ebnf_lookahead(input: &str) -> IResult<&str, EbnfElement> {
    map((tag(">>"), ebnf_element_high_precedence), |(_, elem)| {
        EbnfElement::Lookahead(Box::new(elem))
    })
    .parse(input)
}

/// Parses a raw string match, specified as `#element`
fn ebnf_recognize(input: &str) -> IResult<&str, EbnfElement> {
    map((tag("#"), ebnf_element_high_precedence), |(_, elem)| {
        EbnfElement::Recognize(Box::new(elem))
    })
    .parse(input)
}

/// Parses a group delimited by parentheses
fn ebnf_group(input: &str) -> IResult<&str, EbnfElement> {
    map(
        delimited(pair(tag("("), space0), ebnf_element, pair(space0, tag(")"))),
        |inner| EbnfElement::Group(Box::new(inner)),
    )
    .parse(input)
}

/// Parses an element delimited by square brackets, which will define a character name.
fn ebnf_name(input: &str) -> IResult<&str, EbnfElement> {
    map(
        delimited(pair(tag("["), space0), ebnf_element, pair(space0, tag("]"))),
        |inner| EbnfElement::Name(Box::new(inner)),
    )
    .parse(input)
}

/// Parses a replaced element `elem:"replace"`
fn ebnf_replace(input: &str) -> IResult<&str, EbnfElement> {
    map(
        (
            ebnf_element_high_precedence,
            space0,
            tag(":"),
            space0,
            literal,
        ),
        |(elem, _, _, _, replace)| {
            EbnfElement::Replace(Box::new(elem), replace.into_iter().collect())
        },
    )
    .parse(input)
}

/// Parses a placeholder name
fn placeholder(input: &str) -> IResult<&str, String> {
    map(many1(none_of("\n\t\" :;-+*#|[](){}=<>?")), |s| {
        s.into_iter().collect()
    })
    .parse(input)
}

/// Parses a string literal
fn literal(input: &str) -> IResult<&str, Vec<char>> {
    delimited(tag("\""), many0(alt((escaped, none_of("\"")))), tag("\"")).parse(input)
}

/// Parses escape characters in strings, currently supporting `\\`, `\"` `\n`, `\t`
fn escaped(input: &str) -> IResult<&str, char> {
    alt((
        map(tag("\\\\"), |_| '\\'),
        map(tag("\\\""), |_| '\"'),
        map(tag("\\n"), |_| '\n'),
        map(tag("\\t"), |_| '\t'),
        map(
            (
                tag("\\x"),
                recognize(many_m_n(2, 2, one_of("012345679abcdefABCDEF"))),
            ),
            |(_, digits)| {
                char::from_u32(u32::from_str_radix(digits, 16).unwrap()).unwrap_or_default()
            },
        ),
        map(
            (
                tag("\\u"),
                recognize(many_m_n(4, 4, one_of("012345679abcdefABCDEF"))),
            ),
            |(_, digits)| {
                char::from_u32(u32::from_str_radix(digits, 16).unwrap()).unwrap_or_default()
            },
        ),
        map(
            (
                tag("\\U"),
                recognize(many_m_n(8, 8, one_of("012345679abcdefABCDEF"))),
            ),
            |(_, digits)| {
                char::from_u32(u32::from_str_radix(digits, 16).unwrap()).unwrap_or_default()
            },
        ),
    ))
    .parse(input)
}

/// Parses the end-of-input matching `\Z`
fn ebnf_eof(input: &str) -> IResult<&str, EbnfElement> {
    map(alt((tag("\\Z"), tag("\\z"))), |_| EbnfElement::Eof).parse(input)
}

fn ebnf_call(input: &str) -> IResult<&str, EbnfElement> {
    map(
        delimited((space0, tag("<")), placeholder, (tag(">"), space0)),
        |name| EbnfElement::Call(name),
    )
    .parse(input)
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
                    characters: vec![("a".to_string(), None), ("b".to_string(), None)]
                }
            ))
        );
        assert_eq!(
            char_class_def("C::\na \"\\n \";"),
            Ok((
                "",
                EbnfStatement::CharacterClass {
                    name: "C".to_string(),
                    characters: vec![("a".to_string(), None), ("\n ".to_string(), None)]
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
