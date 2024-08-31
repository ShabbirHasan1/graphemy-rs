use graphemy::layout::render::OutputSize;
use nom::{
    branch::alt,
    bytes::complete::tag,
    character::complete::{one_of, u32},
    combinator::{eof, map, opt, recognize, verify},
    sequence::{pair, preceded, terminated, tuple},
    Finish, IResult,
};
use std::str::FromStr;

#[derive(Debug, Clone)]
pub struct SizeSpec(pub OutputSize);

impl Default for SizeSpec {
    fn default() -> Self {
        SizeSpec(OutputSize::MaxDimension(1000.0))
    }
}

impl FromStr for SizeSpec {
    type Err = nom::error::Error<String>;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match parse_size_spec(s).finish() {
            Ok((_, res)) => Ok(SizeSpec(res)),
            Err(nom::error::Error { input, code }) => Err(nom::error::Error {
                input: input.to_string(),
                code,
            }),
        }
    }
}

fn parse_size_spec(input: &str) -> IResult<&str, OutputSize> {
    alt((
        parse_dim_spec,
        terminated(parse_dir_spec, eof),
        parse_scale_spec,
        map(verify(parse_rect_spec, |s| s.is_some()), |s| s.unwrap()),
    ))(input)
}

fn parse_dim_spec(input: &str) -> IResult<&str, OutputSize> {
    map(
        tuple((opt(alt((tag("min="), tag("max=")))), u32, eof)),
        |(dir, value, _)| match dir {
            None | Some("max=") => OutputSize::MaxDimension(value as f32),
            Some("min=") => OutputSize::MinDimension(value as f32),
            _ => unreachable!(),
        },
    )(input)
}

fn parse_dir_spec(input: &str) -> IResult<&str, OutputSize> {
    map(
        tuple((
            opt(alt((tag("min"), tag("max")))),
            one_of("wh"),
            tag("="),
            u32,
        )),
        |(dir, dim, _, value)| match (dim, dir) {
            ('w', Some("max")) | ('w', None) => OutputSize::MaxWidth(value as f32),
            ('w', Some("min")) => OutputSize::MinWidth(value as f32),
            ('h', Some("max")) | ('h', None) => OutputSize::MaxHeight(value as f32),
            ('h', Some("min")) => OutputSize::MinHeight(value as f32),
            _ => unreachable!(),
        },
    )(input)
}

fn parse_rect_spec(input: &str) -> IResult<&str, Option<OutputSize>> {
    map(
        tuple((parse_dir_spec, tag(","), parse_dir_spec, eof)),
        |(a, _, b, _)| match (a, b) {
            (OutputSize::MinHeight(h), OutputSize::MinWidth(w))
            | (OutputSize::MinWidth(w), OutputSize::MinHeight(h)) => {
                Some(OutputSize::MinRect(w, h))
            }
            (OutputSize::MaxHeight(h), OutputSize::MaxWidth(w))
            | (OutputSize::MaxWidth(w), OutputSize::MaxHeight(h)) => {
                Some(OutputSize::MaxRect(w, h))
            }
            _ => None,
        },
    )(input)
}

fn parse_scale_spec(input: &str) -> IResult<&str, OutputSize> {
    map(
        terminated(
            pair(
                preceded(tag("s="), u32::<&str, _>),
                opt(preceded(tag("."), recognize(u32))),
            ),
            eof,
        ),
        |(value, frac)| match frac {
            None => OutputSize::Scale(value as f32),
            Some(frac_value) => OutputSize::Scale(
                value as f32
                    + (frac_value.parse::<u32>().unwrap() as f32
                        / 10u32.pow(frac_value.len() as u32) as f32),
            ),
        },
    )(input)
}
