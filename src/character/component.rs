use resvg::usvg;
use serde::{Deserialize, Serialize};

use super::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PathSegment {
    Move(CharPosition),
    Line(CharPosition),
    Bezier([CharPosition; 3]),
}

impl PathSegment {
    pub fn get_bb(
        &self,
        transform: &usvg::Transform,
        resolver_state: &PartiallyResolvedChar,
    ) -> Result<BoundingBox, PosResolveError> {
        match self {
            PathSegment::Line(pos) | PathSegment::Move(pos) => {
                let resolved = pos.resolve(transform, resolver_state)?;
                Ok(BoundingBox::from(resolved))
            }
            PathSegment::Bezier(positions) => {
                let resolved = positions
                    .iter()
                    .map(|p| p.resolve(transform, resolver_state))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(resolved
                    .iter()
                    .map(|p| BoundingBox::from(*p))
                    .fold(BoundingBox::NOTHING, |a, b| a.max(&b)))
            }
        }
    }

    pub fn last_pos(&self) -> &CharPosition {
        match self {
            PathSegment::Line(pos) | PathSegment::Move(pos) => pos,
            PathSegment::Bezier([_, _, pos]) => pos,
        }
    }

    pub fn to_bezier(&mut self, prev_pos: (f32, f32)) {
        match self {
            PathSegment::Line(pos) | PathSegment::Move(pos) => {
                *self = PathSegment::Bezier([CharPosition::new(prev_pos), pos.clone(), pos.clone()])
            }
            PathSegment::Bezier(_) => {}
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CharContainerLayout {
    Auto,
    FixedSize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrokeSettings {
    width: f32,
    cap: LineCap,
    join: LineJoin,
}

impl Default for StrokeSettings {
    fn default() -> Self {
        Self {
            width: 1.0,
            cap: LineCap::Butt,
            join: LineJoin::Miter,
        }
    }
}

impl StrokeSettings {
    pub fn with_color(&self, color: (u8, u8, u8, u8)) -> usvg::Stroke {
        let mut stroke: usvg::Stroke = self.into();
        stroke.paint = usvg::Paint::Color(usvg::Color {
            red: color.0,
            green: color.1,
            blue: color.2,
        });
        stroke.opacity =
            usvg::Opacity::from(usvg::NormalizedF32::new(color.3 as f32 / 255.0).unwrap());
        stroke
    }
}

impl From<&StrokeSettings> for usvg::Stroke {
    fn from(value: &StrokeSettings) -> Self {
        usvg::Stroke {
            paint: usvg::Paint::Color(usvg::Color::black()),
            dasharray: None,
            dashoffset: 0.0,
            miterlimit: usvg::StrokeMiterlimit::default(),
            opacity: usvg::Opacity::ONE,
            width: usvg::StrokeWidth::new(value.width).unwrap(),
            linecap: value.cap.into(),
            linejoin: value.join.into(),
        }
    }
}

#[derive(Debug, Copy, Clone, Serialize, Deserialize)]
pub enum LineCap {
    Butt,
    Round,
    Square,
}

impl From<LineCap> for usvg::LineCap {
    fn from(value: LineCap) -> Self {
        match value {
            LineCap::Butt => usvg::LineCap::Butt,
            LineCap::Round => usvg::LineCap::Round,
            LineCap::Square => usvg::LineCap::Square,
        }
    }
}

#[derive(Debug, Copy, Clone, Serialize, Deserialize)]
pub enum LineJoin {
    Miter,
    Round,
    Bevel,
}

impl From<LineJoin> for usvg::LineJoin {
    fn from(value: LineJoin) -> Self {
        match value {
            LineJoin::Miter => usvg::LineJoin::Miter,
            LineJoin::Round => usvg::LineJoin::Round,
            LineJoin::Bevel => usvg::LineJoin::Bevel,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CharComponent {
    Path {
        segments: Vec<PathSegment>,
        fill: bool,
        stroke: Option<String>,
    },
    Container(CharContainerLayout),
    Reference,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharComponentSpec {
    pub comp: CharComponent,
    pub pos: CharPosition,
    pub tag: String,
}

impl CharComponentSpec {
    pub fn new(tag: String, comp: CharComponent) -> Self {
        CharComponentSpec {
            comp,
            pos: CharPosition::new((0.0, 0.0)),
            tag,
        }
    }

    pub fn new_path(tag: String) -> Self {
        Self::new(
            tag,
            CharComponent::Path {
                segments: vec![PathSegment::Move(CharPosition::new((0.0, 0.0)))],
                fill: false,
                stroke: Some("default".to_string()),
            },
        )
    }

    pub fn new_container(tag: String, layout: CharContainerLayout) -> Self {
        Self::new(tag, CharComponent::Container(layout))
    }

    pub fn new_ref(tag: String) -> Self {
        Self::new(tag, CharComponent::Reference)
    }

    pub fn has_inner(&self) -> bool {
        match self.comp {
            CharComponent::Path {
                segments: _,
                fill: _,
                stroke: _,
            } => false,
            CharComponent::Container(_) => true,
            CharComponent::Reference => true,
        }
    }

    pub fn get_bb(
        &self,
        resolver_state: &PartiallyResolvedChar,
        realization: Option<&mut SubCharacter>,
    ) -> Result<(usvg::Transform, BoundingBox), PosResolveError> {
        let resolved_pos = self
            .pos
            .resolve(&usvg::Transform::identity(), resolver_state)?;
        let self_tf = usvg::Transform::from_translate(resolved_pos.0, resolved_pos.1);
        match &self.comp {
            CharComponent::Path {
                segments,
                fill: _,
                stroke: _,
            } => {
                let seg_bb = segments
                    .iter()
                    .map(|seg| seg.get_bb(&usvg::Transform::identity(), resolver_state))
                    .collect::<Result<Vec<_>, _>>()?;
                let path_bb = seg_bb.iter().fold(BoundingBox::NOTHING, |a, b| a.max(b));
                Ok((self_tf, path_bb))
            }
            CharComponent::Reference => match realization {
                None | Some(SubCharacter::Empty) => Ok((self_tf, BoundingBox::default())),
                Some(SubCharacter::Single(ch)) => Ok((self_tf, ch.get_bb()?)),
                Some(SubCharacter::Container(_)) => unreachable!(),
            },
            CharComponent::Container(_) => match realization {
                None | Some(SubCharacter::Empty) => Ok((self_tf, BoundingBox::default())),
                Some(SubCharacter::Single(ch)) => Ok((self_tf, ch.get_bb()?)),
                Some(SubCharacter::Container(chars)) => {
                    let bbs = chars.iter_mut()
                        .map(|(ch, tf)| {
                            Ok(ch.get_bb()?.transform(tf))
                        })
                        .collect::<Result<Vec<_>, PosResolveError>>()?;
                    let bb = bbs.iter().fold(BoundingBox::default(), |a, b| a.max(b));
                    Ok((self_tf, bb))
                }
            }
        }
    }
}
