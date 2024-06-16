use resvg::usvg;
use serde::{Deserialize, Serialize};

use super::*;

/// A segment of a path
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PathSegment {
    /// Moves the drawing cursor without drawing a line
    Move(CharPosition),
    /// Draws a line from the drawing cursor to the given position
    Line(CharPosition),
    /// Draws a cubic bezier spline segment using the given points starting from the drawing cursor position
    Bezier([CharPosition; 3]),
}

impl PathSegment {
    /// Returns the bounding box of the path segment. For bezier segments, this currently is the bounding box containing all the
    /// control points, not the bounding box of the resulting path.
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

    /// Returns the last position of the segment, i.e. the position of the drawing cursor after drawing the segment
    pub fn last_pos(&self) -> &CharPosition {
        match self {
            PathSegment::Line(pos) | PathSegment::Move(pos) => pos,
            PathSegment::Bezier([_, _, pos]) => pos,
        }
    }

    /// Converts the segment to a bezier segment
    pub fn to_bezier(&mut self, prev_pos: (f32, f32)) {
        match self {
            PathSegment::Line(pos) | PathSegment::Move(pos) => {
                *self = PathSegment::Bezier([CharPosition::new(prev_pos), pos.clone(), pos.clone()])
            }
            PathSegment::Bezier(_) => {}
        }
    }
}

/// Available layouts for character containers
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CharContainerLayout {
    /// Automatic layout, typesetting the components using their next character positions
    Auto,
    /// Fixed size, typesetting the components within a pre-defined bounding box. NYI.
    FixedSize,
}

/// Stroke settings for path components
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrokeSettings {
    width: f32,
    cap: LineCap,
    join: LineJoin,
}

impl Default for StrokeSettings {
    /// Default stroke settings: width 1.0, butt cap, miter join
    fn default() -> Self {
        Self {
            width: 1.0,
            cap: LineCap::Butt,
            join: LineJoin::Miter,
        }
    }
}

impl StrokeSettings {
    /// Converts the stroke settings to the appropriate USVG type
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

/// Character components represent the individual nodes of the character drawing tree, with paths being leaf nodes and other components
/// having further children.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CharComponent {
    /// A path to be drawn
    Path {
        segments: Vec<PathSegment>,
        fill: bool,
        stroke: Option<String>,
    },
    /// A container which may contain multiple sub-characters
    Container(CharContainerLayout),
    /// A reference which may contain one sub-character
    Reference,
}

/// Character components with position and name
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharComponentSpec {
    pub comp: CharComponent,
    pub pos: CharPosition,
    pub tag: String,
}

impl CharComponentSpec {
    /// Creates a new component specification wrapping the given component at the origin
    pub fn new(tag: String, comp: CharComponent) -> Self {
        CharComponentSpec {
            comp,
            pos: CharPosition::new((0.0, 0.0)),
            tag,
        }
    }

    /// Creates a new empty path starting at the origin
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

    /// Creates a new container component at the origin
    pub fn new_container(tag: String, layout: CharContainerLayout) -> Self {
        Self::new(tag, CharComponent::Container(layout))
    }

    /// Creates a new reference component at the origin
    pub fn new_ref(tag: String) -> Self {
        Self::new(tag, CharComponent::Reference)
    }

    /// Returns `true` for [CharComponent::Reference] and [CharComponent::Reference], and `false` for [CharComponent::Path].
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

    pub fn is_path(&self) -> bool {
        match self.comp {
            CharComponent::Path {
                segments: _,
                fill: _,
                stroke: _,
            } => true,
            _ => false,
        }
    }

    /// Gets the component's bounding box, either for editor display when `realization` is `None` or for typesetting otherwise.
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
                    let bbs = chars
                        .iter_mut()
                        .map(|(ch, tf)| Ok(ch.get_bb()?.transform(tf)))
                        .collect::<Result<Vec<_>, PosResolveError>>()?;
                    let bb = bbs.iter().fold(BoundingBox::default(), |a, b| a.max(b));
                    Ok((self_tf, bb))
                }
            },
        }
    }
}
